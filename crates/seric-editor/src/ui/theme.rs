//编辑器主题、控件尺寸和共用表单布局。

use crate::config::settings::{EditorConfig, ThemePreset};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

//坐标轴和关键帧沿用各自的识别色。
pub const AUTO_KEY_RED: Color32 = Color32::from_rgb(222, 72, 76);

pub const AXIS_X: Color32 = Color32::from_rgb(228, 86, 92);
pub const AXIS_Y: Color32 = Color32::from_rgb(108, 192, 92);
pub const AXIS_ROT: Color32 = Color32::from_rgb(86, 154, 240);
pub const KEY_YELLOW: Color32 = Color32::from_rgb(242, 198, 72);
pub const MODE_MESH_EDIT: Color32 = Color32::from_rgb(42, 186, 162);
pub const MODE_WEIGHT_PAINT: Color32 = Color32::from_rgb(220, 92, 148);


// 实时生效的主题色板与尺寸参数（通过 thread_local 零锁读取）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LivePalette {
    pub bg_panel: Color32,
    pub bg_subpanel: Color32,
    pub bg_header: Color32,
    pub bg_subheader: Color32,
    pub bg_timeline: Color32,
    pub bg_input: Color32,
    pub bg_input_hover: Color32,
    pub bg_input_active: Color32,
    pub bg_elevated: Color32,
    pub border_dark: Color32,
    pub border_subtle: Color32,
    pub accent_primary: Color32,
    pub accent_warm: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub active_btn_fill: Color32,
    pub active_btn_fg: Color32,
    pub hover_sheen: Color32,
    pub is_light: bool,
    pub mono_white_buttons: bool,
    pub font_size: f32,
    pub button_scale: f32,
    pub animations: bool,
}

impl Default for LivePalette {
    fn default() -> Self {
        palette_from_preset(ThemePreset::ObsidianNight, 12.5, 1.0, true)
    }
}

thread_local! {
    static ACTIVE_PALETTE: Cell<LivePalette> = Cell::new(LivePalette::default());
    static LAST_APPLIED: RefCell<HashMap<egui::ViewportId, LivePalette>> = RefCell::new(HashMap::new());
}

// 获取当前实时生效的主题调色板与缩放参数
pub fn palette() -> LivePalette {
    ACTIVE_PALETTE.with(|c| c.get())
}

// 启动时应用默认主题（供 main.rs 初始回调使用）
pub fn apply_default_theme(ctx: &egui::Context) {
    apply_theme_from_config(ctx, &EditorConfig::default());
}

// 为任意骨骼生成高区分度蒙皮标识色（供视口权重覆盖层与属性权重面板共用）
pub fn bone_weight_color(bone_idx: usize) -> Color32 {
    const PALETTE: [Color32; 12] = [
        Color32::from_rgb(245, 146, 66),
        Color32::from_rgb(76, 214, 188),
        Color32::from_rgb(104, 168, 252),
        Color32::from_rgb(238, 102, 146),
        Color32::from_rgb(184, 134, 248),
        Color32::from_rgb(138, 224, 106),
        Color32::from_rgb(246, 210, 76),
        Color32::from_rgb(252, 114, 96),
        Color32::from_rgb(88, 206, 240),
        Color32::from_rgb(218, 168, 116),
        Color32::from_rgb(122, 232, 162),
        Color32::from_rgb(232, 132, 224),
    ];
    PALETTE[bone_idx % PALETTE.len()]
}

