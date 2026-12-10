// 图像与插槽编辑操作：复制粘贴、原地复制、水平/垂直镜像复制、按图一键建骨与批量删除

use super::bone_edit_ops::{FlipAxis, dedup_name, mirror_bone_name, unique_copy_name};
use super::rig_edit_ops::rebind_attachment_space;
use super::{EditorMode, PropertyTab, SericApp};
use seric_core::{
    Affine2D, Attachment, BoneData, BonePose, InheritMode, SkeletonInstance, SlotData, Vec2,
    compile_skeleton, decompose_affine_to_pose,
};
use std::collections::HashSet;

// 插槽剪贴板（保留插槽附件、颜色与混合模式）
#[derive(Clone, Default)]
pub struct SlotClipboard {
    pub slots: Vec<SlotData>,
}

impl SericApp {
    // 返回当前选中的有效插槽列表（按骨架下标去重排序）
    pub fn active_selected_slots(&self) -> Vec<usize> {
        let count = self.document.skeleton.slots.len();
        let mut out: Vec<usize> = self
            .selection
            .selected_slots
            .iter()
            .copied()
            .filter(|&s| s < count)
            .collect();
        if out.is_empty()
            && let Some(s) = self.selection.selected_slot.filter(|&i| i < count)
        {
            out.push(s);
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    // 判断当前物体模式快捷键是否应优先作用于图像插槽而非骨骼
    pub fn is_slot_focused_in_setup(&self) -> bool {
        let has_slots = !self.active_selected_slots().is_empty();
        if !has_slots {
            return false;
        }
        self.selection.select_mode == super::SelectMode::ImagesOnly
            || (self.panels.prop_tab == PropertyTab::Slot
                && self.selection.selected_bones.len() <= 1)
    }

    // 复制当前选中的图像插槽到剪贴板
    pub fn copy_selected_slots(&mut self) -> usize {
        let targets = self.active_selected_slots();
        if targets.is_empty() {
            self.status_message = "请先选中一个或多个图像插槽".to_string();
            return 0;
        }
        let copied: Vec<SlotData> = targets
            .iter()
            .map(|&si| self.document.skeleton.slots[si].clone())
            .collect();
        let count = copied.len();
        self.document.slot_clipboard = SlotClipboard { slots: copied };
        self.status_message = format!("已复制 {count} 个图像插槽");
        count
    }

    // 将剪贴板中的图像插槽粘贴到当前骨架（同骨粘贴自动偏移便于区分，跨骨粘贴保持世界位置）
    pub fn paste_copied_slots(&mut self) -> usize {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "粘贴图像插槽请在物体（Setup）模式下使用".to_string();
            return 0;
        }
        let clip = self.document.slot_clipboard.slots.clone();
        if clip.is_empty() || self.document.skeleton.bones.is_empty() {
            self.status_message = "图像插槽剪贴板为空，请先复制图像".to_string();
            return 0;
        }
        let target_bone = self
            .selection
            .selected_bone
            .min(self.document.skeleton.bones.len() - 1);
        self.insert_cloned_slots(&clip, Some(target_bone), Vec2::new(18.0, 0.0), "粘贴")
    }

    // 零偏移原地复制当前选中的图像插槽（供 Shift+D 复制后立即进入模态移动使用）
    pub fn duplicate_selected_slots_in_place(&mut self) -> usize {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "复制图像插槽请在物体（Setup）模式下使用".to_string();
            return 0;
        }
        let targets = self.active_selected_slots();
        if targets.is_empty() {
            self.status_message = "请先选中一个或多个图像插槽".to_string();
            return 0;
        }
        let clones: Vec<SlotData> = targets
            .iter()
            .map(|&si| self.document.skeleton.slots[si].clone())
            .collect();
        self.insert_cloned_slots(&clones, None, Vec2::ZERO, "复制")
    }

