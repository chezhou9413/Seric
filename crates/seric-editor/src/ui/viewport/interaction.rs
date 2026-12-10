// 视口交互逻辑：光标中心缩放、平移、骨骼与图像点选/框选、IK 重定向驱动与 G/R/S/FFD 拖拽

use super::draw_util::{
    BOX_SELECT_MIN_PX, ROTATE_DEADZONE_PX, shortest_angle_diff, tri_barycentric,
};
use super::{screen_to_world, world_to_screen};
use crate::app::{
    AxisConstraint, EditorMode, KeyChannels, PropertyTab, SelectMode, SericApp, TransformTool,
};
use eframe::egui::{self, Pos2, Rect};
use seric_core::{Affine2D, Attachment, BonePose, Constraint, Vec2 as CoreVec2, centroid};

// 插槽附件在当前帧的屏幕空间几何信息（含 UV、贴图与非透明区域紧凑包围盒，供像素级点选与高亮复用）
pub(super) struct SlotScreenGeom {
    pub aabb: Rect,
    pub opaque_aabb: Rect,
    //图像旋转/缩放的实际枢轴：区域图取附件中心，网格取顶点质心
    pub pivot: Pos2,
    pub quad: Option<[Pos2; 4]>,
    pub verts: Vec<Pos2>,
    pub uvs: Vec<CoreVec2>,
    pub texture_id: u32,
    pub tris: Vec<[usize; 3]>,
}

pub(super) fn handle_camera_input(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) {
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let factor = (1.0 + scroll * 0.0018).clamp(0.75, 1.35);
            let old_zoom = app.view.zoom;
            let new_zoom = (old_zoom * factor).clamp(0.15, 10.0);
            if let Some(cursor) = ui.input(|i| i.pointer.hover_pos()) {
                let anchor_world = screen_to_world(rect, app.view.pan, old_zoom, cursor);
                app.view.zoom = new_zoom;
                let after = world_to_screen(rect, app.view.pan, new_zoom, anchor_world.x, anchor_world.y);
                app.view.pan += cursor - after;
            } else {
                app.view.zoom = new_zoom;
            }
        }
    }
    if response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary)
    {
        app.view.pan += response.drag_delta();
    }
}

