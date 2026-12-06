// 动态艺术主题配色体系（5 套内置预设 + 自定义取色 + 全局字号/按钮大小实时联动 + 流畅微动效）

use crate::config::settings::{EditorConfig, ThemePreset};
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, Stroke, TextStyle, Vec2};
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
    v.override_text_color = Some(pal.text_primary);
    v.panel_fill = pal.bg_panel;
    v.window_fill = pal.bg_subpanel;
    v.faint_bg_color = pal.bg_subheader;
    v.extreme_bg_color = pal.bg_input;
    v.code_bg_color = pal.bg_input;
    v.window_stroke = Stroke::new(1.0_f32, pal.border_subtle);
    v.window_corner_radius = CornerRadius::same(7);
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_light { 42 } else { 155 }),
    };

    v.selection.bg_fill = pal.accent_primary;
    v.selection.stroke = Stroke::new(1.0_f32, text_on_fill(pal.accent_primary));

    let r = CornerRadius::same(5);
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

    // 悬停加入通透象牙白细边高光，提升整体艺术呼吸感
    v.widgets.hovered.bg_fill = pal.bg_input_hover;
    v.widgets.hovered.weak_bg_fill = pal.bg_elevated;
    v.widgets.hovered.bg_stroke = Stroke::new(
        1.0_f32,
        if pal.is_light {
            pal.accent_primary
        } else {
            Color32::from_rgba_unmultiplied(245, 248, 255, 118)
        },
    );
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, if pal.is_light { Color32::BLACK } else { Color32::WHITE });
    v.widgets.hovered.corner_radius = r;

    v.widgets.active.bg_fill = pal.bg_input_active;
    v.widgets.active.weak_bg_fill = pal.bg_elevated;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent_primary);
    //egui 的加粗标题同样读取 active.fg_stroke，正文背景和按下背景都要能显示这个前景色。
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    v.widgets.active.corner_radius = r;

    style.visuals = v;
    ctx.set_style(style);
}

//依照背景的相对亮度选择对比度较高的黑字或白字。
pub fn text_on_fill(fill: Color32) -> Color32 {
    let rgb = egui::Rgba::from(fill);
    let luminance = 0.2126 * rgb.r() + 0.7152 * rgb.g() + 0.0722 * rgb.b();
    if luminance > 0.179 { Color32::BLACK } else { Color32::WHITE }
}

fn palette_from_preset(preset: ThemePreset, font_size: f32, button_scale: f32, animations: bool) -> LivePalette {
    match preset {
        ThemePreset::ObsidianNight => LivePalette {
            bg_panel: Color32::from_rgb(26, 28, 34),
            bg_subpanel: Color32::from_rgb(35, 38, 46),
            bg_header: Color32::from_rgb(20, 22, 27),
            bg_subheader: Color32::from_rgb(31, 34, 41),
            bg_timeline: Color32::from_rgb(23, 25, 30),
            bg_input: Color32::from_rgb(22, 24, 30),
            bg_input_hover: Color32::from_rgb(46, 51, 62),
            bg_input_active: Color32::from_rgb(17, 19, 24),
            bg_elevated: Color32::from_rgb(48, 53, 64),
            border_dark: Color32::from_rgb(14, 16, 20),
            border_subtle: Color32::from_rgb(56, 62, 75),
            accent_primary: Color32::from_rgb(76, 138, 226),
            accent_warm: Color32::from_rgb(242, 174, 72),
            text_primary: Color32::from_rgb(236, 239, 246),
            text_muted: Color32::from_rgb(150, 158, 174),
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
            bg_header: Color32::from_rgb(232, 229, 222),
            bg_subheader: Color32::from_rgb(238, 236, 230),
            bg_timeline: Color32::from_rgb(236, 234, 228),
            bg_input: Color32::from_rgb(255, 255, 255),
            bg_input_hover: Color32::from_rgb(228, 232, 240),
            bg_input_active: Color32::from_rgb(218, 224, 236),
            bg_elevated: Color32::from_rgb(246, 244, 239),
            border_dark: Color32::from_rgb(206, 202, 194),
            border_subtle: Color32::from_rgb(214, 210, 202),
            accent_primary: Color32::from_rgb(52, 112, 202),
            accent_warm: Color32::from_rgb(212, 116, 48),
            text_primary: Color32::from_rgb(30, 34, 42),
            text_muted: Color32::from_rgb(104, 110, 122),
            active_btn_fill: Color32::from_rgb(36, 42, 52),
            active_btn_fg: Color32::from_rgb(252, 252, 254),
            hover_sheen: Color32::from_rgba_unmultiplied(30, 40, 60, 14),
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
        text_primary: Color32::from_rgb(text[0], text[1], text[2]),
        text_muted: Color32::from_rgb(
            ((text[0] as u16 * 3 + bg[0] as u16 * 2) / 5) as u8,
            ((text[1] as u16 * 3 + bg[1] as u16 * 2) / 5) as u8,
            ((text[2] as u16 * 3 + bg[2] as u16 * 2) / 5) as u8,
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

// 渲染带细轮廓与舒适内边距的抬升折叠卡片（实时跟随主题与字号）
pub fn sub_panel(
    ui: &mut egui::Ui,
    title: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut egui::Ui),
) {
    let pal = palette();
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::CollapsingHeader::new(
                egui::RichText::new(title)
                    .strong()
                    .size(pal.font_size)
                    .color(pal.text_primary),
            )
            .default_open(default_open)
            .show(ui, |ui| {
                ui.add_space(4.0);
                add_body(ui);
            });
        });
    ui.add_space(6.0);
}

// 渲染单轴带左侧色标的紧凑数值拖动条
pub fn axis_drag_value(
    ui: &mut egui::Ui,
    label: &str,
    axis_color: Color32,
    value: &mut f32,
    speed: f64,
    suffix: &str,
) -> egui::Response {
    let pal = palette();
    let row_h = (19.0 * pal.button_scale).clamp(17.0, 26.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(3.0, row_h - 1.0), egui::Sense::hover());
        ui.painter().rect_filled(bar_rect, CornerRadius::same(1), axis_color);
        ui.add_sized(
            [42.0, row_h - 1.0],
            egui::Label::new(egui::RichText::new(label).size(pal.font_size - 1.0).color(pal.text_muted))
                .truncate(),
        ).on_hover_text(label);
        let mut drag = egui::DragValue::new(value).speed(speed);
        if !suffix.is_empty() {
            drag = drag.suffix(suffix);
        }
        ui.add_sized([ui.available_width().max(48.0), row_h], drag)
    })
    .inner
}

