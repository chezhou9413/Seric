// 首次引导页左侧动态视觉舞台：丝线骨骼动效、实时迷你工作区预览、键位动效与条款印章

use super::OnboardingState;
use crate::app::SericApp;
use crate::config::dock::DockPreset;
use crate::ui::theme::{self, LivePalette};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::f32::consts::TAU;

// 平滑插值中的舞台颜色组，切换主题配色时产生柔和流动过渡
#[derive(Debug, Clone, Copy)]
pub(super) struct StageColors {
    initialized: bool,
    pub bg: [f32; 4],
    pub panel: [f32; 4],
    pub accent: [f32; 4],
    pub warm: [f32; 4],
    pub text: [f32; 4],
    pub muted: [f32; 4],
    pub border: [f32; 4],
    pub viewport: [f32; 4],
}

impl Default for StageColors {
    fn default() -> Self {
        Self {
            initialized: false,
            bg: [20.0, 22.0, 27.0, 255.0],
            panel: [35.0, 38.0, 46.0, 255.0],
            accent: [76.0, 138.0, 226.0, 255.0],
            warm: [242.0, 174.0, 72.0, 255.0],
            text: [236.0, 239.0, 246.0, 255.0],
            muted: [150.0, 158.0, 174.0, 255.0],
            border: [56.0, 62.0, 75.0, 255.0],
            viewport: [58.0, 58.0, 58.0, 255.0],
        }
    }
}

impl StageColors {
    // 随当前生效色板与画布底色平滑过渡，关闭动效时直接到位
    pub fn update(&mut self, pal: &LivePalette, viewport_gray: u8, dt: f32, animate: bool) {
        let targets = (
            to_f4(pal.bg_header),
            to_f4(pal.bg_subpanel),
            to_f4(pal.accent_primary),
            to_f4(pal.accent_warm),
            to_f4(pal.text_primary),
            to_f4(pal.text_muted),
            to_f4(pal.border_subtle),
            [viewport_gray as f32, viewport_gray as f32, viewport_gray as f32, 255.0],
        );
        if !self.initialized || !animate {
            self.bg = targets.0;
            self.panel = targets.1;
            self.accent = targets.2;
            self.warm = targets.3;
            self.text = targets.4;
            self.muted = targets.5;
            self.border = targets.6;
            self.viewport = targets.7;
            self.initialized = true;
            return;
        }
        let k = (dt * 9.0).clamp(0.0, 1.0);
        lerp_f4(&mut self.bg, targets.0, k);
        lerp_f4(&mut self.panel, targets.1, k);
        lerp_f4(&mut self.accent, targets.2, k);
        lerp_f4(&mut self.warm, targets.3, k);
        lerp_f4(&mut self.text, targets.4, k);
        lerp_f4(&mut self.muted, targets.5, k);
        lerp_f4(&mut self.border, targets.6, k);
        lerp_f4(&mut self.viewport, targets.7, k);
    }

    pub fn c(v: [f32; 4], alpha_mul: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(
            v[0].round().clamp(0.0, 255.0) as u8,
            v[1].round().clamp(0.0, 255.0) as u8,
            v[2].round().clamp(0.0, 255.0) as u8,
            (v[3] * alpha_mul).round().clamp(0.0, 255.0) as u8,
        )
    }
}

fn to_f4(c: Color32) -> [f32; 4] {
    [c.r() as f32, c.g() as f32, c.b() as f32, c.a() as f32]
}

fn lerp_f4(cur: &mut [f32; 4], dst: [f32; 4], k: f32) {
    for i in 0..4 {
        cur[i] += (dst[i] - cur[i]) * k;
    }
}