pub(super) fn handle_transform_interaction(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) {
    let additive = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl);
    let allow_bones = app.active_page().show_bones && app.selection.select_mode != SelectMode::ImagesOnly;
    let allow_images = app.selection.select_mode != SelectMode::BonesOnly;

    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        if super::render::hit_test_active_gizmo(app, rect, pos).is_some() {
            return;
        }
        let hit_bone = if allow_bones {
            pick_bone(app, rect, pos)
        } else {
            None
        };
        if let Some(hit) = hit_bone {
            if additive {
                app.toggle_bone_selection(hit);
                app.panels.prop_tab = PropertyTab::Bone;
                app.status_message = format!(
                    "已多选 {} 根骨骼（主: '{}'，按 H 可隐藏）",
                    app.selection.selected_bones.len(),
                    app.document.skeleton.bones[app.selection.selected_bone].name
                );
            } else {
                app.select_single_bone(hit);
                app.panels.prop_tab = PropertyTab::Bone;
                if app.is_ik_target_bone(hit) {
                    app.status_message = format!(
                        "已选中 IK 目标骨 '{}'（用移动工具拖拽即可驱动 IK 链）",
                        app.document.skeleton.bones[hit].name
                    );
                } else if let Some((_, tgt)) = app.find_active_ik_for_bone(hit) {
                    app.status_message = format!(
                        "已选中受 IK 控制骨骼 '{}'（移动拖拽将自动驱动目标骨 '{}'）",
                        app.document.skeleton.bones[hit].name,
                        app.document.skeleton.bones[tgt].name
                    );
                } else {
                    app.status_message = format!(
                        "已选中骨骼 '{}'（按 H 隐藏，Alt+H 显影）",
                        app.document.skeleton.bones[hit].name
                    );
                }
            }
        } else if allow_images
            && let Some(slot_idx) = pick_slot(app, rect, pos)
        {
            if additive {
                app.toggle_slot_selection(slot_idx, true);
                app.status_message = format!(
                    "已多选 {} 个图像插槽（按 H 隐藏，Alt+H 显影）",
                    app.selection.selected_slots.len()
                );
            } else {
                app.select_single_slot(slot_idx, true);
                app.status_message = format!(
                    "已选中图像 '{}'（可按 M 进入编辑模式细分与调点）",
                    app.document.skeleton.slots[slot_idx].name
                );
            }
        } else if !additive {
            app.selection.selected_slot = None;
            app.selection.selected_slots.clear();
        }
    }

    // Select 工具或“仅选图像”且未启用变换工具时，左键拖拽执行骨骼 / 图像框选
    let box_select_mode = app.view.tool == TransformTool::Select
        || (app.selection.select_mode == SelectMode::ImagesOnly
            && (app.view.mode != EditorMode::Setup || app.selected_editable_image_slot().is_none()));
    if box_select_mode {
        if response.drag_started_by(egui::PointerButton::Primary) {
            app.view.box_select_start = response.interact_pointer_pos();
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && let Some(start) = app.view.box_select_start.take()
            && let Some(end) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
        {
            let sel_rect = Rect::from_two_pos(start, end);
            if sel_rect.width() > BOX_SELECT_MIN_PX || sel_rect.height() > BOX_SELECT_MIN_PX {
                let eff_hidden = app.effective_hidden_bones();
                let mut picked_bones = if additive && allow_bones {
                    app.selection.selected_bones.clone()
                } else {
                    Vec::new()
                };
                if allow_bones {
                    for (idx, bone) in app.document.skeleton.bones.iter().enumerate() {
                        if eff_hidden.get(idx).copied().unwrap_or(false) {
                            continue;
                        }
                        let Some(&world) = app.document.instance.world_transforms.get(idx) else {
                            continue;
                        };
                        let glyph = super::BoneGlyph::new(app, rect, world, bone.length);
                        let (head, tail) = (glyph.head, glyph.tip);
                        let mid = Pos2::new((head.x + tail.x) * 0.5, (head.y + tail.y) * 0.5);
                        if (sel_rect.contains(head) || sel_rect.contains(mid))
                            && !picked_bones.contains(&idx)
                        {
                            picked_bones.push(idx);
                        }
                    }
                }

                let mut picked_slots = if additive && allow_images {
                    app.selection.selected_slots.clone()
                } else {
                    Vec::new()
                };
                if allow_images {
                    for si in collect_slots_in_rect(app, rect, sel_rect) {
                        if !picked_slots.contains(&si) {
                            picked_slots.push(si);
                        }
                    }
                }

                match (allow_bones && !picked_bones.is_empty(), allow_images && !picked_slots.is_empty()) {
                    (true, true) => {
                        let bc = picked_bones.len();
                        let sc = picked_slots.len();
                        app.set_bone_selection(picked_bones);
                        app.selection.selected_slot = picked_slots.last().copied();
                        app.selection.selected_slots = picked_slots;
                        app.panels.prop_tab = PropertyTab::Bone;
                        app.status_message = format!(
                            "框选了 {bc} 根骨骼与 {sc} 个图像（按 H 隐藏，Alt+H 显影）"
                        );
                    }
                    (true, false) => {
                        let bc = picked_bones.len();
                        app.set_bone_selection(picked_bones);
                        app.panels.prop_tab = PropertyTab::Bone;
                        app.status_message = format!("框选了 {bc} 根骨骼（按 H 隐藏，Alt+H 显影）");
                    }
                    (false, true) => {
                        let sc = picked_slots.len();
                        app.set_slot_selection(picked_slots, true);
                        app.status_message = format!("框选了 {sc} 个图像（按 H 隐藏，Alt+H 显影）");
                    }
                    (false, false) => {
                        if !additive {
                            app.selection.selected_slots.clear();
                        }
                    }
                }
            }
        }
        return;
    }

    if response.drag_started_by(egui::PointerButton::Primary) {
        app.document.history.begin_drag(&app.document.skeleton);
        app.view.viewport_drag_dirty = false;
        app.view.rotate_drag_prev_angle = None;
        app.view.active_gizmo_axis = response
            .interact_pointer_pos()
            .and_then(|pos| super::render::hit_test_active_gizmo(app, rect, pos));
        app.view.active_ik_redirect = None;
        app.sanitize_bone_selection();

        // 在 Animate 模式单选受活跃 IK 控制的链骨并用移动工具拖拽时，自动重定向驱动其 IK 目标骨
        if app.view.tool == TransformTool::Move
            && app.view.mode == EditorMode::Animate
            && app.selection.selected_bones.len() == 1
            && let Some((ci, tgt)) = app.find_active_ik_for_bone(app.selection.selected_bone)
        {
            app.view.active_ik_redirect = Some((app.selection.selected_bone, tgt, ci));
        }

        if app.view.tool == TransformTool::Rotate
            && let Some(pos) = response.interact_pointer_pos()
        {
            let pivot_screen = if app.view.mode == EditorMode::Setup
                && let Some(si) = app.selected_editable_image_slot()
                && let Some(geom) = compute_slot_screen_geom(app, rect, si)
            {
                Some(geom.pivot)
            } else if allow_bones {
                app.document
                    .instance
                    .world_transforms
                    .get(app.selection.selected_bone)
                    .map(|w| world_to_screen(rect, app.view.pan, app.view.zoom, w.tx, w.ty))
            } else {
                None
            };
            if let Some(ps) = pivot_screen {
                let v = pos - ps;
                if v.length_sq() >= ROTATE_DEADZONE_PX * ROTATE_DEADZONE_PX {
                    app.view.rotate_drag_prev_angle = Some((-v.y).atan2(v.x).to_degrees());
                }
            }
        }
    }

    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        // 物体模式下已明确选中图像时，G/R/S 拖拽直接摆位该图像（Region 或刚性 Mesh）
        if app.view.mode == EditorMode::Setup
            && let Some(slot_idx) = app.selected_editable_image_slot()
        {
            handle_object_image_transform_drag(app, rect, response, pos, slot_idx);
            return;
        }
        app.sanitize_bone_selection();
        if !allow_bones || app.selection.selected_bones.is_empty() {
            return;
        }
        app.document.playing = false;
        let delta = response.drag_delta();

        match app.view.tool {
            TransformTool::Select => {}
            TransformTool::Move => {
                if delta.length_sq() > 0.0 {
                    let (targets, redirect_from) = if let Some((src_b, tgt_b, _)) = app.view.active_ik_redirect {
                        (vec![tgt_b], Some(src_b))
                    } else {
                        (app.top_level_selected_bones(), None)
                    };
                    let mut edits: Vec<(usize, BonePose)> = Vec::with_capacity(targets.len());
                    for idx in targets {
                        let bone_w = app.document.instance.world_transforms.get(idx).copied().unwrap_or_default();
                        let parent_w = app.document.skeleton.bones[idx]
                            .parent
                            .and_then(|p| app.document.instance.world_transforms.get(p).copied());
                        let world_delta = crate::app::pose_tool::drag_world_delta_in_space(
                            delta,
                            app.view.zoom,
                            app.view.active_gizmo_axis,
                            app.view.transform_space,
                            bone_w,
                            parent_w,
                        );
                        if world_delta.x.abs() <= 1e-6 && world_delta.y.abs() <= 1e-6 {
                            continue;
                        }
                        let mut pose = app.editable_pose(idx);
                        let local_delta = parent_w
                            .and_then(|pw| pw.inverse())
                            .map_or(world_delta, |inv| inv.transform_vector(world_delta));
                        pose.x += local_delta.x;
                        pose.y += local_delta.y;
                        edits.push((idx, pose));
                    }
                    if !edits.is_empty() {
                        app.view.viewport_drag_dirty = true;
                        app.apply_edited_poses(&edits, KeyChannels::TRANSLATE, redirect_from);
                    }
                }
            }
            TransformTool::Rotate => {
                let pivot_world_pos = if app.view.pivot_mode == crate::app::PivotMode::Common
                    && app.selection.selected_bones.len() > 1
                {
                    crate::app::pose_tool::common_pivot_world(app, &app.selection.selected_bones)
                } else {
                    app.document
                        .instance
                        .world_transforms
                        .get(app.selection.selected_bone)
                        .map(|w| CoreVec2::new(w.tx, w.ty))
                };
                let Some(pivot_pos) = pivot_world_pos else {
                    return;
                };
                let pivot_screen = world_to_screen(rect, app.view.pan, app.view.zoom, pivot_pos.x, pivot_pos.y);
                let v = pos - pivot_screen;
                if v.length_sq() >= ROTATE_DEADZONE_PX * ROTATE_DEADZONE_PX {
                    let cur_angle = (-v.y).atan2(v.x).to_degrees();
                    let delta_deg = match app.view.rotate_drag_prev_angle {
                        Some(prev) => shortest_angle_diff(prev, cur_angle),
                        None => 0.0,
                    };
                    app.view.rotate_drag_prev_angle = Some(cur_angle);
                    if delta_deg.abs() > 1e-4 {
                        let (edits, moved_pos) = crate::app::pose_tool::build_rotated_bone_edits(
                            app,
                            &app.selection.selected_bones,
                            delta_deg,
                            app.view.pivot_mode,
                        );
                        if !edits.is_empty() {
                            app.view.viewport_drag_dirty = true;
                            let ch = if moved_pos {
                                KeyChannels { translate: true, rotate: true, scale: false, shear: false }
                            } else {
                                KeyChannels::ROTATE
                            };
                            app.apply_edited_poses(&edits, ch, None);
                        }
                    }
                }
            }
            TransformTool::Scale => {
                let (fx, fy) = scale_factors_from_drag(delta, app.view.active_gizmo_axis);
                if (fx - 1.0).abs() > 1e-4 || (fy - 1.0).abs() > 1e-4 {
                    let use_common = app.view.pivot_mode == crate::app::PivotMode::Common
                        && app.selection.selected_bones.len() > 1;
                    let pivot = if use_common {
                        crate::app::pose_tool::common_pivot_world(app, &app.selection.selected_bones)
                            .unwrap_or_default()
                    } else {
                        CoreVec2::ZERO
                    };
                    let mut edits: Vec<(usize, BonePose)> = Vec::with_capacity(app.selection.selected_bones.len());
                    for &idx in &app.selection.selected_bones {
                        let mut pose = app.editable_pose(idx);
                        pose.scale_x = (pose.scale_x * fx).clamp(0.05, 10.0);
                        pose.scale_y = (pose.scale_y * fy).clamp(0.05, 10.0);
                        if use_common && let Some(&bw) = app.document.instance.world_transforms.get(idx) {
                            let new_wx = pivot.x + (bw.tx - pivot.x) * fx;
                            let new_wy = pivot.y + (bw.ty - pivot.y) * fy;
                            let wd = CoreVec2::new(new_wx - bw.tx, new_wy - bw.ty);
                            let ld = app.document.skeleton.bones[idx]
                                .parent
                                .and_then(|p| app.document.instance.world_transforms[p].inverse())
                                .map_or(wd, |inv| inv.transform_vector(wd));
                            pose.x += ld.x;
                            pose.y += ld.y;
                        }
                        edits.push((idx, pose));
                    }
                    if !edits.is_empty() {
                        app.view.viewport_drag_dirty = true;
                        let ch = if use_common {
                            KeyChannels { translate: true, rotate: false, scale: true, shear: false }
                        } else {
                            KeyChannels::SCALE
                        };
                        app.apply_edited_poses(&edits, ch, None);
                    }
                }
            }
            TransformTool::Shear => {
                if delta.length_sq() > 0.0 {
                    let d_sx = match app.view.active_gizmo_axis {
                        Some(AxisConstraint::Y) => 0.0,
                        _ => delta.x * 0.35,
                    };
                    let d_sy = match app.view.active_gizmo_axis {
                        Some(AxisConstraint::X) => 0.0,
                        _ => -delta.y * 0.35,
                    };
                    let mut edits: Vec<(usize, BonePose)> = Vec::with_capacity(app.selection.selected_bones.len());
                    for &idx in &app.selection.selected_bones {
                        let mut pose = app.editable_pose(idx);
                        pose.shear_x = (pose.shear_x + d_sx).clamp(-85.0, 85.0);
                        pose.shear_y = (pose.shear_y + d_sy).clamp(-85.0, 85.0);
                        edits.push((idx, pose));
                    }
                    if !edits.is_empty() {
                        app.view.viewport_drag_dirty = true;
                        app.apply_edited_poses(&edits, KeyChannels::SHEAR, None);
                    }
                }
            }
            TransformTool::Pose => {
                let target_world = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
                let edits = crate::app::pose_tool::solve_pose_chain_drag(
                    app,
                    app.selection.selected_bone,
                    target_world,
                    app.view.pose_chain_len,
                );
                if !edits.is_empty() {
                    app.view.viewport_drag_dirty = true;
                    app.apply_edited_poses(&edits, KeyChannels::ROTATE, None);
                }
            }
        }
    }

    if response.drag_stopped_by(egui::PointerButton::Primary) {
        if app.view.viewport_drag_dirty && app.view.mode == EditorMode::Setup {
            app.document.skeleton.sync_linked_meshes();
            app.refresh_pose();
        }
        app.document.history.end_drag(app.view.viewport_drag_dirty);
        app.view.viewport_drag_dirty = false;
        app.view.rotate_drag_prev_angle = None;
        app.view.active_gizmo_axis = None;
        app.view.active_ik_redirect = None;
    }
}

