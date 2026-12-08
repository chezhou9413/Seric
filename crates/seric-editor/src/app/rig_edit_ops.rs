// 骨骼拓扑编辑操作：交互挤出、多段细分、反细分/溶解合并、对齐子骨与骨骼补偿

use super::bone_edit_ops::dedup_name;
use super::session::{AxisConstraint, BoneExtrudeDraft, BoneSubdivideDraft};
use super::skeleton_ops::transform_rigid_attachment;
use super::{EditorMode, SericApp};
use seric_core::{
    Affine2D, Attachment, BoneData, BonePose, BoneWeight, InheritMode, SkeletonInstance, Vec2,
    compile_skeleton, decompose_affine_to_pose, remove_bone,
};
use std::collections::HashSet;

impl SericApp {
    // 物体模式开启从当前选中骨骼末端交互式挤出子骨骼
    pub fn begin_bone_extrude(&mut self) -> bool {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "挤出骨骼请在物体（Setup）模式下使用".to_string();
            return false;
        }
        self.sanitize_bone_selection();
        let parent_bone = self
            .selection
            .selected_bone
            .min(self.document.skeleton.bones.len().saturating_sub(1));
        if parent_bone >= self.document.skeleton.bones.len() {
            return false;
        }
        let worlds = self.compute_setup_worlds();
        let w = worlds[parent_bone];
        let len = self.document.skeleton.bones[parent_bone].length;
        let origin_world = w.transform_point(Vec2::new(len, 0.0));
        let dir_raw = w.transform_point(Vec2::new(len + 1.0, 0.0));
        let init_dir = Vec2::new(dir_raw.x - origin_world.x, dir_raw.y - origin_world.y);
        let init_dir = if init_dir.length() > 1e-4 {
            let inv = 1.0 / init_dir.length();
            Vec2::new(init_dir.x * inv, init_dir.y * inv)
        } else {
            Vec2::new(1.0, 0.0)
        };
        self.view.path_draw = None;
        self.view.modal_transform = None;
        self.view.bone_subdivide = None;
        self.view.mesh_subdivide = None;
        self.view.auto_mesh = None;
        self.view.viewport_context_menu = None;
        self.view.bone_extrude = Some(BoneExtrudeDraft {
            parent_bone,
            origin_world,
            axis: AxisConstraint::None,
            locked_length: None,
            length_input: String::new(),
            last_world_dir: init_dir,
            scroll_accum: 0.0,
        });
        let pname = &self.document.skeleton.bones[parent_bone].name;
        self.status_message = format!(
            "挤出骨骼（起点：'{pname}' 骨尾）— 左键/Enter 连挤 · 滚轮/输数字定骨长 · X/Y 锁轴 · 右键/Esc 结束"
        );
        true
    }

    // 提交当前挤出骨骼并自动将新骨尾设为下一节起点（支持连续挤出整条链）
    pub fn commit_bone_extrude(&mut self, world_tip: Vec2, snap_15deg: bool) -> Option<usize> {
        let draft = self.view.bone_extrude.clone()?;
        if draft.parent_bone >= self.document.skeleton.bones.len() {
            self.view.bone_extrude = None;
            return None;
        }
        let raw_delta = Vec2::new(
            world_tip.x - draft.origin_world.x,
            world_tip.y - draft.origin_world.y,
        );
        let raw_len = raw_delta.length();
        if raw_len < 3.0 {
            return None;
        }
        let snapped_tip = if snap_15deg {
            let deg = raw_delta.y.atan2(raw_delta.x).to_degrees();
            let rad = ((deg / 15.0).round() * 15.0).to_radians();
            Vec2::new(
                draft.origin_world.x + rad.cos() * raw_len,
                draft.origin_world.y + rad.sin() * raw_len,
            )
        } else {
            world_tip
        };

        let worlds = self.compute_setup_worlds();
        let parent_w = worlds[draft.parent_bone];
        let parent_inv = parent_w.inverse().unwrap_or(Affine2D::IDENTITY);
        let parent_len = self.document.skeleton.bones[draft.parent_bone].length;
        let local_origin = Vec2::new(parent_len, 0.0);
        let local_tip = parent_inv.transform_point(snapped_tip);
        let local_delta = Vec2::new(local_tip.x - local_origin.x, local_tip.y - local_origin.y);
        let local_len = local_delta.length().clamp(4.0, 500.0);
        let local_rot = local_delta.y.atan2(local_delta.x).to_degrees();

        let before = self.document.skeleton.clone();
        let mut used_names: HashSet<String> = self
            .document
            .skeleton
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let pname = self.document.skeleton.bones[draft.parent_bone].name.clone();
        let stem = if pname == "root" {
            "骨骼".to_string()
        } else {
            pname
        };
        let name = dedup_name(&stem, &mut used_names);
        let new_idx = self.document.skeleton.bones.len();
        self.document.skeleton.bones.push(BoneData {
            name: name.clone(),
            parent: Some(draft.parent_bone),
            length: local_len,
            inherit: InheritMode::Normal,
            setup: BonePose {
                x: parent_len,
                y: 0.0,
                rotation: local_rot,
                scale_x: 1.0,
                scale_y: 1.0,
                shear_x: 0.0,
                shear_y: 0.0,
            },
            control: None,
        });

        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("挤出骨骼失败: {err}");
            return None;
        }
        self.document.history.record(before);
        self.clear_pending_manual_edits();
        self.document.instance.reset_physics();
        self.select_single_bone(new_idx);
        self.selection.selected_slot = None;
        self.selection.collapsed_bones.remove(&draft.parent_bone);
        self.refresh_pose();

        let next_worlds = self.compute_setup_worlds();
        let next_origin = next_worlds[new_idx].transform_point(Vec2::new(local_len, 0.0));
        let next_dir_pt = next_worlds[new_idx].transform_point(Vec2::new(local_len + 1.0, 0.0));
        let nd = Vec2::new(next_dir_pt.x - next_origin.x, next_dir_pt.y - next_origin.y);
        let nd_len = nd.length();
        let next_dir = if nd_len > 1e-4 {
            Vec2::new(nd.x / nd_len, nd.y / nd_len)
        } else {
            draft.last_world_dir
        };
        self.view.bone_extrude = Some(BoneExtrudeDraft {
            parent_bone: new_idx,
            origin_world: next_origin,
            axis: AxisConstraint::None,
            locked_length: None,
            length_input: String::new(),
            last_world_dir: next_dir,
            scroll_accum: 0.0,
        });
        self.status_message = format!(
            "已挤出子骨骼 '{name}'（长度 {:.0}px）— 可继续点击/Enter 连挤，右键/Esc 结束",
            local_len
        );
        Some(new_idx)
    }

    // 结束当前交互挤出骨骼模式（保留已提交的骨骼）
    pub fn cancel_bone_extrude(&mut self) {
        if self.view.bone_extrude.take().is_some() {
            self.status_message = "已退出挤出骨骼模式".to_string();
        }
    }

    // 开启 Blender 风格交互式细分骨骼预览（滚轮 / 输入段数实时预览，左键或 Enter 确认，右键或 Esc 取消）
    pub fn begin_bone_subdivide(&mut self) -> bool {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "细分骨骼请在物体（Setup）模式下使用".to_string();
            return false;
        }
        self.sanitize_bone_selection();
        let targets: Vec<usize> = self
            .selection
            .selected_bones
            .iter()
            .copied()
            .filter(|&bi| {
                self.document
                    .skeleton
                    .bones
                    .get(bi)
                    .is_some_and(|b| b.length >= 2.0)
            })
            .collect();
        if targets.is_empty() {
            self.status_message = "选中骨骼长度为 0，无法细分".to_string();
            return false;
        }
        self.view.path_draw = None;
        self.view.bone_extrude = None;
        self.view.modal_transform = None;
        self.view.mesh_subdivide = None;
        self.view.auto_mesh = None;
        self.view.viewport_context_menu = None;
        self.view.bone_subdivide = Some(BoneSubdivideDraft {
            targets,
            segments: 2,
            digit_buffer: String::new(),
            scroll_accum: 0.0,
        });
        self.status_message =
            "细分骨骼（2 段）— 滚轮 / 输入数字调整段数，左键或 Enter 确认，右键或 Esc 取消".to_string();
        true
    }

    // 提交当前交互细分骨骼预览
    pub fn commit_bone_subdivide(&mut self) -> usize {
        let Some(draft) = self.view.bone_subdivide.take() else {
            return 0;
        };
        if !draft.targets.is_empty() {
            self.selection.selected_bones = draft.targets.clone();
            self.selection.selected_bone = draft.targets[0];
        }
        self.subdivide_selected_bones(draft.segments)
    }

    // 取消当前交互细分骨骼预览
    pub fn cancel_bone_subdivide(&mut self) {
        if self.view.bone_subdivide.take().is_some() {
            self.status_message = "已取消细分骨骼".to_string();
        }
    }

    // 将选中骨骼均分为 segments 段首尾相连的子链，并自动把原骨尾侧子骨承接到新末端
    pub fn subdivide_selected_bones(&mut self, segments: usize) -> usize {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "细分骨骼请在物体（Setup）模式下使用".to_string();
            return 0;
        }
        let segments = segments.clamp(2, 24);
        self.sanitize_bone_selection();
        let targets: Vec<usize> = self
            .selection
            .selected_bones
            .iter()
            .copied()
            .filter(|&bi| {
                self.document
                    .skeleton
                    .bones
                    .get(bi)
                    .is_some_and(|b| b.length >= 2.0)
            })
            .collect();
        if targets.is_empty() {
            self.status_message = "选中骨骼长度为 0，无法细分".to_string();
            return 0;
        }

        let before = self.document.skeleton.clone();
        let mut used_names: HashSet<String> = self
            .document
            .skeleton
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let orig_count = self.document.skeleton.bones.len();
        let mut new_selection = Vec::new();
        let mut added_total = 0usize;

        for bi in targets {
            let orig_len = self.document.skeleton.bones[bi].length;
            let orig_name = self.document.skeleton.bones[bi].name.clone();
            let orig_inherit = self.document.skeleton.bones[bi].inherit;
            let seg_len = orig_len / segments as f32;
            self.document.skeleton.bones[bi].length = seg_len;
            self.selection.collapsed_bones.remove(&bi);
            new_selection.push(bi);

            let mut prev = bi;
            for _ in 1..segments {
                let name = dedup_name(&orig_name, &mut used_names);
                let new_idx = self.document.skeleton.bones.len();
                self.document.skeleton.bones.push(BoneData {
                    name,
                    parent: Some(prev),
                    length: seg_len,
                    inherit: orig_inherit,
                    setup: BonePose {
                        x: seg_len,
                        y: 0.0,
                        rotation: 0.0,
                        scale_x: 1.0,
                        scale_y: 1.0,
                        shear_x: 0.0,
                        shear_y: 0.0,
                    },
                    control: None,
                });
                new_selection.push(new_idx);
                prev = new_idx;
                added_total += 1;
            }
            let tail_bone = prev;
            let shift_x = orig_len - seg_len;
            // 原先位于骨尾后半段的子骨骼平移挂接到新末端，世界位置保持不变
            for ci in 0..orig_count {
                if self.document.skeleton.bones[ci].parent == Some(bi)
                    && self.document.skeleton.bones[ci].setup.x >= orig_len * 0.5
                {
                    self.document.skeleton.bones[ci].parent = Some(tail_bone);
                    self.document.skeleton.bones[ci].setup.x -= shift_x;
                }
            }
        }

        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("细分骨骼失败: {err}");
            return 0;
        }

        self.document.history.record(before);
        self.clear_pending_manual_edits();
        self.document.instance.reset_physics();
        if !new_selection.is_empty() {
            self.selection.selected_bones = new_selection.clone();
            self.selection.selected_bone = new_selection[0];
        }
        self.refresh_pose();
        self.status_message = format!("已将选中骨骼细分为 {segments} 段（新增 {added_total} 根子骨）");
        added_total
    }

    // 反细分 / 溶解选中骨骼：无损把子骨骼、插槽与网格权重合并回父骨骼，共线骨链自动衔接骨长
    pub fn dissolve_selected_bones(&mut self) -> usize {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "溶解 / 反细分骨骼请在物体（Setup）模式下使用".to_string();
            return 0;
        }
        self.sanitize_bone_selection();
        let mut targets: Vec<usize> = self
            .selection
            .selected_bones
            .iter()
            .copied()
            .filter(|&b| b > 0 && b < self.document.skeleton.bones.len())
            .collect();
        if targets.is_empty() {
            self.status_message = "根骨骼不能溶解，请选中非根骨骼".to_string();
            return 0;
        }
        // 按层级深度从子到父排序，确保多选整条链时先合并末端再向上收缩
        targets.sort_by_key(|&b| std::cmp::Reverse(self.bone_depth(b)));

        let before = self.document.skeleton.clone();
        let mut dissolved = 0usize;
        let mut final_focus = 0usize;

        for pos in 0..targets.len() {
            let bi = targets[pos];
            if bi == 0 || bi >= self.document.skeleton.bones.len() {
                continue;
            }
            let worlds = self.compute_setup_worlds();
            let parent_idx = self.document.skeleton.bones[bi].parent.unwrap_or(0);
            let old_w = worlds[bi];
            let parent_w = worlds[parent_idx];
            let rel = parent_w
                .inverse()
                .map(|inv| inv.mul(old_w))
                .unwrap_or(Affine2D::IDENTITY);

            // 若当前骨骼共线接在父骨骨尾，把骨长无缝合并回父骨（实现细分↔反细分对称闭环）
            let b_setup = self.document.skeleton.bones[bi].setup;
            let b_len = self.document.skeleton.bones[bi].length;
            let p_len = self.document.skeleton.bones[parent_idx].length;
            if b_setup.y.abs() < 4.0
                && b_setup.rotation.abs() < 15.0
                && (b_setup.x - p_len).abs() < 4.0
            {
                let merged = (p_len + b_len * b_setup.scale_x.abs()).clamp(0.0, 500.0);
                self.document.skeleton.bones[parent_idx].length = merged;
            }

            // 直接子骨骼无损重挂到父骨，保持世界变换不变
            let parent_inv = parent_w.inverse().unwrap_or(Affine2D::IDENTITY);
            let bone_count = self.document.skeleton.bones.len();
            for ci in 0..bone_count {
                if self.document.skeleton.bones[ci].parent == Some(bi) {
                    let child_rel = parent_inv.mul(worlds[ci]);
                    self.document.skeleton.bones[ci].parent = Some(parent_idx);
                    self.document.skeleton.bones[ci].setup = decompose_affine_to_pose(child_rel);
                }
            }

            // 挂接在当前骨骼上的全部插槽无损转移到父骨
            let affected_slots: HashSet<usize> = self
                .document
                .skeleton
                .slots
                .iter()
                .enumerate()
                .filter_map(|(si, s)| (s.bone_index == bi).then_some(si))
                .collect();
            for &si in &affected_slots {
                let slot = &mut self.document.skeleton.slots[si];
                if let Some(att) = slot.attachment.as_mut() {
                    rebind_attachment_space(att, rel);
                }
                for att in &mut slot.extra_attachments {
                    rebind_attachment_space(att, rel);
                }
                slot.bone_index = parent_idx;
            }
            for skin in &mut self.document.skeleton.skins {
                for entry in &mut skin.entries {
                    if affected_slots.contains(&entry.slot_index) {
                        rebind_attachment_space(&mut entry.attachment, rel);
                    }
                }
            }

            // 所有网格/多边形附件中引用当前骨骼的权重转移并合并到父骨
            transfer_bone_weights_in_skeleton(&mut self.document.skeleton, bi, parent_idx, rel);

            if let Err(err) = remove_bone(&mut self.document.skeleton, bi) {
                self.document.skeleton = before;
                self.status_message = format!("溶解骨骼失败: {err}");
                return 0;
            }
            dissolved += 1;
            final_focus = if parent_idx > bi {
                parent_idx - 1
            } else {
                parent_idx
            };
            for rem in &mut targets[(pos + 1)..] {
                if *rem > bi {
                    *rem -= 1;
                }
            }
        }

        if dissolved == 0 {
            return 0;
        }
        let cur_anim = self.document.instance.current_animation;
        let cur_time = self.document.instance.time;
        let active_skins = self.document.instance.effective_skins().to_vec();
        let mut next_inst = SkeletonInstance::new(&self.document.skeleton);
        next_inst.set_skins(&self.document.skeleton, &active_skins);
        next_inst.set_animation(&self.document.skeleton, cur_anim, true);
        next_inst.time = cur_time;
        self.document.instance = next_inst;

        self.document.history.record(before);
        self.clear_pending_manual_edits();
        self.sanitize_visibility_and_slots();
        self.select_single_bone(final_focus.min(self.document.skeleton.bones.len().saturating_sub(1)));
        self.refresh_pose();
        self.status_message = format!("已溶解 / 反细分 {dissolved} 根骨骼并合并到父骨");
        dissolved
    }

    // 自动将选中骨骼的朝向与骨长精准对齐到首个子骨骼原点（自动保持子骨和图像原位不动）
    pub fn align_selected_bone_to_child(&mut self) -> bool {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "对齐到子骨骼请在物体（Setup）模式下使用".to_string();
            return false;
        }
        self.sanitize_bone_selection();
        let bi = self.selection.selected_bone;
        if bi >= self.document.skeleton.bones.len() {
            return false;
        }
        let Some(child_idx) = self
            .document
            .skeleton
            .bones
            .iter()
            .position(|b| b.parent == Some(bi))
        else {
            self.status_message = "当前骨骼没有子骨骼，无法对齐".to_string();
            return false;
        };

        let old_worlds = self.compute_setup_worlds();
        let bone_w = old_worlds[bi];
        let child_w = old_worlds[child_idx];
        let parent_w = self.document.skeleton.bones[bi]
            .parent
            .and_then(|p| old_worlds.get(p).copied())
            .unwrap_or(Affine2D::IDENTITY);
        let parent_inv = parent_w.inverse().unwrap_or(Affine2D::IDENTITY);
        let bone_local = parent_inv.transform_point(Vec2::new(bone_w.tx, bone_w.ty));
        let child_local = parent_inv.transform_point(Vec2::new(child_w.tx, child_w.ty));
        let delta = Vec2::new(child_local.x - bone_local.x, child_local.y - bone_local.y);
        let dist = delta.length();
        if dist < 1e-3 {
            self.status_message = "子骨骼与当前骨骼原点重合，无需对齐".to_string();
            return false;
        }

        self.push_history_snapshot();
        let scale_x = self.document.skeleton.bones[bi].setup.scale_x.abs().max(1e-4);
        self.document.skeleton.bones[bi].setup.rotation = delta.y.atan2(delta.x).to_degrees();
        self.document.skeleton.bones[bi].length = (dist / scale_x).clamp(1.0, 500.0);

        let after_worlds = self.compute_setup_worlds();
        self.compensate_child_bones_after_edit(&[bi], &old_worlds, &after_worlds);
        let final_worlds = self.compute_setup_worlds();
        self.compensate_attachments_after_bone_edit(&old_worlds, &final_worlds);
        self.refresh_pose();
        let bname = &self.document.skeleton.bones[bi].name;
        let cname = &self.document.skeleton.bones[child_idx].name;
        self.status_message = format!("已将骨骼 '{bname}' 对齐指向子骨 '{cname}'（子骨与图像原位不变）");
        true
    }

    // 骨骼补偿：物体模式编辑父骨后反向补偿其未选中的直接子骨，保持子骨子树世界姿态不变
    pub(crate) fn compensate_child_bones_after_edit(
        &mut self,
        edited_bones: &[usize],
        old_worlds: &[Affine2D],
        new_worlds: &[Affine2D],
    ) {
        let edited_set: HashSet<usize> = edited_bones.iter().copied().collect();
        let count = self.document.skeleton.bones.len().min(old_worlds.len()).min(new_worlds.len());
        for ci in 0..count {
            if edited_set.contains(&ci) {
                continue;
            }
            let Some(p) = self.document.skeleton.bones[ci].parent else {
                continue;
            };
            if !edited_set.contains(&p) {
                continue;
            }
            if let Some(inv) = new_worlds[p].inverse() {
                let rel = inv.mul(old_worlds[ci]);
                self.document.skeleton.bones[ci].setup = decompose_affine_to_pose(rel);
            }
        }
    }

    fn bone_depth(&self, mut idx: usize) -> usize {
        let mut depth = 0usize;
        let limit = self.document.skeleton.bones.len();
        while let Some(p) = self.document.skeleton.bones.get(idx).and_then(|b| b.parent) {
            depth += 1;
            idx = p;
            if depth > limit {
                break;
            }
        }
        depth
    }
}

