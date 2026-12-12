// 骨架运行时实例：多轨道融合、皮肤切换、FFD 变形、五大约束求解与事件收集

use std::collections::BTreeMap;

use crate::constraints::{PhysicsState, apply_slider_constraints, apply_world_constraints};
use crate::curve::{
    sample_attachment, sample_bool, sample_color, sample_deform_into, sample_f32, sample_ik,
    sample_physics, sample_transform, sample_vec2,
};
use crate::math::{Affine2D, Color, Vec2, shortest_angle_diff};
use crate::model::{
    Animation, Attachment, BoneData, BonePose, BoneTrack, Constraint, Curve, EventKeyframe,
    InheritMode, KeyframeF32, KeyframeVec2, SkeletonData,
};
use crate::render::{RenderCommand, RenderVertex};

// 单个插槽的运行时可变状态（支持双色染色、附件切换与粒子发射倍率）
#[derive(Debug, Clone)]
pub struct SlotState {
    pub color: Color,
    pub dark_color: Color,
    pub visible: bool,
    // 动画轨道指定的当前附件覆写（None 未覆写，Some(None) 隐藏，Some(Some(name)) 切换到指定附件）
    pub attachment_override: Option<Option<String>>,
    // 粒子发射器发射倍率（默认 1.0，可由动画轨道驱动开关或淡入淡出）
    pub particle_rate_scale: f32,
    // 动态刀光与丝带拖尾当前帧是否开启（默认 true，可由 TrailTrack 动态启停截尾）
    pub trail_active: bool,
}

// 路径约束的动画运行时覆盖参数
#[derive(Debug, Clone, Copy, Default)]
pub struct PathOverride {
    pub position: Option<f32>,
    pub spacing: Option<f32>,
    pub mix_rotate: Option<f32>,
    pub mix_position: Option<f32>,
}

// 物理约束的动画运行时全通道覆盖参数
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicsOverride {
    pub mix: f32,
    pub wind: f32,
    pub wind_angle: f32,
    pub gravity: f32,
    pub inertia: f32,
    pub strength: f32,
    pub damping: f32,
    pub mass: f32,
}

impl Default for PhysicsOverride {
    fn default() -> Self {
        Self {
            mix: 1.0,
            wind: 0.0,
            wind_angle: 0.0,
            gravity: 0.45,
            inertia: 0.75,
            strength: 38.0,
            damping: 0.82,
            mass: 1.0,
        }
    }
}

impl PhysicsOverride {
    // 从静态物理约束构造基准覆盖值
    pub fn from_constraint(c: &crate::model::PhysicsConstraint) -> Self {
        Self {
            mix: c.mix,
            wind: c.wind,
            wind_angle: c.wind_angle,
            gravity: c.gravity,
            inertia: c.inertia,
            strength: c.strength,
            damping: c.damping,
            mass: c.mass,
        }
    }

    // 线性混合两组物理覆盖参数（风向角度走最短弧过渡）
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let da = shortest_angle_diff(self.wind_angle, other.wind_angle);
        Self {
            mix: self.mix + (other.mix - self.mix) * t,
            wind: self.wind + (other.wind - self.wind) * t,
            wind_angle: self.wind_angle + da * t,
            gravity: self.gravity + (other.gravity - self.gravity) * t,
            inertia: self.inertia + (other.inertia - self.inertia) * t,
            strength: self.strength + (other.strength - self.strength) * t,
            damping: self.damping + (other.damping - self.damping) * t,
            mass: self.mass + (other.mass - self.mass) * t,
        }
    }
}

// 单个叠加动画轨道（支持上一动画平滑 Cross-fade、空轨淡出与阈值精细控制）
#[derive(Debug, Clone)]
pub struct TrackEntry {
    pub id: u64,
    pub speed: f32,
    pub start: f32,
    pub end: f32,
    pub(crate) completed: bool,
    pub(crate) fresh: bool,
    pub(crate) retiring: Option<crate::playback::PlaybackEvent>,
    pub anim_index: usize,
    pub empty: bool,
    pub time: f32,
    pub looping: bool,
    pub alpha: f32,
    pub mix_from: Option<(usize, f32)>,
    pub mix_time: f32,
    pub mix_duration: f32,
    pub hold_previous: bool,
    pub event_threshold: f32,
    pub attachment_threshold: f32,
    pub draw_order_threshold: f32,
    pub shortest_rotation: bool,
}

// 切换动画瞬间的全通道实时快照（保证任意时机与连续切动作零回弹、零 360° 甩骨、零堆分配）
#[derive(Debug, Clone, Default)]
pub(crate) struct MixSnapshot {
    pub valid: bool,
    pub local_poses: Vec<BonePose>,
    pub slot_states: Vec<SlotState>,
    pub slot_deforms: Vec<Vec<Vec2>>,
    pub ik_overrides: Vec<Option<(f32, f32, bool, bool, bool)>>,
    pub transform_overrides: Vec<Option<(f32, f32, f32, f32)>>,
    pub path_overrides: Vec<Option<PathOverride>>,
    pub physics_overrides: Vec<Option<PhysicsOverride>>,
    pub draw_order: Vec<usize>,
}

// 骨架可变播放实例（复用内部缓冲区避免每帧堆分配）
#[derive(Debug, Clone)]
pub struct SkeletonInstance {
    pub local_poses: Vec<BonePose>,
    pub(crate) pre_control_poses: Vec<BonePose>,
    input_poses: Vec<BonePose>,
    pub world_transforms: Vec<Affine2D>,
    pub slot_states: Vec<SlotState>,
    pub slot_deforms: Vec<Vec<Vec2>>,
    pub ik_overrides: Vec<Option<(f32, f32, bool, bool, bool)>>,
    pub transform_overrides: Vec<Option<(f32, f32, f32, f32)>>,
    pub path_overrides: Vec<Option<PathOverride>>,
    pub physics_overrides: Vec<Option<PhysicsOverride>>,
    pub draw_order: Vec<usize>,
    pub active_skin: Option<usize>,
    // 多皮肤叠加生效列表（按顺序叠放，后加入的皮肤在冲突插槽上覆盖前者）
    pub active_skins: Vec<usize>,
    pub(crate) active_bones_mask: Vec<bool>,
    active_constraints_mask: Vec<bool>,
    pub skin_overrides: Vec<(usize, Attachment)>,
    pub(crate) bone_targets: Vec<Option<(Vec2, f32, u32)>>,
    pub(crate) slot_equipment: BTreeMap<usize, Option<String>>,
    pub physics_states: Vec<PhysicsState>,
    pub(crate) pending_physics_translation: Vec2,
    pub(crate) pending_physics_rotation: Option<(Vec2, f32)>,
    pub physics_enabled: bool,
    pub physics_wind_offset: f32,
    pub physics_wind_angle_deg: f32,
    pub physics_gravity_scale: f32,
    // 各插槽的世界空间粒子模拟池（仅在存在 world_space 粒子附件时按需分配）
    pub particle_sims: Vec<crate::particles::ParticleSlotSim>,
    // 各插槽最近一帧实际渲染的活跃粒子数（供编辑器 HUD 实时统计，按需分配）
    pub slot_particle_counts: Vec<u32>,
    // 编辑器暂停态独立试播粒子时的预览时钟偏移（真实播放或对齐时刻自动归零）
    pub particle_preview_time_offset: f32,
    // 各插槽的动态刀光与丝带拖尾历史采样缓冲（仅存在 Trail 附件时按需分配）
    pub trail_sims: Vec<crate::trails::TrailSimState>,
    // 各插槽最近一帧生成的拖尾样条顶点数（按需分配）
    pub slot_trail_counts: Vec<u32>,
    //宿主或编辑器控制的坐标持续有效，逐帧采样的轨道坐标单独缓存。
    pub blend_pad_overrides: Vec<Option<Vec2>>,
    sampled_blend_pads: Vec<Option<Vec2>>,
    // 交互式动画状态机运行态
    pub state_machine_rt: crate::state_machine::StateMachineRuntime,
    //只保存已启用的轨道，按编号从小到大混合。
    pub tracks: BTreeMap<usize, TrackEntry>,
    pub(crate) playback: crate::playback::PlaybackState,
    pub controls: crate::instance_controls::InstanceControls,
    pub wardrobe: crate::wardrobe::Wardrobe,
    pub triggered_events: Vec<EventKeyframe>,
    pub render_revision: u64,
    pub(crate) render_slot_ranges: Vec<[u32; 2]>,
    pub highlighted_slot: Option<usize>,
    // 按插槽编号覆盖的自定义材质 ID（0 或未配置表示默认材质，非零值在合批时自动拆批）
    pub slot_material_ids: BTreeMap<usize, u32>,
    pub vertices: std::sync::Arc<Vec<RenderVertex>>,
    pub indices: std::sync::Arc<Vec<u32>>,
    pub commands: std::sync::Arc<Vec<RenderCommand>>,
    // 与 commands 一一对应的暗部染色参数（保持 RenderCommand/RenderVertex C ABI 布局零破坏）
    pub command_dark_colors: std::sync::Arc<Vec<Color>>,
    // 与 commands 一一对应的自定义材质 ID（0 为默认材质，非零对应宿主绑定的自定义材质）
    pub command_material_ids: std::sync::Arc<Vec<u32>>,
    // 与 commands 一一对应的插槽拆层编号（0 起，每经过一个 render_separators 拆层槽递增 1）
    pub command_part_indices: std::sync::Arc<Vec<u32>>,
    pub current_animation: Option<usize>,
    pub time: f32,
    pub time_scale: f32,
    pub looping: bool,
    pub last_dt: f32,
    // 内部只读拓扑后代 CSR 索引与零分配暂存缓冲
    pub(crate) desc_offsets: Vec<(usize, usize)>,
    pub(crate) desc_indices: Vec<u32>,
    pub(crate) topology_revision: u64,
    pub(crate) attachment_index: crate::attachments::AttachmentIndex,
    pub(crate) mix_snapshot: MixSnapshot,
    pub(crate) scratch_world_verts: Vec<RenderVertex>,
    pub(crate) scratch_clip_poly: Vec<Vec2>,
    pub(crate) scratch_clip_a: Vec<RenderVertex>,
    pub(crate) scratch_clip_b: Vec<RenderVertex>,
    pub(crate) scratch_particle_indices: Vec<u32>,
    pub(crate) path_scratch: crate::constraints::PathScratch,
}

