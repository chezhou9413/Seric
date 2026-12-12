// 多骨骼选择、分通道自动关键帧、IK/Physics 轨道写入与物理链/烘焙操作

use super::{EditorMode, SericApp, WorkMode};
use crate::config::i18n::Language;
use crate::config::keymap::ShortcutAction;
use seric_core::{
    BoneControl, BoneData, BonePose, BoneTrack, Constraint, Curve, IkConstraint, IkTrack,
    InheritMode, KeyframeF32, KeyframeIk, KeyframePhysics, KeyframeTransform, KeyframeVec2,
    PathConstraint, PathTrack, PhysicsConstraint, PhysicsOverride, PhysicsTrack, SkeletonInstance,
    TransformConstraint, TransformTrack, compile_skeleton,
};

// 骨骼关键帧通道掩码（避免单通道操作污染其他通道轨道）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyChannels {
    pub translate: bool,
    pub rotate: bool,
    pub scale: bool,
    pub shear: bool,
}

impl KeyChannels {
    pub const NONE: Self = Self { translate: false, rotate: false, scale: false, shear: false };
    pub const ALL: Self = Self { translate: true, rotate: true, scale: true, shear: true };
    pub const TRANSLATE: Self = Self { translate: true, rotate: false, scale: false, shear: false };
    pub const ROTATE: Self = Self { translate: false, rotate: true, scale: false, shear: false };
    pub const SCALE: Self = Self { translate: false, rotate: false, scale: true, shear: false };
    pub const SHEAR: Self = Self { translate: false, rotate: false, scale: false, shear: true };

    pub fn is_empty(self) -> bool {
        !self.translate && !self.rotate && !self.scale && !self.shear
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            translate: self.translate || other.translate,
            rotate: self.rotate || other.rotate,
            scale: self.scale || other.scale,
            shear: self.shear || other.shear,
        }
    }

    pub fn remove(self, other: Self) -> Self {
        Self {
            translate: self.translate && !other.translate,
            rotate: self.rotate && !other.rotate,
            scale: self.scale && !other.scale,
            shear: self.shear && !other.shear,
        }
    }

    pub fn label(self, lang: Language) -> String {
        let mut parts = Vec::new();
        if self.translate {
            parts.push(lang.text("位置", "Pos"));
        }
        if self.rotate {
            parts.push(lang.text("旋转", "Rot"));
        }
        if self.scale {
            parts.push(lang.text("缩放", "Scale"));
        }
        if self.shear {
            parts.push(lang.text("斜切", "Shear"));
        }
        if parts.is_empty() {
            "-".to_string()
        } else {
            parts.join("/")
        }
    }
}

// 时间轴摄影表轨道展示范围
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimelineScope {
    #[default]
    SelectedAndRelated,
    AllKeyed,
}

impl SericApp {
    // 单选指定骨骼（权重模式下同步目标骨并保留网格；物体/动画模式清空图像选区保持选区纯粹）
    pub fn select_single_bone(&mut self, bone_idx: usize) {
        if bone_idx >= self.document.skeleton.bones.len() {
            return;
        }
        if self.work_mode() == WorkMode::WeightPaint {
            self.select_weight_bone(bone_idx);
            self.request_outliner_anchor();
            return;
        }
        self.selection.selected_bone = bone_idx;
        self.selection.selected_bones.clear();
        self.selection.selected_bones.push(bone_idx);
        self.selection.selected_slot = None;
        self.selection.selected_slots.clear();
        self.request_outliner_anchor();
    }

    // Shift/Ctrl 切换骨骼多选状态（权重模式下保留当前网格选区）
    pub fn toggle_bone_selection(&mut self, bone_idx: usize) {
        if bone_idx >= self.document.skeleton.bones.len() {
            return;
        }
        let in_weight = self.work_mode() == WorkMode::WeightPaint;
        if !in_weight {
            self.selection.selected_slot = None;
            self.selection.selected_slots.clear();
        }
        if let Some(pos) = self.selection.selected_bones.iter().position(|&b| b == bone_idx) {
            if self.selection.selected_bones.len() > 1 {
                self.selection.selected_bones.remove(pos);
                self.selection.selected_bone = *self.selection.selected_bones.last().unwrap_or(&0);
                if in_weight {
                    self.mesh.weight_paint_bone = self.selection.selected_bone;
                }
            }
        } else {
            self.selection.selected_bones.push(bone_idx);
            self.selection.selected_bone = bone_idx;
            if in_weight {
                self.mesh.weight_paint_bone = bone_idx;
            }
        }
        if in_weight {
            let names: Vec<&str> = self
                .selection
                .selected_bones
                .iter()
                .filter_map(|&bi| self.document.skeleton.bones.get(bi).map(|b| b.name.as_str()))
                .collect();
            self.status_message = format!(
                "已多选 {} 根蒙皮骨骼：{}（主骨: {}）",
                names.len(),
                names.join(" + "),
                self.document
                    .skeleton
                    .bones
                    .get(self.mesh.weight_paint_bone)
                    .map(|b| b.name.as_str())
                    .unwrap_or("-")
            );
        }
        self.request_outliner_anchor();
    }

