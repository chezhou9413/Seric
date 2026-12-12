// 商业级「导出中心」大面板：左侧 7 大格式 SVG 导航 + 右侧全格式高级参数配置 + 产物清单预览与一键导出

use crate::app::SericApp;
use crate::pages::texture_packer_ui::TextureToolTab;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Vec2};
use seric_pipeline::{ExportOptions, VideoFormat, is_ffmpeg_available};
#[path = "export_job.rs"]
mod export_job;
pub(crate) use export_job::{ExportTask, poll_export};
use std::path::{Path, PathBuf};

// 导出目标格式分类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTarget {
    EngineCharacter,
    SrbBinary,
    ProjectPackage,
    SpineJson,
    TextureAtlas,
    AnimatedGif,
    AnimatedApng,
    AnimatedWebp,
    SpriteSheet,
    PngSequence,
    SingleFramePng,
    Video,
    Html5Player,
}

impl ExportTarget {
    const ENGINE_TARGETS: &'static [Self] = &[
        Self::EngineCharacter,
        Self::SrbBinary,
        Self::ProjectPackage,
        Self::SpineJson,
        Self::TextureAtlas,
    ];
    const MEDIA_TARGETS: &'static [Self] = &[
        Self::AnimatedGif,
        Self::AnimatedApng,
        Self::AnimatedWebp,
        Self::SpriteSheet,
        Self::PngSequence,
        Self::SingleFramePng,
        Self::Video,
        Self::Html5Player,
    ];

    fn meta(self, lang: crate::config::i18n::Language) -> (SvgIcon, &'static str, &'static str) {
        match self {
            Self::EngineCharacter => (
                SvgIcon::PackageOut,
                lang.text("引擎角色包", "Engine Character"),
                lang.text("可直接交给游戏引擎的 SRB 和图集目录", "Portable SRB and atlas pages for game engines"),
            ),
            Self::SrbBinary => (
                SvgIcon::Binary,
                lang.text("运行时文件 (.srb)", "Runtime Binary (.srb)"),
                lang.text("带完整性校验的运行时资产", "Runtime asset with integrity checking"),
            ),
            Self::ProjectPackage => (
                SvgIcon::PackageOut,
                lang.text("单文件工程 (.seric)", "Single-File Project (.seric)"),
                lang.text("自包含单文件，内嵌骨架、贴图、音频与布局", "Self-contained single .seric project file"),
            ),
            Self::SpineJson => (
                SvgIcon::Spine,
                lang.text("通用骨骼 4.3 (.json / .skel)", "Standard Skeleton 4.3 (.json / .skel)"),
                lang.text("导出标准 .json、可选 .skel 二进制与 .atlas", "Interchange JSON, .skel binary & atlas"),
            ),
            Self::TextureAtlas => (
                SvgIcon::AtlasPack,
                lang.text("纹理图集", "Pack Texture Atlas"),
                lang.text("合图扩边并自动重写骨架全部 UV", "Merge loose PNGs into single atlas"),
            ),
            Self::AnimatedGif => (
                SvgIcon::Film,
                lang.text("GIF 动图", "Animated GIF"),
                lang.text("支持真透明、自定义分辨率/帧率/画质与倍速", "Transparent / solid GIF with full control"),
            ),
            Self::AnimatedApng => (
                SvgIcon::Film,
                lang.text("APNG 动图", "Animated PNG (.apng)"),
                lang.text("纯内置 8-bit 全彩半透明无损动图，无黑边杂点", "Pure built-in full-alpha lossless APNG"),
            ),
            Self::AnimatedWebp => (
                SvgIcon::Film,
                lang.text("WebP 动图", "Animated WebP (.webp)"),
                lang.text("高压缩比透明动图（需系统 FFmpeg libwebp）", "High-compression alpha WebP via FFmpeg"),
            ),
            Self::SpriteSheet => (
                SvgIcon::AtlasPack,
                lang.text("精灵图 (PNG + JSON)", "SpriteSheet (PNG + JSON)"),
                lang.text("按指定列数合并为单张整图及帧坐标清单", "Packed animation grid PNG + frame JSON"),
            ),
            Self::PngSequence => (
                SvgIcon::Sequence,
                lang.text("透明 PNG 序列帧", "Transparent PNG Sequence"),
                lang.text("自定义宽高/帧率/命名模板，可选合并雪碧图", "Frame PNGs + optional spritesheet"),
            ),
            Self::SingleFramePng => (
                SvgIcon::ImageAdd,
                lang.text("PNG 单帧", "Single Frame PNG"),
                lang.text("抓取指定时间点高清静帧（支持 2x 超采样）", "High-res snapshot at timestamp"),
            ),
            Self::Video => (
                SvgIcon::Film,
                lang.text("视频 (MP4 / WebM / AVI)", "Video Export (.mp4/.webm/.avi)"),
                lang.text("支持无依赖 AVI 或 FFmpeg H.264/透明 WebM", "Native AVI or FFmpeg MP4/Alpha WebM"),
            ),
            Self::Html5Player => (
                SvgIcon::Globe,
                lang.text("HTML5 交互预览", "Interactive HTML5 Preview"),
                lang.text("单文件自包含网页，支持切动作/换皮肤/缩放", "Standalone HTML5 player with animations & skins"),
            ),
        }
    }
}