impl SkeletonInstance {
    // 根据骨架模板创建播放实例并初始化为装配姿态
    pub fn new(data: &SkeletonData) -> Self {
        let bone_count = data.bones.len();
        let slot_count = data.slots.len();
        let initial_anim = (!data.animations.is_empty()).then_some(0);
        let mut tracks = BTreeMap::new();
        if let Some(a) = initial_anim {
            tracks.insert(0, TrackEntry {
                id: 0, speed: 1.0, start: 0.0, end: data.animations[a].duration,
                completed: false, fresh: true, retiring: None,
                anim_index: a,
                empty: false,
                time: 0.0,
                looping: true,
                alpha: 1.0,
                mix_from: None,
                mix_time: 0.0,
                mix_duration: 0.0,
                hold_previous: false,
                event_threshold: 0.0,
                attachment_threshold: 0.5,
                draw_order_threshold: 0.5,
                shortest_rotation: true,
            });
        }

        let mut inst = Self {
            local_poses: Vec::with_capacity(bone_count),
            pre_control_poses: Vec::new(),
            input_poses: Vec::new(),
            world_transforms: vec![Affine2D::IDENTITY; bone_count],
            slot_states: Vec::with_capacity(slot_count),
            slot_deforms: vec![Vec::new(); slot_count],
            ik_overrides: vec![None; data.constraints.len()],
            transform_overrides: vec![None; data.constraints.len()],
            path_overrides: vec![None; data.constraints.len()],
            physics_overrides: vec![None; data.constraints.len()],
            draw_order: (0..slot_count).collect(),
            active_skin: (!data.skins.is_empty()).then_some(0),
            active_skins: if data.skins.is_empty() { Vec::new() } else { vec![0] },
            skin_overrides: Vec::new(),
            bone_targets: Vec::new(),
            slot_equipment: BTreeMap::new(),
            active_bones_mask: Vec::new(),
            active_constraints_mask: Vec::new(),
            physics_states: Vec::new(),
            pending_physics_translation: Vec2::ZERO,
            pending_physics_rotation: None,
            physics_enabled: true,
            physics_wind_offset: 0.0,
            physics_wind_angle_deg: 0.0,
            physics_gravity_scale: 1.0,
            particle_sims: Vec::new(),
            slot_particle_counts: Vec::new(),
            particle_preview_time_offset: 0.0,
            trail_sims: Vec::new(),
            slot_trail_counts: Vec::new(),
            blend_pad_overrides: vec![None; data.blend_pads.len()],
            sampled_blend_pads: vec![None; data.blend_pads.len()],
            state_machine_rt: Default::default(),
            tracks,
            playback: Default::default(),
            controls: Default::default(),
            wardrobe: Default::default(),
            triggered_events: Vec::new(),
            render_revision: 0,
            render_slot_ranges: Vec::new(),
            highlighted_slot: None,
            slot_material_ids: BTreeMap::new(),
            vertices: std::sync::Arc::new(Vec::with_capacity(slot_count * 4)),
            indices: std::sync::Arc::new(Vec::with_capacity(slot_count * 6)),
            commands: std::sync::Arc::new(Vec::with_capacity(slot_count)),
            command_dark_colors: std::sync::Arc::new(Vec::with_capacity(slot_count)),
            command_material_ids: std::sync::Arc::new(Vec::with_capacity(slot_count)),
            command_part_indices: std::sync::Arc::new(Vec::with_capacity(slot_count)),
            current_animation: initial_anim,
            time: 0.0,
            time_scale: 1.0,
            looping: true,
            last_dt: 0.0,
            desc_offsets: Vec::new(),
            desc_indices: Vec::new(),
            topology_revision: 0,
            attachment_index: Default::default(),
            mix_snapshot: MixSnapshot::default(),
            scratch_world_verts: Vec::with_capacity(64),
            scratch_clip_poly: Vec::with_capacity(32),
            scratch_clip_a: Vec::with_capacity(12),
            scratch_clip_b: Vec::with_capacity(12),
            scratch_particle_indices: Vec::new(),
            path_scratch: Default::default(),
        };
        inst.ensure_descendants_cache(data);
        inst.reset_to_setup_pose(data);
        inst.update_world_transforms(data);
        inst
    }

    //深度优先序中每棵子树占一段连续区间。
    fn ensure_descendants_cache(&mut self, data: &SkeletonData) {
        let n = data.bones.len();
        if self.desc_offsets.len() == n && self.attachment_index.slots == data.slots.len()
            && self.attachment_index.skin_count == data.skins.len()
            && self.topology_revision == data.topology_revision && data.topology_revision != 0 { return; }
        self.attachment_index = crate::attachments::AttachmentIndex::build(data);
        self.topology_revision = data.topology_revision;
        self.desc_offsets = vec![(0, 0); n];
        self.desc_indices.clear();
        let mut children = vec![Vec::new(); n];
        let mut stack = Vec::with_capacity(n);
        for (i, b) in data.bones.iter().enumerate().rev() {
            if let Some(p) = b.parent {
                if p < n { children[p].push(i); }
            } else { stack.push((i, false)); }
        }
        while let Some((i, leaving)) = stack.pop() {
            if leaving { self.desc_offsets[i].1 = self.desc_indices.len(); continue; }
            self.desc_indices.push(i as u32);
            self.desc_offsets[i].0 = self.desc_indices.len();
            stack.push((i, true));
            stack.extend(children[i].iter().map(|&child| (child, false)));
        }
    }

    pub fn sync_layout(&mut self, data: &SkeletonData) {
        let bone_count = data.bones.len();
        self.ensure_descendants_cache(data);
        if self.local_poses.len() != bone_count {
            self.reset_to_setup_pose(data);
        }
        if self.world_transforms.len() != bone_count {
            self.world_transforms.resize(bone_count, Affine2D::IDENTITY);
        }
        if self.slot_states.len() != data.slots.len() {
            self.slot_states = data
                .slots
                .iter()
                .map(|s| SlotState {
                    color: s.color,
                    dark_color: s.dark_color,
                    visible: s.visible,
                    attachment_override: None,
                    particle_rate_scale: 1.0,
                    trail_active: true,
                })
                .collect();
            self.slot_material_ids.retain(|&idx, _| idx < data.slots.len());
        }
        if self.slot_deforms.len() != data.slots.len() {
            self.slot_deforms.resize_with(data.slots.len(), Vec::new);
        }
        if self.ik_overrides.len() != data.constraints.len() {
            self.ik_overrides.resize(data.constraints.len(), None);
        }
        if self.transform_overrides.len() != data.constraints.len() {
            self.transform_overrides.resize(data.constraints.len(), None);
        }
        if self.path_overrides.len() != data.constraints.len() {
            self.path_overrides.resize(data.constraints.len(), None);
        }
        if self.physics_overrides.len() != data.constraints.len() {
            self.physics_overrides.resize(data.constraints.len(), None);
        }
        if self.draw_order.len() != data.slots.len() {
            self.draw_order = (0..data.slots.len()).collect();
        }
        if self.blend_pad_overrides.len() != data.blend_pads.len() {
            self.blend_pad_overrides.resize(data.blend_pads.len(), None);
        }
        if self.active_skin.is_some_and(|i| i >= data.skins.len()) {
            self.active_skin = None;
        }
        self.active_skins.retain(|&i| i < data.skins.len());
        if self.active_skins.is_empty()
            && let Some(s) = self.active_skin
        {
            self.active_skins.push(s);
        }
    }

    pub fn reset_to_setup_pose(&mut self, data: &SkeletonData) {
        self.refresh_skin_activity(data);
        self.local_poses.clear();
        for bone in &data.bones {
            self.local_poses.push(bone.setup);
        }
        self.slot_states.clear();
        for slot in &data.slots {
            self.slot_states.push(SlotState {
                color: slot.color,
                dark_color: slot.dark_color,
                visible: slot.visible,
                attachment_override: None,
                particle_rate_scale: 1.0,
                trail_active: true,
            });
        }
        for d in &mut self.slot_deforms {
            d.clear();
        }
        self.ik_overrides.clear();
        self.ik_overrides.resize(data.constraints.len(), None);
        self.transform_overrides.clear();
        self.transform_overrides.resize(data.constraints.len(), None);
        self.path_overrides.clear();
        self.path_overrides.resize(data.constraints.len(), None);
        self.physics_overrides.clear();
        self.physics_overrides.resize(data.constraints.len(), None);
        self.draw_order.clear();
        self.draw_order.extend(0..data.slots.len());
        self.sampled_blend_pads.clear();
        self.sampled_blend_pads.resize(data.blend_pads.len(), None);
    }

    // 返回指定插槽最近一帧渲染的拖尾样条点数
    pub fn active_trail_points(&self, slot_idx: usize) -> u32 {
        self.slot_trail_counts.get(slot_idx).copied().unwrap_or(0)
    }