// 根据用户偏好配置动态计算并刷新全局 egui 样式、字号、按钮尺寸与色彩体系
pub fn apply_theme_from_config(ctx: &egui::Context, cfg: &EditorConfig) {
    let font_size = cfg.font_size.clamp(10.0, 18.0);
    let btn_scale = cfg.button_scale.clamp(0.80, 1.45);
    let pal = if cfg.custom_colors {
        palette_from_custom(
            cfg.custom_bg_rgb,
            cfg.custom_accent_rgb,
            cfg.custom_text_rgb,
            font_size,
            btn_scale,
            cfg.enable_animations,
        )
    } else {
        palette_from_preset(cfg.theme_preset, font_size, btn_scale, cfg.enable_animations)
    };

    ACTIVE_PALETTE.with(|c| c.set(pal));
    let vp_id = ctx.viewport_id();
    let changed = LAST_APPLIED.with(|map| {
        let mut map = map.borrow_mut();
        if map.get(&vp_id) == Some(&pal) {
            false
        } else {
            map.insert(vp_id, pal);
            true
        }
    });
    if !changed {
        return;
    }

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(5.5 * btn_scale, 4.5 * btn_scale);
    style.spacing.button_padding = Vec2::new(7.0 * btn_scale, 3.5 * btn_scale);
    style.spacing.window_margin = Margin::same((8.0 * btn_scale).round() as i8);
    style.spacing.indent = 14.0;
    style.spacing.interact_size = Vec2::new(24.0 * btn_scale, 20.0 * btn_scale);
    style.spacing.scroll.bar_width = 7.0;

    style.text_styles.insert(TextStyle::Small, FontId::new((font_size - 2.0).max(9.0), FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(font_size, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(font_size - 0.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(font_size - 1.0, FontFamily::Monospace));
    style.text_styles.insert(TextStyle::Heading, FontId::new(font_size + 4.0, FontFamily::Proportional));

    let mut v = if pal.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.hyperlink_color = pal.accent_primary;
    v.warn_fg_color = pal.accent_warm;
    v.override_text_color = Some(pal.text_primary);
    v.panel_fill = pal.bg_panel;
    v.window_fill = pal.bg_subpanel;
    v.faint_bg_color = pal.bg_subheader;
    v.extreme_bg_color = pal.bg_input;
    v.code_bg_color = pal.bg_input;
    v.window_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    v.window_corner_radius = CornerRadius::same(4);
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_light { 42 } else { 155 }),
    };

    //原生列表和文本选区沿用正文前景色，浅色主题也保留足够反差。
    v.selection.bg_fill = pal.bg_panel.lerp_to_gamma(pal.accent_primary, if pal.is_light { 0.2 } else { 0.3 });
    v.selection.stroke = Stroke::new(1.0_f32, pal.text_primary);

    let r = CornerRadius::same(3);
    v.widgets.noninteractive.bg_fill = pal.bg_panel;
    v.widgets.noninteractive.weak_bg_fill = pal.bg_subpanel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border_dark);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    v.widgets.noninteractive.corner_radius = r;

    v.widgets.inactive.bg_fill = pal.bg_input;
    v.widgets.inactive.weak_bg_fill = pal.bg_subheader;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    v.widgets.inactive.corner_radius = r;

    //悬停只提高底色对比度，主题色描边留给正在操作的控件。
    v.widgets.hovered.bg_fill = pal.bg_input_hover;
    v.widgets.hovered.weak_bg_fill = if pal.is_light { pal.bg_input_hover } else { pal.bg_elevated };
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border_subtle.lerp_to_gamma(pal.text_muted, 0.4));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, if pal.is_light { Color32::BLACK } else { Color32::WHITE });
    v.widgets.hovered.corner_radius = r;

    v.widgets.active.bg_fill = pal.bg_input_active;
    v.widgets.active.weak_bg_fill = if pal.is_light { pal.bg_input_active } else { pal.bg_elevated };
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent_primary);
    //egui 的加粗标题同样读取 active.fg_stroke，正文背景和按下背景都要能显示这个前景色。
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    v.widgets.active.corner_radius = r;

    v.widgets.open.bg_fill = pal.bg_subpanel;
    v.widgets.open.weak_bg_fill = pal.bg_elevated;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, pal.accent_primary);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    v.widgets.open.corner_radius = r;

    style.visuals = v;
    ctx.set_theme(if pal.is_light {
        egui::ThemePreference::Light
    } else {
        egui::ThemePreference::Dark
    });
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style(style);
}