// 导出中心全格式高级参数状态
#[derive(Debug, Clone)]
pub struct ExportState {
    pub target: ExportTarget,
    pub anim_index: usize,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub lock_aspect: bool,
    pub padding: u32,
    // 0=透明 1=深炭灰 2=纯黑 3=纯白 4=自定义RGB
    pub bg_mode: u8,
    pub custom_bg_rgb: [u8; 3],
    pub sample_time: f32,
    pub use_time_range: bool,
    pub start_time: f32,
    pub end_time: f32,
    pub speed_scale: f32,
    pub supersample_2x: bool,
    pub auto_frame: bool,
    pub margin_pct: f32,
    pub manual_zoom: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub physics_warmup: bool,
    // GIF 专属
    pub gif_speed: i32,
    pub gif_repeat: u16,
    // PNG 序列与雪碧图专属
    pub frame_prefix: String,
    pub frame_digits: usize,
    pub export_spritesheet: bool,
    pub spritesheet_cols: u32,
    pub use_crop_bounds: bool,
    pub crop_bounds: [f32; 4],
    pub edit_crop_in_viewport: bool,
    // Spine JSON / 二进制专属
    pub spine_scale: f32,
    pub spine_pretty_json: bool,
    pub spine_export_atlas: bool,
    pub spine_version: String,
    pub spine_export_skel: bool,
    // 视频与 HTML5 预览专属
    pub video_format: VideoFormat,
    pub video_include_audio: bool,
    pub html_title: String,
    // SRB / 工程包专属
    pub srb_include_physics: bool,
    pub srb_strip_unused_textures: bool,
    pub srb_only_selected_anim: bool,
    pub pkg_include_srb: bool,
    pub pkg_include_workspace: bool,
    pub pkg_strip_unused_textures: bool,
    pub pkg_pretty_json: bool,
    // 输出目录与状态
    pub output_dir: String,
    pub file_stem: String,
    pub last_output_dir: Option<PathBuf>,
    pub last_result: Option<Result<String, String>>,
}

impl Default for ExportState {
    fn default() -> Self {
        Self {
            target: ExportTarget::EngineCharacter,
            anim_index: 0,
            fps: 24,
            width: 512,
            height: 512,
            lock_aspect: true,
            padding: 2,
            bg_mode: 0,
            custom_bg_rgb: [36, 40, 48],
            sample_time: 0.0,
            use_time_range: false,
            start_time: 0.0,
            end_time: 1.0,
            speed_scale: 1.0,
            supersample_2x: false,
            auto_frame: true,
            margin_pct: 7.0,
            manual_zoom: 1.5,
            offset_x: 0.0,
            offset_y: 0.0,
            physics_warmup: true,
            gif_speed: 10,
            gif_repeat: 0,
            frame_prefix: "frame_".to_string(),
            frame_digits: 4,
            export_spritesheet: false,
            spritesheet_cols: 0,
            use_crop_bounds: false,
            crop_bounds: [-160.0, -40.0, 160.0, 280.0],
            edit_crop_in_viewport: false,
            spine_scale: 1.0,
            spine_pretty_json: true,
            spine_export_atlas: true,
            spine_version: "4.3.26".to_string(),
            spine_export_skel: true,
            video_format: if is_ffmpeg_available() { VideoFormat::Mp4H264 } else { VideoFormat::NativeAvi },
            video_include_audio: true,
            html_title: String::new(),
            srb_include_physics: true,
            srb_strip_unused_textures: false,
            srb_only_selected_anim: false,
            pkg_include_srb: true,
            pkg_include_workspace: true,
            pkg_strip_unused_textures: false,
            pkg_pretty_json: true,
            output_dir: "exports".to_string(),
            file_stem: "seric_export".to_string(),
            last_output_dir: None,
            last_result: None,
        }
    }
}

impl ExportState {
    // 切换当前工程时自动同步默认文件名、帧率、分辨率与动画索引
    pub fn sync_from_app(&mut self, skeleton_name: &str, fps: u32, res: u32, pad: u32, cur_anim: Option<usize>) {
        let safe: String = skeleton_name
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect();
        self.file_stem = if safe.trim_matches('_').is_empty() {
            "seric_export".to_string()
        } else {
            safe
        };
        self.fps = fps.clamp(8, 120);
        let r = res.clamp(128, 4096);
        self.width = r;
        self.height = r;
        self.padding = pad.clamp(1, 16);
        self.anim_index = cur_anim.unwrap_or(0);
    }

    fn resolve_bg_rgba(&self) -> [u8; 4] {
        match self.bg_mode {
            1 => [42, 42, 42, 255],
            2 => [0, 0, 0, 255],
            3 => [255, 255, 255, 255],
            4 => [self.custom_bg_rgb[0], self.custom_bg_rgb[1], self.custom_bg_rgb[2], 255],
            _ => [0, 0, 0, 0],
        }
    }

    fn build_media_opts(&self, anim_dur: f32) -> ExportOptions {
        let (st, et) = if self.use_time_range {
            let s = self.start_time.clamp(0.0, anim_dur.max(0.01));
            let e = self.end_time.clamp(s + 0.01, anim_dur.max(s + 0.01));
            (Some(s), Some(e))
        } else {
            (None, None)
        };
        ExportOptions {
            progress: None,
            anim_index: self.anim_index,
            fps: self.fps,
            width: self.width,
            height: self.height,
            zoom: self.manual_zoom,
            bg_rgba: self.resolve_bg_rgba(),
            auto_frame: self.auto_frame,
            margin_ratio: self.margin_pct / 100.0,
            offset_x: self.offset_x,
            offset_y: self.offset_y,
            start_time: st,
            end_time: et,
            speed_scale: self.speed_scale,
            supersample: if self.supersample_2x { 2 } else { 1 },
            gif_speed: self.gif_speed,
            gif_repeat: self.gif_repeat,
            physics_warmup: self.physics_warmup,
            frame_prefix: self.frame_prefix.clone(),
            frame_digits: self.frame_digits,
            export_spritesheet: self.export_spritesheet,
            spritesheet_cols: self.spritesheet_cols,
            crop_bounds: self.use_crop_bounds.then_some(self.crop_bounds),
        }
    }
}