// 按活动 Gizmo 轴向计算单步缩放倍率（X 红柄仅横向、Y 绿柄仅纵向、其余等比缩放）
fn scale_factors_from_drag(delta: egui::Vec2, axis: Option<AxisConstraint>) -> (f32, f32) {
    match axis {
        Some(AxisConstraint::X) => ((1.0 + delta.x * 0.008).clamp(0.5, 1.5), 1.0),
        Some(AxisConstraint::Y) => (1.0, (1.0 - delta.y * 0.008).clamp(0.5, 1.5)),
        _ => {
            let f = (1.0 + (delta.x - delta.y) * 0.006).clamp(0.5, 1.5);
            (f, f)
        }
    }
}

// 物体模式下直接通过 G/R/S 在视口拖拽选中图像的位置、旋转与大小（支持单轴手柄约束）
fn handle_object_image_transform_drag(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    pos: Pos2,
    slot_idx: usize,
) {
    let delta = response.drag_delta();
    let bone_idx = app.document.skeleton.slots[slot_idx].bone_index;
    let Some(&bone_world) = app.document.instance.world_transforms.get(bone_idx) else {
        return;
    };
    let Some(inv) = bone_world.inverse() else {
        return;
    };
    match app.view.tool {
        TransformTool::Select | TransformTool::Shear | TransformTool::Pose => {}
        TransformTool::Move => {
            let eff_delta = match app.view.active_gizmo_axis {
                Some(AxisConstraint::X) => egui::Vec2::new(delta.x, 0.0),
                Some(AxisConstraint::Y) => egui::Vec2::new(0.0, delta.y),
                _ => delta,
            };
            if eff_delta.length_sq() <= 1e-4 {
                return;
            }
            let prev_w = screen_to_world(rect, app.view.pan, app.view.zoom, pos - eff_delta);
            let cur_w = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
            let prev_l = inv.transform_point(prev_w);
            let cur_l = inv.transform_point(cur_w);
            let (dlx, dly) = (cur_l.x - prev_l.x, cur_l.y - prev_l.y);
            let setup_worlds = app.compute_setup_worlds();
            if let Some(att) = app.document.attachment_mut(slot_idx) {
                match att {
                    Attachment::Region(r) => {
                        r.x += dlx;
                        r.y += dly;
                    }
                    Attachment::Mesh(m) => {
                        for vi in 0..m.vertices.len() {
                            m.vertices[vi].x += dlx;
                            m.vertices[vi].y += dly;
                            if !m.weights.is_empty() {
                                seric_core::sync_vertex_weights_after_move(m, vi, bone_idx, &setup_worlds);
                            }
                        }
                    }
                    _ => return,
                }
                app.view.viewport_drag_dirty = true;
                app.refresh_pose();
            }
        }
        TransformTool::Rotate => {
            let Some(geom) = compute_slot_screen_geom(app, rect, slot_idx) else {
                return;
            };
            let v = pos - geom.pivot;
            if v.length_sq() < ROTATE_DEADZONE_PX * ROTATE_DEADZONE_PX {
                return;
            }
            let cur_angle = (-v.y).atan2(v.x).to_degrees();
            let delta_deg = match app.view.rotate_drag_prev_angle {
                Some(prev) => shortest_angle_diff(prev, cur_angle),
                None => 0.0,
            };
            app.view.rotate_drag_prev_angle = Some(cur_angle);
            if delta_deg.abs() <= 1e-4 {
                return;
            }
            let setup_worlds = app.compute_setup_worlds();
            if let Some(att) = app.document.attachment_mut(slot_idx) {
                match att {
                    Attachment::Region(r) => r.rotation += delta_deg,
                    Attachment::Mesh(m) if !m.vertices.is_empty() => {
                        let c = centroid(m.vertices.iter().copied()).unwrap_or(CoreVec2::ZERO);
                        let (s, co) = delta_deg.to_radians().sin_cos();
                        for vi in 0..m.vertices.len() {
                            let rx = m.vertices[vi].x - c.x;
                            let ry = m.vertices[vi].y - c.y;
                            m.vertices[vi].x = c.x + rx * co - ry * s;
                            m.vertices[vi].y = c.y + rx * s + ry * co;
                            if !m.weights.is_empty() {
                                seric_core::sync_vertex_weights_after_move(m, vi, bone_idx, &setup_worlds);
                            }
                        }
                    }
                    _ => return,
                }
                app.view.viewport_drag_dirty = true;
                app.refresh_pose();
            }
        }
        TransformTool::Scale => {
            let (fx, fy) = scale_factors_from_drag(delta, app.view.active_gizmo_axis);
            if (fx - 1.0).abs() <= 1e-4 && (fy - 1.0).abs() <= 1e-4 {
                return;
            }
            let setup_worlds = app.compute_setup_worlds();
            if let Some(att) = app.document.attachment_mut(slot_idx) {
                match att {
                    Attachment::Region(r) => {
                        r.width = (r.width * fx).clamp(2.0, 8192.0);
                        r.height = (r.height * fy).clamp(2.0, 8192.0);
                    }
                    Attachment::Mesh(m) if !m.vertices.is_empty() => {
                        let c = centroid(m.vertices.iter().copied()).unwrap_or(CoreVec2::ZERO);
                        for vi in 0..m.vertices.len() {
                            m.vertices[vi].x = c.x + (m.vertices[vi].x - c.x) * fx;
                            m.vertices[vi].y = c.y + (m.vertices[vi].y - c.y) * fy;
                            if !m.weights.is_empty() {
                                seric_core::sync_vertex_weights_after_move(m, vi, bone_idx, &setup_worlds);
                            }
                        }
                    }
                    _ => return,
                }
                app.view.viewport_drag_dirty = true;
                app.refresh_pose();
            }
        }
    }
}

