// 层级隐藏/显影、图像多选与大纲自动锚定辅助逻辑

use super::{PropertyTab, SelectMode, SericApp};
use seric_core::build_render_data;

impl SericApp {
    // 计算每根骨骼是否处于隐藏态（含任意祖先被隐藏的级联继承）
    pub fn effective_hidden_bones(&self) -> Vec<bool> {
        let n = self.document.skeleton.bones.len();
        let mut eff = vec![false; n];
        if self.selection.hidden_bones.is_empty() {
            return eff;
        }
        for &b in &self.document.skeleton.update_order {
            if b < n {
                let parent_hidden = self.document.skeleton.bones[b]
                    .parent
                    .is_some_and(|p| p < n && eff[p]);
                eff[b] = parent_hidden || self.selection.hidden_bones.contains(&b);
            }
        }
        eff
    }

    // 判断指定插槽是否因编辑器隐藏（自身或所属骨骼树隐藏）而不可见
    pub fn is_slot_editor_hidden(&self, slot_idx: usize, eff_hidden_bones: &[bool]) -> bool {
        if self.selection.hidden_slots.contains(&slot_idx) {
            return true;
        }
        self.document.skeleton
            .slots
            .get(slot_idx)
            .and_then(|s| eff_hidden_bones.get(s.bone_index).copied())
            .unwrap_or(false)
    }

    // 判断当前是否存在任意被编辑器隐藏的骨骼或图像
    pub fn has_any_hidden(&self) -> bool {
        !self.selection.hidden_bones.is_empty() || !self.selection.hidden_slots.is_empty()
    }

    // 返回当前隐藏条目计数（直接隐藏的骨骼数 + 直接隐藏的图像插槽数）
    pub fn hidden_item_count(&self) -> usize {
        self.selection.hidden_bones.len() + self.selection.hidden_slots.len()
    }

    // 将编辑器隐藏遮罩同步到运行时插槽状态（不破坏原始工程数据，播放动画期间同样生效）
    pub fn apply_editor_visibility_mask(&mut self) {
        if self.selection.hidden_bones.is_empty() && self.selection.hidden_slots.is_empty() {
            return;
        }
        let eff_bones = self.effective_hidden_bones();
        for (si, slot) in self.document.skeleton.slots.iter().enumerate() {
            let bone_hidden = eff_bones.get(slot.bone_index).copied().unwrap_or(false);
            if (bone_hidden || self.selection.hidden_slots.contains(&si))
                && let Some(st) = self.document.instance.slot_states.get_mut(si)
            {
                st.visible = false;
            }
        }
    }

    // 计算指定插槽在视口中的虚化透明倍率（1.0 为原样，仅用于视口编辑辅助不改动工程数据）
    pub fn slot_editor_alpha_scale(&self, slot_idx: usize) -> f32 {
        let mut scale = if self.view.image_fade {
            self.view.image_opacity.clamp(0.05, 1.0)
        } else {
            1.0
        };
        let wm = self.work_mode();
        if self.view.fade_inactive && matches!(wm, super::WorkMode::MeshEdit | super::WorkMode::WeightPaint) {
            let is_active = if wm == super::WorkMode::WeightPaint {
                self.selection.selected_slot == Some(slot_idx)
                    || self.selection.selected_slots.contains(&slot_idx)
            } else {
                self.selection.selected_slot == Some(slot_idx)
            };
            if !is_active {
                scale *= self.view.inactive_opacity.clamp(0.05, 0.85);
            }
        }
        scale
    }

    // 应用编辑器隐藏遮罩与图像虚化系数并重建渲染顶点批次（构建后立即还原插槽真实透明度）
    pub fn rebuild_render_data(&mut self) {
        self.apply_editor_visibility_mask();
        let need_dim = self.view.image_fade
            || (self.view.fade_inactive
                && matches!(self.work_mode(), super::WorkMode::MeshEdit | super::WorkMode::WeightPaint));
        let saved_alphas = if need_dim {
            let mut orig = Vec::with_capacity(self.document.instance.slot_states.len());
            for si in 0..self.document.instance.slot_states.len() {
                let a = self.document.instance.slot_states[si].color.a;
                orig.push(a);
                let factor = self.slot_editor_alpha_scale(si);
                if (factor - 1.0).abs() > 1e-3 {
                    self.document.instance.slot_states[si].color.a = a * factor;
                }
            }
            Some(orig)
        } else {
            None
        };
        build_render_data(&self.document.skeleton, &mut self.document.instance);
        if let Some(orig) = saved_alphas {
            for (si, a) in orig.into_iter().enumerate() {
                if let Some(st) = self.document.instance.slot_states.get_mut(si) {
                    st.color.a = a;
                }
            }
        }
    }

