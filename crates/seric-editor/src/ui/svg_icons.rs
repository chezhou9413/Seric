// 统一 SVG 图标库与通用菜单/按钮组件（编译期嵌入 assets/icons/*.svg，首次解析缓存后 GPU 直接矢量绘制）

use super::svg_parser::ParsedSvg;
use super::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2};
use std::sync::OnceLock;

macro_rules! define_svg_icons {
    ($($variant:ident => $file:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum SvgIcon {
            $($variant,)*
        }

        impl SvgIcon {
            fn parsed(self) -> &'static ParsedSvg {
                match self {
                    $(
                        Self::$variant => {
                            static CACHE: OnceLock<ParsedSvg> = OnceLock::new();
                            CACHE.get_or_init(|| {
                                ParsedSvg::parse(include_str!(concat!("../../assets/icons/", $file)))
                            })
                        }
                    )*
                }
            }
        }
    };
}

define_svg_icons! {
    Export => "export.svg",
    PackageOut => "package_out.svg",
    PackageIn => "package_in.svg",
    FolderOpen => "folder_open.svg",
    Save => "save.svg",
    ImageAdd => "image_add.svg",
    LockImage => "lock_image.svg",
    Layers => "layers.svg",
    Dragon => "dragon.svg",
    Spine => "spine.svg",
    AtlasPack => "atlas_pack.svg",
    AtlasUnpack => "atlas_unpack.svg",
    Film => "film.svg",
    Sequence => "sequence.svg",
    Binary => "binary.svg",
    CheckFile => "check_file.svg",
    Reset => "reset.svg",
    Undo => "undo.svg",
    Redo => "redo.svg",
    BoneAdd => "bone_add.svg",
    Trash => "trash.svg",
    Bone => "bone.svg",
    BoneFade => "bone_fade.svg",
    XRay => "xray.svg",
    Ik => "ik.svg",
    Physics => "physics.svg",
    Curve => "curve.svg",
    Copy => "copy.svg",
    Paste => "paste.svg",
    SpeedFast => "speed_fast.svg",
    SpeedSlow => "speed_slow.svg",
    FitView => "fit_view.svg",
    KeyAdd => "key_add.svg",
    KeyDel => "key_del.svg",
    Link => "link.svg",
    Sync => "sync.svg",
    Close => "close.svg",
    Crosshair => "crosshair.svg",
    Help => "help.svg",
    Filter => "filter.svg",
    ListAll => "list_all.svg",
    Eye => "eye.svg",
    EyeOff => "eye_off.svg",
    Grid => "grid.svg",
    Onion => "onion.svg",
    PanelTree => "panel_tree.svg",
    PanelProps => "panel_props.svg",
    PanelTimeline => "panel_timeline.svg",
    Toolbar => "toolbar.svg",
    Plugin => "plugin.svg",
    Reload => "reload.svg",
    Settings => "settings.svg",
    Keyboard => "keyboard.svg",
    Layout => "layout.svg",
    Globe => "globe.svg",
    Home => "home.svg",
    Projects => "projects.svg",
    Animate => "animate.svg",
    Setup => "setup.svg",
    ArrowRight => "arrow_right.svg",
    ArrowLeft => "arrow_left.svg",
    ArrowUp => "arrow_up.svg",
    ArrowDown => "arrow_down.svg",
    BendPos => "bend_pos.svg",
    BendNeg => "bend_neg.svg",
    Chain => "chain.svg",
    Check => "check.svg",
    Solo => "solo.svg",
    Tools => "tools.svg",
    BrushAdd => "brush_add.svg",
    BrushSub => "brush_sub.svg",
    BrushSet => "brush_set.svg",
    BrushSmooth => "brush_smooth.svg",
    BrushSharpen => "brush_sharpen.svg",
    BrushGradient => "brush_gradient.svg",
    BrushErase => "brush_erase.svg",
    BrushDecay => "brush_decay.svg",
    MeshGrid => "mesh_grid.svg",
    MeshVertex => "mesh_vertex.svg",
    MeshKnife => "mesh_knife.svg",
    MeshAutoFit => "mesh_autofit.svg",
    MeshUnsubdiv => "mesh_unsubdiv.svg",
    WeightPaint => "weight_paint.svg",
    WeightBind => "weight_bind.svg",
    FalloffSmooth => "falloff_smooth.svg",
    FalloffLinear => "falloff_linear.svg",
    FalloffHard => "falloff_hard.svg",
    Select => "select.svg",
    MoveTool => "move_tool.svg",
    RotateTool => "rotate_tool.svg",
    ScaleTool => "scale_tool.svg",
    Play => "play.svg",
    Pause => "pause.svg",
    SkipStart => "skip_start.svg",
    SkipEnd => "skip_end.svg",
    LoopPlay => "loop_play.svg",
    Record => "record.svg",
    Plus => "plus.svg",
    CollapseAll => "collapse_all.svg",
    ExpandAll => "expand_all.svg",
    Locate => "locate.svg",
    ChevronDown => "chevron_down.svg",
    Particle => "particle.svg",
    Trail => "trail.svg",
    BlendPad => "blend_pad.svg",
    StateMachine => "state_machine.svg",
    Retarget => "retarget.svg",
}