// 按“IK目标准星 -> 关节点直击 -> 骨身中心轴 -> 容错外环”分层拾取骨骼，避免长骨压制短骨或父骨抢占子骨关节
pub(super) fn pick_bone(app: &SericApp, rect: Rect, cursor: Pos2) -> Option<usize> {
    let eff_hidden = app.effective_hidden_bones();
    // 优先拾取 IK 目标骨准星，避免与链末端重叠时难选中（收紧至准星尺寸，不抢占邻骨）
    let mut best_ik_target: Option<(usize, f32)> = None;
    for c in &app.document.skeleton.constraints {
        if let Constraint::Ik(ik) = c
            && !eff_hidden.get(ik.target_bone).copied().unwrap_or(false)
            && let Some(&world) = app.document.instance.world_transforms.get(ik.target_bone)
        {
            let center = world_to_screen(rect, app.view.pan, app.view.zoom, world.tx, world.ty);
            let d = center.distance(cursor);
            if d < 11.5 && best_ik_target.is_none_or(|(_, bd)| d < bd) {
                best_ik_target = Some((ik.target_bone, d));
            }
        }
    }
    if let Some((idx, _)) = best_ik_target {
        return Some(idx);
    }

    let mut best: Option<(usize, u8, f32)> = None;
    for (idx, bone) in app.document.skeleton.bones.iter().enumerate() {
        if eff_hidden.get(idx).copied().unwrap_or(false) {
            continue;
        }
        let Some(&world) = app.document.instance.world_transforms.get(idx) else {
            continue;
        };
        if let Some(ctrl) = &bone.control
            && ctrl.shape != seric_core::BoneControlShape::Bone
        {
            let head = world_to_screen(rect, app.view.pan, app.view.zoom, world.tx, world.ty);
            let r = super::control_bone_draw::control_screen_radius(app, ctrl.size) + 4.5;
            let d = head.distance(cursor);
            if d <= r && best.is_none_or(|(_, bt, bs)| 0 < bt || (bt == 0 && d < bs)) {
                best = Some((idx, 0u8, d));
            }
            continue;
        }
        let glyph = super::BoneGlyph::new(app, rect, world, bone.length);
        let hit = glyph.hit_metrics(cursor);
        let child_bias = if bone.parent.is_some() { -0.05 } else { 0.0 };
        let candidate = if hit.on_head {
            Some((0u8, hit.head_dist + hit.screen_len * 0.008 + child_bias))
        } else if hit.inside_body {
            Some((1u8, hit.perp_dist + hit.screen_len * 0.015 + child_bias))
        } else if !hit.has_length && hit.head_dist <= 10.5 {
            Some((2u8, hit.head_dist + child_bias))
        } else if hit.has_length && hit.edge_dist <= 7.5 {
            Some((2u8, hit.edge_dist + hit.perp_dist * 0.15 + hit.screen_len * 0.005 + child_bias))
        } else {
            None
        };
        if let Some((tier, score)) = candidate
            && best.is_none_or(|(_, bt, bs)| tier < bt || (tier == bt && score < bs))
        {
            best = Some((idx, tier, score));
        }
    }
    best.map(|(i, _, _)| i)
}

