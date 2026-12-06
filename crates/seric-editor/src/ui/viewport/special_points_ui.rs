// 路径、裁剪遮罩、碰撞框与挂点附件的视口直接控制点拖拽与插点编辑

use super::draw_util::{HANDLE_PICK_PX, nearest_within};
use super::{screen_to_world, world_to_screen};
use crate::app::{EditorMode, SericApp};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use seric_core::Attachment;

// 拦截并处理当前选中特殊附件（路径/裁剪/碰撞框/挂点）的视口控制点交互；若已消费返回 true
pub(super) fn handle_special_attachment_points(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) -> bool {
    let Some(slot_idx) = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len()) else {
        app.mesh.special_dragging = false;
        return false;
    };
    let is_special = matches!(
        app.document.attachment(slot_idx),
        Some(
            Attachment::Path(_)
                | Attachment::Clipping(_)
                | Attachment::BoundingBox(_)
                | Attachment::Point(_)
        )
    );
    if !is_special {
        app.mesh.special_dragging = false;
        return false;
    }

    let Some(world_pts) = app.special_attachment_world_points(slot_idx) else {
        return false;
    };
    let screen_pts: Vec<Pos2> = world_pts
        .iter()
        .map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y))
        .collect();

    // 1. 正在拖拽控制点时优先持续更新
    if app.mesh.special_dragging {
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some((_, pi)) = app.mesh.special_selected_point
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
        {
            app.document.playing = false;
            let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
            app.move_special_control_point(slot_idx, pi, wp);
            app.view.viewport_drag_dirty = true;
            return true;
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            app.document.history.end_drag(app.view.viewport_drag_dirty);
            app.view.viewport_drag_dirty = false;
            app.mesh.special_dragging = false;
            return true;
        }
    }

    let alt = ui.input(|i| i.modifiers.alt);
    let pointer = response.interact_pointer_pos();

    // 2. 点击或起拖命中控制点手柄
    if (response.clicked_by(egui::PointerButton::Primary)
        || response.drag_started_by(egui::PointerButton::Primary))
        && let Some(pos) = pointer
    {
        if let Some(pi) = nearest_within(&screen_pts, pos, HANDLE_PICK_PX) {
            app.mesh.special_selected_point = Some((slot_idx, pi));
            if response.drag_started_by(egui::PointerButton::Primary) {
                if app.view.mode == EditorMode::Animate {
                    app.ensure_active_animation_for_deform();
                }
                app.document.history.begin_drag(&app.document.skeleton);
                app.view.viewport_drag_dirty = false;
                app.mesh.special_dragging = true;
            }
            return true;
        }

        // 3. Alt+左键在边上或空白处直接插入新控制点（路径/裁剪/碰撞框）
        if alt
            && response.clicked_by(egui::PointerButton::Primary)
            && !matches!(app.document.attachment(slot_idx), Some(Attachment::Point(_)))
        {
            let closed = match app.document.attachment(slot_idx) {
                Some(Attachment::Path(p)) => p.closed,
                _ => true,
            };
            let insert_idx = find_nearest_edge_insert_idx(&screen_pts, pos, closed, 16.0)
                .unwrap_or(screen_pts.len());
            let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
            app.insert_special_control_point(slot_idx, insert_idx, wp);
            return true;
        }
    }

    false
}

// 为当前选中的路径/裁剪/碰撞框/挂点绘制交互式控制点编号手柄与悬停提示
pub(super) fn draw_special_interactive_handles(
    painter: &egui::Painter,
    app: &SericApp,
    slot_idx: usize,
    pts: &[Pos2],
    base_col: Color32,
    hover_pos: Option<Pos2>,
) {
    let hovered = hover_pos.and_then(|pos| nearest_within(pts, pos, HANDLE_PICK_PX));
    let selected = app
        .mesh
        .special_selected_point
        .filter(|&(si, _)| si == slot_idx)
        .map(|(_, pi)| pi);

    for (pi, &sp) in pts.iter().enumerate() {
        let is_sel = selected == Some(pi);
        let is_hov = hovered == Some(pi);
        let r = if is_sel { 6.2 } else if is_hov { 5.6 } else { 4.6 };
        let fill = if is_sel {
            Color32::from_rgb(255, 224, 92)
        } else if is_hov {
            Color32::WHITE
        } else {
            base_col
        };
        painter.circle_filled(sp, r, fill);
        painter.circle_stroke(
            sp,
            r,
            Stroke::new(if is_sel { 1.8_f32 } else { 1.1_f32 }, Color32::from_rgb(16, 20, 28)),
        );
        if is_sel || is_hov {
            painter.text(
                Pos2::new(sp.x + 8.0, sp.y - 8.0),
                egui::Align2::LEFT_BOTTOM,
                format!("P{pi}"),
                egui::FontId::proportional(10.0),
                fill,
            );
        }
    }
}

fn find_nearest_edge_insert_idx(
    pts: &[Pos2],
    pos: Pos2,
    closed: bool,
    max_dist: f32,
) -> Option<usize> {
    if pts.len() < 2 {
        return None;
    }
    let edge_count = if closed { pts.len() } else { pts.len() - 1 };
    let mut best: Option<(usize, f32)> = None;
    for i in 0..edge_count {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let ab = b - a;
        let len_sq = ab.length_sq();
        if len_sq < 4.0 {
            continue;
        }
        let t = ((pos - a).dot(ab) / len_sq).clamp(0.0, 1.0);
        let proj = a + ab * t;
        let d = pos.distance(proj);
        if d <= max_dist && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((i + 1, d));
        }
    }
    best.map(|(idx, _)| idx)
}
