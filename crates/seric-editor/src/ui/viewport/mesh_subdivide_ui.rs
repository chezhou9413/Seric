// 视口 Blender 风格交互式细分/重建图像网格：实时线框预览、滚轮与键盘直输行列密度、左键/Enter 确认、右键/Esc 取消

use super::world_to_screen;
use crate::app::SericApp;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke};
use seric_core::{Affine2D, Attachment, Vec2 as CoreVec2};

const MIN_GRID: usize = 2;
const MAX_GRID: usize = 24;

// 处理交互细分网格预览期间的滚轮、键盘数字输入与确认/取消（返回 true 表示已接管视口输入）
pub(super) fn handle_mesh_subdivide_interaction(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) -> bool {
    if app.view.mesh_subdivide.is_none() {
        return false;
    }

    // 中键拖拽平移画布；滚轮专用于调节网格密度
    if response.dragged_by(egui::PointerButton::Middle) {
        app.view.pan += response.drag_delta();
    }

    let wants_kb = ui.ctx().wants_keyboard_input();
    let (
        esc,
        confirm_key,
        step_delta,
        typed_digit,
        backspace,
        shift_held,
        ctrl_held,
        wheel_lines,
        wheel_points,
        primary_pressed,
        latest_pos,
    ) = ui.input(|i| {
        let mut delta = 0i32;
        let mut digit: Option<char> = None;
        let mut lines = 0i32;
        let mut points = 0.0f32;
        let in_rect = i.pointer.latest_pos().is_some_and(|p| rect.contains(p));
        if response.hovered() || in_rect {
            for ev in &i.events {
                if let egui::Event::MouseWheel { unit, delta: d, .. } = *ev
                    && d.y.abs() > 1e-4
                {
                    match unit {
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                            lines += if d.y > 0.0 { 1 } else { -1 };
                        }
                        egui::MouseWheelUnit::Point => points += d.y,
                    }
                }
            }
        }
        if !wants_kb {
            if i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::Equals) {
                delta += 1;
            }
            if i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::Minus) {
                delta -= 1;
            }
            for (key, ch) in [
                (egui::Key::Num0, '0'),
                (egui::Key::Num1, '1'),
                (egui::Key::Num2, '2'),
                (egui::Key::Num3, '3'),
                (egui::Key::Num4, '4'),
                (egui::Key::Num5, '5'),
                (egui::Key::Num6, '6'),
                (egui::Key::Num7, '7'),
                (egui::Key::Num8, '8'),
                (egui::Key::Num9, '9'),
            ] {
                if !i.modifiers.ctrl && !i.modifiers.command && !i.modifiers.alt && i.key_pressed(key) {
                    digit = Some(ch);
                    break;
                }
            }
        }
        (
            i.key_pressed(egui::Key::Escape),
            !wants_kb && (i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)),
            delta,
            digit,
            !wants_kb && i.key_pressed(egui::Key::Backspace),
            i.modifiers.shift,
            i.modifiers.ctrl || i.modifiers.command,
            lines,
            points,
            i.pointer.primary_pressed(),
            i.pointer.latest_pos(),
        )
    });

    if esc || response.secondary_clicked() {
        app.cancel_mesh_subdivide();
        return true;
    }
    if confirm_key {
        app.commit_mesh_subdivide();
        return true;
    }

    let mut changed = false;
    if let Some(draft) = app.view.mesh_subdivide.as_mut() {
        let mut wheel_step = wheel_lines;
        if wheel_points.abs() > 1e-4 {
            draft.scroll_accum += wheel_points;
            while draft.scroll_accum >= 24.0 {
                wheel_step += 1;
                draft.scroll_accum -= 24.0;
            }
            while draft.scroll_accum <= -24.0 {
                wheel_step -= 1;
                draft.scroll_accum += 24.0;
            }
        }
        let total = step_delta + wheel_step;
        if total != 0 {
            if shift_held && !ctrl_held {
                // Shift+滚轮仅调行数
                draft.lock_square = false;
                draft.rows = (draft.rows as i32 + total).clamp(MIN_GRID as i32, MAX_GRID as i32) as usize;
            } else if ctrl_held && !shift_held {
                // Ctrl+滚轮仅调列数
                draft.lock_square = false;
                draft.cols = (draft.cols as i32 + total).clamp(MIN_GRID as i32, MAX_GRID as i32) as usize;
            } else {
                draft.cols = (draft.cols as i32 + total).clamp(MIN_GRID as i32, MAX_GRID as i32) as usize;
                if draft.lock_square {
                    draft.rows = draft.cols;
                } else {
                    draft.rows = (draft.rows as i32 + total).clamp(MIN_GRID as i32, MAX_GRID as i32) as usize;
                }
            }
            draft.digit_buffer.clear();
            changed = true;
        }
        if let Some(ch) = typed_digit {
            if draft.digit_buffer.len() >= 2 {
                draft.digit_buffer.clear();
            }
            draft.digit_buffer.push(ch);
            if let Ok(val) = draft.digit_buffer.parse::<usize>()
                && val >= MIN_GRID
            {
                let v = val.min(MAX_GRID);
                draft.cols = v;
                draft.rows = v;
                draft.lock_square = true;
                changed = true;
            }
        } else if backspace && !draft.digit_buffer.is_empty() {
            draft.digit_buffer.pop();
            if let Ok(val) = draft.digit_buffer.parse::<usize>() {
                let v = val.clamp(MIN_GRID, MAX_GRID);
                draft.cols = v;
                draft.rows = v;
                changed = true;
            }
        }
    }
    if changed && let Some(draft) = &app.view.mesh_subdivide {
        let vc = (draft.cols + 1) * (draft.rows + 1);
        let tc = draft.cols * draft.rows * 2;
        app.status_message = format!(
            "网格细分预览：{}×{}（{vc} 顶点 / {tc} 面）— 滚轮调密度（Shift 行 / Ctrl 列），左键/Enter 确认",
            draft.cols, draft.rows
        );
    }

    if primary_pressed
        && !wants_kb
        && response.hovered()
        && latest_pos.is_some_and(|p| rect.contains(p))
    {
        app.commit_mesh_subdivide();
    }
    true
}

