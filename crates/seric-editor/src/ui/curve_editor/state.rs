// 曲线编辑器交互状态、通道定义、切线模式与拖拽动作模型

use crate::config::i18n::Language;
use crate::ui::theme;
use eframe::egui::{Color32, Pos2};
use seric_core::{BonePose, Constraint, Curve, PathConstraint, SkeletonData};
use std::collections::HashMap;

//曲线编辑器当前编辑目标：骨骼变换轨道或路径约束参数轨道。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CurveTarget {
    Bone(usize),
    PathConstraint(usize),
}

// 骨骼 F-Curve（7 通道）与路径约束参数（4 通道）统一通道定义
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CurveChannel {
    PosX = 0,
    PosY = 1,
    Rotate = 2,
    ScaleX = 3,
    ScaleY = 4,
    ShearX = 5,
    ShearY = 6,
    PathPosition = 7,
    PathSpacing = 8,
    PathMixRotate = 9,
    PathMixPosition = 10,
}

impl CurveChannel {
    pub const COUNT: usize = 11;

    pub const BONE_CHANNELS: [Self; 7] = [
        Self::PosX,
        Self::PosY,
        Self::Rotate,
        Self::ScaleX,
        Self::ScaleY,
        Self::ShearX,
        Self::ShearY,
    ];

    pub const PATH_CHANNELS: [Self; 4] = [
        Self::PathPosition,
        Self::PathSpacing,
        Self::PathMixRotate,
        Self::PathMixPosition,
    ];

    //按当前目标返回可编辑的通道集合。
    pub fn for_target(target: CurveTarget) -> &'static [Self] {
        match target {
            CurveTarget::Bone(_) => &Self::BONE_CHANNELS,
            CurveTarget::PathConstraint(_) => &Self::PATH_CHANNELS,
        }
    }

    //双轴共享同一个向量关键帧，在轨道编辑中使用同一个标识。
    pub fn track(self) -> Self {
        match self {
            Self::PosY => Self::PosX,
            Self::ScaleY => Self::ScaleX,
            Self::ShearY => Self::ShearX,
            Self::PathMixPosition => Self::PathMixRotate,
            other => other,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::PosX => lang.text("位置 X", "Pos X"),
            Self::PosY => lang.text("位置 Y", "Pos Y"),
            Self::Rotate => lang.text("旋转 °", "Rotate °"),
            Self::ScaleX => lang.text("缩放 X", "Scale X"),
            Self::ScaleY => lang.text("缩放 Y", "Scale Y"),
            Self::ShearX => lang.text("斜切 X", "Shear X"),
            Self::ShearY => lang.text("斜切 Y", "Shear Y"),
            Self::PathPosition => lang.text("路径进度", "Path Pos"),
            Self::PathSpacing => lang.text("骨骼间距", "Spacing"),
            Self::PathMixRotate => lang.text("旋转混合", "Rot Mix"),
            Self::PathMixPosition => lang.text("位移混合", "Pos Mix"),
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Rotate | Self::ShearX | Self::ShearY => "°",
            Self::ScaleX | Self::ScaleY => "×",
            Self::PosX | Self::PosY => "px",
            Self::PathPosition | Self::PathSpacing | Self::PathMixRotate | Self::PathMixPosition => "",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::PosX => theme::AXIS_X,
            Self::PosY => theme::AXIS_Y,
            Self::Rotate => theme::KEY_YELLOW,
            Self::ScaleX => theme::AXIS_ROT,
            Self::ScaleY => theme::palette().accent_primary,
            Self::ShearX => theme::palette().accent_warm,
            Self::ShearY => Color32::from_rgb(196, 146, 255),
            Self::PathPosition => Color32::from_rgb(80, 225, 175),
            Self::PathSpacing => theme::KEY_YELLOW,
            Self::PathMixRotate => theme::AXIS_ROT,
            Self::PathMixPosition => Color32::from_rgb(236, 128, 176),
        }
    }

    // 返回该通道在 Setup 姿态下的默认数值
    pub fn setup_value(self, setup: &BonePose) -> f32 {
        match self {
            Self::PosX => setup.x,
            Self::PosY => setup.y,
            Self::Rotate => setup.rotation,
            Self::ScaleX => setup.scale_x,
            Self::ScaleY => setup.scale_y,
            Self::ShearX => setup.shear_x,
            Self::ShearY => setup.shear_y,
            _ => 0.0,
        }
    }

    //返回路径约束通道在默认状态下的基础数值。
    pub fn path_default_value(self, pc: &PathConstraint) -> f32 {
        match self {
            Self::PathPosition => pc.position,
            Self::PathSpacing => pc.spacing,
            Self::PathMixRotate => pc.mix_rotate,
            Self::PathMixPosition => pc.mix_position,
            _ => 0.0,
        }
    }

    //判断通道数值是否属于 [0, 1] 比例区间，供精确拖拽与视野适配选用较小步进。
    pub fn is_unit_ratio(self) -> bool {
        matches!(
            self,
            Self::ScaleX
                | Self::ScaleY
                | Self::PathPosition
                | Self::PathMixRotate
                | Self::PathMixPosition
        )
    }
}

