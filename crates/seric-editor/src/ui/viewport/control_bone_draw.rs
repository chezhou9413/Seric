// 控制骨专属视口图形绘制（圆环 / 菱形 / 方框 / 十字靶 / 滑块）与父空间位移/旋转限位轨可视化

use super::draw_util::draw_dashed_line;
use super::world_to_screen;
use crate::app::SericApp;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use seric_core::{Affine2D, BoneControl, BoneControlShape, BoneData, Vec2 as CoreVec2};

// 计算控制骨手柄在屏幕上的有效绘制/拾取半径（随缩放联动并保持易点击上下限）
pub(super) fn control_screen_radius(app: &SericApp, size: f32) -> f32 {
    let base = size.clamp(6.0, 64.0) * app.view.zoom.powf(0.45);
    base.clamp(8.5, 42.0)
}

// 绘制控制骨的父空间位移滑轨、2D 限位边界框与旋转角度扇形限位指示
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_bone_limit_overlay(
    app: &SericApp,
    painter: &Painter,
    rect: Rect,
    bone: &BoneData,
    ctrl: &BoneControl,
    head: Pos2,
    parent_world: Affine2D,
    base_rgb: Color32,
    is_active: bool,
    alpha_scale: f32,
) {
    let lim = &ctrl.limits;
    if !lim.is_active() {
        return;
    }
    let to_scr = |lx: f32, ly: f32| {
        let w = parent_world.transform_point(CoreVec2::new(lx, ly));
        world_to_screen(rect, app.view.pan, app.view.zoom, w.x, w.y)
    };
    let line_a = if is_active { 215 } else { 118 };
    let fill_a = if is_active { 34 } else { 16 };
    let stroke_col = Color32::from_rgba_unmultiplied(
        base_rgb.r(),
        base_rgb.g(),
        base_rgb.b(),
        ((line_a as f32) * alpha_scale).round() as u8,
    );
    let fill_col = Color32::from_rgba_unmultiplied(
        base_rgb.r(),
        base_rgb.g(),
        base_rgb.b(),
        ((fill_a as f32) * alpha_scale).round() as u8,
    );
    let track_w = if is_active { 1.8 } else { 1.2 };

    match (lim.x_range, lim.y_range) {
        (Some([xa, xb]), Some([ya, yb])) => {
            let (x0, x1) = (xa.min(xb), xa.max(xb));
            let (y0, y1) = (ya.min(yb), ya.max(yb));
            let pts = vec![
                to_scr(x0, y0),
                to_scr(x1, y0),
                to_scr(x1, y1),
                to_scr(x0, y1),
            ];
            painter.add(Shape::convex_polygon(pts.clone(), fill_col, Stroke::NONE));
            for i in 0..4 {
                draw_dashed_line(
                    painter,
                    pts[i],
                    pts[(i + 1) % 4],
                    Stroke::new(track_w, stroke_col),
                    5.0,
                    3.5,
                );
            }
            // 装配零位十字参考点
            let rest = to_scr(bone.setup.x, bone.setup.y);
            painter.line_segment(
                [Pos2::new(rest.x - 3.5, rest.y), Pos2::new(rest.x + 3.5, rest.y)],
                Stroke::new(1.0_f32, stroke_col),
            );
            painter.line_segment(
                [Pos2::new(rest.x, rest.y - 3.5), Pos2::new(rest.x, rest.y + 3.5)],
                Stroke::new(1.0_f32, stroke_col),
            );
        }
        (Some([xa, xb]), None) => {
            let (x0, x1) = (xa.min(xb), xa.max(xb));
            let y = bone.setup.y;
            let p0 = to_scr(x0, y);
            let p1 = to_scr(x1, y);
            draw_slider_rail(painter, p0, p1, to_scr(bone.setup.x, y), stroke_col, track_w);
        }
        (None, Some([ya, yb])) => {
            let (y0, y1) = (ya.min(yb), ya.max(yb));
            let x = bone.setup.x;
            let p0 = to_scr(x, y0);
            let p1 = to_scr(x, y1);
            draw_slider_rail(painter, p0, p1, to_scr(x, bone.setup.y), stroke_col, track_w);
        }
        (None, None) => {}
    }

    // 选中或悬停时绘制旋转角度限位扇形弧
    if is_active && let Some([ra, rb]) = lim.rotation_range {
        let (r0, r1) = (ra.min(rb), ra.max(rb));
        let pivot = head;
        let parent_rot = parent_world.b.atan2(parent_world.a);
        let arc_r = (control_screen_radius(app, ctrl.size) + 12.0).clamp(22.0, 56.0);
        let steps = 20usize;
        let mut pts = Vec::with_capacity(steps + 1);
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let ang = parent_rot + (r0 + (r1 - r0) * t).to_radians();
            // 视口 Y 向上，屏幕 Y 向下，取 -sin
            pts.push(Pos2::new(pivot.x + ang.cos() * arc_r, pivot.y - ang.sin() * arc_r));
        }
        if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
            painter.line_segment([pivot, first], Stroke::new(1.1_f32, stroke_col));
            painter.line_segment([pivot, last], Stroke::new(1.1_f32, stroke_col));
            painter.add(Shape::line(pts, Stroke::new(1.6_f32, stroke_col)));
        }
    }
}