    // 设置指定 2.5D 姿态混合盘的运行时覆写坐标（供 FFI、脚本或视线跟随调用）
    pub fn set_blend_pad_override(&mut self, data: &SkeletonData, pad_idx: usize, x: f32, y: f32) {
        if self.blend_pad_overrides.len() != data.blend_pads.len() {
            self.blend_pad_overrides.resize(data.blend_pads.len(), None);
        }
        if let Some(slot) = self.blend_pad_overrides.get_mut(pad_idx) {
            *slot = Some(Vec2::new(x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)));
        }
    }

    //累加宿主在骨架坐标系中的平移，供下次物理步与骨骼自身的运动一起求解。
    pub fn translate_physics(&mut self, dx: f32, dy: f32) -> bool {
        let pending = self.pending_physics_translation;
        let next = Vec2::new(pending.x + dx, pending.y + dy);
        if !next.x.is_finite() || !next.y.is_finite() {
            return false;
        }
        if self.physics_enabled {
            self.pending_physics_translation = next;
        }
        true
    }

    //重置全部物理约束的速度、滞后和未积分的宿主位移与旋转。
    pub fn reset_physics(&mut self) {
        self.pending_physics_translation = Vec2::ZERO;
        self.pending_physics_rotation = None;
        for st in &mut self.physics_states {
            *st = PhysicsState::default();
        }
    }

    // 将指定动画的物理模拟结果（含 2D 风向）烘焙写入骨骼关键帧轨道
    pub fn bake_physics_to_animation_with_dir(
        data: &mut SkeletonData,
        anim_index: usize,
        fps: u32,
        warmup_loops: u32,
        wind_offset: f32,
        wind_angle_deg: f32,
        gravity_scale: f32,
    ) -> Result<usize, String> {
        let Some(anim_dur) = data.animations.get(anim_index).map(|a| a.duration) else {
            return Err(format!("无效动画索引: {anim_index}"));
        };
        let duration = anim_dur.max(0.05);
        let fps = fps.clamp(6, 60);
        let frame_count = ((duration * fps as f32).round() as usize).max(2);
        let dt = duration / frame_count as f32;

        // 收集所有启用的物理约束所影响的骨骼及其启用通道
        let mut phys_bones: Vec<(usize, bool, bool, bool, bool)> = Vec::new();
        for c in &data.constraints {
            if let Constraint::Physics(p) = c
                && p.enabled
                && p.mix > 1e-4
                && p.bone_index < data.bones.len()
            {
                let has_t = p.translate_mix > 1e-4 || p.effective_y_mix() > 1e-4;
                let has_r = p.rotate_mix > 1e-4;
                let has_s = p.scale_x_mix > 1e-4;
                let has_sh = p.shear_x_mix > 1e-4;
                if let Some(entry) = phys_bones.iter_mut().find(|e| e.0 == p.bone_index) {
                    entry.1 |= has_t;
                    entry.2 |= has_r;
                    entry.3 |= has_s;
                    entry.4 |= has_sh;
                } else {
                    phys_bones.push((p.bone_index, has_t, has_r, has_s, has_sh));
                }
            }
        }
        if phys_bones.is_empty() {
            return Err("当前骨架没有启用的物理约束可烘焙".to_string());
        }

        let mut sim = SkeletonInstance::new(data);
        sim.physics_enabled = true;
        sim.physics_wind_offset = wind_offset;
        sim.physics_wind_angle_deg = wind_angle_deg;
        sim.physics_gravity_scale = gravity_scale;
        sim.set_animation(data, Some(anim_index), true);
        sim.evaluate_at(data, 0.0);

        // 预热若干圈循环，让弹簧摆锤进入稳定周期运动
        for _ in 0..warmup_loops.min(4) {
            for _ in 0..frame_count {
                sim.update(data, dt);
            }
        }

        let mut baked: Vec<(usize, Vec<BonePose>)> = phys_bones
            .iter()
            .map(|&(b, _, _, _, _)| (b, Vec::with_capacity(frame_count + 1)))
            .collect();

        for frame_i in 0..=frame_count {
            if frame_i > 0 {
                sim.update(data, dt);
            }
            for (slot_i, &(b, _, _, _, _)) in phys_bones.iter().enumerate() {
                baked[slot_i].1.push(sim.local_poses[b]);
            }
        }

        let anim = &mut data.animations[anim_index];
        for ((bone_idx, has_t, has_r, has_s, has_sh), (_, poses)) in phys_bones.iter().zip(baked) {
            let setup = data.bones[*bone_idx].setup;
            let track = match anim.bone_tracks.iter_mut().find(|t| t.bone_index == *bone_idx) {
                Some(t) => t,
                None => {
                    anim.bone_tracks.push(BoneTrack {
                        bone_index: *bone_idx,
                        ..Default::default()
                    });
                    anim.bone_tracks.last_mut().unwrap()
                }
            };
            if *has_t {
                track.translate.clear();
            }
            if *has_r {
                track.rotate.clear();
            }
            if *has_s {
                track.scale.clear();
            }
            if *has_sh {
                track.shear.clear();
            }

            for (fi, pose) in poses.into_iter().enumerate() {
                let t = fi as f32 / frame_count as f32 * duration;
                if *has_t {
                    track.translate.push(KeyframeVec2 {
                        time: t,
                        x: pose.x - setup.x,
                        y: pose.y - setup.y,
                        curve: Curve::Linear,
                    });
                }
                if *has_r {
                    track.rotate.push(KeyframeF32 {
                        time: t,
                        value: pose.rotation - setup.rotation,
                        curve: Curve::Linear,
                    });
                }
                if *has_s {
                    let sx = if setup.scale_x.abs() > 1e-5 { pose.scale_x / setup.scale_x } else { 1.0 };
                    let sy = if setup.scale_y.abs() > 1e-5 { pose.scale_y / setup.scale_y } else { 1.0 };
                    track.scale.push(KeyframeVec2 {
                        time: t,
                        x: sx,
                        y: sy,
                        curve: Curve::Linear,
                    });
                }
                if *has_sh {
                    track.shear.push(KeyframeVec2 {
                        time: t,
                        x: pose.shear_x - setup.shear_x,
                        y: pose.shear_y - setup.shear_y,
                        curve: Curve::Linear,
                    });
                }
            }
        }
        Ok(phys_bones.len())
    }

    // 切换当前整套皮肤（None 表示使用默认插槽附件）
    pub fn set_skin(&mut self, data: &SkeletonData, skin_index: Option<usize>) {
        self.active_skin = skin_index.filter(|&i| i < data.skins.len());
        self.active_skins.clear();
        if let Some(s) = self.active_skin {
            self.active_skins.push(s);
        }
        self.refresh_skin_activity(data);
    }

    // 批量设置多皮肤叠加列表（自动去重并过滤越界索引，后加入者优先级更高）
    pub fn set_skins(&mut self, data: &SkeletonData, skins: &[usize]) {
        self.active_skins.clear();
        for &s in skins {
            if s < data.skins.len() && !self.active_skins.contains(&s) {
                self.active_skins.push(s);
            }
        }
        self.active_skin = self.active_skins.last().copied();
        self.refresh_skin_activity(data);
    }

    // 开关叠加某一套皮肤
    pub fn toggle_skin(&mut self, data: &SkeletonData, skin_index: usize) {
        if skin_index >= data.skins.len() {
            return;
        }
        if let Some(pos) = self.active_skins.iter().position(|&s| s == skin_index) {
            self.active_skins.remove(pos);
        } else {
            self.active_skins.push(skin_index);
        }
        self.active_skin = self.active_skins.last().copied();
        self.refresh_skin_activity(data);
    }

    // 获取当前生效的皮肤叠加切片（兼容直接改写 active_skin 的调用方）
    pub fn effective_skins(&self) -> &[usize] {
        if self.active_skins.is_empty() {
            self.active_skin.as_slice()
        } else {
            &self.active_skins
        }
    }

    //一次计算当前皮肤启用的骨骼与约束，渲染和求解共用结果。
    fn refresh_skin_activity(&mut self, data: &SkeletonData) {
        let scoped = data.skins.iter().any(|skin| !skin.bones.is_empty() || !skin.constraints.is_empty());
        self.active_bones_mask.clear();
        self.active_constraints_mask.clear();
        if !scoped { return; }
        self.active_bones_mask.resize(data.bones.len(), true);
        self.active_constraints_mask.resize(data.constraints.len(), true);
        for (index, skin) in data.skins.iter().enumerate() {
            if self.effective_skins().contains(&index) { continue; }
            for &i in &skin.bones { if let Some(active) = self.active_bones_mask.get_mut(i) { *active = false; } }
            for &i in &skin.constraints { if let Some(active) = self.active_constraints_mask.get_mut(i) { *active = false; } }
        }
        for &index in &self.active_skins {
            if let Some(skin) = data.skins.get(index) {
                for &i in &skin.bones { if let Some(active) = self.active_bones_mask.get_mut(i) { *active = true; } }
                for &i in &skin.constraints { if let Some(active) = self.active_constraints_mask.get_mut(i) { *active = true; } }
            }
        }
        for &i in &data.update_order {
            if let Some(parent) = data.bones[i].parent {
                let parent_active = self.active_bones_mask[parent];
                self.active_bones_mask[i] &= parent_active;
            }
        }
    }

    //查询皮肤约束是否参与当前姿态求解。
    pub fn is_constraint_active(&self, data: &SkeletonData, index: usize) -> bool {
        index < data.constraints.len() && self.active_constraints_mask.get(index).copied().unwrap_or(true)
    }

    //查询当前皮肤是否启用该骨骼和父链。
    pub fn is_bone_active(&self, data: &SkeletonData, index: usize) -> bool {
        index < data.bones.len()
            && self.active_bones_mask.get(index).copied().unwrap_or(true)
            && !self.controls.ext.is_bone_hidden(index)
    }

    //链接网格没有自己的变形帧时，视口编辑和命中使用源插槽的位移。
    pub fn mesh_deforms(&self, mesh: &crate::MeshAttachment, slot: usize) -> &[Vec2] {
        let own = self.slot_deforms.get(slot).map(Vec::as_slice).unwrap_or_default();
        if own.is_empty() && let Some(link) = mesh.parent_mesh.as_ref().filter(|link| link.inherit_deform) {
            return self.slot_deforms.get(link.slot_index).map(Vec::as_slice).unwrap_or_default();
        }
        own
    }

    // 计算指定插槽上挂点附件的世界坐标与世界朝向（度）
    pub fn evaluate_point_world(&self, data: &SkeletonData, slot_idx: usize) -> Option<(Vec2, f32)> {
        let slot = data.slots.get(slot_idx)?;
        let &base_world = self.world_transforms.get(slot.bone_index)?;
        let bone_world = self.slot_world_transform(slot_idx, base_world);
        let Attachment::Point(pt) = self.resolve_attachment(data, slot_idx)? else {
            return None;
        };
        let world_pos = bone_world.transform_point(Vec2::new(pt.x, pt.y));
        let (sin, cos) = pt.rotation.to_radians().sin_cos();
        let world_rot = (bone_world.c * cos + bone_world.d * sin).atan2(bone_world.a * cos + bone_world.b * sin).to_degrees();
        Some((world_pos, world_rot))
    }

    // 计算指定插槽上碰撞框附件的世界坐标多边形顶点（含蒙皮权重与 FFD 变形）
    pub fn evaluate_bounding_box_world(&self, data: &SkeletonData, slot_idx: usize) -> Option<Vec<Vec2>> {
        let slot = data.slots.get(slot_idx)?;
        let &base_world = self.world_transforms.get(slot.bone_index)?;
        let bone_world = self.slot_world_transform(slot_idx, base_world);
        let Attachment::BoundingBox(bbox) = self.resolve_attachment(data, slot_idx)? else {
            return None;
        };
        let deforms = self.slot_deforms.get(slot_idx).map(Vec::as_slice).unwrap_or_default();
        Some(crate::deform::world_vertices(&bbox.polygon, &bbox.weights, deforms, &self.world_transforms, bone_world).collect())
    }

    // 检测世界坐标点是否落入指定插槽的碰撞框多边形内（射线奇偶法）
    pub fn hit_test_bounding_box(&self, data: &SkeletonData, slot_idx: usize, world_pt: Vec2) -> bool {
        let Some(poly) = self.evaluate_bounding_box_world(data, slot_idx) else {
            return false;
        };
        point_in_polygon(world_pt, &poly)
    }

    // 解析某插槽在附件轨道、多皮肤叠加与局部换装覆盖下实际生效的附件
    pub fn resolve_attachment<'a>(&'a self, data: &'a SkeletonData, slot_idx: usize) -> Option<&'a Attachment> {
        let slot = data.slots.get(slot_idx)?;
        if !self.is_bone_active(data, slot.bone_index) { return None; }
        resolve_attachment_parts(
            data,
            &self.attachment_index,
            self.effective_skins(),
            &self.skin_overrides,
            &self.slot_states,
            slot_idx,
        )
    }

    pub fn set_animation(&mut self, data: &SkeletonData, anim_index: Option<usize>, looping: bool) {
        self.set_track(data, 0, anim_index, looping, 1.0, 0.0);
    }

    pub fn set_track(
        &mut self,
        data: &SkeletonData,
        track_index: usize,
        anim_index: Option<usize>,
        looping: bool,
        alpha: f32,
        mix_duration: f32,
    ) {
        self.playback.queues.remove(&track_index);
        self.switch_track(data, track_index, anim_index, looping, alpha, mix_duration);
    }

    //切换当前条目，队列推进时保留后续动作。mix_duration < 0 时自动查默认混合表。
    pub(crate) fn switch_track(&mut self, data: &SkeletonData, track_index: usize,
        anim_index: Option<usize>, looping: bool, alpha: f32, mix_duration: f32) {
        let valid = anim_index.filter(|&i| i < data.animations.len());
        let prev = self.tracks.get(&track_index)
            .filter(|e| !e.empty)
            .map(|e| (e.anim_index, e.time));
        let eff_mix = self.resolve_mix_duration(prev.map(|(a, _)| a), valid, mix_duration).max(0.0);

        // 切主轨道动画且启用平滑混合时，零分配抓取当前真实渲染姿态作为过渡起点，避免连续切动作跳变或向装配姿态回弹
        if track_index == 0 {
            if eff_mix > 1e-4 && prev.is_some() && !self.local_poses.is_empty() && valid.is_some() {
                // 存在实例比例覆盖时抓取叠比例前的姿态，避免跨动作过渡期间重复放大或双重偏移
                let snapshot_poses = if self.controls.proportions.has_pose_overrides()
                    && self.pre_control_poses.len() == self.local_poses.len()
                {
                    &self.pre_control_poses
                } else {
                    &self.local_poses
                };
                capture_mix_snapshot(
                    &mut self.mix_snapshot,
                    snapshot_poses,
                    &self.slot_states,
                    &self.slot_deforms,
                    &self.ik_overrides,
                    &self.transform_overrides,
                    &self.path_overrides,
                    &self.physics_overrides,
                    &self.draw_order,
                );
            } else {
                self.mix_snapshot.valid = false;
            }
        }

        let retiring = self.retire_track(track_index, valid.is_some() && eff_mix > 0.0001);
        if let Some(anim_index) = valid {
            self.playback.next_id += 1;
            self.tracks.insert(track_index, TrackEntry {
                id: self.playback.next_id, speed: 1.0, start: 0.0, end: data.animations[anim_index].duration,
                completed: false, fresh: true, retiring,
                anim_index,
                empty: false,
                time: 0.0,
                looping,
                alpha: alpha.clamp(0.0, 1.0),
                mix_from: if eff_mix > 1e-4 { prev } else { None },
                mix_time: 0.0,
                mix_duration: eff_mix,
                hold_previous: false,
                event_threshold: 0.0,
                attachment_threshold: 0.5,
                draw_order_threshold: 0.5,
                shortest_rotation: true,
            });
            self.playback.pending.push(crate::playback::PlaybackEvent::new("start", track_index, &self.tracks[&track_index]));
        } else {
            self.tracks.remove(&track_index);
        }

        if track_index == 0 {
            if self.current_animation != valid || self.time > 0.0 {
                for sim in &mut self.particle_sims {
                    sim.clear();
                }
            }
            self.current_animation = valid;
            self.time = 0.0;
            self.looping = looping;
        }
    }

    //将指定轨道平滑淡出清空（回落到下层轨道或装配姿态）
    pub(crate) fn switch_empty_track(&mut self, data: &SkeletonData, track_index: usize, mix_duration: f32) {
        let Some(cur) = self.tracks.get(&track_index) else {
            return;
        };
        if cur.empty {
            return;
        }
        let prev = (cur.anim_index, cur.time);
        let prev_alpha = cur.alpha;
        let eff_mix = self.resolve_mix_duration(Some(prev.0), None, mix_duration).max(0.0);
        if eff_mix <= 1e-4 {
            self.switch_track(data, track_index, None, false, 1.0, 0.0);
            return;
        }
        if track_index == 0 && !self.local_poses.is_empty() {
            let snapshot_poses = if self.controls.proportions.has_pose_overrides()
                && self.pre_control_poses.len() == self.local_poses.len()
            {
                &self.pre_control_poses
            } else {
                &self.local_poses
            };
            capture_mix_snapshot(
                &mut self.mix_snapshot,
                snapshot_poses,
                &self.slot_states,
                &self.slot_deforms,
                &self.ik_overrides,
                &self.transform_overrides,
                &self.path_overrides,
                &self.physics_overrides,
                &self.draw_order,
            );
        }
        let retiring = self.retire_track(track_index, true);
        self.playback.next_id += 1;
        self.tracks.insert(track_index, TrackEntry {
            id: self.playback.next_id,
            speed: 1.0,
            start: 0.0,
            end: 0.0,
            completed: true,
            fresh: false,
            retiring,
            anim_index: prev.0,
            empty: true,
            time: 0.0,
            looping: false,
            alpha: prev_alpha,
            mix_from: Some(prev),
            mix_time: 0.0,
            mix_duration: eff_mix,
            hold_previous: false,
            event_threshold: 0.0,
            attachment_threshold: 0.5,
            draw_order_threshold: 0.5,
            shortest_rotation: true,
        });
    }

    //记录宿主在角色空间指定的位置和朝向，取消某一通道后该通道继续由动画控制。
    pub fn set_bone_target(&mut self, bone: usize, flags: u32, position: Vec2, angle: f32) -> bool {
        if bone >= self.world_transforms.len() || flags & !3 != 0
            || (flags & 1 != 0 && !(position.x.is_finite() && position.y.is_finite()))
            || (flags & 2 != 0 && !angle.is_finite()) { return false; }
        if flags != 0 {
            self.bone_targets.resize(self.world_transforms.len(), None);
            self.bone_targets[bone] = Some((position, angle, flags));
        } else if let Some(target) = self.bone_targets.get_mut(bone) { *target = None; }
        true
    }

    //只在当前实例选择武器附件，空名隐藏原图，清除后继续采样插槽动画。
    pub fn set_slot_attachment(&mut self, data: &SkeletonData, slot: usize, name: Option<&str>) -> bool {
        if slot >= data.slots.len() { return false; }
        match name {
            None => { self.slot_equipment.remove(&slot); }
            Some("") => { self.slot_equipment.insert(slot, None); }
            Some(name) => {
                let choice = Some(name.to_owned());
                if data.attachment_location_for_skins(slot, self.effective_skins(), Some(&choice)).is_none() { return false; }
                self.slot_equipment.insert(slot, choice);
            }
        }
        true
    }

    // 为指定插槽绑定自定义材质 ID（0 恢复默认材质；非零值在下次构建渲染批次时自动拆批）
    pub fn set_slot_material(&mut self, slot_index: usize, material_id: u32) -> bool {
        if slot_index >= self.slot_states.len() {
            return false;
        }
        if material_id == 0 {
            self.slot_material_ids.remove(&slot_index);
        } else {
            self.slot_material_ids.insert(slot_index, material_id);
        }
        true
    }

    // 按插槽名称绑定自定义材质 ID（0 恢复默认材质）
    pub fn set_slot_material_by_name(&mut self, data: &SkeletonData, slot_name: &str, material_id: u32) -> bool {
        let Some(slot_index) = data.slots.iter().position(|s| s.name == slot_name) else {
            return false;
        };
        self.set_slot_material(slot_index, material_id)
    }

    // 清除全部插槽的自定义材质覆盖
    pub fn clear_slot_materials(&mut self) {
        self.slot_material_ids.clear();
    }

    // 查询指定插槽当前绑定的自定义材质 ID（0 表示默认材质）
    pub fn slot_material(&self, slot_index: usize) -> u32 {
        self.slot_material_ids.get(&slot_index).copied().unwrap_or(0)
    }

    // 查询指定绘制批次对应的自定义材质 ID（0 表示默认材质）
    pub fn command_material(&self, cmd_index: usize) -> u32 {
        self.command_material_ids.get(cmd_index).copied().unwrap_or(0)
    }

    //各轨道共用分段时钟，跨过队列边界的剩余时间继续交给下一动作。
    pub fn update(&mut self, data: &SkeletonData, dt: f32) {
        let has_timed_anim = self
            .current_animation
            .and_then(|i| data.animations.get(i))
            .is_some_and(|a| a.duration > 1e-4);
        if has_timed_anim {
            self.particle_preview_time_offset = 0.0;
        } else if dt.is_finite() && dt > 0.0 {
            self.particle_preview_time_offset =
                (self.particle_preview_time_offset + dt.clamp(0.0, 0.1)) % 3600.0;
        }
        self.advance_playback(data, dt);
    }

    // 在冻结骨骼姿态与时间轴的前提下，独立推进粒子预览（同时驱动世界空间与局部空间粒子）
    pub fn step_particles_preview(&mut self, data: &SkeletonData, dt: f32) {
        let step = dt.clamp(0.0, 0.1);
        if step <= 0.0 {
            return;
        }
        self.particle_preview_time_offset = (self.particle_preview_time_offset + step) % 3600.0;
        self.step_world_particles(data, step);
    }

    // 查询指定插槽在最近一帧渲染中的实时活跃粒子数
    pub fn active_particle_count(&self, slot_idx: usize) -> u32 {
        self.slot_particle_counts.get(slot_idx).copied().unwrap_or(0)
    }

    // 在保持物理与世界空间粒子池预热状态的前提下对齐到指定时刻（供循环导出预热后复位到首帧）
    pub fn evaluate_at_preserving_sim(&mut self, data: &SkeletonData, time: f32) {
        self.particle_preview_time_offset = 0.0;
        self.last_dt = 0.0;
        self.time = time.max(0.0);
        self.mix_snapshot.valid = false;
        if let Some(t0) = self.tracks.get_mut(&0) {
            t0.time = self.time;
            t0.mix_from = None;
            t0.fresh = false;
            t0.completed = false;
            if let Some(old) = t0.retiring.take() { crate::playback::finish(old, &mut self.playback.pending); }
            if let Some(q) = self.playback.queues.get_mut(&0) { q.retime(Some(t0)); }
        }
        for sim in &mut self.particle_sims {
            sim.last_time = self.time;
        }
        self.apply_animation(data);
        self.update_world_transforms_with_dt(data, 0.0);
    }

    pub fn evaluate_at(&mut self, data: &SkeletonData, time: f32) {
        self.particle_preview_time_offset = 0.0;
        self.last_dt = 0.0;
        self.time = time.max(0.0);
        self.mix_snapshot.valid = false;
        if let Some(t0) = self.tracks.get_mut(&0) {
            t0.time = self.time;
            t0.mix_from = None;
            t0.fresh = false;
            t0.completed = false;
            if let Some(old) = t0.retiring.take() { crate::playback::finish(old, &mut self.playback.pending); }
            if let Some(q) = self.playback.queues.get_mut(&0) { q.retime(Some(t0)); }
        }
        self.apply_animation(data);
        self.update_world_transforms_with_dt(data, 0.0);
    }

    pub fn apply_animation(&mut self, data: &SkeletonData) {
        self.sync_layout(data);
        self.reset_to_setup_pose(data);

        if let Some(anim_idx) = self.current_animation
            && !self.tracks.get(&0).is_some_and(|t| t.empty)
        {
            let track = self.tracks.entry(0).or_insert(TrackEntry {
                id: 0, speed: 1.0, start: 0.0, end: data.animations.get(anim_idx).map_or(0.0, |anim| anim.duration),
                completed: false, fresh: false, retiring: None,
                anim_index: anim_idx, empty: false, time: self.time, looping: self.looping,
                alpha: 1.0, mix_from: None, mix_time: 0.0, mix_duration: 0.0,
                hold_previous: false, event_threshold: 0.0, attachment_threshold: 0.5,
                draw_order_threshold: 0.5, shortest_rotation: true,
            });
            track.anim_index = anim_idx;
            track.time = self.time;
            track.looping = self.looping;
        }

        for (&track_idx, entry) in &self.tracks {
            if entry.alpha <= 1e-4 {
                continue;
            }
            let track_mask = self.controls.ext.track_masks.get(&track_idx);
            let opts = AnimApplyOpts {
                attachment_threshold: entry.attachment_threshold,
                draw_order_threshold: entry.draw_order_threshold,
                shortest_rotation: entry.shortest_rotation,
            };
            if track_idx == 0
                && entry.mix_from.is_some()
                && entry.mix_duration > 1e-4
                && self.mix_snapshot.valid
            {
                let raw_mix = (entry.mix_time / entry.mix_duration).clamp(0.0, 1.0);
                let smooth_mix = raw_mix * raw_mix * (3.0 - 2.0 * raw_mix);
                let eff_skins = if self.active_skins.is_empty() {
                    self.active_skin.as_slice()
                } else {
                    self.active_skins.as_slice()
                };
                if !entry.empty
                    && let Some(to_anim) = data.animations.get(entry.anim_index)
                {
                    apply_single_anim_opts(
                        data, to_anim, entry.time, entry.alpha, eff_skins, track_mask, opts,
                        &mut self.local_poses, &mut self.slot_states, &mut self.slot_deforms,
                        &mut self.ik_overrides, &mut self.transform_overrides, &mut self.path_overrides,
                        &mut self.physics_overrides, &mut self.draw_order,
                    );
                    sample_blend_pad_tracks(data, to_anim, entry.time, entry.alpha, &mut self.sampled_blend_pads);
                }
                blend_from_snapshot(
                    data,
                    &self.mix_snapshot,
                    smooth_mix,
                    &mut self.local_poses,
                    &mut self.slot_states,
                    &mut self.slot_deforms,
                    &mut self.ik_overrides,
                    &mut self.transform_overrides,
                    &mut self.path_overrides,
                    &mut self.physics_overrides,
                    &mut self.draw_order,
                );
            } else if let Some((from_idx, from_time)) = entry.mix_from
                && entry.mix_duration > 1e-4
                && let Some(from_anim) = data.animations.get(from_idx)
            {
                let raw_mix = (entry.mix_time / entry.mix_duration).clamp(0.0, 1.0);
                let smooth_mix = raw_mix * raw_mix * (3.0 - 2.0 * raw_mix);
                let eff_skins = if self.active_skins.is_empty() {
                    self.active_skin.as_slice()
                } else {
                    self.active_skins.as_slice()
                };
                if entry.empty {
                    // 空轨平滑淡出：按 (1 - smooth_mix) 逐步减弱旧轨道对下层的影响
                    let fade_alpha = entry.alpha * (1.0 - smooth_mix);
                    if fade_alpha > 1e-4 {
                        apply_single_anim_opts(
                            data, from_anim, from_time, fade_alpha, eff_skins, track_mask, opts,
                            &mut self.local_poses, &mut self.slot_states, &mut self.slot_deforms,
                            &mut self.ik_overrides, &mut self.transform_overrides, &mut self.path_overrides,
                            &mut self.physics_overrides, &mut self.draw_order,
                        );
                        sample_blend_pad_tracks(data, from_anim, from_time, fade_alpha, &mut self.sampled_blend_pads);
                    }
                } else {
                    let is_additive = track_mask.is_some_and(|m| m.blend_mode == crate::runtime_ext::TrackBlendMode::Additive);
                    let from_alpha = if is_additive || !entry.hold_previous {
                        entry.alpha * (1.0 - smooth_mix)
                    } else {
                        entry.alpha
                    };
                    if from_alpha > 1e-4 {
                        apply_single_anim_opts(
                            data, from_anim, from_time, from_alpha, eff_skins, track_mask, opts,
                            &mut self.local_poses, &mut self.slot_states, &mut self.slot_deforms,
                            &mut self.ik_overrides, &mut self.transform_overrides, &mut self.path_overrides,
                            &mut self.physics_overrides, &mut self.draw_order,
                        );
                        sample_blend_pad_tracks(data, from_anim, from_time, from_alpha, &mut self.sampled_blend_pads);
                    }
                    if let Some(to_anim) = data.animations.get(entry.anim_index) {
                        apply_single_anim_opts(
                            data, to_anim, entry.time, entry.alpha * smooth_mix, eff_skins, track_mask, opts,
                            &mut self.local_poses, &mut self.slot_states, &mut self.slot_deforms,
                            &mut self.ik_overrides, &mut self.transform_overrides, &mut self.path_overrides,
                            &mut self.physics_overrides, &mut self.draw_order,
                        );
                        sample_blend_pad_tracks(data, to_anim, entry.time, entry.alpha * smooth_mix, &mut self.sampled_blend_pads);
                    }
                }
            } else if !entry.empty
                && let Some(anim) = data.animations.get(entry.anim_index)
            {
                let eff_skins = if self.active_skins.is_empty() {
                    self.active_skin.as_slice()
                } else {
                    self.active_skins.as_slice()
                };
                apply_single_anim_opts(
                    data, anim, entry.time, entry.alpha, eff_skins, track_mask, opts,
                    &mut self.local_poses, &mut self.slot_states, &mut self.slot_deforms,
                    &mut self.ik_overrides, &mut self.transform_overrides, &mut self.path_overrides,
                    &mut self.physics_overrides, &mut self.draw_order,
                );
                sample_blend_pad_tracks(data, anim, entry.time, entry.alpha, &mut self.sampled_blend_pads);
            }
        }

        let skins = if self.active_skins.is_empty() { self.active_skin.as_slice() } else { &self.active_skins };
        for (&slot, choice) in &self.slot_equipment {
            if let Some(state) = self.slot_states.get_mut(slot) {
                let old = data.attachment_location_for_skins(slot, skins, state.attachment_override.as_ref());
                let new = data.attachment_location_for_skins(slot, skins, Some(choice));
                if old != new { self.slot_deforms[slot].clear(); }
                state.attachment_override = Some(choice.clone());
            }
        }
        apply_slider_constraints(data, self);
        if !data.blend_pads.is_empty() {
            for (sampled, manual) in self.sampled_blend_pads.iter_mut().zip(&self.blend_pad_overrides) {
                if manual.is_some() { *sampled = *manual; }
            }
            crate::blend_pad::apply_blend_pads(
                &data.blend_pads,
                &self.sampled_blend_pads,
                &mut self.local_poses,
                &mut self.slot_deforms,
                &mut self.draw_order,
                data.slots.len(),
            );
        }
        if self.controls.proportions.has_pose_overrides() {
            self.pre_control_poses.clone_from(&self.local_poses);
        } else {
            self.pre_control_poses.clear();
        }
        self.apply_instance_controls(data);
        if let Some(facing) = self.state_machine_rt.facing_x
            && let Some(root) = self.local_poses.first_mut()
        {
            root.scale_x = root.scale_x.abs().copysign(f32::from(facing));
        }
        // 独立的整角色水平/垂直翻转开关（作用于全部根骨，独立于状态机朝向）
        if self.controls.ext.flip_x || self.controls.ext.flip_y {
            for (i, bone) in data.bones.iter().enumerate() {
                if bone.parent.is_none()
                    && let Some(pose) = self.local_poses.get_mut(i)
                {
                    if self.controls.ext.flip_x {
                        pose.x = -pose.x;
                        pose.scale_x = -pose.scale_x;
                    }
                    if self.controls.ext.flip_y {
                        pose.y = -pose.y;
                        pose.scale_y = -pose.scale_y;
                    }
                }
            }
        }
    }

    //编辑和打键从约束前的姿态开始，显示网格和烘焙仍读取求解结果。
    pub fn input_poses(&self) -> &[BonePose] {
        if self.input_poses.is_empty() { &self.local_poses } else { &self.input_poses }
    }

    pub fn update_world_transforms(&mut self, data: &SkeletonData) {
        self.update_world_transforms_with_dt(data, 0.0);
    }

    pub fn update_world_transforms_with_dt(&mut self, data: &SkeletonData, dt: f32) {
        self.sync_layout(data);
        if data.constraints.is_empty() {
            self.input_poses.clear();
        } else {
            self.input_poses.clone_from(&self.local_poses);
        }
        for &bone_idx in &data.update_order {
            update_single_bone_world(data, self, bone_idx);
        }
        self.apply_bone_aims(data, dt);
        if !data.constraints.is_empty() {
            apply_world_constraints(data, self, dt);
        }
        if dt > crate::constraints::MIN_PHYSICS_DT {
            self.pending_physics_translation = Vec2::ZERO;
            self.pending_physics_rotation = None;
        }
        self.step_world_particles(data, dt);
        self.step_world_trails(data, dt);
    }

    // 单趟按需推进全部动态刀光与丝带拖尾（无拖尾骨架零开销快速跳过）
    fn step_world_trails(&mut self, data: &SkeletonData, dt: f32) {
        if !self.attachment_index.trails && !self.skin_overrides.iter().any(|(_, a)| matches!(a, Attachment::Trail(_))) {
            return;
        }
        let eff_skins = if self.active_skins.is_empty() {
            self.active_skin.as_slice()
        } else {
            self.active_skins.as_slice()
        };
        let has_skins_or_overrides = !eff_skins.is_empty() || !self.skin_overrides.is_empty();
        let cur_t = self.time;

        for (slot_idx, slot) in data.slots.iter().enumerate() {
            if !has_skins_or_overrides
                && slot.extra_attachments.is_empty()
                && !matches!(slot.attachment, Some(Attachment::Trail(_)))
            {
                continue;
            }
            let Some(Attachment::Trail(trail)) = resolve_attachment_parts(
                data,
                &self.attachment_index,
                eff_skins,
                &self.skin_overrides,
                &self.slot_states,
                slot_idx,
            ) else {
                continue;
            };
            let Some(&base_world) = self.world_transforms.get(slot.bone_index) else {
                continue;
            };
            let bone_world = self.slot_world_transform(slot_idx, base_world);
            if self.trail_sims.len() != data.slots.len() {
                self.trail_sims.resize_with(data.slots.len(), Default::default);
            }
            let st = self.slot_states.get(slot_idx);
            let visible = st.map_or(slot.visible, |s| s.visible)
                && self.active_bones_mask.get(slot.bone_index).copied().unwrap_or(true)
                && !self.controls.ext.is_bone_hidden(slot.bone_index);
            let active = visible && st.map_or(true, |s| s.trail_active);
            let sim = &mut self.trail_sims[slot_idx];
            let eff_dt = if dt > 0.0 {
                dt
            } else if cur_t > sim.last_anim_time {
                (cur_t - sim.last_anim_time).min(0.1)
            } else if cur_t + 1e-3 < sim.last_anim_time {
                -1.0
            } else {
                0.0
            };
            if eff_dt != 0.0 || sim.samples.is_empty() {
                sim.step(trail, bone_world, eff_dt, active, cur_t);
            }
        }
    }

    // 单趟按需推进全部处于世界空间模式下的粒子发射器（无粒子骨架快速跳过，零额外遍历）
    fn step_world_particles(&mut self, data: &SkeletonData, dt: f32) {
        if !self.attachment_index.particles && !self.skin_overrides.iter().any(|(_, a)| matches!(a, Attachment::Particle(_))) {
            return;
        }
        let eff_skins = if self.active_skins.is_empty() {
            self.active_skin.as_slice()
        } else {
            self.active_skins.as_slice()
        };
        let has_skins_or_overrides = !eff_skins.is_empty() || !self.skin_overrides.is_empty();
        let anim_opt = self.current_animation.and_then(|ai| data.animations.get(ai));
        let cur_t = self.time;

        for (slot_idx, slot) in data.slots.iter().enumerate() {
            // 绝大多数骨架不含粒子：无皮肤/切换覆写且默认附件非粒子时直接 O(1) 跳过
            if !has_skins_or_overrides
                && slot.extra_attachments.is_empty()
                && !matches!(slot.attachment, Some(Attachment::Particle(_)))
            {
                continue;
            }
            let Some(Attachment::Particle(ptl)) = resolve_attachment_parts(
                data,
                &self.attachment_index,
                eff_skins,
                &self.skin_overrides,
                &self.slot_states,
                slot_idx,
            ) else {
                continue;
            };
            if !ptl.world_space {
                if let Some(sim) = self.particle_sims.get_mut(slot_idx) {
                    sim.advance_local_bursts(ptl, dt);
                }
                continue;
            }
            let Some(&base_world) = self.world_transforms.get(slot.bone_index) else {
                continue;
            };
            let bone_world = self.slot_world_transform(slot_idx, base_world);
            if self.particle_sims.len() != data.slots.len() {
                self.particle_sims.resize_with(data.slots.len(), Default::default);
            }
            let st = self.slot_states.get(slot_idx);
            let visible = st.map_or(slot.visible, |s| s.visible)
                && self.active_bones_mask.get(slot.bone_index).copied().unwrap_or(true)
                && !self.controls.ext.is_bone_hidden(slot.bone_index);
            let rate_scale = st.map_or(1.0, |s| s.particle_rate_scale);
            let sim = &mut self.particle_sims[slot_idx];
            let prev_t = sim.last_time;
            let eff_dt = if dt > 0.0 { dt } else { cur_t - prev_t };
            let loop_wrapped = dt > 0.0 && sim.initialized && cur_t < prev_t;

            let mut burst_n = self
                .controls
                .ext
                .pending_particle_bursts
                .remove(&slot_idx)
                .unwrap_or(0);
            if let Some(anim) = anim_opt
                && let Some(pt) = anim.particle_tracks.iter().find(|t| t.slot_index == slot_idx)
                && (!sim.initialized || eff_dt > 0.0 || (cur_t == 0.0 && prev_t > 0.0))
            {
                for kf in &pt.burst {
                    //初始求值与回到起点只触发一次零时刻键，重复刷新不再触发。
                    let hit = if !sim.initialized {
                        kf.time >= 0.0 && kf.time <= cur_t && (dt > 0.0 || kf.time == cur_t)
                    } else if !loop_wrapped && cur_t == 0.0 && prev_t > 0.0 {
                        kf.time == 0.0
                    } else if loop_wrapped {
                        kf.time > prev_t || kf.time <= cur_t
                    } else {
                        kf.time > prev_t && kf.time <= cur_t
                    };
                    if hit {
                        burst_n = burst_n.saturating_add(kf.value.round().max(0.0) as u32);
                    }
                }
            }

            let ew = ptl.emitter_world(bone_world);
            sim.step(ptl, ew, cur_t, eff_dt, rate_scale, burst_n, loop_wrapped, visible);
        }
    }
}