impl SvgIcon {
    // 按字符串标识符解析内置 SVG 图标（供插件 UI API 动态指定按钮与标签图标）
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "export" => Some(Self::Export),
            "package" | "package_out" => Some(Self::PackageOut),
            "package_in" => Some(Self::PackageIn),
            "folder" | "folder_open" => Some(Self::FolderOpen),
            "save" => Some(Self::Save),
            "image" | "image_add" => Some(Self::ImageAdd),
            "lock_image" | "compensate_images" => Some(Self::LockImage),
            "layers" => Some(Self::Layers),
            "spine" => Some(Self::Spine),
            "atlas" | "atlas_pack" => Some(Self::AtlasPack),
            "atlas_unpack" => Some(Self::AtlasUnpack),
            "film" | "gif" => Some(Self::Film),
            "sequence" => Some(Self::Sequence),
            "binary" | "srb" => Some(Self::Binary),
            "reset" => Some(Self::Reset),
            "undo" => Some(Self::Undo),
            "redo" => Some(Self::Redo),
            "bone_add" => Some(Self::BoneAdd),
            "trash" | "delete" => Some(Self::Trash),
            "bone" => Some(Self::Bone),
            "bone_fade" => Some(Self::BoneFade),
            "xray" | "x_ray" => Some(Self::XRay),
            "ik" => Some(Self::Ik),
            "physics" => Some(Self::Physics),
            "curve" => Some(Self::Curve),
            "copy" => Some(Self::Copy),
            "paste" => Some(Self::Paste),
            "fit" | "fit_view" => Some(Self::FitView),
            "key" | "key_add" => Some(Self::KeyAdd),
            "link" => Some(Self::Link),
            "sync" | "reload" => Some(Self::Sync),
            "close" => Some(Self::Close),
            "eye" => Some(Self::Eye),
            "eye_off" => Some(Self::EyeOff),
            "grid" => Some(Self::Grid),
            "onion" => Some(Self::Onion),
            "plugin" => Some(Self::Plugin),
            "settings" => Some(Self::Settings),
            "keyboard" => Some(Self::Keyboard),
            "layout" => Some(Self::Layout),
            "home" => Some(Self::Home),
            "projects" => Some(Self::Projects),
            "animate" => Some(Self::Animate),
            "setup" => Some(Self::Setup),
            "check" => Some(Self::Check),
            "tools" => Some(Self::Tools),
            "mesh" | "mesh_grid" => Some(Self::MeshGrid),
            "weight" | "weight_paint" => Some(Self::WeightPaint),
            "weight_bind" | "hard_bind" => Some(Self::WeightBind),
            "select" => Some(Self::Select),
            "move" => Some(Self::MoveTool),
            "rotate" => Some(Self::RotateTool),
            "scale" => Some(Self::ScaleTool),
            "play" => Some(Self::Play),
            "pause" => Some(Self::Pause),
            "plus" | "add" => Some(Self::Plus),
            "locate" => Some(Self::Locate),
            "particle" | "particles" => Some(Self::Particle),
            "trail" | "ribbon" => Some(Self::Trail),
            "blend_pad" | "blendpad" => Some(Self::BlendPad),
            "state_machine" | "fsm" => Some(Self::StateMachine),
            "retarget" => Some(Self::Retarget),
            "help" | "tutorial" => Some(Self::Help),
            _ => None,
        }
    }
}