// 渲染紧凑的 X/Y 并排双列轴向拖动行，压缩面板垂直占用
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
    let row_h = (19.0 * pal.button_scale).clamp(17.0, 26.0);
    if ui.available_width() < 174.0 {
        ui.label(group_label);
        let rx = axis_drag_value(ui, "X", col_x, x, speed, suffix);
        let ry = axis_drag_value(ui, "Y", col_y, y, speed, suffix);
        return (rx, ry);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_sized(
            [36.0, row_h],
            egui::Label::new(egui::RichText::new(group_label).size(pal.font_size - 1.0).color(pal.text_muted))
                .truncate(),
        ).on_hover_text(group_label);
        let half = ((ui.available_width() - 4.0) * 0.5).max(56.0);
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
            let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, row_h - 2.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, CornerRadius::same(1), axis_color);
            ui.add(
                egui::Label::new(egui::RichText::new(tag).size(11.0).color(axis_color))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
            let mut drag = egui::DragValue::new(value).speed(speed);
            if !suffix.is_empty() {
                drag = drag.suffix(suffix);
            }
            ui.add_sized([ui.available_width().max(36.0), row_h], drag)
        },
    )
    .inner
}

// 绘制编辑器工作区顶部页签（带平滑激活底线与微动效）
pub fn workspace_tab(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let pal = palette();
    let fill = if active { pal.bg_subpanel } else { Color32::TRANSPARENT };
    let text_color = if active { pal.text_primary } else { pal.text_muted };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(pal.font_size - 0.5).color(text_color))
            .sense(egui::Sense::click_and_drag())
            .fill(fill)
            .stroke(if active {
                Stroke::new(1.0_f32, pal.border_subtle)
            } else {
                Stroke::NONE
            })
            .corner_radius(CornerRadius::same(5)),
    );
    let anim_t = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("ws_tab"), active, 0.16)
    } else if active {
        1.0
    } else {
        0.0
    };
    if anim_t > 0.02 {
        let r = resp.rect;
        let half_w = (r.width() * 0.5 - 4.0).max(2.0) * anim_t;
        let underline = Rect::from_min_max(
            egui::Pos2::new(r.center().x - half_w, r.bottom() - 2.0),
            egui::Pos2::new(r.center().x + half_w, r.bottom()),
        );
        ui.painter()
            .rect_filled(underline, CornerRadius::same(1), pal.accent_warm);
    }
    resp
}

//按可用像素宽度排版，单行控件溢出显示省略号，多行卡片用排版结果决定高度。
pub fn fitted_text(ui: &egui::Ui, text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    if rows == 1 { job.wrap.break_anywhere = true; }
    ui.fonts(|fonts| fonts.layout_job(job))
}

//空间不足时将参数名放在滑杆上方，数值输入仍可直接点击。
pub fn parameter_slider(ui: &mut egui::Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, label: &str) -> egui::Response {
    let label_width = ui.painter().layout_no_wrap(label.to_owned(), egui::TextStyle::Body.resolve(ui.style()), palette().text_primary).size().x;
    let width = ui.available_width();
    if width >= ui.spacing().slider_width + label_width + 62.0 {
        ui.add(egui::Slider::new(value, range).text(label))
    } else {
        ui.vertical(|ui| {
            ui.label(label);
            ui.spacing_mut().slider_width = (width - 54.0).clamp(16.0, 124.0);
            ui.add(egui::Slider::new(value, range))
        }).inner
    }
}