// 绘制左侧动态舞台，根据当前步骤实时呈现丝线骨骼、迷你编辑器、快捷键或条款印章
pub(super) fn paint_hero_stage(
    ui: &mut egui::Ui,
    rect: Rect,
    app: &SericApp,
    state: &OnboardingState,
) {
    let painter = ui.painter().with_clip_rect(rect);
    let col = &state.colors;
    let t = state.clock;
    let lang = app.config.language;

    // 舞台底板与精致制图底格
    painter.rect_filled(
        rect,
        CornerRadius { nw: 16, sw: 16, ne: 0, se: 0 },
        StageColors::c(col.bg, 1.0),
    );
    paint_atelier_grid(&painter, rect, StageColors::c(col.border, 0.14));

    // GPU 顶点插值平滑径向光晕（零硬边、无靶心断层）
    let halo_center = Pos2::new(
        rect.center().x + (t * 0.45).sin() * 14.0,
        rect.top() + rect.height() * 0.46 + (t * 0.35).cos() * 10.0,
    );
    paint_soft_radial_glow(&painter, halo_center, rect.width() * 0.62, col.accent, 0.16);
    paint_soft_radial_glow(
        &painter,
        Pos2::new(rect.right() - 40.0, rect.bottom() - 88.0),
        rect.width() * 0.46,
        col.warm,
        0.11,
    );

    // 顶部品牌徽章
    paint_brand_header(&painter, rect, col, lang.text("丝线", "Seric"), t);

    // 主视觉区
    let art_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 24.0, rect.top() + 86.0),
        Pos2::new(rect.right() - 24.0, rect.bottom() - 62.0),
    );
    match state.step {
        0 => paint_silk_rig_scene(&painter, art_rect, col, t),
        1 => paint_live_editor_preview(&painter, art_rect, col, state.selected_dock, t),
        2 => paint_workflow_motif(&painter, art_rect, col, app, t),
        _ => paint_terms_seal(&painter, art_rect, col, state.seal_bloom, t),
    }

    // 底部安静状态铭文（反映当前主题与布局）
    let theme_name = if app.config.custom_colors {
        lang.text("自定义配色", "Custom Palette")
    } else {
        app.config.theme_preset.label(lang)
    };
    let footer_y = rect.bottom() - 30.0;
    painter.line_segment(
        [Pos2::new(rect.left() + 24.0, footer_y - 16.0), Pos2::new(rect.right() - 24.0, footer_y - 16.0)],
        Stroke::new(1.0_f32, StageColors::c(col.border, 0.45)),
    );
    let caption = match state.step {
        0 => format!("{}  v{}", lang.text("开源 2D 骨骼动画工作室", "Open-Source 2D Bone Studio"), env!("CARGO_PKG_VERSION")),
        1 => format!("{}  /  {}", theme_name, dock_short_label(state.selected_dock, lang)),
        2 => format!("{} FPS  /  {}", app.config.default_fps, if app.config.default_auto_key {
            lang.text("自动关键帧", "Auto-Key")
        } else {
            lang.text("手动打帧", "Manual Key")
        }),
        _ => if state.terms_checked {
            lang.text("条款已确认，准备启程", "Terms accepted — ready to launch").to_string()
        } else {
            lang.text("MIT 开源授权，本地创作归属你", "MIT open-source, your local creations").to_string()
        },
    };
    painter.text(
        Pos2::new(rect.left() + 24.0, footer_y),
        Align2::LEFT_CENTER,
        caption,
        FontId::proportional(11.5),
        StageColors::c(col.muted, 0.92),
    );

    // 舞台与右侧控制台之间的细分割线
    painter.line_segment(
        [Pos2::new(rect.right(), rect.top()), Pos2::new(rect.right(), rect.bottom())],
        Stroke::new(1.0_f32, StageColors::c(col.border, 0.65)),
    );
}

fn paint_atelier_grid(painter: &egui::Painter, rect: Rect, color: Color32) {
    let step = 32.0_f32;
    let stroke = Stroke::new(1.0_f32, color);
    let mut x = rect.left() + step;
    while x < rect.right() {
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], stroke);
        x += step;
    }
    let mut y = rect.top() + step;
    while y < rect.bottom() {
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], stroke);
        y += step;
    }
}