// 控制点切线模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TangentMode {
    Auto,
    Aligned,
    Broken,
    Linear,
    Step,
}

impl TangentMode {
    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Auto => lang.text("自动平滑", "Auto"),
            Self::Aligned => lang.text("镜像对齐", "Aligned"),
            Self::Broken => lang.text("自由折角", "Broken"),
            Self::Linear => lang.text("线性", "Linear"),
            Self::Step => lang.text("阶梯", "Stepped"),
        }
    }
}

// 被选中的单个控制点定位
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectedKey {
    pub channel: CurveChannel,
    pub index: usize,
}

// 画布当前正在进行的拖拽操作
#[derive(Debug, Clone)]
pub enum DragAction {
    None,
    Pan {
        start_pos: Pos2,
        orig_t_min: f32,
        orig_t_max: f32,
        orig_v_min: f32,
        orig_v_max: f32,
    },
    ScrubRuler,
    BoxSelect {
        start: Pos2,
    },
    MoveKeys {
        start_pos: Pos2,
        // 记录拖拽起始时刻所有选中控制点的原始 (通道, 初始索引, 时间, 数值)
        snapshots: Vec<(CurveChannel, usize, f32, f32)>,
        // 当前跟踪中的最新索引，随时间排序变化动态同步
        live_indices: Vec<(CurveChannel, usize)>,
    },
    MoveHandle {
        channel: CurveChannel,
        key_index: usize,
        is_out: bool,
    },
    DragCurveBody {
        channel: CurveChannel,
        seg_index: usize,
        u_param: f32,
        prev_ptr: Pos2,
    },
}

// 右键菜单上下文目标
#[derive(Debug, Clone, Copy)]
pub struct ContextMenuState {
    pub screen_pos: Pos2,
    pub time: f32,
    pub value: f32,
    pub channel: CurveChannel,
    pub hit_key: Option<SelectedKey>,
}

// 曲线编辑器持久交互状态（挂在 SericApp 上）
#[derive(Clone)]
pub struct CurveEditorState {
    pub open_window: bool,
    pub path_target: Option<usize>,
    pub visible_channels: [bool; CurveChannel::COUNT],
    pub active_channel: CurveChannel,
    pub selected_keys: Vec<SelectedKey>,
    // 记录每个 (target, channel, quantized_time) 的切线联动模式（默认 Aligned）
    pub tangent_modes: HashMap<(CurveTarget, CurveChannel, i64), TangentMode>,
    pub view_t_min: f32,
    pub view_t_max: f32,
    pub view_v_min: f32,
    pub view_v_max: f32,
    pub needs_auto_fit: bool,
    pub last_target: Option<CurveTarget>,
    pub last_anim: Option<usize>,
    pub drag: DragAction,
    pub drag_dirty: bool,
    pub context_menu: Option<ContextMenuState>,
}

impl Default for CurveEditorState {
    fn default() -> Self {
        Self {
            open_window: false,
            path_target: None,
            visible_channels: [
                true, true, true, true, false, false, false,
                true, true, true, true,
            ],
            active_channel: CurveChannel::Rotate,
            selected_keys: Vec::new(),
            tangent_modes: HashMap::new(),
            view_t_min: -0.05,
            view_t_max: 2.05,
            view_v_min: -90.0,
            view_v_max: 90.0,
            needs_auto_fit: true,
            last_target: None,
            last_anim: None,
            drag: DragAction::None,
            drag_dirty: false,
            context_menu: None,
        }
    }
}

impl CurveEditorState {
    pub fn reset_for_new_skeleton(&mut self) {
        self.path_target = None;
        self.selected_keys.clear();
        self.tangent_modes.clear();
        self.drag = DragAction::None;
        self.drag_dirty = false;
        self.context_menu = None;
        self.needs_auto_fit = true;
        self.last_target = None;
        self.last_anim = None;
    }

