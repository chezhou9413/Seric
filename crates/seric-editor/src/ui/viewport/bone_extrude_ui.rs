// 视口 Blender 风格交互式挤出骨骼：支持 X/Y 锁轴、Shift 15° 吸附、滚轮/直输骨长、左键/Enter 连续挤出、右键/Esc 结束

use super::draw_util::draw_dashed_line;
use super::{screen_to_world, world_to_screen};
use crate::app::{AxisConstraint, SericApp};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Shape, Stroke};
use seric_core::Vec2 as CoreVec2;

// 根据光标、X/Y 锁轴、Shift 15° 吸附与锁定骨长计算最终预览末端世界坐标
fn compute_extrude_tip(
    origin: CoreVec2,
    cursor_world: Option<CoreVec2>,
    fallback_dir: CoreVec2,
    axis: AxisConstraint,
    locked_length: Option<f32>,
    snap_15deg: bool,
) -> Option<(CoreVec2, CoreVec2, f32, f32)> {
    let mut delta = cursor_world
        .map(|w| CoreVec2::new(w.x - origin.x, w.y - origin.y))
        .unwrap_or(CoreVec2::ZERO);
    match axis {
        AxisConstraint::X => delta.y = 0.0,
        AxisConstraint::Y => delta.x = 0.0,
        AxisConstraint::None => {}
    }
    let raw_len = delta.length();
    let dir = if raw_len >= 2.0 {
        CoreVec2::new(delta.x / raw_len, delta.y / raw_len)
    } else {
        match axis {
            AxisConstraint::X => CoreVec2::new(if fallback_dir.x < 0.0 { -1.0 } else { 1.0 }, 0.0),
            AxisConstraint::Y => CoreVec2::new(0.0, if fallback_dir.y < 0.0 { -1.0 } else { 1.0 }),
            AxisConstraint::None => fallback_dir,
        }
    };
    let len = locked_length.unwrap_or(raw_len);
    if len < 3.0 {
        return None;
    }
    let raw_deg = dir.y.atan2(dir.x).to_degrees();
    let eff_deg = if snap_15deg && axis == AxisConstraint::None {
        (raw_deg / 15.0).round() * 15.0
    } else {
        raw_deg
    };
    let rad = eff_deg.to_radians();
    let eff_dir = CoreVec2::new(rad.cos(), rad.sin());
    let tip = CoreVec2::new(origin.x + eff_dir.x * len, origin.y + eff_dir.y * len);
    Some((tip, eff_dir, len, eff_deg))
}