// 使用顶点色三角扇绘制真正柔和的无断层径向环境光
fn paint_soft_radial_glow(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    rgb: [f32; 4],
    peak_alpha: f32,
) {
    if radius <= 1.0 || peak_alpha <= 0.001 {
        return;
    }
    let segs: u32 = 36;
    let mut mesh = egui::Mesh::default();
    let inner_col = StageColors::c(rgb, peak_alpha);
    let outer_col = StageColors::c(rgb, 0.0);
    mesh.colored_vertex(center, inner_col);
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * TAU;
        let p = Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius);
        mesh.colored_vertex(p, outer_col);
    }
    for i in 0..segs {
        mesh.add_triangle(0, i + 1, i + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_brand_header(
    painter: &egui::Painter,
    rect: Rect,
    col: &StageColors,
    brand: &str,
    t: f32,
) {
    let origin = Pos2::new(rect.left() + 26.0, rect.top() + 30.0);
    let badge = Rect::from_min_size(origin, Vec2::splat(34.0));
    painter.rect_filled(badge, CornerRadius::same(9), StageColors::c(col.panel, 0.95));
    painter.rect_stroke(badge, CornerRadius::same(9), Stroke::new(1.2_f32, StageColors::c(col.warm, 0.72)), StrokeKind::Inside);

    // 丝线双环徽记
    let c = badge.center();
    let mut pts = Vec::with_capacity(20);
    for i in 0..20 {
        let u = i as f32 / 19.0;
        let a = u * TAU;
        let x = c.x + (a + t * 0.4).sin() * 9.0;
        let y = c.y + (a * 2.0).sin() * 5.2;
        pts.push(Pos2::new(x, y));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(1.8_f32, StageColors::c(col.warm, 0.95))));
    painter.circle_filled(c, 2.6, StageColors::c(col.accent, 1.0));

    painter.text(
        Pos2::new(badge.right() + 12.0, badge.center().y - 6.0),
        Align2::LEFT_CENTER,
        format!("{brand}  Seric"),
        FontId::proportional(15.5),
        StageColors::c(col.text, 1.0),
    );
    painter.text(
        Pos2::new(badge.right() + 12.0, badge.center().y + 10.0),
        Align2::LEFT_CENTER,
        format!("v{}", env!("CARGO_PKG_VERSION")),
        FontId::proportional(11.0),
        StageColors::c(col.muted, 0.85),
    );
}

// 第 1 步舞台：流动丝线与呼吸中的 4 节 2D 骨骼链
fn paint_silk_rig_scene(painter: &egui::Painter, rect: Rect, col: &StageColors, t: f32) {
    // 背景三股轻盈流动丝线
    for strand in 0..3 {
        let phase = strand as f32 * 1.45;
        let base_y = rect.bottom() - 48.0 - strand as f32 * 22.0;
        let mut pts = Vec::with_capacity(36);
        for i in 0..36 {
            let u = i as f32 / 35.0;
            let x = rect.left() + u * rect.width();
            let wave = (u * 5.2 + t * (0.9 + strand as f32 * 0.22) + phase).sin() * (14.0 - strand as f32 * 2.5)
                + (u * 2.3 - t * 0.55 + phase).cos() * 7.0;
            pts.push(Pos2::new(x, base_y + wave));
        }
        let line_col = if strand == 1 {
            StageColors::c(col.warm, 0.58)
        } else {
            StageColors::c(col.accent, 0.34 + strand as f32 * 0.12)
        };
        painter.add(egui::Shape::line(pts.clone(), Stroke::new(1.6_f32, line_col)));
        // 丝线上滑动的关键帧菱形珠点
        let bead_idx = (((t * (0.14 + strand as f32 * 0.05) + strand as f32 * 0.31).fract()) * 35.0) as usize;
        paint_diamond(painter, pts[bead_idx.min(35)], 4.0, StageColors::c(col.warm, 0.92));
    }

    // 中央 4 节动态 2D 骨骼链（按舞台高度自适应比例，带呼吸律动与关节圆环）
    let rig_scale = (rect.height() / 360.0).clamp(0.78, 1.32);
    let root = Pos2::new(rect.center().x - 18.0 * rig_scale, rect.top() + rect.height() * 0.74);
    let lengths = [62.0 * rig_scale, 56.0 * rig_scale, 46.0 * rig_scale, 36.0 * rig_scale];
    let angles = [
        -1.52 + (t * 1.15).sin() * 0.16,
        0.26 + (t * 1.15 - 0.55).sin() * 0.24,
        0.32 + (t * 1.15 - 1.15).sin() * 0.30,
        0.24 + (t * 1.15 - 1.75).sin() * 0.34,
    ];
    let mut joints = [Pos2::ZERO; 5];
    joints[0] = root;
    let mut acc_ang = 0.0_f32;
    for i in 0..4 {
        acc_ang += angles[i];
        let prev = joints[i];
        joints[i + 1] = Pos2::new(
            prev.x + acc_ang.cos() * lengths[i],
            prev.y + acc_ang.sin() * lengths[i],
        );
    }

    // 柔和运动轨迹尾弧
    let mut trail = Vec::with_capacity(18);
    for k in 0..18 {
        let tt = t - k as f32 * 0.06;
        let mut p = root;
        let mut a = 0.0_f32;
        let a_hist = [
            -1.52 + (tt * 1.15).sin() * 0.16,
            0.26 + (tt * 1.15 - 0.55).sin() * 0.24,
            0.32 + (tt * 1.15 - 1.15).sin() * 0.30,
            0.24 + (tt * 1.15 - 1.75).sin() * 0.34,
        ];
        for i in 0..4 {
            a += a_hist[i];
            p = Pos2::new(p.x + a.cos() * lengths[i], p.y + a.sin() * lengths[i]);
        }
        trail.push(p);
    }
    painter.add(egui::Shape::line(trail, Stroke::new(1.5_f32, StageColors::c(col.warm, 0.45))));

    // 侧翼副骨（体现多分支装配结构）
    let wing_base = joints[1];
    let wing_ang = -2.35 + (t * 1.15 - 0.8).sin() * 0.22;
    let wing_tip = Pos2::new(wing_base.x + wing_ang.cos() * 44.0, wing_base.y + wing_ang.sin() * 44.0);
    paint_bone_diamond(painter, wing_base, wing_tip, 7.0, StageColors::c(col.accent, 0.28), StageColors::c(col.accent, 0.92));

    for i in 0..4 {
        let fill = if i == 0 || i == 3 {
            StageColors::c(col.warm, 0.24)
        } else {
            StageColors::c(col.accent, 0.24)
        };
        let stroke = if i == 0 || i == 3 {
            StageColors::c(col.warm, 0.95)
        } else {
            StageColors::c(col.accent, 0.95)
        };
        paint_bone_diamond(painter, joints[i], joints[i + 1], 9.0 - i as f32 * 1.3, fill, stroke);
    }
    for (idx, j) in joints.iter().enumerate() {
        let r = if idx == 0 { 5.2 } else { 3.6 };
        painter.circle_filled(*j, r, StageColors::c(col.bg, 1.0));
        painter.circle_stroke(*j, r, Stroke::new(1.6_f32, StageColors::c(col.text, 0.95)));
    }
    // 末端控制手柄光环
    let pulse = 7.0 + (t * 2.4).sin() * 2.0;
    painter.circle_stroke(joints[4], pulse, Stroke::new(1.2_f32, StageColors::c(col.warm, 0.58)));
}

// 第 2 步舞台：实时迷你编辑器预览（随所选布局预设、主题配色与画布底色即时变化）
fn paint_live_editor_preview(
    painter: &egui::Painter,
    rect: Rect,
    col: &StageColors,
    dock: DockPreset,
    t: f32,
) {
    let preview = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.center().y - 4.0),
        Vec2::new(rect.width().min(368.0), (rect.height() * 0.68).clamp(210.0, 276.0)),
    );
    painter.rect_filled(preview, CornerRadius::same(10), StageColors::c(col.panel, 1.0));
    painter.rect_stroke(preview, CornerRadius::same(10), Stroke::new(1.4_f32, StageColors::c(col.border, 0.95)), StrokeKind::Inside);

    // 迷你顶栏
    let topbar = Rect::from_min_max(preview.min, Pos2::new(preview.right(), preview.top() + 20.0));
    painter.rect_filled(
        topbar,
        CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 },
        StageColors::c(col.bg, 0.96),
    );
    for i in 0..3 {
        let dot_col = match i {
            0 => StageColors::c(col.warm, 0.85),
            1 => StageColors::c(col.accent, 0.85),
            _ => StageColors::c(col.muted, 0.65),
        };
        painter.circle_filled(Pos2::new(topbar.left() + 12.0 + i as f32 * 9.0, topbar.center().y), 2.5, dot_col);
    }
    // 右上模式药丸
    let pill = Rect::from_min_size(Pos2::new(topbar.right() - 56.0, topbar.top() + 5.0), Vec2::new(46.0, 10.0));
    painter.rect_filled(pill, CornerRadius::same(5), StageColors::c(col.accent, 0.85));

    let body = Rect::from_min_max(Pos2::new(preview.left() + 6.0, topbar.bottom() + 6.0), Pos2::new(preview.right() - 6.0, preview.bottom() - 6.0));
    let tl_h = (body.height() * 0.28).max(40.0);
    let main_r = Rect::from_min_max(body.min, Pos2::new(body.right(), body.bottom() - tl_h - 4.0));
    let tl_r = Rect::from_min_max(Pos2::new(body.left(), main_r.bottom() + 4.0), body.max);

    let gap = 4.0_f32;
    match dock {
        DockPreset::LeftOutlinerRightProps => {
            let side = main_r.width() * 0.24;
            let left = Rect::from_min_max(main_r.min, Pos2::new(main_r.left() + side, main_r.bottom()));
            let right = Rect::from_min_max(Pos2::new(main_r.right() - side, main_r.top()), main_r.max);
            let vp = Rect::from_min_max(Pos2::new(left.right() + gap, main_r.top()), Pos2::new(right.left() - gap, main_r.bottom()));
            paint_mini_outliner(painter, left, col);
            paint_mini_viewport(painter, vp, col, t);
            paint_mini_props(painter, right, col);
            paint_mini_timeline(painter, tl_r, col, t, false);
        }
        DockPreset::MergedRightTabs => {
            let side = main_r.width() * 0.28;
            let vp = Rect::from_min_max(main_r.min, Pos2::new(main_r.right() - side - gap, main_r.bottom()));
            let right = Rect::from_min_max(Pos2::new(vp.right() + gap, main_r.top()), main_r.max);
            paint_mini_viewport(painter, vp, col, t);
            paint_mini_props(painter, right, col);
            paint_mini_timeline(painter, tl_r, col, t, false);
        }
        DockPreset::RiggingSplitConstraints => {
            let left_w = main_r.width() * 0.22;
            let right_w = main_r.width() * 0.28;
            let left = Rect::from_min_max(main_r.min, Pos2::new(main_r.left() + left_w, main_r.bottom()));
            let right = Rect::from_min_max(Pos2::new(main_r.right() - right_w, main_r.top()), main_r.max);
            let vp = Rect::from_min_max(Pos2::new(left.right() + gap, main_r.top()), Pos2::new(right.left() - gap, main_r.bottom()));
            let mid_y = right.center().y;
            paint_mini_outliner(painter, left, col);
            paint_mini_viewport(painter, vp, col, t);
            paint_mini_props(painter, Rect::from_min_max(right.min, Pos2::new(right.right(), mid_y - 2.0)), col);
            paint_mini_props(painter, Rect::from_min_max(Pos2::new(right.left(), mid_y + 2.0), right.max), col);
            paint_mini_timeline(painter, tl_r, col, t, false);
        }
        DockPreset::AnimationDualTrack => {
            let side = main_r.width() * 0.26;
            let vp = Rect::from_min_max(main_r.min, Pos2::new(main_r.right() - side - gap, main_r.bottom()));
            let right = Rect::from_min_max(Pos2::new(vp.right() + gap, main_r.top()), main_r.max);
            paint_mini_viewport(painter, vp, col, t);
            paint_mini_outliner(painter, right, col);
            paint_mini_timeline(painter, tl_r, col, t, true);
        }
        _ => {
            // ClassicRight
            let side = main_r.width() * 0.28;
            let vp = Rect::from_min_max(main_r.min, Pos2::new(main_r.right() - side - gap, main_r.bottom()));
            let right = Rect::from_min_max(Pos2::new(vp.right() + gap, main_r.top()), main_r.max);
            let mid_y = right.top() + right.height() * 0.45;
            paint_mini_viewport(painter, vp, col, t);
            paint_mini_outliner(painter, Rect::from_min_max(right.min, Pos2::new(right.right(), mid_y - 2.0)), col);
            paint_mini_props(painter, Rect::from_min_max(Pos2::new(right.left(), mid_y + 2.0), right.max), col);
            paint_mini_timeline(painter, tl_r, col, t, false);
        }
    }
}