    // 开启 Blender 风格交互式细分/重建图像网格预览（滚轮/输数字调行列密度，左键/Enter 确认）
    pub fn begin_mesh_subdivide(&mut self, trace_alpha: bool) -> bool {
        let Some(slot_idx) = self
            .selection
            .selected_slot
            .filter(|&i| i < self.document.skeleton.slots.len())
        else {
            self.status_message = "请先选中一张图像插槽".to_string();
            return false;
        };
        if !matches!(
            self.document.attachment(slot_idx),
            Some(Attachment::Region(_) | Attachment::Mesh(_))
        ) {
            self.status_message = "当前插槽不是图像或网格，无法细分".to_string();
            return false;
        }
        let (cols, rows) = self
            .image_subdiv_summary(slot_idx)
            .and_then(|s| s.grid_dims)
            .map(|(c, r)| ((c + 1).clamp(2, 24), (r + 1).clamp(2, 24)))
            .unwrap_or((
                self.mesh.mesh_subdiv_cols.clamp(2, 24),
                self.mesh.mesh_subdiv_rows.clamp(2, 24),
            ));
        self.view.path_draw = None;
        self.view.bone_extrude = None;
        self.view.bone_subdivide = None;
        self.view.auto_mesh = None;
        self.view.modal_transform = None;
        self.view.viewport_context_menu = None;
        self.view.mesh_subdivide = Some(super::session::MeshSubdivideDraft {
            slot_idx,
            cols,
            rows,
            lock_square: cols == rows,
            trace_alpha,
            digit_buffer: String::new(),
            scroll_accum: 0.0,
        });
        self.status_message = format!(
            "网格细分预览：{cols}×{rows} — 滚轮调密度（Shift 行 / Ctrl 列）/ 输数字，左键/Enter 确认，右键/Esc 取消"
        );
        true
    }

    // 提交当前交互式网格细分预览
    pub fn commit_mesh_subdivide(&mut self) -> bool {
        let Some(draft) = self.view.mesh_subdivide.take() else {
            return false;
        };
        self.selection.selected_slot = Some(draft.slot_idx);
        self.mesh.mesh_subdiv_cols = draft.cols.clamp(2, 24);
        self.mesh.mesh_subdiv_rows = draft.rows.clamp(2, 24);
        let is_region = matches!(
            self.document.attachment(draft.slot_idx),
            Some(Attachment::Region(_))
        );
        if is_region && draft.trace_alpha {
            self.convert_selected_slot_to_traced_mesh(draft.cols, draft.rows);
        } else {
            self.resubdivide_selected_mesh_grid(draft.cols, draft.rows);
        }
        true
    }

    // 取消当前交互式网格细分预览
    pub fn cancel_mesh_subdivide(&mut self) {
        if self.view.mesh_subdivide.take().is_some() {
            self.status_message = "已取消网格细分".to_string();
        }
    }

    // 水平或垂直镜像复制当前选中的图像插槽（按骨架根中心对称，独立保留贴图与网格）
    pub fn mirror_selected_slots(&mut self, axis: FlipAxis) -> usize {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "镜像复制图像请在物体（Setup）模式下使用".to_string();
            return 0;
        }
        let targets = self.active_selected_slots();
        if targets.is_empty() {
            self.status_message = "请先选中一个或多个图像插槽".to_string();
            return 0;
        }

        let before = self.document.skeleton.clone();
        let worlds = self.compute_setup_worlds();
        let root_w = worlds.first().copied().unwrap_or(Affine2D::IDENTITY);
        let mut used_names: HashSet<String> = self
            .document
            .skeleton
            .slots
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let mut new_slots = Vec::with_capacity(targets.len());

