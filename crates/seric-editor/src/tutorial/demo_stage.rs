// 步骤卡片内嵌的微型动画示范舞台（纯矢量 60fps 绘制，随 5 套明暗主题与 DPI 自动适配）

use crate::config::i18n::localized;
use super::focus::draw_ghost_cursor;
use crate::ui::theme;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};
use seric_plugin_api::TutorialDemo;
use std::f32::consts::TAU;

// 在步骤卡片中渲染 296×78 矢量操作示范小剧场
pub fn show_demo_stage(ui: &mut egui::Ui, demo: TutorialDemo, shortcut: Option<&str>) {
    let pal = theme::palette();
    let t = ui.ctx().input(|i| i.time) as f32;
    let w = ui.available_width().max(220.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 78.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);

    // 舞台底板与柔和微网格
    let bg = if pal.is_light {
        Color32::from_rgb(236, 239, 245)
    } else {
        Color32::from_rgb(24, 27, 35)
    };
    painter.rect_filled(rect, CornerRadius::same(7), bg);
    let grid_col = if pal.is_light {
        Color32::from_rgba_unmultiplied(120, 132, 152, 26)
    } else {
        Color32::from_rgba_unmultiplied(180, 194, 218, 16)
    };
    let step = 18.0;
    let mut gx = rect.left() + step;
    while gx < rect.right() {
        painter.line_segment(
            [Pos2::new(gx, rect.top()), Pos2::new(gx, rect.bottom())],
            Stroke::new(1.0_f32, grid_col),
        );
        gx += step;
    }
    let mut gy = rect.top() + step;
    while gy < rect.bottom() {
        painter.line_segment(
            [Pos2::new(rect.left(), gy), Pos2::new(rect.right(), gy)],
            Stroke::new(1.0_f32, grid_col),
        );
        gy += step;
    }

    let accent = pal.accent_warm;
    let cyan = Color32::from_rgb(66, 208, 194);
    let pink = Color32::from_rgb(230, 96, 154);
    let blue = Color32::from_rgb(94, 166, 250);
    let muted = pal.text_muted;

    match demo {
        TutorialDemo::ClickTarget => {
            draw_click_target(&painter, rect, accent, pal, t);
        }
        TutorialDemo::PanZoom => {
            draw_pan_zoom(&painter, rect, accent, cyan, t);
        }
        TutorialDemo::SelectBone => {
            draw_select_bone(&painter, rect, accent, muted, pal, t);
        }
        TutorialDemo::AddBone => {
            draw_add_bone(&painter, rect, accent, cyan, t);
        }
        TutorialDemo::Undo => {
            draw_undo(&painter, rect, accent, muted, t);
        }
        TutorialDemo::DragMove => {
            draw_drag_move(&painter, rect, accent, cyan, t);
        }
        TutorialDemo::DragRotate => {
            draw_drag_rotate(&painter, rect, accent, cyan, t);
        }
        TutorialDemo::DragScale => {
            draw_drag_scale(&painter, rect, accent, cyan, t);
        }
        TutorialDemo::ScrubAndKey => {
            draw_scrub_and_key(&painter, rect, accent, blue, t);
        }
        TutorialDemo::PlayAnim => {
            draw_play_anim(&painter, rect, accent, blue, t);
        }
        TutorialDemo::OnionSkin => {
            draw_onion_skin(&painter, rect, accent, cyan, pink, t);
        }
        TutorialDemo::MeshEdit => {
            draw_mesh_edit(&painter, rect, accent, cyan, t);
        }
        TutorialDemo::WireframeToggle => {
            draw_wireframe_toggle(&painter, rect, accent, cyan, t);
        }
        TutorialDemo::WeightPaint => {
            draw_weight_paint(&painter, rect, accent, pink, blue, t);
        }
        TutorialDemo::PhysicsWind => {
            draw_physics_wind(&painter, rect, accent, blue, t);
        }
        TutorialDemo::CreateIk => {
            draw_create_ik(&painter, rect, accent, cyan, t);
        }
    }

    // 左上角微型示范角标，右下角附带按键呼吸提示（如有）
    let tag_bg = Color32::from_rgba_unmultiplied(
        pal.bg_elevated.r(),
        pal.bg_elevated.g(),
        pal.bg_elevated.b(),
        205,
    );
    let title = painter.layout_no_wrap(localized("动画示范").into(), FontId::proportional(9.5), pal.text_muted);
    let tag_r = Rect::from_min_size(rect.min + Vec2::new(6.0, 5.0), title.size() + Vec2::new(10.0, 4.0));
    painter.rect_filled(tag_r, CornerRadius::same(4), tag_bg);
    painter.galley(tag_r.min + Vec2::new(5.0, 2.0), title, pal.text_muted);

    if let Some(sc) = shortcut {
        let short = sc.split('/').next().unwrap_or(sc).trim();
        if !short.is_empty() && short.chars().count() <= 12 {
            let press = ((t * 2.2).sin() * 0.5 + 0.5) > 0.72;
            let kcol = if press { accent } else { pal.text_muted };
            let g = painter.layout_no_wrap(short.to_string(), FontId::monospace(9.5), kcol);
            let ksz = g.size() + Vec2::new(10.0, 4.0);
            let kr = Rect::from_min_size(
                Pos2::new(rect.right() - ksz.x - 6.0, rect.bottom() - ksz.y - 5.0),
                ksz,
            );
            painter.rect_filled(
                kr,
                CornerRadius::same(4),
                if press {
                    with_a(accent, 34)
                } else {
                    tag_bg
                },
            );
            painter.rect_stroke(kr, CornerRadius::same(4), Stroke::new(1.0_f32, kcol), StrokeKind::Inside);
            painter.galley(kr.min + Vec2::new(5.0, 2.0), g, kcol);
        }
    }

    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, pal.border_subtle),
        StrokeKind::Inside,
    );
    ui.ctx().request_repaint();
}