fn paint_mini_viewport(painter: &egui::Painter, r: Rect, col: &StageColors, t: f32) {
    painter.rect_filled(r, CornerRadius::same(5), StageColors::c(col.viewport, 1.0));
    painter.rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0_f32, StageColors::c(col.border, 0.7)), StrokeKind::Inside);
    let c = r.center();
    painter.line_segment([Pos2::new(r.left() + 8.0, c.y + 18.0), Pos2::new(r.right() - 8.0, c.y + 18.0)], Stroke::new(0.8_f32, StageColors::c(col.muted, 0.35)));
    let p0 = Pos2::new(c.x - 4.0, c.y + 18.0);
    let a1 = -1.55 + (t * 1.4).sin() * 0.22;
    let p1 = Pos2::new(p0.x + a1.cos() * 24.0, p0.y + a1.sin() * 24.0);
    let a2 = a1 + 0.38 + (t * 1.4 - 0.8).sin() * 0.28;
    let p2 = Pos2::new(p1.x + a2.cos() * 20.0, p1.y + a2.sin() * 20.0);
    paint_bone_diamond(painter, p0, p1, 4.5, StageColors::c(col.accent, 0.35), StageColors::c(col.accent, 0.95));
    paint_bone_diamond(painter, p1, p2, 3.8, StageColors::c(col.warm, 0.35), StageColors::c(col.warm, 0.95));
}

