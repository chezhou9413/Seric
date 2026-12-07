// 详细偏好设置与自定义页面管理面板（左侧分类导航 + 右侧配置卡片）

use crate::app::{AppScreen, SericApp};
use crate::config::i18n;
use crate::ui::icons::{self, Icon};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::pages::keymap_ui;
use crate::config::settings::{EditorConfig, ThemePreset};
use crate::ui::theme;
use crate::config::workspace::WorkspacePage;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefCategory {
    General,
    Interface,
    Keymap,
    Animation,
    Export,
    Workspaces,
    Plugins,
}

// 渲染完整偏好设置与页面管理面板
pub fn show_preferences_page(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    // 顶部精简提示栏（窗口标题栏已带标题与关闭按钮）
    egui::TopBottomPanel::top("seric_prefs_top_bar")
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_subheader)
                .inner_margin(Margin::symmetric(10, 5))
                .stroke(Stroke::new(1.0_f32, pal.border_dark)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                svg_icons::svg_inline(ui, SvgIcon::Settings, 14.0, theme::palette().accent_warm);
                ui.label(
                    egui::RichText::new(lang.text("所有更改实时生效并自动保存到 seric_config.json", "Changes apply live and auto-save to seric_config.json"))
                        .size(11.5)
                        .color(pal.text_muted),
                );
            });
        });

    let mut dirty = false;

    // 左侧设置分类导航栏
    let nav_w = (204.0 * pal.button_scale.clamp(0.95, 1.2)).min(ui.available_width() * 0.30).round();
    egui::SidePanel::left("seric_prefs_nav_panel")
        .resizable(false)
        .exact_width(nav_w)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_header)
                .inner_margin(Margin::symmetric(10, 10))
                .stroke(Stroke::new(1.0_f32, pal.border_dark)),
        )
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("preferences_nav_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let cats = [
                        (PrefCategory::General, SvgIcon::Settings, lang.text("常规与语言", "General & Language")),
                        (PrefCategory::Interface, SvgIcon::Eye, lang.text("界面与主题", "Interface & Themes")),
                        (PrefCategory::Keymap, SvgIcon::Keyboard, lang.text("快捷键映射", "Keymap & Shortcuts")),
                        (PrefCategory::Animation, SvgIcon::Animate, lang.text("动画与时间轴", "Animation & Timeline")),
                        (PrefCategory::Export, SvgIcon::Export, lang.text("导出与管线", "Export & Pipeline")),
                        (PrefCategory::Workspaces, SvgIcon::Layout, lang.text("工作区页面管理", "Workspace Pages")),
                        (PrefCategory::Plugins, SvgIcon::Plugin, lang.text("插件与扩展", "Plugins & Extensions")),
                    ];
                    let row_h = (34.0 * pal.button_scale).clamp(30.0, 44.0);
                    let row_w = ui.available_width().max(1.0);
                    for (cat, icon, label) in cats {
                        let active = app.pref_category == cat;
                        let caption = theme::fitted_text(ui, label, egui::FontId::proportional(pal.font_size), Color32::PLACEHOLDER, row_w - 41.0, usize::MAX);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h.max(caption.size().y + 10.0)), egui::Sense::click());
                        let fill = if active {
                            if pal.mono_white_buttons { pal.active_btn_fill } else { pal.accent_primary }
                        } else if resp.hovered() {
                            pal.bg_subpanel
                        } else {
                            Color32::TRANSPARENT
                        };
                        let active_fg = if pal.mono_white_buttons { pal.active_btn_fg } else { Color32::WHITE };
                        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                        let icon_r = egui::Rect::from_center_size(
                            egui::Pos2::new(rect.left() + 16.0, rect.center().y),
                            Vec2::splat(15.0 * pal.button_scale.clamp(0.9, 1.2)),
                        );
                        svg_icons::paint_svg(
                            ui.painter(),
                            icon_r,
                            icon,
                            if active { active_fg } else { pal.text_muted },
                        );
                        ui.painter().with_clip_rect(rect).galley(
                            egui::Pos2::new(rect.left() + 34.0, rect.center().y - caption.size().y * 0.5), caption,
                            if active { active_fg } else { pal.text_primary },
                        );
                        if resp.clicked() {
                            app.pref_category = cat;
                            if cat != PrefCategory::Keymap {
                                app.capturing_shortcut = None;
                            }
                        }
                        ui.add_space(4.0);
                    }
                });
        });

    // 右侧详细设置内容区（宽窗自动居中限宽，避免拉伸过宽或贴边拥挤）
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(pal.bg_panel))
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("preferences_body_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let body_w = (ui.available_width() - 32.0).clamp(1.0, 760.0);
                    ui.add_space(14.0);
                    ui.vertical_centered(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(body_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                match app.pref_category {
                                    PrefCategory::General => dirty |= show_general_prefs(app, ui),
                                    PrefCategory::Interface => dirty |= show_interface_prefs(app, ui),
                                    PrefCategory::Keymap => dirty |= keymap_ui::show_keymap_prefs(app, ui),
                                    PrefCategory::Animation => dirty |= show_animation_prefs(app, ui),
                                    PrefCategory::Export => dirty |= show_export_prefs(app, ui),
                                    PrefCategory::Workspaces => dirty |= show_workspaces_prefs(app, ui),
                                    PrefCategory::Plugins => show_plugins_prefs(app, ui),
                                }
                            },
                        );
                    });
                    ui.add_space(18.0);
                });
        });

    if dirty {
        app.document.mix_duration = app.config.default_mix_duration;
        app.save_config();
    }
}