    // 批量设置多选骨骼集合（保留最后一项为主活动骨骼）
    pub fn set_bone_selection(&mut self, bones: Vec<usize>) {
        let count = self.document.skeleton.bones.len();
        let mut unique = Vec::new();
        for b in bones {
            if b < count && !unique.contains(&b) {
                unique.push(b);
            }
        }
        if unique.is_empty() {
            return;
        }
        self.selection.selected_bone = *unique.last().unwrap();
        self.selection.selected_bones = unique;
        if self.work_mode() == WorkMode::WeightPaint {
            self.mesh.weight_paint_bone = self.selection.selected_bone;
        } else {
            self.selection.selected_slot = None;
            self.selection.selected_slots.clear();
        }
        self.request_outliner_anchor();
    }

    // 选中指定骨骼及其全部后代子链（适合快速编辑头发、披风与肢体链）
    pub fn select_bone_chain(&mut self, root_bone: usize) {
        if root_bone >= self.document.skeleton.bones.len() {
            return;
        }
        let mut chain = vec![root_bone];
        for &b in &self.document.skeleton.update_order {
            if b != root_bone && self.document.skeleton.bones[b].parent.is_some_and(|p| chain.contains(&p)) {
                chain.push(b);
            }
        }
        let n = chain.len();
        self.selection.selected_bones = chain;
        self.selection.selected_bone = root_bone;
        if self.work_mode() == WorkMode::WeightPaint {
            self.mesh.weight_paint_bone = self.selection.selected_bone;
        } else {
            self.selection.selected_slot = None;
            self.selection.selected_slots.clear();
        }
        self.status_message = format!("已选中子链（共 {n} 根骨骼）");
    }

    pub fn is_bone_selected(&self, bone_idx: usize) -> bool {
        self.selection.selected_bone == bone_idx || self.selection.selected_bones.contains(&bone_idx)
    }

    // 修正删骨/撤销后的选区合法性，确保至少选中一根有效骨骼
    pub fn sanitize_bone_selection(&mut self) {
        let count = self.document.skeleton.bones.len();
        if count == 0 {
            self.selection.selected_bone = 0;
            self.selection.selected_bones.clear();
            return;
        }
        self.selection.selected_bones.retain(|&b| b < count);
        if self.selection.selected_bone >= count {
            self.selection.selected_bone = self.selection.selected_bones.last().copied().unwrap_or(count - 1);
        }
        if !self.selection.selected_bones.contains(&self.selection.selected_bone) {
            self.selection.selected_bones.push(self.selection.selected_bone);
        }
        self.sanitize_visibility_and_slots();
    }

    // 返回选区内的顶层骨骼（过滤掉父级也在选区内的子骨骼，避免 Move 时重复叠加位移）
    pub fn top_level_selected_bones(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for &b in &self.selection.selected_bones {
            if b >= self.document.skeleton.bones.len() {
                continue;
            }
            let mut ancestor_selected = false;
            let mut cur = self.document.skeleton.bones[b].parent;
            let mut guard = 0usize;
            while let Some(p) = cur {
                if self.selection.selected_bones.contains(&p) {
                    ancestor_selected = true;
                    break;
                }
                cur = self.document.skeleton.bones.get(p).and_then(|bd| bd.parent);
                guard += 1;
                if guard > self.document.skeleton.bones.len() {
                    break;
                }
            }
            if !ancestor_selected {
                out.push(b);
            }
        }
        if out.is_empty() && self.selection.selected_bone < self.document.skeleton.bones.len() {
            out.push(self.selection.selected_bone);
        }
        out
    }

    // 查询某骨骼是否正被活跃 IK 约束驱动，返回 (约束索引, 目标骨骼索引)
    pub fn find_active_ik_for_bone(&self, bone_idx: usize) -> Option<(usize, usize)> {
        for (ci, c) in self.document.skeleton.constraints.iter().enumerate() {
            if let Constraint::Ik(ik) = c
                && ik.enabled
                && ik.bones.contains(&bone_idx)
                && ik.target_bone < self.document.skeleton.bones.len()
            {
                let (mix, _, _, _, _) = self.effective_ik_state(ci, ik);
                if mix > 0.01 {
                    return Some((ci, ik.target_bone));
                }
            }
        }
        None
    }

    // 返回以指定骨骼作为 IK 目标的所有约束索引
    pub fn ik_constraints_for_target(&self, target_bone: usize) -> Vec<usize> {
        self.document.skeleton
            .constraints
            .iter()
            .enumerate()
            .filter_map(|(ci, c)| match c {
                Constraint::Ik(ik) if ik.target_bone == target_bone => Some(ci),
                _ => None,
            })
            .collect()
    }

    pub fn is_ik_target_bone(&self, bone_idx: usize) -> bool {
        self.document.skeleton
            .constraints
            .iter()
            .any(|c| matches!(c, Constraint::Ik(ik) if ik.target_bone == bone_idx))
    }

    pub fn has_physics_on_bone(&self, bone_idx: usize) -> bool {
        self.document.skeleton
            .constraints
            .iter()
            .any(|c| matches!(c, Constraint::Physics(p) if p.bone_index == bone_idx))
    }