        for &si in &targets {
            let mut slot = self.document.skeleton.slots[si].clone();
            let bone_w = worlds.get(slot.bone_index).copied().unwrap_or(Affine2D::IDENTITY);
            if let Some(att) = slot.attachment.as_mut() {
                mirror_attachment_in_world(att, bone_w, &worlds, root_w.tx, root_w.ty, axis);
            }
            for att in &mut slot.extra_attachments {
                mirror_attachment_in_world(att, bone_w, &worlds, root_w.tx, root_w.ty, axis);
            }
            slot.name = mirror_bone_name(&slot.name, axis, &mut used_names);
            let new_idx = self.document.skeleton.slots.len();
            self.document.skeleton.slots.push(slot);
            new_slots.push(new_idx);
        }

        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("镜像复制图像失败: {err}");
            return 0;
        }
        self.sync_instance_after_slot_addition();
        self.document.history.record(before);
        self.set_slot_selection(new_slots.clone(), true);
        self.refresh_pose();
        let axis_lbl = match axis {
            FlipAxis::Horizontal => "水平",
            FlipAxis::Vertical => "垂直",
        };
        let count = new_slots.len();
        self.status_message = format!("已{axis_lbl}镜像复制 {count} 个图像插槽");
        count
    }

    // 为选中的图像插槽按世界包围盒一键创建同名匹配骨骼，并保持图像原位绑定到新骨骼
    pub fn create_bones_for_selected_slots(&mut self) -> usize {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "按图建骨请在物体（Setup）模式下使用".to_string();
            return 0;
        }
        let targets = self.active_selected_slots();
        if targets.is_empty() {
            self.status_message = "请先选中一个或多个图像插槽".to_string();
            return 0;
        }

        let before = self.document.skeleton.clone();
        let worlds = self.compute_setup_worlds();
        let mut used_names: HashSet<String> = self
            .document
            .skeleton
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let mut created_bones = Vec::new();

        for &si in &targets {
            let parent_bone = self.document.skeleton.slots[si]
                .bone_index
                .min(self.document.skeleton.bones.len().saturating_sub(1));
            let parent_w = worlds.get(parent_bone).copied().unwrap_or(Affine2D::IDENTITY);
            let Some((head_w, tail_w)) = slot_suggested_bone_segment(
                &self.document.skeleton.slots[si],
                parent_w,
                &worlds,
            ) else {
                continue;
            };
            let parent_inv = parent_w.inverse().unwrap_or(Affine2D::IDENTITY);
            let head_local = parent_inv.transform_point(head_w);
            let tail_local = parent_inv.transform_point(tail_w);
            let delta = Vec2::new(tail_local.x - head_local.x, tail_local.y - head_local.y);
            let bone_len = delta.length().clamp(16.0, 500.0);
            let bone_rot = if delta.length() > 1e-3 {
                delta.y.atan2(delta.x).to_degrees()
            } else {
                0.0
            };

            let name = dedup_name(&self.document.skeleton.slots[si].name, &mut used_names);
            let new_bone_idx = self.document.skeleton.bones.len();
            let setup = BonePose {
                x: head_local.x,
                y: head_local.y,
                rotation: bone_rot,
                scale_x: 1.0,
                scale_y: 1.0,
                shear_x: 0.0,
                shear_y: 0.0,
            };
            self.document.skeleton.bones.push(BoneData {
                name,
                parent: Some(parent_bone),
                length: bone_len,
                inherit: InheritMode::Normal,
                setup,
                control: None,
            });
            let new_bone_w = parent_w.mul(Affine2D::from_trs(
                setup.x,
                setup.y,
                setup.rotation,
                setup.scale_x,
                setup.scale_y,
            ));
            let rel = new_bone_w
                .inverse()
                .map(|inv| inv.mul(parent_w))
                .unwrap_or(Affine2D::IDENTITY);
            let slot = &mut self.document.skeleton.slots[si];
            if let Some(att) = slot.attachment.as_mut() {
                rebind_attachment_space(att, rel);
            }
            for att in &mut slot.extra_attachments {
                rebind_attachment_space(att, rel);
            }
            slot.bone_index = new_bone_idx;
            for skin in &mut self.document.skeleton.skins {
                for entry in &mut skin.entries {
                    if entry.slot_index == si {
                        rebind_attachment_space(&mut entry.attachment, rel);
                    }
                }
            }
            self.selection.collapsed_bones.remove(&parent_bone);
            created_bones.push(new_bone_idx);
        }

        if created_bones.is_empty() {
            self.status_message = "选中插槽没有可计算范围的图像附件".to_string();
            return 0;
        }
        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("按图建骨失败: {err}");
            return 0;
        }
        self.document.history.record(before);
        self.clear_pending_manual_edits();
        self.document.instance.reset_physics();
        self.selection.selected_bones = created_bones.clone();
        self.selection.selected_bone = created_bones[0];
        self.panels.prop_tab = PropertyTab::Bone;
        self.refresh_pose();
        let count = created_bones.len();
        self.status_message = format!("已为 {count} 个图像插槽自动创建匹配骨骼并保持原位绑定");
        count
    }

    // 批量删除当前选中的图像插槽（按降序安全删除）
    pub fn delete_selected_slots(&mut self) -> usize {
        let mut targets = self.active_selected_slots();
        if targets.is_empty() {
            return 0;
        }
        targets.sort_unstable_by(|a, b| b.cmp(a));
        let count = targets.len();
        for si in targets {
            self.remove_slot(si);
        }
        if count > 1 {
            self.status_message = format!("已删除 {count} 个图像插槽");
        }
        count
    }

    fn insert_cloned_slots(
        &mut self,
        sources: &[SlotData],
        override_bone: Option<usize>,
        world_offset: Vec2,
        verb: &str,
    ) -> usize {
        let before = self.document.skeleton.clone();
        let worlds = self.compute_setup_worlds();
        let mut used_names: HashSet<String> = self
            .document
            .skeleton
            .slots
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let mut new_slots = Vec::with_capacity(sources.len());

        for src in sources {
            let mut slot = src.clone();
            let src_bone = slot
                .bone_index
                .min(self.document.skeleton.bones.len().saturating_sub(1));
            let dst_bone = override_bone.unwrap_or(src_bone);
            let src_w = worlds.get(src_bone).copied().unwrap_or(Affine2D::IDENTITY);
            let dst_w = worlds.get(dst_bone).copied().unwrap_or(Affine2D::IDENTITY);
            let shift = if dst_bone == src_bone {
                world_offset
            } else {
                Vec2::ZERO
            };
            let shifted_src = Affine2D {
                tx: src_w.tx + shift.x,
                ty: src_w.ty + shift.y,
                ..src_w
            };
            let rel = dst_w
                .inverse()
                .map(|inv| inv.mul(shifted_src))
                .unwrap_or(Affine2D::IDENTITY);
            if let Some(att) = slot.attachment.as_mut() {
                clear_linked_mesh_ref(att);
                rebind_attachment_space(att, rel);
                offset_weighted_attachment(att, &worlds, shift);
            }
            for att in &mut slot.extra_attachments {
                clear_linked_mesh_ref(att);
                rebind_attachment_space(att, rel);
                offset_weighted_attachment(att, &worlds, shift);
            }
            slot.bone_index = dst_bone;
            slot.name = unique_copy_name(&slot.name, &mut used_names);
            let new_idx = self.document.skeleton.slots.len();
            self.document.skeleton.slots.push(slot);
            new_slots.push(new_idx);
        }

        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("{verb}图像插槽失败: {err}");
            return 0;
        }
        self.sync_instance_after_slot_addition();
        self.document.history.record(before);
        self.set_slot_selection(new_slots.clone(), true);
        self.refresh_pose();
        let count = new_slots.len();
        self.status_message = format!("已{verb} {count} 个图像插槽");
        count
    }

    // 新增插槽后重建实例布局同时保留当前皮肤与动画时间
    pub(crate) fn sync_instance_after_slot_addition(&mut self) {
        let cur_anim = self.document.instance.current_animation;
        let cur_time = self.document.instance.time;
        let active_skins = self.document.instance.effective_skins().to_vec();
        let mut next_inst = SkeletonInstance::new(&self.document.skeleton);
        next_inst.set_skins(&self.document.skeleton, &active_skins);
        next_inst.set_animation(&self.document.skeleton, cur_anim, true);
        next_inst.time = cur_time;
        self.document.instance = next_inst;
    }
}