// 渲染独立「导出中心」大面板
pub fn show_export_page(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    if !app.document.skeleton.animations.is_empty() && app.panels.export_state.anim_index >= app.document.skeleton.animations.len() {
        app.panels.export_state.anim_index = 0;
    }

    //窄窗口用下拉框切换格式，给分辨率和时间范围保留完整行宽。
    let wide = ui.available_width() >= 720.0;
    egui::TopBottomPanel::top("seric_export_top_bar")
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(pal.bg_header).inner_margin(Margin::symmetric(12, 6)))
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if wide {
                    svg_icons::svg_inline(ui, SvgIcon::Export, 14.0, pal.text_muted);
                } else {
                    let selected = app.panels.export_state.target.meta(lang).1;
                    egui::ComboBox::from_id_salt("export_format")
                        .width(ui.available_width().min(250.0))
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            ui.set_min_width(224.0);
                            show_export_targets(app, ui);
                        });
                }
                let skel = &app.document.skeleton;
                let summary = format!("{}     {} {}    {} {}    {} {}", skel.name,
                    lang.text("骨骼", "Bones"), skel.bones.len(),
                    lang.text("动画", "Animations"), skel.animations.len(),
                    lang.text("贴图", "Textures"), skel.textures.len());
                let text = egui::RichText::new(&summary).size(pal.font_size - 0.5).color(pal.text_muted);
                ui.add(egui::Label::new(text).truncate()).on_hover_text(summary);
            });
        });

    if wide {
        egui::SidePanel::left("seric_export_nav_panel")
            .resizable(false)
            .exact_width((ui.available_width() * 0.27).min(238.0))
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(pal.bg_header).inner_margin(Margin::symmetric(6, 9)))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("export_targets_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| show_export_targets(app, ui));
            });
    }

    egui::TopBottomPanel::bottom("seric_export_actions")
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(pal.bg_subheader).inner_margin(Margin::symmetric(12, 8)))
        .show_inside(ui, |ui| show_export_actions(app, ui));

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(pal.bg_panel))
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("export_config_scroll", app.panels.export_state.target as u8))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| {
                        show_export_config_body(app, ui);
                    });
                });
        });
}

//两种导航布局共享格式分组和选中逻辑。
fn show_export_targets(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    ui.spacing_mut().item_spacing.y = 2.0;
    for (label, items) in [
        (lang.text("工程与引擎", "Engine & Project"), ExportTarget::ENGINE_TARGETS),
        (lang.text("图像与媒体", "Media & Rendering"), ExportTarget::MEDIA_TARGETS),
    ] {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(label).size(pal.font_size - 1.0).color(pal.text_muted));
        });
        for &target in items {
            let (icon, title, desc) = target.meta(lang);
            let active = app.panels.export_state.target == target;
            let height = (27.0 * pal.button_scale).max(pal.font_size + 12.0);
            let size = Vec2::new(ui.available_width(), height);
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            let painter = ui.painter().with_clip_rect(rect);
            let mut color = pal.text_primary;
            if active {
                let fill = theme::selection_fill(pal);
                painter.rect_filled(rect, 3.0, fill);
                color = theme::text_on_fill(fill);
            } else if resp.hovered() || resp.has_focus() {
                painter.rect_filled(rect, 3.0, pal.bg_input_hover);
            }
            let icon_rect = Rect::from_center_size(rect.left_center() + Vec2::new(15.0, 0.0), Vec2::splat(14.0));
            svg_icons::paint_svg(&painter, icon_rect, icon, if active { color } else { pal.text_muted });
            let text = theme::fitted_text(ui, title, egui::FontId::proportional(pal.font_size), color, rect.width() - 36.0, 1);
            painter.galley(Pos2::new(rect.left() + 29.0, rect.center().y - text.size().y * 0.5), text, color);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), active, title));
            if resp.on_hover_text(format!("{title}\n{desc}")).clicked() {
                app.panels.export_state.target = target;
                app.panels.export_state.last_result = None;
            }
        }
        ui.add_space(8.0);
    }
}

//格式说明只在当前参数上方展开。
fn show_export_config_body(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let target = app.panels.export_state.target;
    let (_, title, desc) = target.meta(lang);
    ui.label(egui::RichText::new(title).size(pal.font_size + 3.0).strong());
    ui.label(egui::RichText::new(desc).size(pal.font_size - 0.5).color(pal.text_muted));
    ui.add_space(4.0);

    theme::sub_panel(ui, lang.text("输出位置与命名", "Output Destination"), true, |ui| {
        let h = theme::form_row_height();
        theme::form_row_with_label_w(ui, lang.text("输出目录", "Directory"), 88.0, |ui, w| {
            let button = 24.0 * pal.button_scale + ui.spacing().item_spacing.x;
            ui.add_sized([(w - button).max(40.0), h], egui::TextEdit::singleline(&mut app.panels.export_state.output_dir));
            if svg_icons::svg_icon_btn(ui, SvgIcon::FolderOpen, 15.0, pal.text_primary,
                lang.text("选择导出目标文件夹", "Choose output directory")).clicked()
                && let Some(dir) = rfd::FileDialog::new().pick_folder()
            {
                app.panels.export_state.output_dir = dir.display().to_string();
            }
        });
        theme::form_row_with_label_w(ui, lang.text("文件名称", "Base name"), 88.0, |ui, w| {
            ui.add_sized([w, h], egui::TextEdit::singleline(&mut app.panels.export_state.file_stem));
        });
    });

    //按格式显示相应参数。
    theme::sub_panel(ui, lang.text("导出参数", "Advanced Export Parameters"), true, |ui| {
        match target {
            ExportTarget::SrbBinary | ExportTarget::EngineCharacter => show_srb_params(app, ui),
            ExportTarget::ProjectPackage => show_package_params(app, ui),
            ExportTarget::SpineJson => show_spine_params(app, ui),
            ExportTarget::TextureAtlas => show_atlas_params(app, ui),
            ExportTarget::AnimatedGif
            | ExportTarget::AnimatedApng
            | ExportTarget::AnimatedWebp
            | ExportTarget::SpriteSheet
            | ExportTarget::PngSequence
            | ExportTarget::SingleFramePng
            | ExportTarget::Video => {
                show_media_params(app, ui, target);
            }
            ExportTarget::Html5Player => {
                show_html_params(app, ui);
            }
        }
    });

    //展开清单时才计算文件路径。
    theme::sub_panel(ui, lang.text("输出文件清单", "Output Manifest Preview"), true, |ui| {
        for p in build_preview_manifest(app) {
            ui.label(
                egui::RichText::new(format!("• {p}"))
                    .monospace()
                    .size(11.0)
                    .color(pal.text_muted),
            );
        }
    });
}