    pub fn has_active_physics(&self) -> bool {
        self.document.instance.physics_enabled
            && self.document.skeleton.constraints.iter().any(|c| {
                matches!(c, Constraint::Physics(p) if p.enabled && p.mix > 1e-4)
            })
    }

    // 检测当前骨架是否存在任意生效的粒子发射器插槽
    pub fn has_active_particles(&self) -> bool {
        (0..self.document.skeleton.slots.len()).any(|si| {
            matches!(self.document.attachment(si), Some(seric_core::Attachment::Particle(_)))
        })
    }

    pub fn effective_ik_state(
        &self,
        constraint_idx: usize,
        ik: &IkConstraint,
    ) -> (f32, f32, bool, bool, bool) {
        if self.view.mode == EditorMode::Animate
            && let Some(Some(ov)) = self.document.instance.ik_overrides.get(constraint_idx)
        {
            return *ov;
        }
        (ik.mix, ik.softness, ik.bend_positive, ik.compress, ik.stretch)
    }

    pub fn effective_transform_state(
        &self,
        constraint_idx: usize,
        tc: &TransformConstraint,
    ) -> (f32, f32, f32, f32) {
        if self.view.mode == EditorMode::Animate
            && let Some(Some(ov)) = self.document.instance.transform_overrides.get(constraint_idx)
        {
            return *ov;
        }
        (tc.rotate_mix, tc.translate_mix, tc.scale_mix, tc.shear_mix)
    }

    pub fn effective_path_state(
        &self,
        constraint_idx: usize,
        pc: &PathConstraint,
    ) -> (f32, f32, f32, f32) {
        if self.view.mode == EditorMode::Animate
            && let Some(Some(ov)) = self.document.instance.path_overrides.get(constraint_idx)
        {
            return (
                ov.position.unwrap_or(pc.position),
                ov.spacing.unwrap_or(pc.spacing),
                ov.mix_rotate.unwrap_or(pc.mix_rotate),
                ov.mix_position.unwrap_or(pc.mix_position),
            );
        }
        (pc.position, pc.spacing, pc.mix_rotate, pc.mix_position)
    }

    pub fn effective_physics_state(&self, constraint_idx: usize, p: &PhysicsConstraint) -> PhysicsOverride {
        if self.view.mode == EditorMode::Animate
            && let Some(Some(ov)) = self.document.instance.physics_overrides.get(constraint_idx)
        {
            return *ov;
        }
        PhysicsOverride::from_constraint(p)
    }

    //时间标尺与教程使用同一套帧和节拍吸附规则。
    pub(crate) fn snap_timeline_time(&self, raw_time: f32) -> f32 {
        let duration = self.current_duration();
        if self.audio.beat_snap {
            let tracks = &self.document.skeleton.audio_tracks;
            let (bpm, start) = tracks.iter().find(|track| !track.muted).or_else(|| tracks.first())
                .map_or((120.0, 0.0), |track| (track.bpm, track.start_time));
            self.audio.snap_time(raw_time, bpm, start).clamp(0.0, duration)
        } else {
            self.document.dopesheet.snap_frame_time(raw_time, self.config.default_fps.max(1), duration)
        }
    }

    // 跳转到指定播放时间并清理未落帧的临时手动姿态
    pub fn seek_to_time(&mut self, time: f32) {
        let dur = self.current_duration();
        let target_t = time.clamp(0.0, dur);
        self.view.mode = EditorMode::Animate;
        self.document.playing = false;
        self.clear_pending_manual_edits();
        self.document.instance.reset_physics();
        self.document.instance.evaluate_at(&self.document.skeleton, target_t);
        self.invalidate_mesh_lattice();
        self.rebuild_render_data();
    }

    pub fn clear_pending_manual_edits(&mut self) {
        self.document.dirty_bones.clear();
        self.document.pending_manual_poses.clear();
        for (pad, coord) in self.document.skeleton.blend_pads.iter().zip(&mut self.document.instance.blend_pad_overrides) {
            if !pad.follow_cursor { *coord = None; }
        }
    }