fn show_general_prefs(app: &mut SericApp, ui: &mut egui::Ui) -> bool {
    let lang = app.config.language;
    let pal = theme::palette();
    let mut dirty = false;

    theme::sub_panel(ui, lang.text("语言与外部语言包", "Language & Locale"), true, |ui| {
        let sys_loc = i18n::system_locale();
        let is_auto = app.config.locale.eq_ignore_ascii_case("auto");
        let packs = i18n::installed_packs();

        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("界面语言:", "UI Language:"));
            let auto_lbl = format!("{} ({sys_loc})", lang.text("自动跟随系统", "Auto (Follow System)"));
            if ui.selectable_label(is_auto, auto_lbl).clicked() {
                app.set_locale("auto");
            }
            for pack in &packs {
                let selected = !is_auto && app.config.locale.eq_ignore_ascii_case(&pack.code);
                let label = format!("{} [{}]", pack.name, pack.code);
                if ui.selectable_label(selected, label).clicked() {
                    app.set_locale(&pack.code);
                }
            }
        });

        if let Some(cur) = i18n::active_pack_info() {
            ui.add_space(4.0);
            let src_label = match &cur.source_path {
                Some(p) => p.display().to_string(),
                None if cur.is_builtin => lang.text("内置基准包", "Built-in").to_string(),
                None => "-".to_string(),
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "{}: {} ({}) v{}  ·  {} {}  ·  {}: {}  ·  {}: {}  ·  {}",
                        lang.text("当前生效", "Active Pack"),
                        cur.native_name,
                        cur.code,
                        cur.version,
                        cur.entry_count,
                        lang.text("条词典", "entries"),
                        lang.text("回退链", "Fallback"),
                        cur.fallback,
                        lang.text("作者", "Author"),
                        cur.author,
                        src_label,
                    ))
                    .size(11.0)
                    .color(pal.text_muted),
                )
                .wrap(),
            );
        }

        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            if svg_icons::svg_chip_btn(
                ui,
                SvgIcon::Reload,
                theme::palette().accent_primary,
                lang.text("重新扫描语言包", "Reload Packs"),
                false,
                theme::palette().accent_primary,
                lang.text("热重载 locales/*.json 语言包目录", "Hot-reload locales/*.json files"),
            )
            .clicked()
            {
                app.reload_locales();
            }
            if svg_icons::svg_chip_btn(
                ui,
                SvgIcon::FolderOpen,
                theme::palette().accent_warm,
                lang.text("打开 locales 目录", "Open Locales Folder"),
                false,
                theme::palette().accent_primary,
                lang.text("在文件管理器中打开外部语言包目录", "Open external locales/ folder"),
            )
            .clicked()
            {
                let dir = i18n::locales_dir();
                if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| crate::platform::open_folder(&dir)) {
                    app.status_message = format!("打开 {} 失败：{e}", dir.display());
                }
            }
        });

        ui.separator();
        ui.label(
            egui::RichText::new(lang.text(
                "制作新语言包模板（全球开发者可一键生成全量词条 JSON，翻译后热重载即可生效）：",
                "Create a new language pack template (exports all UI strings to locales/<code>.json):",
            ))
            .size(11.0)
            .color(pal.text_muted),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("区域码:", "Code:"));
            ui.add_sized([76.0, 20.0], egui::TextEdit::singleline(&mut app.new_locale_code));
            ui.label(lang.text("显示名:", "Name:"));
            ui.add_sized([110.0, 20.0], egui::TextEdit::singleline(&mut app.new_locale_name));
            if svg_icons::svg_chip_btn(
                ui,
                SvgIcon::Export,
                pal.accent_primary,
                lang.text("导出语言包模板", "Export Template"),
                false,
                pal.accent_primary,
                lang.text("生成含全量词条的 UTF-8 JSON 语言包到 locales/ 目录", "Write full JSON template into locales/"),
            )
            .clicked()
            {
                match i18n::export_locale_template(&app.new_locale_code, &app.new_locale_name, "Community") {
                    Ok(path) => {
                        app.reload_locales();
                        app.status_message = format!("已生成语言包模板: {}", path.display());
                    }
                    Err(err) => app.status_message = err,
                }
            }
        });

        let errs = i18n::load_errors();
        if !errs.is_empty() {
            ui.add_space(4.0);
            for err in errs {
                ui.label(egui::RichText::new(err).size(11.0).color(theme::AUTO_KEY_RED));
            }
        }
    });

    theme::sub_panel(ui, lang.text("启动与工程目录", "Startup & Project Folder"), true, |ui| {
        dirty |= ui
            .checkbox(
                &mut app.config.start_on_welcome,
                lang.text("启动软件时优先显示「开始欢迎页」", "Show Start Page on launch"),
            )
            .changed();
        ui.label(lang.text("默认工程库目录:", "Default Projects Root:"));
        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 82.0).max(40.0);
            dirty |= ui
                .add(egui::TextEdit::singleline(&mut app.config.projects_root).desired_width(input_w))
                .changed();
            if ui.button(lang.text("浏览...", "Browse...")).clicked()
                && let Some(dir) = rfd::FileDialog::new().pick_folder()
            {
                app.config.projects_root = dir.to_string_lossy().into_owned();
                app.refresh_project_manager();
                dirty = true;
            }
        });
        ui.add_space(6.0);
        if ui.button(lang.text("恢复全部默认设置", "Reset All Preferences")).clicked() {
            app.config = EditorConfig::default();
            app.config.language = i18n::reload_locale_packs(&app.config.locale);
            app.switch_page(app.config.active_page);
            dirty = true;
        }
    });

    dirty |= crate::pages::updater_ui::show_update_prefs_section(app, ui);

    // 自动滚动备份与灾难恢复面板
    theme::sub_panel(ui, lang.text("自动备份与灾难恢复 (Auto Backup)", "Auto Backup & Recovery"), true, |ui| {
        dirty |= ui
            .checkbox(
                &mut app.config.auto_backup_enabled,
                lang.text("启用定时自动备份并在每次保存前自动留档", "Enable periodic auto-backup & pre-save snapshot"),
            )
            .changed();
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("备份间隔:", "Interval:"));
            dirty |= ui
                .add(egui::DragValue::new(&mut app.config.auto_backup_interval_mins).range(1..=60).suffix(" min"))
                .changed();
            ui.add_space(8.0);
            ui.label(lang.text("最多保留份数:", "Keep Files:"));
            dirty |= ui
                .add(egui::DragValue::new(&mut app.config.auto_backup_max_files).range(3..=50))
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label(lang.text("备份目录:", "Backup Dir:"));
            let w = (ui.available_width() - 84.0).max(60.0);
            dirty |= ui
                .add(egui::TextEdit::singleline(&mut app.config.auto_backup_dir).desired_width(w))
                .changed();
            if ui.button(lang.text("浏览...", "Browse...")).clicked()
                && let Some(dir) = rfd::FileDialog::new().pick_folder()
            {
                app.config.auto_backup_dir = dir.to_string_lossy().into_owned();
                dirty = true;
            }
        });
        ui.add_space(4.0);
        let dir = crate::app::backup::resolve_backup_dir(&app.config.auto_backup_dir);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(lang.text("立即备份当前工程", "Backup Now")).clicked() {
                match crate::app::backup::create_backup_now(app, "manual") {
                    Ok(p) => app.status_message = format!("已手动备份到 {}", p.display()),
                    Err(e) => app.status_message = e,
                }
            }
            if ui.small_button(lang.text("刷新备份列表", "Refresh List")).clicked() {
                app.backup.scanned_dir = None;
            }
            if !app.backup.last_backup_note.is_empty() {
                ui.label(egui::RichText::new(&app.backup.last_backup_note).size(11.0).color(pal.text_muted));
            }
        });
        if app.backup.scanned_dir.as_deref() != Some(dir.as_path()) {
            match crate::app::backup::scan_backups(&dir) {
                Ok(entries) => app.backup.cached_entries = entries,
                Err(err) => { app.backup.cached_entries.clear(); app.backup.last_backup_note = err; }
            }
            app.backup.scanned_dir = Some(dir);
        }
        let mut restore_path: Option<std::path::PathBuf> = None;
        for entry in app.backup.cached_entries.iter().take(6) {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} ({:.1} KB)", entry.name, entry.size_bytes as f64 / 1024.0))
                        .size(11.0)
                        .color(pal.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(lang.text("恢复", "Restore")).clicked() {
                        restore_path = Some(entry.path.clone());
                    }
                });
            });
        }
        if let Some(p) = restore_path {
            crate::app::backup::restore_backup(app, ui.ctx(), &p);
        }
    });
    dirty
}