//依照背景的相对亮度选择对比度较高的黑字或白字（半透明填充先与面板底色合成再判断）。
pub fn text_on_fill(fill: Color32) -> Color32 {
    let eff = if fill.a() < 255 {
        let bg = palette().bg_panel;
        let inv_a = 1.0 - fill.a() as f32 / 255.0;
        let comp = |premul: u8, b: u8| -> u8 {
            (premul as f32 + b as f32 * inv_a).round().clamp(0.0, 255.0) as u8
        };
        Color32::from_rgb(
            comp(fill.r(), bg.r()),
            comp(fill.g(), bg.g()),
            comp(fill.b(), bg.b()),
        )
    } else {
        fill
    };
    let rgb = egui::Rgba::from(eff);
    let luminance = 0.2126 * rgb.r() + 0.7152 * rgb.g() + 0.0722 * rgb.b();
    if luminance > 0.179 { Color32::BLACK } else { Color32::WHITE }
}

// 将深色模式设计的亮彩/粉彩语义色在亮色主题下自动压深为高对比度墨彩，保证浅色底清晰易读
pub fn ink_color(c: Color32) -> Color32 {
    if !palette().is_light {
        return c;
    }
    let luma = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if luma <= 118.0 {
        return c;
    }
    let scale = (114.0 / luma).clamp(0.42, 0.85);
    Color32::from_rgba_unmultiplied(
        (c.r() as f32 * scale).round().clamp(0.0, 255.0) as u8,
        (c.g() as f32 * scale).round().clamp(0.0, 255.0) as u8,
        (c.b() as f32 * scale).round().clamp(0.0, 255.0) as u8,
        c.a(),
    )
}

