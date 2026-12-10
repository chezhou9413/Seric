// 视口网格逐点/框选调整、交互式点边面细分与权重编辑（选点/点绑硬权重/笔刷/橡皮擦/衰减/渐变/切刀）

use super::draw_util::{
    BOX_SELECT_MIN_PX, HANDLE_PICK_PX, draw_select_box, draw_tag_pill, nearest_within,
    tri_barycentric,
};
use super::interaction::{compute_slot_screen_geom, pick_bone};
use super::{screen_to_world, world_to_screen};
use crate::app::{EditorMode, MeshEditTool, SericApp, WeightPaintTool};
use crate::ui::theme::bone_weight_color;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use seric_core::{
    Attachment, BrushFalloff, Vec2 as CoreVec2, WeightBrushOp, apply_weight_gradient,
    find_symmetric_bone, paint_vertex_weight, sharpen_vertex_weight, smooth_mesh_weights,
};

// 权重热力图渐变色（0=深蓝 → 0.25=青 → 0.5=绿 → 0.75=黄 → 1.0=炽红）
fn heatmap_color(weight: f32, alpha: u8) -> Color32 {
    let w = weight.clamp(0.0, 1.0);
    let (r, g, b) = if w < 0.25 {
        let t = w / 0.25;
        (36.0 * (1.0 - t), 92.0 + 132.0 * t, 228.0)
    } else if w < 0.5 {
        let t = (w - 0.25) / 0.25;
        (30.0 * t, 224.0, 228.0 * (1.0 - t) + 84.0 * t)
    } else if w < 0.75 {
        let t = (w - 0.5) / 0.25;
        (30.0 + 220.0 * t, 224.0 - 8.0 * t, 84.0 * (1.0 - t))
    } else {
        let t = (w - 0.75) / 0.25;
        (250.0, 216.0 * (1.0 - t) + 52.0 * t, 24.0 * t)
    };
    Color32::from_rgba_unmultiplied(r as u8, g as u8, b as u8, alpha)
}

// 计算当前选中网格每个顶点在视口中的精确屏幕坐标（完整支持蒙皮权重与 FFD 变形）
pub(super) fn compute_mesh_screen_pts(
    app: &SericApp,
    rect: Rect,
    slot_idx: usize,
) -> Option<Vec<Pos2>> {
    let slot = app.document.skeleton.slots.get(slot_idx)?;
    let bone_world = *app.document.instance.world_transforms.get(slot.bone_index)?;
    let Attachment::Mesh(mesh) = app.document.instance.resolve_attachment(&app.document.skeleton, slot_idx)? else {
        return None;
    };
    let deforms = app.document.instance.mesh_deforms(mesh, slot_idx);
    let positions = seric_core::deform::world_vertices(&mesh.vertices, &mesh.weights, deforms, &app.document.instance.world_transforms, bone_world);
    Some(positions.map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y)).collect())
}

// 网格编辑与权重笔刷统一视口交互分派
pub(super) fn handle_mesh_and_weight_interaction(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) {
    let Some(slot_idx) = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len()) else {
        return;
    };
    match app.mesh.mesh_tool {
        MeshEditTool::MoveVertex => handle_move_vertex(app, rect, response, ui, slot_idx),
        MeshEditTool::PenTrace => super::mesh_pen_ui::handle_pen_trace(app, rect, response, ui, slot_idx),
        MeshEditTool::Subdivide => super::mesh_pen_ui::handle_pen_subdivide(app, rect, response, ui, slot_idx),
        MeshEditTool::LatticeDeform if app.view.mode == EditorMode::Animate => {
            super::mesh_lattice_ui::handle_lattice_deform(app, rect, response, ui, slot_idx)
        }
        MeshEditTool::ControlPoints if app.view.mode == EditorMode::Animate => {
            super::mesh_pins_ui::handle_control_pins(app, rect, response, ui, slot_idx)
        }
        MeshEditTool::LatticeDeform | MeshEditTool::ControlPoints => {
            handle_move_vertex(app, rect, response, ui, slot_idx)
        }
        MeshEditTool::WeightPaint => handle_weight_brush(app, rect, response, ui, slot_idx),
    }
}

// 网格顶点交互：点选/Shift多选、空白框选、拖拽单点/多点并支持软选衰减与精确蒙皮 FFD
fn handle_move_vertex(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    slot_idx: usize,
) {
    let shift = ui.input(|i| i.modifiers.shift);

    if (response.clicked_by(egui::PointerButton::Primary)
        || response.drag_started_by(egui::PointerButton::Primary))
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx)
    {
        if let Some(vi) = nearest_within(&screen_pts, pos, HANDLE_PICK_PX) {
            app.mesh.mesh_box_select_start = None;
            if shift {
                if let Some(pos_i) = app.mesh.mesh_selected_vertices.iter().position(|&x| x == vi) {
                    app.mesh.mesh_selected_vertices.remove(pos_i);
                    app.mesh.selected_mesh_vertex = app.mesh.mesh_selected_vertices.last().copied();
                } else {
                    app.mesh.mesh_selected_vertices.push(vi);
                    app.mesh.selected_mesh_vertex = Some(vi);
                }
            } else {
                if !app.mesh.mesh_selected_vertices.contains(&vi) {
                    app.mesh.mesh_selected_vertices = vec![vi];
                }
                app.mesh.selected_mesh_vertex = Some(vi);
            }
            if response.drag_started_by(egui::PointerButton::Primary) {
                if app.view.mode == EditorMode::Animate {
                    app.ensure_active_animation_for_deform();
                }
                let selected: Vec<usize> = if !app.mesh.mesh_selected_vertices.is_empty() {
                    app.mesh.mesh_selected_vertices.clone()
                } else {
                    vec![vi]
                };
                if let Some((base_local, base_deform)) = app.capture_mesh_deform_baseline(slot_idx) {
                    app.document.history.begin_drag(&app.document.skeleton);
                    app.mesh.drag_base_uv_affine = None;
                    app.mesh.vertex_drag_targets = app.collect_soft_selection_targets(slot_idx, &selected);
                    app.mesh.vertex_drag_base_local = base_local.into();
                    app.mesh.vertex_drag_base_deform = base_deform.into();
                    app.mesh.vertex_drag_start_world =
                        Some(screen_to_world(rect, app.view.pan, app.view.zoom, pos));
                    app.view.viewport_drag_dirty = false;
                }
            }
        } else if response.drag_started_by(egui::PointerButton::Primary) {
            app.mesh.mesh_box_select_start = Some(pos);
            app.mesh.vertex_drag_start_world = None;
        } else if response.clicked_by(egui::PointerButton::Primary) && !shift {
            app.mesh.selected_mesh_vertex = None;
            app.mesh.mesh_selected_vertices.clear();
        }
    }

    if response.dragged_by(egui::PointerButton::Primary)
        && app.mesh.mesh_box_select_start.is_none()
        && let Some(start_w) = app.mesh.vertex_drag_start_world
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
    {
        app.document.playing = false;
        let cur_w = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        let dx = cur_w.x - start_w.x;
        let dy = cur_w.y - start_w.y;
        let deltas: Vec<(usize, CoreVec2)> = app
            .mesh
            .vertex_drag_targets
            .iter()
            .map(|&(vi, w, _)| (vi, CoreVec2::new(dx * w, dy * w)))
            .collect();
        let base_local = app.mesh.vertex_drag_base_local.clone();
        let base_deform = app.mesh.vertex_drag_base_deform.clone();
        app.apply_mesh_world_deltas(slot_idx, &deltas, &base_local, &base_deform);
        app.view.viewport_drag_dirty = true;
    }

    if response.drag_stopped_by(egui::PointerButton::Primary) {
        if let Some(start) = app.mesh.mesh_box_select_start.take()
            && let Some(end) = ui
                .input(|i| i.pointer.hover_pos())
                .or(response.interact_pointer_pos())
            && let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx)
        {
            let sel_rect = Rect::from_two_pos(start, end);
            if sel_rect.width() > BOX_SELECT_MIN_PX || sel_rect.height() > BOX_SELECT_MIN_PX {
                if !shift {
                    app.mesh.mesh_selected_vertices.clear();
                }
                for (vi, &sp) in screen_pts.iter().enumerate() {
                    if sel_rect.contains(sp) && !app.mesh.mesh_selected_vertices.contains(&vi) {
                        app.mesh.mesh_selected_vertices.push(vi);
                    }
                }
                app.mesh.selected_mesh_vertex = app.mesh.mesh_selected_vertices.last().copied();
                app.status_message = format!("已框选 {} 个网格顶点（按 G/R/S 可移动/旋转/拉伸）", app.mesh.mesh_selected_vertices.len());
            }
        } else {
            if app.view.viewport_drag_dirty {
                app.document.skeleton.sync_linked_meshes();
                app.invalidate_mesh_lattice();
                app.refresh_pose();
            }
            app.document.history.end_drag(app.view.viewport_drag_dirty);
            app.view.viewport_drag_dirty = false;
            app.mesh.vertex_drag_start_world = None;
            app.mesh.vertex_drag_targets.clear();
            app.mesh.vertex_drag_base_local = Default::default();
            app.mesh.vertex_drag_base_deform = Default::default();
            app.mesh.drag_base_uv_affine = None;
        }
    }
}