fn show_interface_prefs(app: &mut SericApp, ui: &mut egui::Ui) -> bool {
    let lang = app.config.language;
    let mut dirty = false;

    // 预制艺术配色与自定义窗口主题
    theme::sub_panel(ui, lang.text("主题配色方案（预设与自定义）", "Color Themes & Custom Palette"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            let card_w = (122.0 * theme::palette().button_scale.clamp(0.95, 1.2)).round();
            let card_h = (50.0 * theme::palette().button_scale.clamp(0.95, 1.2)).round();
            for preset in ThemePreset::ALL {
                let active = !app.config.custom_colors && app.config.theme_preset == preset;
                let sw = preset.swatches();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::click());
                let bg = Color32::from_rgb(sw[0][0], sw[0][1], sw[0][2]);
                let card = Color32::from_rgb(sw[1][0], sw[1][1], sw[1][2]);
                let acc = Color32::from_rgb(sw[2][0], sw[2][1], sw[2][2]);
                ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(6),
                    Stroke::new(
                        if active { 2.0_f32 } else { 1.0_f32 },
                        if active { acc } else { theme::palette().border_subtle },
                    ),
                    egui::StrokeKind::Inside,
                );
                // 三色视觉预览点
                for (i, c) in [bg, card, acc].into_iter().enumerate() {
                    let cx = rect.left() + 15.0 + i as f32 * 14.0;
                    let cy = rect.top() + 14.0;
                    ui.painter().circle_filled(egui::Pos2::new(cx, cy), 4.5, c);
                    ui.painter().circle_stroke(
                        egui::Pos2::new(cx, cy),
                        4.5,
                        Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 120)),
                    );
                }
                let is_light = preset == ThemePreset::PaperLight;
                let txt_col = if is_light { Color32::from_rgb(28, 32, 40) } else { Color32::from_rgb(240, 242, 248) };
                let label = preset.label(lang);
                let g = theme::fitted_text(ui, label, egui::FontId::proportional(11.5), txt_col, rect.width() - 18.0, 1);
                ui.painter().with_clip_rect(rect).galley(egui::pos2(rect.left() + 10.0, rect.bottom() - g.size().y - 5.0), g, txt_col);
                let resp = resp.on_hover_text(label);
                if resp.clicked() {
                    app.config.theme_preset = preset;
                    app.config.custom_colors = false;
                    dirty = true;
                }
            }
        });

        ui.add_space(6.0);
        dirty |= ui
            .checkbox(
                &mut app.config.custom_colors,
                lang.text("启用自定义窗口配色", "Enable Custom Window Colors"),
            )
            .changed();
        if app.config.custom_colors {
            ui.horizontal_wrapped(|ui| {
                ui.label(lang.text("背景色", "Background"));
                dirty |= ui.color_edit_button_srgb(&mut app.config.custom_bg_rgb).changed();
                ui.add_space(6.0);
                ui.label(lang.text("强调色", "Accent"));
                dirty |= ui.color_edit_button_srgb(&mut app.config.custom_accent_rgb).changed();
                ui.add_space(6.0);
                ui.label(lang.text("文本色", "Text"));
                dirty |= ui.color_edit_button_srgb(&mut app.config.custom_text_rgb).changed();
            });
        }
    });

    // 全局 UI 缩放、文本字号、按钮大小与过渡动效
    theme::sub_panel(ui, lang.text("界面缩放、字号、按钮尺寸与动效", "UI Scale, Font, Buttons & Motion"), true, |ui| {
        dirty |= ui
            .add(
                egui::Slider::new(&mut app.config.ui_scale, 0.80..=1.50)
                    .step_by(0.05)
                    .text(lang.text("UI 整体缩放", "Overall UI Scale")),
            )
            .changed();
        ui.horizontal(|ui| {
            for preset in [0.85_f32, 1.0, 1.15, 1.30] {
                if ui.small_button(format!("{:.0}%", preset * 100.0)).clicked() {
                    app.config.ui_scale = preset;
                    dirty = true;
                }
            }
        });
        ui.add_space(4.0);
        dirty |= ui
            .add(
                egui::Slider::new(&mut app.config.font_size, 10.0..=18.0)
                    .step_by(0.5)
                    .suffix(" px")
                    .text(lang.text("文本字号大小", "Font Size")),
            )
            .changed();
        dirty |= ui
            .add(
                egui::Slider::new(&mut app.config.button_scale, 0.80..=1.45)
                    .step_by(0.05)
                    .text(lang.text("按钮尺寸倍率", "Button Size")),
            )
            .changed();
        ui.add_space(4.0);
        dirty |= ui
            .checkbox(
                &mut app.config.enable_animations,
                lang.text("启用界面过渡动效（模式切换、弹窗、侧栏与按钮光晕）", "Enable UI Motion & Transitions"),
            )
            .changed();
        ui.add_space(4.0);
        if ui.button(lang.text("恢复默认缩放与字号", "Reset Sizes")).clicked() {
            app.config.ui_scale = 1.0;
            app.config.font_size = 12.5;
            app.config.button_scale = 1.0;
            dirty = true;
        }
    });

    theme::sub_panel(ui, lang.text("视口配色与洋葱皮参数", "Viewport & Onion Skin"), true, |ui| {
        dirty |= ui
            .add(
                egui::Slider::new(&mut app.config.viewport_bg_gray, 24..=96)
                    .text(lang.text("视口背景灰度", "Viewport Gray Level")),
            )
            .changed();
        ui.horizontal(|ui| {
            if ui.small_button(lang.text("暗炭黑 (30)", "Charcoal")).clicked() {
                app.config.viewport_bg_gray = 30;
                dirty = true;
            }
            if ui.small_button(lang.text("中性暗灰 (58)", "Neutral Gray")).clicked() {
                app.config.viewport_bg_gray = 58;
                dirty = true;
            }
            if ui.small_button(lang.text("亮中性灰 (82)", "Light Neutral")).clicked() {
                app.config.viewport_bg_gray = 82;
                dirty = true;
            }
        });
        ui.separator();
        // Spine 风格视口骨骼外观参数
        ui.label(
            egui::RichText::new(lang.text("视口骨骼外观", "Viewport Bone Display"))
                .size(12.0)
                .strong(),
        );
        dirty |= crate::ui::bone_style_ui::bone_style_controls(ui, &mut app.config);
        if ui
            .small_button(lang.text("恢复默认骨骼外观", "Reset Bone Display"))
            .clicked()
        {
            app.config.reset_bone_style();
            dirty = true;
        }
        ui.separator();
        dirty |= crate::ui::shared_widgets::onion_skin_settings_ui(ui, &mut app.config);
    });
    dirty
}