    // 展开指定骨骼的全部折叠祖先并请求大纲视图自动锚定到当前选中项
    pub fn request_outliner_anchor(&mut self) {
        let target_bone = if self.panels.prop_tab == PropertyTab::Slot
            && let Some(si) = self.selection.selected_slot
            && let Some(slot) = self.document.skeleton.slots.get(si)
        {
            self.selection.collapsed_bones.remove(&slot.bone_index);
            slot.bone_index
        } else {
            self.selection.selected_bone
        };
        let mut cur = self.document.skeleton.bones.get(target_bone).and_then(|b| b.parent);
        let mut guard = 0usize;
        while let Some(p) = cur {
            self.selection.collapsed_bones.remove(&p);
            cur = self.document.skeleton.bones.get(p).and_then(|b| b.parent);
            guard += 1;
            if guard > self.document.skeleton.bones.len() {
                break;
            }
        }
        self.selection.outliner_scroll_to_selection = true;
    }

    // 单选指定图像插槽（蒙皮模式下保留当前目标骨与多选骨骼，避免破坏蒙皮选区）
    pub fn select_single_slot(&mut self, slot_idx: usize, anchor_outliner: bool) {
        let Some(slot) = self.document.skeleton.slots.get(slot_idx) else {
            return;
        };
        let bone_idx = slot.bone_index;
        let changed = self.selection.selected_slot != Some(slot_idx);
        self.selection.selected_slot = Some(slot_idx);
        self.selection.selected_slots.clear();
        self.selection.selected_slots.push(slot_idx);
        if changed {
            self.mesh.selected_mesh_vertex = None;
            self.mesh.mesh_selected_vertices.clear();
        }
        if self.work_mode() != super::WorkMode::WeightPaint
            && self.selection.selected_bones.len() <= 1
            && bone_idx < self.document.skeleton.bones.len()
        {
            self.selection.selected_bone = bone_idx;
            self.selection.selected_bones.clear();
            self.selection.selected_bones.push(bone_idx);
        }
        if self.work_mode() == super::WorkMode::MeshEdit && !self.can_enter_edit_mode() {
            let back = if self.view.mode == super::EditorMode::Setup {
                super::WorkMode::Setup
            } else {
                super::WorkMode::Animate
            };
            self.set_work_mode(back);
        } else if self.view.fade_inactive
            && matches!(self.work_mode(), super::WorkMode::MeshEdit | super::WorkMode::WeightPaint)
        {
            self.rebuild_render_data();
        }
        self.panels.prop_tab = PropertyTab::Slot;
        if anchor_outliner {
            self.request_outliner_anchor();
        }
    }

    // Shift/Ctrl 切换图像插槽多选状态（权重模式下不覆盖涂抹骨）
    pub fn toggle_slot_selection(&mut self, slot_idx: usize, anchor_outliner: bool) {
        if slot_idx >= self.document.skeleton.slots.len() {
            return;
        }
        let prev = self.selection.selected_slot;
        if let Some(pos) = self.selection.selected_slots.iter().position(|&s| s == slot_idx) {
            self.selection.selected_slots.remove(pos);
            self.selection.selected_slot = self.selection.selected_slots.last().copied();
        } else {
            self.selection.selected_slots.push(slot_idx);
            self.selection.selected_slot = Some(slot_idx);
        }
        if self.selection.selected_slot != prev {
            self.mesh.selected_mesh_vertex = None;
            self.mesh.mesh_selected_vertices.clear();
        }
        if self.work_mode() != super::WorkMode::WeightPaint
            && self.selection.selected_bones.len() <= 1
            && let Some(active) = self.selection.selected_slot
            && let Some(slot) = self.document.skeleton.slots.get(active)
            && slot.bone_index < self.document.skeleton.bones.len()
        {
            self.selection.selected_bone = slot.bone_index;
            if !self.selection.selected_bones.contains(&slot.bone_index) {
                self.selection.selected_bones = vec![slot.bone_index];
            }
        }
        if self.view.fade_inactive
            && matches!(self.work_mode(), super::WorkMode::MeshEdit | super::WorkMode::WeightPaint)
        {
            self.rebuild_render_data();
        }
        self.panels.prop_tab = PropertyTab::Slot;
        if anchor_outliner {
            self.request_outliner_anchor();
        }
    }

    // 批量设置多选图像插槽集合
    pub fn set_slot_selection(&mut self, slots: Vec<usize>, anchor_outliner: bool) {
        let count = self.document.skeleton.slots.len();
        let mut unique = Vec::new();
        for s in slots {
            if s < count && !unique.contains(&s) {
                unique.push(s);
            }
        }
        self.selection.selected_slot = unique.last().copied();
        self.selection.selected_slots = unique;
        if let Some(active) = self.selection.selected_slot
            && let Some(slot) = self.document.skeleton.slots.get(active)
            && slot.bone_index < self.document.skeleton.bones.len()
        {
            self.selection.selected_bone = slot.bone_index;
        }
        if !self.selection.selected_slots.is_empty() {
            self.panels.prop_tab = PropertyTab::Slot;
            if anchor_outliner {
                self.request_outliner_anchor();
            }
        }
    }

