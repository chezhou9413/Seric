// 视口 Blender 风格交互式细分骨骼：滚轮增减、键盘直输段数或 HUD 输入框调整，左键/Enter 确认，右键/Esc 取消

use super::world_to_screen;
use crate::app::SericApp;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Shape, Stroke};
use seric_core::Vec2 as CoreVec2;

const MIN_SEGMENTS: usize = 2;
const MAX_SEGMENTS: usize = 24;

// 处理细分骨骼预览期间的滚轮、键盘数字输入与确认/取消交互（返回 true 表示接管视口输入）
pub(super) fn handle_bone_subdivide_interaction(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
) -> bool {
    if app.view.bone_subdivide.is_none() {
        return false;
    }

    // 中键拖拽仍允许平移画布观察切分点；滚轮专用于调整细分段数
    if response.dragged_by(egui::PointerButton::Middle) {
        app.view.pan += response.drag_delta();
    }

    let wants_kb = ui.ctx().wants_keyboard_input();
    let (esc, confirm_key, step_delta, typed_digit, backspace, wheel_lines, wheel_points, primary_pressed, latest_pos) =
        ui.input(|i| {
            let mut delta = 0i32;
            let mut digit: Option<char> = None;
            let mut lines = 0i32;
            let mut points = 0.0f32;
            let in_rect = i.pointer.latest_pos().is_some_and(|p| rect.contains(p));
            if response.hovered() || in_rect {
                for ev in &i.events {
                    if let egui::Event::MouseWheel { unit, delta: d, .. } = *ev {
                        if d.y.abs() > 1e-4 {
                            match unit {
                                egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                                    lines += if d.y > 0.0 { 1 } else { -1 };
                                }
                                egui::MouseWheelUnit::Point => {
                                    points += d.y;
                                }
                            }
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
                    if !i.modifiers.ctrl && !i.modifiers.alt && i.key_pressed(key) {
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
                lines,
                points,
                i.pointer.primary_pressed(),
                i.pointer.latest_pos(),
            )
        });

    if esc || response.secondary_clicked() {
        app.cancel_bone_subdivide();
        return true;
    }
    if confirm_key {
        app.commit_bone_subdivide();
        return true;
    }

    let mut changed = false;
    if let Some(draft) = app.view.bone_subdivide.as_mut() {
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
        let total_delta = step_delta + wheel_step;
        if total_delta != 0 {
            let next = (draft.segments as i32 + total_delta)
                .clamp(MIN_SEGMENTS as i32, MAX_SEGMENTS as i32) as usize;
            if next != draft.segments {
                draft.segments = next;
                draft.digit_buffer.clear();
                changed = true;
            }
        }
        if let Some(ch) = typed_digit {
            if draft.digit_buffer.len() >= 2 {
                draft.digit_buffer.clear();
            }
            draft.digit_buffer.push(ch);
            if let Ok(val) = draft.digit_buffer.parse::<usize>()
                && val >= MIN_SEGMENTS
            {
                draft.segments = val.min(MAX_SEGMENTS);
                changed = true;
            }
        } else if backspace && !draft.digit_buffer.is_empty() {
            draft.digit_buffer.pop();
            if let Ok(val) = draft.digit_buffer.parse::<usize>() {
                draft.segments = val.clamp(MIN_SEGMENTS, MAX_SEGMENTS);
                changed = true;
            }
        }
    }
    if changed && let Some(draft) = &app.view.bone_subdivide {
        app.status_message = format!(
            "细分骨骼（{} 段）— 滚轮 / 输入数字调整段数，左键或 Enter 确认，右键或 Esc 取消",
            draft.segments
        );
    }

    // 仅在点击画布区域（非悬浮 HUD 控件）时确认提交
    if primary_pressed
        && !wants_kb
        && response.hovered()
        && latest_pos.is_some_and(|p| rect.contains(p))
    {
        app.commit_bone_subdivide();
    }
    true
}

// 在视口绘制待细分骨骼的分段菱形预览、切割关节点与段数标签
pub(super) fn draw_bone_subdivide_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
) {
    let Some(draft) = &app.view.bone_subdivide else {
        return;
    };
    let n = draft.segments.clamp(MIN_SEGMENTS, MAX_SEGMENTS);
    let worlds = app.compute_setup_worlds();
    let accent = theme::palette().accent_warm;
    let cut_col = Color32::from_rgb(76, 224, 210);

    for (idx_pos, &bi) in draft.targets.iter().enumerate() {
        let Some(bone) = app.document.skeleton.bones.get(bi) else {
            continue;
        };
        let Some(&w) = worlds.get(bi) else {
            continue;
        };
        let seg_len = bone.length / n as f32;
        if seg_len < 0.5 {
            continue;
        }
        for k in 0..n {
            let p0 = w.transform_point(CoreVec2::new(k as f32 * seg_len, 0.0));
            let p1 = w.transform_point(CoreVec2::new((k + 1) as f32 * seg_len, 0.0));
            let s0 = world_to_screen(rect, app.view.pan, app.view.zoom, p0.x, p0.y);
            let s1 = world_to_screen(rect, app.view.pan, app.view.zoom, p1.x, p1.y);
            let dir = s1 - s0;
            let scr_len = dir.length().max(1.0);
            let ux = dir / scr_len;
            let perp = egui::vec2(-ux.y, ux.x);
            let half_w = (scr_len * 0.16).clamp(3.5, 10.0);
            let shoulder = s0 + ux * (scr_len * 0.22).min(14.0);
            let poly = vec![s0, shoulder + perp * half_w, s1, shoulder - perp * half_w];
            painter.add(Shape::convex_polygon(
                poly,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 72),
                Stroke::new(1.6_f32, accent),
            ));
        }
        // 高亮内部分割关节点
        for k in 1..n {
            let cut_w = w.transform_point(CoreVec2::new(k as f32 * seg_len, 0.0));
            let cut_s = world_to_screen(rect, app.view.pan, app.view.zoom, cut_w.x, cut_w.y);
            painter.circle_filled(cut_s, 4.2, cut_col);
            painter.circle_stroke(cut_s, 5.8, Stroke::new(1.4_f32, Color32::WHITE));
        }
        if idx_pos == 0 {
            let mid_w = w.transform_point(CoreVec2::new(bone.length * 0.5, 0.0));
            let mid_s = world_to_screen(rect, app.view.pan, app.view.zoom, mid_w.x, mid_w.y);
            let label = format!("细分：{n} 段（{seg_len:.1} px/段）");
            super::draw_tag_pill(painter, rect, mid_s, label, cut_col);
        }
    }
}

// 视口顶部悬浮细分控制条（支持直接输入段数、+/- 微调、确定与取消）
pub(super) fn show_bone_subdivide_hud(app: &mut SericApp, ui: &egui::Ui, rect: Rect) {
    let Some(cur_segments) = app.view.bone_subdivide.as_ref().map(|d| d.segments) else {
        return;
    };
    let lang = app.config.language;
    let accent = theme::palette().accent_warm;
    let mut seg = cur_segments;
    let mut do_commit = false;
    let mut do_cancel = false;

    egui::Area::new(egui::Id::new("seric_bone_subdivide_hud"))
        .fixed_pos(Pos2::new((rect.center().x - 235.0).max(rect.left() + 12.0), rect.top() + 44.0))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(24, 28, 36, 238))
                .stroke(Stroke::new(1.2_f32, accent))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            egui::RichText::new(lang.text("细分骨骼", "Subdivide Bone"))
                                .size(11.5)
                                .strong()
                                .color(theme::ink_color(Color32::from_rgb(255, 226, 168))),
                        );
                        if ui.small_button("−").clicked() && seg > MIN_SEGMENTS {
                            seg -= 1;
                        }
                        let dv_resp = ui.add(
                            egui::DragValue::new(&mut seg)
                                .range(MIN_SEGMENTS..=MAX_SEGMENTS)
                                .speed(0.15)
                                .suffix(lang.text(" 段", " seg")),
                        );
                        if dv_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            do_commit = true;
                        }
                        if ui.small_button("+").clicked() && seg < MAX_SEGMENTS {
                            seg += 1;
                        }
                        ui.separator();
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(lang.text("确定", "Confirm"))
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
                        if ui.small_button(lang.text("取消", "Cancel")).clicked() {
                            do_cancel = true;
                        }
                        ui.label(
                            egui::RichText::new(lang.text("滚轮 / 输数字 · 左键确认", "Wheel / Type · LMB"))
                                .size(10.5)
                                .color(theme::palette().text_muted),
                        );
                    });
                });
        });

    if seg != cur_segments && let Some(draft) = app.view.bone_subdivide.as_mut() {
        draft.segments = seg.clamp(MIN_SEGMENTS, MAX_SEGMENTS);
        draft.digit_buffer.clear();
    }
    if do_cancel {
        app.cancel_bone_subdivide();
    } else if do_commit {
        app.commit_bone_subdivide();
    }
}