// 在视口图像上实时绘制 cols × rows 网格切分预览线与交点
pub(super) fn draw_mesh_subdivide_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
) {
    let Some(draft) = &app.view.mesh_subdivide else {
        return;
    };
    let Some((frame_world, x0, x1, y0, y1)) = slot_grid_preview_frame(app, draft.slot_idx) else {
        return;
    };
    let cols = draft.cols.clamp(MIN_GRID, MAX_GRID);
    let rows = draft.rows.clamp(MIN_GRID, MAX_GRID);
    let line_col = Color32::from_rgb(66, 226, 206);
    let inner_col = Color32::from_rgba_unmultiplied(66, 226, 206, 195);
    let diag_col = Color32::from_rgba_unmultiplied(66, 226, 206, 70);

    let to_scr = |lx: f32, ly: f32| {
        let wp = frame_world.transform_point(CoreVec2::new(lx, ly));
        world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y)
    };

    // 绘制内部三角对角虚线提示
    for c in 0..cols {
        let xa = x0 + (x1 - x0) * (c as f32 / cols as f32);
        let xb = x0 + (x1 - x0) * ((c + 1) as f32 / cols as f32);
        for r in 0..rows {
            let ya = y0 + (y1 - y0) * (r as f32 / rows as f32);
            let yb = y0 + (y1 - y0) * ((r + 1) as f32 / rows as f32);
            painter.line_segment([to_scr(xa, ya), to_scr(xb, yb)], Stroke::new(0.8_f32, diag_col));
        }
    }
    // 竖线
    for c in 0..=cols {
        let x = x0 + (x1 - x0) * (c as f32 / cols as f32);
        let stroke = if c == 0 || c == cols {
            Stroke::new(1.6_f32, line_col)
        } else {
            Stroke::new(1.1_f32, inner_col)
        };
        painter.line_segment([to_scr(x, y0), to_scr(x, y1)], stroke);
    }
    // 横线
    for r in 0..=rows {
        let y = y0 + (y1 - y0) * (r as f32 / rows as f32);
        let stroke = if r == 0 || r == rows {
            Stroke::new(1.6_f32, line_col)
        } else {
            Stroke::new(1.1_f32, inner_col)
        };
        painter.line_segment([to_scr(x0, y), to_scr(x1, y)], stroke);
    }
    // 网格交点
    if (cols + 1) * (rows + 1) <= 225 {
        for c in 0..=cols {
            let x = x0 + (x1 - x0) * (c as f32 / cols as f32);
            for r in 0..=rows {
                let y = y0 + (y1 - y0) * (r as f32 / rows as f32);
                painter.circle_filled(to_scr(x, y), 2.3, Color32::WHITE);
            }
        }
    }

    let top_mid = to_scr((x0 + x1) * 0.5, y1);
    let vc = (cols + 1) * (rows + 1);
    let tc = cols * rows * 2;
    let tag = format!("网格：{cols}×{rows}（{vc} 点 / {tc} 面）");
    super::draw_tag_pill(painter, rect, top_mid, tag, line_col);
}