pub(crate) fn update_single_bone_world(data: &SkeletonData, instance: &mut SkeletonInstance, bone_idx: usize) {
    let bone = &data.bones[bone_idx];
    let p = instance.local_poses[bone_idx];
    let local = Affine2D::from_trs_shear(p.x, p.y, p.rotation, p.scale_x, p.scale_y, p.shear_x, p.shear_y);
    let mut world = match bone.parent {
        None => local,
        Some(parent_idx) => combine_with_inherit(instance.world_transforms[parent_idx], local, p, bone.inherit),
    };
    if let Some(Some((position, angle, flags))) = instance.bone_targets.get(bone_idx) {
        if flags & 1 != 0 { world.tx = position.x; world.ty = position.y; }
        if flags & 2 != 0 {
            //旋转整个仿射基，保留镜像、缩放和斜切。
            let (sin, cos) = (angle - world.world_rotation_deg()).to_radians().sin_cos();
            (world.a, world.c) = (cos * world.a - sin * world.c, sin * world.a + cos * world.c);
            (world.b, world.d) = (cos * world.b - sin * world.d, sin * world.b + cos * world.d);
        }
    }
    instance.world_transforms[bone_idx] = world;
}

// 仅刷新受约束骨骼及其后代的世界矩阵（通过 CSR 后代索引实现 O(子树大小) 零分配刷新）
pub(crate) fn update_bone_subtree_world(data: &SkeletonData, instance: &mut SkeletonInstance, root_bone: usize) {
    if root_bone >= data.bones.len() {
        return;
    }
    update_single_bone_world(data, instance, root_bone);
    update_bone_descendants_world(data, instance, root_bone);
}