fn paint_mini_outliner(painter: &egui::Painter, r: Rect, col: &StageColors) {
    painter.rect_filled(r, CornerRadius::same(5), StageColors::c(col.bg, 0.85));
    painter.rect_stroke(r, CornerRadius::same(5), Stroke::new(0.8_f32, StageColors::c(col.border, 0.55)), StrokeKind::Inside);
    let rows = ((r.height() - 10.0) / 10.0).floor().clamp(2.0, 6.0) as usize;
    for i in 0..rows {
        let indent = if i == 0 { 0.0 } else { (i.min(3) as f32) * 5.0 };
        let y = r.top() + 8.0 + i as f32 * 9.5;
        let bar_w = (r.width() - 14.0 - indent).max(8.0);
        let fill = if i == 1 { StageColors::c(col.accent, 0.82) } else { StageColors::c(col.muted, 0.36) };
        painter.rect_filled(Rect::from_min_size(Pos2::new(r.left() + 6.0 + indent, y), Vec2::new(bar_w, 4.0)), CornerRadius::same(2), fill);
    }
}

fn paint_mini_props(painter: &egui::Painter, r: Rect, col: &StageColors) {
    painter.rect_filled(r, CornerRadius::same(5), StageColors::c(col.bg, 0.85));
    painter.rect_stroke(r, CornerRadius::same(5), Stroke::new(0.8_f32, StageColors::c(col.border, 0.55)), StrokeKind::Inside);
    let rows = ((r.height() - 10.0) / 11.0).floor().clamp(2.0, 5.0) as usize;
    for i in 0..rows {
        let y = r.top() + 8.0 + i as f32 * 10.5;
        let full = (r.width() - 12.0).max(12.0);
        let frac = 0.38 + ((i * 29) % 45) as f32 / 100.0;
        painter.rect_filled(Rect::from_min_size(Pos2::new(r.left() + 6.0, y), Vec2::new(full, 4.5)), CornerRadius::same(2), StageColors::c(col.border, 0.55));
        let fill = if i % 2 == 0 { StageColors::c(col.accent, 0.78) } else { StageColors::c(col.warm, 0.78) };
        painter.rect_filled(Rect::from_min_size(Pos2::new(r.left() + 6.0, y), Vec2::new(full * frac, 4.5)), CornerRadius::same(2), fill);
    }
}