// 处理画布挤出骨骼期间的鼠标、滚轮、锁轴与数字输入（返回 true 表示已接管视口输入）
pub(super) fn handle_bone_extrude_interaction(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) -> bool {
    if app.view.bone_extrude.is_none() {
        return false;
    }

    // 中键拖拽仍允许平移画布；滚轮专用于微调骨长
    if response.dragged_by(egui::PointerButton::Middle) {
        app.view.pan += response.drag_delta();
    }

    let wants_kb = ui.ctx().wants_keyboard_input();
    let (
        esc,
        enter,
        undo_key,
        shift_held,
        key_x,
        key_y,
        backspace,
        typed_chars,
        wheel_lines,
        wheel_points,
        primary_pressed,
        latest_pos,
    ) = ui.input(|i| {
        let mut chars: Vec<char> = Vec::new();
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
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = *ev
                    && !modifiers.ctrl
                    && !modifiers.command
                    && !modifiers.alt
                {
                    let ch = match key {
                        egui::Key::Num0 => Some('0'),
                        egui::Key::Num1 => Some('1'),
                        egui::Key::Num2 => Some('2'),
                        egui::Key::Num3 => Some('3'),
                        egui::Key::Num4 => Some('4'),
                        egui::Key::Num5 => Some('5'),
                        egui::Key::Num6 => Some('6'),
                        egui::Key::Num7 => Some('7'),
                        egui::Key::Num8 => Some('8'),
                        egui::Key::Num9 => Some('9'),
                        egui::Key::Period => Some('.'),
                        _ => None,
                    };
                    if let Some(c) = ch {
                        chars.push(c);
                    }
                }
            }
        }
        let plain = !wants_kb && !i.modifiers.ctrl && !i.modifiers.command && !i.modifiers.alt;
        (
            i.key_pressed(egui::Key::Escape),
            !wants_kb && (i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)),
            !wants_kb && (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::Z),
            i.modifiers.shift,
            plain && i.key_pressed(egui::Key::X),
            plain && i.key_pressed(egui::Key::Y),
            !wants_kb && i.key_pressed(egui::Key::Backspace),
            chars,
            lines,
            points,
            i.pointer.primary_pressed(),
            i.pointer.latest_pos(),
        )
    });

    if esc || response.secondary_clicked() {
        app.cancel_bone_extrude();
        return true;
    }
    if undo_key {
        app.cancel_bone_extrude();
        app.undo();
        return true;
    }

    let cursor_world = latest_pos
        .filter(|p| rect.contains(*p))
        .map(|p| screen_to_world(rect, app.view.pan, app.view.zoom, p));

    let mut commit_tip: Option<CoreVec2> = None;
    if let Some(draft) = app.view.bone_extrude.as_mut() {
        if key_x {
            draft.axis = if draft.axis == AxisConstraint::X {
                AxisConstraint::None
            } else {
                AxisConstraint::X
            };
        } else if key_y {
            draft.axis = if draft.axis == AxisConstraint::Y {
                AxisConstraint::None
            } else {
                AxisConstraint::Y
            };
        }

        // 处理直输数字骨长
        for ch in typed_chars {
            if ch == '.' {
                if !draft.length_input.contains('.') {
                    if draft.length_input.is_empty() {
                        draft.length_input.push('0');
                    }
                    draft.length_input.push('.');
                }
            } else if draft.length_input.len() < 6 {
                draft.length_input.push(ch);
            }
            if let Ok(v) = draft.length_input.parse::<f32>()
                && v.is_finite()
                && v >= 4.0
            {
                draft.locked_length = Some(v.clamp(4.0, 500.0));
            }
        }
        if backspace {
            draft.length_input.pop();
            if draft.length_input.is_empty() {
                draft.locked_length = None;
            } else if let Ok(v) = draft.length_input.parse::<f32>()
                && v.is_finite()
            {
                draft.locked_length = Some(v.clamp(4.0, 500.0));
            }
        }

        // 鼠标滚轮微调骨长（首次滚轮以当前预览长度为起点）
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
        if wheel_step != 0 {
            let base = draft.locked_length.unwrap_or_else(|| {
                cursor_world
                    .map(|w| {
                        let d = CoreVec2::new(w.x - draft.origin_world.x, w.y - draft.origin_world.y);
                        d.length().clamp(10.0, 500.0)
                    })
                    .unwrap_or(50.0)
            });
            let step = if shift_held { 1.0 } else { 5.0 };
            let next = (((base / step).round() + wheel_step as f32) * step).clamp(4.0, 500.0);
            draft.locked_length = Some(next);
            draft.length_input = format!("{next:.0}");
        }

        if let Some((tip, dir, _, _)) = compute_extrude_tip(
            draft.origin_world,
            cursor_world,
            draft.last_world_dir,
            draft.axis,
            draft.locked_length,
            shift_held,
        ) {
            draft.last_world_dir = dir;
            let click_canvas = primary_pressed
                && !wants_kb
                && response.hovered()
                && latest_pos.is_some_and(|p| rect.contains(p));
            if click_canvas || enter {
                commit_tip = Some(tip);
            }
        }
    }

    if let Some(tip) = commit_tip {
        app.commit_bone_extrude(tip, false);
    }
    true
}

// 在视口绘制待挤出骨骼的菱形预览、轴向引导线与长度/角度读数
pub(super) fn draw_bone_extrude_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hover_pos: Option<Pos2>,
    ui: &egui::Ui,
) {
    let Some(draft) = &app.view.bone_extrude else {
        return;
    };
    let origin_scr = world_to_screen(
        rect,
        app.view.pan,
        app.view.zoom,
        draft.origin_world.x,
        draft.origin_world.y,
    );
    let accent = theme::palette().accent_warm;

    // X / Y 锁轴引导线
    match draft.axis {
        AxisConstraint::X => draw_dashed_line(
            painter,
            Pos2::new(rect.left(), origin_scr.y),
            Pos2::new(rect.right(), origin_scr.y),
            Stroke::new(1.3_f32, theme::AXIS_X),
            6.0,
            4.0,
        ),
        AxisConstraint::Y => draw_dashed_line(
            painter,
            Pos2::new(origin_scr.x, rect.top()),
            Pos2::new(origin_scr.x, rect.bottom()),
            Stroke::new(1.3_f32, theme::AXIS_Y),
            6.0,
            4.0,
        ),
        AxisConstraint::None => {}
    }

    painter.circle_filled(origin_scr, 5.0, accent);
    painter.circle_stroke(origin_scr, 7.5, Stroke::new(1.5_f32, Color32::WHITE));

    let shift_held = ui.input(|i| i.modifiers.shift);
    let cursor_world = hover_pos
        .filter(|p| rect.contains(*p))
        .map(|p| screen_to_world(rect, app.view.pan, app.view.zoom, p));
    if let Some((tip_world, _, dist, eff_deg)) = compute_extrude_tip(
        draft.origin_world,
        cursor_world,
        draft.last_world_dir,
        draft.axis,
        draft.locked_length,
        shift_held,
    ) {
        let tip_scr = world_to_screen(rect, app.view.pan, app.view.zoom, tip_world.x, tip_world.y);
        let dir = tip_scr - origin_scr;
        let scr_len = dir.length().max(1.0);
        let ux = dir / scr_len;
        let perp = egui::vec2(-ux.y, ux.x);
        let half_w = (scr_len * 0.14).clamp(4.0, 11.0);
        let shoulder = origin_scr + ux * (scr_len * 0.2).min(18.0);
        let poly = vec![
            origin_scr,
            shoulder + perp * half_w,
            tip_scr,
            shoulder - perp * half_w,
        ];
        painter.add(Shape::convex_polygon(
            poly,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 88),
            Stroke::new(1.8_f32, accent),
        ));
        painter.circle_filled(tip_scr, 3.8, Color32::WHITE);

        let lock_tag = if draft.locked_length.is_some() { " [定长]" } else { "" };
        let snap_tag = if shift_held && draft.axis == AxisConstraint::None {
            " [15°]"
        } else {
            ""
        };
        let badge = format!("{dist:.0} px{lock_tag} · {eff_deg:.1}°{snap_tag}");
        super::draw_tag_pill(painter, rect, tip_scr, badge, accent);
    }
}