fn handle_weight_brush(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    primary_slot_idx: usize,
) {
    let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
    let shift = ui.input(|i| i.modifiers.shift);

    // Ctrl+左键随时切目标骨，Ctrl+Shift+左键加选/移除多根蒙皮骨骼（保留当前网格选区）
    if ctrl
        && response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(b) = pick_bone(app, rect, pos)
    {
        if shift {
            app.toggle_bone_selection(b);
        } else {
            app.select_weight_bone(b);
        }
        return;
    }

    // 蒙皮内切刀细分：复用钢笔切刀支持单击拆边面与拖线直切，自动插值保留蒙皮权重
    if app.mesh.weight_tool == WeightPaintTool::Knife {
        super::mesh_pen_ui::handle_pen_subdivide(app, rect, response, ui, primary_slot_idx);
        return;
    }

    let target_slots = app.target_mesh_slots();

    // 点选 / 框选顶点调权重（未命中顶点时点骨骼可直接切换蒙皮目标骨）
    if app.mesh.weight_tool == WeightPaintTool::Select {
        handle_weight_select_vertex(app, rect, response, ui, primary_slot_idx, &target_slots);
        return;
    }

    // 点绑硬权重：点击/扫过顶点直接绑定 100% 当前骨硬权重，空白拖框批量硬绑，Shift 解绑，点骨骼切骨
    if app.mesh.weight_tool == WeightPaintTool::HardBind {
        handle_weight_hard_bind(app, rect, response, ui, primary_slot_idx, &target_slots);
        return;
    }

    // 线性渐变刷：拖拽拉出起止箭头，松手一次性写入全部已选网格的平滑渐变权重
    if app.mesh.weight_tool == WeightPaintTool::Gradient {
        if response.drag_started_by(egui::PointerButton::Primary)
            && !ctrl
            && let Some(pos) = response.interact_pointer_pos()
        {
            app.mesh.weight_gradient_drag = Some((pos, pos));
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some((start, _)) = app.mesh.weight_gradient_drag
            && let Some(pos) = ui
                .input(|i| i.pointer.hover_pos())
                .or(response.interact_pointer_pos())
        {
            app.mesh.weight_gradient_drag = Some((start, pos));
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && let Some((start, end)) = app.mesh.weight_gradient_drag.take()
        {
            let paint_bone = app.mesh.weight_paint_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
            let setup_worlds = app.compute_setup_worlds();
            let strength = app.mesh.weight_brush_strength.clamp(0.05, 1.0);
            let before = app.document.skeleton.clone();
            let mut applied_any = false;
            let mirror_x = app.mesh.weight_mirror_x;
            let sym_bone = if mirror_x {
                symmetric_bone_for(app, paint_bone, Some(&setup_worlds))
            } else {
                paint_bone
            };
            let mirror_slots = slots_with_mirror_partners(app, &target_slots);
            let mstart = mirror_screen_pos(app, rect, start);
            let mend = mirror_screen_pos(app, rect, end);
            for &slot_idx in &target_slots {
                let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx) else {
                    continue;
                };
                let pts: Vec<CoreVec2> = screen_pts.iter().map(|p| CoreVec2::new(p.x, p.y)).collect();
                let slot_bone = app.document.skeleton.slots[slot_idx].bone_index;
                if app.document.edit_mesh_weights(slot_idx, |mesh| apply_weight_gradient(
                        mesh,
                        &pts,
                        CoreVec2::new(start.x, start.y),
                        CoreVec2::new(end.x, end.y),
                        paint_bone,
                        strength,
                        slot_bone,
                        &setup_worlds,
                    )).unwrap_or(false) {
                    applied_any = true;
                }
            }
            if mirror_x {
                for &slot_idx in &mirror_slots {
                    // 同网格且刷中轴骨时不重复覆盖已写渐变；独立对称网格或左右骨均同步写镜像渐变
                    if sym_bone == paint_bone && target_slots.contains(&slot_idx) {
                        continue;
                    }
                    let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx) else {
                        continue;
                    };
                    let pts: Vec<CoreVec2> = screen_pts.iter().map(|p| CoreVec2::new(p.x, p.y)).collect();
                    let slot_bone = app.document.skeleton.slots[slot_idx].bone_index;
                    if app.document.edit_mesh_weights(slot_idx, |mesh| apply_weight_gradient(
                            mesh,
                            &pts,
                            CoreVec2::new(mstart.x, mstart.y),
                            CoreVec2::new(mend.x, mend.y),
                            sym_bone,
                            strength,
                            slot_bone,
                            &setup_worlds,
                        )).unwrap_or(false) {
                        applied_any = true;
                    }
                }
            }
            if applied_any {
                app.document.skeleton.sync_linked_meshes();
                app.document.history.record(before);
                app.refresh_pose();
                app.status_message = if mirror_x {
                    format!("已沿对称渐变方向同步写入 {} 个网格的镜像权重", mirror_slots.len())
                } else {
                    format!("已沿渐变方向同步写入 {} 个网格的平滑权重", target_slots.len())
                };
            }
        }
        return;
    }

    if response.drag_started_by(egui::PointerButton::Primary) && !ctrl {
        app.document.history.begin_drag(&app.document.skeleton);
        app.mesh.stroke_worlds = Some(std::sync::Arc::new(app.compute_setup_worlds()));
        app.view.viewport_drag_dirty = false;
    }

    let paint_click = response.clicked_by(egui::PointerButton::Primary) && !ctrl;
    let paint_drag = response.dragged_by(egui::PointerButton::Primary) && !ctrl;

    if (paint_click || paint_drag)
        && let Some(pos) = ui
            .input(|i| i.pointer.hover_pos())
            .or(response.interact_pointer_pos())
    {
        let radius = app.mesh.weight_brush_radius;
        let falloff_mode = app.mesh.weight_brush_falloff;
        let paint_bone = app.mesh.weight_paint_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
        let setup_worlds = app.mesh.stroke_worlds.clone().unwrap_or_else(|| std::sync::Arc::new(app.compute_setup_worlds()));
        let step_scale = if paint_drag { 0.28 } else { 0.75 };
        let strength = app.mesh.weight_brush_strength.clamp(0.05, 1.0);
        let target_val = app.mesh.weight_target_value.clamp(0.0, 1.0);
        let tool = app.mesh.weight_tool;

        // 预先收集每个选中网格的受笔刷影响顶点列表，支持跨多网格一次刷完
        let mut slot_hits: Vec<(usize, Vec<(usize, f32)>)> = Vec::new();
        let mut closest_v: Option<(usize, f32)> = None;
        for &slot_idx in &target_slots {
            let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx) else {
                continue;
            };
            let mut hits = Vec::new();
            for (vi, &sp) in screen_pts.iter().enumerate() {
                let d = sp.distance(pos);
                if d <= radius {
                    let f = falloff_mode.eval(d / radius).max(0.06);
                    hits.push((vi, f));
                }
                if slot_idx == primary_slot_idx && d <= 14.0 && closest_v.is_none_or(|(_, bd)| d < bd) {
                    closest_v = Some((vi, d));
                }
            }
            if !hits.is_empty() {
                slot_hits.push((slot_idx, hits));
            }
        }
        if let Some((vi, _)) = closest_v {
            app.mesh.selected_mesh_vertex = Some(vi);
        }

        let mirror_x = app.mesh.weight_mirror_x;
        let sym_bone = if mirror_x {
            symmetric_bone_for(app, paint_bone, Some(&setup_worlds))
        } else {
            paint_bone
        };
        let mut mirror_slot_hits: Vec<(usize, Vec<(usize, f32)>)> = Vec::new();
        if mirror_x {
            let mpos = mirror_screen_pos(app, rect, pos);
            let mirror_slots = slots_with_mirror_partners(app, &target_slots);
            for &slot_idx in &mirror_slots {
                let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx) else {
                    continue;
                };
                let primary_set = if sym_bone == paint_bone {
                    slot_hits.iter().find(|(s, _)| *s == slot_idx).map(|(_, h)| h.as_slice())
                } else {
                    None
                };
                let mut hits = Vec::new();
                for (vi, &sp) in screen_pts.iter().enumerate() {
                    if primary_set.is_some_and(|list| list.binary_search_by_key(&vi, |&(index, _)| index).is_ok()) {
                        continue;
                    }
                    let d = sp.distance(mpos);
                    if d <= radius {
                        let f = falloff_mode.eval(d / radius).max(0.06);
                        hits.push((vi, f));
                    }
                }
                if !hits.is_empty() {
                    mirror_slot_hits.push((slot_idx, hits));
                }
            }
        }

        if !slot_hits.is_empty() || !mirror_slot_hits.is_empty() {
            if paint_click {
                app.push_history_snapshot();
            }
            for (slot_idx, hits) in slot_hits {
                let slot_bone = app.document.skeleton.slots[slot_idx].bone_index;
                app.document.edit_mesh_weights(slot_idx, |mesh| {
                    apply_weight_brush_to_slot(
                        mesh,
                        slot_bone,
                        paint_bone,
                        tool,
                        falloff_mode,
                        strength,
                        step_scale,
                        target_val,
                        paint_drag,
                        &hits,
                        &setup_worlds,
                    );
                });
            }
            for (slot_idx, hits) in mirror_slot_hits {
                let slot_bone = app.document.skeleton.slots[slot_idx].bone_index;
                app.document.edit_mesh_weights(slot_idx, |mesh| {
                    apply_weight_brush_to_slot(
                        mesh,
                        slot_bone,
                        sym_bone,
                        tool,
                        falloff_mode,
                        strength,
                        step_scale,
                        target_val,
                        paint_drag,
                        &hits,
                        &setup_worlds,
                    );
                });
            }
            app.document.skeleton.sync_linked_meshes();
            app.view.viewport_drag_dirty |= paint_drag;
            app.refresh_pose();
        }
    }

    if response.drag_stopped_by(egui::PointerButton::Primary) {
        app.document.history.end_drag(app.view.viewport_drag_dirty);
        app.mesh.stroke_worlds = None;
        app.view.viewport_drag_dirty = false;
    }
}