fn show_animation_prefs(app: &mut SericApp, ui: &mut egui::Ui) -> bool {
    let lang = app.config.language;
    let mut dirty = false;

    theme::sub_panel(ui, lang.text("动画播放与插帧默认项", "Playback & Keyframing Defaults"), true, |ui| {
        dirty |= ui
            .add(
                egui::Slider::new(&mut app.config.default_fps, 12..=60)
                    .text(lang.text("默认时间轴帧率 (FPS)", "Default FPS")),
            )
            .changed();
        dirty |= ui
            .add(
                egui::Slider::new(&mut app.config.default_mix_duration, 0.0..=1.0)
                    .text(lang.text("切换动画默认过渡时长（秒）", "Default Cross-fade Mix (s)")),
            )
            .changed();
        if ui
            .checkbox(
                &mut app.config.default_auto_key,
                lang.text("默认开启自动插帧 (Auto Keying)", "Enable Auto Keying by default"),
            )
            .changed()
        {
            app.document.auto_key = app.config.default_auto_key;
            dirty = true;
        }
    });
    dirty
}

fn show_export_prefs(app: &mut SericApp, ui: &mut egui::Ui) -> bool {
    let lang = app.config.language;
    let mut dirty = false;

    theme::sub_panel(ui, lang.text("导出默认参数", "Export Defaults"), true, |ui| {
        dirty |= ui
            .add(
                egui::Slider::new(&mut app.config.atlas_padding, 1..=8)
                    .text(lang.text("图集精灵间距 Padding (px)", "Atlas Padding (px)")),
            )
            .changed();
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.text("GIF / PNG 序列默认画布尺寸:", "Default Export Resolution:"));
            for res in [256u32, 512, 768, 1024, 2048] {
                if ui
                    .selectable_label(app.config.export_resolution == res, format!("{res}×{res}"))
                    .clicked()
                {
                    app.config.export_resolution = res;
                    dirty = true;
                }
            }
        });
        ui.add_space(6.0);
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(lang.text("前往导出中心执行导出", "Open Export Studio"))
                        .color(Color32::WHITE),
                )
                .fill(theme::palette().accent_primary),
            )
            .clicked()
        {
            app.open_export_window();
            app.panels.show_preferences_window = false;
        }
    });
    dirty
}