//将导出、进度、取消和最近结果固定在参数滚动区外。
fn show_export_actions(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    if let Some(result) = &app.panels.export_state.last_result {
        let (color, message) = match result {
            Ok(message) => (pal.text_primary, message),
            Err(message) => (theme::ink_color(theme::AUTO_KEY_RED), message),
        };
        ui.add(egui::Label::new(egui::RichText::new(message).color(color)).truncate())
            .on_hover_text(message);
    }
    let layout = egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true);
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 30.0), layout, |ui| {
        let btn_fill = if pal.mono_white_buttons { pal.active_btn_fill } else { pal.accent_primary };
        let btn_fg = theme::text_on_fill(btn_fill);
        if ui
            .add_enabled(app.pending_export.is_none(),
                egui::Button::new(
                    egui::RichText::new(if app.pending_export.is_some() { lang.text("正在导出…", "Exporting…") } else { lang.text("立即导出", "Export Now") })
                        .size(13.5)
                        .strong()
                        .color(btn_fg),
                )
                .fill(btn_fill)
                .corner_radius(CornerRadius::same(3))
                .min_size(Vec2::new(116.0, 30.0)),
            )
            .clicked()
        {
            export_job::start_export(app, ui.ctx());
        }

        if let Some(progress) = app.pending_export.as_ref().and_then(|task| task.progress.as_ref()) {
            let (done, total) = progress.frames();
            ui.label(format!("{done} / {total}"));
            if ui.button(lang.text("取消导出", "Cancel Export")).clicked() { progress.cancel(); }
        }
        if app.pending_export.is_none()
            && let Some(dir) = &app.panels.export_state.last_output_dir
            && svg_icons::svg_chip_btn(
                ui,
                SvgIcon::FolderOpen,
                pal.accent_warm,
                lang.text("打开输出目录", "Open Folder"),
                false,
                pal.accent_primary,
                lang.text("在文件资源管理器中定位输出文件夹", "Reveal in Explorer"),
            )
            .clicked()
            && let Err(e) = crate::platform::open_folder(std::path::Path::new(dir)) {
                app.status_message = format!("打开输出目录失败：{e}");
            }
    });
}

//配置运行时文件和引擎角色包的内容。
fn show_srb_params(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    ui.checkbox(
        &mut app.panels.export_state.srb_include_physics,
        lang.text("包含物理弹簧约束（取消则仅导出骨骼与 IK）", "Include Physics Constraints"),
    );
    ui.checkbox(
        &mut app.panels.export_state.srb_strip_unused_textures,
        lang.text("自动裁剪未被插槽/皮肤引用的冗余贴图索引", "Strip Unused Texture Entries"),
    );
    ui.checkbox(
        &mut app.panels.export_state.srb_only_selected_anim,
        lang.text("仅导出指定单条动画（适合按动作拆分包体）", "Export Only Selected Animation"),
    );
    if app.panels.export_state.srb_only_selected_anim && !app.document.skeleton.animations.is_empty() {
        show_animation_picker(app, ui, "srb_anim_pick");
        if let Some(sm) = &app.document.skeleton.state_machine {
            let names = sm.states.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ");
            ui.colored_label(theme::palette().accent_warm, format!("{} {names}", lang.text(
                "单动画导出会移除状态机和全部过渡。涉及节点", "Single-clip export removes the state machine and all transitions. Nodes",
            )));
        }
    }
    ui.add_space(4.0);
    ui.small(lang.text(
        "SRB 保存骨骼更新顺序，并使用 32 位 FNV-1a 校验和核对内容。",
        "SRB stores bone update order and a 32-bit FNV-1a checksum.",
    ));
}

fn show_package_params(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    ui.checkbox(
        &mut app.panels.export_state.pkg_include_srb,
        lang.text("附带预编译 runtime/skeleton.srb 二进制资产", "Include Precompiled runtime/skeleton.srb"),
    );
    ui.checkbox(
        &mut app.panels.export_state.pkg_include_workspace,
        lang.text("附带当前编辑器布局配置 workspace.json", "Include workspace.json Layout"),
    );
    ui.checkbox(
        &mut app.panels.export_state.pkg_strip_unused_textures,
        lang.text("跳过未被引用的冗余贴图文件", "Skip Unreferenced Textures"),
    );
    ui.checkbox(
        &mut app.panels.export_state.pkg_pretty_json,
        lang.text("project.seric 使用格式化缩进（关闭则压缩体积）", "Pretty-Print project.seric JSON"),
    );
}

fn show_spine_params(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    ui.horizontal_wrapped(|ui| {
        ui.label(lang.text("目标帧率 (FPS):", "Target FPS:"));
        for fps in [15u32, 24, 30, 60] {
            if ui.selectable_label(app.panels.export_state.fps == fps, format!("{fps}")).clicked() {
                app.panels.export_state.fps = fps;
            }
        }
        ui.add(egui::DragValue::new(&mut app.panels.export_state.fps).range(1..=120).suffix(" FPS"));
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(lang.text("骨架导出缩放倍率:", "Skeleton Scale:"));
        for sc in [0.5_f32, 1.0, 2.0] {
            if ui.selectable_label((app.panels.export_state.spine_scale - sc).abs() < 0.01, format!("{sc}x")).clicked() {
                app.panels.export_state.spine_scale = sc;
            }
        }
        ui.add(
            egui::DragValue::new(&mut app.panels.export_state.spine_scale)
                .range(0.05..=8.0)
                .speed(0.02)
                .max_decimals(2)
                .suffix("x"),
        );
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(lang.text("目标格式版本:", "Format Version:"));
        for ver in ["4.3.26", "4.1.00"] {
            if ui.selectable_label(app.panels.export_state.spine_version == ver, ver).clicked() {
                app.panels.export_state.spine_version = ver.to_string();
            }
        }
    });
    ui.add_space(4.0);
    ui.checkbox(
        &mut app.panels.export_state.spine_export_skel,
        lang.text("同时导出二进制 .skel（需要外部转换工具）", "Also Export Binary (.skel)"),
    ).on_hover_text(lang.text("将外部二进制转换工具加入 PATH，或通过环境变量指定可执行文件路径。", "Add the binary converter to PATH or configure its executable path via environment variable."));
    ui.checkbox(
        &mut app.panels.export_state.spine_pretty_json,
        lang.text("美化缩进 JSON（关闭以输出最小体积压缩 JSON）", "Pretty-Print JSON (off = minified)"),
    );
    ui.checkbox(
        &mut app.panels.export_state.spine_export_atlas,
        lang.text("同步生成配套 .atlas 并复制贴图 PNG", "Write Companion .atlas & Copy PNGs"),
    );
    let has_particles = app
        .document
        .skeleton
        .attachments()
        .any(|a| matches!(a, seric_core::Attachment::Particle(_) | seric_core::Attachment::Trail(_)));
    if has_particles {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(lang.text(
                "提示：当前骨架包含内置粒子发射器。第三方骨骼格式会将其降级为挂点定位；如需完整保留内置粒子，请选择 .srb / 引擎角色包 或 序列帧/GIF/APNG/WebP/视频/HTML5 导出。",
                "Note: Built-in particle emitters export as point anchors in third-party skeleton JSON. Use .srb / Engine Package or media/HTML5 export to keep live particles.",
            ))
            .size(11.0)
            .color(theme::palette().accent_warm),
        );
    }
}