// 计算单个可见图像插槽的屏幕空间顶点、三角形与包围盒（完整支持区域图、蒙皮权重与 FFD 变形）
pub(super) fn compute_slot_screen_geom(
    app: &SericApp,
    rect: Rect,
    slot_idx: usize,
) -> Option<SlotScreenGeom> {
    let slot = app.document.skeleton.slots.get(slot_idx)?;
    let st = app.document.instance.slot_states.get(slot_idx)?;
    if !st.visible {
        return None;
    }
    let bone_world = *app.document.instance.world_transforms.get(slot.bone_index)?;
    let att = app.document.instance.resolve_attachment(&app.document.skeleton, slot_idx)?;

    match att {
        Attachment::Region(region) => {
            if st.color.a * region.color.a <= 1e-4 {
                return None;
            }
            let att_local = Affine2D::from_trs(region.x, region.y, region.rotation, 1.0, 1.0);
            let world = bone_world.mul(att_local);
            let hw = region.width * 0.5;
            let hh = region.height * 0.5;
            let corners = [
                world.transform_point(CoreVec2::new(-hw, -hh)),
                world.transform_point(CoreVec2::new(hw, -hh)),
                world.transform_point(CoreVec2::new(hw, hh)),
                world.transform_point(CoreVec2::new(-hw, hh)),
            ];
            let s = [
                world_to_screen(rect, app.view.pan, app.view.zoom, corners[0].x, corners[0].y),
                world_to_screen(rect, app.view.pan, app.view.zoom, corners[1].x, corners[1].y),
                world_to_screen(rect, app.view.pan, app.view.zoom, corners[2].x, corners[2].y),
                world_to_screen(rect, app.view.pan, app.view.zoom, corners[3].x, corners[3].y),
            ];
            let aabb = rect_from_points(&s)?;
            let [u0, v0, u1, v1] = region.uv;
            let uvs = vec![
                CoreVec2::new(u0, v1),
                CoreVec2::new(u1, v1),
                CoreVec2::new(u1, v0),
                CoreVec2::new(u0, v0),
            ];
            let opaque_aabb = if region.texture_id > 0
                && let Some([ou0, ov0, ou1, ov1]) = app.document.textures.opaque_uv_bounds(region.texture_id)
                && (u1 - u0).abs() > 1e-5
                && (v1 - v0).abs() > 1e-5
            {
                let fx0 = ((ou0 - u0) / (u1 - u0)).clamp(0.0, 1.0);
                let fx1 = ((ou1 - u0) / (u1 - u0)).clamp(0.0, 1.0);
                let fy0 = ((ov0 - v0) / (v1 - v0)).clamp(0.0, 1.0);
                let fy1 = ((ov1 - v0) / (v1 - v0)).clamp(0.0, 1.0);
                let (min_fx, max_fx) = (fx0.min(fx1), fx0.max(fx1));
                let (min_fy, max_fy) = (fy0.min(fy1), fy0.max(fy1));
                if max_fx - min_fx > 1e-4 && max_fy - min_fy > 1e-4 {
                    let oc = [
                        world.transform_point(CoreVec2::new((min_fx - 0.5) * region.width, (0.5 - max_fy) * region.height)),
                        world.transform_point(CoreVec2::new((max_fx - 0.5) * region.width, (0.5 - max_fy) * region.height)),
                        world.transform_point(CoreVec2::new((max_fx - 0.5) * region.width, (0.5 - min_fy) * region.height)),
                        world.transform_point(CoreVec2::new((min_fx - 0.5) * region.width, (0.5 - min_fy) * region.height)),
                    ];
                    let os = [
                        world_to_screen(rect, app.view.pan, app.view.zoom, oc[0].x, oc[0].y),
                        world_to_screen(rect, app.view.pan, app.view.zoom, oc[1].x, oc[1].y),
                        world_to_screen(rect, app.view.pan, app.view.zoom, oc[2].x, oc[2].y),
                        world_to_screen(rect, app.view.pan, app.view.zoom, oc[3].x, oc[3].y),
                    ];
                    rect_from_points(&os).expect("4 corners")
                } else {
                    aabb
                }
            } else {
                aabb
            };
            let pivot = world_to_screen(rect, app.view.pan, app.view.zoom, world.tx, world.ty);
            Some(SlotScreenGeom {
                aabb,
                opaque_aabb,
                pivot,
                quad: Some(s),
                verts: s.to_vec(),
                uvs,
                texture_id: region.texture_id,
                tris: vec![[0, 1, 2], [0, 2, 3]],
            })
        }
        Attachment::Mesh(mesh) => {
            if st.color.a * mesh.color.a <= 1e-4 || mesh.vertices.is_empty() {
                return None;
            }
            let deforms = app.document.instance.mesh_deforms(mesh, slot_idx);
            let positions = seric_core::deform::world_vertices(&mesh.vertices, &mesh.weights, deforms, &app.document.instance.world_transforms, bone_world);
            let verts: Vec<_> = positions.map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y)).collect();
            let aabb = rect_from_points(&verts)?;
            let vlen = verts.len();
            let mut tris = Vec::with_capacity(mesh.indices.len() / 3);
            for chunk in mesh.indices.chunks_exact(3) {
                let (a, b, c) = (chunk[0] as usize, chunk[1] as usize, chunk[2] as usize);
                if a < vlen && b < vlen && c < vlen {
                    tris.push([a, b, c]);
                }
            }
            let opaque_pts: Vec<Pos2> = if mesh.texture_id > 0 && mesh.uvs.len() == vlen {
                verts
                    .iter()
                    .zip(mesh.uvs.iter())
                    .filter_map(|(&sp, &uv)| {
                        app.document
                            .textures
                            .sample_alpha(mesh.texture_id, uv.x, uv.y)
                            .is_some_and(|a| a >= 12)
                            .then_some(sp)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let opaque_aabb = rect_from_points(&opaque_pts).unwrap_or(aabb);
            let pivot_local = centroid(mesh.vertices.iter().copied()).unwrap_or(CoreVec2::ZERO);
            let pivot_w = bone_world.transform_point(pivot_local);
            let pivot = world_to_screen(rect, app.view.pan, app.view.zoom, pivot_w.x, pivot_w.y);
            Some(SlotScreenGeom {
                aabb,
                opaque_aabb,
                pivot,
                quad: None,
                verts,
                uvs: mesh.uvs.clone(),
                texture_id: mesh.texture_id,
                tris,
            })
        }
        Attachment::BoundingBox(_) => {
            let world_pts = app.document.instance.evaluate_bounding_box_world(&app.document.skeleton, slot_idx)?;
            if world_pts.len() < 3 {
                return None;
            }
            let verts: Vec<Pos2> = world_pts
                .iter()
                .map(|&wp| world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y))
                .collect();
            let aabb = rect_from_points(&verts)?;
            let mut tris = Vec::with_capacity(verts.len().saturating_sub(2));
            for i in 1..verts.len() - 1 {
                tris.push([0, i, i + 1]);
            }
            Some(SlotScreenGeom {
                aabb,
                opaque_aabb: aabb,
                pivot: aabb.center(),
                quad: None,
                verts,
                uvs: Vec::new(),
                texture_id: 0,
                tris,
            })
        }
        Attachment::Point(_) => {
            let (wp, _) = app.document.instance.evaluate_point_world(&app.document.skeleton, slot_idx)?;
            let sp = world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y);
            let r = 10.0;
            let q = [
                Pos2::new(sp.x - r, sp.y - r),
                Pos2::new(sp.x + r, sp.y - r),
                Pos2::new(sp.x + r, sp.y + r),
                Pos2::new(sp.x - r, sp.y + r),
            ];
            let aabb = Rect::from_center_size(sp, egui::Vec2::splat(r * 2.0));
            Some(SlotScreenGeom {
                aabb,
                opaque_aabb: aabb,
                pivot: sp,
                quad: Some(q),
                verts: q.to_vec(),
                uvs: Vec::new(),
                texture_id: 0,
                tris: vec![[0, 1, 2], [0, 2, 3]],
            })
        }
        Attachment::Particle(ptl) => {
            let bone_world = *app.document.instance.world_transforms.get(slot.bone_index)?;
            let ew = ptl.emitter_world(bone_world);
            let sp = world_to_screen(rect, app.view.pan, app.view.zoom, ew.tx, ew.ty);
            let r = 12.0;
            let q = [
                Pos2::new(sp.x - r, sp.y - r),
                Pos2::new(sp.x + r, sp.y - r),
                Pos2::new(sp.x + r, sp.y + r),
                Pos2::new(sp.x - r, sp.y + r),
            ];
            let aabb = Rect::from_center_size(sp, egui::Vec2::splat(r * 2.0));
            Some(SlotScreenGeom {
                aabb,
                opaque_aabb: aabb,
                pivot: sp,
                quad: Some(q),
                verts: q.to_vec(),
                uvs: Vec::new(),
                texture_id: 0,
                tris: vec![[0, 1, 2], [0, 2, 3]],
            })
        }
        Attachment::Trail(tr) => {
            let bone_world = *app.document.instance.world_transforms.get(slot.bone_index)?;
            let wa = bone_world.transform_point(tr.tip_a);
            let wb = if tr.dual_edge { bone_world.transform_point(tr.tip_b) } else { wa };
            let sa = world_to_screen(rect, app.view.pan, app.view.zoom, wa.x, wa.y);
            let sb = world_to_screen(rect, app.view.pan, app.view.zoom, wb.x, wb.y);
            let aabb = Rect::from_two_pos(sa, sb).expand(12.0);
            let q = [aabb.left_top(), aabb.right_top(), aabb.right_bottom(), aabb.left_bottom()];
            Some(SlotScreenGeom {
                aabb,
                opaque_aabb: aabb,
                pivot: aabb.center(),
                quad: Some(q),
                verts: q.to_vec(),
                uvs: Vec::new(),
                texture_id: 0,
                tris: vec![[0, 1, 2], [0, 2, 3]],
            })
        }
        Attachment::Clipping(_) | Attachment::Path(_) => None,
    }
}