// 在任意屏幕矩形内绘制 SVG 图标
pub fn paint_svg(painter: &egui::Painter, rect: Rect, icon: SvgIcon, color: Color32) {
    icon.parsed().paint(painter, rect, color);
}

// 在行内占位绘制只读 SVG 图标
pub fn svg_inline(ui: &mut egui::Ui, icon: SvgIcon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_svg(ui.painter(), rect, icon, color);
}

// 线性混合两种 RGBA 颜色（供按钮微动效平滑过渡）
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

// 紧凑透明底 SVG 图标按钮（随全局按钮比例缩放，悬停带柔和玻璃白光微动效）
pub fn svg_icon_btn(
    ui: &mut egui::Ui,
    icon: SvgIcon,
    icon_size: f32,
    tint: Color32,
    tooltip: &str,
) -> Response {
    icon_button(ui, icon_size, tint, tooltip, |painter, rect, color| paint_svg(painter, rect, icon, color))
}

//两种图标绘制方式共用命中区域、缩放与悬停反馈。
pub(super) fn icon_button(ui: &mut egui::Ui, icon_size: f32, tint: Color32, tooltip: &str,
    paint: impl FnOnce(&egui::Painter, Rect, Color32)) -> Response {
    let pal = theme::palette();
    let bs = pal.button_scale;
    let isz = icon_size * bs;
    let btn_size = Vec2::splat((isz + 7.5 * bs).max(21.0 * bs));
    let (rect, resp) = ui.allocate_exact_size(btn_size, Sense::click());
    let hov = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.13)
    } else if resp.hovered() {
        1.0
    } else {
        0.0
    };
    if hov > 0.01 {
        let bg = lerp_color(Color32::TRANSPARENT, pal.hover_sheen, hov);
        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
        let rim = if pal.is_light {
            Color32::from_rgba_unmultiplied(40, 50, 70, (48.0 * hov) as u8)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, (64.0 * hov) as u8)
        };
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, rim), StrokeKind::Inside);
    }
    let ir = Rect::from_center_size(rect.center(), Vec2::splat(isz));
    let target_col = if pal.is_light { Color32::from_rgb(18, 22, 28) } else { Color32::WHITE };
    let col = lerp_color(tint, target_col, hov);
    paint(ui.painter(), ir, col);
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

// 带平滑微动效与亮白艺术高光的 SVG 开关图标按钮
#[allow(clippy::too_many_arguments)]
pub fn svg_toggle_btn(
    ui: &mut egui::Ui,
    icon: SvgIcon,
    btn_size: Vec2,
    icon_size: f32,
    active: bool,
    active_bg: Color32,
    tint: Color32,
    tooltip: &str,
) -> Response {
    let pal = theme::palette();
    let bs = pal.button_scale;
    let scaled_btn = btn_size * bs;
    let scaled_icon = icon_size * bs;
    let (rect, resp) = ui.allocate_exact_size(scaled_btn, Sense::click());
    let hov = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.13)
    } else if resp.hovered() {
        1.0
    } else {
        0.0
    };
    let act = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("act"), active, 0.15)
    } else if active {
        1.0
    } else {
        0.0
    };

    let (eff_active_bg, eff_active_fg) = if pal.mono_white_buttons {
        (pal.active_btn_fill, pal.active_btn_fg)
    } else {
        (active_bg, theme::text_on_fill(active_bg))
    };
    let idle_bg = lerp_color(Color32::TRANSPARENT, pal.hover_sheen, hov);
    let bg = lerp_color(idle_bg, eff_active_bg, act);
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    }
    let rim_alpha = (act * 96.0 + hov * 52.0).min(130.0) as u8;
    if rim_alpha > 4 {
        let rim = if pal.is_light && !active {
            Color32::from_rgba_unmultiplied(30, 40, 60, rim_alpha / 2)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, rim_alpha)
        };
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, rim), StrokeKind::Inside);
    }
    let ir = Rect::from_center_size(rect.center(), Vec2::splat(scaled_icon));
    let hov_fg = if pal.is_light { Color32::from_rgb(20, 24, 30) } else { Color32::WHITE };
    let col = lerp_color(lerp_color(tint, hov_fg, hov), eff_active_fg, act);
    paint_svg(ui.painter(), ir, icon, col);
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

