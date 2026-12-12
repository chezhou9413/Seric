// 运行时高级实例控制：轨道骨骼遮罩与增量叠加、平滑限位瞄准、动态自定义贴图、层级/显隐/暗部色与特效/复位

use crate::math::{Affine2D, Color, Vec2, shortest_angle_diff};
use crate::model::{Attachment, RegionAttachment, SkeletonData};
use crate::runtime::{SkeletonInstance, update_bone_subtree_world};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn default_full_uv() -> [f32; 4] {
    [0.0, 0.0, 1.0, 1.0]
}

fn default_white() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}

fn default_one() -> f32 {
    1.0
}

// 轨道混合模式（覆盖或相对装配姿态的增量叠加）
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackBlendMode {
    #[default]
    Override,
    Additive,
}

// 单条动画轨道的骨骼遮罩与混合模式（跨动作切换持久生效）
#[derive(Clone, Debug, Default)]
pub struct TrackMask {
    // 非空时仅允许标记为 true 的骨骼及其插槽受本轨道影响
    pub bones: Vec<bool>,
    pub blend_mode: TrackBlendMode,
}

impl TrackMask {
    // 检查指定骨骼是否允许被当前轨道写入
    pub fn allows_bone(&self, bone: usize) -> bool {
        self.bones.is_empty() || self.bones.get(bone).copied().unwrap_or(false)
    }
}

// 单根骨骼的运行时平滑限位瞄准配置（LookAt / Aim）
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoneAimControl {
    // 角色局部空间中的目标点 [x, y]（像素）
    pub target: [f32; 2],
    // 混合权重（0..=1）
    #[serde(default = "default_one")]
    pub mix: f32,
    // 相对装配局部旋转的最小/最大偏角（度）；缺省时自动沿用骨骼自身 limits.rotation_range
    pub min_angle: Option<f32>,
    pub max_angle: Option<f32>,
    // 相对骨骼正方向的附加瞄准偏角（度）
    #[serde(default)]
    pub angle_offset: f32,
    // 指数平滑阻尼速率（每秒收敛系数；0 表示无延迟立即对齐）
    #[serde(default)]
    pub damping: f32,
}

impl BoneAimControl {
    // 校验坐标、权重、角度限位与阻尼均合法
    pub fn validate(&self) -> Result<(), &'static str> {
        let valid_pair = self.target.iter().all(|v| v.is_finite())
            && self.mix.is_finite()
            && (0.0..=1.0).contains(&self.mix)
            && self.angle_offset.is_finite()
            && self.damping.is_finite()
            && self.damping >= 0.0
            && self.min_angle.is_none_or(f32::is_finite)
            && self.max_angle.is_none_or(f32::is_finite);
        if !valid_pair {
            return Err("骨骼瞄准参数包含无效数值");
        }
        Ok(())
    }
}

// 运行时动态注入到插槽的自定义矩形贴图附件（不依赖骨架预留占位图）
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeRegionSpec {
    pub texture_id: u32,
    pub width: f32,
    pub height: f32,
    #[serde(default = "default_full_uv")]
    pub uv: [f32; 4],
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "default_white")]
    pub color: [f32; 4],
}

impl RuntimeRegionSpec {
    // 校验尺寸、坐标、UV 与颜色
    pub fn validate(&self) -> Result<(), &'static str> {
        let ok = self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
            && self.x.is_finite()
            && self.y.is_finite()
            && self.rotation.is_finite()
            && self.uv.iter().all(|v| v.is_finite())
            && self.color.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v));
        if !ok {
            return Err("自定义区域附件参数无效");
        }
        Ok(())
    }

    // 转换为渲染与点选共用的 RegionAttachment
    pub fn into_attachment(self) -> Attachment {
        Attachment::Region(RegionAttachment {
            name: "__runtime_region__".to_owned(),
            texture_id: self.texture_id,
            x: self.x,
            y: self.y,
            rotation: self.rotation,
            width: self.width,
            height: self.height,
            uv: self.uv,
            color: Color {
                r: self.color[0],
                g: self.color[1],
                b: self.color[2],
                a: self.color[3],
            },
            sequence: None,
        })
    }
}