// 仅刷新指定骨骼的后代世界矩阵（保留该骨骼已直接修改的世界矩阵）
pub(crate) fn update_bone_descendants_world(data: &SkeletonData, instance: &mut SkeletonInstance, root_bone: usize) {
    let Some(&(start, end)) = instance.desc_offsets.get(root_bone) else { return; };
    for pos in start..end {
        let b = instance.desc_indices[pos] as usize;
        update_single_bone_world(data, instance, b);
    }
}

// 根据骨骼列表的装配姿态计算世界变换矩阵（遵循各骨骼的父子继承模式）
pub fn compute_setup_worlds(bones: &[BoneData]) -> Vec<Affine2D> {
    let n = bones.len();
    let mut worlds = vec![Affine2D::IDENTITY; n];
    let mut state = vec![0u8; n];
    let mut chain = Vec::new();
    for start in 0..n {
        let mut idx = start;
        while state[idx] == 0 {
            state[idx] = 1;
            chain.push(idx);
            let Some(parent) = bones[idx].parent.filter(|&p| p < n) else { break };
            idx = parent;
        }
        //沿父链回填矩阵，未编译的数据遇到环或无效父级时从局部姿态开始。
        while let Some(idx) = chain.pop() {
            let bone = &bones[idx];
            let p = bone.setup;
            let local = Affine2D::from_trs_shear(p.x, p.y, p.rotation, p.scale_x, p.scale_y, p.shear_x, p.shear_y);
            worlds[idx] = match bone.parent {
                Some(parent) if state.get(parent) == Some(&2) => combine_with_inherit(worlds[parent], local, p, bone.inherit),
                _ => local,
            };
            state[idx] = 2;
        }
    }
    worlds
}