// 紧凑胶囊按钮（左 SVG 图标 + 简短标签，带平滑高光过渡与亮白极简艺术风格支持）
#[allow(clippy::too_many_arguments)]
pub fn svg_chip_btn(
    ui: &mut egui::Ui,
    icon: SvgIcon,
    icon_col: Color32,
    label: &str,
    active: bool,
    active_bg: Color32,
    tooltip: &str,
) -> Response {
    let pal = theme::palette();
    let bs = pal.button_scale;
    let font = egui::FontId::proportional((pal.font_size - 1.2).max(9.5));
    let (eff_active_bg, eff_active_fg) = if pal.mono_white_buttons {
        (pal.active_btn_fill, pal.active_btn_fg)
    } else {
        (active_bg, theme::text_on_fill(active_bg))
    };
    let fg_col = if active { eff_active_fg } else { pal.text_primary };
    let pad_x = 6.5 * bs;
    let icon_sz = 12.5 * bs;
    let gap = 4.0 * bs;
    let room = ui.max_rect().width().max(1.0);
    let text_galley = theme::fitted_text(ui, label, font, fg_col, room - 2.0 * pad_x - icon_sz - gap, 1);
    let w = (2.0 * pad_x + icon_sz + gap + text_galley.size().x).min(room);
    let h = (21.5 * bs).max(text_galley.size().y + 6.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());

    let hov = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.13)
    } else if resp.hovered() {
        1.0
    } else {
        0.0
    };
    let act = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("act"), active, 0.15)
    } else if active {
        1.0
    } else {
        0.0
    };
    let base_bg = lerp_color(pal.bg_input, pal.bg_input_hover, hov);
    let bg = lerp_color(base_bg, eff_active_bg, act);
    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    let rim = if active {
        Color32::from_rgba_unmultiplied(255, 255, 255, 86)
    } else if hov > 0.05 {
        if pal.is_light {
            Color32::from_rgba_unmultiplied(40, 50, 70, (60.0 * hov) as u8)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, (72.0 * hov) as u8)
        }
    } else {
        pal.border_subtle
    };
    ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, rim), StrokeKind::Inside);

    let ir = Rect::from_center_size(
        Pos2::new(rect.left() + pad_x + icon_sz * 0.5, rect.center().y),
        Vec2::splat(icon_sz),
    );
    paint_svg(ui.painter(), ir, icon, lerp_color(icon_col, eff_active_fg, act));
    let text_pos = Pos2::new(
        rect.left() + pad_x + icon_sz + gap,
        rect.center().y - text_galley.size().y * 0.5,
    );
    let truncated = text_galley.elided;
    ui.painter().with_clip_rect(rect).galley(text_pos, text_galley, fg_col);
    if !tooltip.is_empty() { resp.on_hover_text(tooltip) }
    else if truncated { resp.on_hover_text(label) }
    else { resp }

}