// 蒙皮点选/框选顶点权重：点顶点选中并显示精确权重，Shift 多选，空白拖框多选，点骨骼快切目标骨
fn handle_weight_select_vertex(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    primary_slot_idx: usize,
    target_slots: &[usize],
) {
    let shift = ui.input(|i| i.modifiers.shift);

    if response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        if let Some((hit_slot, vi)) =
            pick_mesh_vertex_in_slots(app, rect, pos, primary_slot_idx, target_slots, HANDLE_PICK_PX)
        {
            app.mesh.mesh_box_select_start = None;
            if app.selection.selected_slot != Some(hit_slot) {
                app.selection.selected_slot = Some(hit_slot);
                app.mesh.mesh_selected_vertices.clear();
            }
            if shift {
                if let Some(pos_i) = app.mesh.mesh_selected_vertices.iter().position(|&x| x == vi) {
                    app.mesh.mesh_selected_vertices.remove(pos_i);
                    app.mesh.selected_mesh_vertex = app.mesh.mesh_selected_vertices.last().copied();
                } else {
                    app.mesh.mesh_selected_vertices.push(vi);
                    app.mesh.selected_mesh_vertex = Some(vi);
                }
            } else {
                app.mesh.mesh_selected_vertices = vec![vi];
                app.mesh.selected_mesh_vertex = Some(vi);
            }
            let count = app.mesh.mesh_selected_vertices.len();
            app.status_message = if count <= 1 {
                format!("已选蒙皮顶点 #{vi}（可在下方或右侧精准调整权重）")
            } else {
                format!("已多选 {count} 个蒙皮顶点（可在下方批量设定或平滑权重）")
            };
        } else if let Some(b) = pick_bone(app, rect, pos) {
            if shift {
                app.toggle_bone_selection(b);
            } else {
                app.select_weight_bone(b);
            }
        } else if !shift {
            app.mesh.selected_mesh_vertex = None;
            app.mesh.mesh_selected_vertices.clear();
        }
        return;
    }

    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        app.mesh.mesh_box_select_start = Some(pos);
    }

    if response.drag_stopped_by(egui::PointerButton::Primary)
        && let Some(start) = app.mesh.mesh_box_select_start.take()
        && let Some(end) = ui
            .input(|i| i.pointer.hover_pos())
            .or(response.interact_pointer_pos())
        && let Some(screen_pts) = compute_mesh_screen_pts(app, rect, primary_slot_idx)
    {
        let sel_rect = Rect::from_two_pos(start, end);
        if sel_rect.width() > BOX_SELECT_MIN_PX || sel_rect.height() > BOX_SELECT_MIN_PX {
            if !shift {
                app.mesh.mesh_selected_vertices.clear();
            }
            for (vi, &sp) in screen_pts.iter().enumerate() {
                if sel_rect.contains(sp) && !app.mesh.mesh_selected_vertices.contains(&vi) {
                    app.mesh.mesh_selected_vertices.push(vi);
                }
            }
            app.mesh.selected_mesh_vertex = app.mesh.mesh_selected_vertices.last().copied();
            app.status_message = format!(
                "已框选 {} 个蒙皮顶点（可在下方批量调整权重）",
                app.mesh.mesh_selected_vertices.len()
            );
        }
    }
}

// 检查权重选点/点绑模式下光标是否正悬停在某个网格顶点上（供视口抑制底层骨骼误高亮）
pub(super) fn has_hovered_weight_vertex(app: &SericApp, rect: Rect, pos: Pos2) -> bool {
    let Some(primary) = app.selection.selected_slot else {
        return false;
    };
    let targets = app.target_mesh_slots();
    pick_mesh_vertex_in_slots(app, rect, pos, primary, &targets, HANDLE_PICK_PX).is_some()
}

// 查找距离屏幕光标最近的网格顶点（优先主编辑网格，其次同批选中的其他网格）
fn pick_mesh_vertex_in_slots(
    app: &SericApp,
    rect: Rect,
    pos: Pos2,
    primary_slot_idx: usize,
    target_slots: &[usize],
    max_dist: f32,
) -> Option<(usize, usize)> {
    let mut ordered = Vec::with_capacity(target_slots.len());
    if target_slots.contains(&primary_slot_idx) {
        ordered.push(primary_slot_idx);
    }
    for &si in target_slots {
        if si != primary_slot_idx {
            ordered.push(si);
        }
    }
    let mut best: Option<(usize, usize, f32)> = None;
    for si in ordered {
        let Some(screen_pts) = compute_mesh_screen_pts(app, rect, si) else {
            continue;
        };
        for (vi, &sp) in screen_pts.iter().enumerate() {
            let d = sp.distance(pos);
            if d < max_dist && best.is_none_or(|(_, _, bd)| d < bd) {
                best = Some((si, vi, d));
            }
        }
        if best.is_some() && si == primary_slot_idx {
            break;
        }
    }
    best.map(|(si, vi, _)| (si, vi))
}

