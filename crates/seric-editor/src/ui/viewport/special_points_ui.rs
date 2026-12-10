// 路径（含三次贝塞尔手柄）、裁剪遮罩、碰撞框与挂点附件的视口直接控制点拖拽与插点编辑

use super::draw_util::{HANDLE_PICK_PX, nearest_within};
use super::{screen_to_world, world_to_screen};
use crate::app::path_ops::{PathHandleDragMode, eval_cubic_bezier, is_valid_bezier_path};
use crate::app::{EditorMode, SericApp};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use seric_core::Attachment;

//判断某控制点在三次贝塞尔路径中是否为可见且可交互点（开放路径首尾外侧手柄隐藏）。
fn is_bezier_point_active(pt_idx: usize, total: usize, closed: bool) -> bool {
    if closed {
        return pt_idx < total;
    }
    pt_idx > 0 && pt_idx + 1 < total
}

//在三次贝塞尔路径的可交互点中做命中检测（锚点与手柄重合时优先命中锚点）。
fn pick_bezier_point(pts: &[Pos2], pos: Pos2, closed: bool, max_dist: f32) -> Option<usize> {
    let mut best_anchor: Option<(usize, f32)> = None;
    let mut best_handle: Option<(usize, f32)> = None;
    for (pi, &sp) in pts.iter().enumerate() {
        if !is_bezier_point_active(pi, pts.len(), closed) {
            continue;
        }
        let d = sp.distance(pos);
        if d > max_dist {
            continue;
        }
        if pi % 3 == 1 {
            if best_anchor.is_none_or(|(_, bd)| d < bd) {
                best_anchor = Some((pi, d));
            }
        } else if best_handle.is_none_or(|(_, bd)| d < bd) {
            best_handle = Some((pi, d));
        }
    }
    if let Some((ai, ad)) = best_anchor
        && best_handle.is_none_or(|(_, hd)| ad <= hd + 2.5)
    {
        return Some(ai);
    }
    best_handle.map(|(hi, _)| hi)
}

//检测光标距离最近的三次贝塞尔曲线段与参数 t，供 Alt+单击按 De Casteljau 原形细分插点。
fn find_nearest_bezier_split(
    world_pts: &[seric_core::Vec2],
    rect: Rect,
    pan: egui::Vec2,
    zoom: f32,
    closed: bool,
    cursor: Pos2,
    max_dist: f32,
) -> Option<(usize, f32)> {
    let knots = world_pts.len() / 3;
    if knots < 2 {
        return None;
    }
    let seg_count = if closed { knots } else { knots - 1 };
    let steps = 28usize;
    let mut best: Option<(usize, f32, f32)> = None;
    for k in 0..seg_count {
        let next_k = (k + 1) % knots;
        let p0 = world_pts[k * 3 + 1];
        let p1 = world_pts[k * 3 + 2];
        let p2 = world_pts[next_k * 3];
        let p3 = world_pts[next_k * 3 + 1];
        let mut prev = world_to_screen(rect, pan, zoom, p0.x, p0.y);
        for s in 1..=steps {
            let t1 = s as f32 / steps as f32;
            let wp = eval_cubic_bezier(p0, p1, p2, p3, t1);
            let cur = world_to_screen(rect, pan, zoom, wp.x, wp.y);
            let ab = cur - prev;
            let len_sq = ab.length_sq();
            let (proj, local_u) = if len_sq > 1e-3 {
                let u = ((cursor - prev).dot(ab) / len_sq).clamp(0.0, 1.0);
                (prev + ab * u, u)
            } else {
                (prev, 0.0)
            };
            let d = cursor.distance(proj);
            let t0 = (s - 1) as f32 / steps as f32;
            let exact_t = t0 + (t1 - t0) * local_u;
            if d <= max_dist && best.is_none_or(|(_, _, bd)| d < bd) {
                best = Some((k, exact_t, d));
            }
            prev = cur;
        }
    }
    best.map(|(k, t, _)| (k, t))
}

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
    let path_bezier_closed = match app.document.attachment(slot_idx) {
        Some(Attachment::Path(p)) if is_valid_bezier_path(p) => Some(p.closed),
        Some(
            Attachment::Path(_)
            | Attachment::Clipping(_)
            | Attachment::BoundingBox(_)
            | Attachment::Point(_)
            | Attachment::Particle(_)
            | Attachment::Trail(_),
        ) => None,
        _ => {
            app.mesh.special_dragging = false;
            return false;
        }
    };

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
            if path_bezier_closed.is_some() {
                let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
                let mode = if alt {
                    PathHandleDragMode::Broken
                } else if shift {
                    PathHandleDragMode::Symmetric
                } else {
                    PathHandleDragMode::Aligned
                };
                app.move_bezier_path_point(slot_idx, pi, wp, mode);
            } else {
                app.move_special_control_point(slot_idx, pi, wp);
            }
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
        let hit = if let Some(closed) = path_bezier_closed {
            pick_bezier_point(&screen_pts, pos, closed, HANDLE_PICK_PX)
        } else {
            nearest_within(&screen_pts, pos, HANDLE_PICK_PX)
        };
        if let Some(pi) = hit {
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

        // 3. Alt+左键在曲线/边上或空白处插入新节点
        if alt
            && response.clicked_by(egui::PointerButton::Primary)
            && !matches!(
                app.document.attachment(slot_idx),
                Some(Attachment::Point(_) | Attachment::Particle(_) | Attachment::Trail(_))
            )
        {
            let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
            if let Some(closed) = path_bezier_closed {
                let split = find_nearest_bezier_split(
                    &world_pts,
                    rect,
                    app.view.pan,
                    app.view.zoom,
                    closed,
                    pos,
                    18.0,
                );
                app.insert_bezier_path_knot(slot_idx, split, wp);
            } else {
                let closed = match app.document.attachment(slot_idx) {
                    Some(Attachment::Path(p)) => p.closed,
                    _ => true,
                };
                let insert_idx = find_nearest_edge_insert_idx(&screen_pts, pos, closed, 16.0)
                    .unwrap_or(screen_pts.len());
                app.insert_special_control_point(slot_idx, insert_idx, wp);
            }
            return true;
        }
    }

    false
}