fn combine_with_inherit(parent: Affine2D, local: Affine2D, pose: BonePose, inherit: InheritMode) -> Affine2D {
    match inherit {
        InheritMode::Normal => parent.mul(local),
        InheritMode::OnlyTranslation => {
            let origin = parent.transform_point(Vec2::new(pose.x, pose.y));
            Affine2D::from_trs_shear(origin.x, origin.y, pose.rotation, pose.scale_x, pose.scale_y, pose.shear_x, pose.shear_y)
        }
        InheritMode::NoRotation => {
            let origin = parent.transform_point(Vec2::new(pose.x, pose.y));
            let psx = (parent.a * parent.a + parent.c * parent.c).sqrt();
            let psy = (parent.b * parent.b + parent.d * parent.d).sqrt();
            Affine2D::from_trs_shear(origin.x, origin.y, pose.rotation, pose.scale_x * psx, pose.scale_y * psy, pose.shear_x, pose.shear_y)
        }
        InheritMode::NoScale => {
            // 保留父骨旋转与镜像反射，但剥离缩放幅度
            let origin = parent.transform_point(Vec2::new(pose.x, pose.y));
            let parent_rot = parent.world_rotation_deg();
            let det = parent.a * parent.d - parent.b * parent.c;
            let refl = if det < 0.0 { -1.0 } else { 1.0 };
            let basis = Affine2D::from_trs(origin.x, origin.y, parent_rot, 1.0, refl);
            let child = Affine2D::from_trs_shear(0.0, 0.0, pose.rotation, pose.scale_x, pose.scale_y, pose.shear_x, pose.shear_y);
            basis.mul(child)
        }
        InheritMode::NoScaleOrReflection => {
            // 仅继承父骨位置与纯旋转，完全剥离缩放与左右/上下镜像（适合翻转时保持徽章文字正向）
            let origin = parent.transform_point(Vec2::new(pose.x, pose.y));
            let parent_rot = parent.world_rotation_deg();
            Affine2D::from_trs_shear(origin.x, origin.y, parent_rot + pose.rotation, pose.scale_x, pose.scale_y, pose.shear_x, pose.shear_y)
        }
    }
}