    // 按指定通道批量应用骨骼姿态编辑（自动处理 Setup / Auto-Key / IK 链联动 / 未K脏标记）
    pub fn apply_edited_poses(
        &mut self,
        edits: &[(usize, BonePose)],
        channels: KeyChannels,
        ik_redirect_from: Option<usize>,
    ) {
        if edits.is_empty() || channels.is_empty() {
            return;
        }
        match self.view.mode {
            EditorMode::Setup => {
                let need_worlds = self.view.compensate_images || self.view.compensate_bones;
                let old_worlds = need_worlds.then(|| self.compute_setup_worlds());
                let edited_indices: Vec<usize> = edits.iter().map(|&(idx, _)| idx).collect();
                for &(idx, pose) in edits {
                    if idx < self.document.skeleton.bones.len() {
                        let old = self.document.skeleton.bones[idx].setup;
                        self.document.skeleton.bones[idx].setup = pose;
                        self.shift_control_limits_on_setup_move(idx, pose.x - old.x, pose.y - old.y);
                    }
                }
                if let Some(old_worlds) = old_worlds {
                    if self.view.compensate_bones {
                        let after_bone_worlds = self.compute_setup_worlds();
                        self.compensate_child_bones_after_edit(
                            &edited_indices,
                            &old_worlds,
                            &after_bone_worlds,
                        );
                    }
                    if self.view.compensate_images {
                        let new_worlds = self.compute_setup_worlds();
                        self.compensate_attachments_after_bone_edit(&old_worlds, &new_worlds);
                    }
                }
                self.refresh_pose();
            }
            EditorMode::Animate => {
                if self.document.auto_key {
                    let mut keyed_names: Vec<String> = Vec::new();
                    let mut ik_chain_bones: Vec<usize> = Vec::new();

                    for &(idx, mut pose) in edits {
                        if idx >= self.document.skeleton.bones.len() {
                            continue;
                        }
                        self.clamp_pose_for_bone(idx, &mut pose);
                        self.upsert_pose_channels(idx, pose, channels);
                        self.document.pending_manual_poses.remove(&idx);
                        if let Some(d) = self.document.dirty_bones.get_mut(&idx) {
                            *d = d.remove(channels);
                            if d.is_empty() {
                                self.document.dirty_bones.remove(&idx);
                            }
                        }
                        keyed_names.push(self.document.skeleton.bones[idx].name.clone());

                        // 若启用“IK 同步写链骨”，收集受该目标骨驱动的活跃 IK 链骨
                        if self.document.auto_key_bake_ik {
                            for ci in self.ik_constraints_for_target(idx) {
                                if let Some(Constraint::Ik(ik)) = self.document.skeleton.constraints.get(ci) {
                                    let (mix, _, _, _, _) = self.effective_ik_state(ci, ik);
                                    if mix > 0.01 {
                                        for &cb in &ik.bones {
                                            if !ik_chain_bones.contains(&cb) {
                                                ik_chain_bones.push(cb);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    self.refresh_pose();

                    // 先让 IK 求解刷新世界/局部姿态，再将解算后的受控链骨旋转写入关键帧
                    if !ik_chain_bones.is_empty() {
                        for &cb in &ik_chain_bones {
                            if let Some(&solved_pose) = self.document.instance.local_poses.get(cb) {
                                self.upsert_pose_channels(cb, solved_pose, KeyChannels::ROTATE);
                            }
                        }
                        self.refresh_pose();
                    }

                    let ch_str = channels.label(self.config.language);
                    let time = self.document.instance.time;
                    let names_preview = if keyed_names.len() <= 2 {
                        keyed_names.join("、")
                    } else {
                        format!("{} 等 {} 根", keyed_names[0], keyed_names.len())
                    };
                    let extra_ik = if !ik_chain_bones.is_empty() {
                        format!(" + IK链 {} 根(旋转)", ik_chain_bones.len())
                    } else if let Some(src_b) = ik_redirect_from
                        && let Some(src_bone) = self.document.skeleton.bones.get(src_b)
                    {
                        format!("（由 {} 重定向驱动）", src_bone.name)
                    } else {
                        String::new()
                    };
                    let msg = format!("● 自动插帧 @ {time:.2}s [{ch_str}] → {names_preview}{extra_ik}");
                    self.document.auto_key_feedback = Some((msg.clone(), 2.4));
                    self.status_message = msg;
                } else {
                    for &(idx, mut pose) in edits {
                        if idx >= self.document.skeleton.bones.len() {
                            continue;
                        }
                        self.clamp_pose_for_bone(idx, &mut pose);
                        self.document.pending_manual_poses.insert(idx, pose);
                        let entry = self.document.dirty_bones.entry(idx).or_insert(KeyChannels::NONE);
                        *entry = entry.merge(channels);
                        self.document.instance.local_poses[idx] = pose;
                    }
                    self.document.instance.update_world_transforms(&self.document.skeleton);
                    self.rebuild_render_data();
                    let ch_str = channels.label(self.config.language);
                    let key_lbl = self.config.keymap.label(ShortcutAction::InsertKeyframe);
                    self.status_message = format!(
                        "已暂存修改 [{ch_str}]（未开自动插帧，共 {} 根待记录，按 {key_lbl} 写入）",
                        self.document.dirty_bones.len()
                    );
                }
            }
        }
    }

    // 仅向指定通道写入关键帧，不触碰其他通道
    pub fn upsert_pose_channels(&mut self, bone_idx: usize, pose: BonePose, channels: KeyChannels) {
        if channels.is_empty() || bone_idx >= self.document.skeleton.bones.len() {
            return;
        }
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let setup = self.document.skeleton.bones[bone_idx].setup;
        let time = self.document.instance.time;
        let curve = self.document.active_curve;
        let anim = &mut self.document.skeleton.animations[anim_idx];

        let track = match anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) {
            Some(existing) => existing,
            None => {
                anim.bone_tracks.push(BoneTrack {
                    bone_index: bone_idx,
                    ..Default::default()
                });
                anim.bone_tracks.last_mut().unwrap()
            }
        };

        if channels.translate {
            if track.has_separate_translate() {
                upsert_f32(&mut track.translate_x, time, pose.x - setup.x, curve);
                upsert_f32(&mut track.translate_y, time, pose.y - setup.y, curve);
            } else {
                upsert_vec2(&mut track.translate, time, pose.x - setup.x, pose.y - setup.y, curve);
            }
        }
        if channels.rotate {
            upsert_f32(&mut track.rotate, time, pose.rotation - setup.rotation, curve);
        }
        if channels.scale {
            let sx = if setup.scale_x.abs() > 1e-5 { pose.scale_x / setup.scale_x } else { 1.0 };
            let sy = if setup.scale_y.abs() > 1e-5 { pose.scale_y / setup.scale_y } else { 1.0 };
            if track.has_separate_scale() {
                upsert_f32(&mut track.scale_x, time, sx, curve);
                upsert_f32(&mut track.scale_y, time, sy, curve);
            } else {
                upsert_vec2(&mut track.scale, time, sx, sy, curve);
            }
        }
        if channels.shear {
            if track.has_separate_shear() {
                upsert_f32(&mut track.shear_x, time, pose.shear_x - setup.shear_x, curve);
                upsert_f32(&mut track.shear_y, time, pose.shear_y - setup.shear_y, curve);
            } else {
                upsert_vec2(&mut track.shear, time, pose.shear_x - setup.shear_x, pose.shear_y - setup.shear_y, curve);
            }
        }
        self.tutorial.push_event("bone_pose_keyed");
        if channels.translate && self.tutorial.active.is_some() {
            self.tutorial.push_event(format!("position_keyed:{bone_idx}"));
        }
    }

    // 删除指定骨骼在当前时间附近、指定通道的关键帧
    pub fn delete_pose_channels_near_now(&mut self, bone_idx: usize, channels: KeyChannels) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        if let Some(track) = self.document.skeleton.animations[anim_idx]
            .bone_tracks
            .iter_mut()
            .find(|t| t.bone_index == bone_idx)
        {
            if channels.translate {
                remove_current_key(&mut track.translate, now, |k| k.time);
                remove_current_key(&mut track.translate_x, now, |k| k.time);
                remove_current_key(&mut track.translate_y, now, |k| k.time);
            }
            if channels.rotate {
                remove_current_key(&mut track.rotate, now, |k| k.time);
            }
            if channels.scale {
                remove_current_key(&mut track.scale, now, |k| k.time);
                remove_current_key(&mut track.scale_x, now, |k| k.time);
                remove_current_key(&mut track.scale_y, now, |k| k.time);
            }
            if channels.shear {
                remove_current_key(&mut track.shear, now, |k| k.time);
                remove_current_key(&mut track.shear_x, now, |k| k.time);
                remove_current_key(&mut track.shear_y, now, |k| k.time);
            }
        }
    }

    // 查询某骨骼的指定单通道在当前时间附近是否已有关键帧
    pub fn has_channel_key_near_now(&self, bone_idx: usize, channel: KeyChannels) -> bool {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return false;
        };
        let now = self.document.instance.time;
        let Some(track) = self.document.skeleton.animations[anim_idx]
            .bone_tracks
            .iter()
            .find(|t| t.bone_index == bone_idx)
        else {
            return false;
        };
        if channel.translate
            && (track.translate.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                || track.translate_x.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                || track.translate_y.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS))
        {
            return true;
        }
        if channel.rotate && track.rotate.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS) {
            return true;
        }
        if channel.scale
            && (track.scale.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                || track.scale_x.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                || track.scale_y.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS))
        {
            return true;
        }
        if channel.shear
            && (track.shear.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                || track.shear_x.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                || track.shear_y.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS))
        {
            return true;
        }
        false
    }