// 点绑硬权重交互：点/扫顶点直接绑定 100% 当前骨硬权重，空白拖框批量硬绑，Shift 解绑，点骨骼切骨
fn handle_weight_hard_bind(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    primary_slot_idx: usize,
    target_slots: &[usize],
) {
    let shift = ui.input(|i| i.modifiers.shift);
    let paint_bone = app.mesh.weight_paint_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
    let target_w = if shift { 0.0 } else { 1.0 };
    let bone_name = app
        .document
        .skeleton
        .bones
        .get(paint_bone)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "-".to_string());

    if response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        if let Some((hit_slot, vi)) = pick_mesh_vertex_in_slots(app, rect, pos, primary_slot_idx, target_slots, HANDLE_PICK_PX) {
            app.mesh.mesh_box_select_start = None;
            app.selection.selected_slot = Some(hit_slot);
            app.mesh.selected_mesh_vertex = Some(vi);
            app.mesh.mesh_selected_vertices = vec![vi];
            app.set_vertices_bone_weight(hit_slot, &[vi], paint_bone, target_w, true);
            apply_mirrored_hard_bind_at(app, rect, pos, primary_slot_idx, target_slots, hit_slot, vi, paint_bone, target_w);
            app.status_message = if shift {
                format!("已解绑顶点 #{vi} 的骨骼 '{bone_name}' 权重")
            } else {
                format!("已将顶点 #{vi} 硬绑定 100% → '{bone_name}'")
            };
        } else if !shift && let Some(b) = pick_bone(app, rect, pos) {
            app.select_weight_bone(b);
        }
        return;
    }

    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        if let Some((hit_slot, vi)) = pick_mesh_vertex_in_slots(app, rect, pos, primary_slot_idx, target_slots, HANDLE_PICK_PX) {
            app.mesh.mesh_box_select_start = None;
            app.document.history.begin_drag(&app.document.skeleton);
            app.view.viewport_drag_dirty = true;
            app.selection.selected_slot = Some(hit_slot);
            app.mesh.selected_mesh_vertex = Some(vi);
            app.mesh.mesh_selected_vertices = vec![vi];
            app.set_vertices_bone_weight(hit_slot, &[vi], paint_bone, target_w, false);
            apply_mirrored_hard_bind_at(app, rect, pos, primary_slot_idx, target_slots, hit_slot, vi, paint_bone, target_w);
        } else {
            app.mesh.mesh_box_select_start = Some(pos);
        }
        return;
    }

    if response.dragged_by(egui::PointerButton::Primary)
        && app.mesh.mesh_box_select_start.is_none()
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
        && let Some((hit_slot, vi)) = pick_mesh_vertex_in_slots(app, rect, pos, primary_slot_idx, target_slots, HANDLE_PICK_PX)
    {
        let cur_w = match app.document.attachment(hit_slot) {
            Some(Attachment::Mesh(m)) => {
                vertex_bone_weight(m, vi, app.document.skeleton.slots[hit_slot].bone_index, paint_bone)
            }
            _ => target_w,
        };
        if (cur_w - target_w).abs() > 1e-3 {
            app.selection.selected_slot = Some(hit_slot);
            app.mesh.selected_mesh_vertex = Some(vi);
            if !app.mesh.mesh_selected_vertices.contains(&vi) {
                app.mesh.mesh_selected_vertices.push(vi);
            }
            app.set_vertices_bone_weight(hit_slot, &[vi], paint_bone, target_w, false);
            apply_mirrored_hard_bind_at(app, rect, pos, primary_slot_idx, target_slots, hit_slot, vi, paint_bone, target_w);
            app.view.viewport_drag_dirty = true;
        }
    }

    if response.drag_stopped_by(egui::PointerButton::Primary) {
        if let Some(start) = app.mesh.mesh_box_select_start.take()
            && let Some(end) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
        {
            let sel_rect = Rect::from_two_pos(start, end);
            if sel_rect.width() > BOX_SELECT_MIN_PX || sel_rect.height() > BOX_SELECT_MIN_PX {
                let mut hits_by_slot: Vec<(usize, Vec<usize>)> = Vec::new();
                let mut total = 0usize;
                for &si in target_slots {
                    let Some(screen_pts) = compute_mesh_screen_pts(app, rect, si) else {
                        continue;
                    };
                    let verts: Vec<usize> = screen_pts
                        .iter()
                        .enumerate()
                        .filter_map(|(vi, &sp)| sel_rect.contains(sp).then_some(vi))
                        .collect();
                    if !verts.is_empty() {
                        total += verts.len();
                        hits_by_slot.push((si, verts));
                    }
                }
                if total > 0 || app.mesh.weight_mirror_x {
                    let mut mirror_hits_by_slot: Vec<(usize, Vec<usize>)> = Vec::new();
                    let mut mirror_total = 0usize;
                    let sym_bone = if app.mesh.weight_mirror_x {
                        let sb = resolve_symmetric_bone(app, paint_bone);
                        let mrect = Rect::from_two_pos(
                            mirror_screen_pos(app, rect, start),
                            mirror_screen_pos(app, rect, end),
                        );
                        let mirror_slots = slots_with_mirror_partners(app, target_slots);
                        for &si in &mirror_slots {
                            let Some(screen_pts) = compute_mesh_screen_pts(app, rect, si) else {
                                continue;
                            };
                            let primary_verts = if sb == paint_bone {
                                hits_by_slot.iter().find(|(s, _)| *s == si).map(|(_, v)| v.as_slice())
                            } else {
                                None
                            };
                            let verts: Vec<usize> = screen_pts
                                .iter()
                                .enumerate()
                                .filter_map(|(vi, &sp)| {
                                    if primary_verts.is_some_and(|pv| pv.contains(&vi)) {
                                        return None;
                                    }
                                    mrect.contains(sp).then_some(vi)
                                })
                                .collect();
                            if !verts.is_empty() {
                                mirror_total += verts.len();
                                mirror_hits_by_slot.push((si, verts));
                            }
                        }
                        sb
                    } else {
                        paint_bone
                    };
                    let combined = total + mirror_total;
                    if combined > 0 {
                        app.push_history_snapshot();
                        for (si, verts) in &hits_by_slot {
                            app.set_vertices_bone_weight(*si, verts, paint_bone, target_w, false);
                        }
                        for (si, verts) in &mirror_hits_by_slot {
                            app.set_vertices_bone_weight(*si, verts, sym_bone, target_w, false);
                        }
                        if let Some((first_slot, first_verts)) =
                            hits_by_slot.first().or_else(|| mirror_hits_by_slot.first())
                        {
                            app.selection.selected_slot = Some(*first_slot);
                            app.mesh.mesh_selected_vertices = first_verts.clone();
                            app.mesh.selected_mesh_vertex = first_verts.last().copied();
                        }
                        app.status_message = if shift {
                            format!("已批量解绑框内 {combined} 个顶点的骨骼 '{bone_name}' 权重")
                        } else {
                            format!("已将框内 {combined} 个顶点硬绑定 100% → '{bone_name}'")
                        };
                    }
                }
            }
        } else {
            app.document.history.end_drag(app.view.viewport_drag_dirty);
            app.view.viewport_drag_dirty = false;
            app.status_message = if shift {
                format!("已扫过解绑骨骼 '{bone_name}' 权重")
            } else {
                format!("已硬绑定 100% → '{bone_name}'")
            };
        }
    }
}