fn show_html_params(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    theme::form_row_with_label_w(ui, lang.text("网页标题", "Page Title"), 88.0, |ui, w| {
        ui.add_sized(
            [w.min(280.0), theme::form_row_height()],
            egui::TextEdit::singleline(&mut app.panels.export_state.html_title)
                .hint_text(app.document.skeleton.name.clone()),
        );
    });
    ui.add_space(4.0);
    theme::form_row_with_label_w(ui, lang.text("默认画布尺寸", "Canvas Size"), 88.0, |ui, _| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_sized([78.0, 20.0], egui::DragValue::new(&mut app.panels.export_state.width).range(320..=2048).suffix("px"));
            ui.label("×");
            ui.add_sized([78.0, 20.0], egui::DragValue::new(&mut app.panels.export_state.height).range(240..=2048).suffix("px"));
        });
    });
    ui.add_space(4.0);
    ui.small(lang.text(
        "生成单文件自包含 .html（内嵌全部贴图、皮肤叠加切换、动画播放控制与碰撞框/挂点调试层），在支持 WebGL 2 的浏览器中离线预览。",
        "Generates a self-contained single-file .html with embedded textures, animation controls, multi-skin toggles, and debug overlays.",
    ));
}

fn show_atlas_params(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    ui.add(
        egui::Slider::new(&mut app.panels.export_state.padding, 1..=16)
            .text(lang.text("精灵间距 Padding (px)", "Sprite Padding (px)")),
    );
    ui.small(lang.text(
        "自动按 2 的幂对齐尺寸并外扩 1px 边缘像素防止采样黑边，同时重写工程内所有附件 UV。",
        "Power-of-2 packing with 1px edge bleed and automatic UV remapping.",
    ));
    ui.add_space(6.0);
    if svg_icons::svg_chip_btn(
        ui,
        SvgIcon::AtlasPack,
        theme::palette().accent_primary,
        lang.text("打开专业纹理打包器（MaxRects / 旋转 / 裁边 / 多页 / PMA）...", "Open Full Texture Packer..."),
        false,
        theme::palette().accent_primary,
        lang.text("跳转到独立纹理打包与解包工具窗口", "Open dedicated Texture Packer & Unpacker"),
    )
    .clicked()
    {
        app.open_texture_tool(TextureToolTab::Packer);
    }
}

fn show_animation_picker(app: &mut SericApp, ui: &mut egui::Ui, id: &str) {
    let previous = app.panels.export_state.anim_index;
    let lang = app.config.language;
    let cur_name = app
        .document.skeleton
        .animations
        .get(app.panels.export_state.anim_index)
        .map(|a| format!("{} ({:.2}s)", a.name, a.duration))
        .unwrap_or_default();
    theme::form_row_with_label_w(ui, lang.text("目标动画", "Animation"), 88.0, |ui, w| {
        egui::ComboBox::from_id_salt(id)
            .width(w.min(260.0))
            .selected_text(cur_name)
            .show_ui(ui, |ui| {
                for (i, a) in app.document.skeleton.animations.iter().enumerate() {
                    ui.selectable_value(
                        &mut app.panels.export_state.anim_index,
                        i,
                        format!("{} ({:.2}s)", a.name, a.duration),
                    );
                }
            });
    });
    if previous != app.panels.export_state.anim_index {
        app.panels.export_state.use_time_range = false;
        app.panels.export_state.start_time = 0.0;
        app.panels.export_state.end_time = app.document.skeleton.animations[app.panels.export_state.anim_index].duration;
        app.panels.export_state.sample_time = 0.0;
    }
}