    // 切换单根骨骼的隐藏态（隐藏时整棵子树与挂接图像一并隐藏；若因父级隐藏则显影受阻祖先链）
    pub fn toggle_bone_hidden(&mut self, bone_idx: usize) {
        if bone_idx >= self.document.skeleton.bones.len() {
            return;
        }
        let eff = self.effective_hidden_bones();
        if self.selection.hidden_bones.contains(&bone_idx) {
            self.selection.hidden_bones.remove(&bone_idx);
            self.status_message = format!("已显影骨骼 '{}'", self.document.skeleton.bones[bone_idx].name);
        } else if eff.get(bone_idx).copied().unwrap_or(false) {
            // 祖先隐藏导致子骨骼不可见，沿父链恢复隐藏的祖先
            let mut cur = self.document.skeleton.bones[bone_idx].parent;
            let mut guard = 0usize;
            while let Some(p) = cur {
                self.selection.hidden_bones.remove(&p);
                cur = self.document.skeleton.bones.get(p).and_then(|b| b.parent);
                guard += 1;
                if guard > self.document.skeleton.bones.len() {
                    break;
                }
            }
            self.status_message = format!(
                "已显影骨骼 '{}' 所在父级层级",
                self.document.skeleton.bones[bone_idx].name
            );
        } else {
            self.selection.hidden_bones.insert(bone_idx);
            self.status_message = format!(
                "已隐藏骨骼 '{}' 及子树（按 Alt+H 全部显影）",
                self.document.skeleton.bones[bone_idx].name
            );
        }
        self.refresh_pose();
    }

    // 切换单个插槽的可见态（默认采用非破坏式编辑器隐藏，支持 Alt+H 统一显影）
    pub fn toggle_slot_hidden(&mut self, slot_idx: usize) {
        if slot_idx >= self.document.skeleton.slots.len() {
            return;
        }
        let eff_bones = self.effective_hidden_bones();
        let bone_idx = self.document.skeleton.slots[slot_idx].bone_index;
        let base_vis = self.document.skeleton.slots[slot_idx].visible;
        let bone_hidden = eff_bones.get(bone_idx).copied().unwrap_or(false);

        if !base_vis {
            self.push_history_snapshot();
            self.document.skeleton.slots[slot_idx].visible = true;
            self.selection.hidden_slots.remove(&slot_idx);
            self.unhide_bone_chain(bone_idx);
            self.status_message = format!("已显影图像 '{}'", self.document.skeleton.slots[slot_idx].name);
        } else if self.selection.hidden_slots.contains(&slot_idx) || bone_hidden {
            self.selection.hidden_slots.remove(&slot_idx);
            if bone_hidden {
                self.unhide_bone_chain(bone_idx);
            }
            self.status_message = format!("已显影图像 '{}'", self.document.skeleton.slots[slot_idx].name);
        } else {
            self.selection.hidden_slots.insert(slot_idx);
            self.status_message = format!(
                "已隐藏图像 '{}'（按 Alt+H 全部显影）",
                self.document.skeleton.slots[slot_idx].name
            );
        }
        self.refresh_pose();
    }

    fn unhide_bone_chain(&mut self, start_bone: usize) {
        let mut cur = Some(start_bone);
        let mut guard = 0usize;
        while let Some(b) = cur {
            self.selection.hidden_bones.remove(&b);
            cur = self.document.skeleton.bones.get(b).and_then(|bd| bd.parent);
            guard += 1;
            if guard > self.document.skeleton.bones.len() {
                break;
            }
        }
    }