// 换算附件到新父骨空间（对带权重的网格同样同步更新基坐标 vertices）
pub(crate) fn rebind_attachment_space(att: &mut Attachment, rel: Affine2D) {
    match att {
        Attachment::Mesh(m) => {
            for v in &mut m.vertices {
                *v = rel.transform_point(*v);
            }
        }
        _ => transform_rigid_attachment(att, rel),
    }
}

// 将整副骨架内所有引用 from_bone 的顶点权重无损合并到 to_bone
fn transfer_bone_weights_in_skeleton(
    skeleton: &mut seric_core::SkeletonData,
    from_bone: usize,
    to_bone: usize,
    rel: Affine2D,
) {
    let apply_att = |att: &mut Attachment| match att {
        Attachment::Mesh(m) => transfer_weight_lists(&mut m.weights, from_bone, to_bone, rel),
        Attachment::BoundingBox(b) => transfer_weight_lists(&mut b.weights, from_bone, to_bone, rel),
        Attachment::Clipping(c) => transfer_weight_lists(&mut c.weights, from_bone, to_bone, rel),
        Attachment::Path(p) => transfer_weight_lists(&mut p.weights, from_bone, to_bone, rel),
        _ => {}
    };
    for slot in &mut skeleton.slots {
        if let Some(att) = slot.attachment.as_mut() {
            apply_att(att);
        }
        for att in &mut slot.extra_attachments {
            apply_att(att);
        }
    }
    for skin in &mut skeleton.skins {
        for entry in &mut skin.entries {
            apply_att(&mut entry.attachment);
        }
    }
}

