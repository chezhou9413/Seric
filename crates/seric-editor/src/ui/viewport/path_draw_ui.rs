// 视口交互式点画三次贝塞尔路径（左键加点/拖拽拉切线手柄，点击首点闭合，Enter/右键完成，Esc 取消）

use super::{screen_to_world, world_to_screen};
use crate::app::SericApp;
use crate::app::path_ops::{draft_knots_to_bezier_points, eval_cubic_bezier};
use crate::app::session::PathDrawKnot;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Shape, Stroke};
use seric_core::Vec2 as CoreVec2;

const CLOSE_SNAP_PX: f32 = 13.0;
const HANDLE_DRAG_MIN_PX: f32 = 4.5;

// 处理画布点画路径期间的鼠标与键盘交互（返回 true 表示已接管视口输入）
pub(super) fn handle_path_draw_interaction(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) -> bool {
    if app.view.path_draw.is_none() {
        return false;
    }

    let (esc, enter, undo_pt) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Backspace)
                || (i.modifiers.ctrl && i.key_pressed(egui::Key::Z)),
        )
    });
    if esc {
        app.cancel_path_draw();
        return true;
    }
    if undo_pt {
        if let Some(d) = app.view.path_draw.as_mut() {
            d.knots.pop();
            d.dragging_handle = false;
        }
        return true;
    }
    if enter {
        if app.view.path_draw.as_ref().is_some_and(|d| d.knots.len() >= 2) {
            app.commit_path_draw();
        }
        return true;
    }

    // 干净右键点击（未拖动画布）直接完成路径
    if response.secondary_clicked()
        && app.view.path_draw.as_ref().is_some_and(|d| d.knots.len() >= 2)
    {
        app.commit_path_draw();
        return true;
    }

    let (primary_pressed, primary_down, latest_pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.latest_pos(),
        )
    });

    let mut commit_closed = false;
    if let Some(pos) = latest_pos {
        if primary_pressed && response.hovered() && rect.contains(pos) {
            let world = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
            if let Some(draft) = app.view.path_draw.as_mut() {
                if draft.knots.len() >= 3 {
                    let first = draft.knots[0].anchor;
                    let first_scr =
                        world_to_screen(rect, app.view.pan, app.view.zoom, first.x, first.y);
                    if first_scr.distance(pos) <= CLOSE_SNAP_PX {
                        draft.closed = true;
                        draft.dragging_handle = false;
                        commit_closed = true;
                    }
                }
                if !commit_closed {
                    draft.knots.push(PathDrawKnot {
                        anchor: world,
                        handle_out: CoreVec2::ZERO,
                        has_custom_handle: false,
                    });
                    draft.dragging_handle = true;
                }
            }
        } else if primary_down
            && app.view.path_draw.as_ref().is_some_and(|d| d.dragging_handle)
        {
            let world = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
            if let Some(draft) = app.view.path_draw.as_mut()
                && let Some(last) = draft.knots.last_mut()
            {
                let anchor_scr = world_to_screen(
                    rect,
                    app.view.pan,
                    app.view.zoom,
                    last.anchor.x,
                    last.anchor.y,
                );
                if anchor_scr.distance(pos) >= HANDLE_DRAG_MIN_PX {
                    last.handle_out =
                        CoreVec2::new(world.x - last.anchor.x, world.y - last.anchor.y);
                    last.has_custom_handle = true;
                } else {
                    last.handle_out = CoreVec2::ZERO;
                    last.has_custom_handle = false;
                }
            }
        } else if !primary_down
            && let Some(draft) = app.view.path_draw.as_mut()
        {
            draft.dragging_handle = false;
        }
    }
    if commit_closed {
        app.commit_path_draw();
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    true
}