fn palette_from_preset(preset: ThemePreset, font_size: f32, button_scale: f32, animations: bool) -> LivePalette {
    match preset {
        ThemePreset::ObsidianNight => LivePalette {
            bg_panel: Color32::from_rgb(33, 36, 40),
            bg_subpanel: Color32::from_rgb(42, 46, 51),
            bg_header: Color32::from_rgb(25, 27, 30),
            bg_subheader: Color32::from_rgb(38, 41, 46),
            bg_timeline: Color32::from_rgb(28, 30, 34),
            bg_input: Color32::from_rgb(24, 26, 29),
            bg_input_hover: Color32::from_rgb(54, 59, 65),
            bg_input_active: Color32::from_rgb(19, 21, 24),
            bg_elevated: Color32::from_rgb(49, 53, 59),
            border_dark: Color32::from_rgb(16, 18, 20),
            border_subtle: Color32::from_rgb(63, 68, 75),
            accent_primary: Color32::from_rgb(128, 175, 225),
            accent_warm: Color32::from_rgb(229, 181, 99),
            text_primary: Color32::from_rgb(226, 229, 232),
            text_muted: Color32::from_rgb(165, 173, 182),
            active_btn_fill: Color32::from_rgb(244, 246, 250),
            active_btn_fg: Color32::from_rgb(20, 22, 28),
            hover_sheen: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
            is_light: false,
            mono_white_buttons: false,
            font_size,
            button_scale,
            animations,
        },
        ThemePreset::MidnightIndigo => LivePalette {
            bg_panel: Color32::from_rgb(18, 23, 36),
            bg_subpanel: Color32::from_rgb(26, 33, 50),
            bg_header: Color32::from_rgb(14, 18, 29),
            bg_subheader: Color32::from_rgb(23, 29, 44),
            bg_timeline: Color32::from_rgb(16, 21, 33),
            bg_input: Color32::from_rgb(15, 20, 32),
            bg_input_hover: Color32::from_rgb(36, 47, 70),
            bg_input_active: Color32::from_rgb(12, 16, 26),
            bg_elevated: Color32::from_rgb(40, 52, 78),
            border_dark: Color32::from_rgb(10, 14, 22),
            border_subtle: Color32::from_rgb(46, 60, 88),
            accent_primary: Color32::from_rgb(64, 192, 236),
            accent_warm: Color32::from_rgb(122, 226, 210),
            text_primary: Color32::from_rgb(232, 240, 252),
            text_muted: Color32::from_rgb(138, 158, 188),
            active_btn_fill: Color32::from_rgb(236, 246, 255),
            active_btn_fg: Color32::from_rgb(16, 24, 40),
            hover_sheen: Color32::from_rgba_unmultiplied(180, 230, 255, 24),
            is_light: false,
            mono_white_buttons: false,
            font_size,
            button_scale,
            animations,
        },
        ThemePreset::SakuraInk => LivePalette {
            bg_panel: Color32::from_rgb(30, 24, 30),
            bg_subpanel: Color32::from_rgb(42, 34, 42),
            bg_header: Color32::from_rgb(24, 19, 25),
            bg_subheader: Color32::from_rgb(37, 30, 38),
            bg_timeline: Color32::from_rgb(27, 22, 28),
            bg_input: Color32::from_rgb(25, 20, 26),
            bg_input_hover: Color32::from_rgb(58, 46, 58),
            bg_input_active: Color32::from_rgb(20, 16, 22),
            bg_elevated: Color32::from_rgb(64, 50, 62),
            border_dark: Color32::from_rgb(16, 12, 18),
            border_subtle: Color32::from_rgb(74, 58, 72),
            accent_primary: Color32::from_rgb(232, 114, 148),
            accent_warm: Color32::from_rgb(246, 186, 144),
            text_primary: Color32::from_rgb(246, 238, 242),
            text_muted: Color32::from_rgb(172, 152, 166),
            active_btn_fill: Color32::from_rgb(252, 242, 246),
            active_btn_fg: Color32::from_rgb(36, 22, 32),
            hover_sheen: Color32::from_rgba_unmultiplied(255, 220, 235, 24),
            is_light: false,
            mono_white_buttons: false,
            font_size,
            button_scale,
            animations,
        },
        ThemePreset::PaperLight => LivePalette {
            bg_panel: Color32::from_rgb(242, 240, 235),
            bg_subpanel: Color32::from_rgb(252, 251, 248),
            bg_header: Color32::from_rgb(230, 227, 220),
            bg_subheader: Color32::from_rgb(237, 235, 229),
            bg_timeline: Color32::from_rgb(235, 233, 227),
            bg_input: Color32::from_rgb(255, 255, 255),
            bg_input_hover: Color32::from_rgb(224, 229, 238),
            bg_input_active: Color32::from_rgb(212, 220, 234),
            bg_elevated: Color32::from_rgb(245, 243, 238),
            border_dark: Color32::from_rgb(190, 186, 178),
            border_subtle: Color32::from_rgb(202, 198, 188),
            accent_primary: Color32::from_rgb(32, 92, 186),
            accent_warm: Color32::from_rgb(186, 88, 22),
            text_primary: Color32::from_rgb(20, 24, 32),
            text_muted: Color32::from_rgb(76, 84, 98),
            active_btn_fill: Color32::from_rgb(32, 38, 48),
            active_btn_fg: Color32::from_rgb(252, 252, 254),
            hover_sheen: Color32::from_rgba_unmultiplied(30, 40, 60, 16),
            is_light: true,
            mono_white_buttons: false,
            font_size,
            button_scale,
            animations,
        },
        ThemePreset::MonoStudio => LivePalette {
            bg_panel: Color32::from_rgb(22, 22, 24),
            bg_subpanel: Color32::from_rgb(31, 31, 34),
            bg_header: Color32::from_rgb(16, 16, 18),
            bg_subheader: Color32::from_rgb(26, 26, 29),
            bg_timeline: Color32::from_rgb(19, 19, 21),
            bg_input: Color32::from_rgb(18, 18, 20),
            bg_input_hover: Color32::from_rgb(48, 48, 54),
            bg_input_active: Color32::from_rgb(14, 14, 16),
            bg_elevated: Color32::from_rgb(52, 52, 58),
            border_dark: Color32::from_rgb(10, 10, 12),
            border_subtle: Color32::from_rgb(60, 60, 66),
            accent_primary: Color32::from_rgb(246, 246, 248),
            accent_warm: Color32::from_rgb(232, 232, 236),
            text_primary: Color32::from_rgb(242, 242, 245),
            text_muted: Color32::from_rgb(148, 148, 156),
            active_btn_fill: Color32::from_rgb(248, 248, 250),
            active_btn_fg: Color32::from_rgb(18, 18, 20),
            hover_sheen: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
            is_light: false,
            mono_white_buttons: true,
            font_size,
            button_scale,
            animations,
        },
    }
}

