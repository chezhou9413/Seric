// 大纲层级树分组管理：创建、归组、移出、重命名、整组显隐、整组选中与一键整组 K 帧

use super::{EditorMode, KeyChannels, SericApp};
use seric_core::{Attachment, HierarchyGroup};

// 分组标签预设配色（天蓝 / 青绿 / 暖琥珀 / 珊瑚红 / 紫罗兰 / 嫩叶绿）
pub const HIERARCHY_GROUP_PALETTE: [[u8; 3]; 6] = [
    [96, 178, 236],
    [68, 206, 178],
    [240, 182, 76],
    [232, 110, 126],
    [168, 128, 242],
    [126, 208, 118],
];

impl SericApp {
    // 以当前大纲/视口选中的骨骼或插槽新建层级树分组
    pub fn create_hierarchy_group_from_selection(&mut self) {
        let mut bones: Vec<usize> = self
            .selection
            .selected_bones
            .iter()
            .copied()
            .filter(|&b| b < self.document.skeleton.bones.len())
            .collect();
        let mut slots: Vec<usize> = self
            .selection
            .selected_slots
            .iter()
            .copied()
            .filter(|&s| s < self.document.skeleton.slots.len())
            .collect();
        if slots.is_empty()
            && let Some(si) = self.selection.selected_slot.filter(|&s| s < self.document.skeleton.slots.len())
        {
            slots.push(si);
        }
        // 若用户显式选中了插槽且骨骼仅处于默认单选态，优先仅归组插槽；否则归组选中骨骼
        if !slots.is_empty() && self.panels.prop_tab == super::PropertyTab::Slot {
            bones.clear();
        }

        self.push_history_snapshot();
        // 从既有分组移除重复归属，保证每个骨骼或插槽至多归属一个层级文件夹
        for g in &mut self.document.skeleton.hierarchy_groups {
            g.bones.retain(|b| !bones.contains(b));
            g.slots.retain(|s| !slots.contains(s));
        }
        let idx = self.document.skeleton.hierarchy_groups.len();
        let color = HIERARCHY_GROUP_PALETTE[idx % HIERARCHY_GROUP_PALETTE.len()];
        let name = format!("分组_{}", idx + 1);
        let b_cnt = bones.len();
        let s_cnt = slots.len();
        self.document.skeleton.hierarchy_groups.push(HierarchyGroup {
            name: name.clone(),
            color,
            collapsed: false,
            bones,
            slots,
        });
        self.selection.renaming_hierarchy_group = Some(idx);
        self.status_message = format!("已新建层级分组 '{name}'（{b_cnt} 骨骼 / {s_cnt} 插槽）");
    }

    // 将单个骨骼加入指定层级分组（自动从其他分组移出）
    pub fn assign_bone_to_hierarchy_group(&mut self, bone_idx: usize, group_idx: usize) {
        if bone_idx >= self.document.skeleton.bones.len()
            || group_idx >= self.document.skeleton.hierarchy_groups.len()
        {
            return;
        }
        self.push_history_snapshot();
        for g in &mut self.document.skeleton.hierarchy_groups {
            g.bones.retain(|&b| b != bone_idx);
        }
        let g = &mut self.document.skeleton.hierarchy_groups[group_idx];
        g.bones.push(bone_idx);
        g.collapsed = false;
        let gname = g.name.clone();
        let bname = self.document.skeleton.bones[bone_idx].name.clone();
        self.status_message = format!("已将骨骼 '{bname}' 加入分组 '{gname}'");
    }

    // 将单个插槽加入指定层级分组（自动从其他分组移出）
    pub fn assign_slot_to_hierarchy_group(&mut self, slot_idx: usize, group_idx: usize) {
        if slot_idx >= self.document.skeleton.slots.len()
            || group_idx >= self.document.skeleton.hierarchy_groups.len()
        {
            return;
        }
        self.push_history_snapshot();
        for g in &mut self.document.skeleton.hierarchy_groups {
            g.slots.retain(|&s| s != slot_idx);
        }
        let g = &mut self.document.skeleton.hierarchy_groups[group_idx];
        g.slots.push(slot_idx);
        g.collapsed = false;
        let gname = g.name.clone();
        let sname = self.document.skeleton.slots[slot_idx].name.clone();
        self.status_message = format!("已将插槽 '{sname}' 加入分组 '{gname}'");
    }

