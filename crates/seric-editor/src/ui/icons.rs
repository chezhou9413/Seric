// 无损几何矢量图标库（纯 Painter 几何路径绘制，任意 DPI 清晰锐利）

use crate::ui::theme;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};

// 编辑器内置矢量图标枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    SericLogo,
    Bone,
    SlotImage,
    SlotQuad,
    Curve,
    Plugin,
    EyeOpen,
    EyeClosed,
    Play,
    EventFlag,
    Plus,
    Trash,
    Reload,
    ArrowUp,
    ArrowDown,
    Keyframe,
    Particle,
    Trail,
    Mesh,
    ChevronRight,
    ChevronDown,
}

// 在给定矩形区域内绘制指定矢量图标
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let p = |x: f32, y: f32| Pos2::new(rect.left() + x * rect.width(), rect.top() + y * rect.height());
    let w = (rect.width().min(rect.height()) * 0.1).clamp(1.2_f32, 2.2_f32);
    let st = Stroke::new(w, color);

    match icon {
        Icon::SericLogo => {
            // S 形丝线贝塞尔流光曲线与双控制点
            let mut pts = Vec::with_capacity(17);
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let x = 0.20 + 0.60 * t + (t * std::f32::consts::TAU).sin() * 0.18;
                let y = 0.85 - 0.70 * t;
                pts.push(p(x.clamp(0.08, 0.92), y));
            }
            painter.add(Shape::line(pts, Stroke::new(w * 1.15, theme::palette().accent_warm)));
            painter.circle_filled(p(0.20, 0.85), rect.width() * 0.11, Color32::from_rgb(95, 205, 255));
            painter.circle_filled(p(0.80, 0.15), rect.width() * 0.11, theme::palette().accent_warm);
        }
        Icon::Bone => {
            // 经典斜向八面体骨骼与两端关节圆
            let body = vec![p(0.24, 0.76), p(0.32, 0.54), p(0.76, 0.24), p(0.46, 0.68)];
            painter.add(Shape::convex_polygon(
                body,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 65),
                st,
            ));
            painter.circle_filled(p(0.22, 0.78), rect.width() * 0.11, color);
            painter.circle_stroke(p(0.78, 0.22), rect.width() * 0.09, st);
        }
        Icon::SlotImage => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.18), p(0.86, 0.82)),
                2.0,
                st,
                egui::StrokeKind::Middle,
            );
            painter.circle_filled(p(0.34, 0.36), rect.width() * 0.08, color);
            painter.add(Shape::line(
                vec![p(0.18, 0.76), p(0.42, 0.52), p(0.56, 0.64), p(0.70, 0.44), p(0.84, 0.76)],
                st,
            ));
        }
        Icon::SlotQuad => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.28), p(0.68, 0.80)),
                1.5,
                st,
                egui::StrokeKind::Middle,
            );
            painter.add(Shape::line(
                vec![p(0.32, 0.28), p(0.32, 0.16), p(0.84, 0.16), p(0.84, 0.68), p(0.68, 0.68)],
                st,
            ));
        }
        Icon::Curve => {
            let mut pts = Vec::with_capacity(13);
            for i in 0..=12 {
                let t = i as f32 / 12.0;
                let s = t * t * (3.0 - 2.0 * t);
                pts.push(p(0.16 + 0.68 * t, 0.82 - 0.64 * s));
            }
            painter.add(Shape::line(pts, st));
            let h_st = Stroke::new(w * 0.8, theme::palette().accent_warm);
            painter.line_segment([p(0.16, 0.82), p(0.46, 0.82)], h_st);
            painter.line_segment([p(0.84, 0.18), p(0.54, 0.18)], h_st);
            painter.circle_filled(p(0.46, 0.82), rect.width() * 0.08, theme::palette().accent_warm);
            painter.circle_filled(p(0.54, 0.18), rect.width() * 0.08, theme::palette().accent_warm);
        }
        Icon::Plugin => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.24, 0.36), p(0.76, 0.78)),
                2.0,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.38, 0.16), p(0.38, 0.36)], st);
            painter.line_segment([p(0.62, 0.16), p(0.62, 0.36)], st);
            painter.line_segment([p(0.50, 0.78), p(0.50, 0.90)], st);
        }
        Icon::EyeOpen => {
            painter.add(Shape::line(
                vec![p(0.12, 0.50), p(0.30, 0.28), p(0.50, 0.24), p(0.70, 0.28), p(0.88, 0.50)],
                st,
            ));
            painter.add(Shape::line(
                vec![p(0.12, 0.50), p(0.30, 0.72), p(0.50, 0.76), p(0.70, 0.72), p(0.88, 0.50)],
                st,
            ));
            painter.circle_filled(p(0.50, 0.50), rect.width() * 0.13, color);
        }
        Icon::EyeClosed => {
            painter.add(Shape::line(
                vec![p(0.14, 0.52), p(0.36, 0.68), p(0.64, 0.68), p(0.86, 0.52)],
                st,
            ));
            painter.line_segment([p(0.20, 0.22), p(0.80, 0.80)], st);
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(0.28, 0.18), p(0.82, 0.50), p(0.28, 0.82)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::EventFlag => {
            painter.line_segment([p(0.26, 0.16), p(0.26, 0.86)], st);
            painter.add(Shape::convex_polygon(
                vec![p(0.28, 0.18), p(0.82, 0.34), p(0.28, 0.52)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Plus => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.82)], st);
            painter.line_segment([p(0.18, 0.50), p(0.82, 0.50)], st);
        }
        Icon::Trash => {
            painter.line_segment([p(0.20, 0.26), p(0.80, 0.26)], st);
            painter.line_segment([p(0.38, 0.16), p(0.62, 0.16)], st);
            painter.rect_stroke(
                Rect::from_min_max(p(0.26, 0.28), p(0.74, 0.84)),
                1.5,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.42, 0.40), p(0.42, 0.72)], st);
            painter.line_segment([p(0.58, 0.40), p(0.58, 0.72)], st);
        }
        Icon::Reload => {
            let mut pts = Vec::with_capacity(14);
            let r = rect.width() * 0.32;
            let c = rect.center();
            for i in 0..=12 {
                let a = (-60.0 + i as f32 * 23.0).to_radians();
                pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            painter.add(Shape::line(pts, st));
            arrow_head(painter, p(0.70, 0.22), Vec2::new(0.8, 0.5), rect.width() * 0.16, color);
        }
        Icon::ArrowUp => {
            painter.add(Shape::line(vec![p(0.22, 0.64), p(0.50, 0.32), p(0.78, 0.64)], st));
        }
        Icon::ArrowDown => {
            painter.add(Shape::line(vec![p(0.22, 0.36), p(0.50, 0.68), p(0.78, 0.36)], st));
        }
        Icon::Keyframe => {
            painter.add(Shape::convex_polygon(
                vec![p(0.50, 0.14), p(0.86, 0.50), p(0.50, 0.86), p(0.14, 0.50)],
                color,
                Stroke::new(1.0_f32, theme::palette().border_dark),
            ));
        }
        Icon::Particle => {
            // 四角星芒与漂浮微粒（纯几何绘制，不依赖字库符号）
            let star = [
                p(0.42, 0.12),
                p(0.50, 0.34),
                p(0.72, 0.42),
                p(0.50, 0.50),
                p(0.42, 0.72),
                p(0.34, 0.50),
                p(0.12, 0.42),
                p(0.34, 0.34),
            ];
            painter.add(Shape::closed_line(star.to_vec(), st));
            let dot_r = (rect.width().min(rect.height()) * 0.095).max(1.2);
            painter.circle_filled(p(0.80, 0.22), dot_r, color);
            painter.circle_filled(p(0.82, 0.66), dot_r * 0.85, color);
            painter.circle_filled(p(0.64, 0.84), dot_r * 0.75, color);
        }
        Icon::Trail => {
            // 弯月剑光双弧流带
            let outer = vec![p(0.16, 0.82), p(0.42, 0.72), p(0.68, 0.50), p(0.84, 0.16)];
            let inner = vec![p(0.22, 0.62), p(0.46, 0.54), p(0.66, 0.36), p(0.78, 0.18)];
            painter.add(Shape::line(outer, Stroke::new(w * 1.15, color)));
            painter.add(Shape::line(
                inner,
                Stroke::new(w * 0.85, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 170)),
            ));
        }
        Icon::Mesh => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.16), p(0.84, 0.84)),
                1.0,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.84)], st);
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], st);
            painter.line_segment([p(0.16, 0.16), p(0.84, 0.84)], st);
        }
        Icon::ChevronRight => {
            painter.add(Shape::convex_polygon(
                vec![p(0.30, 0.18), p(0.76, 0.50), p(0.30, 0.82)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::ChevronDown => {
            painter.add(Shape::convex_polygon(
                vec![p(0.18, 0.30), p(0.82, 0.30), p(0.50, 0.76)],
                color,
                Stroke::NONE,
            ));
        }
    }
}

// 在布局流中内联绘制一个静态矢量图标
pub fn icon_inline(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
}

// 绘制透明底的小型内联图标按钮（用于大纲眼睛、工具条快捷图标）
pub fn flat_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    color: Color32,
    tooltip: &str,
) -> egui::Response {
    super::svg_icons::icon_button(ui, size, color, tooltip, |painter, rect, tint| paint_icon(painter, rect, icon, tint))
}

fn arrow_head(painter: &egui::Painter, tip: Pos2, dir: Vec2, size: f32, color: Color32) {
    let u = dir.normalized();
    let perp = Vec2::new(-u.y, u.x);
    let back = tip - u * size;
    painter.add(Shape::convex_polygon(
        vec![tip, back + perp * (size * 0.55), back - perp * (size * 0.55)],
        color,
        Stroke::NONE,
    ));
}