fn paint_mini_timeline(painter: &egui::Painter, r: Rect, col: &StageColors, t: f32, dual_curve: bool) {
    let (tl_r, curve_r) = if dual_curve {
        let mid = r.center().x;
        (
            Rect::from_min_max(r.min, Pos2::new(mid - 2.0, r.bottom())),
            Some(Rect::from_min_max(Pos2::new(mid + 2.0, r.top()), r.max)),
        )
    } else {
        (r, None)
    };
    painter.rect_filled(tl_r, CornerRadius::same(5), StageColors::c(col.bg, 0.9));
    painter.rect_stroke(tl_r, CornerRadius::same(5), Stroke::new(0.8_f32, StageColors::c(col.border, 0.55)), StrokeKind::Inside);
    for row in 0..3 {
        let y = tl_r.top() + 12.0 + row as f32 * 10.5;
        painter.line_segment([Pos2::new(tl_r.left() + 8.0, y), Pos2::new(tl_r.right() - 8.0, y)], Stroke::new(0.8_f32, StageColors::c(col.border, 0.45)));
        for frac in [0.16_f32, 0.48, 0.80] {
            let x = tl_r.left() + 10.0 + (tl_r.width() - 20.0) * (frac + row as f32 * 0.04).min(0.95);
            paint_diamond(painter, Pos2::new(x, y), 2.8, StageColors::c(col.warm, 0.9));
        }
    }
    let play_x = tl_r.left() + 10.0 + (tl_r.width() - 20.0) * ((t * 0.24).fract());
    painter.line_segment([Pos2::new(play_x, tl_r.top() + 3.0), Pos2::new(play_x, tl_r.bottom() - 3.0)], Stroke::new(1.4_f32, StageColors::c(col.accent, 0.95)));

    if let Some(cr) = curve_r {
        painter.rect_filled(cr, CornerRadius::same(5), StageColors::c(col.bg, 0.9));
        painter.rect_stroke(cr, CornerRadius::same(5), Stroke::new(0.8_f32, StageColors::c(col.border, 0.55)), StrokeKind::Inside);
        let mut pts = Vec::with_capacity(18);
        for i in 0..18 {
            let u = i as f32 / 17.0;
            let ease = u * u * (3.0 - 2.0 * u);
            let x = cr.left() + 8.0 + u * (cr.width() - 16.0);
            let y = cr.bottom() - 8.0 - ease * (cr.height() - 16.0);
            pts.push(Pos2::new(x, y));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(1.5_f32, StageColors::c(col.accent, 0.92))));
    }
}