    // 将当前选中的全部骨骼与插槽追加到已有层级分组
    pub fn add_selection_to_hierarchy_group(&mut self, group_idx: usize) {
        if group_idx >= self.document.skeleton.hierarchy_groups.len() {
            return;
        }
        let mut bones: Vec<usize> = self
            .selection
            .selected_bones
            .iter()
            .copied()
            .filter(|&b| b < self.document.skeleton.bones.len())
            .collect();
        let slots: Vec<usize> = self
            .selection
            .selected_slots
            .iter()
            .copied()
            .filter(|&s| s < self.document.skeleton.slots.len())
            .collect();
        if !slots.is_empty() && self.panels.prop_tab == super::PropertyTab::Slot {
            bones.clear();
        }
        if bones.is_empty() && slots.is_empty() {
            return;
        }
        self.push_history_snapshot();
        for g in &mut self.document.skeleton.hierarchy_groups {
            g.bones.retain(|b| !bones.contains(b));
            g.slots.retain(|s| !slots.contains(s));
        }
        let g = &mut self.document.skeleton.hierarchy_groups[group_idx];
        for b in &bones {
            if !g.bones.contains(b) {
                g.bones.push(*b);
            }
        }
        for s in &slots {
            if !g.slots.contains(s) {
                g.slots.push(*s);
            }
        }
        g.collapsed = false;
        let gname = g.name.clone();
        self.status_message = format!(
            "已将 {} 骨骼 / {} 插槽加入分组 '{gname}'",
            bones.len(),
            slots.len()
        );
    }

    // 将骨骼移出所在层级分组
    pub fn remove_bone_from_hierarchy_groups(&mut self, bone_idx: usize) {
        self.push_history_snapshot();
        for g in &mut self.document.skeleton.hierarchy_groups {
            g.bones.retain(|&b| b != bone_idx);
        }
        if let Some(b) = self.document.skeleton.bones.get(bone_idx) {
            self.status_message = format!("已将骨骼 '{}' 移出分组", b.name);
        }
    }

    // 将插槽移出所在层级分组
    pub fn remove_slot_from_hierarchy_groups(&mut self, slot_idx: usize) {
        self.push_history_snapshot();
        for g in &mut self.document.skeleton.hierarchy_groups {
            g.slots.retain(|&s| s != slot_idx);
        }
        if let Some(s) = self.document.skeleton.slots.get(slot_idx) {
            self.status_message = format!("已将插槽 '{}' 移出分组", s.name);
        }
    }

    // 解散指定层级分组（仅移除文件夹，完整保留全部骨骼与插槽）
    pub fn delete_hierarchy_group(&mut self, group_idx: usize) {
        if group_idx >= self.document.skeleton.hierarchy_groups.len() {
            return;
        }
        self.push_history_snapshot();
        let removed = self.document.skeleton.hierarchy_groups.remove(group_idx);
        if self.selection.renaming_hierarchy_group == Some(group_idx) {
            self.selection.renaming_hierarchy_group = None;
        }
        self.status_message = format!("已解散分组 '{}'（骨骼与插槽已保留）", removed.name);
    }

    // 选中分组内的全部骨骼（若该组仅含插槽则选中全部插槽），便于批量变换或制作动画
    pub fn select_hierarchy_group(&mut self, group_idx: usize) {
        let Some(group) = self.document.skeleton.hierarchy_groups.get(group_idx).cloned() else {
            return;
        };
        let bones: Vec<usize> = group
            .bones
            .into_iter()
            .filter(|&b| b < self.document.skeleton.bones.len())
            .collect();
        let slots: Vec<usize> = group
            .slots
            .into_iter()
            .filter(|&s| s < self.document.skeleton.slots.len())
            .collect();
        if !bones.is_empty() {
            let n = bones.len();
            self.set_bone_selection(bones);
            self.selection.outliner_scroll_to_selection = false;
            self.status_message = format!("已选中分组 '{}' 全部 {n} 根骨骼", group.name);
        } else if !slots.is_empty() {
            let n = slots.len();
            self.selection.selected_slot = Some(slots[0]);
            self.selection.selected_slots = slots;
            self.panels.prop_tab = super::PropertyTab::Slot;
            self.status_message = format!("已选中分组 '{}' 全部 {n} 个插槽", group.name);
        }
    }

    // 判断分组内成员是否已全部隐藏
    pub fn is_hierarchy_group_hidden(&self, group_idx: usize) -> bool {
        let Some(group) = self.document.skeleton.hierarchy_groups.get(group_idx) else {
            return false;
        };
        if group.bones.is_empty() && group.slots.is_empty() {
            return false;
        }
        let bones_hidden = group
            .bones
            .iter()
            .all(|b| self.selection.hidden_bones.contains(b));
        let slots_hidden = group
            .slots
            .iter()
            .all(|s| self.selection.hidden_slots.contains(s));
        bones_hidden && slots_hidden
    }

    // 一键切换整组骨骼与插槽的编辑器显隐状态
    pub fn toggle_hierarchy_group_hidden(&mut self, group_idx: usize) {
        let Some(group) = self.document.skeleton.hierarchy_groups.get(group_idx).cloned() else {
            return;
        };
        let should_reveal = self.is_hierarchy_group_hidden(group_idx);
        for &b in &group.bones {
            if b < self.document.skeleton.bones.len() {
                if should_reveal {
                    self.selection.hidden_bones.remove(&b);
                } else {
                    self.selection.hidden_bones.insert(b);
                }
            }
        }
        for &s in &group.slots {
            if s < self.document.skeleton.slots.len() {
                if should_reveal {
                    self.selection.hidden_slots.remove(&s);
                } else {
                    self.selection.hidden_slots.insert(s);
                }
            }
        }
        self.rebuild_render_data();
        self.status_message = if should_reveal {
            format!("已显示分组 '{}'", group.name)
        } else {
            format!("已隐藏分组 '{}'", group.name)
        };
    }