// 绘制网格线框、多顶点框选、细分预览、多网格权重热力图、笔刷圆环与渐变箭头
pub(super) fn draw_mesh_and_weight_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hover_pos: Option<Pos2>,
) {
    let paint_bone = app.mesh.weight_paint_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
    let mesh_slots = if app.mesh.mesh_tool == MeshEditTool::WeightPaint {
        app.target_mesh_slots()
    } else {
        app.selection
            .selected_slot
            .filter(|&i| matches!(app.document.attachment(i), Some(Attachment::Mesh(_))))
            .into_iter()
            .collect()
    };
    if mesh_slots.is_empty() {
        // 选中的插槽还是未细分矩形图时，绘制 1×1 线框（含对角边与 4 个角点）；若为钢笔描边工具则直接绘制钢笔轮廓
        if let Some(si) = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len())
            && matches!(app.document.attachment(si), Some(Attachment::Region(_)))
            && let Some(geom) = compute_slot_screen_geom(app, rect, si)
        {
            let col = if app.mesh.mesh_tool == MeshEditTool::WeightPaint {
                Color32::from_rgb(232, 108, 162)
            } else {
                Color32::from_rgb(76, 224, 198)
            };
            let st = Stroke::new(1.5_f32, col);
            if let Some(q) = geom.quad {
                painter.add(egui::Shape::closed_line(q.to_vec(), st));
                if app.mesh.mesh_tool != MeshEditTool::PenTrace {
                    painter.line_segment(
                        [q[0], q[2]],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 120)),
                    );
                    for &corner in &q {
                        painter.circle_filled(corner, 4.2, Color32::from_rgb(255, 224, 92));
                        painter.circle_stroke(corner, 4.2, Stroke::new(1.1_f32, Color32::from_rgb(18, 22, 28)));
                    }
                }
            } else {
                painter.rect_stroke(geom.aabb, 2.0, st, egui::StrokeKind::Outside);
            }
            if app.mesh.mesh_tool == MeshEditTool::PenTrace {
                super::mesh_pen_ui::draw_pen_trace_overlay(painter, rect, app, si, hover_pos);
            } else if app.mesh.mesh_tool == MeshEditTool::ControlPoints {
                super::mesh_pins_ui::draw_control_pins_overlay(painter, rect, app, si, hover_pos);
            } else if app.mesh.mesh_tool == MeshEditTool::Subdivide && !app.mesh.pen_cut_points.is_empty() {
                super::mesh_pen_ui::draw_pen_cut_overlay(painter, rect, app, si, hover_pos);
            } else {
                let c = geom.aabb.center();
                let hint = app.config.language.text(
                    "未细分 1×1 · 可用左侧 P 钢笔描边构网 / K 直接切分 / 下方重建网格",
                    "Unsubdivided 1×1 · Use P Pen Trace, K Pen Knife, or Rebuild below",
                );
                let g = painter.layout_no_wrap(hint.to_string(), egui::FontId::proportional(11.0), Color32::WHITE);
                let badge = Rect::from_center_size(c, Vec2::new(g.size().x + 14.0, 22.0));
                painter.rect_filled(badge, CornerRadius::same(4), Color32::from_rgba_unmultiplied(20, 24, 32, 228));
                painter.rect_stroke(badge, CornerRadius::same(4), Stroke::new(1.1_f32, col), egui::StrokeKind::Inside);
                painter.galley(Pos2::new(badge.left() + 7.0, badge.center().y - g.size().y * 0.5), g, Color32::WHITE);
            }
        }
        return;
    }

    let is_knife = app.mesh.mesh_tool == MeshEditTool::Subdivide
        || (app.mesh.mesh_tool == MeshEditTool::WeightPaint && app.mesh.weight_tool == WeightPaintTool::Knife);
    let is_weight_select = app.mesh.mesh_tool == MeshEditTool::WeightPaint
        && app.mesh.weight_tool == WeightPaintTool::Select;
    let is_weight_hard_bind = app.mesh.mesh_tool == MeshEditTool::WeightPaint
        && app.mesh.weight_tool == WeightPaintTool::HardBind;

    for &slot_idx in &mesh_slots {
        let Some(Attachment::Mesh(mesh)) = app.document.instance.resolve_attachment(&app.document.skeleton, slot_idx) else {
            continue;
        };
        let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx) else {
            continue;
        };
        let slot_bone = app.document.skeleton.slots[slot_idx].bone_index;
        let is_primary_slot = app.selection.selected_slot == Some(slot_idx);

        // 1. 权重模式热力图（同时渲染所有已选中的网格）
        if app.mesh.mesh_tool == MeshEditTool::WeightPaint {
            let mut heat_mesh = egui::Mesh::default();
            for (vi, &sp) in screen_pts.iter().enumerate() {
                let w = vertex_bone_weight(mesh, vi, slot_bone, paint_bone);
                let col = if w > 0.01 {
                    heatmap_color(w, 128)
                } else {
                    Color32::from_rgba_unmultiplied(28, 52, 118, 48)
                };
                heat_mesh.vertices.push(egui::epaint::Vertex {
                    pos: sp,
                    uv: egui::epaint::WHITE_UV,
                    color: col,
                });
            }
            let vlen = screen_pts.len() as u32;
            for tri in mesh.indices.chunks_exact(3) {
                if tri[0] < vlen && tri[1] < vlen && tri[2] < vlen {
                    heat_mesh.indices.extend_from_slice(tri);
                }
            }
            painter.add(egui::Shape::mesh(heat_mesh));
        }

        // 2. 三角网线框（编辑与权重模式下自动显示，支持 Shift+M 或右上角眼睛按钮切换）
        if app.mesh.show_mesh_wireframe {
            let (wire_col, wire_w) = match app.mesh.mesh_tool {
                MeshEditTool::WeightPaint if is_knife => {
                    (Color32::from_rgba_unmultiplied(88, 238, 206, 190), 1.15_f32)
                }
                MeshEditTool::WeightPaint if is_primary_slot => {
                    (Color32::from_rgba_unmultiplied(245, 252, 255, 165), 1.1_f32)
                }
                MeshEditTool::WeightPaint => {
                    (Color32::from_rgba_unmultiplied(150, 226, 242, 110), 1.0_f32)
                }
                MeshEditTool::Subdivide => (Color32::from_rgba_unmultiplied(76, 232, 198, 175), 1.1_f32),
                MeshEditTool::PenTrace => (Color32::from_rgba_unmultiplied(92, 180, 210, 95), 0.9_f32),
                MeshEditTool::LatticeDeform => (Color32::from_rgba_unmultiplied(92, 224, 210, 120), 0.95_f32),
                MeshEditTool::ControlPoints => (Color32::from_rgba_unmultiplied(92, 224, 210, 115), 0.95_f32),
                MeshEditTool::MoveVertex => (Color32::from_rgba_unmultiplied(92, 224, 210, 165), 1.0_f32),
            };
            draw_deduped_wireframe(painter, &screen_pts, &mesh.indices, wire_w, wire_col);
        }

        // 3. 切刀细分悬停预览（有活跃折线切刀时绘制折线与交点预览）
        if is_primary_slot
            && is_knife
            && app.mesh.pen_cut_points.is_empty()
            && let Some(cursor) = hover_pos.filter(|p| rect.contains(*p))
        {
            if let Some((va, vb, t)) = find_nearest_mesh_edge(&screen_pts, &mesh.indices, cursor, 10.5) {
                let pa = screen_pts[va as usize];
                let pb = screen_pts[vb as usize];
                let mid = pa + (pb - pa) * t;
                painter.line_segment([pa, pb], Stroke::new(2.4_f32, Color32::from_rgb(255, 214, 86)));
                painter.circle_filled(mid, 5.0, Color32::from_rgb(255, 214, 86));
            } else if let Some((ti, bary)) = find_hit_triangle(&screen_pts, &mesh.indices, cursor) {
                let base = ti * 3;
                let (p0, p1, p2) = (
                    screen_pts[mesh.indices[base] as usize],
                    screen_pts[mesh.indices[base + 1] as usize],
                    screen_pts[mesh.indices[base + 2] as usize],
                );
                let c = Pos2::new(
                    p0.x * bary[0] + p1.x * bary[1] + p2.x * bary[2],
                    p0.y * bary[0] + p1.y * bary[1] + p2.y * bary[2],
                );
                let st = Stroke::new(1.3_f32, Color32::from_rgb(255, 214, 86));
                painter.line_segment([p0, c], st);
                painter.line_segment([p1, c], st);
                painter.line_segment([p2, c], st);
                painter.circle_filled(c, 4.5, Color32::from_rgb(255, 214, 86));
            }
        }

        // 4. 顶点圆点绘制（区分主选中、多选框选中、悬停点与普通点；钢笔描边、晶格与控制点模式下隐藏顶点圆点减少干扰）
        if app.mesh.show_mesh_wireframe
            && !matches!(
                app.mesh.mesh_tool,
                MeshEditTool::PenTrace | MeshEditTool::LatticeDeform | MeshEditTool::ControlPoints
            )
        {
            let hovered_vi = if is_primary_slot && (is_weight_select || is_weight_hard_bind) {
                hover_pos.and_then(|cursor| nearest_within(&screen_pts, cursor, HANDLE_PICK_PX))
            } else {
                None
            };
            let mut primary_tag: Option<(Pos2, usize)> = None;
            let mut hard_bind_hover_tag: Option<(Pos2, usize)> = None;
            let dense_mesh = screen_pts.len() > 240;
            let mut dot_mesh = egui::Mesh::default();
            for (vi, &sp) in screen_pts.iter().enumerate() {
                let is_primary = is_primary_slot && app.mesh.selected_mesh_vertex == Some(vi);
                let is_multi = is_primary_slot && app.mesh.mesh_selected_vertices.contains(&vi);
                let is_hovered = hovered_vi == Some(vi);
                if dense_mesh && !is_primary && !is_multi && !is_hovered {
                    let (r, fill) = if app.mesh.mesh_tool == MeshEditTool::WeightPaint {
                        let w = vertex_bone_weight(mesh, vi, slot_bone, paint_bone);
                        (2.8_f32, heatmap_color(w, 230))
                    } else {
                        (2.5_f32, Color32::from_rgb(112, 216, 252))
                    };
                    push_diamond_quad(&mut dot_mesh, sp, r, fill);
                    continue;
                }
                if app.mesh.mesh_tool == MeshEditTool::WeightPaint {
                    let w = vertex_bone_weight(mesh, vi, slot_bone, paint_bone);
                    let fill = heatmap_color(w, 245);
                    let r = if is_weight_hard_bind && hovered_vi == Some(vi) {
                        6.2
                    } else if is_primary {
                        6.0
                    } else if is_multi {
                        5.0
                    } else if hovered_vi == Some(vi) {
                        5.2
                    } else {
                        3.6
                    };
                    painter.circle_filled(sp, r, fill);
                    let (st_w, st_col) = if is_weight_hard_bind && hovered_vi == Some(vi) {
                        (2.2_f32, Color32::from_rgb(255, 168, 56))
                    } else if is_primary {
                        (2.0_f32, Color32::from_rgb(255, 224, 92))
                    } else if is_multi {
                        (1.6_f32, Color32::from_rgb(82, 236, 214))
                    } else if hovered_vi == Some(vi) {
                        (1.6_f32, Color32::WHITE)
                    } else {
                        (1.0_f32, Color32::from_rgb(18, 22, 28))
                    };
                    painter.circle_stroke(sp, r, Stroke::new(st_w, st_col));
                    if is_weight_hard_bind && hovered_vi == Some(vi) {
                        painter.circle_stroke(sp, r + 3.5, Stroke::new(1.3_f32, Color32::from_rgb(255, 198, 92)));
                        hard_bind_hover_tag = Some((sp, vi));
                    }
                    if is_primary && is_weight_select {
                        primary_tag = Some((sp, vi));
                    }
                } else {
                    let r = if is_primary { 5.5 } else if is_multi { 4.6 } else { 3.4 };
                    let fill = if is_primary {
                        Color32::from_rgb(255, 220, 96)
                    } else if is_multi {
                        Color32::from_rgb(76, 232, 198)
                    } else {
                        Color32::from_rgb(112, 216, 252)
                    };
                    painter.circle_filled(sp, r, fill);
                    painter.circle_stroke(sp, r, Stroke::new(1.1_f32, Color32::from_rgb(16, 22, 28)));
                }
            }
            if !dot_mesh.vertices.is_empty() {
                painter.add(egui::Shape::mesh(dot_mesh));
            }
            // 点绑硬权重模式在悬停顶点旁实时提示即将绑定的目标骨骼
            if let Some((sp, vi)) = hard_bind_hover_tag {
                let bname = app
                    .document
                    .skeleton
                    .bones
                    .get(paint_bone)
                    .map(|b| b.name.as_str())
                    .unwrap_or("-");
                draw_tag_pill(
                    painter,
                    rect,
                    sp,
                    format!("#{vi} → 硬绑 100% {bname}"),
                    Color32::from_rgb(255, 168, 56),
                );
            } else if let Some((sp, vi)) = primary_tag {
                // 点选顶点模式在主选中顶点旁直接展示该点的骨骼权重摘要
                draw_tag_pill(
                    painter,
                    rect,
                    sp,
                    format_vertex_weight_summary(app, mesh, vi, slot_bone),
                    Color32::from_rgb(255, 224, 92),
                );
            }
        }

        // 4.2 软选衰减范围圆环提示（围绕所有已选中顶点绘制真实衰减半径）
        if is_primary_slot
            && app.mesh.mesh_tool == MeshEditTool::MoveVertex
            && app.mesh.soft_select
        {
            let r = app.mesh.soft_select_radius;
            for &vi in &app.mesh.mesh_selected_vertices {
                if let Some(&c) = screen_pts.get(vi) {
                    painter.circle_stroke(
                        c,
                        r,
                        Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(110, 212, 255, 190)),
                    );
                    painter.circle_stroke(
                        c,
                        r * 0.45,
                        Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(110, 212, 255, 95)),
                    );
                }
            }
        }
    }

    // 4.3 钢笔描边、钢笔折线切分与控制点晶格叠加层
    if let Some(primary_si) = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len()) {
        match app.mesh.mesh_tool {
            MeshEditTool::PenTrace => {
                super::mesh_pen_ui::draw_pen_trace_overlay(painter, rect, app, primary_si, hover_pos);
            }
            MeshEditTool::Subdivide => {
                super::mesh_pen_ui::draw_pen_cut_overlay(painter, rect, app, primary_si, hover_pos);
            }
            MeshEditTool::LatticeDeform if app.view.mode == EditorMode::Animate => {
                super::mesh_lattice_ui::draw_lattice_overlay(painter, rect, app, primary_si, hover_pos);
            }
            MeshEditTool::ControlPoints if app.view.mode == EditorMode::Animate => {
                super::mesh_pins_ui::draw_control_pins_overlay(painter, rect, app, primary_si, hover_pos);
            }
            MeshEditTool::WeightPaint if app.mesh.weight_tool == WeightPaintTool::Knife => {
                super::mesh_pen_ui::draw_pen_cut_overlay(painter, rect, app, primary_si, hover_pos);
            }
            _ => {}
        }
    }

    // 4.5 网格多顶点框选矩形（点绑硬权重用暖橙色，选点/调点用青绿色）
    if let Some(start) = app.mesh.mesh_box_select_start
        && let Some(cur) = hover_pos
    {
        let (fill_c, stroke_c) = if is_weight_hard_bind {
            (Color32::from_rgba_unmultiplied(255, 152, 52, 46), Color32::from_rgb(255, 168, 56))
        } else {
            (Color32::from_rgba_unmultiplied(64, 216, 192, 42), Color32::from_rgb(76, 232, 198))
        };
        draw_select_box(painter, Rect::from_two_pos(start, cur), fill_c, stroke_c);
        if is_weight_hard_bind && app.mesh.weight_mirror_x {
            let mrect = Rect::from_two_pos(
                mirror_screen_pos(app, rect, start),
                mirror_screen_pos(app, rect, cur),
            );
            draw_select_box(
                painter,
                mrect,
                Color32::from_rgba_unmultiplied(64, 212, 232, 34),
                Color32::from_rgb(64, 212, 232),
            );
        }
    }

    // 5. 权重模式多骨组标记、主目标骨标牌、笔刷圆环与渐变刷预览线
    if app.mesh.mesh_tool == MeshEditTool::WeightPaint {
        let multi_mode = app.selection.selected_bones.len() >= 2;
        if multi_mode {
            for &bi in &app.selection.selected_bones {
                if bi == paint_bone {
                    continue;
                }
                if let Some(&bw) = app.document.instance.world_transforms.get(bi) {
                    let bp = world_to_screen(rect, app.view.pan, app.view.zoom, bw.tx, bw.ty);
                    let bcol = bone_weight_color(bi);
                    painter.circle_stroke(bp, 6.5, Stroke::new(1.6_f32, bcol));
                    if let Some(b) = app.document.skeleton.bones.get(bi) {
                        let g = painter.layout_no_wrap(b.name.clone(), egui::FontId::proportional(10.0), Color32::WHITE);
                        let tr = Rect::from_min_size(
                            Pos2::new(bp.x + 10.0, bp.y - 9.0),
                            Vec2::new(g.size().x + 8.0, 16.0),
                        );
                        painter.rect_filled(tr, CornerRadius::same(3), Color32::from_rgba_unmultiplied(20, 24, 32, 210));
                        painter.rect_stroke(tr, CornerRadius::same(3), Stroke::new(1.0_f32, bcol), egui::StrokeKind::Inside);
                        painter.galley(Pos2::new(tr.left() + 4.0, tr.center().y - g.size().y * 0.5), g, Color32::WHITE);
                    }
                }
            }
        }
        if let Some(&bw) = app.document.instance.world_transforms.get(paint_bone) {
            let bp = world_to_screen(rect, app.view.pan, app.view.zoom, bw.tx, bw.ty);
            let bcol = bone_weight_color(paint_bone);
            painter.circle_stroke(bp, 8.5, Stroke::new(2.0_f32, bcol));
            if let Some(b) = app.document.skeleton.bones.get(paint_bone) {
                let tag = if multi_mode {
                    format!("主骨: {}", b.name)
                } else {
                    format!("刷骨: {}", b.name)
                };
                let g = painter.layout_no_wrap(tag, egui::FontId::proportional(11.0), Color32::WHITE);
                let tr = Rect::from_min_size(
                    Pos2::new(bp.x + 12.0, bp.y - 10.0),
                    Vec2::new(g.size().x + 10.0, 18.0),
                );
                painter.rect_filled(tr, CornerRadius::same(3), Color32::from_rgba_unmultiplied(20, 24, 32, 226));
                painter.rect_stroke(tr, CornerRadius::same(3), Stroke::new(1.1_f32, bcol), egui::StrokeKind::Inside);
                painter.galley(Pos2::new(tr.left() + 5.0, tr.center().y - g.size().y * 0.5), g, Color32::WHITE);
            }
        }

        // 实时 X 对称镜像绘制辅助线与对称骨环标记
        let sym_bone = if app.mesh.weight_mirror_x {
            let sb = resolve_symmetric_bone(app, paint_bone);
            let axis_x = world_to_screen(rect, app.view.pan, app.view.zoom, 0.0, 0.0).x;
            if axis_x >= rect.left() - 2.0 && axis_x <= rect.right() + 2.0 {
                let sym_col = Color32::from_rgba_unmultiplied(64, 212, 232, 175);
                let mut y = rect.top() + 8.0;
                while y < rect.bottom() - 8.0 {
                    let y2 = (y + 7.0).min(rect.bottom() - 8.0);
                    painter.line_segment(
                        [Pos2::new(axis_x, y), Pos2::new(axis_x, y2)],
                        Stroke::new(1.3_f32, sym_col),
                    );
                    y += 13.0;
                }
                draw_tag_pill(
                    &painter,
                    rect,
                    Pos2::new(axis_x + 6.0, rect.top() + 36.0),
                    "X 对称轴",
                    Color32::from_rgb(64, 212, 232),
                );
            }
            if sb != paint_bone
                && let Some(&sbw) = app.document.instance.world_transforms.get(sb)
            {
                let sbp = world_to_screen(rect, app.view.pan, app.view.zoom, sbw.tx, sbw.ty);
                painter.circle_stroke(sbp, 8.5, Stroke::new(1.6_f32, Color32::from_rgb(64, 212, 232)));
            }
            Some(sb)
        } else {
            None
        };

        if let Some((gs, ge)) = app.mesh.weight_gradient_drag {
            let col_s = Color32::from_rgb(255, 96, 136);
            let col_e = Color32::from_rgb(76, 216, 245);
            painter.line_segment([gs, ge], Stroke::new(2.2_f32, col_s));
            painter.circle_filled(gs, 5.5, col_s);
            painter.circle_stroke(ge, 5.5, Stroke::new(2.0_f32, col_e));
            painter.text(
                Pos2::new(gs.x + 8.0, gs.y - 8.0),
                egui::Align2::LEFT_BOTTOM,
                "100%",
                egui::FontId::proportional(10.5),
                col_s,
            );
            painter.text(
                Pos2::new(ge.x + 8.0, ge.y - 8.0),
                egui::Align2::LEFT_BOTTOM,
                "0%",
                egui::FontId::proportional(10.5),
                col_e,
            );
            if app.mesh.weight_mirror_x {
                let mgs = mirror_screen_pos(app, rect, gs);
                let mge = mirror_screen_pos(app, rect, ge);
                let mcol = Color32::from_rgba_unmultiplied(64, 212, 232, 180);
                painter.line_segment([mgs, mge], Stroke::new(1.8_f32, mcol));
                painter.circle_stroke(mgs, 5.0, Stroke::new(1.5_f32, mcol));
                painter.circle_stroke(mge, 5.0, Stroke::new(1.5_f32, mcol));
            }
        } else if let Some(cursor) = hover_pos.filter(|p| rect.contains(*p))
            && app.mesh.weight_tool.is_brush()
            && app.mesh.weight_tool != WeightPaintTool::Gradient
        {
            let r = app.mesh.weight_brush_radius;
            let (col, tag) = match app.mesh.weight_tool {
                WeightPaintTool::Add => (Color32::from_rgb(255, 132, 76), "涂增"),
                WeightPaintTool::Subtract => (Color32::from_rgb(92, 178, 255), "擦减"),
                WeightPaintTool::Erase => (Color32::from_rgb(245, 92, 108), "橡皮擦"),
                WeightPaintTool::Decay => (Color32::from_rgb(122, 198, 255), "衰减"),
                WeightPaintTool::Replace => (Color32::from_rgb(245, 212, 86), "定值"),
                WeightPaintTool::Smooth => (Color32::from_rgb(92, 228, 198), "平滑"),
                _ => (Color32::from_rgb(198, 132, 252), "锐化"),
            };
            painter.circle_stroke(cursor, r, Stroke::new(1.5_f32, col));
            let inner_ratio = match app.mesh.weight_brush_falloff {
                BrushFalloff::Smooth => 0.42,
                BrushFalloff::Linear => 0.62,
                BrushFalloff::Hard => 0.90,
            };
            painter.circle_stroke(
                cursor,
                r * inner_ratio,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 120)),
            );
            painter.text(
                Pos2::new(cursor.x + r * 0.72 + 4.0, cursor.y - r * 0.72),
                egui::Align2::LEFT_BOTTOM,
                format!("{tag} {:.0}px", r),
                egui::FontId::proportional(10.5),
                col,
            );
            if let Some(sb) = sym_bone {
                let mcursor = mirror_screen_pos(app, rect, cursor);
                let mcol = Color32::from_rgba_unmultiplied(64, 212, 232, 200);
                painter.circle_stroke(mcursor, r, Stroke::new(1.3_f32, mcol));
                painter.circle_stroke(
                    mcursor,
                    r * inner_ratio,
                    Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(64, 212, 232, 105)),
                );
                let sb_name = app
                    .document
                    .skeleton
                    .bones
                    .get(sb)
                    .map(|b| b.name.as_str())
                    .unwrap_or("-");
                painter.text(
                    Pos2::new(mcursor.x + r * 0.72 + 4.0, mcursor.y - r * 0.72),
                    egui::Align2::LEFT_BOTTOM,
                    format!("镜像 · {sb_name}"),
                    egui::FontId::proportional(10.0),
                    mcol,
                );
            }
        }
    }
}

