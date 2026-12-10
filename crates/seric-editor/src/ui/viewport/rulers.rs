// 视口标尺、可拖出参考线（Rulers & Guides）以及交互式导出裁剪框（Crop Bounds）

use super::{screen_to_world, world_to_screen};
use crate::app::SericApp;
use crate::ui::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

const RULER_THICK: f32 = 20.0;

// 绘制并处理视口顶部/左侧世界坐标标尺与拖出参考线（返回是否消费了鼠标指针交互）
pub(super) fn show_rulers_and_guides(app: &mut SericApp, ui: &mut egui::Ui, rect: Rect) -> bool {
    let mut consumed = false;
    let pal = theme::palette();
    let painter = ui.painter().with_clip_rect(rect);

    // 1) 无论标尺是否开启，都绘制已有参考线（关闭标尺后参考线仍可对照）
    let guide_col = Color32::from_rgba_unmultiplied(72, 206, 238, 210);
    for &wy in &app.view.guides_h {
        let sy = world_to_screen(rect, app.view.pan, app.view.zoom, 0.0, wy).y;
        if sy >= rect.top() && sy <= rect.bottom() {
            painter.line_segment([Pos2::new(rect.left(), sy), Pos2::new(rect.right(), sy)], Stroke::new(1.1_f32, guide_col));
            painter.text(
                Pos2::new(rect.left() + RULER_THICK + 6.0, sy - 3.0),
                Align2::LEFT_BOTTOM,
                format!("Y {wy:.0}"),
                FontId::proportional(9.5),
                guide_col,
            );
        }
    }
    for &wx in &app.view.guides_v {
        let sx = world_to_screen(rect, app.view.pan, app.view.zoom, wx, 0.0).x;
        if sx >= rect.left() && sx <= rect.right() {
            painter.line_segment([Pos2::new(sx, rect.top()), Pos2::new(sx, rect.bottom())], Stroke::new(1.1_f32, guide_col));
            painter.text(
                Pos2::new(sx + 4.0, rect.top() + RULER_THICK + 4.0),
                Align2::LEFT_TOP,
                format!("X {wx:.0}"),
                FontId::proportional(9.5),
                guide_col,
            );
        }
    }

    if !app.view.show_rulers {
        return false;
    }

    let top_bar = Rect::from_min_max(Pos2::new(rect.left() + RULER_THICK, rect.top()), Pos2::new(rect.right(), rect.top() + RULER_THICK));
    let left_bar = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + RULER_THICK), Pos2::new(rect.left() + RULER_THICK, rect.bottom()));
    let corner = Rect::from_min_size(rect.min, Vec2::splat(RULER_THICK));

    let bg = Color32::from_rgba_unmultiplied(pal.bg_header.r(), pal.bg_header.g(), pal.bg_header.b(), 236);
    painter.rect_filled(top_bar, 0.0, bg);
    painter.rect_filled(left_bar, 0.0, bg);
    painter.rect_filled(corner, 0.0, pal.bg_subpanel);

    let tick_step = choose_ruler_step(app.view.zoom);
    let tl_world = screen_to_world(rect, app.view.pan, app.view.zoom, rect.min);
    let br_world = screen_to_world(rect, app.view.pan, app.view.zoom, rect.max);

    // 水平世界坐标刻度
    let x_start = (tl_world.x / tick_step).floor() * tick_step;
    let mut x = x_start;
    while x <= br_world.x + tick_step {
        let sx = world_to_screen(rect, app.view.pan, app.view.zoom, x, 0.0).x;
        if sx >= top_bar.left() && sx <= top_bar.right() {
            painter.line_segment([Pos2::new(sx, top_bar.bottom() - 7.0), Pos2::new(sx, top_bar.bottom())], Stroke::new(1.0_f32, pal.text_muted));
            painter.text(
                Pos2::new(sx + 3.0, top_bar.top() + 2.0),
                Align2::LEFT_TOP,
                format!("{x:.0}"),
                FontId::proportional(9.0),
                pal.text_muted,
            );
        }
        x += tick_step;
    }

    // 垂直世界坐标刻度
    let y_min = br_world.y.min(tl_world.y);
    let y_max = br_world.y.max(tl_world.y);
    let y_start = (y_min / tick_step).floor() * tick_step;
    let mut y = y_start;
    while y <= y_max + tick_step {
        let sy = world_to_screen(rect, app.view.pan, app.view.zoom, 0.0, y).y;
        if sy >= left_bar.top() && sy <= left_bar.bottom() {
            painter.line_segment([Pos2::new(left_bar.right() - 7.0, sy), Pos2::new(left_bar.right(), sy)], Stroke::new(1.0_f32, pal.text_muted));
            painter.text(
                Pos2::new(left_bar.left() + 2.0, sy - 1.0),
                Align2::LEFT_BOTTOM,
                format!("{y:.0}"),
                FontId::proportional(8.5),
                pal.text_muted,
            );
        }
        y += tick_step;
    }

    // 左上角方块：有参考线时点击一键清空全部参考线
    let corner_resp = ui.interact(corner, egui::Id::new("ruler_corner_clear"), Sense::click());
    painter.text(
        corner.center(),
        Align2::CENTER_CENTER,
        if app.view.guides_h.is_empty() && app.view.guides_v.is_empty() { "px" } else { "×" },
        FontId::proportional(9.5),
        if app.view.guides_h.is_empty() && app.view.guides_v.is_empty() { pal.text_muted } else { pal.accent_warm },
    );
    if corner_resp.clicked() && (!app.view.guides_h.is_empty() || !app.view.guides_v.is_empty()) {
        app.view.guides_h.clear();
        app.view.guides_v.clear();
        app.status_message = "已清空全部视口辅助参考线".to_string();
        consumed = true;
    }

    // 从顶部标尺向下拖出水平参考线，从左侧标尺向右拖出垂直参考线
    let top_resp = ui.interact(top_bar, egui::Id::new("ruler_top_drag"), Sense::drag());
    if top_resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = top_resp.interact_pointer_pos()
    {
        let wy = screen_to_world(rect, app.view.pan, app.view.zoom, pos).y.round();
        let idx = app.view.guides_h.len();
        app.view.guides_h.push(wy);
        app.view.dragging_guide = Some((true, idx));
        consumed = true;
    }
    let left_resp = ui.interact(left_bar, egui::Id::new("ruler_left_drag"), Sense::drag());
    if left_resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = left_resp.interact_pointer_pos()
    {
        let wx = screen_to_world(rect, app.view.pan, app.view.zoom, pos).x.round();
        let idx = app.view.guides_v.len();
        app.view.guides_v.push(wx);
        app.view.dragging_guide = Some((false, idx));
        consumed = true;
    }

    // 拖动已创建的参考线，拖回标尺条内自动移除
    if let Some((is_h, idx)) = app.view.dragging_guide {
        consumed = true;
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let released = ui.input(|i| !i.pointer.primary_down());
        if let Some(pos) = pointer {
            let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
            if is_h {
                if let Some(g) = app.view.guides_h.get_mut(idx) {
                    *g = wp.y.round();
                }
            } else if let Some(g) = app.view.guides_v.get_mut(idx) {
                *g = wp.x.round();
            }
            if released {
                if is_h && pos.y <= top_bar.bottom() && idx < app.view.guides_h.len() {
                    app.view.guides_h.remove(idx);
                } else if !is_h && pos.x <= left_bar.right() && idx < app.view.guides_v.len() {
                    app.view.guides_v.remove(idx);
                }
                app.view.dragging_guide = None;
            }
        } else if released {
            app.view.dragging_guide = None;
        }
    }

    consumed
}