    // 一键将全部未 K 帧的脏修改精准写入各自改动通道
    pub fn commit_dirty_keyframes(&mut self) {
        if self.view.mode != EditorMode::Animate || self.document.dirty_bones.is_empty() {
            return;
        }
        self.push_history_snapshot();
        let pending: Vec<(usize, KeyChannels)> = self.document.dirty_bones.iter().map(|(&b, &c)| (b, c)).collect();
        let count = pending.len();
        for (bone_idx, ch) in pending {
            if let Some(&pose) = self
                .document.pending_manual_poses
                .get(&bone_idx)
                .or_else(|| self.document.instance.input_poses().get(bone_idx))
            {
                self.upsert_pose_channels(bone_idx, pose, ch);
            }
        }
        self.clear_pending_manual_edits();
        self.refresh_pose();
        let msg = format!("已将 {count} 根待记录骨骼的改动写入 {:.2}s 关键帧", self.document.instance.time);
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
    }

    // 快捷键 I：优先写入脏骨骼改动，否则给当前全部选中骨骼插入关键帧
    pub fn insert_keyframe_smart(&mut self) {
        if self.view.mode != EditorMode::Animate {
            return;
        }
        if !self.document.dirty_bones.is_empty() {
            self.commit_dirty_keyframes();
            return;
        }
        self.sanitize_bone_selection();
        let targets = self.selection.selected_bones.clone();
        if targets.is_empty() {
            return;
        }
        self.push_history_snapshot();
        for &idx in &targets {
            if let Some(&pose) = self.document.instance.input_poses().get(idx) {
                self.upsert_pose_channels(idx, pose, KeyChannels::ALL);
            }
        }
        self.refresh_pose();
        let msg = format!("已在 {:.2}s 为 {} 根选中骨骼插入关键帧", self.document.instance.time, targets.len());
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
    }