// 运行时扩展状态集合（挂在 InstanceControls 下，默认全部为空零开销）
#[derive(Clone, Debug)]
pub struct RuntimeExt {
    pub track_masks: BTreeMap<usize, TrackMask>,
    pub dark_colors: BTreeMap<usize, Color>,
    pub hidden_bones: Vec<bool>,
    pub draw_order_override: Option<Vec<usize>>,
    pub aim_controls: BTreeMap<usize, BoneAimControl>,
    pub(crate) aim_angles: BTreeMap<usize, f32>,
    pub particle_rate_overrides: BTreeMap<usize, f32>,
    pub pending_particle_bursts: BTreeMap<usize, u32>,
    pub trail_active_overrides: BTreeMap<usize, bool>,
    pub skeleton_color: Color,
    pub premultiplied_alpha: bool,
    pub flip_x: bool,
    pub flip_y: bool,
    pub default_mix: f32,
    pub mix_durations: BTreeMap<(usize, usize), f32>,
    pub slider_values: BTreeMap<usize, f32>,
    pub slot_sequence_frames: BTreeMap<usize, u32>,
    pub render_separators: BTreeSet<usize>,
}

impl Default for RuntimeExt {
    fn default() -> Self {
        Self {
            track_masks: BTreeMap::new(),
            dark_colors: BTreeMap::new(),
            hidden_bones: Vec::new(),
            draw_order_override: None,
            aim_controls: BTreeMap::new(),
            aim_angles: BTreeMap::new(),
            particle_rate_overrides: BTreeMap::new(),
            pending_particle_bursts: BTreeMap::new(),
            trail_active_overrides: BTreeMap::new(),
            skeleton_color: Color::WHITE,
            premultiplied_alpha: false,
            flip_x: false,
            flip_y: false,
            default_mix: 0.0,
            mix_durations: BTreeMap::new(),
            slider_values: BTreeMap::new(),
            slot_sequence_frames: BTreeMap::new(),
            render_separators: BTreeSet::new(),
        }
    }
}

impl RuntimeExt {
    // 判断某骨骼是否被运行时显式隐藏
    pub fn is_bone_hidden(&self, bone: usize) -> bool {
        self.hidden_bones.get(bone).copied().unwrap_or(false)
    }

    // 清空所有扩展控制状态
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

impl SkeletonInstance {
    // 设置轨道骨骼遮罩与混合模式（bones 为 None 表示不限骨骼；include_descendants 自动展开整棵子树）
    pub fn set_track_mask(
        &mut self,
        data: &SkeletonData,
        track: usize,
        bones: Option<&[usize]>,
        include_descendants: bool,
        blend_mode: Option<TrackBlendMode>,
    ) -> Result<(), &'static str> {
        self.sync_layout(data);
        let mask_vec = if let Some(list) = bones {
            let mut flags = vec![false; data.bones.len()];
            for &b in list {
                if b >= data.bones.len() {
                    return Err("遮罩骨骼编号越界");
                }
                flags[b] = true;
                if include_descendants
                    && let Some(&(start, end)) = self.desc_offsets.get(b)
                {
                    for pos in start..end {
                        flags[self.desc_indices[pos] as usize] = true;
                    }
                }
            }
            flags
        } else {
            Vec::new()
        };
        let mode = blend_mode.unwrap_or(TrackBlendMode::Override);
        if mask_vec.is_empty() && mode == TrackBlendMode::Override {
            self.controls.ext.track_masks.remove(&track);
        } else {
            self.controls.ext.track_masks.insert(
                track,
                TrackMask {
                    bones: mask_vec,
                    blend_mode: mode,
                },
            );
        }
        Ok(())
    }

    // 清除指定轨道的骨骼遮罩与混合模式覆盖
    pub fn clear_track_mask(&mut self, track: usize) {
        self.controls.ext.track_masks.remove(&track);
    }