// 绘制并允许在视口中直接拖拽四角调整世界空间导出裁剪框（Crop Bounds）
pub(super) fn show_export_crop_box(app: &mut SericApp, ui: &mut egui::Ui, rect: Rect) -> bool {
    if !app.panels.export_state.edit_crop_in_viewport {
        return false;
    }
    let lang = app.config.language;
    let b = &mut app.panels.export_state.crop_bounds;
    let p_tl = world_to_screen(rect, app.view.pan, app.view.zoom, b[0].min(b[2]), b[1].max(b[3]));
    let p_br = world_to_screen(rect, app.view.pan, app.view.zoom, b[0].max(b[2]), b[1].min(b[3]));
    let crop_rect = Rect::from_min_max(p_tl, p_br);

    let painter = ui.painter().with_clip_rect(rect);
    let accent = Color32::from_rgb(246, 186, 66);
    painter.rect_filled(crop_rect, 0.0, Color32::from_rgba_unmultiplied(246, 186, 66, 22));
    painter.rect_stroke(crop_rect, 0.0, Stroke::new(1.8_f32, accent), StrokeKind::Inside);

    let corners = [
        (0u8, crop_rect.left_top()),
        (1u8, crop_rect.right_top()),
        (2u8, crop_rect.right_bottom()),
        (3u8, crop_rect.left_bottom()),
    ];
    let mut consumed = false;
    for (ci, pos) in corners {
        let handle = Rect::from_center_size(pos, Vec2::splat(12.0));
        let resp = ui.interact(handle, egui::Id::new(("export_crop_corner", ci)), Sense::drag());
        painter.rect_filled(handle.shrink(2.0), 2.0, if resp.hovered() || resp.dragged() { Color32::WHITE } else { accent });
        if resp.dragged()
            && let Some(ptr) = resp.interact_pointer_pos()
        {
            let wp = screen_to_world(rect, app.view.pan, app.view.zoom, ptr);
            let b = &mut app.panels.export_state.crop_bounds;
            match ci {
                0 => { b[0] = wp.x.round(); b[3] = wp.y.round(); }
                1 => { b[2] = wp.x.round(); b[3] = wp.y.round(); }
                2 => { b[2] = wp.x.round(); b[1] = wp.y.round(); }
                _ => { b[0] = wp.x.round(); b[1] = wp.y.round(); }
            }
            app.panels.export_state.use_crop_bounds = true;
            consumed = true;
        }
    }

    let bw = (app.panels.export_state.crop_bounds[2] - app.panels.export_state.crop_bounds[0]).abs();
    let bh = (app.panels.export_state.crop_bounds[3] - app.panels.export_state.crop_bounds[1]).abs();
    painter.text(
        Pos2::new(crop_rect.left() + 6.0, crop_rect.top() - 4.0),
        Align2::LEFT_BOTTOM,
        format!("Crop {:.0} × {:.0}", bw, bh),
        FontId::proportional(11.0),
        accent,
    );

    // 顶部居中操作浮条：确认返回导出中心或退出编辑
    egui::Area::new(egui::Id::new("seric_crop_box_hud"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(rect.center().x - 148.0, rect.top() + 34.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::palette().bg_subpanel)
                .stroke(Stroke::new(1.2_f32, accent))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(lang.text("拖拽四角调整导出裁剪框", "Drag corners to set crop box")).size(11.5).color(accent));
                        if ui.small_button(lang.text("返回导出中心", "Back to Export")).clicked() {
                            app.panels.export_state.edit_crop_in_viewport = false;
                            app.panels.export_state.use_crop_bounds = true;
                            app.panels.show_export_window = true;
                        }
                        if ui.small_button("×").clicked() {
                            app.panels.export_state.edit_crop_in_viewport = false;
                        }
                    });
                });
        });

    consumed
}

fn choose_ruler_step(zoom: f32) -> f32 {
    let raw = 60.0 / zoom.max(0.05);
    for step in [10.0_f32, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0, 1000.0] {
        if step >= raw {
            return step;
        }
    }
    1000.0
}