fn clear_linked_mesh_ref(att: &mut Attachment) {
    if let Attachment::Mesh(m) = att {
        m.parent_mesh = None;
    }
}

// 对已绑权重的网格顶点按各自影响骨转换世界偏移
fn offset_weighted_attachment(att: &mut Attachment, worlds: &[Affine2D], shift: Vec2) {
    if shift.length() <= 1e-4 {
        return;
    }
    let apply_weights = |weights: &mut [Vec<seric_core::BoneWeight>]| {
        for list in weights {
            for bw in list {
                if let Some(&bw_w) = worlds.get(bw.bone_index)
                    && let Some(inv) = bw_w.inverse()
                {
                    let wp = bw_w.transform_point(bw.local_pos);
                    bw.local_pos = inv.transform_point(Vec2::new(wp.x + shift.x, wp.y + shift.y));
                }
            }
        }
    };
    match att {
        Attachment::Mesh(m) => apply_weights(&mut m.weights),
        Attachment::BoundingBox(b) => apply_weights(&mut b.weights),
        Attachment::Clipping(c) => apply_weights(&mut c.weights),
        Attachment::Path(p) => apply_weights(&mut p.weights),
        _ => {}
    }
}

fn mirror_world_point(p: Vec2, cx: f32, cy: f32, axis: FlipAxis) -> Vec2 {
    match axis {
        FlipAxis::Horizontal => Vec2::new(2.0 * cx - p.x, p.y),
        FlipAxis::Vertical => Vec2::new(p.x, 2.0 * cy - p.y),
    }
}