fn draw_click_target(
    p: &egui::Painter,
    rect: Rect,
    accent: Color32,
    pal: theme::LivePalette,
    t: f32,
) {
    let cy = rect.center().y;
    let bar = Rect::from_center_size(Pos2::new(rect.center().x, cy - 2.0), Vec2::new(178.0, 28.0));
    p.rect_filled(bar, CornerRadius::same(6), pal.bg_panel);
    p.rect_stroke(bar, CornerRadius::same(6), Stroke::new(1.0_f32, pal.border_subtle), StrokeKind::Inside);

    let ph = (t * 0.75).fract();
    let clicked = (0.48..0.72).contains(&ph);
    let mut target_c = bar.center();
    for i in 0..4 {
        let bx = bar.left() + 24.0 + i as f32 * 43.0;
        let br = Rect::from_center_size(Pos2::new(bx, bar.center().y), Vec2::new(34.0, 18.0));
        let is_tgt = i == 2;
        let fill = if is_tgt {
            if clicked {
                accent
            } else {
                with_a(accent, 52)
            }
        } else {
            pal.bg_input
        };
        p.rect_filled(br, CornerRadius::same(4), fill);
        if is_tgt {
            target_c = br.center();
            p.rect_stroke(br, CornerRadius::same(4), Stroke::new(1.5_f32, accent), StrokeKind::Inside);
        }
    }
    let mv = ease_out((ph / 0.46).clamp(0.0, 1.0));
    let cur = (target_c + Vec2::new(36.0, 22.0)).lerp(target_c, mv);
    if ph >= 0.48 {
        let rp = ((ph - 0.48) / 0.42).clamp(0.0, 1.0);
        p.circle_stroke(
            target_c,
            5.0 + rp * 18.0,
            Stroke::new(1.6_f32, with_a(accent, ((1.0 - rp) * 210.0) as u8)),
        );
    }
    draw_ghost_cursor(p, cur, clicked, 0.96);
}