// 按世界 X = 0 对称轴镜像屏幕光标坐标
fn mirror_screen_pos(app: &SericApp, rect: Rect, pos: Pos2) -> Pos2 {
    let w = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
    world_to_screen(rect, app.view.pan, app.view.zoom, -w.x, w.y)
}

// 查找指定骨骼在 X = 0 对称轴对侧的配对骨骼索引（单骨 O(B) 零分配查询）
fn symmetric_bone_for(
    app: &SericApp,
    bone_idx: usize,
    setup_worlds: Option<&[seric_core::Affine2D]>,
) -> usize {
    find_symmetric_bone(&app.document.skeleton.bones, setup_worlds, bone_idx, 0.0)
}

// 先按名称零成本匹配对称骨，未命中时再按装配世界坐标对称回退
fn resolve_symmetric_bone(app: &SericApp, bone_idx: usize) -> usize {
    let sb = symmetric_bone_for(app, bone_idx, None);
    if sb == bone_idx && app.document.skeleton.bones.len() > 1 {
        let setup_worlds = app.compute_setup_worlds();
        symmetric_bone_for(app, bone_idx, Some(&setup_worlds))
    } else {
        sb
    }
}

// 收集笔刷目标网格及其跨插槽对称配对网格（用于 X 对称镜像笔刷同时刷左右肢体）
fn slots_with_mirror_partners(app: &SericApp, target_slots: &[usize]) -> Vec<usize> {
    let mut out = target_slots.to_vec();
    if app.mesh.weight_mirror_x {
        for &si in target_slots {
            if let Some(partner) = app.find_symmetric_mesh_slot(si)
                && !out.contains(&partner)
            {
                out.push(partner);
            }
        }
    }
    out
}