// 第 3 步舞台：立体按键阵列与实时帧率节拍
fn paint_workflow_motif(
    painter: &egui::Painter,
    rect: Rect,
    col: &StageColors,
    app: &SericApp,
    t: f32,
) {
    let is_classic = app
        .config
        .keymap
        .get(crate::config::keymap::ShortcutAction::ToolMove)
        .is_some_and(|b| b.key.eq_ignore_ascii_case("W"));
    let keys = if is_classic { ["W", "E", "R", "K"] } else { ["Q", "G", "R", "S"] };
    let labels = if is_classic {
        ["Move", "Rotate", "Scale", "Key"]
    } else {
        ["Select", "Move", "Rotate", "Scale"]
    };

    let active_idx = ((t * 1.1) as usize) % 4;
    let cap_size = 58.0_f32;
    let gap = 14.0_f32;
    let grid_w = cap_size * 2.0 + gap;
    let start = Pos2::new(rect.center().x - grid_w * 0.5, rect.center().y - cap_size - gap * 0.5 - 12.0);

    for i in 0..4 {
        let gx = (i % 2) as f32;
        let gy = (i / 2) as f32;
        let is_lit = i == active_idx;
        let lift = if is_lit { -2.0 } else { 0.0 };
        let cap = Rect::from_min_size(
            Pos2::new(start.x + gx * (cap_size + gap), start.y + gy * (cap_size + gap) + lift),
            Vec2::splat(cap_size),
        );
        // 键帽底边厚度
        let shadow = cap.translate(Vec2::new(0.0, 3.0));
        painter.rect_filled(shadow, CornerRadius::same(9), StageColors::c(col.border, 0.72));
        painter.rect_filled(
            cap,
            CornerRadius::same(9),
            if is_lit { StageColors::c(col.accent, 0.24) } else { StageColors::c(col.panel, 0.98) },
        );
        painter.rect_stroke(
            cap,
            CornerRadius::same(9),
            Stroke::new(if is_lit { 1.6_f32 } else { 1.0_f32 }, if is_lit { StageColors::c(col.warm, 0.95) } else { StageColors::c(col.border, 0.85) }),
            StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(cap.center().x, cap.center().y - 5.0),
            Align2::CENTER_CENTER,
            keys[i],
            FontId::proportional(17.0),
            if is_lit { StageColors::c(col.warm, 1.0) } else { StageColors::c(col.text, 0.94) },
        );
        painter.text(
            Pos2::new(cap.center().x, cap.bottom() - 10.0),
            Align2::CENTER_CENTER,
            labels[i],
            FontId::proportional(9.5),
            StageColors::c(col.muted, 0.88),
        );
    }

    // 底部节拍脉冲轨道（按默认帧率轻微律动）
    let beat_y = start.y + cap_size * 2.0 + gap + 30.0;
    let beat_w = 132.0_f32;
    let beat_x0 = rect.center().x - beat_w * 0.5;
    painter.line_segment(
        [Pos2::new(beat_x0, beat_y), Pos2::new(beat_x0 + beat_w, beat_y)],
        Stroke::new(1.5_f32, StageColors::c(col.border, 0.7)),
    );
    let speed = (app.config.default_fps as f32 / 24.0).clamp(0.6, 2.5);
    let dot_x = beat_x0 + beat_w * ((t * 0.42 * speed).fract());
    paint_diamond(painter, Pos2::new(dot_x, beat_y), 4.6, StageColors::c(col.warm, 0.95));
    if app.config.default_auto_key {
        painter.circle_filled(Pos2::new(beat_x0 - 12.0, beat_y), 3.5, theme::AUTO_KEY_RED);
    }
}