// 视口顶部悬浮网格细分控制条（支持直接输入列/行、方阵锁、描边切换、1→4 加密与确定/取消）
pub(super) fn show_mesh_subdivide_hud(app: &mut SericApp, ui: &egui::Ui, rect: Rect) {
    let Some(snap) = app.view.mesh_subdivide.clone() else {
        return;
    };
    let lang = app.config.language;
    let is_region = matches!(app.document.attachment(snap.slot_idx), Some(Attachment::Region(_)));
    let is_mesh = matches!(app.document.attachment(snap.slot_idx), Some(Attachment::Mesh(_)));
    let accent = theme::MODE_MESH_EDIT;
    let mut cols = snap.cols;
    let mut rows = snap.rows;
    let mut lock_sq = snap.lock_square;
    let mut trace_alpha = snap.trace_alpha;
    let mut do_commit = false;
    let mut do_cancel = false;
    let mut do_quad_subdiv = false;

    egui::Area::new(egui::Id::new("seric_mesh_subdivide_hud"))
        .fixed_pos(Pos2::new(
            (rect.center().x - 290.0).max(rect.left() + 12.0),
            rect.top() + 44.0,
        ))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(22, 28, 34, 240))
                .stroke(Stroke::new(1.2_f32, accent))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(
                            egui::RichText::new(lang.text("网格细分", "Mesh Grid"))
                                .size(11.5)
                                .strong()
                                .color(theme::ink_color(Color32::from_rgb(122, 238, 222))),
                        );
                        let dc = ui.add(
                            egui::DragValue::new(&mut cols)
                                .range(MIN_GRID..=MAX_GRID)
                                .speed(0.15)
                                .prefix(lang.text("列 ", "C ")),
                        );
                        if dc.changed() && lock_sq {
                            rows = cols;
                        }
                        if dc.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            do_commit = true;
                        }
                        let dr = ui.add(
                            egui::DragValue::new(&mut rows)
                                .range(MIN_GRID..=MAX_GRID)
                                .speed(0.15)
                                .prefix(lang.text("行 ", "R ")),
                        );
                        if dr.changed() && lock_sq {
                            cols = rows;
                        }
                        if dr.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            do_commit = true;
                        }
                        ui.checkbox(&mut lock_sq, lang.text("方阵", "Square"));
                        if is_region {
                            ui.checkbox(&mut trace_alpha, lang.text("描边", "Trace"));
                        }
                        if is_mesh
                            && ui
                                .small_button(lang.text("1→4加密", "1→4"))
                                .on_hover_text(lang.text("保留现有自定义轮廓直接把每个三角一分为四", "Subdivide existing triangles 1->4"))
                                .clicked()
                        {
                            do_quad_subdiv = true;
                        }
                        ui.separator();
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(lang.text("确定", "Confirm"))
                                        .size(11.0)
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(36, 156, 138))
                                .small(),
                            )
                            .clicked()
                        {
                            do_commit = true;
                        }
                        if ui.small_button(lang.text("取消", "Cancel")).clicked() {
                            do_cancel = true;
                        }
                    });
                });
        });

    if let Some(draft) = app.view.mesh_subdivide.as_mut() {
        draft.cols = cols.clamp(MIN_GRID, MAX_GRID);
        draft.rows = rows.clamp(MIN_GRID, MAX_GRID);
        draft.lock_square = lock_sq;
        draft.trace_alpha = trace_alpha;
    }
    if do_cancel {
        app.cancel_mesh_subdivide();
    } else if do_quad_subdiv {
        let slot_idx = snap.slot_idx;
        app.view.mesh_subdivide = None;
        app.selection.selected_slot = Some(slot_idx);
        app.subdivide_selected_mesh();
    } else if do_commit {
        app.commit_mesh_subdivide();
    }
}

fn slot_grid_preview_frame(app: &SericApp, slot_idx: usize) -> Option<(Affine2D, f32, f32, f32, f32)> {
    let slot = app.document.skeleton.slots.get(slot_idx)?;
    let bone_w = app
        .document
        .instance
        .world_transforms
        .get(slot.bone_index)
        .copied()
        .unwrap_or(Affine2D::IDENTITY);
    match app.document.attachment(slot_idx)? {
        Attachment::Region(r) => {
            let rw = bone_w.mul(Affine2D::from_trs(r.x, r.y, r.rotation, 1.0, 1.0));
            let hw = r.width * 0.5;
            let hh = r.height * 0.5;
            Some((rw, -hw, hw, -hh, hh))
        }
        Attachment::Mesh(m) if !m.vertices.is_empty() => {
            let (mut min_x, mut max_x, mut min_y, mut max_y) =
                (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
            for v in &m.vertices {
                min_x = min_x.min(v.x);
                max_x = max_x.max(v.x);
                min_y = min_y.min(v.y);
                max_y = max_y.max(v.y);
            }
            Some((bone_w, min_x, max_x, min_y, max_y))
        }
        _ => None,
    }
}