fn draw_slider_rail(
    painter: &Painter,
    p0: Pos2,
    p1: Pos2,
    rest_pt: Pos2,
    stroke_col: Color32,
    track_w: f32,
) {
    let dir = p1 - p0;
    let len = dir.length();
    if len < 1.0 {
        return;
    }
    let perp = Vec2::new(-dir.y / len, dir.x / len);
    let cap = 5.0;
    let bg = Color32::from_rgba_unmultiplied(10, 14, 20, 175);
    painter.line_segment([p0, p1], Stroke::new(track_w + 2.4, bg));
    painter.line_segment([p0, p1], Stroke::new(track_w, stroke_col));
    painter.line_segment([p0 - perp * cap, p0 + perp * cap], Stroke::new(track_w, stroke_col));
    painter.line_segment([p1 - perp * cap, p1 + perp * cap], Stroke::new(track_w, stroke_col));
    painter.line_segment(
        [rest_pt - perp * 3.0, rest_pt + perp * 3.0],
        Stroke::new(1.1_f32, stroke_col),
    );
}

// 绘制非普通骨形态的控制骨专属图标（圆环 / 菱形 / 方框 / 十字靶 / 水平或竖直滑块）
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_control_bone_shape(
    app: &SericApp,
    painter: &Painter,
    head: Pos2,
    world: Affine2D,
    ctrl: &BoneControl,
    stroke_color: Color32,
    fill_color: Color32,
    rim_color: Color32,
    stroke_w: f32,
    contrast_rim: bool,
    is_active: bool,
    is_dirty: bool,
    dirty_color: Color32,
) {
    let mut r = control_screen_radius(app, ctrl.size);
    if is_active {
        r *= 1.12;
    }
    let rot_rad = world.b.atan2(world.a);
    let ux = Vec2::new(rot_rad.cos(), -rot_rad.sin());
    let uy = Vec2::new(-ux.y, ux.x);

    let rim_w = stroke_w + 1.9;
    match ctrl.shape {
        BoneControlShape::Bone => {}
        BoneControlShape::Circle => {
            if contrast_rim {
                painter.circle_stroke(head, r, Stroke::new(rim_w, rim_color));
            }
            painter.circle_filled(head, r, fill_color);
            painter.circle_stroke(head, r, Stroke::new(stroke_w, stroke_color));
            // 朝向刻度提示当前控制骨旋转角
            let tick_in = head + ux * (r * 0.55);
            let tick_out = head + ux * (r + 3.5);
            if contrast_rim {
                painter.line_segment([tick_in, tick_out], Stroke::new(rim_w, rim_color));
            }
            painter.line_segment([tick_in, tick_out], Stroke::new(stroke_w, stroke_color));
        }
        BoneControlShape::Diamond => {
            let pts = vec![head + ux * r, head + uy * r, head - ux * r, head - uy * r];
            if contrast_rim {
                painter.add(Shape::convex_polygon(
                    pts.clone(),
                    Color32::TRANSPARENT,
                    Stroke::new(rim_w, rim_color),
                ));
            }
            painter.add(Shape::convex_polygon(pts, fill_color, Stroke::new(stroke_w, stroke_color)));
        }
        BoneControlShape::Box => {
            let h = r * 0.86;
            let pts = vec![
                head + ux * h + uy * h,
                head - ux * h + uy * h,
                head - ux * h - uy * h,
                head + ux * h - uy * h,
            ];
            if contrast_rim {
                painter.add(Shape::convex_polygon(
                    pts.clone(),
                    Color32::TRANSPARENT,
                    Stroke::new(rim_w, rim_color),
                ));
            }
            painter.add(Shape::convex_polygon(pts, fill_color, Stroke::new(stroke_w, stroke_color)));
        }
        BoneControlShape::Crosshair => {
            let ring_r = r * 0.78;
            let tick = r * 1.18;
            if contrast_rim {
                painter.circle_stroke(head, ring_r, Stroke::new(rim_w, rim_color));
                painter.line_segment([head - ux * tick, head + ux * tick], Stroke::new(rim_w, rim_color));
                painter.line_segment([head - uy * tick, head + uy * tick], Stroke::new(rim_w, rim_color));
            }
            painter.circle_filled(head, ring_r, fill_color);
            painter.circle_stroke(head, ring_r, Stroke::new(stroke_w, stroke_color));
            painter.line_segment([head - ux * tick, head + ux * tick], Stroke::new(stroke_w, stroke_color));
            painter.line_segment([head - uy * tick, head + uy * tick], Stroke::new(stroke_w, stroke_color));
        }
        BoneControlShape::SliderH | BoneControlShape::SliderV => {
            let (main_u, side_u) = if ctrl.shape == BoneControlShape::SliderH {
                (ux, uy)
            } else {
                (uy, ux)
            };
            let hw = r * 0.56;
            let hh = r * 0.92;
            let pts = vec![
                head + main_u * hw + side_u * hh,
                head - main_u * hw + side_u * hh,
                head - main_u * hw - side_u * hh,
                head + main_u * hw - side_u * hh,
            ];
            if contrast_rim {
                painter.add(Shape::convex_polygon(
                    pts.clone(),
                    Color32::TRANSPARENT,
                    Stroke::new(rim_w, rim_color),
                ));
            }
            painter.add(Shape::convex_polygon(pts, fill_color, Stroke::new(stroke_w, stroke_color)));
            // 滑块中间对齐刻线
            painter.line_segment(
                [head - side_u * (hh * 0.55), head + side_u * (hh * 0.55)],
                Stroke::new(stroke_w, stroke_color),
            );
        }
    }

    // 中心枢轴圆点
    if contrast_rim {
        painter.circle_filled(head, 3.2, rim_color);
    }
    painter.circle_filled(head, 2.2, stroke_color);

    if is_dirty {
        painter.circle_stroke(head, r + 3.2, Stroke::new(1.5_f32, dirty_color));
    }
}