// 为三次贝塞尔路径绘制锚点菱形、入/出切线连臂与手柄圆点
pub(super) fn draw_bezier_path_handles(
    painter: &egui::Painter,
    app: &SericApp,
    slot_idx: usize,
    pts: &[Pos2],
    closed: bool,
    base_col: Color32,
    hover_pos: Option<Pos2>,
) {
    let knots = pts.len() / 3;
    let hovered = hover_pos.and_then(|pos| pick_bezier_point(pts, pos, closed, HANDLE_PICK_PX));
    let selected = app
        .mesh
        .special_selected_point
        .filter(|&(si, _)| si == slot_idx)
        .map(|(_, pi)| pi);

    let arm_col = Color32::from_rgba_unmultiplied(248, 186, 86, 195);
    let handle_col = Color32::from_rgb(248, 186, 86);
    let outline_dark = Color32::from_rgb(16, 20, 28);

    // 1. 先绘制各锚点的入/出切线手柄臂与圆点
    for k in 0..knots {
        let anchor = pts[k * 3 + 1];
        for (idx, tag) in [(k * 3, "In"), (k * 3 + 2, "Out")] {
            if !is_bezier_point_active(idx, pts.len(), closed) {
                continue;
            }
            let hp = pts[idx];
            let is_sel = selected == Some(idx);
            let is_hov = hovered == Some(idx);
            let stroke_col = if is_sel || is_hov { Color32::WHITE } else { arm_col };
            painter.line_segment([anchor, hp], Stroke::new(if is_sel { 1.8_f32 } else { 1.2_f32 }, stroke_col));

            let r = if is_sel { 5.4 } else if is_hov { 4.8 } else { 4.0 };
            let fill = if is_sel {
                Color32::from_rgb(255, 224, 92)
            } else if is_hov {
                Color32::WHITE
            } else {
                handle_col
            };
            painter.circle_filled(hp, r, fill);
            painter.circle_stroke(hp, r, Stroke::new(1.1_f32, outline_dark));
            if is_sel || is_hov {
                painter.text(
                    Pos2::new(hp.x + 7.0, hp.y - 7.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("K{k}.{tag}"),
                    egui::FontId::proportional(9.5),
                    fill,
                );
            }
        }
    }

    // 2. 在切线臂之上绘制锚点菱形，确保视觉层次清晰
    for k in 0..knots {
        let idx = k * 3 + 1;
        let sp = pts[idx];
        let is_sel = selected == Some(idx);
        let is_hov = hovered == Some(idx);
        let r = if is_sel { 7.0 } else if is_hov { 6.3 } else { 5.4 };
        let fill = if is_sel {
            Color32::from_rgb(255, 224, 92)
        } else if is_hov {
            Color32::WHITE
        } else {
            base_col
        };
        crate::ui::shared_widgets::draw_diamond(
            painter,
            sp,
            r,
            fill,
            Stroke::new(if is_sel { 1.8_f32 } else { 1.2_f32 }, outline_dark),
        );
        if is_sel || is_hov {
            painter.text(
                Pos2::new(sp.x + 9.0, sp.y - 9.0),
                egui::Align2::LEFT_BOTTOM,
                format!("K{k}"),
                egui::FontId::proportional(10.5),
                fill,
            );
        }
    }
}

// 为当前选中的折线路径/裁剪/碰撞框/挂点绘制交互式控制点编号手柄与悬停提示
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
            let tag = if matches!(app.document.attachment(slot_idx), Some(Attachment::Particle(_))) {
                let lang = app.config.language;
                match pi {
                    0 => lang.text("位置", "Pos").to_string(),
                    1 => lang.text("方向", "Dir").to_string(),
                    2 => lang.text("张角", "Spread").to_string(),
                    3 => lang.text("范围", "Size").to_string(),
                    _ => format!("P{pi}"),
                }
            } else if matches!(app.document.attachment(slot_idx), Some(Attachment::Trail(_))) {
                let lang = app.config.language;
                match pi {
                    0 => lang.text("柄端 A", "Tip A").to_string(),
                    1 => lang.text("刃尖 B", "Tip B").to_string(),
                    _ => format!("P{pi}"),
                }
            } else {
                format!("P{pi}")
            };
            painter.text(
                Pos2::new(sp.x + 8.0, sp.y - 8.0),
                egui::Align2::LEFT_BOTTOM,
                tag,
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