fn draw_pan_zoom(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let ph = (t * 0.48).fract();
    let (scale, off) = if ph < 0.5 {
        let u = ph * 2.0;
        (1.0 + (u * TAU).sin() * 0.28, Vec2::ZERO)
    } else {
        let u = (ph - 0.5) * 2.0;
        (1.0, Vec2::new((u * TAU).sin() * 34.0, (u * TAU * 0.5).sin() * 10.0))
    };
    let c = rect.center() + off;
    draw_mini_bone(p, c + Vec2::new(0.0, 14.0 * scale), c + Vec2::new(0.0, -14.0 * scale), accent, 1.0);
    draw_mini_bone(p, c + Vec2::new(0.0, -4.0 * scale), c + Vec2::new(18.0 * scale, -14.0 * scale), cyan, 1.0);
    draw_mini_bone(p, c + Vec2::new(0.0, -4.0 * scale), c + Vec2::new(-18.0 * scale, -14.0 * scale), cyan, 1.0);
    let box_r = Rect::from_center_size(rect.center(), Vec2::new(72.0 * scale, 48.0 * scale));
    p.rect_stroke(box_r, CornerRadius::same(4), Stroke::new(1.2_f32, with_a(cyan, 150)), StrokeKind::Inside);
    if ph >= 0.5 {
        draw_ghost_cursor(p, c + Vec2::new(12.0, 4.0), true, 0.92);
    }
}

fn draw_select_bone(
    p: &egui::Painter,
    rect: Rect,
    accent: Color32,
    muted: Color32,
    pal: theme::LivePalette,
    t: f32,
) {
    let ph = (t * 0.65).fract();
    let sel_second = ph >= 0.45;
    let base = Pos2::new(rect.left() + 86.0, rect.bottom() - 16.0);
    let mid = base + Vec2::new(0.0, -24.0);
    let tip = mid + Vec2::new(22.0, -18.0);
    draw_mini_bone(p, base, mid, if !sel_second { accent } else { muted }, 1.0);
    draw_mini_bone(p, mid, tip, if sel_second { accent } else { muted }, 1.0);

    // 右侧微型大纲条目
    let list_x = rect.center().x + 26.0;
    let mut row2_c = Pos2::ZERO;
    for i in 0..3 {
        let rr = Rect::from_min_size(
            Pos2::new(list_x, rect.top() + 14.0 + i as f32 * 18.0),
            Vec2::new(76.0, 14.0),
        );
        let active = (i == 0 && !sel_second) || (i == 1 && sel_second);
        p.rect_filled(rr, CornerRadius::same(3), if active { with_a(accent, 65) } else { pal.bg_panel });
        p.line_segment(
            [Pos2::new(rr.left() + 8.0 + i as f32 * 6.0, rr.center().y), Pos2::new(rr.right() - 10.0, rr.center().y)],
            Stroke::new(2.0_f32, if active { accent } else { muted }),
        );
        if i == 1 {
            row2_c = rr.center();
        }
    }
    let mv = ease_out((ph / 0.42).clamp(0.0, 1.0));
    let cur = (row2_c + Vec2::new(26.0, 18.0)).lerp(row2_c, mv);
    draw_ghost_cursor(p, cur, (0.42..0.62).contains(&ph), 0.95);
}