fn transfer_weight_lists(
    weights: &mut [Vec<BoneWeight>],
    from_bone: usize,
    to_bone: usize,
    rel: Affine2D,
) {
    for list in weights {
        let mut merged_w = 0.0f32;
        let mut weighted_pos = Vec2::ZERO;
        let mut has_target = false;
        let mut next: Vec<BoneWeight> = Vec::with_capacity(list.len());
        for bw in list.drain(..) {
            if bw.bone_index == from_bone {
                let p = rel.transform_point(bw.local_pos);
                weighted_pos.x += p.x * bw.weight;
                weighted_pos.y += p.y * bw.weight;
                merged_w += bw.weight;
                has_target = true;
            } else if bw.bone_index == to_bone {
                weighted_pos.x += bw.local_pos.x * bw.weight;
                weighted_pos.y += bw.local_pos.y * bw.weight;
                merged_w += bw.weight;
                has_target = true;
            } else {
                next.push(bw);
            }
        }
        if has_target && merged_w > 1e-6 {
            next.push(BoneWeight {
                bone_index: to_bone,
                weight: merged_w,
                local_pos: Vec2::new(weighted_pos.x / merged_w, weighted_pos.y / merged_w),
            });
        }
        *list = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::KeyChannels;
    use seric_core::{BlendMode, Color, RegionAttachment, SlotData};

    #[test]
    fn subdivide_and_dissolve_bone_roundtrip_preserves_chain_and_slots() {
        let mut app = SericApp::new();
        app.view.mode = EditorMode::Setup;
        app.document.skeleton.bones = vec![
            BoneData {
                name: "root".into(),
                parent: None,
                length: 0.0,
                setup: BonePose::default(),
                inherit: InheritMode::Normal,
                control: None,
            },
            BoneData {
                name: "arm".into(),
                parent: Some(0),
                length: 100.0,
                setup: BonePose {
                    x: 10.0,
                    y: 20.0,
                    rotation: 30.0,
                    ..BonePose::default()
                },
                inherit: InheritMode::Normal,
                control: None,
            },
            BoneData {
                name: "hand".into(),
                parent: Some(1),
                length: 40.0,
                setup: BonePose {
                    x: 100.0,
                    y: 0.0,
                    rotation: 15.0,
                    ..BonePose::default()
                },
                inherit: InheritMode::Normal,
                control: None,
            },
        ];
        app.document.skeleton.slots = vec![SlotData {
            name: "hand_img".into(),
            bone_index: 2,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Region(RegionAttachment {
                name: "hand_img".into(),
                texture_id: 0,
                x: 20.0,
                y: 0.0,
                rotation: 0.0,
                width: 30.0,
                height: 20.0,
                uv: [0.0, 0.0, 1.0, 1.0],
                color: Color::WHITE,
                sequence: None,
            })),
            extra_attachments: Vec::new(),
        }];
        app.document.skeleton.skins.clear();
        app.document.skeleton.constraints.clear();
        app.document.skeleton.animations.clear();
        app.document.skeleton.control_pins.clear();
        compile_skeleton(&mut app.document.skeleton).unwrap();
        app.document.instance = SkeletonInstance::new(&app.document.skeleton);
        let hand_world_before = app.compute_setup_worlds()[2];

        // 细分 arm 为 2 段
        app.select_single_bone(1);
        assert_eq!(app.subdivide_selected_bones(2), 1);
        assert_eq!(app.document.skeleton.bones.len(), 4);
        assert!((app.document.skeleton.bones[1].length - 50.0).abs() < 1e-3);
        assert!((app.document.skeleton.bones[3].length - 50.0).abs() < 1e-3);
        assert_eq!(app.document.skeleton.bones[2].parent, Some(3));
        let hand_world_after_sub = app.compute_setup_worlds()[2];
        assert!((hand_world_after_sub.tx - hand_world_before.tx).abs() < 1e-2);
        assert!((hand_world_after_sub.ty - hand_world_before.ty).abs() < 1e-2);

        // 溶解新增的下半段骨（索引 3），应合并回 arm（100px）且 hand 仍保持原世界位置
        app.select_single_bone(3);
        assert_eq!(app.dissolve_selected_bones(), 1);
        assert_eq!(app.document.skeleton.bones.len(), 3);
        assert!((app.document.skeleton.bones[1].length - 100.0).abs() < 1e-2);
        assert_eq!(app.document.skeleton.bones[2].parent, Some(1));
        let hand_world_after_dis = app.compute_setup_worlds()[2];
        assert!((hand_world_after_dis.tx - hand_world_before.tx).abs() < 1e-2);
        assert!((hand_world_after_dis.ty - hand_world_before.ty).abs() < 1e-2);
    }

    #[test]
    fn bone_extrude_and_compensation_keep_world_precision() {
        let mut app = SericApp::new();
        app.view.mode = EditorMode::Setup;
        app.select_single_bone(0);
        assert!(app.begin_bone_extrude());
        let origin = app.view.bone_extrude.as_ref().unwrap().origin_world;
        let b1 = app
            .commit_bone_extrude(Vec2::new(origin.x + 60.0, origin.y), false)
            .unwrap();
        assert!((app.document.skeleton.bones[b1].length - 60.0).abs() < 1e-2);
        let b2 = app
            .commit_bone_extrude(Vec2::new(origin.x + 60.0, origin.y + 40.0), false)
            .unwrap();
        let w2_before = app.compute_setup_worlds()[b2];
        assert!((w2_before.tx - (origin.x + 60.0)).abs() < 1e-2);
        app.cancel_bone_extrude();

        // 开启骨骼补偿移动父骨 b1，子骨 b2 世界坐标保持不变
        app.view.compensate_bones = true;
        let mut p1 = app.document.skeleton.bones[b1].setup;
        p1.x += 25.0;
        p1.y -= 15.0;
        app.apply_edited_poses(&[(b1, p1)], KeyChannels::TRANSLATE, None);
        let w2_after = app.compute_setup_worlds()[b2];
        assert!((w2_after.tx - w2_before.tx).abs() < 1e-2);
        assert!((w2_after.ty - w2_before.ty).abs() < 1e-2);

        // 交互式细分预览：修改段数后确认，以及取消不改动骨架
        app.select_single_bone(b1);
        let before_count = app.document.skeleton.bones.len();
        assert!(app.begin_bone_subdivide());
        app.view.bone_subdivide.as_mut().unwrap().segments = 4;
        app.cancel_bone_subdivide();
        assert_eq!(app.document.skeleton.bones.len(), before_count);

        assert!(app.begin_bone_subdivide());
        app.view.bone_subdivide.as_mut().unwrap().segments = 4;
        assert_eq!(app.commit_bone_subdivide(), 3);
        assert_eq!(app.document.skeleton.bones.len(), before_count + 3);
    }
}