fn palette_from_custom(
    bg: [u8; 3],
    accent: [u8; 3],
    text: [u8; 3],
    font_size: f32,
    button_scale: f32,
    animations: bool,
) -> LivePalette {
    let luma = 0.299 * bg[0] as f32 + 0.587 * bg[1] as f32 + 0.114 * bg[2] as f32;
    let is_light = luma > 135.0;
    // 自定义浅色背景时若文字仍沿用默认浅白，自动强制转为深墨色避免浅底浅字看不清
    let text_luma = 0.299 * text[0] as f32 + 0.587 * text[1] as f32 + 0.114 * text[2] as f32;
    let eff_text = if (luma - text_luma).abs() < 78.0 {
        if is_light { [22u8, 26, 34] } else { [236u8, 240, 248] }
    } else {
        text
    };
    let shift = |rgb: [u8; 3], delta: i32| -> Color32 {
        Color32::from_rgb(
            (rgb[0] as i32 + delta).clamp(0, 255) as u8,
            (rgb[1] as i32 + delta).clamp(0, 255) as u8,
            (rgb[2] as i32 + delta).clamp(0, 255) as u8,
        )
    };
    let acc_luma = 0.299 * accent[0] as f32 + 0.587 * accent[1] as f32 + 0.114 * accent[2] as f32;
    let d_sub = if is_light { 12 } else { 10 };
    let d_hdr = if is_light { -12 } else { -7 };
    let d_hov = if is_light { -16 } else { 20 };
    LivePalette {
        bg_panel: Color32::from_rgb(bg[0], bg[1], bg[2]),
        bg_subpanel: shift(bg, d_sub),
        bg_header: shift(bg, d_hdr),
        bg_subheader: shift(bg, d_sub / 2),
        bg_timeline: shift(bg, d_hdr / 2),
        bg_input: shift(bg, if is_light { 18 } else { -5 }),
        bg_input_hover: shift(bg, d_hov),
        bg_input_active: shift(bg, if is_light { -22 } else { -10 }),
        bg_elevated: shift(bg, d_hov + 4),
        border_dark: shift(bg, if is_light { -34 } else { -14 }),
        border_subtle: shift(bg, if is_light { -26 } else { 28 }),
        accent_primary: Color32::from_rgb(accent[0], accent[1], accent[2]),
        accent_warm: Color32::from_rgb(accent[0], accent[1], accent[2]),
        text_primary: Color32::from_rgb(eff_text[0], eff_text[1], eff_text[2]),
        text_muted: Color32::from_rgb(
            ((eff_text[0] as u16 * 3 + bg[0] as u16 * 2) / 5) as u8,
            ((eff_text[1] as u16 * 3 + bg[1] as u16 * 2) / 5) as u8,
            ((eff_text[2] as u16 * 3 + bg[2] as u16 * 2) / 5) as u8,
        ),
        active_btn_fill: Color32::from_rgb(accent[0], accent[1], accent[2]),
        active_btn_fg: if acc_luma > 165.0 { Color32::from_rgb(18, 20, 26) } else { Color32::WHITE },
        hover_sheen: if is_light {
            Color32::from_rgba_unmultiplied(0, 0, 0, 14)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 24)
        },
        is_light,
        mono_white_buttons: acc_luma > 215.0 && !is_light,
        font_size,
        button_scale,
        animations,
    }
}