// 统一矢量下拉菜单项（左 SVG 图标 + 文本 + 右对齐快捷键提示 + 平滑悬停光晕）
pub fn svg_menu_item(
    ui: &mut egui::Ui,
    icon: SvgIcon,
    icon_col: Color32,
    label: &str,
    shortcut: Option<&str>,
) -> Response {
    let pal = theme::palette();
    let bs = pal.button_scale;
    let font = egui::FontId::proportional(pal.font_size);
    let sc_font = egui::FontId::monospace((pal.font_size - 2.0).max(9.0));
    let sc_galley = shortcut.map(|s| {
        ui.painter()
            .layout_no_wrap(s.to_string(), sc_font, pal.text_muted)
    });
    let sc_w = sc_galley.as_ref().map(|g| g.size().x + 18.0).unwrap_or(0.0);
    let room = ui.ctx().screen_rect().width() - 18.0;
    let lbl_galley = theme::fitted_text(ui, label, font, pal.text_primary, room - sc_w - 38.0, 1);
    let min_w = (38.0 + lbl_galley.size().x + sc_w).max(ui.available_width().max(184.0)).min(room.max(1.0));
    let h = (24.5 * bs).max(lbl_galley.size().y + 8.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(min_w, h), Sense::click());
    let hov = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("mhov"), resp.hovered(), 0.11)
    } else if resp.hovered() {
        1.0
    } else {
        0.0
    };
    if hov > 0.01 {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), lerp_color(Color32::TRANSPARENT, pal.bg_input_hover, hov));
    }
    let ir = Rect::from_center_size(
        Pos2::new(rect.left() + 13.5, rect.center().y),
        Vec2::splat(13.5 * bs.clamp(0.85, 1.25)),
    );
    let hov_ic = if pal.is_light { pal.accent_primary } else { Color32::WHITE };
    paint_svg(ui.painter(), ir, icon, lerp_color(icon_col, hov_ic, hov * 0.65));
    let text_pos = Pos2::new(rect.left() + 27.0, rect.center().y - lbl_galley.size().y * 0.5);
    let resp = if lbl_galley.elided { resp.on_hover_text(label) } else { resp };
    ui.painter().with_clip_rect(rect).galley(text_pos, lbl_galley, pal.text_primary);
    if let Some(sg) = sc_galley {
        let sx = rect.right() - sg.size().x - 8.0;
        let sy = rect.center().y - sg.size().y * 0.5;
        ui.painter().with_clip_rect(rect).galley(Pos2::new(sx, sy), sg, pal.text_muted);
    }
    resp
}

// 带左侧 SVG 图标与右侧勾选指示的下拉菜单复选行
pub fn svg_menu_checkbox(
    ui: &mut egui::Ui,
    icon: SvgIcon,
    icon_col: Color32,
    checked: &mut bool,
    label: &str,
) -> bool {
    let pal = theme::palette();
    let bs = pal.button_scale;
    let font = egui::FontId::proportional(pal.font_size);
    let room = ui.ctx().screen_rect().width() - 18.0;
    let lbl_galley = theme::fitted_text(ui, label, font, pal.text_primary, room - 56.0, 1);
    let min_w = (56.0 + lbl_galley.size().x).max(ui.available_width().max(184.0)).min(room.max(1.0));
    let h = (24.5 * bs).max(lbl_galley.size().y + 8.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(min_w, h), Sense::click());
    let hov = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("mchov"), resp.hovered(), 0.11)
    } else if resp.hovered() {
        1.0
    } else {
        0.0
    };
    if hov > 0.01 {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), lerp_color(Color32::TRANSPARENT, pal.bg_input_hover, hov));
    }
    let ir = Rect::from_center_size(
        Pos2::new(rect.left() + 13.5, rect.center().y),
        Vec2::splat(13.5 * bs.clamp(0.85, 1.25)),
    );
    let ic = if *checked { icon_col } else { pal.text_muted };
    paint_svg(ui.painter(), ir, icon, ic);
    let text_pos = Pos2::new(rect.left() + 27.0, rect.center().y - lbl_galley.size().y * 0.5);
    let resp = if lbl_galley.elided { resp.on_hover_text(label) } else { resp };
    ui.painter().with_clip_rect(rect).galley(text_pos, lbl_galley, pal.text_primary);
    if *checked {
        let cr = Rect::from_center_size(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            Vec2::splat(12.0),
        );
        paint_svg(ui.painter(), cr, SvgIcon::Check, pal.accent_warm);
    }
    if resp.clicked() {
        *checked = !*checked;
        true
    } else {
        false
    }
}