fn draw_add_bone(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let ph = (t * 0.6).fract();
    let root = Pos2::new(rect.center().x - 30.0, rect.bottom() - 16.0);
    let mid = root + Vec2::new(26.0, -24.0);
    draw_mini_bone(p, root, mid, cyan, 1.0);
    let grow = ease_out(((ph - 0.38) / 0.35).clamp(0.0, 1.0));
    if grow > 0.01 {
        let tip = mid + Vec2::new(34.0 * grow, -14.0 * grow);
        draw_mini_bone(p, mid, tip, accent, grow);
        if ph < 0.78 {
            p.circle_stroke(tip, 4.0 + grow * 10.0, Stroke::new(1.5_f32, with_a(accent, ((1.0 - grow) * 210.0) as u8)));
        }
    }
    let btn = Pos2::new(rect.left() + 58.0, rect.center().y + 6.0);
    p.circle_filled(btn, 10.0, with_a(accent, if (0.34..0.5).contains(&ph) { 210 } else { 58 }));
    p.text(btn, Align2::CENTER_CENTER, "+", FontId::proportional(13.0), Color32::WHITE);
    let cur = (btn + Vec2::new(22.0, 18.0)).lerp(btn, ease_out((ph / 0.34).clamp(0.0, 1.0)));
    draw_ghost_cursor(p, cur, (0.34..0.52).contains(&ph), 0.94);
}

fn draw_undo(p: &egui::Painter, rect: Rect, accent: Color32, muted: Color32, t: f32) {
    let ph = (t * 0.6).fract();
    let root = Pos2::new(rect.center().x - 28.0, rect.bottom() - 16.0);
    let mid = root + Vec2::new(26.0, -22.0);
    let tip = mid + Vec2::new(34.0, -14.0);
    draw_mini_bone(p, root, mid, muted, 1.0);
    let fade = 1.0 - ease_out(((ph - 0.36) / 0.34).clamp(0.0, 1.0));
    if fade > 0.02 {
        draw_mini_bone(p, mid, tip, accent, fade);
    }
    // 左上角弧形撤回箭头
    let c = Pos2::new(rect.center().x + 48.0, rect.center().y);
    let sweep = ease_out((ph / 0.65).clamp(0.0, 1.0));
    let mut prev = c + Vec2::angled(0.4) * 16.0;
    for i in 1..=12 {
        let a = 0.4 - sweep * 4.2 * (i as f32 / 12.0);
        let next = c + Vec2::angled(a) * 16.0;
        p.line_segment([prev, next], Stroke::new(2.2_f32, accent));
        prev = next;
    }
    p.circle_filled(prev, 3.2, accent);
}

fn draw_drag_move(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let ph = (t * 0.58).fract();
    let drag = ease_in_out(((ph - 0.14) / 0.52).clamp(0.0, 1.0));
    let a = Pos2::new(rect.center().x - 42.0, rect.center().y + 10.0);
    let b = Pos2::new(rect.center().x + 42.0, rect.center().y - 10.0);
    let cur = a.lerp(b, drag);
    draw_mini_bone(p, a, a + Vec2::new(0.0, -24.0), with_a(cyan, 80), 0.5);
    p.line_segment([a, b], Stroke::new(1.5_f32, with_a(accent, 140)));
    draw_mini_bone(p, cur, cur + Vec2::new(0.0, -24.0), accent, 1.0);
    draw_ghost_cursor(p, cur + Vec2::new(3.0, 3.0), ph > 0.14 && ph < 0.72, 0.95);
}

fn draw_drag_rotate(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let ph = (t * 0.56).fract();
    let pivot = Pos2::new(rect.center().x - 8.0, rect.bottom() - 16.0);
    let r = 38.0;
    let base_a = -1.65;
    let sweep = ease_in_out(((ph - 0.12) / 0.56).clamp(0.0, 1.0)) * 1.15;
    p.circle_stroke(pivot, r, Stroke::new(1.2_f32, with_a(cyan, 75)));
    let mut prev = pivot + Vec2::angled(base_a) * r;
    for i in 1..=12 {
        let a = base_a + sweep * (i as f32 / 12.0);
        let next = pivot + Vec2::angled(a) * r;
        p.line_segment([prev, next], Stroke::new(2.2_f32, cyan));
        prev = next;
    }
    let tip = pivot + Vec2::angled(base_a + sweep) * (r - 4.0);
    draw_mini_bone(p, pivot, tip, accent, 1.0);
    draw_ghost_cursor(p, prev + Vec2::new(2.0, 2.0), ph > 0.12 && ph < 0.74, 0.95);
}