// 在同一骨骼下对单个附件做世界空间精确镜像（区域图翻转对应 UV，网格翻转顶点与绕序）
fn mirror_attachment_in_world(
    att: &mut Attachment,
    bone_w: Affine2D,
    worlds: &[Affine2D],
    cx: f32,
    cy: f32,
    axis: FlipAxis,
) {
    let bone_inv = bone_w.inverse().unwrap_or(Affine2D::IDENTITY);
    match att {
        Attachment::Region(r) => {
            let reg_w = bone_w.mul(Affine2D::from_trs(r.x, r.y, r.rotation, 1.0, 1.0));
            let center = mirror_world_point(Vec2::new(reg_w.tx, reg_w.ty), cx, cy, axis);
            // 构造正行列式镜像基：水平镜像翻转 UV.x 并反向 X 基，垂直镜像翻转 UV.y 并反向 Y 基
            let desired_w = match axis {
                FlipAxis::Horizontal => Affine2D {
                    a: reg_w.a,
                    b: -reg_w.b,
                    c: -reg_w.c,
                    d: reg_w.d,
                    tx: center.x,
                    ty: center.y,
                },
                FlipAxis::Vertical => Affine2D {
                    a: reg_w.a,
                    b: -reg_w.b,
                    c: -reg_w.c,
                    d: reg_w.d,
                    tx: center.x,
                    ty: center.y,
                },
            };
            let local = bone_inv.mul(desired_w);
            let pose = decompose_affine_to_pose(local);
            r.x = pose.x;
            r.y = pose.y;
            r.rotation = pose.rotation;
            match axis {
                FlipAxis::Horizontal => r.uv.swap(0, 2),
                FlipAxis::Vertical => r.uv.swap(1, 3),
            }
        }
        Attachment::Mesh(m) => {
            m.parent_mesh = None;
            for v in &mut m.vertices {
                let wp = mirror_world_point(bone_w.transform_point(*v), cx, cy, axis);
                *v = bone_inv.transform_point(wp);
            }
            for list in &mut m.weights {
                for bw in list {
                    if let Some(&bw_w) = worlds.get(bw.bone_index)
                        && let Some(inv) = bw_w.inverse()
                    {
                        let wp = mirror_world_point(bw_w.transform_point(bw.local_pos), cx, cy, axis);
                        bw.local_pos = inv.transform_point(wp);
                    }
                }
            }
            for tri in m.indices.chunks_exact_mut(3) {
                tri.swap(1, 2);
            }
        }
        Attachment::Point(p) => {
            let pw = bone_w.mul(Affine2D::from_trs(p.x, p.y, p.rotation, 1.0, 1.0));
            let center = mirror_world_point(Vec2::new(pw.tx, pw.ty), cx, cy, axis);
            let local = bone_inv.transform_point(center);
            p.x = local.x;
            p.y = local.y;
            p.rotation = match axis {
                FlipAxis::Horizontal => 180.0 - p.rotation,
                FlipAxis::Vertical => -p.rotation,
            };
        }
        Attachment::Particle(ptl) => {
            let pw = ptl.emitter_world(bone_w);
            let center = mirror_world_point(Vec2::new(pw.tx, pw.ty), cx, cy, axis);
            let local = bone_inv.transform_point(center);
            ptl.x = local.x;
            ptl.y = local.y;
            match axis {
                FlipAxis::Horizontal => {
                    ptl.angle_deg = 180.0 - ptl.angle_deg;
                    ptl.gravity_x = -ptl.gravity_x;
                }
                FlipAxis::Vertical => {
                    ptl.angle_deg = -ptl.angle_deg;
                    ptl.gravity_y = -ptl.gravity_y;
                }
            }
        }
        Attachment::Trail(tr) => {
            let wa = bone_w.transform_point(tr.tip_a);
            let wb = bone_w.transform_point(tr.tip_b);
            tr.tip_a = bone_inv.transform_point(mirror_world_point(wa, cx, cy, axis));
            tr.tip_b = bone_inv.transform_point(mirror_world_point(wb, cx, cy, axis));
        }
        Attachment::BoundingBox(b) => {
            for pt in &mut b.polygon {
                let wp = mirror_world_point(bone_w.transform_point(*pt), cx, cy, axis);
                *pt = bone_inv.transform_point(wp);
            }
            b.polygon.reverse();
            b.weights.clear();
        }
        Attachment::Clipping(c) => {
            for pt in &mut c.polygon {
                let wp = mirror_world_point(bone_w.transform_point(*pt), cx, cy, axis);
                *pt = bone_inv.transform_point(wp);
            }
            c.polygon.reverse();
            c.weights.clear();
        }
        Attachment::Path(p) => {
            for pt in &mut p.points {
                let wp = mirror_world_point(bone_w.transform_point(*pt), cx, cy, axis);
                *pt = bone_inv.transform_point(wp);
            }
            p.weights.clear();
        }
    }
}