//列表选区保留面板底色，避免大面积高亮盖过画布和关键帧。
pub fn selection_fill(pal: LivePalette) -> Color32 {
    if pal.mono_white_buttons {
        pal.active_btn_fill
    } else {
        pal.bg_panel.lerp_to_gamma(pal.accent_primary, if pal.is_light { 0.18 } else { 0.32 })
    }
}

//标题占满一行，展开后的表单不再随折叠层级向右偏移。
pub fn sub_panel(
    ui: &mut egui::Ui,
    title: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut egui::Ui),
) {
    let pal = palette();
    ui.scope(|ui| {
        let body_style = ui.style().clone();
        ui.spacing_mut().indent = 20.0;
        ui.visuals_mut().collapsing_header_frame = true;
        let idle = &mut ui.visuals_mut().widgets.inactive;
        idle.weak_bg_fill = pal.bg_subpanel;
        idle.bg_stroke = Stroke::NONE;
        idle.corner_radius = CornerRadius::ZERO;

        let width = ui.available_width() - ui.spacing().indent - ui.spacing().button_padding.x;
        let caption = fitted_text(ui, title, FontId::proportional(pal.font_size), pal.text_primary, width, 1);
        let truncated = caption.elided;
        let section = egui::CollapsingHeader::new(caption)
            .id_salt(title)
            .default_open(default_open)
            .show_unindented(ui, |ui| {
                ui.set_style(body_style);
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(6, 3))
                    .show(ui, add_body);
            });
        if truncated {
            section.header_response.on_hover_text(title);
        }
    });
}

// 属性面板与表单统一左标签列宽，保证输入、下拉、滑杆与双轴控件严格垂直对齐
pub const FORM_LABEL_W: f32 = 58.0;

// 统一紧凑表单行高
#[inline]
pub fn form_row_height() -> f32 {
    (20.0 * palette().button_scale).clamp(18.0, 26.0)
}

// 统一「左定宽标签 + 右占满控件」标准表单行（消除字数不同导致的控件左右锯齿）
pub fn form_row<R>(
    ui: &mut egui::Ui,
    label: &str,
    add_control: impl FnOnce(&mut egui::Ui, f32) -> R,
) -> R {
    form_row_with_label_w(ui, label, FORM_LABEL_W, add_control)
}

// 指定左侧标签宽度的标准表单行（适合宽窗口导出/打包等长标签表单）
pub fn form_row_with_label_w<R>(
    ui: &mut egui::Ui,
    label: &str,
    label_w: f32,
    add_control: impl FnOnce(&mut egui::Ui, f32) -> R,
) -> R {
    let pal = palette();
    let row_h = form_row_height();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let lbl_rect_resp = ui.add_sized(
            [label_w, row_h],
            egui::Label::new(
                egui::RichText::new(label)
                    .size((pal.font_size - 1.0).max(10.0))
                    .color(pal.text_muted),
            )
            .halign(egui::Align::Min)
            .truncate(),
        );
        lbl_rect_resp.on_hover_text(label);
        let ctrl_w = ui.available_width().max(44.0);
        add_control(ui, ctrl_w)
    })
    .inner
}

// 统一「左定宽标签 + 右占满下拉框」控件（替代把标签放右侧的 ComboBox::from_label）
pub fn form_combo<R>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    label: &str,
    selected_text: impl Into<egui::WidgetText>,
    add_items: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    form_row(ui, label, |ui, w| {
        egui::ComboBox::from_id_salt(id_salt)
            .width(w.max(64.0))
            .selected_text(selected_text)
            .show_ui(ui, add_items)
            .inner
    })
}