fn draw_drag_scale(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let ph = (t * 0.58).fract();
    let drag = ease_in_out(((ph - 0.12) / 0.54).clamp(0.0, 1.0));
    let pivot = Pos2::new(rect.center().x - 46.0, rect.center().y + 4.0);
    let end = pivot + Vec2::new(42.0 + drag * 54.0, 0.0);
    draw_mini_bone(p, pivot, end, accent, 1.0);
    p.rect_filled(Rect::from_center_size(end, Vec2::splat(8.0)), CornerRadius::same(2), cyan);
    draw_ghost_cursor(p, end + Vec2::new(3.0, 3.0), ph > 0.12 && ph < 0.72, 0.95);
}

fn draw_scrub_and_key(p: &egui::Painter, rect: Rect, accent: Color32, blue: Color32, t: f32) {
    let ph = (t * 0.55).fract();
    let tl_l = rect.left() + 18.0;
    let tl_r = rect.right() - 88.0;
    let ty = rect.center().y + 10.0;
    p.line_segment([Pos2::new(tl_l, ty), Pos2::new(tl_r, ty)], Stroke::new(2.0_f32, with_a(blue, 140)));
    draw_diamond(p, Pos2::new(tl_l + 14.0, ty), 4.5, blue);
    let drag = ease_in_out((ph / 0.52).clamp(0.0, 1.0));
    let hx = (tl_l + 14.0) + (tl_r - tl_l - 28.0) * drag;
    p.line_segment([Pos2::new(hx, ty - 16.0), Pos2::new(hx, ty + 14.0)], Stroke::new(2.0_f32, accent));
    if ph > 0.54 {
        let pop = ease_out(((ph - 0.54) / 0.25).clamp(0.0, 1.0));
        draw_diamond(p, Pos2::new(hx, ty), 5.5 + (1.0 - pop) * 3.0, accent);
    }
    draw_ghost_cursor(p, Pos2::new(hx + 3.0, ty - 10.0), ph < 0.52, 0.92);
    // 右侧小骨骼实时跟随转动
    let bp = Pos2::new(rect.right() - 46.0, rect.bottom() - 16.0);
    let ang = -1.6 + drag * 0.72;
    draw_mini_bone(p, bp, bp + Vec2::angled(ang) * 34.0, accent, 1.0);
}

fn draw_play_anim(p: &egui::Painter, rect: Rect, accent: Color32, blue: Color32, t: f32) {
    let btn = Pos2::new(rect.left() + 58.0, rect.center().y + 4.0);
    p.circle_filled(btn, 13.0, blue);
    p.add(Shape::convex_polygon(
        vec![btn + Vec2::new(-4.0, -6.0), btn + Vec2::new(7.0, 0.0), btn + Vec2::new(-4.0, 6.0)],
        Color32::WHITE,
        Stroke::NONE,
    ));
    let base = Pos2::new(rect.center().x + 24.0, rect.bottom() - 14.0);
    let bob = (t * 5.0).sin() * 4.0;
    let hip = base + Vec2::new(0.0, -18.0 + bob);
    let head = hip + Vec2::new((t * 2.5).sin() * 6.0, -22.0);
    let hand = hip + Vec2::new(22.0, -12.0 + (t * 5.0).cos() * 11.0);
    draw_mini_bone(p, base, hip, blue, 1.0);
    draw_mini_bone(p, hip, head, accent, 1.0);
    draw_mini_bone(p, hip + Vec2::new(0.0, -6.0), hand, accent, 1.0);
}