// 视口顶部悬浮挤出骨骼控制条（支持直接输入/拖动骨长、切换 X/Y 锁轴、确定与结束）
pub(super) fn show_bone_extrude_hud(app: &mut SericApp, ui: &egui::Ui, rect: Rect) {
    let Some(draft_snap) = app.view.bone_extrude.clone() else {
        return;
    };
    let lang = app.config.language;
    let accent = theme::palette().accent_warm;
    let mut len_val = draft_snap.locked_length.unwrap_or(50.0);
    let mut len_edited = false;
    let mut clear_lock = false;
    let mut next_axis = draft_snap.axis;
    let mut do_commit = false;
    let mut do_cancel = false;

    egui::Area::new(egui::Id::new("seric_bone_extrude_hud"))
        .fixed_pos(Pos2::new(
            (rect.center().x - 270.0).max(rect.left() + 12.0),
            rect.top() + 44.0,
        ))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(24, 28, 36, 238))
                .stroke(Stroke::new(1.2_f32, accent))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(
                            egui::RichText::new(lang.text("挤出骨骼", "Extrude"))
                                .size(11.5)
                                .strong()
                                .color(theme::ink_color(Color32::from_rgb(255, 226, 168))),
                        );
                        let dv = ui.add(
                            egui::DragValue::new(&mut len_val)
                                .range(4.0..=500.0)
                                .speed(1.0)
                                .suffix(" px"),
                        );
                        if dv.changed() {
                            len_edited = true;
                        }
                        if dv.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            len_edited = true;
                            do_commit = true;
                        }
                        if draft_snap.locked_length.is_some()
                            && ui
                                .small_button(lang.text("自由长", "Free"))
                                .on_hover_text(lang.text("解除定长，随鼠标自由拉长", "Unlock length"))
                                .clicked()
                        {
                            clear_lock = true;
                        }
                        ui.separator();
                        for (ax, lbl, col) in [
                            (AxisConstraint::X, "X", theme::AXIS_X),
                            (AxisConstraint::Y, "Y", theme::AXIS_Y),
                        ] {
                            let active = next_axis == ax;
                            let btn = egui::Button::new(
                                egui::RichText::new(lbl)
                                    .size(10.5)
                                    .strong()
                                    .color(if active { Color32::WHITE } else { col }),
                            )
                            .fill(if active { col } else { theme::palette().bg_input })
                            .small();
                            if ui.add(btn).clicked() {
                                next_axis = if active { AxisConstraint::None } else { ax };
                            }
                        }
                        ui.separator();
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(lang.text("挤出", "Commit"))
                                        .size(11.0)
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(46, 146, 126))
                                .small(),
                            )
                            .clicked()
                        {
                            do_commit = true;
                        }
                        if ui.small_button(lang.text("结束", "Done")).clicked() {
                            do_cancel = true;
                        }
                    });
                });
        });

    if let Some(draft) = app.view.bone_extrude.as_mut() {
        draft.axis = next_axis;
        if clear_lock {
            draft.locked_length = None;
            draft.length_input.clear();
        } else if len_edited {
            draft.locked_length = Some(len_val.clamp(4.0, 500.0));
            draft.length_input = format!("{len_val:.0}");
        }
    }
    if do_cancel {
        app.cancel_bone_extrude();
    } else if do_commit
        && let Some(draft) = app.view.bone_extrude.clone()
        && let Some((tip, _, _, _)) = compute_extrude_tip(
            draft.origin_world,
            None,
            draft.last_world_dir,
            draft.axis,
            Some(draft.locked_length.unwrap_or(len_val)),
            false,
        )
    {
        app.commit_bone_extrude(tip, false);
    }
}
