// 视口控制点晶格拉伸变形工具（支持 2×2 / 3×3 / 4×4 晶格点选、框选、拖拽与 FFD 关键帧动画）

use super::draw_util::{BOX_SELECT_MIN_PX, HANDLE_PICK_PX, draw_select_box, nearest_within};
use super::{screen_to_world, world_to_screen};
use crate::app::{EditorMode, SericApp};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use seric_core::Attachment;

// 处理控制点晶格视口交互：点选/Shift多选控制点、空白框选多控制点、拖拽实时拉伸变形
pub(super) fn handle_lattice_deform(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    slot_idx: usize,
) {
    if !matches!(app.document.attachment(slot_idx), Some(Attachment::Mesh(_))) {
        return;
    }
    if !app.ensure_lattice_ready(slot_idx) {
        return;
    }
    let shift = ui.input(|i| i.modifiers.shift);

    // 1. 点击或开始拖拽：优先命中晶格控制点，空白处拖拽启动框选
    if (response.clicked_by(egui::PointerButton::Primary)
        || response.drag_started_by(egui::PointerButton::Primary))
        && let Some(pos) = response.interact_pointer_pos()
    {
        let hit_cp = app.mesh.lattice.as_ref().and_then(|cage| {
            let screen_pts: Vec<Pos2> = cage
                .points
                .iter()
                .map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y))
                .collect();
            nearest_within(&screen_pts, pos, HANDLE_PICK_PX)
        });
        if let Some(ci) = hit_cp {
            app.mesh.lattice_box_start = None;
            if shift {
                if let Some(p) = app.mesh.lattice_selected.iter().position(|&x| x == ci) {
                    app.mesh.lattice_selected.remove(p);
                } else {
                    app.mesh.lattice_selected.push(ci);
                }
            } else if !app.mesh.lattice_selected.contains(&ci) {
                app.mesh.lattice_selected = vec![ci];
            }
            if response.drag_started_by(egui::PointerButton::Primary) {
                if app.view.mode == EditorMode::Animate {
                    app.ensure_active_animation_for_deform();
                }
                if let (Some(cage), Some((base_local, base_deform))) =
                    (app.mesh.lattice.as_ref(), app.capture_mesh_deform_baseline(slot_idx))
                {
                    app.document.history.begin_drag(&app.document.skeleton);
                    app.mesh.lattice_drag_base_points = cage.points.clone();
                    app.mesh.lattice_drag_base_local = base_local.into();
                    app.mesh.lattice_drag_base_deform = base_deform.into();
                    app.mesh.lattice_drag_start_world =
                        Some(screen_to_world(rect, app.view.pan, app.view.zoom, pos));
                    app.view.viewport_drag_dirty = false;
                }
            }
        } else if response.drag_started_by(egui::PointerButton::Primary) {
            app.mesh.lattice_box_start = Some(pos);
            app.mesh.lattice_drag_start_world = None;
        } else if response.clicked_by(egui::PointerButton::Primary) && !shift {
            app.mesh.lattice_selected.clear();
        }
    }

    // 2. 持续拖拽控制点：按起始基线无误差求值并同步更新网格与动画 FFD 关键帧
    if response.dragged_by(egui::PointerButton::Primary)
        && app.mesh.lattice_box_start.is_none()
        && let Some(start_w) = app.mesh.lattice_drag_start_world
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
    {
        app.document.playing = false;
        let cur_w = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        let dx = cur_w.x - start_w.x;
        let dy = cur_w.y - start_w.y;
        let base_pts = app.mesh.lattice_drag_base_points.clone();
        if let Some(cage) = app.mesh.lattice.as_mut()
            && base_pts.len() == cage.points.len()
        {
            cage.points.copy_from_slice(&base_pts);
            for &ci in &app.mesh.lattice_selected {
                if let Some(pt) = cage.points.get_mut(ci) {
                    pt.x += dx;
                    pt.y += dy;
                }
            }
        }
        let base_local = app.mesh.lattice_drag_base_local.clone();
        let base_deform = app.mesh.lattice_drag_base_deform.clone();
        app.apply_current_lattice_to_mesh(slot_idx, &base_pts, &base_local, &base_deform);
        app.view.viewport_drag_dirty = true;
    }

    // 3. 结束框选或提交拖拽历史
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        if let Some(start) = app.mesh.lattice_box_start.take()
            && let Some(end) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
            && let Some(cage) = &app.mesh.lattice
        {
            let sel_rect = Rect::from_two_pos(start, end);
            if sel_rect.width() > BOX_SELECT_MIN_PX || sel_rect.height() > BOX_SELECT_MIN_PX {
                if !shift {
                    app.mesh.lattice_selected.clear();
                }
                for (ci, &wp) in cage.points.iter().enumerate() {
                    let sp = world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y);
                    if sel_rect.contains(sp) && !app.mesh.lattice_selected.contains(&ci) {
                        app.mesh.lattice_selected.push(ci);
                    }
                }
                app.status_message = format!(
                    "已框选 {} 个晶格控制点（可拖拽或按 G/R/S + X/Y 拉伸弯曲）",
                    app.mesh.lattice_selected.len()
                );
            }
        } else {
            if app.view.viewport_drag_dirty {
                app.document.skeleton.sync_linked_meshes();
                app.refresh_pose();
            }
            app.document.history.end_drag(app.view.viewport_drag_dirty);
            app.view.viewport_drag_dirty = false;
            app.mesh.lattice_drag_start_world = None;
            app.mesh.lattice_drag_base_points.clear();
            app.mesh.lattice_drag_base_local = Default::default();
            app.mesh.lattice_drag_base_deform = Default::default();
            app.mesh.drag_base_uv_affine = None;
        }
    }
}