// 从动画轨道采样 2.5D 姿态混合盘 XY 坐标覆盖值
fn sample_blend_pad_tracks(
    data: &SkeletonData,
    anim: &Animation,
    time: f32,
    alpha: f32,
    overrides: &mut [Option<Vec2>],
) {
    for bt in &anim.blend_pad_tracks {
        if bt.pad_index >= overrides.len() {
            continue;
        }
        if let Some(xy) = sample_vec2(&bt.xy, time) {
            let cur = overrides[bt.pad_index].unwrap_or_else(|| {
                data.blend_pads
                    .get(bt.pad_index)
                    .map_or(Vec2::ZERO, |p| Vec2::new(p.x, p.y))
            });
            overrides[bt.pad_index] = Some(cur.lerp(xy, alpha));
        }
    }
}

#[derive(Clone, Copy)]
struct AnimApplyOpts {
    attachment_threshold: f32,
    draw_order_threshold: f32,
    shortest_rotation: bool,
}

impl Default for AnimApplyOpts {
    fn default() -> Self {
        Self {
            attachment_threshold: 0.5,
            draw_order_threshold: 0.5,
            shortest_rotation: true,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_single_anim(
    data: &SkeletonData,
    anim: &Animation,
    time: f32,
    alpha: f32,
    active_skins: &[usize],
    mask: Option<&crate::runtime_ext::TrackMask>,
    local_poses: &mut [BonePose],
    slot_states: &mut [SlotState],
    slot_deforms: &mut [Vec<Vec2>],
    ik_overrides: &mut [Option<(f32, f32, bool, bool, bool)>],
    transform_overrides: &mut [Option<(f32, f32, f32, f32)>],
    path_overrides: &mut [Option<PathOverride>],
    physics_overrides: &mut [Option<PhysicsOverride>],
    draw_order: &mut Vec<usize>,
) {
    apply_single_anim_opts(
        data, anim, time, alpha, active_skins, mask, AnimApplyOpts::default(),
        local_poses, slot_states, slot_deforms, ik_overrides, transform_overrides,
        path_overrides, physics_overrides, draw_order,
    );
}

#[allow(clippy::too_many_arguments)]
fn apply_single_anim_opts(
    data: &SkeletonData,
    anim: &Animation,
    time: f32,
    alpha: f32,
    active_skins: &[usize],
    mask: Option<&crate::runtime_ext::TrackMask>,
    opts: AnimApplyOpts,
    local_poses: &mut [BonePose],
    slot_states: &mut [SlotState],
    slot_deforms: &mut [Vec<Vec2>],
    ik_overrides: &mut [Option<(f32, f32, bool, bool, bool)>],
    transform_overrides: &mut [Option<(f32, f32, f32, f32)>],
    path_overrides: &mut [Option<PathOverride>],
    physics_overrides: &mut [Option<PhysicsOverride>],
    draw_order: &mut Vec<usize>,
) {
    let additive = mask.is_some_and(|m| m.blend_mode == crate::runtime_ext::TrackBlendMode::Additive);
    let slot_allowed = |slot_idx: usize| -> bool {
        let Some(m) = mask else { return true };
        if m.bones.is_empty() {
            return true;
        }
        data.slots
            .get(slot_idx)
            .is_some_and(|s| m.allows_bone(s.bone_index))
    };

    for track in &anim.bone_tracks {
        if track.bone_index >= local_poses.len()
            || mask.is_some_and(|m| !m.allows_bone(track.bone_index))
        {
            continue;
        }
        let setup = data.bones[track.bone_index].setup;
        let mut dx = 0.0_f32;
        let mut dy = 0.0_f32;
        if track.has_separate_translate() {
            if let Some(v) = sample_f32(&track.translate_x, time) {
                dx = v;
            }
            if let Some(v) = sample_f32(&track.translate_y, time) {
                dy = v;
            }
        } else if let Some(delta) = sample_vec2(&track.translate, time) {
            dx = delta.x;
            dy = delta.y;
        }
        let drot = sample_f32(&track.rotate, time).unwrap_or(0.0);
        let mut sx = 1.0_f32;
        let mut sy = 1.0_f32;
        if track.has_separate_scale() {
            if let Some(v) = sample_f32(&track.scale_x, time) {
                sx = v;
            }
            if let Some(v) = sample_f32(&track.scale_y, time) {
                sy = v;
            }
        } else if let Some(mul_scale) = sample_vec2(&track.scale, time) {
            sx = mul_scale.x;
            sy = mul_scale.y;
        }
        let mut shx = 0.0_f32;
        let mut shy = 0.0_f32;
        if track.has_separate_shear() {
            if let Some(v) = sample_f32(&track.shear_x, time) {
                shx = v;
            }
            if let Some(v) = sample_f32(&track.shear_y, time) {
                shy = v;
            }
        } else if let Some(delta_shear) = sample_vec2(&track.shear, time) {
            shx = delta_shear.x;
            shy = delta_shear.y;
        }
        if additive {
            let p = &mut local_poses[track.bone_index];
            p.x += dx * alpha;
            p.y += dy * alpha;
            p.rotation += drot * alpha;
            p.scale_x *= 1.0 + (sx - 1.0) * alpha;
            p.scale_y *= 1.0 + (sy - 1.0) * alpha;
            p.shear_x += shx * alpha;
            p.shear_y += shy * alpha;
        } else {
            let target = BonePose {
                x: setup.x + dx,
                y: setup.y + dy,
                rotation: setup.rotation + drot,
                scale_x: setup.scale_x * sx,
                scale_y: setup.scale_y * sy,
                shear_x: setup.shear_x + shx,
                shear_y: setup.shear_y + shy,
            };
            local_poses[track.bone_index] =
                local_poses[track.bone_index].lerp_with_mode(target, alpha, opts.shortest_rotation);
        }
    }

    for st in &anim.slot_tracks {
        if st.slot_index >= slot_states.len() || !slot_allowed(st.slot_index) {
            continue;
        }
        if let Some(col) = sample_color(&st.color, time) {
            slot_states[st.slot_index].color = slot_states[st.slot_index].color.lerp(col, alpha);
        }
        if let Some(dark) = sample_color(&st.dark_color, time) {
            slot_states[st.slot_index].dark_color =
                slot_states[st.slot_index].dark_color.lerp(dark, alpha);
        }
        if alpha >= opts.attachment_threshold && let Some(vis) = sample_bool(&st.visible, time) {
            slot_states[st.slot_index].visible = vis;
        }
        if alpha >= opts.attachment_threshold && let Some(att_opt) = sample_attachment(&st.attachment, time) {
            slot_states[st.slot_index].visible = att_opt.is_some();
            slot_states[st.slot_index].attachment_override = Some(att_opt.map(str::to_owned));
        }
    }

    for ik_t in &anim.ik_tracks {
        if ik_t.constraint_index >= ik_overrides.len() {
            continue;
        }
        if let Some((mix, softness, bend_pos, compress, stretch)) = sample_ik(&ik_t.keys, time) {
            let prev = ik_overrides[ik_t.constraint_index].unwrap_or_else(|| {
                if let Some(Constraint::Ik(c)) = data.constraints.get(ik_t.constraint_index) {
                    (c.mix, c.softness, c.bend_positive, c.compress, c.stretch)
                } else {
                    (1.0, 0.0, true, false, false)
                }
            });
            ik_overrides[ik_t.constraint_index] = Some((
                prev.0 + (mix - prev.0) * alpha,
                prev.1 + (softness - prev.1) * alpha,
                if alpha >= 0.5 { bend_pos } else { prev.2 },
                if alpha >= 0.5 { compress } else { prev.3 },
                if alpha >= 0.5 { stretch } else { prev.4 },
            ));
        }
    }

    for tc_t in &anim.transform_tracks {
        if tc_t.constraint_index >= transform_overrides.len() {
            continue;
        }
        if let Some((rm, tm, sm, shm)) = sample_transform(&tc_t.keys, time) {
            let prev = transform_overrides[tc_t.constraint_index].unwrap_or_else(|| {
                if let Some(Constraint::Transform(c)) = data.constraints.get(tc_t.constraint_index) {
                    (c.rotate_mix, c.translate_mix, c.scale_mix, c.shear_mix)
                } else {
                    (1.0, 1.0, 0.0, 0.0)
                }
            });
            transform_overrides[tc_t.constraint_index] = Some((
                prev.0 + (rm - prev.0) * alpha,
                prev.1 + (tm - prev.1) * alpha,
                prev.2 + (sm - prev.2) * alpha,
                prev.3 + (shm - prev.3) * alpha,
            ));
        }
    }

    for pc_t in &anim.path_tracks {
        if pc_t.constraint_index >= path_overrides.len() {
            continue;
        }
        let base = match data.constraints.get(pc_t.constraint_index) {
            Some(Constraint::Path(c)) => (c.position, c.spacing, c.mix_rotate, c.mix_position),
            _ => (0.0, 0.0, 1.0, 1.0),
        };
        let mut cur = path_overrides[pc_t.constraint_index].unwrap_or_default();
        let mut touched = false;
        if let Some(pos) = sample_f32(&pc_t.position, time) {
            let prev = cur.position.unwrap_or(base.0);
            cur.position = Some(prev + (pos - prev) * alpha);
            touched = true;
        }
        if let Some(spc) = sample_f32(&pc_t.spacing, time) {
            let prev = cur.spacing.unwrap_or(base.1);
            cur.spacing = Some(prev + (spc - prev) * alpha);
            touched = true;
        }
        if let Some(m) = sample_vec2(&pc_t.mix, time) {
            let prev_r = cur.mix_rotate.unwrap_or(base.2);
            let prev_p = cur.mix_position.unwrap_or(base.3);
            cur.mix_rotate = Some(prev_r + (m.x - prev_r) * alpha);
            cur.mix_position = Some(prev_p + (m.y - prev_p) * alpha);
            touched = true;
        }
        if touched {
            path_overrides[pc_t.constraint_index] = Some(cur);
        }
    }

    for phy_t in &anim.physics_tracks {
        if phy_t.constraint_index >= physics_overrides.len() {
            continue;
        }
        let base = match data.constraints.get(phy_t.constraint_index) {
            Some(Constraint::Physics(c)) => PhysicsOverride::from_constraint(c),
            _ => PhysicsOverride::default(),
        };
        if let Some(sampled) = sample_physics(&phy_t.keys, base, time) {
            let prev = physics_overrides[phy_t.constraint_index].unwrap_or(base);
            physics_overrides[phy_t.constraint_index] = Some(prev.lerp(sampled, alpha));
        }
    }

    for dt in &anim.deform_tracks {
        if dt.slot_index >= slot_deforms.len() || !slot_allowed(dt.slot_index) {
            continue;
        }
        let target = slot_states.get(dt.slot_index).and_then(|s| s.attachment_override.as_ref());
        let Some(location) = data.attachment_location_for_skins(dt.slot_index, active_skins, target) else { continue };
        if dt.attachment_name.as_deref().is_some_and(|name| location.get(data).name() != name)
            || dt.skin_name.as_deref().is_some_and(|name| location.skin_name(data) != name) {
            continue;
        }
        sample_deform_into(&dt.keys, time, &mut slot_deforms[dt.slot_index], alpha);
    }

    for pt in &anim.particle_tracks {
        if pt.slot_index >= slot_states.len() || !slot_allowed(pt.slot_index) {
            continue;
        }
        if let Some(scale) = sample_f32(&pt.rate_scale, time) {
            let cur = slot_states[pt.slot_index].particle_rate_scale;
            slot_states[pt.slot_index].particle_rate_scale = (cur + (scale - cur) * alpha).max(0.0);
        }
    }

    for tt in &anim.trail_tracks {
        if tt.slot_index >= slot_states.len() || !slot_allowed(tt.slot_index) {
            continue;
        }
        if let Some(v) = sample_f32(&tt.active, time)
            && alpha >= 0.5
        {
            slot_states[tt.slot_index].trail_active = v >= 0.5;
        }
    }

    let allow_draw_order = mask.is_none_or(|m| m.bones.is_empty() && m.blend_mode == crate::runtime_ext::TrackBlendMode::Override);
    if allow_draw_order && alpha >= opts.draw_order_threshold && !anim.draw_order.is_empty() && time >= anim.draw_order[0].time {
        let idx = anim.draw_order.partition_point(|k| k.time <= time);
        let key = &anim.draw_order[idx.saturating_sub(1)];
        if key.order.len() == data.slots.len() {
            draw_order.clear();
            draw_order.extend_from_slice(&key.order);
        }
    }
}

// 拆分字段只读解析插槽当前激活附件，供渲染阶段零克隆直接借用
pub(crate) fn resolve_attachment_parts<'a>(
    data: &'a SkeletonData,
    index: &crate::attachments::AttachmentIndex,
    active_skins: &[usize],
    skin_overrides: &'a [(usize, Attachment)],
    slot_states: &'a [SlotState],
    slot_idx: usize,
) -> Option<&'a Attachment> {
    if let Some((_, att)) = skin_overrides.iter().rev().find(|(s, _)| *s == slot_idx) {
        return Some(att);
    }
    let target = slot_states.get(slot_idx).and_then(|s| s.attachment_override.as_ref());
    index.resolve(data, slot_idx, active_skins, target)
}

#[allow(clippy::too_many_arguments)]
fn capture_mix_snapshot(
    snap: &mut MixSnapshot,
    local_poses: &[BonePose],
    slot_states: &[SlotState],
    slot_deforms: &[Vec<Vec2>],
    ik_overrides: &[Option<(f32, f32, bool, bool, bool)>],
    transform_overrides: &[Option<(f32, f32, f32, f32)>],
    path_overrides: &[Option<PathOverride>],
    physics_overrides: &[Option<PhysicsOverride>],
    draw_order: &[usize],
) {
    snap.valid = true;
    snap.local_poses.clear();
    snap.local_poses.extend_from_slice(local_poses);
    snap.slot_states.clone_from_slice_or_resize(slot_states);
    if snap.slot_deforms.len() != slot_deforms.len() {
        snap.slot_deforms.resize_with(slot_deforms.len(), Vec::new);
    }
    for (dst, src) in snap.slot_deforms.iter_mut().zip(slot_deforms.iter()) {
        dst.clear();
        dst.extend_from_slice(src);
    }
    snap.ik_overrides.clear();
    snap.ik_overrides.extend_from_slice(ik_overrides);
    snap.transform_overrides.clear();
    snap.transform_overrides.extend_from_slice(transform_overrides);
    snap.path_overrides.clear();
    snap.path_overrides.extend_from_slice(path_overrides);
    snap.physics_overrides.clear();
    snap.physics_overrides.extend_from_slice(physics_overrides);
    snap.draw_order.clear();
    snap.draw_order.extend_from_slice(draw_order);
}

trait CloneReuse<T: Clone> {
    fn clone_from_slice_or_resize(&mut self, src: &[T]);
}

impl<T: Clone> CloneReuse<T> for Vec<T> {
    fn clone_from_slice_or_resize(&mut self, src: &[T]) {
        self.clear();
        self.extend_from_slice(src);
    }
}

#[allow(clippy::too_many_arguments)]
fn blend_from_snapshot(
    data: &SkeletonData,
    snap: &MixSnapshot,
    s: f32,
    local_poses: &mut [BonePose],
    slot_states: &mut [SlotState],
    slot_deforms: &mut [Vec<Vec2>],
    ik_overrides: &mut [Option<(f32, f32, bool, bool, bool)>],
    transform_overrides: &mut [Option<(f32, f32, f32, f32)>],
    path_overrides: &mut [Option<PathOverride>],
    physics_overrides: &mut [Option<PhysicsOverride>],
    draw_order: &mut Vec<usize>,
) {
    let keep_discrete = s < 0.5;
    for (cur, &from) in local_poses.iter_mut().zip(snap.local_poses.iter()) {
        *cur = from.lerp(*cur, s);
    }
    for (cur, from) in slot_states.iter_mut().zip(snap.slot_states.iter()) {
        cur.color = from.color.lerp(cur.color, s);
        cur.dark_color = from.dark_color.lerp(cur.dark_color, s);
        cur.particle_rate_scale =
            from.particle_rate_scale + (cur.particle_rate_scale - from.particle_rate_scale) * s;
        if keep_discrete {
            cur.visible = from.visible;
            cur.attachment_override = from.attachment_override.clone();
            cur.trail_active = from.trail_active;
        }
    }
    for (cur, from) in slot_deforms.iter_mut().zip(snap.slot_deforms.iter()) {
        if from.is_empty() && cur.is_empty() {
            continue;
        }
        let len = cur.len().max(from.len());
        if cur.len() < len {
            cur.resize(len, Vec2::ZERO);
        }
        for (i, d) in cur.iter_mut().take(len).enumerate() {
            let fv = from.get(i).copied().unwrap_or(Vec2::ZERO);
            *d = fv.lerp(*d, s);
        }
    }
    for (i, cur) in ik_overrides.iter_mut().enumerate() {
        let from_opt = snap.ik_overrides.get(i).and_then(|o| *o);
        if from_opt.is_none() && cur.is_none() {
            continue;
        }
        let base = match data.constraints.get(i) {
            Some(Constraint::Ik(c)) => (c.mix, c.softness, c.bend_positive, c.compress, c.stretch),
            _ => (1.0, 0.0, true, false, false),
        };
        let a = from_opt.unwrap_or(base);
        let b = cur.unwrap_or(base);
        *cur = Some((
            a.0 + (b.0 - a.0) * s,
            a.1 + (b.1 - a.1) * s,
            if keep_discrete { a.2 } else { b.2 },
            if keep_discrete { a.3 } else { b.3 },
            if keep_discrete { a.4 } else { b.4 },
        ));
    }
    for (i, cur) in transform_overrides.iter_mut().enumerate() {
        let from_opt = snap.transform_overrides.get(i).and_then(|o| *o);
        if from_opt.is_none() && cur.is_none() {
            continue;
        }
        let base = match data.constraints.get(i) {
            Some(Constraint::Transform(c)) => (c.rotate_mix, c.translate_mix, c.scale_mix, c.shear_mix),
            _ => (1.0, 1.0, 0.0, 0.0),
        };
        let a = from_opt.unwrap_or(base);
        let b = cur.unwrap_or(base);
        *cur = Some((
            a.0 + (b.0 - a.0) * s,
            a.1 + (b.1 - a.1) * s,
            a.2 + (b.2 - a.2) * s,
            a.3 + (b.3 - a.3) * s,
        ));
    }
    for (i, cur) in path_overrides.iter_mut().enumerate() {
        let from_opt = snap.path_overrides.get(i).and_then(|o| *o);
        if from_opt.is_none() && cur.is_none() {
            continue;
        }
        let base = match data.constraints.get(i) {
            Some(Constraint::Path(c)) => (c.position, c.spacing, c.mix_rotate, c.mix_position),
            _ => (0.0, 0.0, 1.0, 1.0),
        };
        let a = from_opt.unwrap_or_default();
        let b = cur.unwrap_or_default();
        let lerp_opt = |oa: Option<f32>, ob: Option<f32>, def: f32| -> Option<f32> {
            if oa.is_none() && ob.is_none() {
                None
            } else {
                let va = oa.unwrap_or(def);
                let vb = ob.unwrap_or(def);
                Some(va + (vb - va) * s)
            }
        };
        *cur = Some(PathOverride {
            position: lerp_opt(a.position, b.position, base.0),
            spacing: lerp_opt(a.spacing, b.spacing, base.1),
            mix_rotate: lerp_opt(a.mix_rotate, b.mix_rotate, base.2),
            mix_position: lerp_opt(a.mix_position, b.mix_position, base.3),
        });
    }
    for (i, cur) in physics_overrides.iter_mut().enumerate() {
        let from_opt = snap.physics_overrides.get(i).and_then(|o| *o);
        if from_opt.is_none() && cur.is_none() {
            continue;
        }
        let base = match data.constraints.get(i) {
            Some(Constraint::Physics(c)) => PhysicsOverride::from_constraint(c),
            _ => PhysicsOverride::default(),
        };
        let a = from_opt.unwrap_or(base);
        let b = cur.unwrap_or(base);
        *cur = Some(a.lerp(b, s));
    }
    if keep_discrete && snap.draw_order.len() == draw_order.len() {
        draw_order.clear();
        draw_order.extend_from_slice(&snap.draw_order);
    }
}

fn point_in_polygon(p: Vec2, poly: &[Vec2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[j];
        let cond = (a.y > p.y) != (b.y > p.y);
        if cond {
            let ix = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < ix {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}