    //解析当前生效目标：若指定了有效的路径约束则编辑该路径轨道，否则跟随选中骨骼。
    pub fn active_target(&self, selected_bone: usize, skeleton: &SkeletonData) -> CurveTarget {
        if let Some(ci) = self.path_target
            && matches!(skeleton.constraints.get(ci), Some(Constraint::Path(_)))
        {
            return CurveTarget::PathConstraint(ci);
        }
        CurveTarget::Bone(selected_bone)
    }

    //确保当前激活通道与目标类型匹配（骨骼或路径约束）。
    pub fn ensure_active_channel_for(&mut self, target: CurveTarget) {
        let valid = CurveChannel::for_target(target);
        if !valid.contains(&self.active_channel) {
            self.active_channel = match target {
                CurveTarget::Bone(_) => CurveChannel::Rotate,
                CurveTarget::PathConstraint(_) => CurveChannel::PathPosition,
            };
        }
    }

    pub fn is_channel_visible(&self, ch: CurveChannel) -> bool {
        self.visible_channels[ch.index()]
    }

    pub fn set_channel_visible(&mut self, ch: CurveChannel, vis: bool) {
        self.visible_channels[ch.index()] = vis;
    }

    pub fn primary_selected(&self) -> Option<SelectedKey> {
        self.selected_keys.last().copied()
    }

    pub fn is_selected(&self, ch: CurveChannel, idx: usize) -> bool {
        self.selected_keys
            .iter()
            .any(|k| k.channel == ch && k.index == idx)
    }

    #[inline]
    pub fn quantize_time(time: f32) -> i64 {
        (time * 10_000.0).round() as i64
    }

    pub fn tangent_mode_for(
        &self,
        target: CurveTarget,
        ch: CurveChannel,
        time: f32,
        curve: Curve,
    ) -> TangentMode {
        if let Some(&m) = self.tangent_modes.get(&(target, ch, Self::quantize_time(time))) {
            return m;
        }
        match curve {
            Curve::Linear => TangentMode::Linear,
            Curve::Step => TangentMode::Step,
            Curve::Bezier { .. } => TangentMode::Aligned,
        }
    }

    pub fn set_tangent_mode(&mut self, target: CurveTarget, ch: CurveChannel, time: f32, mode: TangentMode) {
        self.tangent_modes.insert((target, ch, Self::quantize_time(time)), mode);
    }

    pub fn move_tangent_mode(&mut self, target: CurveTarget, ch: CurveChannel, old_time: f32, new_time: f32) {
        let old_key = (target, ch, Self::quantize_time(old_time));
        let new_key = (target, ch, Self::quantize_time(new_time));
        if old_key != new_key
            && let Some(mode) = self.tangent_modes.remove(&old_key)
        {
            self.tangent_modes.insert(new_key, mode);
        }
    }

    pub fn remove_tangent_mode(&mut self, target: CurveTarget, ch: CurveChannel, time: f32) {
        self.tangent_modes.remove(&(target, ch, Self::quantize_time(time)));
    }
}

// 快捷曲线预设条目
pub struct CurvePreset {
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub curve: Curve,
}

pub const CURVE_PRESETS: &[CurvePreset] = &[
    CurvePreset {
        name_zh: "线性",
        name_en: "Linear",
        curve: Curve::Linear,
    },
    CurvePreset {
        name_zh: "缓入",
        name_en: "Ease In",
        curve: Curve::Bezier { cx1: 0.42, cy1: 0.0, cx2: 1.0, cy2: 1.0 },
    },
    CurvePreset {
        name_zh: "缓出",
        name_en: "Ease Out",
        curve: Curve::EASE_OUT,
    },
    CurvePreset {
        name_zh: "缓入缓出",
        name_en: "Ease InOut",
        curve: Curve::EASE_IN_OUT,
    },
    CurvePreset {
        name_zh: "急停S型",
        name_en: "Smooth S",
        curve: Curve::Bezier { cx1: 0.65, cy1: 0.0, cx2: 0.35, cy2: 1.0 },
    },
    CurvePreset {
        name_zh: "弹性回弹",
        name_en: "Overshoot",
        curve: Curve::OVERSHOOT,
    },
    CurvePreset {
        name_zh: "阶梯",
        name_en: "Constant",
        curve: Curve::Step,
    },
];