// 按图像附件的世界包围盒推算合理的新建骨骼起点（靠近父骨一侧）与末端
fn slot_suggested_bone_segment(
    slot: &SlotData,
    parent_w: Affine2D,
    worlds: &[Affine2D],
) -> Option<(Vec2, Vec2)> {
    let att = slot.attachment.as_ref()?;
    let mut pts: Vec<Vec2> = Vec::new();
    match att {
        Attachment::Region(r) => {
            let rw = parent_w.mul(Affine2D::from_trs(r.x, r.y, r.rotation, 1.0, 1.0));
            let hw = r.width * 0.5;
            let hh = r.height * 0.5;
            for (lx, ly) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)] {
                pts.push(rw.transform_point(Vec2::new(lx, ly)));
            }
        }
        Attachment::Mesh(m) if !m.vertices.is_empty() => {
            if m.weights.len() == m.vertices.len() && m.weights.iter().any(|l| !l.is_empty()) {
                for (v, list) in m.vertices.iter().zip(&m.weights) {
                    if list.is_empty() {
                        pts.push(parent_w.transform_point(*v));
                    } else {
                        let mut acc = Vec2::ZERO;
                        for bw in list {
                            let bw_w = worlds.get(bw.bone_index).copied().unwrap_or(parent_w);
                            let p = bw_w.transform_point(bw.local_pos);
                            acc.x += p.x * bw.weight;
                            acc.y += p.y * bw.weight;
                        }
                        pts.push(acc);
                    }
                }
            } else {
                pts.extend(m.vertices.iter().map(|&v| parent_w.transform_point(v)));
            }
        }
        Attachment::Point(p) => {
            let origin = parent_w.transform_point(Vec2::new(p.x, p.y));
            return Some((origin, Vec2::new(origin.x + 40.0, origin.y)));
        }
        Attachment::Particle(ptl) => {
            let origin = parent_w.transform_point(Vec2::new(ptl.x, ptl.y));
            return Some((origin, Vec2::new(origin.x + 40.0, origin.y)));
        }
        Attachment::Trail(tr) => {
            let pa = parent_w.transform_point(tr.tip_a);
            let pb = if tr.dual_edge {
                parent_w.transform_point(tr.tip_b)
            } else {
                Vec2::new(pa.x + 40.0, pa.y)
            };
            return Some((pa, pb));
        }
        _ => return None,
    }
    if pts.is_empty() {
        return None;
    }
    let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
    for p in pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let w = (max_x - min_x).max(1.0);
    let h = (max_y - min_y).max(1.0);
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let (a, b) = if w >= h {
        (Vec2::new(min_x, cy), Vec2::new(max_x, cy))
    } else {
        (Vec2::new(cx, min_y), Vec2::new(cx, max_y))
    };
    let parent_origin = Vec2::new(parent_w.tx, parent_w.ty);
    let da = (a.x - parent_origin.x).hypot(a.y - parent_origin.y);
    let db = (b.x - parent_origin.x).hypot(b.y - parent_origin.y);
    if db < da { Some((b, a)) } else { Some((a, b)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::{BlendMode, Color, RegionAttachment};

    fn make_region_slot(name: &str, bone: usize, x: f32, y: f32) -> SlotData {
        SlotData {
            name: name.into(),
            bone_index: bone,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Region(RegionAttachment {
                name: name.into(),
                texture_id: 0,
                x,
                y,
                rotation: 15.0,
                width: 40.0,
                height: 80.0,
                uv: [0.0, 0.0, 1.0, 1.0],
                color: Color::WHITE,
                sequence: None,
            })),
            extra_attachments: Vec::new(),
        }
    }

    #[test]
    fn duplicate_mirror_and_create_bone_for_slot_preserve_visual_positions() {
        let mut app = SericApp::new();
        app.view.mode = EditorMode::Setup;
        app.document.skeleton.skins.clear();
        app.document.skeleton.constraints.clear();
        app.document.skeleton.animations.clear();
        app.document.skeleton.control_pins.clear();
        app.document.skeleton.slots = vec![make_region_slot("wing_L", 0, 50.0, 20.0)];
        compile_skeleton(&mut app.document.skeleton).unwrap();
        app.sync_instance_after_slot_addition();

        // 水平镜像复制插槽
        app.select_single_slot(0, false);
        assert_eq!(app.mirror_selected_slots(FlipAxis::Horizontal), 1);
        assert_eq!(app.document.skeleton.slots.len(), 2);
        assert_eq!(app.document.skeleton.slots[1].name, "wing_R");
        let Attachment::Region(mirrored) = app.document.skeleton.slots[1].attachment.as_ref().unwrap() else {
            panic!("应为区域附件");
        };
        assert!((mirrored.x + 50.0).abs() < 1e-2);
        assert!((mirrored.uv[0] - 1.0).abs() < 1e-5 && (mirrored.uv[2] - 0.0).abs() < 1e-5);

        // 零偏移原地复制插槽（供 Shift+D 立即进入抓取定位）
        app.select_single_slot(0, false);
        assert_eq!(app.duplicate_selected_slots_in_place(), 1);
        assert_eq!(app.document.skeleton.slots.len(), 3);
        let Attachment::Region(dup) = app.document.skeleton.slots[2].attachment.as_ref().unwrap() else {
            panic!("应为区域附件");
        };
        assert!((dup.x - 50.0).abs() < 1e-4 && (dup.y - 20.0).abs() < 1e-4);

        // 按图一键建骨并验证原图像世界坐标未偏移
        let before_world = {
            let w = app.compute_setup_worlds()[0];
            let Attachment::Region(r) = app.document.skeleton.slots[0].attachment.as_ref().unwrap() else {
                panic!();
            };
            w.transform_point(Vec2::new(r.x, r.y))
        };
        app.select_single_slot(0, false);
        assert_eq!(app.create_bones_for_selected_slots(), 1);
        let new_bi = app.document.skeleton.slots[0].bone_index;
        assert!(new_bi > 0);
        let after_world = {
            let w = app.compute_setup_worlds()[new_bi];
            let Attachment::Region(r) = app.document.skeleton.slots[0].attachment.as_ref().unwrap() else {
                panic!();
            };
            w.transform_point(Vec2::new(r.x, r.y))
        };
        assert!((after_world.x - before_world.x).abs() < 1e-2);
        assert!((after_world.y - before_world.y).abs() < 1e-2);

        // 交互式网格细分草稿：取消不改动，调整行列后确认生成精确网格
        app.select_single_slot(0, false);
        assert!(app.begin_mesh_subdivide(false));
        {
            let draft = app.view.mesh_subdivide.as_mut().unwrap();
            draft.cols = 3;
            draft.rows = 4;
        }
        app.cancel_mesh_subdivide();
        assert!(app.view.mesh_subdivide.is_none());
        assert!(matches!(
            app.document.skeleton.slots[0].attachment,
            Some(Attachment::Region(_))
        ));

        assert!(app.begin_mesh_subdivide(false));
        {
            let draft = app.view.mesh_subdivide.as_mut().unwrap();
            draft.cols = 3;
            draft.rows = 4;
        }
        assert!(app.commit_mesh_subdivide());
        assert!(app.view.mesh_subdivide.is_none());
        let Attachment::Mesh(mesh) = app.document.skeleton.slots[0].attachment.as_ref().unwrap() else {
            panic!("确认细分后应转为网格附件");
        };
        assert_eq!(mesh.vertices.len(), (3 + 1) * (4 + 1));
    }
}
