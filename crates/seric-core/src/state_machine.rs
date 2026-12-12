// 交互式动画状态机、1D 混合树与试玩按键绑定（随骨架与 SRB 持久化，驱动 SkeletonInstance 实时过渡）

use crate::math::Vec2;
use crate::model::SkeletonData;
use crate::runtime::SkeletonInstance;
use serde::{Deserialize, Serialize};

// 状态机参数类型（浮点 / 布尔 / 一次性触发器）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StateParamKind {
    Float {
        value: f32,
        default_value: f32,
        min: f32,
        max: f32,
    },
    Bool {
        value: bool,
        default_value: bool,
    },
    Trigger,
}

// 状态机参数定义
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateParam {
    pub name: String,
    pub kind: StateParamKind,
}

// 数值比较算子
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareOp {
    Greater,
    Less,
    GreaterEq,
    LessEq,
    Equal,
    NotEqual,
}

impl CompareOp {
    pub const ALL: [Self; 6] = [
        Self::Greater,
        Self::Less,
        Self::GreaterEq,
        Self::LessEq,
        Self::Equal,
        Self::NotEqual,
    ];

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Greater => ">",
            Self::Less => "<",
            Self::GreaterEq => "≥",
            Self::LessEq => "≤",
            Self::Equal => "=",
            Self::NotEqual => "≠",
        }
    }

    pub fn eval(self, a: f32, b: f32) -> bool {
        match self {
            Self::Greater => a > b,
            Self::Less => a < b,
            Self::GreaterEq => a >= b,
            Self::LessEq => a <= b,
            Self::Equal => (a - b).abs() < 1e-4,
            Self::NotEqual => (a - b).abs() >= 1e-4,
        }
    }
}

// 过渡条件
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransitionCondition {
    Float {
        param: String,
        op: CompareOp,
        threshold: f32,
    },
    Bool {
        param: String,
        expected: bool,
    },
    Trigger {
        param: String,
    },
}

// 1D 动画混合树停靠点（如 speed: 0.0 -> Idle, 0.5 -> Walk, 1.0 -> Run）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Blend1DStop {
    pub threshold: f32,
    pub anim_index: usize,
}

// 一维混合树配置
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlendTree1D {
    pub param: String,
    #[serde(default)]
    pub stops: Vec<Blend1DStop>,
}

// 状态机单个状态节点
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimStateNode {
    pub name: String,
    pub anim_index: usize,
    #[serde(default = "default_true")]
    pub looping: bool,
    #[serde(default = "default_one")]
    pub speed: f32,
    // 状态机画布中的节点坐标
    #[serde(default)]
    pub pos: Vec2,
    // 可选 1D 混合树（存在时覆盖单动画，自动在相邻动作之间混合）
    #[serde(default)]
    pub blend_1d: Option<BlendTree1D>,
}

// 状态之间的有向过渡连线
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateTransition {
    pub from_state: usize,
    pub to_state: usize,
    #[serde(default = "default_mix")]
    pub mix_duration: f32,
    #[serde(default)]
    pub has_exit_time: bool,
    #[serde(default = "default_exit_time")]
    pub exit_time: f32,
    #[serde(default)]
    pub conditions: Vec<TransitionCondition>,
}