    // 一键为整组骨骼（全通道姿态）与网格插槽（FFD 变形）写入当前时间点关键帧
    pub fn key_hierarchy_group(&mut self, group_idx: usize) {
        let Some(group) = self.document.skeleton.hierarchy_groups.get(group_idx).cloned() else {
            return;
        };
        if self.view.mode != EditorMode::Animate {
            self.view.mode = EditorMode::Animate;
        }
        if self.ensure_active_animation_for_deform().is_none() {
            self.status_message = "当前没有激活的动画片段".to_string();
            return;
        }
        let bones: Vec<usize> = group
            .bones
            .iter()
            .copied()
            .filter(|&b| b < self.document.skeleton.bones.len())
            .collect();
        let mesh_slots: Vec<usize> = group
            .slots
            .iter()
            .copied()
            .filter(|&s| {
                s < self.document.skeleton.slots.len()
                    && matches!(self.document.attachment(s), Some(Attachment::Mesh(_)))
            })
            .collect();
        if bones.is_empty() && mesh_slots.is_empty() {
            self.status_message = format!("分组 '{}' 内没有可写关键帧的骨骼或网格", group.name);
            return;
        }

        self.push_history_snapshot();
        for &bi in &bones {
            let pose = self
                .document
                .pending_manual_poses
                .remove(&bi)
                .or_else(|| self.document.instance.input_poses().get(bi).copied())
                .unwrap_or(self.document.skeleton.bones[bi].setup);
            self.upsert_pose_channels(bi, pose, KeyChannels::ALL);
            self.document.dirty_bones.remove(&bi);
        }
        for &si in &mesh_slots {
            if let Some(Attachment::Mesh(m)) = self.document.attachment(si) {
                let vlen = m.vertices.len();
                let mut offsets = self
                    .document
                    .instance
                    .slot_deforms
                    .get(si)
                    .cloned()
                    .unwrap_or_default();
                if offsets.len() < vlen {
                    offsets.resize(vlen, seric_core::Vec2::ZERO);
                }
                self.upsert_mesh_deform_batch(si, offsets);
            }
        }
        self.refresh_pose();
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        let msg = format!(
            "● 已为分组 '{}' 写入关键帧 @ {time:.2}s（{} 骨 / {} 网格）",
            group.name,
            bones.len(),
            mesh_slots.len()
        );
        self.document.auto_key_feedback = Some((msg.clone(), 2.2));
        self.status_message = msg;
    }

    // 修改层级分组标签颜色
    pub fn set_hierarchy_group_color(&mut self, group_idx: usize, color: [u8; 3]) {
        if group_idx >= self.document.skeleton.hierarchy_groups.len() {
            return;
        }
        self.push_history_snapshot();
        self.document.skeleton.hierarchy_groups[group_idx].color = color;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hierarchy_group_lifecycle_visibility_and_batch_keying() {
        let mut app = SericApp::new();
        assert!(app.document.skeleton.bones.len() >= 3);
        app.set_bone_selection(vec![1, 2]);
        app.panels.prop_tab = super::super::PropertyTab::Bone;
        app.create_hierarchy_group_from_selection();
        assert_eq!(app.document.skeleton.hierarchy_groups.len(), 1);
        assert_eq!(app.document.skeleton.hierarchy_groups[0].bones, vec![1, 2]);

        // 整组隐藏与恢复显影
        app.toggle_hierarchy_group_hidden(0);
        assert!(app.is_hierarchy_group_hidden(0));
        assert!(app.selection.hidden_bones.contains(&1) && app.selection.hidden_bones.contains(&2));
        app.toggle_hierarchy_group_hidden(0);
        assert!(!app.is_hierarchy_group_hidden(0));

        // 整组一键 K 帧
        app.seek_to_time(0.4);
        app.key_hierarchy_group(0);
        let anim_idx = app.document.instance.current_animation.unwrap();
        let keyed_bones: Vec<usize> = app.document.skeleton.animations[anim_idx]
            .bone_tracks
            .iter()
            .map(|t| t.bone_index)
            .collect();
        assert!(keyed_bones.contains(&1) && keyed_bones.contains(&2));

        // 解散分组不删除骨骼
        let bones_before = app.document.skeleton.bones.len();
        app.delete_hierarchy_group(0);
        assert!(app.document.skeleton.hierarchy_groups.is_empty());
        assert_eq!(app.document.skeleton.bones.len(), bones_before);
    }
}