fn show_media_params(app: &mut SericApp, ui: &mut egui::Ui, target: ExportTarget) {
    let lang = app.config.language;
    let pal = theme::palette();

    if !app.document.skeleton.animations.is_empty() {
        show_animation_picker(app, ui, "export_anim_combo");
        ui.add_space(4.0);
    }

    let anim_dur = app
        .document.skeleton
        .animations
        .get(app.panels.export_state.anim_index)
        .map(|a| a.duration.max(0.05))
        .unwrap_or(1.0);

    // 1. 输出分辨率（支持独立宽高 + 等比锁定 + 常用预设）
    theme::form_row_with_label_w(ui, lang.text("分辨率 (宽×高)", "Resolution"), 88.0, |ui, _| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let prev_w = app.panels.export_state.width;
            let prev_h = app.panels.export_state.height;
            let rw = ui.add_sized([74.0, 20.0], egui::DragValue::new(&mut app.panels.export_state.width).range(32..=4096).speed(4.0).suffix("px"));
            ui.label("×");
            let rh = ui.add_sized([74.0, 20.0], egui::DragValue::new(&mut app.panels.export_state.height).range(32..=4096).speed(4.0).suffix("px"));
            if svg_icons::svg_toggle_btn(
                ui,
                SvgIcon::Link,
                Vec2::new(22.0, 20.0),
                12.5,
                app.panels.export_state.lock_aspect,
                theme::palette().accent_primary,
                theme::palette().text_muted,
                lang.text("锁定宽高比", "Lock Aspect Ratio"),
            )
            .clicked()
            {
                app.panels.export_state.lock_aspect = !app.panels.export_state.lock_aspect;
            }
            if app.panels.export_state.lock_aspect {
                if rw.changed() && prev_w > 0 {
                    let ratio = prev_h as f32 / prev_w as f32;
                    app.panels.export_state.height = ((app.panels.export_state.width as f32 * ratio).round() as u32).clamp(32, 4096);
                } else if rh.changed() && prev_h > 0 {
                    let ratio = prev_w as f32 / prev_h as f32;
                    app.panels.export_state.width = ((app.panels.export_state.height as f32 * ratio).round() as u32).clamp(32, 4096);
                }
            }
        });
    });
    theme::form_row_with_label_w(ui, lang.text("常用预设", "Presets"), 88.0, |ui, _| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            for (w, h, lbl) in [
                (256u32, 256u32, "256²"),
                (512, 512, "512²"),
                (768, 768, "768²"),
                (1024, 1024, "1024²"),
                (1280, 720, "720p"),
                (1920, 1080, "1080p"),
            ] {
                let active = app.panels.export_state.width == w && app.panels.export_state.height == h;
                if ui.selectable_label(active, lbl).clicked() {
                    app.panels.export_state.width = w;
                    app.panels.export_state.height = h;
                }
            }
        });
    });

    ui.add_space(4.0);
    // 2. 帧率 / 时间点 / 时间片段与倍速
    if target == ExportTarget::SingleFramePng {
        app.panels.export_state.sample_time = app.panels.export_state.sample_time.clamp(0.0, anim_dur);
        theme::form_row_with_label_w(ui, lang.text("抓取时间点", "Timestamp"), 88.0, |ui, w| {
            ui.spacing_mut().slider_width = (w - 68.0).clamp(90.0, 260.0);
            ui.add(
                egui::Slider::new(&mut app.panels.export_state.sample_time, 0.0..=anim_dur)
                    .suffix(" s"),
            );
        });
    } else {
        let max_fps = match target {
            ExportTarget::AnimatedGif => 50,
            ExportTarget::AnimatedApng | ExportTarget::AnimatedWebp => 60,
            _ => 120,
        };
        app.panels.export_state.fps = app.panels.export_state.fps.clamp(1, max_fps);
        theme::form_row_with_label_w(ui, lang.text("导出帧率", "FPS"), 88.0, |ui, _| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                let presets: &[u32] = if target == ExportTarget::AnimatedGif {
                    &[12, 15, 24, 30, 50]
                } else {
                    &[12, 24, 30, 60]
                };
                for &f in presets {
                    if ui.selectable_label(app.panels.export_state.fps == f, format!("{f}")).clicked() {
                        app.panels.export_state.fps = f;
                    }
                }
                ui.add_sized([68.0, 20.0], egui::DragValue::new(&mut app.panels.export_state.fps).range(1..=max_fps).suffix(" FPS"));
                ui.add_space(6.0);
                ui.label(egui::RichText::new(lang.text("倍速", "Speed")).size(11.0).color(pal.text_muted));
                ui.add_sized(
                    [58.0, 20.0],
                    egui::DragValue::new(&mut app.panels.export_state.speed_scale)
                        .range(0.25..=4.0)
                        .speed(0.05)
                        .max_decimals(2)
                        .suffix("x"),
                );
            });
        });

        ui.horizontal(|ui| {
            ui.checkbox(
                &mut app.panels.export_state.use_time_range,
                lang.text("自定义起止时间范围", "Custom Time Range"),
            );
            if app.panels.export_state.use_time_range {
                app.panels.export_state.start_time = app.panels.export_state.start_time.clamp(0.0, anim_dur);
                app.panels.export_state.end_time = app.panels.export_state.end_time.clamp(app.panels.export_state.start_time + 0.01, anim_dur.max(app.panels.export_state.start_time + 0.01));
                ui.add_sized([62.0, 20.0], egui::DragValue::new(&mut app.panels.export_state.start_time).range(0.0..=anim_dur).speed(0.02).suffix("s"));
                ui.label("→");
                ui.add_sized([62.0, 20.0], egui::DragValue::new(&mut app.panels.export_state.end_time).range(0.01..=anim_dur.max(0.02)).speed(0.02).suffix("s"));
            }
        });
    }

    ui.add_space(4.0);
    // 3. 背景与抗锯齿画质
    theme::form_row_with_label_w(ui, lang.text("背景模式", "Background"), 88.0, |ui, _| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            for (mode, lbl) in [
                (0u8, lang.text("透明背景", "Transparent")),
                (1u8, lang.text("深炭灰", "Charcoal")),
                (2u8, lang.text("纯黑", "Black")),
                (3u8, lang.text("纯白", "White")),
                (4u8, lang.text("自定义色", "Custom")),
            ] {
                if ui.selectable_label(app.panels.export_state.bg_mode == mode, lbl).clicked() {
                    app.panels.export_state.bg_mode = mode;
                }
            }
            if app.panels.export_state.bg_mode == 4 {
                ui.color_edit_button_srgb(&mut app.panels.export_state.custom_bg_rgb);
            }
        });
    });

    if target != ExportTarget::SingleFramePng {
        theme::equal_columns_row(ui, 2, 10.0, |ui, ci, _| match ci {
            0 => {
                ui.checkbox(
                    &mut app.panels.export_state.supersample_2x,
                    lang.text("2x 超采样抗锯齿（边缘更平滑）", "2x Supersampling AA"),
                );
            }
            _ => {
                ui.checkbox(
                    &mut app.panels.export_state.physics_warmup,
                    lang.text("物理预热一圈（无缝循环）", "Physics Loop Warmup"),
                );
            }
        });
    } else {
        ui.checkbox(
            &mut app.panels.export_state.supersample_2x,
            lang.text("2x 超采样抗锯齿（边缘更平滑，耗时稍增）", "2x Supersampling AA"),
        );
    }

    // 4. 构图与镜头控制（支持视口拖拽世界空间导出裁剪框）
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut app.panels.export_state.use_crop_bounds,
            lang.text("使用世界空间导出裁剪框", "Use World Crop Bounds"),
        );
        if app.panels.export_state.use_crop_bounds {
            if ui
                .button(lang.text("在视口拖拽裁剪框", "Edit Crop Box in Viewport"))
                .clicked()
            {
                app.panels.export_state.edit_crop_in_viewport = true;
                app.panels.show_export_window = false;
                app.panels.screen = crate::app::AppScreen::Editor;
            }
            ui.label("X:");
            ui.add(egui::DragValue::new(&mut app.panels.export_state.crop_bounds[0]).speed(2.0).max_decimals(0));
            ui.label("..");
            ui.add(egui::DragValue::new(&mut app.panels.export_state.crop_bounds[2]).speed(2.0).max_decimals(0));
            ui.label("Y:");
            ui.add(egui::DragValue::new(&mut app.panels.export_state.crop_bounds[1]).speed(2.0).max_decimals(0));
            ui.label("..");
            ui.add(egui::DragValue::new(&mut app.panels.export_state.crop_bounds[3]).speed(2.0).max_decimals(0));
        } else {
            ui.checkbox(
                &mut app.panels.export_state.auto_frame,
                lang.text("自动居中适配包围盒", "Auto-Frame Bounds"),
            );
            if app.panels.export_state.auto_frame {
                ui.label(lang.text("留白边距:", "Margin:"));
                ui.add(
                    egui::DragValue::new(&mut app.panels.export_state.margin_pct)
                        .range(0.0..=35.0)
                        .speed(0.5)
                        .suffix("%"),
                );
            } else {
                ui.label(lang.text("缩放:", "Zoom:"));
                ui.add(
                    egui::DragValue::new(&mut app.panels.export_state.manual_zoom)
                        .range(0.1..=8.0)
                        .speed(0.05)
                        .max_decimals(2)
                        .suffix("x"),
                );
            }
            ui.label(lang.text("偏移:", "Offset:"));
            ui.add(egui::DragValue::new(&mut app.panels.export_state.offset_x).speed(1.0).prefix("X "));
            ui.add(egui::DragValue::new(&mut app.panels.export_state.offset_y).speed(1.0).prefix("Y "));
        }
    });

    // 5. GIF 专属高级参数（调色板画质 & 循环次数）
    if target == ExportTarget::AnimatedGif {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("GIF 量化质量:", "Palette Quality:"));
            for (spd, lbl) in [(1i32, lang.text("极致画质", "Best")), (10, lang.text("均衡", "Balanced")), (22, lang.text("极速", "Fast"))] {
                if ui.selectable_label(app.panels.export_state.gif_speed == spd, lbl).clicked() {
                    app.panels.export_state.gif_speed = spd;
                }
            }
            ui.add(egui::DragValue::new(&mut app.panels.export_state.gif_speed).range(1..=30).prefix("Speed "));
        });
        ui.horizontal(|ui| {
            ui.label(lang.text("循环次数 (0=无限):", "Loop Count (0=∞):"));
            ui.add(egui::DragValue::new(&mut app.panels.export_state.gif_repeat).range(0..=999));
        });
    }

    if matches!(target, ExportTarget::AnimatedApng | ExportTarget::AnimatedWebp) {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(lang.text("循环次数 (0=无限):", "Loop Count (0=∞):"));
            ui.add(egui::DragValue::new(&mut app.panels.export_state.gif_repeat).range(0..=999));
        });
    }
    if target == ExportTarget::SpriteSheet {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("雪碧图每行列数 (0=自动方阵):", "Sheet Columns (0=Auto):"));
            ui.add(egui::DragValue::new(&mut app.panels.export_state.spritesheet_cols).range(0..=64));
        });
    }

    // 6. PNG 序列专属高级参数（命名模板 + 自动拼接雪碧图）
    if target == ExportTarget::PngSequence {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("帧文件前缀:", "Prefix:"));
            ui.add_sized([110.0, 20.0], egui::TextEdit::singleline(&mut app.panels.export_state.frame_prefix));
            ui.label(lang.text("序号位数:", "Digits:"));
            ui.add(egui::DragValue::new(&mut app.panels.export_state.frame_digits).range(2..=6));
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut app.panels.export_state.export_spritesheet,
                lang.text("同时合并输出雪碧图 (SpriteSheet PNG + JSON)", "Also Export SpriteSheet (PNG + JSON)"),
            );
            if app.panels.export_state.export_spritesheet {
                ui.label(lang.text("列数 (0=自动):", "Cols (0=Auto):"));
                ui.add(egui::DragValue::new(&mut app.panels.export_state.spritesheet_cols).range(0..=64));
            }
        });
    }

    // 7. 视频导出专属参数（编码容器 + FFmpeg 检测 + 伴音混流）
    if target == ExportTarget::Video {
        ui.separator();
        let has_ffmpeg = is_ffmpeg_available();
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("视频编码:", "Format:"));
            for (fmt, lbl) in [
                (VideoFormat::NativeAvi, lang.text("原生 AVI（零依赖）", "Native AVI (No FFmpeg)")),
                (VideoFormat::Mp4H264, "MP4 (H.264 / FFmpeg)"),
                (VideoFormat::WebmAlpha, lang.text("透明 WebM (VP9 / FFmpeg)", "Alpha WebM (VP9)")),
            ] {
                if ui.selectable_label(app.panels.export_state.video_format == fmt, lbl).clicked() {
                    app.panels.export_state.video_format = fmt;
                }
            }
        });
        ui.label(
            egui::RichText::new(if has_ffmpeg {
                lang.text("✓ 已检测到系统 FFmpeg，可直接导出 MP4 与透明 WebM", "✓ FFmpeg detected on PATH")
            } else {
                lang.text("未检测到系统 FFmpeg：当前可直接使用「原生 AVI」导出，或安装 ffmpeg 至 PATH 解锁 MP4/WebM", "FFmpeg not found: use Native AVI or install ffmpeg to PATH")
            })
            .size(11.0)
            .color(if has_ffmpeg { Color32::from_rgb(92, 218, 156) } else { theme::palette().accent_warm }),
        );
        if !app.document.skeleton.audio_tracks.is_empty() && app.panels.export_state.video_format != VideoFormat::NativeAvi {
            ui.checkbox(
                &mut app.panels.export_state.video_include_audio,
                lang.text("混入时间轴中未静音的 WAV 音轨", "Mix unmuted WAV tracks"),
            );
        }
    }
}