// 严格 2 等分参数行（左右各占 50%，内置短标签定宽对齐，告别杂乱折行）
pub fn form_pair_row<A, B>(
    ui: &mut egui::Ui,
    label_a: &str,
    add_a: impl FnOnce(&mut egui::Ui, f32) -> A,
    label_b: &str,
    add_b: impl FnOnce(&mut egui::Ui, f32) -> B,
) -> (A, B) {
    let pal = palette();
    let row_h = form_row_height();
    let total_w = ui.available_width().max(120.0);
    if total_w < 190.0 {
        let a = form_row(ui, label_a, add_a);
        let b = form_row(ui, label_b, add_b);
        return (a, b);
    }
    let gap = 8.0;
    let half = ((total_w - gap) * 0.5).max(80.0);
    let inner_lbl_w = (half * 0.42).clamp(38.0, 56.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let a = ui
            .allocate_ui_with_layout(
                Vec2::new(half, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_sized(
                        [inner_lbl_w, row_h],
                        egui::Label::new(
                            egui::RichText::new(label_a)
                                .size((pal.font_size - 1.2).max(10.0))
                                .color(pal.text_muted),
                        )
                        .truncate(),
                    )
                    .on_hover_text(label_a);
                    let cw = ui.available_width().max(36.0);
                    add_a(ui, cw)
                },
            )
            .inner;
        let b = ui
            .allocate_ui_with_layout(
                Vec2::new(half, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_sized(
                        [inner_lbl_w, row_h],
                        egui::Label::new(
                            egui::RichText::new(label_b)
                                .size((pal.font_size - 1.2).max(10.0))
                                .color(pal.text_muted),
                        )
                        .truncate(),
                    )
                    .on_hover_text(label_b);
                    let cw = ui.available_width().max(36.0);
                    add_b(ui, cw)
                },
            )
            .inner;
        (a, b)
    })
    .inner
}

// 渲染等宽齐整的多列按钮网格行（每列宽度一致、高度统一，避免 small_button 挤成锯齿）
pub fn equal_columns_row(
    ui: &mut egui::Ui,
    cols: usize,
    gap: f32,
    mut render_col: impl FnMut(&mut egui::Ui, usize, f32),
) -> egui::Response {
    let cols = cols.max(1);
    let total_w = ui.available_width().max(60.0);
    let col_w = ((total_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(28.0);
    let row_h = (22.0 * palette().button_scale).clamp(20.0, 28.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for ci in 0..cols {
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    render_col(ui, ci, col_w);
                },
            );
        }
    })
    .response
}

// 统一高度与内边距的齐整工具按钮（供 equal_columns_row 与操作条共用）
pub fn tidy_button(ui: &mut egui::Ui, label: &str, width: f32) -> egui::Response {
    let pal = palette();
    let row_h = (22.0 * pal.button_scale).clamp(20.0, 28.0);
    ui.add_sized(
        [width.max(28.0), row_h],
        egui::Button::new(
            egui::RichText::new(label)
                .size((pal.font_size - 1.0).max(10.0))
                .color(pal.text_primary),
        )
        .corner_radius(CornerRadius::same(4)),
    )
}

// 渲染单轴带左侧色标的紧凑数值拖动条（左侧总宽严格对齐 FORM_LABEL_W）
pub fn axis_drag_value(
    ui: &mut egui::Ui,
    label: &str,
    axis_color: Color32,
    value: &mut f32,
    speed: f64,
    suffix: &str,
) -> egui::Response {
    let pal = palette();
    let row_h = form_row_height();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
        // 左侧色标 + 标签合计占满 FORM_LABEL_W，与 form_row / axis_pair_drag_value 严格同轴
        ui.allocate_ui_with_layout(
            Vec2::new(FORM_LABEL_W, row_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(3.0, row_h - 4.0), egui::Sense::hover());
                ui.painter().rect_filled(bar_rect, CornerRadius::same(1), axis_color);
                ui.add_sized(
                    [(FORM_LABEL_W - 7.0).max(24.0), row_h],
                    egui::Label::new(
                        egui::RichText::new(label)
                            .size((pal.font_size - 1.0).max(10.0))
                            .color(pal.text_muted),
                    )
                    .halign(egui::Align::Min)
                    .truncate(),
                )
                .on_hover_text(label);
            },
        );
        let mut drag = egui::DragValue::new(value).speed(speed);
        if !suffix.is_empty() {
            drag = drag.suffix(suffix);
        }
        ui.add_sized([ui.available_width().max(48.0), row_h], drag)
    })
    .inner
}