// 第 4 步舞台：条款印章（勾选同意后顺滑绽放光环并绘出对勾）
fn paint_terms_seal(
    painter: &egui::Painter,
    rect: Rect,
    col: &StageColors,
    bloom: f32,
    t: f32,
) {
    let c = Pos2::new(rect.center().x, rect.center().y - 6.0);
    let ease = 1.0 - (1.0 - bloom.clamp(0.0, 1.0)).powi(3);

    // 同意瞬间扩散光环
    if ease > 0.01 {
        let ring_r = 56.0 + ease * 26.0;
        painter.circle_stroke(c, ring_r, Stroke::new(1.5_f32, StageColors::c(col.warm, (1.0 - ease * 0.65) * 0.55)));
        painter.circle_filled(c, 50.0, StageColors::c(col.warm, ease * 0.16));
    }

    // 外圈丝线轨道
    let mut ring_pts = Vec::with_capacity(48);
    for i in 0..=48 {
        let a = (i as f32 / 48.0) * TAU + t * 0.18;
        let wobble = (a * 6.0 - t * 0.9).sin() * (2.5 - ease * 1.4);
        let r = 56.0 + wobble;
        ring_pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
    }
    let ring_col = if ease > 0.35 {
        StageColors::c(col.warm, 0.85)
    } else {
        StageColors::c(col.accent, 0.55)
    };
    painter.add(egui::Shape::line(ring_pts, Stroke::new(1.5_f32, ring_col)));

    // 核心印章盘
    painter.circle_filled(c, 42.0, StageColors::c(col.panel, 0.98));
    painter.circle_stroke(
        c,
        42.0,
        Stroke::new(1.6_f32, if ease > 0.2 { StageColors::c(col.warm, 0.95) } else { StageColors::c(col.border, 0.9) }),
    );

    if ease > 0.05 {
        // 渐进绘制两段对勾
        let p0 = Pos2::new(c.x - 14.0, c.y + 1.0);
        let p1 = Pos2::new(c.x - 3.0, c.y + 12.0);
        let p2 = Pos2::new(c.x + 16.0, c.y - 10.0);
        let s1 = (ease * 2.0).clamp(0.0, 1.0);
        let m1 = Pos2::new(p0.x + (p1.x - p0.x) * s1, p0.y + (p1.y - p0.y) * s1);
        let ck = Stroke::new(2.8_f32, StageColors::c(col.warm, 1.0));
        painter.line_segment([p0, m1], ck);
        if ease > 0.5 {
            let s2 = ((ease - 0.5) * 2.0).clamp(0.0, 1.0);
            let m2 = Pos2::new(p1.x + (p2.x - p1.x) * s2, p1.y + (p2.y - p1.y) * s2);
            painter.line_segment([p1, m2], ck);
        }
    } else {
        // 未勾选时呈现简洁 MIT 开源徽纹
        painter.text(
            c,
            Align2::CENTER_CENTER,
            "MIT",
            FontId::proportional(16.0),
            StageColors::c(col.muted, 0.85),
        );
    }
}

fn paint_bone_diamond(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    half_w: f32,
    fill: Color32,
    stroke: Color32,
) {
    let dir = b - a;
    let len = dir.length();
    if len < 1.0 {
        return;
    }
    let u = dir / len;
    let n = Vec2::new(-u.y, u.x) * half_w;
    let shoulder = a + u * (len * 0.24);
    let pts = vec![a, shoulder + n, b, shoulder - n];
    painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::new(1.3_f32, stroke)));
}

fn paint_diamond(painter: &egui::Painter, c: Pos2, r: f32, fill: Color32) {
    let pts = vec![
        Pos2::new(c.x, c.y - r),
        Pos2::new(c.x + r, c.y),
        Pos2::new(c.x, c.y + r),
        Pos2::new(c.x - r, c.y),
    ];
    painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
}

pub(super) fn dock_short_label(preset: DockPreset, lang: crate::config::i18n::Language) -> &'static str {
    match preset {
        DockPreset::ClassicRight => lang.text("经典右侧", "Classic Right"),
        DockPreset::LeftOutlinerRightProps => lang.text("左右分离", "Split Sides"),
        DockPreset::MergedRightTabs => lang.text("页签合一", "Merged Tabs"),
        DockPreset::RiggingSplitConstraints => lang.text("绑定三栏", "Rigging 3-Col"),
        DockPreset::AnimationDualTrack => lang.text("动画双轨", "Dual Track"),
        DockPreset::PluginWorkbench => lang.text("插件工作台", "Plugin Bench"),
        DockPreset::CleanPreview => lang.text("纯净预览", "Clean Preview"),
    }
}
