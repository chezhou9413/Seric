// 大纲层级拖拽重挂骨骼、分组排序与装配/动画双模式绘制顺序重排

use super::{EditorMode, SericApp};
use seric_core::{
    Affine2D, Attachment, Constraint, SkeletonInstance, compile_skeleton, decompose_affine_to_pose,
    reorder_slot,
};
use std::collections::HashSet;

impl SericApp {
    // 判断 candidate 是否为 ancestor 本身或其任意后代骨骼（用于防环路检测）
    pub fn is_bone_descendant_of(&self, candidate: usize, ancestor: usize) -> bool {
        let mut cur = Some(candidate);
        let max_steps = self.document.skeleton.bones.len() + 1;
        for _ in 0..max_steps {
            let Some(bi) = cur else {
                return false;
            };
            if bi == ancestor {
                return true;
            }
            cur = self.document.skeleton.bones.get(bi).and_then(|b| b.parent);
        }
        false
    }

    // 拖拽重挂骨骼父级（自动保持骨骼与挂接图像在世界空间位置/朝向/缩放不变，并防环路）
    pub fn reparent_bone(&mut self, bone_idx: usize, new_parent: Option<usize>) -> bool {
        let bone_count = self.document.skeleton.bones.len();
        if bone_idx == 0 || bone_idx >= bone_count {
            self.status_message = "根骨骼不能修改父级".to_string();
            return false;
        }
        if let Some(p) = new_parent {
            if p >= bone_count {
                return false;
            }
            if self.is_bone_descendant_of(p, bone_idx) {
                self.status_message = "不能将骨骼拖入自身或其子骨骼下".to_string();
                return false;
            }
        }
        if self.document.skeleton.bones[bone_idx].parent == new_parent {
            return false;
        }

        let before = self.document.skeleton.clone();
        let setup_worlds = self.compute_setup_worlds();
        let old_world = setup_worlds[bone_idx];
        let parent_world = new_parent
            .and_then(|p| setup_worlds.get(p).copied())
            .unwrap_or(Affine2D::IDENTITY);
        let rel = parent_world
            .inverse()
            .map(|inv| inv.mul(old_world))
            .unwrap_or(old_world);
        let next_setup = decompose_affine_to_pose(rel);

        self.document.skeleton.bones[bone_idx].parent = new_parent;
        self.document.skeleton.bones[bone_idx].setup = next_setup;

        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("重挂骨骼失败: {err}");
            return false;
        }
        self.document.history.record(before);
        self.clear_pending_manual_edits();
        self.document.instance.reset_physics();
        self.refresh_pose();
        let bname = &self.document.skeleton.bones[bone_idx].name;
        let pname = new_parent
            .and_then(|p| self.document.skeleton.bones.get(p))
            .map(|b| b.name.as_str())
            .unwrap_or("顶层");
        self.status_message = format!("已将骨骼 '{bname}' 重挂到 '{pname}' 下（保持世界位置）");
        true
    }

    // 调整层级树分组文件夹的显示顺序
    pub fn reorder_hierarchy_group(&mut self, from_idx: usize, to_idx: usize) {
        let len = self.document.skeleton.hierarchy_groups.len();
        if from_idx >= len || to_idx >= len || from_idx == to_idx {
            return;
        }
        self.push_history_snapshot();
        let g = self.document.skeleton.hierarchy_groups.remove(from_idx);
        self.document.skeleton.hierarchy_groups.insert(to_idx, g);
    }

    // 确保当前实例 draw_order 长度为全部插槽数且合法
    pub fn current_draw_order_vec(&self) -> Vec<usize> {
        let n = self.document.skeleton.slots.len();
        if self.document.instance.draw_order.len() == n {
            self.document.instance.draw_order.clone()
        } else {
            (0..n).collect()
        }
    }

    // 按视觉图层名次调整插槽绘制顺序（visual_from_top = 0 表示最顶层/前景最后绘，n-1 表示最底层）
    pub fn move_slot_draw_order_to_visual_rank(
        &mut self,
        slot_idx: usize,
        visual_from_top: usize,
    ) {
        let n = self.document.skeleton.slots.len();
        if n <= 1 || slot_idx >= n {
            return;
        }
        let target_draw_idx = (n - 1).saturating_sub(visual_from_top.min(n - 1));
        self.move_slot_draw_order_to_draw_idx(slot_idx, target_draw_idx);
    }

    // 按底层绘制下标调整插槽顺序（0=最底先绘，n-1=最顶后绘；Setup 永久重排，Animate 改动画绘制顺序）
    pub fn move_slot_draw_order_to_draw_idx(&mut self, slot_idx: usize, target_draw_idx: usize) {
        let n = self.document.skeleton.slots.len();
        if n <= 1 || slot_idx >= n {
            return;
        }
        let target_draw_idx = target_draw_idx.min(n - 1);

        match self.view.mode {
            EditorMode::Setup => {
                if slot_idx == target_draw_idx {
                    return;
                }
                let before = self.document.skeleton.clone();
                let sname = self.document.skeleton.slots[slot_idx].name.clone();
                match reorder_slot(&mut self.document.skeleton, slot_idx, target_draw_idx) {
                    Ok(old_to_new) => {
                        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
                            self.document.skeleton = before;
                            self.status_message = format!("调整绘制顺序失败: {err}");
                            return;
                        }
                        self.remap_editor_slot_selection(&old_to_new);
                        self.document.instance.draw_order = (0..n).collect();
                        self.document.history.record(before);
                        self.clear_mesh_interactive_drafts();
                        self.refresh_pose();
                        self.status_message = format!(
                            "已调整默认绘制顺序：'{sname}' → 第 {} 层（共 {n} 层）",
                            n - target_draw_idx
                        );
                    }
                    Err(err) => {
                        self.document.skeleton = before;
                        self.status_message = format!("调整绘制顺序失败: {err}");
                    }
                }
            }
            EditorMode::Animate => {
                let mut order = self.current_draw_order_vec();
                let Some(cur_pos) = order.iter().position(|&s| s == slot_idx) else {
                    return;
                };
                if cur_pos == target_draw_idx {
                    return;
                }
                let s = order.remove(cur_pos);
                order.insert(target_draw_idx, s);
                self.document.instance.draw_order = order;
                let sname = self.document.skeleton.slots[slot_idx].name.clone();
                if self.document.auto_key {
                    self.key_current_draw_order();
                } else {
                    self.rebuild_render_data();
                    self.status_message = format!(
                        "已调整当前帧绘制顺序：'{sname}' → 第 {} 层（点击「记录绘制顺序」写入关键帧）",
                        n - target_draw_idx
                    );
                }
            }
        }
    }

    // 单步将指定插槽向上（更靠前景）或向下（更靠背景）移动一层
    pub fn step_slot_draw_order(&mut self, slot_idx: usize, toward_front: bool) {
        let n = self.document.skeleton.slots.len();
        if n <= 1 || slot_idx >= n {
            return;
        }
        let cur_draw_idx = match self.view.mode {
            EditorMode::Setup => slot_idx,
            EditorMode::Animate => self
                .current_draw_order_vec()
                .iter()
                .position(|&s| s == slot_idx)
                .unwrap_or(slot_idx),
        };
        let next = if toward_front {
            (cur_draw_idx + 1).min(n - 1)
        } else {
            cur_draw_idx.saturating_sub(1)
        };
        if next != cur_draw_idx {
            self.move_slot_draw_order_to_draw_idx(slot_idx, next);
        }
    }

    // 一键将指定插槽置顶（前景最上层）或置底（背景最下层）
    pub fn move_slot_draw_order_extreme(&mut self, slot_idx: usize, to_front: bool) {
        let n = self.document.skeleton.slots.len();
        if n <= 1 || slot_idx >= n {
            return;
        }
        let target = if to_front { n - 1 } else { 0 };
        self.move_slot_draw_order_to_draw_idx(slot_idx, target);
    }

    // 动画模式下将当前帧绘制顺序重置回装配默认顺序
    pub fn reset_draw_order_to_setup(&mut self) {
        let n = self.document.skeleton.slots.len();
        self.document.instance.draw_order = (0..n).collect();
        if self.view.mode == EditorMode::Animate && self.document.auto_key {
            self.key_current_draw_order();
        } else {
            self.rebuild_render_data();
            self.status_message = "已将当前帧绘制顺序恢复为装配默认顺序".to_string();
        }
    }

    // 安全删除指定插槽并同步清理所有轨道、皮肤、遮罩、路径约束与分组引用
    pub fn remove_slot(&mut self, slot_idx: usize) {
        let n = self.document.skeleton.slots.len();
        if slot_idx >= n {
            return;
        }
        let before = self.document.skeleton.clone();
        let removed_name = self.document.skeleton.slots[slot_idx].name.clone();
        let last = n - 1;
        let old_to_new = if slot_idx != last {
            match reorder_slot(&mut self.document.skeleton, slot_idx, last) {
                Ok(map) => map,
                Err(err) => {
                    self.document.skeleton = before;
                    self.status_message = format!("删除插槽失败: {err}");
                    return;
                }
            }
        } else {
            (0..n).collect()
        };

        self.document.skeleton.slots.pop();
        for sample in self.document.skeleton.blend_pads.iter_mut().flat_map(|pad| &mut pad.samples) {
            sample.slot_deforms.retain(|d| d.slot_index != last);
            if let Some(order) = &mut sample.draw_order { order.retain(|&i| i != last); }
        }
        for anim in &mut self.document.skeleton.animations {
            anim.slot_tracks.retain(|t| t.slot_index != last);
            anim.deform_tracks.retain(|t| t.slot_index != last);
            anim.particle_tracks.retain(|t| t.slot_index != last);
            anim.trail_tracks.retain(|t| t.slot_index != last);
            for dk in &mut anim.draw_order {
                dk.order.retain(|&s| s != last);
            }
        }
        for skin in &mut self.document.skeleton.skins {
            skin.entries.retain(|e| e.slot_index != last);
            for e in &mut skin.entries {
                clear_slot_attachment_refs(&mut e.attachment, last);
            }
        }
        self.document.skeleton.control_pins.retain(|p| p.slot_index != last);
        for g in &mut self.document.skeleton.hierarchy_groups {
            g.slots.retain(|&s| s != last);
        }
        for g in &mut self.document.skeleton.draw_order_groups {
            g.slots.retain(|&s| s != last);
        }
        for c in &mut self.document.skeleton.constraints {
            if let Constraint::Path(pc) = c && pc.path_slot >= last {
                pc.path_slot = pc.path_slot.saturating_sub(1);
            }
        }
        for s in &mut self.document.skeleton.slots {
            if let Some(att) = &mut s.attachment {
                clear_slot_attachment_refs(att, last);
            }
            for att in &mut s.extra_attachments {
                clear_slot_attachment_refs(att, last);
            }
        }
        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("删除插槽失败: {err}");
            return;
        }

        let cur_anim = self.document.instance.current_animation;
        let cur_time = self.document.instance.time;
        let active_skins = self.document.instance.effective_skins().to_vec();
        let mut next_inst = SkeletonInstance::new(&self.document.skeleton);
        next_inst.set_skins(&self.document.skeleton, &active_skins);
        next_inst.set_animation(&self.document.skeleton, cur_anim, true);
        next_inst.time = cur_time;
        self.document.instance = next_inst;

        self.remap_editor_slot_selection(&old_to_new);
        self.selection.selected_slots.retain(|&s| s < last);
        self.selection.hidden_slots.retain(|&s| s < last);
        if self.selection.selected_slot == Some(last) {
            self.selection.selected_slot = self.selection.selected_slots.last().copied();
        }
        self.document.history.record(before);
        self.clear_mesh_interactive_drafts();
        self.refresh_pose();
        self.status_message = format!("已删除插槽 '{removed_name}'");
    }

    // 插槽永久重排后同步映射编辑器选区与隐藏状态
    pub(super) fn remap_editor_slot_selection(&mut self, old_to_new: &[usize]) {
        if let Some(s) = self.selection.selected_slot
            && let Some(&ns) = old_to_new.get(s)
        {
            self.selection.selected_slot = Some(ns);
        }
        self.selection.selected_slots = self
            .selection
            .selected_slots
            .iter()
            .filter_map(|&s| old_to_new.get(s).copied())
            .collect();
        let next_hidden: HashSet<usize> = self
            .selection
            .hidden_slots
            .iter()
            .filter_map(|&s| old_to_new.get(s).copied())
            .collect();
        self.selection.hidden_slots = next_hidden;
    }
}