// 渲染紧凑的 X/Y 并排双列轴向拖动行（左标签宽度严格对齐 FORM_LABEL_W）
#[allow(clippy::too_many_arguments)]
pub fn axis_pair_drag_value(
    ui: &mut egui::Ui,
    group_label: &str,
    x: &mut f32,
    y: &mut f32,
    speed: f64,
    suffix: &str,
    col_x: Color32,
    col_y: Color32,
) -> (egui::Response, egui::Response) {
    let pal = palette();
    let row_h = form_row_height();
    if ui.available_width() < 186.0 {
        return ui.vertical(|ui| {
            let rx = axis_drag_value(ui, &format!("{group_label} X"), col_x, x, speed, suffix);
            let ry = axis_drag_value(ui, &format!("{group_label} Y"), col_y, y, speed, suffix);
            (rx, ry)
        }).inner;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_sized(
            [FORM_LABEL_W, row_h],
            egui::Label::new(
                egui::RichText::new(group_label)
                    .size((pal.font_size - 1.0).max(10.0))
                    .color(pal.text_muted),
            )
            .halign(egui::Align::Min)
            .truncate(),
        )
        .on_hover_text(group_label);
        let gap = 6.0;
        let half = ((ui.available_width() - gap) * 0.5).max(52.0);
        let rx = mini_axis_cell(ui, "X", col_x, x, speed, suffix, half, row_h);
        let ry = mini_axis_cell(ui, "Y", col_y, y, speed, suffix, half, row_h);
        (rx, ry)
    })
    .inner
}

#[allow(clippy::too_many_arguments)]
fn mini_axis_cell(
    ui: &mut egui::Ui,
    tag: &str,
    axis_color: Color32,
    value: &mut f32,
    speed: f64,
    suffix: &str,
    width: f32,
    row_h: f32,
) -> egui::Response {
    ui.allocate_ui_with_layout(
        Vec2::new(width, row_h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            ui.add(
                egui::Label::new(egui::RichText::new(tag).size(11.0).strong().color(ink_color(axis_color)))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
            let mut drag = egui::DragValue::new(value).speed(speed);
            if !suffix.is_empty() {
                drag = drag.suffix(suffix);
            }
            ui.add_sized([ui.available_width().max(34.0), row_h], drag)
        },
    )
    .inner
}

//按可用像素宽度排版，单行控件溢出显示省略号，多行卡片用排版结果决定高度。
pub fn fitted_text(ui: &egui::Ui, text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    if rows == 1 { job.wrap.break_anywhere = true; }
    ui.fonts(|fonts| fonts.layout_job(job))
}

// 统一「左定宽标签 + 右占满滑杆与数值」标准滑杆行（全编辑器滑杆左缘与输入框严格对齐）
pub fn parameter_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: &str,
) -> egui::Response {
    let pal = palette();
    let row_h = form_row_height();
    let total_w = ui.available_width().max(90.0);
    if total_w < 156.0 {
        return ui
            .vertical(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size((pal.font_size - 1.0).max(10.0))
                        .color(pal.text_muted),
                );
                ui.spacing_mut().slider_width = (total_w - 52.0).clamp(24.0, 120.0);
                ui.add(egui::Slider::new(value, range))
            })
            .inner;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_sized(
            [FORM_LABEL_W, row_h],
            egui::Label::new(
                egui::RichText::new(label)
                    .size((pal.font_size - 1.0).max(10.0))
                    .color(pal.text_muted),
            )
            .truncate(),
        )
        .on_hover_text(label);
        let right_w = ui.available_width().max(72.0);
        // egui Slider 内部由「滑轨 + 数值框(约 46px)」组成，按剩余宽度精确铺满右侧
        let val_box_w = 50.0_f32;
        ui.spacing_mut().slider_width = (right_w - val_box_w).max(28.0);
        ui.add(egui::Slider::new(value, range))
    })
    .inner
}