fn show_workspaces_prefs(app: &mut SericApp, ui: &mut egui::Ui) -> bool {
    let lang = app.config.language;
    let pal = theme::palette();
    let mut dirty = false;

    let draw_list = |app: &mut SericApp, ui: &mut egui::Ui| -> bool {
        let mut d = false;
        egui::Frame::new()
            .fill(pal.bg_subpanel)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    ui.strong(lang.text("工作区页面列表", "Workspace Pages"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(lang.text("+ 新建", "+ New")).clicked() {
                            let idx = app.config.pages.len();
                            app.config.pages.push(WorkspacePage::next_custom(&app.config.pages));
                            app.config.active_page = idx;
                            d = true;
                        }
                        if ui.small_button(lang.text("恢复默认", "Reset to Defaults")).clicked() {
                            app.config.pages = WorkspacePage::default_pages();
                            app.config.active_page = 1;
                            d = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);

                let mut swap_op: Option<(usize, usize)> = None;
                let mut dup_idx: Option<usize> = None;
                let mut del_idx: Option<usize> = None;
                let count = app.config.pages.len();

                for i in 0..count {
                    let active = app.config.active_page == i;
                    let name = app.config.pages[i].name.clone();
                    let row_fill = if active { pal.accent_primary } else { pal.bg_panel };
                    let row_fg = if active { Color32::WHITE } else { pal.text_primary };
                    egui::Frame::new()
                        .fill(row_fill)
                        .stroke(Stroke::new(1.0_f32, if active { pal.accent_primary } else { pal.border_subtle }))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let name_w = (ui.available_width() - 122.0).max(80.0);
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(name_w, 22.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Label::new(egui::RichText::new(&name).color(row_fg))
                                                    .truncate()
                                                    .sense(egui::Sense::click()),
                                            )
                                            .clicked()
                                        {
                                            app.config.active_page = i;
                                            d = true;
                                        }
                                    },
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if count > 1 && icons::flat_icon_button(ui, Icon::Trash, 12.0, row_fg, lang.text("删除页面", "Delete Page")).clicked() {
                                        del_idx = Some(i);
                                    }
                                    if ui.small_button(lang.text("复制", "Dup")).clicked() {
                                        dup_idx = Some(i);
                                    }
                                    if i + 1 < count && icons::flat_icon_button(ui, Icon::ArrowDown, 12.0, row_fg, lang.text("下移", "Down")).clicked() {
                                        swap_op = Some((i, i + 1));
                                    }
                                    if i > 0 && icons::flat_icon_button(ui, Icon::ArrowUp, 12.0, row_fg, lang.text("上移", "Up")).clicked() {
                                        swap_op = Some((i, i - 1));
                                    }
                                });
                            });
                        });
                    ui.add_space(5.0);
                }

                if let Some((a, b)) = swap_op {
                    app.move_workspace_page(a, b);
                }
                if let Some(i) = dup_idx {
                    let mut cloned = app.config.pages[i].clone();
                    cloned.name = format!("{} 副本", cloned.name);
                    app.config.pages.push(cloned);
                    app.config.active_page = app.config.pages.len() - 1;
                    d = true;
                }
                if let Some(i) = del_idx
                    && app.config.pages.len() > 1
                {
                    app.remove_workspace_page(i);
                }
            });
        d
    };

    let draw_detail = |app: &mut SericApp, ui: &mut egui::Ui| -> bool {
        let mut d = false;
        egui::Frame::new()
            .fill(pal.bg_subpanel)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(lang.text("编辑选中页面布局", "Edit Selected Page"));
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);
                d |= crate::ui::shared_widgets::workspace_page_editor_ui(ui, app.active_page_mut(), lang);
                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(lang.text("立即切换到此工作区", "Switch to This Workspace"))
                                .color(Color32::WHITE),
                        )
                        .fill(pal.accent_primary)
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .clicked()
                {
                    let idx = app.config.active_page;
                    app.switch_page(idx);
                    app.panels.screen = AppScreen::Editor;
                    app.panels.show_preferences_window = false;
                }
            });
        d
    };

    if ui.available_width() >= 600.0 {
        ui.columns(2, |cols| {
            dirty |= draw_list(app, &mut cols[0]);
            dirty |= draw_detail(app, &mut cols[1]);
        });
    } else {
        dirty |= draw_list(app, ui);
        ui.add_space(10.0);
        dirty |= draw_detail(app, ui);
    }

    dirty
}