// 按绘制顺序自顶向下执行非透明像素级精确点选与悬停检测（自动穿透贴图透明留白区域）
pub(super) fn pick_slot(app: &SericApp, rect: Rect, cursor: Pos2) -> Option<usize> {
    let eff_hidden_bones = app.effective_hidden_bones();
    for &slot_idx in app.document.instance.draw_order.iter().rev() {
        if app.is_slot_editor_hidden(slot_idx, &eff_hidden_bones) {
            continue;
        }
        let Some(geom) = compute_slot_screen_geom(app, rect, slot_idx) else {
            continue;
        };
        if !geom.aabb.expand(3.0).contains(cursor) {
            continue;
        }
        let has_alpha_tex = geom.texture_id > 0 && geom.uvs.len() == geom.verts.len();
        for &[a, b, c] in &geom.tris {
            let Some(bary) = tri_barycentric(cursor, geom.verts[a], geom.verts[b], geom.verts[c]) else {
                continue;
            };
            if has_alpha_tex {
                let u = geom.uvs[a].x * bary[0] + geom.uvs[b].x * bary[1] + geom.uvs[c].x * bary[2];
                let v = geom.uvs[a].y * bary[0] + geom.uvs[b].y * bary[1] + geom.uvs[c].y * bary[2];
                if let Some(alpha) = app.document.textures.sample_alpha(geom.texture_id, u, v)
                    && alpha < 12
                {
                    continue;
                }
            }
            return Some(slot_idx);
        }
    }
    None
}

// 框选视口中非透明主体区域落入或相交于矩形框内的全部可见图像插槽
pub(super) fn collect_slots_in_rect(app: &SericApp, rect: Rect, sel_rect: Rect) -> Vec<usize> {
    let mut out = Vec::new();
    let eff_hidden_bones = app.effective_hidden_bones();
    for &slot_idx in &app.document.instance.draw_order {
        if app.is_slot_editor_hidden(slot_idx, &eff_hidden_bones) {
            continue;
        }
        let Some(geom) = compute_slot_screen_geom(app, rect, slot_idx) else {
            continue;
        };
        if sel_rect.intersects(geom.opaque_aabb) {
            out.push(slot_idx);
        }
    }
    out
}

fn rect_from_points(pts: &[Pos2]) -> Option<Rect> {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &p in pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    if !min_x.is_finite() {
        return None;
    }
    Some(Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y)))
}