    // 快捷键 H：按当前选区隐藏选中的骨骼（含子树）和/或图像插槽
    pub fn hide_selected(&mut self) {
        let hide_only_slots = self.selection.select_mode == SelectMode::ImagesOnly
            || (!self.selection.selected_slots.is_empty()
                && self.panels.prop_tab == PropertyTab::Slot
                && self.selection.selected_bones.len() <= 1);
        let hide_only_bones = self.selection.select_mode == SelectMode::BonesOnly || self.selection.selected_slots.is_empty();

        let mut hidden_b = 0usize;
        let mut hidden_s = 0usize;

        if hide_only_slots {
            for &si in &self.selection.selected_slots {
                if si < self.document.skeleton.slots.len() && self.selection.hidden_slots.insert(si) {
                    hidden_s += 1;
                }
            }
            self.selection.selected_slots.clear();
            self.selection.selected_slot = None;
        } else if hide_only_bones {
            for &bi in &self.selection.selected_bones {
                if bi < self.document.skeleton.bones.len() && self.selection.hidden_bones.insert(bi) {
                    hidden_b += 1;
                }
            }
        } else {
            // 混合模式下同时框选了骨骼与图像时一并隐藏
            for &bi in &self.selection.selected_bones {
                if bi < self.document.skeleton.bones.len() && self.selection.hidden_bones.insert(bi) {
                    hidden_b += 1;
                }
            }
            for &si in &self.selection.selected_slots {
                if si < self.document.skeleton.slots.len() && self.selection.hidden_slots.insert(si) {
                    hidden_s += 1;
                }
            }
            self.selection.selected_slots.clear();
            self.selection.selected_slot = None;
        }

        if hidden_b > 0 || hidden_s > 0 {
            self.refresh_pose();
            self.status_message = match (hidden_b, hidden_s) {
                (b, 0) => format!("已隐藏 {b} 根骨骼及子树（按 Alt+H 全部显影）"),
                (0, s) => format!("已隐藏 {s} 个图像插槽（按 Alt+H 全部显影）"),
                (b, s) => format!("已隐藏 {b} 根骨骼与 {s} 个图像（按 Alt+H 全部显影）"),
            };
        }
    }

    // 快捷键 Shift+H：孤立显示当前选中的骨骼或图像，隐藏其余所有项
    pub fn isolate_selected(&mut self) {
        let isolate_slots = self.selection.select_mode == SelectMode::ImagesOnly
            || (!self.selection.selected_slots.is_empty()
                && self.panels.prop_tab == PropertyTab::Slot
                && self.selection.selected_bones.len() <= 1);

        self.selection.hidden_bones.clear();
        self.selection.hidden_slots.clear();

        if isolate_slots && !self.selection.selected_slots.is_empty() {
            for si in 0..self.document.skeleton.slots.len() {
                if !self.selection.selected_slots.contains(&si) {
                    self.selection.hidden_slots.insert(si);
                }
            }
            self.refresh_pose();
            self.status_message = format!(
                "已孤立显示 {} 个图像（按 Alt+H 全部显影）",
                self.selection.selected_slots.len()
            );
            return;
        }

        // 孤立骨骼时保留选中骨骼及其必须可见的祖先路径，其余骨骼与非选中骨骼插槽全部隐藏
        let bone_count = self.document.skeleton.bones.len();
        let mut keep_bones = vec![false; bone_count];
        let mut selected_mask = vec![false; bone_count];
        for &b in &self.selection.selected_bones {
            if b < bone_count {
                selected_mask[b] = true;
                let mut cur = Some(b);
                let mut guard = 0usize;
                while let Some(k) = cur {
                    keep_bones[k] = true;
                    cur = self.document.skeleton.bones.get(k).and_then(|bd| bd.parent);
                    guard += 1;
                    if guard > bone_count {
                        break;
                    }
                }
            }
        }
        for (bi, &keep) in keep_bones.iter().enumerate() {
            if !keep {
                self.selection.hidden_bones.insert(bi);
            }
        }
        for (si, slot) in self.document.skeleton.slots.iter().enumerate() {
            let owned_selected = selected_mask.get(slot.bone_index).copied().unwrap_or(false);
            if !owned_selected && !self.selection.selected_slots.contains(&si) {
                self.selection.hidden_slots.insert(si);
            }
        }
        self.refresh_pose();
        self.status_message = format!(
            "已孤立显示 {} 根骨骼（按 Alt+H 全部显影）",
            self.selection.selected_bones.len()
        );
    }

    // 快捷键 Alt+H：全部显影，恢复所有被隐藏的骨骼层级与图像
    pub fn unhide_all(&mut self) {
        if self.selection.hidden_bones.is_empty() && self.selection.hidden_slots.is_empty() {
            self.status_message = "当前没有隐藏的骨骼或图像".to_string();
            return;
        }
        let b = self.selection.hidden_bones.len();
        let s = self.selection.hidden_slots.len();
        self.selection.hidden_bones.clear();
        self.selection.hidden_slots.clear();
        self.refresh_pose();
        self.status_message = format!("已全部显影（恢复 {b} 处骨骼层级与 {s} 个图像）");
    }

    // 清理删骨/撤销后可能越界的隐藏索引与多选插槽索引
    pub fn sanitize_visibility_and_slots(&mut self) {
        let bone_count = self.document.skeleton.bones.len();
        let slot_count = self.document.skeleton.slots.len();
        self.selection.hidden_bones.retain(|&b| b < bone_count);
        self.selection.hidden_slots.retain(|&s| s < slot_count);
        self.selection.selected_slots.retain(|&s| s < slot_count);
        if self.selection.selected_slot.is_some_and(|s| s >= slot_count) {
            self.selection.selected_slot = self.selection.selected_slots.last().copied();
        }
    }
}