// 开启实时 X 镜像时，硬绑顶点同步写入对侧对称顶点与对称骨骼
#[allow(clippy::too_many_arguments)]
fn apply_mirrored_hard_bind_at(
    app: &mut SericApp,
    rect: Rect,
    pos: Pos2,
    primary_slot_idx: usize,
    target_slots: &[usize],
    hit_slot: usize,
    hit_vi: usize,
    paint_bone: usize,
    target_w: f32,
) {
    if !app.mesh.weight_mirror_x {
        return;
    }
    let sym_bone = resolve_symmetric_bone(app, paint_bone);
    let mpos = mirror_screen_pos(app, rect, pos);
    let mirror_slots = slots_with_mirror_partners(app, target_slots);
    if let Some((mslot, mvi)) =
        pick_mesh_vertex_in_slots(app, rect, mpos, primary_slot_idx, &mirror_slots, HANDLE_PICK_PX)
        && (mslot != hit_slot || mvi != hit_vi || sym_bone != paint_bone)
    {
        app.set_vertices_bone_weight(mslot, &[mvi], sym_bone, target_w, false);
    }
}

// 对单个网格执行各类权重笔刷的统一运算（主笔刷与实时对称镜像笔刷共用）
#[allow(clippy::too_many_arguments)]
fn apply_weight_brush_to_slot(
    mesh: &mut seric_core::MeshAttachment,
    slot_bone: usize,
    paint_bone: usize,
    tool: WeightPaintTool,
    falloff_mode: BrushFalloff,
    strength: f32,
    step_scale: f32,
    target_val: f32,
    paint_drag: bool,
    hits: &[(usize, f32)],
    setup_worlds: &[seric_core::Affine2D],
) {
    match tool {
        WeightPaintTool::Smooth => {
            let list: Vec<(usize, f32)> = hits
                .iter()
                .map(|&(vi, f)| (vi, (strength * f * step_scale).clamp(0.02, 0.85)))
                .collect();
            smooth_mesh_weights(mesh, slot_bone, Some(&list), 0.0, setup_worlds);
        }
        WeightPaintTool::Sharpen => {
            for &(vi, f) in hits {
                sharpen_vertex_weight(
                    mesh,
                    vi,
                    (strength * f * step_scale).clamp(0.02, 1.0),
                    slot_bone,
                    setup_worlds,
                );
            }
        }
        WeightPaintTool::Replace => {
            for &(vi, f) in hits {
                let cur = vertex_bone_weight(mesh, vi, slot_bone, paint_bone);
                let blend = (strength * f * if paint_drag { 0.45 } else { 1.0 }).clamp(0.02, 1.0);
                let next_v = cur + (target_val - cur) * blend;
                paint_vertex_weight(
                    mesh,
                    vi,
                    slot_bone,
                    paint_bone,
                    WeightBrushOp::Replace,
                    next_v,
                    setup_worlds,
                );
            }
        }
        WeightPaintTool::Erase => {
            for &(vi, f) in hits {
                let cur = vertex_bone_weight(mesh, vi, slot_bone, paint_bone);
                if cur <= 1e-4 {
                    continue;
                }
                let next_v = if falloff_mode == BrushFalloff::Hard || f >= 0.65 {
                    0.0
                } else {
                    let v = cur * (1.0 - f * strength.max(0.55));
                    if v < 0.02 { 0.0 } else { v }
                };
                paint_vertex_weight(
                    mesh,
                    vi,
                    slot_bone,
                    paint_bone,
                    WeightBrushOp::Replace,
                    next_v,
                    setup_worlds,
                );
            }
        }
        WeightPaintTool::Decay => {
            let step = if paint_drag { 0.35 } else { 0.65 };
            for &(vi, f) in hits {
                let cur = vertex_bone_weight(mesh, vi, slot_bone, paint_bone);
                if cur <= 1e-4 {
                    continue;
                }
                let factor = (1.0 - strength * f * step).clamp(0.0, 1.0);
                let next_v = cur * factor;
                let next_v = if next_v < 0.01 { 0.0 } else { next_v };
                paint_vertex_weight(
                    mesh,
                    vi,
                    slot_bone,
                    paint_bone,
                    WeightBrushOp::Replace,
                    next_v,
                    setup_worlds,
                );
            }
        }
        WeightPaintTool::Add | WeightPaintTool::Subtract => {
            let op = if tool == WeightPaintTool::Add {
                WeightBrushOp::Add
            } else {
                WeightBrushOp::Subtract
            };
            for &(vi, f) in hits {
                let amt = (strength * f * step_scale).clamp(0.01, 1.0);
                paint_vertex_weight(mesh, vi, slot_bone, paint_bone, op, amt, setup_worlds);
            }
        }
        WeightPaintTool::Gradient
        | WeightPaintTool::Select
        | WeightPaintTool::HardBind
        | WeightPaintTool::Knife => {}
    }
}