// 试玩台键盘按键规则（用于编辑器内直接用键盘驱动角色试玩）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlaytestKeyAction {
    HoldFloat {
        param: String,
        pressed_value: f32,
        released_value: f32,
        // -1 = 左翻，1 = 正向，0 = 不改朝向
        flip_x: i8,
    },
    ToggleBool {
        param: String,
    },
    FireTrigger {
        param: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaytestKeyRule {
    pub key_name: String,
    pub label: String,
    pub action: PlaytestKeyAction,
}

// 完整状态机资产数据
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateMachineData {
    pub name: String,
    #[serde(default)]
    pub parameters: Vec<StateParam>,
    #[serde(default)]
    pub states: Vec<AnimStateNode>,
    #[serde(default)]
    pub transitions: Vec<StateTransition>,
    #[serde(default)]
    pub default_state: usize,
    #[serde(default)]
    pub key_bindings: Vec<PlaytestKeyRule>,
}

fn default_true() -> bool {
    true
}
fn default_one() -> f32 {
    1.0
}
fn default_mix() -> f32 {
    0.18
}
fn default_exit_time() -> f32 {
    0.88
}

impl Default for StateMachineData {
    fn default() -> Self {
        Self {
            name: "角色主状态机".to_string(),
            parameters: Vec::new(),
            states: Vec::new(),
            transitions: Vec::new(),
            default_state: 0,
            key_bindings: Vec::new(),
        }
    }
}

impl StateMachineData {
    // 根据当前骨架的动画命名智能生成开箱即用的状态机与键盘试玩映射
    pub fn auto_generate_from_skeleton(data: &SkeletonData) -> Self {
        let mut sm = Self::default();
        if data.animations.is_empty() {
            return sm;
        }

        let mut idle_idx: Option<usize> = None;
        let mut move_idx: Option<usize> = None;
        let mut action_indices: Vec<usize> = Vec::new();

        for (i, a) in data.animations.iter().enumerate() {
            let low = a.name.to_lowercase();
            if idle_idx.is_none()
                && (low.contains("idle") || low.contains("stand") || a.name.contains("待机") || a.name.contains("呼吸"))
            {
                idle_idx = Some(i);
            } else if move_idx.is_none()
                && (low.contains("run") || low.contains("walk") || low.contains("move") || a.name.contains("跑") || a.name.contains("走"))
            {
                move_idx = Some(i);
            } else {
                action_indices.push(i);
            }
        }

        //缺少待机动作时，优先用一个普通动作作为入口，避免与移动节点重复。
        let default_anim = idle_idx.or_else(|| action_indices.first().copied()).unwrap_or(0);
        action_indices.retain(|&i| i != default_anim);
        move_idx = move_idx.filter(|&i| i != default_anim);

        sm.parameters.push(StateParam {
            name: "speed".to_string(),
            kind: StateParamKind::Float {
                value: 0.0,
                default_value: 0.0,
                min: 0.0,
                max: 1.0,
            },
        });

        let mut move_state = None;
        // 0: Idle 入口状态
        sm.states.push(AnimStateNode {
            name: data.animations[default_anim].name.clone(),
            anim_index: default_anim,
            looping: true,
            speed: 1.0,
            pos: Vec2::new(60.0, 120.0),
            blend_1d: None,
        });
        sm.default_state = 0;

        // 若存在移动动作，生成 Idle <-> Move 双向速度过渡 + A/D 键盘试玩
        if let Some(mi) = move_idx {
            let st_idx = sm.states.len();
            sm.states.push(AnimStateNode {
                name: data.animations[mi].name.clone(),
                anim_index: mi,
                looping: true,
                speed: 1.0,
                pos: Vec2::new(320.0, 50.0),
                blend_1d: None,
            });
            move_state = Some(st_idx);
            sm.transitions.push(StateTransition {
                from_state: 0,
                to_state: st_idx,
                mix_duration: 0.16,
                has_exit_time: false,
                exit_time: 1.0,
                conditions: vec![TransitionCondition::Float {
                    param: "speed".to_string(),
                    op: CompareOp::Greater,
                    threshold: 0.1,
                }],
            });
            sm.transitions.push(StateTransition {
                from_state: st_idx,
                to_state: 0,
                mix_duration: 0.2,
                has_exit_time: false,
                exit_time: 1.0,
                conditions: vec![TransitionCondition::Float {
                    param: "speed".to_string(),
                    op: CompareOp::LessEq,
                    threshold: 0.1,
                }],
            });
            sm.key_bindings.push(PlaytestKeyRule {
                key_name: "D".to_string(),
                label: "向右移动".to_string(),
                action: PlaytestKeyAction::HoldFloat {
                    param: "speed".to_string(),
                    pressed_value: 1.0,
                    released_value: 0.0,
                    flip_x: 1,
                },
            });
            sm.key_bindings.push(PlaytestKeyRule {
                key_name: "A".to_string(),
                label: "向左移动".to_string(),
                action: PlaytestKeyAction::HoldFloat {
                    param: "speed".to_string(),
                    pressed_value: 1.0,
                    released_value: 0.0,
                    flip_x: -1,
                },
            });
        }

        // 其余动作自动排成触发态（默认非循环，播完自动平滑回退到 Idle）
        let hotkeys = ["J", "Space", "K", "U", "L"];
        for (k, ai) in action_indices.into_iter().take(6).enumerate() {
            let st_idx = sm.states.len();
            let trig_name = if k == 0 {
                "attack".to_string()
            } else if k == 1 {
                "jump".to_string()
            } else {
                format!("skill_{}", k + 1)
            };
            sm.parameters.push(StateParam {
                name: trig_name.clone(),
                kind: StateParamKind::Trigger,
            });
            let row = (k / 2) as f32;
            let col = (k % 2) as f32;
            sm.states.push(AnimStateNode {
                name: data.animations[ai].name.clone(),
                anim_index: ai,
                looping: false,
                speed: 1.0,
                pos: Vec2::new(320.0 + col * 220.0, 170.0 + row * 110.0),
                blend_1d: None,
            });

            // 从 Idle 与 Move 均可触发此动作，动作结束后自动平滑回到 Idle
            sm.transitions.push(StateTransition {
                from_state: 0,
                to_state: st_idx,
                mix_duration: 0.12,
                has_exit_time: false,
                exit_time: 1.0,
                conditions: vec![TransitionCondition::Trigger {
                    param: trig_name.clone(),
                }],
            });
            if let Some(m_st) = move_state {
                sm.transitions.push(StateTransition {
                    from_state: m_st,
                    to_state: st_idx,
                    mix_duration: 0.1,
                    has_exit_time: false,
                    exit_time: 1.0,
                    conditions: vec![TransitionCondition::Trigger {
                        param: trig_name.clone(),
                    }],
                });
            }
            sm.transitions.push(StateTransition {
                from_state: st_idx,
                to_state: 0,
                mix_duration: 0.18,
                has_exit_time: true,
                exit_time: 0.92,
                conditions: Vec::new(),
            });

            if let Some(&key_name) = hotkeys.get(k) {
                sm.key_bindings.push(PlaytestKeyRule {
                    key_name: key_name.to_string(),
                    label: data.animations[ai].name.clone(),
                    action: PlaytestKeyAction::FireTrigger { param: trig_name },
                });
            }
        }
        sm
    }
}

// 状态机运行态（持有当前激活节点、每实例参数覆盖、已触发的一次性 Trigger 与节点停留时长）
#[derive(Debug, Clone, Default)]
pub struct StateMachineRuntime {
    pub active_state: usize,
    pub state_time: f32,
    pub last_transition: Option<usize>,
    pub transition_flash: f32,
    //试玩朝向仅应用到取样后的根骨骼。
    pub facing_x: Option<i8>,
    pub active_triggers: Vec<String>,
    pub float_overrides: Vec<(String, f32)>,
    pub bool_overrides: Vec<(String, bool)>,
    pub initialized: bool,
}

impl StateMachineRuntime {
    // 重置状态机到默认入口状态
    pub fn reset(&mut self, sm: &StateMachineData, data: &SkeletonData, inst: &mut SkeletonInstance) {
        self.active_state = sm.default_state.min(sm.states.len().saturating_sub(1));
        self.state_time = 0.0;
        self.last_transition = None;
        self.transition_flash = 0.0;
        self.active_triggers.clear();
        self.initialized = true;
        self.apply_state_to_instance(sm, data, inst, 0.0);
    }

    // 设置每实例浮点参数覆盖（供多实例运行时 FFI/WASM 调用，不改动共享 SkeletonData）
    pub fn set_float(&mut self, name: &str, value: f32) {
        if let Some((_, v)) = self.float_overrides.iter_mut().find(|(k, _)| k == name) {
            *v = value;
        } else {
            self.float_overrides.push((name.to_string(), value));
        }
    }

    // 设置每实例布尔参数覆盖（供多实例运行时 FFI/WASM 调用，不改动共享 SkeletonData）
    pub fn set_bool(&mut self, name: &str, value: bool) {
        if let Some((_, v)) = self.bool_overrides.iter_mut().find(|(k, _)| k == name) {
            *v = value;
        } else {
            self.bool_overrides.push((name.to_string(), value));
        }
    }

    fn resolve_float(&self, sm: &StateMachineData, name: &str) -> Option<f32> {
        if let Some((_, v)) = self.float_overrides.iter().find(|(k, _)| k == name) {
            return Some(*v);
        }
        sm.parameters.iter().find(|p| p.name == name).and_then(|p| match p.kind {
            StateParamKind::Float { value, .. } => Some(value),
            _ => None,
        })
    }

    //优先读取实例布尔值，其次读取作者设置的值。
    pub fn resolve_bool(&self, sm: &StateMachineData, name: &str) -> Option<bool> {
        if let Some((_, v)) = self.bool_overrides.iter().find(|(k, _)| k == name) {
            return Some(*v);
        }
        sm.parameters.iter().find(|p| p.name == name).and_then(|p| match p.kind {
            StateParamKind::Bool { value, .. } => Some(value),
            _ => None,
        })
    }

    // 触发一个命名 Trigger 参数
    pub fn fire_trigger(&mut self, name: &str) {
        if !self.active_triggers.iter().any(|t| t == name) {
            self.active_triggers.push(name.to_string());
        }
    }

    // 每帧推进状态机评估、过渡切换与 1D 混合树驱动
    pub fn step(
        &mut self,
        sm: &StateMachineData,
        data: &SkeletonData,
        inst: &mut SkeletonInstance,
        dt: f32,
    ) {
        if sm.states.is_empty() || data.animations.is_empty() {
            return;
        }
        if !self.initialized || self.active_state >= sm.states.len() {
            //宿主可以在首次步进前发送触发器，初始化入口状态应保留这次输入。
            let pending = std::mem::take(&mut self.active_triggers);
            self.reset(sm, data, inst);
            self.active_triggers = pending;
        }
        let dt = dt.max(0.0);
        self.state_time += dt;
        self.transition_flash = (self.transition_flash - dt * 2.2).max(0.0);

        let cur_node = &sm.states[self.active_state];
        let cur_dur = data
            .animations
            .get(cur_node.anim_index)
            .map_or(1.0, |a| a.duration.max(0.05));
        let norm_time = (self.state_time * cur_node.speed.abs().max(0.05)) / cur_dur;

        // 评估从当前状态出发的全部过渡条件
        let mut chosen: Option<usize> = None;
        for (ti, tr) in sm.transitions.iter().enumerate() {
            if tr.from_state != self.active_state || tr.to_state >= sm.states.len() {
                continue;
            }
            if tr.has_exit_time && norm_time < tr.exit_time {
                continue;
            }
            let conds_ok = tr.conditions.iter().all(|c| match c {
                TransitionCondition::Float { param, op, threshold } => self
                    .resolve_float(sm, param)
                    .is_some_and(|v| op.eval(v, *threshold)),
                TransitionCondition::Bool { param, expected } => self
                    .resolve_bool(sm, param)
                    .is_some_and(|v| v == *expected),
                TransitionCondition::Trigger { param } => {
                    self.active_triggers.iter().any(|t| t == param)
                }
            });
            if conds_ok {
                chosen = Some(ti);
                break;
            }
        }

        if let Some(ti) = chosen {
            let tr = &sm.transitions[ti];
            for c in &tr.conditions {
                if let TransitionCondition::Trigger { param } = c {
                    self.active_triggers.retain(|t| t != param);
                }
            }
            self.active_state = tr.to_state;
            self.state_time = 0.0;
            self.last_transition = Some(ti);
            self.transition_flash = 1.0;
            self.apply_state_to_instance(sm, data, inst, tr.mix_duration);
        } else if let Some(ref bt) = sm.states[self.active_state].blend_1d {
            // 实时更新 1D 混合树的双轨权重
            self.apply_blend_1d(sm, bt, data, inst);
        }
        // 未消耗的触发器在下一帧自动清零，避免陈旧按键延迟误触发
        self.active_triggers.clear();
    }

    fn apply_state_to_instance(
        &self,
        sm: &StateMachineData,
        data: &SkeletonData,
        inst: &mut SkeletonInstance,
        mix_duration: f32,
    ) {
        let Some(node) = sm.states.get(self.active_state) else {
            return;
        };
        if let Some(ref bt) = node.blend_1d
            && !bt.stops.is_empty()
        {
            self.apply_blend_1d(sm, bt, data, inst);
            return;
        }
        if node.anim_index < data.animations.len() {
            inst.set_track(data, 1, None, true, 1.0, 0.0);
            inst.set_track(data, 0, Some(node.anim_index), node.looping, 1.0, mix_duration);
            if let Some(track) = inst.tracks.get_mut(&0) { track.speed = node.speed; }
        }
    }

    fn apply_blend_1d(
        &self,
        sm: &StateMachineData,
        bt: &BlendTree1D,
        data: &SkeletonData,
        inst: &mut SkeletonInstance,
    ) {
        if bt.stops.is_empty() {
            return;
        }
        let val = self.resolve_float(sm, &bt.param).unwrap_or(0.0);
        //按阈值找相邻两点，避免每帧复制、排序整棵混合树。
        let mut lower: Option<&Blend1DStop> = None;
        let mut upper: Option<&Blend1DStop> = None;
        for stop in &bt.stops {
            if stop.threshold == val {
                lower = Some(stop);
                upper = None;
                break;
            }
            if stop.threshold < val {
                if lower.is_none_or(|other| stop.threshold >= other.threshold) { lower = Some(stop); }
            } else if upper.is_none_or(|other| stop.threshold < other.threshold) {
                upper = Some(stop);
            }
        }
        let (a, b, alpha) = match (lower, upper) {
            (Some(a), Some(b)) => (a.anim_index, b.anim_index,
                ((val - a.threshold) / (b.threshold - a.threshold).max(1e-5)).clamp(0.0, 1.0)),
            (Some(stop), None) | (None, Some(stop)) => (stop.anim_index, stop.anim_index, 0.0),
            (None, None) => return,
        };
        let node = &sm.states[self.active_state];
        let speed = node.speed;
        let looping = node.looping;
        if a < data.animations.len() {
            let need_t0 = inst.tracks.get(&0).is_none_or(|e| e.anim_index != a);
            if need_t0 {
                inst.set_track(data, 0, Some(a), looping, 1.0, 0.12);
            }
            inst.looping = looping;
            if let Some(t0) = inst.tracks.get_mut(&0) {
                t0.speed = speed;
                t0.looping = looping;
            }
        }
        if b != a && alpha > 0.01 && b < data.animations.len() {
            let need_t1 = inst.tracks.get(&1).is_none_or(|e| e.anim_index != b);
            if need_t1 {
                inst.set_track(data, 1, Some(b), looping, alpha, 0.08);
            }
            if let Some(t1) = inst.tracks.get_mut(&1) {
                t1.alpha = alpha;
                t1.speed = speed;
                t1.looping = looping;
            }
        } else if inst.tracks.contains_key(&1) {
            inst.set_track(data, 1, None, true, 1.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::create_demo_skeleton;

    #[test]
    fn state_machine_auto_generates_and_transitions_on_trigger() {
        let skel = create_demo_skeleton();
        let sm = StateMachineData::auto_generate_from_skeleton(&skel);
        assert!(!sm.states.is_empty());
        let mut inst = SkeletonInstance::new(&skel);
        let mut rt = StateMachineRuntime::default();
        rt.reset(&sm, &skel, &mut inst);
        assert_eq!(rt.active_state, 0);
        if let Some(trig) = sm
            .parameters
            .iter()
            .find(|p| matches!(p.kind, StateParamKind::Trigger))
        {
            rt.fire_trigger(&trig.name);
            rt.step(&sm, &skel, &mut inst, 0.016);
            assert_ne!(rt.active_state, 0, "触发器应驱动状态机切换到动作状态");
        }
    }
}