    // 快捷键 Shift+I：强制为当前选中骨骼写入位移/旋转/缩放/斜切全通道关键帧
    pub fn insert_keyframe_all_channels(&mut self) {
        self.view.mode = EditorMode::Animate;
        self.sanitize_bone_selection();
        let targets = self.selection.selected_bones.clone();
        if targets.is_empty() {
            return;
        }
        self.push_history_snapshot();
        for &idx in &targets {
            let pose = self
                .document.pending_manual_poses
                .remove(&idx)
                .or_else(|| self.document.instance.input_poses().get(idx).copied());
            self.document.dirty_bones.remove(&idx);
            if let Some(p) = pose {
                self.upsert_pose_channels(idx, p, KeyChannels::ALL);
            }
        }
        self.refresh_pose();
        let msg = format!("已在 {:.2}s 为 {} 根骨骼写入全通道关键帧", self.document.instance.time, targets.len());
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
    }

    // 写入 IK 约束参数关键帧（混合权重、软度、弯曲方向、压缩/拉伸）
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_ik_keyframe(
        &mut self,
        constraint_idx: usize,
        mix: f32,
        softness: f32,
        bend_positive: bool,
        compress: bool,
        stretch: bool,
    ) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        self.push_history_snapshot();
        let time = self.document.instance.time;
        let curve = self.document.active_curve;
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim.ik_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) {
            Some(t) => t,
            None => {
                anim.ik_tracks.push(IkTrack {
                    constraint_index: constraint_idx,
                    keys: Vec::new(),
                });
                anim.ik_tracks.last_mut().unwrap()
            }
        };
        if let Some(existing) = track.keys.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
            existing.mix = mix;
            existing.softness = softness;
            existing.bend_positive = bend_positive;
            existing.compress = compress;
            existing.stretch = stretch;
            existing.curve = curve;
        } else {
            track.keys.push(KeyframeIk {
                time,
                mix,
                softness,
                bend_positive,
                compress,
                stretch,
                curve,
            });
            track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        let cname = self
            .document.skeleton
            .constraints
            .get(constraint_idx)
            .map(|c| c.name())
            .unwrap_or("IK");
        let msg = format!("● 已写入 IK 关键帧 @ {time:.2}s → {cname} (Mix {:.0}%)", mix * 100.0);
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
    }

    // 写入 Transform 变换约束关键帧
    pub fn upsert_transform_keyframe(
        &mut self,
        constraint_idx: usize,
        rotate_mix: f32,
        translate_mix: f32,
        scale_mix: f32,
        shear_mix: f32,
    ) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        self.push_history_snapshot();
        let time = self.document.instance.time;
        let curve = self.document.active_curve;
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim
            .transform_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
        {
            Some(t) => t,
            None => {
                anim.transform_tracks.push(TransformTrack {
                    constraint_index: constraint_idx,
                    keys: Vec::new(),
                });
                anim.transform_tracks.last_mut().unwrap()
            }
        };
        if let Some(existing) = track.keys.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
            existing.rotate_mix = rotate_mix;
            existing.translate_mix = translate_mix;
            existing.scale_mix = scale_mix;
            existing.shear_mix = shear_mix;
            existing.curve = curve;
        } else {
            track.keys.push(KeyframeTransform {
                time,
                rotate_mix,
                translate_mix,
                scale_mix,
                shear_mix,
                curve,
            });
            track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        let cname = self
            .document.skeleton
            .constraints
            .get(constraint_idx)
            .map(|c| c.name())
            .unwrap_or("Transform");
        let msg = format!("● 已写入变换约束帧 @ {time:.2}s → {cname}");
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
    }

    pub fn delete_transform_keyframe_near_now(&mut self, constraint_idx: usize) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        if let Some(track) = self.document.skeleton.animations[anim_idx]
            .transform_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
        {
            remove_current_key(&mut track.keys, now, |k| k.time);
        }
        self.refresh_pose();
    }

    // 写入 Path 路径约束关键帧（进度、间距与旋转/位置混合度）
    pub fn upsert_path_keyframe(
        &mut self,
        constraint_idx: usize,
        position: f32,
        spacing: f32,
        mix_rotate: f32,
        mix_position: f32,
    ) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        self.push_history_snapshot();
        let time = self.document.instance.time;
        let curve = self.document.active_curve;
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim
            .path_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
        {
            Some(t) => t,
            None => {
                anim.path_tracks.push(PathTrack {
                    constraint_index: constraint_idx,
                    position: Vec::new(),
                    spacing: Vec::new(),
                    mix: Vec::new(),
                });
                anim.path_tracks.last_mut().unwrap()
            }
        };
        let upsert_f = |keys: &mut Vec<KeyframeF32>, val: f32| {
            if let Some(k) = keys.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
                k.value = val;
                k.curve = curve;
            } else {
                keys.push(KeyframeF32 { time, value: val, curve });
                keys.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
        };
        upsert_f(&mut track.position, position);
        upsert_f(&mut track.spacing, spacing);
        if let Some(k) = track.mix.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
            k.x = mix_rotate;
            k.y = mix_position;
            k.curve = curve;
        } else {
            track.mix.push(KeyframeVec2 {
                time,
                x: mix_rotate,
                y: mix_position,
                curve,
            });
            track.mix.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        if self.tutorial.active.is_some() {
            self.tutorial.push_event(format!("path_key:{constraint_idx}"));
        }
        self.tutorial.push_event("path_key_start");
        if self.tutorial.active.is_some() && track.position.iter().any(|key|
            (key.time - time).abs() >= 0.08 && (key.value - position).abs() >= 0.08)
        {
            self.tutorial.push_event("path_key_animated");
        }
        self.refresh_pose();
        let cname = self
            .document.skeleton
            .constraints
            .get(constraint_idx)
            .map(|c| c.name())
            .unwrap_or("Path");
        let msg = format!("● 已写入路径约束帧 @ {time:.2}s → {cname}");
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
    }

    pub fn delete_path_keyframe_near_now(&mut self, constraint_idx: usize) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        if let Some(track) = self.document.skeleton.animations[anim_idx]
            .path_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
        {
            remove_current_key(&mut track.position, now, |k| k.time);
            remove_current_key(&mut track.spacing, now, |k| k.time);
            remove_current_key(&mut track.mix, now, |k| k.time);
        }
        self.refresh_pose();
    }

    pub fn delete_ik_keyframe_near_now(&mut self, constraint_idx: usize) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        if let Some(track) = self.document.skeleton.animations[anim_idx]
            .ik_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
        {
            remove_current_key(&mut track.keys, now, |k| k.time);
        }
        self.refresh_pose();
    }

    // 写入物理约束全参数关键帧（总权重 / 惯性 / 力度 / 阻尼 / 质量 / 风力 / 风向 / 重力）
    pub fn upsert_physics_keyframe(&mut self, constraint_idx: usize, ov: PhysicsOverride) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        self.push_history_snapshot();
        let time = self.document.instance.time;
        let curve = self.document.active_curve;
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim.physics_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) {
            Some(t) => t,
            None => {
                anim.physics_tracks.push(PhysicsTrack {
                    constraint_index: constraint_idx,
                    keys: Vec::new(),
                });
                anim.physics_tracks.last_mut().unwrap()
            }
        };
        if let Some(existing) = track.keys.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
            existing.mix = ov.mix;
            existing.wind = ov.wind;
            existing.gravity = ov.gravity;
            existing.inertia = Some(ov.inertia);
            existing.strength = Some(ov.strength);
            existing.damping = Some(ov.damping);
            existing.mass = Some(ov.mass);
            existing.wind_angle = Some(ov.wind_angle);
            existing.curve = curve;
        } else {
            track.keys.push(KeyframePhysics {
                time,
                mix: ov.mix,
                wind: ov.wind,
                gravity: ov.gravity,
                inertia: Some(ov.inertia),
                strength: Some(ov.strength),
                damping: Some(ov.damping),
                mass: Some(ov.mass),
                wind_angle: Some(ov.wind_angle),
                curve,
            });
            track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        let cname = self
            .document.skeleton
            .constraints
            .get(constraint_idx)
            .map(|c| c.name())
            .unwrap_or("Physics");
        let msg = format!(
            "● 已写入物理关键帧 @ {time:.2}s → {cname} (混合 {:.0}% / 风 {:.2}@{:.0}°)",
            ov.mix * 100.0,
            ov.wind,
            ov.wind_angle
        );
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
    }

    pub fn delete_physics_keyframe_near_now(&mut self, constraint_idx: usize) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        if let Some(track) = self.document.skeleton.animations[anim_idx]
            .physics_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
        {
            remove_current_key(&mut track.keys, now, |k| k.time);
        }
        self.refresh_pose();
    }

    // 为选中骨骼一键新建带专属世界目标骨的 IK 约束，创建完即可直接拖拽目标骨
    pub fn add_ik_with_target_bone(&mut self) {
        let sel = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        self.push_history_snapshot();

        let bones = match self.document.skeleton.bones[sel].parent {
            Some(p) if p > 0 => vec![p, sel],
            _ => vec![sel],
        };
        // 将新目标骨放置在当前末端骨骼尖端的世界位置（挂到根骨骼下方便自由拖拽）
        let mut setup_inst = SkeletonInstance::new(&self.document.skeleton);
        setup_inst.reset_to_setup_pose(&self.document.skeleton);
        setup_inst.update_world_transforms(&self.document.skeleton);
        let tip_world = setup_inst.world_transforms[sel]
            .transform_point(seric_core::Vec2::new(self.document.skeleton.bones[sel].length.max(16.0), 0.0));
        let root_local = setup_inst.world_transforms[0]
            .inverse()
            .map(|inv| inv.transform_point(tip_world))
            .unwrap_or(tip_world);

        let target_idx = self.document.skeleton.bones.len();
        let src_name = self.document.skeleton.bones[sel].name.clone();
        self.document.skeleton.bones.push(BoneData {
            name: format!("IK目标_{src_name}"),
            parent: Some(0),
            length: 18.0,
            inherit: InheritMode::Normal,
            setup: BonePose {
                x: root_local.x,
                y: root_local.y,
                ..BonePose::default()
            },
            control: Some(BoneControl::ik_target()),
        });
        self.document.skeleton.constraints.push(Constraint::Ik(IkConstraint {
            name: format!("IK_{src_name}"),
            bones,
            target_bone: target_idx,
            mix: 1.0,
            bend_positive: true,
            softness: 4.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }));
        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.status_message = format!("创建 IK 失败: {err}");
            return;
        }
        self.select_single_bone(target_idx);
        self.view.tool = super::TransformTool::Move;
        self.refresh_pose();
        self.status_message = format!("已创建 IK 与目标骨 'IK目标_{src_name}'，可直接拖拽驱动");
    }

    // 一键为当前骨骼及其后代子链按梯度参数挂载整条物理链（丝带/头发/尾巴）
    pub fn add_physics_chain_from_selected(&mut self) {
        let root = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        let mut chain = vec![root];
        for &b in &self.document.skeleton.update_order {
            if b != root && self.document.skeleton.bones[b].parent.is_some_and(|p| chain.contains(&p)) {
                chain.push(b);
            }
        }
        let mut added = 0usize;
        self.push_history_snapshot();
        let total = chain.len().max(1);
        for (i, &bone_idx) in chain.iter().enumerate() {
            if self.has_physics_on_bone(bone_idx) {
                continue;
            }
            let ratio = i as f32 / (total.saturating_sub(1).max(1)) as f32;
            let mut phy = PhysicsConstraint::new_default(
                format!("物理_{}", self.document.skeleton.bones[bone_idx].name),
                bone_idx,
            );
            // 越靠末端越柔和、惯性更大、弹性略减，自然形成波浪拖尾
            phy.inertia = 0.55 + ratio * 0.40;
            phy.strength = 52.0 - ratio * 22.0;
            phy.damping = 0.86 - ratio * 0.14;
            phy.gravity = 0.30 + ratio * 0.35;
            phy.wind = 0.20 + ratio * 0.30;
            phy.rotate_mix = 0.65 + ratio * 0.35;
            phy.translate_mix = 0.08 + ratio * 0.14;
            self.document.skeleton.constraints.push(Constraint::Physics(phy));
            added += 1;
        }
        self.document.instance.reset_physics();
        self.refresh_pose();
        self.status_message = if added > 0 {
            format!("已为骨骼链批量添加 {added} 条渐变物理约束")
        } else {
            "当前骨骼链已全部挂载物理约束".to_string()
        };
    }

    // 将当前动画的物理飘动烘焙写入普通骨骼关键帧
    pub fn bake_physics_to_current_anim(&mut self) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            self.status_message = "当前没有可烘焙的动画片段".to_string();
            return;
        };
        let before = self.document.skeleton.clone();
        match SkeletonInstance::bake_physics_to_animation_with_dir(
            &mut self.document.skeleton,
            anim_idx,
            self.physics.physics_bake_fps,
            self.physics.physics_bake_warmup,
            self.document.instance.physics_wind_offset,
            self.document.instance.physics_wind_angle_deg,
            self.document.instance.physics_gravity_scale,
        ) {
            Ok(bone_count) => {
                if self.physics.physics_bake_disable_after {
                    for c in &mut self.document.skeleton.constraints {
                        if let Constraint::Physics(p) = c {
                            p.enabled = false;
                        }
                    }
                }
                self.document.history.record(before);
                self.document.instance.reset_physics();
                self.clear_pending_manual_edits();
                self.refresh_pose();
                self.status_message = format!(
                    "已将 {bone_count} 根物理骨骼按 {} FPS（预热 {} 圈）烘焙为关键帧{}",
                    self.physics.physics_bake_fps,
                    self.physics.physics_bake_warmup,
                    if self.physics.physics_bake_disable_after { "，并已自动关闭对应物理避免双重叠加" } else { "" }
                );
            }
            Err(err) => {
                self.status_message = format!("物理烘焙失败: {err}");
            }
        }
    }
}

//同一通道只删除距播放头最近的一项，紧邻的导入子帧保持原样。
pub(super) fn remove_current_key<T>(keys: &mut Vec<T>, now: f32, time: impl Fn(&T) -> f32) {
    let nearest = keys.iter().enumerate()
        .map(|(i, k)| (i, (time(k) - now).abs()))
        .filter(|&(_, delta)| delta <= super::KEY_EPS)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((index, _)) = nearest { keys.remove(index); }
}

//写入标量通道。
fn upsert_f32(keys: &mut Vec<KeyframeF32>, time: f32, value: f32, curve: Curve) {
    if let Some(existing) = keys.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
        existing.value = value;
        existing.curve = curve;
    } else {
        keys.push(KeyframeF32 { time, value, curve });
        keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
}

fn upsert_vec2(keys: &mut Vec<KeyframeVec2>, time: f32, x: f32, y: f32, curve: Curve) {
    if let Some(existing) = keys.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
        existing.x = x;
        existing.y = y;
        existing.curve = curve;
    } else {
        keys.push(KeyframeVec2 { time, x, y, curve });
        keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
}