fn vertex_bone_weight(
    mesh: &seric_core::MeshAttachment,
    vi: usize,
    slot_bone: usize,
    bone_idx: usize,
) -> f32 {
    if mesh.weights.is_empty() {
        return if bone_idx == slot_bone { 1.0 } else { 0.0 };
    }
    mesh.weights
        .get(vi)
        .and_then(|list| list.iter().find(|bw| bw.bone_index == bone_idx))
        .map(|bw| bw.weight)
        .unwrap_or(0.0)
}

// 生成选中顶点旁显示的骨骼权重简报
fn format_vertex_weight_summary(
    app: &SericApp,
    mesh: &seric_core::MeshAttachment,
    vi: usize,
    slot_bone: usize,
) -> String {
    if let Some(list) = mesh.weights.get(vi)
        && !list.is_empty()
    {
        let parts: Vec<String> = list
            .iter()
            .take(3)
            .map(|bw| {
                let n = app
                    .document
                    .skeleton
                    .bones
                    .get(bw.bone_index)
                    .map(|b| b.name.as_str())
                    .unwrap_or("?");
                format!("{n} {:.0}%", bw.weight * 100.0)
            })
            .collect();
        return format!("#{vi} · {}", parts.join(" · "));
    }
    let bn = app
        .document
        .skeleton
        .bones
        .get(slot_bone)
        .map(|b| b.name.as_str())
        .unwrap_or("?");
    format!("#{vi} · {bn} 100% (刚性)")
}

pub(super) fn find_nearest_mesh_edge(
    pts: &[Pos2],
    indices: &[u32],
    cursor: Pos2,
    max_dist: f32,
) -> Option<(u32, u32, f32)> {
    let mut best: Option<(u32, u32, f32, f32)> = None;
    let vlen = pts.len() as u32;
    for tri in indices.chunks_exact(3) {
        let edges = [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])];
        for (a, b) in edges {
            if a >= vlen || b >= vlen {
                continue;
            }
            let pa = pts[a as usize];
            let pb = pts[b as usize];
            let ab = pb - pa;
            let len_sq = ab.length_sq();
            if len_sq < 25.0 {
                continue;
            }
            let t = ((cursor - pa).dot(ab) / len_sq).clamp(0.0, 1.0);
            if !(0.12..=0.88).contains(&t) {
                continue;
            }
            let proj = pa + ab * t;
            let d = cursor.distance(proj);
            if d <= max_dist && best.is_none_or(|(_, _, _, bd)| d < bd) {
                best = Some((a, b, t, d));
            }
        }
    }
    best.map(|(a, b, t, _)| (a, b, t))
}

pub(super) fn find_hit_triangle(pts: &[Pos2], indices: &[u32], p: Pos2) -> Option<(usize, [f32; 3])> {
    let vlen = pts.len();
    for (ti, tri) in indices.chunks_exact(3).enumerate() {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= vlen || i1 >= vlen || i2 >= vlen {
            continue;
        }
        if let Some(bary) = tri_barycentric(p, pts[i0], pts[i1], pts[i2]) {
            return Some((ti, bary));
        }
    }
    None
}

//将三角网共享边去重后合并为单个 egui::Mesh 批渲染，避免高密网格逐边细分导致帧率骤降。
fn draw_deduped_wireframe(
    painter: &egui::Painter,
    pts: &[Pos2],
    indices: &[u32],
    width: f32,
    color: Color32,
) {
    let vlen = pts.len();
    if vlen == 0 || indices.len() < 3 {
        return;
    }
    let mut edges: Vec<u64> = Vec::with_capacity(indices.len());
    for tri in indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a >= vlen || b >= vlen || c >= vlen {
            continue;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let (lo, hi) = if u < v { (u as u64, v as u64) } else { (v as u64, u as u64) };
            edges.push((lo << 32) | hi);
        }
    }
    edges.sort_unstable();
    edges.dedup();

    let half_w = (width * 0.5).max(0.45);
    let mut wire_mesh = egui::Mesh::default();
    wire_mesh.vertices.reserve(edges.len() * 4);
    wire_mesh.indices.reserve(edges.len() * 6);
    for key in edges {
        let a = (key >> 32) as usize;
        let b = (key & 0xFFFF_FFFF) as usize;
        let pa = pts[a];
        let pb = pts[b];
        let d = pb - pa;
        let len = d.length();
        if len < 1e-4 {
            continue;
        }
        let n = Vec2::new(-d.y / len, d.x / len) * half_w;
        let base = wire_mesh.vertices.len() as u32;
        for pos in [pa + n, pb + n, pb - n, pa - n] {
            wire_mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: egui::epaint::WHITE_UV,
                color,
            });
        }
        wire_mesh
            .indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    if !wire_mesh.vertices.is_empty() {
        painter.add(egui::Shape::mesh(wire_mesh));
    }
}

//高密网格下用单次合并的菱形四边面绘制普通顶点，大幅减少 egui 圆形路径细分开销。
fn push_diamond_quad(mesh: &mut egui::Mesh, center: Pos2, radius: f32, color: Color32) {
    let base = mesh.vertices.len() as u32;
    let pts = [
        Pos2::new(center.x, center.y - radius),
        Pos2::new(center.x + radius, center.y),
        Pos2::new(center.x, center.y + radius),
        Pos2::new(center.x - radius, center.y),
    ];
    for pos in pts {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    mesh.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}