    // 设置单插槽双色染色暗部 RGB（传 None 恢复动画/默认暗部色）
    pub fn set_slot_dark_color(&mut self, slot: usize, color: Option<Color>) -> Result<(), &'static str> {
        if slot >= self.slot_states.len()
            || color.is_some_and(|c| {
                [c.r, c.g, c.b, c.a]
                    .iter()
                    .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            })
        {
            return Err("插槽编号或暗部颜色无效");
        }
        if let Some(c) = color {
            self.controls.ext.dark_colors.insert(slot, c);
        } else {
            self.controls.ext.dark_colors.remove(&slot);
        }
        Ok(())
    }

    // 按骨骼（可选连同全部后代）控制部位显隐
    pub fn set_bone_visible(
        &mut self,
        data: &SkeletonData,
        bone: usize,
        visible: bool,
        include_descendants: bool,
    ) -> Result<(), &'static str> {
        self.sync_layout(data);
        if bone >= data.bones.len() {
            return Err("骨骼编号越界");
        }
        if visible && self.controls.ext.hidden_bones.is_empty() {
            return Ok(());
        }
        if self.controls.ext.hidden_bones.len() != data.bones.len() {
            self.controls.ext.hidden_bones.resize(data.bones.len(), false);
        }
        let hidden = !visible;
        self.controls.ext.hidden_bones[bone] = hidden;
        if include_descendants
            && let Some(&(start, end)) = self.desc_offsets.get(bone)
        {
            for pos in start..end {
                self.controls.ext.hidden_bones[self.desc_indices[pos] as usize] = hidden;
            }
        }
        if !self.controls.ext.hidden_bones.iter().any(|&h| h) {
            self.controls.ext.hidden_bones.clear();
        }
        Ok(())
    }

    // 恢复全部骨骼可见
    pub fn clear_bone_visibility(&mut self) {
        self.controls.ext.hidden_bones.clear();
    }

    // 设置运行时插槽绘制顺序覆盖（须为 0..slots.len() 的完整排列，传 None 恢复默认/动画顺序）
    pub fn set_draw_order(
        &mut self,
        data: &SkeletonData,
        order: Option<&[usize]>,
    ) -> Result<(), &'static str> {
        let Some(list) = order else {
            self.controls.ext.draw_order_override = None;
            return Ok(());
        };
        let n = data.slots.len();
        if list.len() != n {
            return Err("绘制顺序长度与插槽数量不一致");
        }
        let mut seen = vec![false; n];
        for &idx in list {
            if idx >= n || seen[idx] {
                return Err("绘制顺序包含越界或重复插槽编号");
            }
            seen[idx] = true;
        }
        self.controls.ext.draw_order_override = Some(list.to_vec());
        Ok(())
    }

    // 向指定插槽注入或清除运行时自定义矩形贴图附件（不要求骨架预先存在占位图）
    pub fn set_slot_custom_region(
        &mut self,
        slot: usize,
        region: Option<RuntimeRegionSpec>,
    ) -> Result<(), &'static str> {
        if slot >= self.slot_states.len() {
            return Err("插槽编号越界");
        }
        self.skin_overrides.retain(|(s, _)| *s != slot);
        if let Some(spec) = region {
            spec.validate()?;
            self.skin_overrides.push((slot, spec.into_attachment()));
        }
        Ok(())
    }

    // 设置或清除单根骨骼的运行时平滑限位瞄准
    pub fn set_bone_aim(
        &mut self,
        bone: usize,
        aim: Option<BoneAimControl>,
    ) -> Result<(), &'static str> {
        if bone >= self.local_poses.len() {
            return Err("骨骼编号越界");
        }
        if let Some(cfg) = aim {
            cfg.validate()?;
            self.controls.ext.aim_controls.insert(bone, cfg);
        } else {
            self.controls.ext.aim_controls.remove(&bone);
            self.controls.ext.aim_angles.remove(&bone);
        }
        Ok(())
    }

    // 在世界变换建立后、世界约束前按拓扑顺序求解全部骨骼瞄准（兼容水平镜像与阻尼平滑）
    pub(crate) fn apply_bone_aims(&mut self, data: &SkeletonData, dt: f32) {
        if self.controls.ext.aim_controls.is_empty() {
            return;
        }
        for &bone in &data.update_order {
            let Some(&aim) = self.controls.ext.aim_controls.get(&bone) else {
                continue;
            };
            if aim.mix <= 1e-4 {
                continue;
            }
            let w = self.world_transforms[bone];
            let dx = aim.target[0] - w.tx;
            let dy = aim.target[1] - w.ty;
            if dx * dx + dy * dy < 1e-5 {
                continue;
            }
            let parent_w = data.bones[bone]
                .parent
                .map(|p| self.world_transforms[p])
                .unwrap_or(Affine2D::IDENTITY);
            let dir_local = parent_w
                .inverse()
                .map(|inv| inv.transform_vector(Vec2::new(dx, dy)))
                .unwrap_or(Vec2::new(dx, dy));
            let mut desired = dir_local.y.atan2(dir_local.x).to_degrees() + aim.angle_offset;
            if self.local_poses[bone].scale_x < 0.0 {
                desired += 180.0;
            }

            // 按显式限位或骨骼自带旋转限位钳制相对装配角的偏转幅度
            let setup_rot = data.bones[bone].setup.rotation;
            let mut rel = shortest_angle_diff(setup_rot, desired);
            let (min_a, max_a) = match (aim.min_angle, aim.max_angle) {
                (Some(lo), Some(hi)) => (Some(lo.min(hi)), Some(lo.max(hi))),
                (lo, hi) if lo.is_some() || hi.is_some() => (lo, hi),
                _ => match data.bones[bone].control.as_ref().and_then(|c| c.limits.rotation_range) {
                    Some([a, b]) => (Some(a.min(b)), Some(a.max(b))),
                    None => (None, None),
                },
            };
            if let Some(lo) = min_a {
                rel = rel.max(lo);
            }
            if let Some(hi) = max_a {
                rel = rel.min(hi);
            }
            let clamped = setup_rot + rel;
            let cur_anim = self.local_poses[bone].rotation;
            let blended = cur_anim + shortest_angle_diff(cur_anim, clamped) * aim.mix;

            let final_rot = if aim.damping > 0.0 && dt > 0.0 {
                let prev = self
                    .controls
                    .ext
                    .aim_angles
                    .get(&bone)
                    .copied()
                    .unwrap_or(cur_anim);
                let step = 1.0 - (-aim.damping * dt.clamp(0.0, 0.1)).exp();
                prev + shortest_angle_diff(prev, blended) * step
            } else {
                blended
            };
            self.controls.ext.aim_angles.insert(bone, final_rot);
            self.local_poses[bone].rotation = final_rot;
            update_bone_subtree_world(data, self, bone);
        }
    }

    // 清空全部世界空间粒子池
    pub fn clear_particles(&mut self) {
        for sim in &mut self.particle_sims {
            sim.clear();
        }
        self.controls.ext.pending_particle_bursts.clear();
    }

    // 清空全部动态刀光与丝带拖尾历史采样（瞬移或对象池复用时防止拉出跨屏长线）
    pub fn clear_trails(&mut self) {
        for sim in &mut self.trail_sims {
            sim.clear();
        }
    }

    // 一键清空全部粒子与拖尾特效状态
    pub fn clear_vfx(&mut self) {
        self.clear_particles();
        self.clear_trails();
    }

    //只向当前可见的粒子附件提交请求，局部发射器直接记录出生样本。
    pub fn trigger_particle_burst(&mut self, data: &SkeletonData, slot: usize, count: u32) -> Result<(), &'static str> {
        let state = self.slot_states.get(slot).ok_or("插槽编号越界")?;
        let target = data.slots.get(slot).ok_or("插槽编号越界")?;
        if !state.visible || self.controls.ext.is_bone_hidden(target.bone_index) {
            return Err("当前粒子插槽不可见");
        }
        let Some(Attachment::Particle(emitter)) = self.resolve_attachment(data, slot) else {
            return Err("当前插槽没有活动的粒子发射器");
        };
        if count == 0 { return Ok(()); }
        if emitter.world_space {
            let entry = self.controls.ext.pending_particle_bursts.entry(slot).or_insert(0);
            *entry = entry.saturating_add(count);
        } else {
            let emitter = emitter.clone();
            self.particle_sims.resize_with(data.slots.len(), Default::default);
            self.particle_sims[slot].burst_local(&emitter, count);
        }
        Ok(())
    }

    // 覆盖指定插槽的粒子发射倍率（与动画轨道叠加相乘，传 None 恢复）
    pub fn set_slot_particle_rate(
        &mut self,
        slot: usize,
        rate_scale: Option<f32>,
    ) -> Result<(), &'static str> {
        if slot >= self.slot_states.len() {
            return Err("插槽编号越界");
        }
        if let Some(scale) = rate_scale {
            if !scale.is_finite() || scale < 0.0 {
                return Err("粒子发射倍率必须为非负有限实数");
            }
            self.controls.ext.particle_rate_overrides.insert(slot, scale);
        } else {
            self.controls.ext.particle_rate_overrides.remove(&slot);
        }
        Ok(())
    }

    // 覆盖指定插槽的拖尾开关状态（传 None 恢复动画/附件默认）
    pub fn set_slot_trail_active(
        &mut self,
        slot: usize,
        active: Option<bool>,
    ) -> Result<(), &'static str> {
        if slot >= self.slot_states.len() {
            return Err("插槽编号越界");
        }
        if let Some(v) = active {
            self.controls.ext.trail_active_overrides.insert(slot, v);
        } else {
            self.controls.ext.trail_active_overrides.remove(&slot);
        }
        Ok(())
    }

    // 计算最近一次 build_render 生成的全部可见顶点的角色空间包围盒 [min_x, min_y, max_x, max_y]
    pub fn compute_render_bounds(&self) -> Option<[f32; 4]> {
        let mut iter = self.vertices.iter();
        let first = iter.next()?;
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.x, first.y, first.x, first.y);
        for v in iter {
            min_x = min_x.min(v.x);
            min_y = min_y.min(v.y);
            max_x = max_x.max(v.x);
            max_y = max_y.max(v.y);
        }
        Some([min_x, min_y, max_x, max_y])
    }

    // 一键完全复位播放实例（清空轨道、队列、换装、比例、特效、物理与状态机，供对象池零残留复用）
    pub fn reset_instance(&mut self, data: &SkeletonData) {
        self.tracks.clear();
        self.playback = Default::default();
        self.triggered_events.clear();
        self.controls = Default::default();
        self.wardrobe = Default::default();
        self.skin_overrides.clear();
        self.slot_equipment.clear();
        self.bone_targets.clear();
        self.slot_material_ids.clear();
        self.highlighted_slot = None;
        self.blend_pad_overrides.fill(None);
        self.state_machine_rt = Default::default();
        self.physics_enabled = true;
        self.physics_wind_offset = 0.0;
        self.physics_wind_angle_deg = 0.0;
        self.physics_gravity_scale = 1.0;
        self.time_scale = 1.0;
        self.reset_physics();
        self.clear_vfx();
        self.mix_snapshot.valid = false;
        self.pre_control_poses.clear();
        self.particle_preview_time_offset = 0.0;
        self.current_animation = None;
        self.time = 0.0;
        self.looping = true;
        self.set_skin(data, (!data.skins.is_empty()).then_some(0));
        self.reset_to_setup_pose(data);
        self.update_world_transforms_with_dt(data, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Animation, BlendMode, BoneData, BonePose, BoneTrack, Curve, KeyframeF32, SkeletonData,
        SlotData,
    };
    use crate::render::build_render_data;

    fn make_ext_test_skeleton() -> SkeletonData {
        let mut skel = SkeletonData {
            name: "ext_rig".into(),
            bones: vec![
                BoneData { name: "root".into(), parent: None, length: 0.0, setup: BonePose::default(), inherit: Default::default(), control: Default::default() },
                BoneData { name: "leg".into(), parent: Some(0), length: 40.0, setup: BonePose::default(), inherit: Default::default(), control: Default::default() },
                BoneData { name: "torso".into(), parent: Some(0), length: 40.0, setup: BonePose::default(), inherit: Default::default(), control: Default::default() },
                BoneData { name: "head".into(), parent: Some(2), length: 20.0, setup: BonePose { x: 40.0, y: 0.0, ..Default::default() }, inherit: Default::default(), control: Default::default() },
            ],
            slots: vec![
                SlotData { name: "leg_slot".into(), bone_index: 1, color: Color::WHITE, dark_color: Color::BLACK_ZERO, blend_mode: BlendMode::Normal, visible: true, attachment: None, extra_attachments: Vec::new() },
                SlotData { name: "head_slot".into(), bone_index: 3, color: Color::WHITE, dark_color: Color::BLACK_ZERO, blend_mode: BlendMode::Normal, visible: true, attachment: None, extra_attachments: Vec::new() },
            ],
            skins: Vec::new(),
            animations: vec![
                Animation {
                    name: "Run".into(),
                    duration: 1.0,
                    bone_tracks: vec![
                        BoneTrack { bone_index: 1, rotate: vec![KeyframeF32 { time: 0.0, value: 20.0, curve: Curve::Linear }], ..Default::default() },
                        BoneTrack { bone_index: 2, rotate: vec![KeyframeF32 { time: 0.0, value: 10.0, curve: Curve::Linear }], ..Default::default() },
                    ],
                    slot_tracks: Vec::new(), deform_tracks: Vec::new(), ik_tracks: Vec::new(), transform_tracks: Vec::new(),
                    path_tracks: Vec::new(), physics_tracks: Vec::new(), particle_tracks: Vec::new(), trail_tracks: Vec::new(),
                    blend_pad_tracks: Vec::new(), draw_order: Vec::new(), events: Vec::new(),
                },
                Animation {
                    name: "Slash".into(),
                    duration: 1.0,
                    bone_tracks: vec![
                        BoneTrack { bone_index: 1, rotate: vec![KeyframeF32 { time: 0.0, value: -60.0, curve: Curve::Linear }], ..Default::default() },
                        BoneTrack { bone_index: 2, rotate: vec![KeyframeF32 { time: 0.0, value: 50.0, curve: Curve::Linear }], ..Default::default() },
                        BoneTrack { bone_index: 3, rotate: vec![KeyframeF32 { time: 0.0, value: 15.0, curve: Curve::Linear }], ..Default::default() },
                    ],
                    slot_tracks: Vec::new(), deform_tracks: Vec::new(), ik_tracks: Vec::new(), transform_tracks: Vec::new(),
                    path_tracks: Vec::new(), physics_tracks: Vec::new(), particle_tracks: Vec::new(), trail_tracks: Vec::new(),
                    blend_pad_tracks: Vec::new(), draw_order: Vec::new(), events: Vec::new(),
                },
                Animation {
                    name: "Recoil".into(),
                    duration: 1.0,
                    bone_tracks: vec![
                        BoneTrack { bone_index: 2, rotate: vec![KeyframeF32 { time: 0.0, value: 16.0, curve: Curve::Linear }], ..Default::default() },
                    ],
                    slot_tracks: Vec::new(), deform_tracks: Vec::new(), ik_tracks: Vec::new(), transform_tracks: Vec::new(),
                    path_tracks: Vec::new(), physics_tracks: Vec::new(), particle_tracks: Vec::new(), trail_tracks: Vec::new(),
                    blend_pad_tracks: Vec::new(), draw_order: Vec::new(), events: Vec::new(),
                },
            ],
            constraints: Vec::new(),
            textures: Vec::new(),
            update_order: vec![0, 1, 2, 3],
            topology_revision: 1,
            hierarchy_groups: Vec::new(),
            draw_order_groups: Vec::new(),
            audio_tracks: Vec::new(),
            blend_pads: Vec::new(),
            state_machine: None,
            control_pins: Vec::new(),
            auto_mesh_settings: Default::default(),
        };
        crate::compile_skeleton(&mut skel).unwrap();
        skel
    }

    #[test]
    fn track_mask_descendants_and_additive_blending() {
        let skel = make_ext_test_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_track(&skel, 0, Some(0), true, 1.0, 0.0);
        inst.set_track_mask(&skel, 1, Some(&[2]), true, Some(TrackBlendMode::Override)).unwrap();
        inst.set_track(&skel, 1, Some(1), true, 1.0, 0.0);
        inst.set_track_mask(&skel, 2, None, false, Some(TrackBlendMode::Additive)).unwrap();
        inst.set_track(&skel, 2, Some(2), true, 0.5, 0.0);
        inst.refresh_pose(&skel);

        // 下半身 leg 保持 Track 0 的 20°，不被 Track 1(-60°) 覆盖
        assert!((inst.local_poses[1].rotation - 20.0).abs() < 1e-3);
        // 上半身 torso = Track 1(50°) + Track 2 Additive(16° * 0.5) = 58°
        assert!((inst.local_poses[2].rotation - 58.0).abs() < 1e-3);
        // 子骨 head 随 include_descendants=true 生效为 15°
        assert!((inst.local_poses[3].rotation - 15.0).abs() < 1e-3);
    }

    #[test]
    fn bone_aim_clamps_limits_damps_and_handles_horizontal_flip() {
        let skel = make_ext_test_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_track(&skel, 0, None, false, 1.0, 0.0);
        // 目标在正上方 90°，限位 [-30, 30] 应钳制到 30°
        inst.set_bone_aim(
            2,
            Some(BoneAimControl {
                target: [0.0, 100.0],
                mix: 1.0,
                min_angle: Some(-30.0),
                max_angle: Some(30.0),
                angle_offset: 0.0,
                damping: 0.0,
            }),
        )
        .unwrap();
        inst.refresh_pose(&skel);
        assert!((inst.local_poses[2].rotation - 30.0).abs() < 1e-2);

        // 根骨水平翻转后指向左上方 (-100, 100)（局部 +45°），仍应正确朝上钳制到 +30°
        inst.set_root_scale(Some([-1.0, 1.0])).unwrap();
        inst.set_bone_aim(
            2,
            Some(BoneAimControl {
                target: [-100.0, 100.0],
                mix: 1.0,
                min_angle: Some(-30.0),
                max_angle: Some(30.0),
                angle_offset: 0.0,
                damping: 0.0,
            }),
        )
        .unwrap();
        inst.refresh_pose(&skel);
        let tip = inst.world_transforms[2].transform_point(Vec2::new(40.0, 0.0));
        assert!(tip.x < 0.0 && tip.y > 0.0, "翻转后应朝左上方瞄准: {tip:?}");
    }

    #[test]
    fn custom_region_dark_color_visibility_draw_order_bounds_and_reset() {
        let skel = make_ext_test_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_track(&skel, 0, None, false, 1.0, 0.0);
        inst.set_slot_custom_region(
            0,
            Some(RuntimeRegionSpec {
                texture_id: 7,
                width: 40.0,
                height: 60.0,
                uv: [0.0, 0.0, 1.0, 1.0],
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                color: [1.0, 1.0, 1.0, 1.0],
            }),
        )
        .unwrap();
        inst.set_slot_dark_color(0, Some(Color { r: 0.8, g: 0.2, b: 0.1, a: 0.0 })).unwrap();
        inst.set_draw_order(&skel, Some(&[1, 0])).unwrap();
        inst.refresh_pose(&skel);
        build_render_data(&skel, &mut inst);

        assert_eq!(inst.draw_order, vec![1, 0]);
        assert_eq!(inst.commands.len(), 1);
        assert_eq!(inst.commands[0].texture_id, 7);
        assert!((inst.command_dark_colors[0].r - 0.8).abs() < 1e-4);
        let bounds = inst.compute_render_bounds().unwrap();
        assert!((bounds[0] + 20.0).abs() < 1e-2 && (bounds[2] - 20.0).abs() < 1e-2);
        assert!((bounds[1] + 30.0).abs() < 1e-2 && (bounds[3] - 30.0).abs() < 1e-2);

        // 隐藏 leg 骨后，其上的自定义区域不可见
        inst.set_bone_visible(&skel, 1, false, true).unwrap();
        inst.refresh_pose(&skel);
        build_render_data(&skel, &mut inst);
        assert!(inst.vertices.is_empty());

        // reset_instance 一键恢复全部状态
        inst.reset_instance(&skel);
        assert!(inst.controls.ext.dark_colors.is_empty());
        assert!(inst.controls.ext.draw_order_override.is_none());
        assert!(inst.skin_overrides.is_empty());
        assert_eq!(inst.draw_order, vec![0, 1]);
    }
}