fn build_preview_manifest(app: &SericApp) -> Vec<String> {
    let dir = Path::new(app.panels.export_state.output_dir.trim());
    let stem = if app.panels.export_state.file_stem.trim().is_empty() {
        "seric_export"
    } else {
        app.panels.export_state.file_stem.trim()
    };
    let anim_dur = app
        .document.skeleton
        .animations
        .get(app.panels.export_state.anim_index)
        .map(|a| a.duration.max(0.05))
        .unwrap_or(1.0);
    let span = if app.panels.export_state.use_time_range {
        (app.panels.export_state.end_time - app.panels.export_state.start_time).max(0.01)
    } else {
        anim_dur
    };
    let est_frames = ((span / app.panels.export_state.speed_scale.clamp(0.25, 4.0)) * app.panels.export_state.fps as f32)
        .round()
        .max(1.0) as usize;

    match app.panels.export_state.target {
        ExportTarget::EngineCharacter => {
            let sub = dir.join(stem);
            let mut files = vec![sub.join(format!("{stem}.srb")).display().to_string()];
            if !app.document.skeleton.textures.is_empty() { files.push(sub.join("textures").display().to_string()); }
            files
        }
        ExportTarget::SrbBinary => vec![dir.join(format!("{stem}.srb")).display().to_string()],
        ExportTarget::ProjectPackage => {
            vec![dir.join(format!("{stem}.seric")).display().to_string()]
        }
        ExportTarget::SpineJson => {
            let mut v = vec![dir.join(format!("{stem}.json")).display().to_string()];
            if app.panels.export_state.spine_export_skel {
                v.push(dir.join(format!("{stem}.skel")).display().to_string());
            }
            if app.panels.export_state.spine_export_atlas && !app.document.skeleton.textures.is_empty() {
                v.push(dir.join(format!("{stem}.atlas")).display().to_string());
            }
            v
        }
        ExportTarget::TextureAtlas => {
            let sub = dir.join(format!("{stem}_atlas"));
            vec![
                sub.join("atlas.png").display().to_string(),
                sub.join("atlas.atlas").display().to_string(),
                sub.join("project.seric").display().to_string(),
            ]
        }
        ExportTarget::AnimatedGif => vec![format!(
            "{}  （{}×{} · {} FPS · 约 {est_frames} 帧）",
            dir.join(format!("{stem}.gif")).display(),
            app.panels.export_state.width,
            app.panels.export_state.height,
            app.panels.export_state.fps.min(50),
        )],
        ExportTarget::AnimatedApng => vec![format!(
            "{}  （{}×{} · {} FPS · 约 {est_frames} 帧 · 全彩透明 APNG）",
            dir.join(format!("{stem}.apng.png")).display(),
            app.panels.export_state.width,
            app.panels.export_state.height,
            app.panels.export_state.fps.min(60),
        )],
        ExportTarget::AnimatedWebp => vec![format!(
            "{}  （{}×{} · {} FPS · 约 {est_frames} 帧）",
            dir.join(format!("{stem}.webp")).display(),
            app.panels.export_state.width,
            app.panels.export_state.height,
            app.panels.export_state.fps.min(60),
        )],
        ExportTarget::SpriteSheet => vec![
            dir.join(format!("{stem}_spritesheet.png")).display().to_string(),
            dir.join(format!("{stem}_spritesheet.json")).display().to_string(),
        ],
        ExportTarget::PngSequence => {
            let sub = dir.join(format!("{stem}_frames"));
            let pfx = if app.panels.export_state.frame_prefix.trim().is_empty() {
                "frame_"
            } else {
                app.panels.export_state.frame_prefix.trim()
            };
            let dig = app.panels.export_state.frame_digits;
            let sample = format!("{pfx}{:0dig$}.png", 1);
            let mut v = vec![format!(
                "{} ...  （{}×{} · {} FPS · 约 {est_frames} 帧）",
                sub.join(sample).display(),
                app.panels.export_state.width,
                app.panels.export_state.height,
                app.panels.export_state.fps,
            )];
            if app.panels.export_state.export_spritesheet {
                let base = pfx.trim_end_matches('_');
                let base = if base.is_empty() { "spritesheet" } else { base };
                v.push(sub.join(format!("{base}_sheet.png")).display().to_string());
                v.push(sub.join(format!("{base}_sheet.json")).display().to_string());
            }
            v
        }
        ExportTarget::SingleFramePng => vec![format!(
            "{}  （{}×{} @ {:.2}s）",
            dir.join(format!("{stem}_frame.png")).display(),
            app.panels.export_state.width,
            app.panels.export_state.height,
            app.panels.export_state.sample_time
        )],
        ExportTarget::Video => vec![format!(
            "{}  （{}×{} · {} FPS · 约 {est_frames} 帧）",
            dir.join(format!("{stem}.{}", app.panels.export_state.video_format.extension())).display(),
            app.panels.export_state.width,
            app.panels.export_state.height,
            app.panels.export_state.fps,
        )],
        ExportTarget::Html5Player => vec![format!(
            "{}  （单文件自包含交互预览，{}×{}）",
            dir.join(format!("{stem}_preview.html")).display(),
            app.panels.export_state.width.clamp(320, 2048),
            app.panels.export_state.height.clamp(240, 2048),
        )],
    }
}