// 绘制控制点晶格网格线、控制手柄、悬停高亮与框选矩形
pub(super) fn draw_lattice_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    slot_idx: usize,
    hover_pos: Option<Pos2>,
) {
    let Some(cage) = app.mesh.lattice.as_ref().filter(|c| c.slot_idx == slot_idx) else {
        return;
    };
    let stride = cage.cols + 1;
    let screen_pts: Vec<Pos2> = cage
        .points
        .iter()
        .map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y))
        .collect();

    let is_anim = app.view.mode == EditorMode::Animate;
    let line_col = if is_anim {
        Color32::from_rgba_unmultiplied(128, 190, 255, 220)
    } else {
        Color32::from_rgba_unmultiplied(255, 198, 86, 220)
    };
    let outer_col = if is_anim {
        Color32::from_rgb(92, 176, 255)
    } else {
        Color32::from_rgb(255, 188, 66)
    };

    // 绘制横向与纵向晶格连线
    for r in 0..=cage.rows {
        let is_border = r == 0 || r == cage.rows;
        let st = Stroke::new(if is_border { 1.8_f32 } else { 1.2_f32 }, if is_border { outer_col } else { line_col });
        for c in 0..cage.cols {
            painter.line_segment([screen_pts[r * stride + c], screen_pts[r * stride + c + 1]], st);
        }
    }
    for c in 0..=cage.cols {
        let is_border = c == 0 || c == cage.cols;
        let st = Stroke::new(if is_border { 1.8_f32 } else { 1.2_f32 }, if is_border { outer_col } else { line_col });
        for r in 0..cage.rows {
            painter.line_segment([screen_pts[r * stride + c], screen_pts[(r + 1) * stride + c]], st);
        }
    }

    // 绘制方形控制点手柄
    let hovered = hover_pos.and_then(|pos| nearest_within(&screen_pts, pos, HANDLE_PICK_PX));
    for (ci, &sp) in screen_pts.iter().enumerate() {
        let is_sel = app.mesh.lattice_selected.contains(&ci);
        let is_hov = hovered == Some(ci);
        let half = if is_sel { 5.8 } else if is_hov { 5.2 } else { 4.4 };
        let fill = if is_sel {
            Color32::from_rgb(255, 224, 92)
        } else if is_hov {
            Color32::WHITE
        } else if is_anim {
            Color32::from_rgb(86, 176, 255)
        } else {
            Color32::from_rgb(248, 178, 72)
        };
        let r = Rect::from_center_size(sp, Vec2::splat(half * 2.0));
        painter.rect_filled(r, CornerRadius::same(2), fill);
        painter.rect_stroke(
            r,
            CornerRadius::same(2),
            Stroke::new(if is_sel { 1.8_f32 } else { 1.1_f32 }, Color32::from_rgb(16, 20, 28)),
            egui::StrokeKind::Outside,
        );
    }

    // 绘制控制点框选框
    if let Some(start) = app.mesh.lattice_box_start
        && let Some(cur) = hover_pos
    {
        draw_select_box(
            painter,
            Rect::from_two_pos(start, cur),
            Color32::from_rgba_unmultiplied(92, 176, 255, 42),
            outer_col,
        );
    }
}