// 在视口绘制实时三次贝塞尔预览曲线、橡皮筋尾段、锚点与切线手柄
pub(super) fn draw_path_draw_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hover_pos: Option<Pos2>,
) {
    let Some(draft) = &app.view.path_draw else {
        return;
    };
    let accent = Color32::from_rgb(76, 226, 178);
    let handle_col = Color32::from_rgb(245, 206, 98);
    painter.rect_stroke(
        rect.shrink(1.0),
        0.0,
        Stroke::new(2.0_f32, accent),
        egui::StrokeKind::Inside,
    );

    let to_scr = |p: CoreVec2| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y);

    // 1. 已放置锚点构成的三次贝塞尔实时预览曲线
    if draft.knots.len() >= 2 {
        let bez = draft_knots_to_bezier_points(&draft.knots, draft.closed);
        let knot_cnt = draft.knots.len();
        let seg_cnt = if draft.closed { knot_cnt } else { knot_cnt - 1 };
        let mut poly = Vec::new();
        for seg in 0..seg_cnt {
            let k0 = seg;
            let k1 = (seg + 1) % knot_cnt;
            let p0 = bez[k0 * 3 + 1];
            let p1 = bez[k0 * 3 + 2];
            let p2 = bez[k1 * 3];
            let p3 = bez[k1 * 3 + 1];
            for step in 0..=16 {
                if seg > 0 && step == 0 {
                    continue;
                }
                let t = step as f32 / 16.0;
                poly.push(to_scr(eval_cubic_bezier(p0, p1, p2, p3, t)));
            }
        }
        if poly.len() >= 2 {
            painter.add(Shape::line(poly, Stroke::new(2.2_f32, accent)));
        }
    }

    // 2. 从末锚点到光标的半透明预测段 + 首点闭合吸附环
    if !draft.dragging_handle
        && let Some(cursor) = hover_pos
        && rect.contains(cursor)
        && let Some(last) = draft.knots.last()
    {
        let last_scr = to_scr(last.anchor);
        let snap_close = draft.knots.len() >= 3 && {
            let first_scr = to_scr(draft.knots[0].anchor);
            first_scr.distance(cursor) <= CLOSE_SNAP_PX
        };
        let target_scr = if snap_close {
            to_scr(draft.knots[0].anchor)
        } else {
            cursor
        };
        painter.line_segment(
            [last_scr, target_scr],
            Stroke::new(1.4_f32, accent.gamma_multiply(0.62)),
        );
        if snap_close {
            painter.circle_stroke(target_scr, 9.5, Stroke::new(2.0_f32, handle_col));
        }
    }

    // 3. 锚点与自定义贝塞尔切线手柄
    for (idx, k) in draft.knots.iter().enumerate() {
        let a = to_scr(k.anchor);
        if k.has_custom_handle {
            let h_in = to_scr(CoreVec2::new(
                k.anchor.x - k.handle_out.x,
                k.anchor.y - k.handle_out.y,
            ));
            let h_out = to_scr(CoreVec2::new(
                k.anchor.x + k.handle_out.x,
                k.anchor.y + k.handle_out.y,
            ));
            painter.line_segment([h_in, a], Stroke::new(1.2_f32, handle_col));
            painter.line_segment([a, h_out], Stroke::new(1.2_f32, handle_col));
            painter.circle_filled(h_in, 3.6, handle_col);
            painter.circle_filled(h_out, 3.6, handle_col);
        }
        let is_first = idx == 0;
        painter.circle_filled(
            a,
            if is_first { 5.2 } else { 4.4 },
            if is_first { handle_col } else { accent },
        );
        painter.circle_stroke(
            a,
            if is_first { 5.2 } else { 4.4 },
            Stroke::new(1.3_f32, Color32::from_rgb(16, 22, 30)),
        );
    }
}

// 绘制视口底部路径绘制悬浮操作条（闭合切换 / 撤销一点 / 完成 / 取消）
pub(super) fn show_path_draw_hud(app: &mut SericApp, ui: &egui::Ui, rect: Rect) {
    let Some((knot_cnt, mut closed, is_binding)) = app
        .view
        .path_draw
        .as_ref()
        .map(|d| (d.knots.len(), d.closed, !d.bind_constraint_bones.is_empty()))
    else {
        return;
    };
    let lang = app.config.language;
    let pal = theme::palette();
    let mut do_undo = false;
    let mut do_commit = false;
    let mut do_cancel = false;

    egui::Area::new(egui::Id::new("seric_path_draw_hud"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(rect.left() + 12.0, rect.bottom() - 44.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.bg_header.gamma_multiply(0.95))
                .stroke(Stroke::new(1.2_f32, Color32::from_rgb(76, 226, 178)))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        let title = if is_binding {
                            lang.text("绘制路径并绑定", "Draw & Bind Path")
                        } else {
                            lang.text("画布绘制路径", "Draw Path")
                        };
                        ui.strong(
                            egui::RichText::new(format!("{title} · {knot_cnt} 点"))
                                .size(11.5)
                                .color(theme::ink_color(Color32::from_rgb(96, 236, 192))),
                        );
                        ui.label(
                            egui::RichText::new(lang.text(
                                "左键加点 · 拖出切线手柄",
                                "Click: Add · Drag: Handles",
                            ))
                            .size(10.5)
                            .color(pal.text_muted),
                        );
                        ui.separator();
                        if ui
                            .checkbox(&mut closed, lang.text("闭合", "Closed"))
                            .changed()
                            && let Some(d) = app.view.path_draw.as_mut()
                        {
                            d.closed = closed;
                        }
                        if ui
                            .add_enabled(knot_cnt > 0, egui::Button::new(lang.text("撤销一点", "Undo Pt")).small())
                            .clicked()
                        {
                            do_undo = true;
                        }
                        let commit_btn = egui::Button::new(
                            egui::RichText::new(lang.text("完成 (Enter)", "Finish (Enter)"))
                                .size(11.0)
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(36, 148, 120))
                        .corner_radius(CornerRadius::same(4))
                        .small();
                        if ui.add_enabled(knot_cnt >= 2, commit_btn).clicked() {
                            do_commit = true;
                        }
                        if ui.small_button(lang.text("取消 (Esc)", "Cancel (Esc)")).clicked() {
                            do_cancel = true;
                        }
                    });
                });
        });

    if do_undo {
        if let Some(d) = app.view.path_draw.as_mut() {
            d.knots.pop();
            d.dragging_handle = false;
        }
    } else if do_commit {
        app.commit_path_draw();
    } else if do_cancel {
        app.cancel_path_draw();
    }
}