fn show_plugins_prefs(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;

    // 内置 AI / MCP 与 CLI 接入卡片
    theme::sub_panel(ui, lang.text("内置 AI / MCP 服务与 CLI 工具", "Built-in AI MCP Server & CLI"), true, |ui| {
        let cli = format!("seric{}", std::env::consts::EXE_SUFFIX);
        let cli_path = std::env::current_exe().map(|exe| exe.with_file_name(&cli))
            .unwrap_or_else(|_| std::path::PathBuf::from(&cli));
        let mcp_snippet = serde_json::to_string_pretty(&serde_json::json!({
            "mcpServers": {"seric": {"command": cli_path, "args": ["mcp"]}}
        })).expect("CLI 配置只包含字符串");

        ui.label(lang.text(
            "丝线内置标准 stdio MCP 服务（seric mcp）与结构化 CLI，支持 Antigravity / Claude Code / Codex / Cursor 等 AI 直接创建编辑骨骼、打关键帧、导入导出 Spine/DragonBones/PSD、打包图集、编译 .srb 与渲染单帧 PNG 视觉验收。",
            "Seric ships a built-in stdio MCP server (`seric mcp`) and CLI so AI agents can inspect/edit rigs, keyframe animations, convert Spine/DragonBones/PSD, pack atlases, compile .srb, and render PNG frames.",
        ));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
            ui.label(format!("{}: {}", lang.text("CLI 路径", "CLI Path"), cli_path.display()));
            if ui.button(lang.text("复制 MCP 配置 JSON", "Copy MCP Config JSON")).clicked() {
                ui.ctx().copy_text(mcp_snippet.clone());
                app.status_message = lang
                    .text("已复制 seric MCP 配置 JSON 到剪贴板", "Copied seric MCP JSON config to clipboard")
                    .to_string();
            }
        });
        let mut preview = mcp_snippet;
        ui.add(
            egui::TextEdit::multiline(&mut preview)
                .code_editor()
                .desired_rows(8)
                .desired_width(f32::INFINITY)
                .interactive(false),
        );
        ui.small(lang.text(
            "CLI 示例: seric inspect <工程> | seric render-frame <工程> out.png 0 0.5 | seric import-spine <in.skel> <out.sericproj>",
            "CLI examples: seric inspect <proj> | seric render-frame <proj> out.png 0 0.5 | seric import-spine <in.skel> <out.sericproj>",
        ));
    });

    theme::sub_panel(ui, lang.text("多语言插件宿主（JS / Python / 内置 Lua 5.4 / 原生 DLL）", "Polyglot Plugin Host"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{}: {}",
                lang.text("扫描目录", "Plugins Dir"),
                app.plugin_host.plugins_dir.display()
            ));
            if ui.small_button(lang.text("重新扫描", "Reload")).clicked() {
                app.reload_plugins();
            }
            for (rt, lbl) in [
                (crate::plugins::PluginRuntime::JavaScript, "+ JS 模板"),
                (crate::plugins::PluginRuntime::Python, "+ Python 模板"),
                (crate::plugins::PluginRuntime::Lua, "+ Lua 模板"),
            ] {
                if ui.small_button(lbl).clicked() {
                    match app.plugin_host.scaffold_script_plugin(rt) {
                        Ok(dir) => {
                            app.reload_plugins();
                            app.status_message = format!("已生成 {} 插件模板: {}", rt.badge(), dir.display());
                        }
                        Err(err) => app.status_message = err,
                    }
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let js_label = app
                .plugin_host
                .js_runtime
                .as_deref()
                .unwrap_or(lang.text("未检测到 Node/Bun/Deno", "No JavaScript Runtime"));
            let py_label = app
                .plugin_host
                .py_runtime
                .as_deref()
                .unwrap_or(lang.text("未检测到 Python 3", "Python 3 Not Found"));
            crate::plugins::panel::runtime_badge(ui, crate::plugins::PluginRuntime::JavaScript);
            ui.label(
                egui::RichText::new(js_label)
                    .size(11.5)
                    .color(if app.plugin_host.js_runtime.is_some() { theme::palette().text_primary } else { theme::palette().text_muted }),
            );
            ui.add_space(8.0);
            crate::plugins::panel::runtime_badge(ui, crate::plugins::PluginRuntime::Python);
            ui.label(
                egui::RichText::new(py_label)
                    .size(11.5)
                    .color(if app.plugin_host.py_runtime.is_some() { theme::palette().text_primary } else { theme::palette().text_muted }),
            );
            ui.add_space(8.0);
            crate::plugins::panel::runtime_badge(ui, crate::plugins::PluginRuntime::Lua);
            ui.label(
                egui::RichText::new(lang.text("内置 Lua 5.4 (免安装)", "Built-in Lua 5.4"))
                    .size(11.5)
                    .color(theme::palette().text_primary),
            );
        });
        ui.small(lang.text(
            "Lua 5.4 已内嵌到编辑器（零外部依赖）；JavaScript 通过 Node/Bun 执行；Python 通过系统 Python 3 执行；另兼容 C ABI 原生 DLL。详见 docs/plugin-dev-guide.md。",
            "Embedded Lua 5.4 runs out-of-the-box; JS uses Node/Bun; Python uses Python 3; native C ABI DLLs are also supported.",
        ));
    });

    // 插件 UI 扩展 API 开发者速查卡片
    theme::sub_panel(
        ui,
        lang.text("插件 UI API 扩展指南（支持创建浮窗与追加界面控件）", "Plugin UI API Reference"),
        false,
        |ui| {
            ui.label(lang.text(
                "所有 JS / Python / Lua / Rust DLL 插件均可在 plugin.json 的 ui_panels 中静态声明界面，或在返回值 ui_ops 中动态创建/更新窗口与追加控件。",
                "JS / Python / Lua / Rust plugins can declare static `ui_panels` in plugin.json or return dynamic `ui_ops`.",
            ));
            ui.add_space(4.0);
            let mut api_doc = "挂载点 (mount): floating_window | plugin_panel | properties_bone | properties_slot | properties_ik | properties_physics | viewport_hud | topbar_menu\n控件类型 (type): row | column | section | separator | spacer | label | badge | progress | button | checkbox | slider | drag_float | text_input | select | color_picker\n动态指令 (ui_ops): upsert_panel | append_widgets | remove_panel | set_open | set_value\n\n-- Lua 5.4 一行弹窗示例:\nreturn { ok = true, message = \"已打开窗口\", ui_ops = {\n  seric.ui.window(\"my_win\", \"我的工具\", {\n    seric.ui.slider(\"deg\", \"角度\", -90, 90, 15, \"°\"),\n    seric.ui.button(\"apply\", \"应用\", \"rotate\", true)\n  }, 280, 180)\n}}".to_string();
            ui.add(
                egui::TextEdit::multiline(&mut api_doc)
                    .code_editor()
                    .desired_rows(9)
                    .desired_width(f32::INFINITY)
                    .interactive(false),
            );
        },
    );

    for plugin in &app.plugin_host.plugins {
        let title = format!("{}  v{}", plugin.manifest.name, plugin.manifest.version);
        theme::sub_panel(ui, &title, true, |ui| {
            ui.horizontal_wrapped(|ui| {
                crate::plugins::panel::runtime_badge(ui, plugin.runtime);
                ui.label(format!("ID: {}  ·  {}  ·  {}", plugin.manifest.id, plugin.manifest.author, plugin.file_name));
            });
            ui.label(egui::RichText::new(&plugin.manifest.description).color(theme::palette().text_muted));
            ui.label(format!(
                "{}: {}  |  {}: {}",
                lang.text("已注册动作", "Actions"),
                plugin.manifest.actions.len(),
                lang.text("扩展 UI 面板", "UI Panels"),
                plugin.ui_panels.len(),
            ));
        });
    }
}