fn draw_onion_skin(
    p: &egui::Painter,
    rect: Rect,
    accent: Color32,
    cyan: Color32,
    pink: Color32,
    t: f32,
) {
    let pivot = Pos2::new(rect.center().x, rect.bottom() - 14.0);
    let cur_a = -1.57 + (t * 2.4).sin() * 0.65;
    for (dt_off, col, a) in [
        (-0.34_f32, cyan, 0.30_f32),
        (-0.17, cyan, 0.55),
        (0.17, pink, 0.55),
        (0.34, pink, 0.30),
    ] {
        let ang = -1.57 + ((t + dt_off) * 2.4).sin() * 0.65;
        draw_mini_bone(p, pivot, pivot + Vec2::angled(ang) * 44.0, col, a);
    }
    draw_mini_bone(p, pivot, pivot + Vec2::angled(cur_a) * 44.0, accent, 1.0);
}

fn draw_mesh_edit(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let ph = (t * 0.55).fract();
    let pull = ease_in_out(((ph - 0.1) / 0.45).clamp(0.0, 1.0));
    let c = rect.center() + Vec2::new(6.0, 2.0);
    let v0 = c + Vec2::new(-38.0, -20.0);
    let v1 = c + Vec2::new(34.0 + pull * 18.0, -20.0 - pull * 8.0);
    let v2 = c + Vec2::new(34.0, 22.0);
    let v3 = c + Vec2::new(-38.0, 22.0);
    for (a, b) in [(v0, v1), (v1, v2), (v2, v3), (v3, v0), (v0, v2)] {
        p.line_segment([a, b], Stroke::new(1.5_f32, cyan));
    }
    // 后半段闪现细分中线
    if ph > 0.58 {
        let m01 = v0.lerp(v1, 0.5);
        let m12 = v1.lerp(v2, 0.5);
        let m23 = v2.lerp(v3, 0.5);
        let m30 = v3.lerp(v0, 0.5);
        let sa = (((ph - 0.58) / 0.25).clamp(0.0, 1.0) * 190.0) as u8;
        for (a, b) in [(m01, m23), (m12, m30)] {
            p.line_segment([a, b], Stroke::new(1.2_f32, with_a(accent, sa)));
        }
    }
    for v in [v0, v2, v3] {
        p.circle_filled(v, 3.0, cyan);
    }
    p.circle_filled(v1, 4.4, accent);
    draw_ghost_cursor(p, v1 + Vec2::new(3.0, 3.0), ph > 0.1 && ph < 0.56, 0.94);
}

fn draw_wireframe_toggle(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let c = rect.center() + Vec2::new(4.0, 2.0);
    let box_r = Rect::from_center_size(c, Vec2::new(84.0, 44.0));
    p.rect_filled(box_r, CornerRadius::same(8), with_a(accent, 42));
    let vis = ((t * 2.2).sin() * 0.5 + 0.5).powi(2);
    let wc = with_a(cyan, (vis * 215.0) as u8);
    p.rect_stroke(box_r, CornerRadius::same(8), Stroke::new(1.4_f32, wc), StrokeKind::Inside);
    p.line_segment([box_r.left_top(), box_r.right_bottom()], Stroke::new(1.2_f32, wc));
    p.line_segment([box_r.right_top(), box_r.left_bottom()], Stroke::new(1.2_f32, wc));
    p.line_segment([Pos2::new(c.x, box_r.top()), Pos2::new(c.x, box_r.bottom())], Stroke::new(1.2_f32, wc));
}

fn draw_weight_paint(
    p: &egui::Painter,
    rect: Rect,
    accent: Color32,
    pink: Color32,
    blue: Color32,
    t: f32,
) {
    let ph = (t * 0.62).fract();
    let c = rect.center() + Vec2::new(4.0, 2.0);
    let bx = c.x - 54.0 + ph * 108.0;
    let by = c.y + (ph * TAU).sin() * 11.0;
    for i in 0..6 {
        let vx = c.x - 50.0 + i as f32 * 20.0;
        let vp = Pos2::new(vx, c.y + if i % 2 == 0 { -9.0 } else { 9.0 });
        let w = (1.0 - ((vx - bx).abs() / 46.0)).clamp(0.0, 1.0);
        let col = Color32::from_rgb(
            (blue.r() as f32 * (1.0 - w) + pink.r() as f32 * w) as u8,
            (blue.g() as f32 * (1.0 - w) + pink.g() as f32 * w) as u8,
            (blue.b() as f32 * (1.0 - w) + pink.b() as f32 * w) as u8,
        );
        p.circle_filled(vp, 5.5 + w * 2.5, col);
    }
    let bp = Pos2::new(bx, by);
    p.circle_filled(bp, 13.0, with_a(pink, 48));
    p.circle_stroke(bp, 13.0, Stroke::new(1.5_f32, accent));
    draw_ghost_cursor(p, bp, true, 0.92);
}