fn clear_slot_attachment_refs(att: &mut Attachment, removed_idx: usize) {
    match att {
        Attachment::Clipping(c) if c.end_slot == Some(removed_idx) => {
            c.end_slot = None;
        }
        Attachment::Mesh(m) if m.parent_mesh.as_ref().is_some_and(|l| l.slot_index == removed_idx) => {
            m.parent_mesh = None;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reparent_bone_preserves_world_position_and_blocks_cycles() {
        let mut app = SericApp::new();
        assert!(app.document.skeleton.bones.len() >= 4);
        app.set_work_mode(super::super::WorkMode::Setup);
        let child = 2usize;
        let new_parent = 1usize;
        // 若 child 原父级不是 new_parent 才测，否则选另一根非后代骨
        let target_p = if app.document.skeleton.bones[child].parent != Some(new_parent)
            && !app.is_bone_descendant_of(new_parent, child)
        {
            new_parent
        } else {
            0
        };
        let before_w = app.compute_setup_worlds()[child];
        assert!(app.reparent_bone(child, Some(target_p)));
        let after_w = app.compute_setup_worlds()[child];
        assert!((before_w.tx - after_w.tx).abs() < 1e-2);
        assert!((before_w.ty - after_w.ty).abs() < 1e-2);
        // 环路保护：不能把父骨挂到其子骨下
        if target_p != 0 {
            assert!(!app.reparent_bone(target_p, Some(child)));
        }
    }

    #[test]
    fn draw_order_reorder_works_in_setup_and_animate() {
        let mut app = SericApp::new();
        assert!(app.document.skeleton.slots.len() >= 3);
        app.set_work_mode(super::super::WorkMode::Setup);
        let name0 = app.document.skeleton.slots[0].name.clone();
        app.move_slot_draw_order_extreme(0, true);
        assert_eq!(app.document.skeleton.slots.last().unwrap().name, name0);

        app.set_work_mode(super::super::WorkMode::Animate);
        app.document.auto_key = true;
        app.seek_to_time(0.3);
        let bottom_slot = app.current_draw_order_vec()[0];
        app.move_slot_draw_order_extreme(bottom_slot, true);
        assert_eq!(*app.current_draw_order_vec().last().unwrap(), bottom_slot);
        let anim_idx = app.document.instance.current_animation.unwrap();
        assert!(!app.document.skeleton.animations[anim_idx].draw_order.is_empty());
    }
}