fn draw_physics_wind(p: &egui::Painter, rect: Rect, accent: Color32, blue: Color32, t: f32) {
    // 左侧流动风线
    for row in 0..3 {
        let y = rect.top() + 20.0 + row as f32 * 18.0;
        let x0 = rect.left() + 34.0 + ((t * 68.0 + row as f32 * 26.0) % 58.0);
        p.line_segment([Pos2::new(x0, y), Pos2::new(x0 + 24.0, y)], Stroke::new(1.5_f32, with_a(blue, 175)));
    }
    // 右侧四节飘带弹簧链
    let mut prev = Pos2::new(rect.center().x + 22.0, rect.top() + 14.0);
    for seg in 1..=4 {
        let sway = (t * 3.6 - seg as f32 * 0.65).sin() * (seg as f32 * 5.2) + seg as f32 * 5.0;
        let next = Pos2::new(rect.center().x + 22.0 + sway, rect.top() + 14.0 + seg as f32 * 13.5);
        draw_mini_bone(p, prev, next, if seg == 4 { accent } else { blue }, 1.0);
        prev = next;
    }
}

fn draw_create_ik(p: &egui::Painter, rect: Rect, accent: Color32, cyan: Color32, t: f32) {
    let ph = (t * 0.55).fract();
    let root = Pos2::new(rect.center().x - 36.0, rect.bottom() - 16.0);
    let l1 = 34.0_f32;
    let l2 = 32.0_f32;
    let u = ease_in_out(((ph - 0.1) / 0.55).clamp(0.0, 1.0));
    let tgt = root + Vec2::new(56.0 - u * 26.0, -8.0 - u * 28.0);
    let d_vec = tgt - root;
    let d = d_vec.length().clamp(12.0, l1 + l2 - 1.0);
    let base_ang = d_vec.y.atan2(d_vec.x);
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let knee_ang = base_ang - cos_a.acos();
    let knee = root + Vec2::angled(knee_ang) * l1;
    draw_mini_bone(p, root, knee, accent, 1.0);
    draw_mini_bone(p, knee, tgt, accent, 1.0);
    draw_diamond(p, tgt, 6.0, cyan);
    draw_ghost_cursor(p, tgt + Vec2::new(3.0, 3.0), ph > 0.1 && ph < 0.7, 0.94);
}

fn draw_mini_bone(p: &egui::Painter, a: Pos2, b: Pos2, col: Color32, alpha: f32) {
    let d = b - a;
    let len = d.length();
    if len < 2.0 {
        return;
    }
    let dir = d / len;
    let n = Vec2::new(-dir.y, dir.x);
    let w = (len * 0.14).clamp(2.5, 5.0);
    let shoulder = a + dir * (len * 0.22);
    let c = with_a(col, (225.0 * alpha) as u8);
    p.add(Shape::convex_polygon(
        vec![a, shoulder + n * w, b, shoulder - n * w],
        with_a(col, (90.0 * alpha) as u8),
        Stroke::new(1.5_f32, c),
    ));
    p.circle_filled(a, 2.8, c);
}

fn draw_diamond(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(c.x, c.y - r),
            Pos2::new(c.x + r, c.y),
            Pos2::new(c.x, c.y + r),
            Pos2::new(c.x - r, c.y),
        ],
        col,
        Stroke::NONE,
    ));
}

fn with_a(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}
