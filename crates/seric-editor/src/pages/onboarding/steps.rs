// 首次启动引导页四步交互面板：欢迎文本与语言、样式与配色、习惯与引导设置、服务条款与启程

use super::{OnboardingLaunch, OnboardingState, stage::dock_short_label};
use crate::app::SericApp;
use crate::config::dock::DockPreset;
use crate::config::i18n::{self, Language};
use crate::config::keymap::{KeymapConfig, KeymapPreset, ShortcutAction};
use crate::config::settings::ThemePreset;
use crate::ui::svg_icons::{SvgIcon, svg_inline};
use crate::ui::theme::{self, LivePalette};
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

const MIT_LICENSE_RAW: &str = include_str!("../../../../../LICENSE.txt");

// 第 1 步：欢迎文本、核心特性简介与即时语言切换
pub(super) fn show_welcome_step(app: &mut SericApp, ui: &mut egui::Ui, pal: &LivePalette) {
    let lang = app.config.language;
    ui.label(
        RichText::new(lang.text("欢迎来到丝线", "Welcome to Seric"))
            .strong()
            .size(28.0)
            .color(pal.text_primary),
    );
    ui.add_space(8.0);
    ui.add(
        egui::Label::new(
            RichText::new(lang.text(
                "一根丝线，牵动骨架、网格与呼吸。丝线把骨骼装配、自由网格、约束物理与跨端运行时汇聚在同一张画布上——花一分钟按你的手感布置专属工作室。",
                "One silk thread connecting bones, meshes, and motion. Seric brings rigging, mesh deformation, physics constraints, and multi-engine runtimes into one canvas — take a minute to tailor your studio.",
            ))
            .size(13.5)
            .color(pal.text_muted),
        )
        .wrap(),
    );

    ui.add_space(18.0);
    let highlights = [
        (
            SvgIcon::Setup,
            pal.accent_primary,
            lang.text("独立练习沙箱", "Safe Practice Sandbox"),
            lang.text(
                "随时可进教程沙箱拆骨、调网格与试物理，退出后自动恢复你原来的工程。",
                "Experiment freely with rigs, meshes, and physics in tutorials; your real project is restored on exit.",
            ),
        ),
        (
            SvgIcon::Keyboard,
            pal.accent_warm,
            lang.text("顺手的操控与交互教学", "Tactile Controls & Guided Lessons"),
            lang.text(
                "支持两种快捷键习惯、五套工作区布局与主题配色，边操作边熟悉完整工作流。",
                "Choose your keymap, workspace layout, and color theme, and learn hands-on inside the canvas.",
            ),
        ),
        (
            SvgIcon::Plugin,
            Color32::from_rgb(96, 198, 162),
            lang.text("MIT 开源与单文件工程", "MIT Open-Source & Single-File Projects"),
            lang.text(
                "个人与商业项目免费使用，支持单文件打包、脚本/原生插件扩展与多引擎导出。",
                "Free for personal and commercial work, with portable single-file projects, plugins, and multi-engine export.",
            ),
        ),
    ];

    for (idx, (icon, accent, title, desc)) in highlights.iter().enumerate() {
        if idx > 0 {
            ui.add_space(10.0);
        }
        ui.horizontal_top(|ui| {
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            ui.painter().rect_filled(
                badge,
                CornerRadius::same(8),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28),
            );
            crate::ui::svg_icons::paint_svg(ui.painter(), badge.shrink(7.0), *icon, *accent);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(*title).strong().size(13.0).color(pal.text_primary));
                ui.add(egui::Label::new(RichText::new(*desc).size(11.8).color(pal.text_muted)).wrap());
            });
        });
    }

    ui.add_space(18.0);
    ui.label(
        RichText::new(lang.text("选择界面语言（即时生效）", "Choose Interface Language (Live)"))
            .strong()
            .size(12.5)
            .color(pal.text_primary),
    );
    ui.add_space(6.0);
    let is_auto = app.config.locale.eq_ignore_ascii_case("auto");
    let sys_loc = i18n::system_locale();
    let packs = i18n::installed_packs();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let auto_lbl = format!("{} ({sys_loc})", lang.text("自动跟随系统", "Follow System"));
        if choice_pill(ui, &auto_lbl, is_auto, pal).clicked() {
            app.set_locale("auto");
        }
        for pack in &packs {
            let selected = !is_auto && app.config.locale.eq_ignore_ascii_case(&pack.code);
            if choice_pill(ui, &pack.native_name, selected, pal).clicked() {
                app.set_locale(&pack.code);
            }
        }
    });
}

// 第 2 步：编辑器布局样式、主题颜色、自定义取色、画布亮度与界面缩放
pub(super) fn show_style_step(
    app: &mut SericApp,
    state: &mut OnboardingState,
    ui: &mut egui::Ui,
    pal: &LivePalette,
) -> bool {
    let lang = app.config.language;
    let mut dirty = false;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(lang.text("选择编辑器样式与颜色", "Choose Editor Style & Colors"))
                .strong()
                .size(19.0)
                .color(pal.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let reset_btn = egui::Button::new(
                RichText::new(lang.text("恢复默认外观", "Reset Appearance")).size(11.5).color(pal.text_muted),
            )
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(6));
            if ui.add(reset_btn).clicked() {
                app.config.theme_preset = ThemePreset::ObsidianNight;
                app.config.custom_colors = false;
                app.config.viewport_bg_gray = 58;
                app.config.ui_scale = 1.0;
                state.selected_dock = DockPreset::ClassicRight;
                app.active_page_mut().apply_dock_preset(DockPreset::ClassicRight);
                dirty = true;
            }
        });
    });
    ui.add_space(2.0);
    ui.label(
        RichText::new(lang.text(
            "所有外观更改会实时同步到左侧预览与整个工作室。",
            "Every choice updates the live preview and the entire studio immediately.",
        ))
        .size(12.0)
        .color(pal.text_muted),
    );

    // 1) 主题配色预设
    ui.add_space(14.0);
    ui.label(RichText::new(lang.text("主题配色", "Color Theme")).strong().size(12.5).color(pal.text_primary));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        for preset in ThemePreset::ALL {
            let active = !app.config.custom_colors && app.config.theme_preset == preset;
            if paint_theme_swatch_card(ui, preset, active, lang, pal).clicked() {
                app.config.theme_preset = preset;
                app.config.custom_colors = false;
                dirty = true;
            }
        }
    });

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        dirty |= ui
            .checkbox(&mut app.config.custom_colors, lang.text("自定义窗口颜色", "Custom Window Colors"))
            .changed();
        if app.config.custom_colors {
            ui.add_space(6.0);
            ui.label(RichText::new(lang.text("背景色", "Background")).size(11.5).color(pal.text_muted));
            if ui.color_edit_button_srgb(&mut app.config.custom_bg_rgb).changed() {
                let bg = app.config.custom_bg_rgb;
                let tx = app.config.custom_text_rgb;
                let bg_luma = 0.299 * bg[0] as f32 + 0.587 * bg[1] as f32 + 0.114 * bg[2] as f32;
                let tx_luma = 0.299 * tx[0] as f32 + 0.587 * tx[1] as f32 + 0.114 * tx[2] as f32;
                if (bg_luma - tx_luma).abs() < 78.0 {
                    app.config.custom_text_rgb = if bg_luma > 135.0 { [22, 26, 34] } else { [234, 238, 244] };
                }
                dirty = true;
            }
            ui.label(RichText::new(lang.text("强调色", "Accent")).size(11.5).color(pal.text_muted));
            dirty |= ui.color_edit_button_srgb(&mut app.config.custom_accent_rgb).changed();
            ui.label(RichText::new(lang.text("文本色", "Text")).size(11.5).color(pal.text_muted));
            dirty |= ui.color_edit_button_srgb(&mut app.config.custom_text_rgb).changed();
        }
    });

    // 2) 工作区布局样式（带缩略示意图）
    ui.add_space(14.0);
    ui.label(RichText::new(lang.text("工作区布局样式", "Workspace Layout Style")).strong().size(12.5).color(pal.text_primary));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        for preset in DockPreset::ALL {
            let active = state.selected_dock == preset;
            if paint_dock_preset_card(ui, preset, active, lang, pal).clicked() {
                state.selected_dock = preset;
                app.active_page_mut().apply_dock_preset(preset);
                dirty = true;
            }
        }
    });

    // 3) 视口底色与界面缩放
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        ui.label(RichText::new(lang.text("画布明度", "Canvas Tone")).strong().size(12.0).color(pal.text_primary));
        for (gray, lbl) in [
            (34_u8, lang.text("深邃", "Deep")),
            (58_u8, lang.text("标准", "Neutral")),
            (92_u8, lang.text("中灰", "Mid")),
            (156_u8, lang.text("明灰", "Light")),
        ] {
            let selected = (app.config.viewport_bg_gray as i16 - gray as i16).abs() <= 10;
            if choice_pill(ui, lbl, selected, pal).clicked() {
                app.config.viewport_bg_gray = gray;
                dirty = true;
            }
        }
    });

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        ui.label(RichText::new(lang.text("界面缩放", "UI Scale")).strong().size(12.0).color(pal.text_primary));
        for (scale, lbl) in [
            (0.85_f32, "85%"),
            (1.00_f32, "100%"),
            (1.15_f32, "115%"),
            (1.30_f32, "130%"),
        ] {
            let selected = (app.config.ui_scale - scale).abs() < 0.03;
            if choice_pill(ui, lbl, selected, pal).clicked() {
                app.config.ui_scale = scale;
                dirty = true;
            }
        }
    });

    dirty
}

// 第 3 步：快捷键方案、工作流开关与默认帧率引导设置
pub(super) fn show_prefs_step(app: &mut SericApp, ui: &mut egui::Ui, pal: &LivePalette) -> bool {
    let lang = app.config.language;
    let mut dirty = false;

    ui.label(
        RichText::new(lang.text("常用引导与创作设置", "Workflow & Guided Preferences"))
            .strong()
            .size(19.0)
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
    ui.label(
        RichText::new(lang.text(
            "按你的操作习惯预先配置快捷键、关键帧与自动保护，之后随时可在偏好设置中调整。",
            "Preset your shortcut style, keying flow, and safety options. You can change any of these later in Preferences.",
        ))
        .size(12.0)
        .color(pal.text_muted),
    );

    // 1) 快捷键预设双卡
    ui.add_space(14.0);
    ui.label(RichText::new(lang.text("快捷键操作习惯", "Keymap Style")).strong().size(12.5).color(pal.text_primary));
    ui.add_space(6.0);
    let is_classic = app
        .config
        .keymap
        .get(ShortcutAction::ToolMove)
        .is_some_and(|b| b.key.eq_ignore_ascii_case("W"));
    let half_w = ((ui.available_width() - 10.0) * 0.5).max(170.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if paint_keymap_card(
            ui,
            half_w,
            lang.text("丝线默认方案", "Seric Default"),
            "Q / G / R / S",
            lang.text("选择 / 移动 / 旋转 / 缩放，左手单区高频触发。", "Select / Move / Rotate / Scale under one hand."),
            !is_classic,
            pal,
        )
        .clicked()
        {
            app.config.keymap = KeymapConfig::from_preset(KeymapPreset::SericDefault);
            dirty = true;
        }
        if paint_keymap_card(
            ui,
            half_w,
            lang.text("经典 W/E/R/K 方案", "Classic W/E/R/K"),
            "W / E / R / K",
            lang.text("移动 / 旋转 / 缩放 / 关键帧，贴合传统动画键位。", "Move / Rotate / Scale / Insert Key classic layout."),
            is_classic,
            pal,
        )
        .clicked()
        {
            app.config.keymap = KeymapConfig::from_preset(KeymapPreset::ClassicWerk);
            dirty = true;
        }
    });

    // 2) 默认帧率
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        ui.label(RichText::new(lang.text("默认动画帧率", "Default Frame Rate")).strong().size(12.5).color(pal.text_primary));
        for fps in [24_u32, 30, 60] {
            let lbl = format!("{fps} FPS");
            if choice_pill(ui, &lbl, app.config.default_fps == fps, pal).clicked() {
                app.config.default_fps = fps;
                dirty = true;
            }
        }
    });

    // 3) 创作与保护开关
    ui.add_space(14.0);
    ui.label(RichText::new(lang.text("工作台习惯", "Studio Behavior")).strong().size(12.5).color(pal.text_primary));
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            dirty |= ui
                .checkbox(
                    &mut app.config.start_on_welcome,
                    lang.text("启动软件时先显示「开始欢迎页」便于切换工程与模板", "Show Start Page on launch for quick project & template switching"),
                )
                .changed();
            if ui
                .checkbox(
                    &mut app.config.default_auto_key,
                    lang.text("动画模式默认开启自动关键帧（拖动骨骼自动记帧）", "Enable Auto-Key by default in Animate mode"),
                )
                .changed()
            {
                app.document.auto_key = app.config.default_auto_key;
                dirty = true;
            }
            dirty |= ui
                .checkbox(
                    &mut app.config.enable_animations,
                    lang.text("启用界面平滑过渡与交互动效", "Enable smooth UI transitions and motion"),
                )
                .changed();
            dirty |= ui
                .checkbox(
                    &mut app.config.auto_backup_enabled,
                    lang.text("开启定时自动备份与保存前快照，防止意外丢稿", "Enable periodic auto-backup & pre-save snapshots"),
                )
                .changed();
            dirty |= ui
                .checkbox(
                    &mut app.config.auto_check_updates,
                    lang.text("启动时自动检查新版本（仅提示，由你决定是否更新）", "Automatically check for updates on launch (prompt only)"),
                )
                .changed();
        });

    dirty
}

// 第 4 步：使用条款与 MIT 开源许可协议、强制同意勾选与启程去向选择
pub(super) fn show_terms_step(
    app: &SericApp,
    state: &mut OnboardingState,
    ui: &mut egui::Ui,
    pal: &LivePalette,
) {
    let lang = app.config.language;
    ui.label(
        RichText::new(lang.text("服务条款与开源许可协议", "Terms of Use & Open-Source License"))
            .strong()
            .size(19.0)
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
    ui.label(
        RichText::new(lang.text(
            "进入工作室前，请阅读以下简要条款并确认同意。",
            "Please review and accept these concise terms before entering the studio.",
        ))
        .size(12.0)
        .color(pal.text_muted),
    );

    ui.add_space(10.0);
    egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("onboarding_terms_scroll")
                .max_height(248.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let clauses = [
                        (
                            lang.text("1. MIT 开源授权", "1. MIT Open-Source License"),
                            lang.text(
                                "丝线（Seric）桌面编辑器、命令行工具及配套运行时遵循 MIT 开源许可协议发布。您可在个人与商业项目中免费使用、复制、修改、集成与分发本软件及其导出内容，无席位订阅或收入分成限制。",
                                "Seric editor, CLI, and companion runtimes are released under the MIT License. You may freely use, copy, modify, integrate, and distribute them in personal and commercial projects with no subscription fees or royalties.",
                            ),
                        ),
                        (
                            lang.text("2. 本地创作与素材权责", "2. Local Data & Asset Responsibility"),
                            lang.text(
                                "您的工程文件、贴图、音频与导出的角色包完全保存在本地设备中，编辑器不会未经许可上传您的作品内容。请确保您导入的外部美术、字体与音频素材拥有合法使用授权。",
                                "Your projects, textures, audio, and exported bundles stay on your local device; Seric never uploads your artwork without permission. Please ensure you hold legal rights to any third-party art, fonts, or audio you import.",
                            ),
                        ),
                        (
                            lang.text("3. 脚本与原生插件安全", "3. Scripts & Native Plugin Safety"),
                            lang.text(
                                "编辑器支持加载本地脚本与原生插件以扩展能力。插件代码将在您的本机权限下执行，启用来自第三方的插件前请自行核实来源可靠性并承担相应运行风险。",
                                "Seric supports local scripts and native plugins. Plugins run with local user privileges — verify third-party plugins before enabling them and assume responsibility for their behavior.",
                            ),
                        ),
                        (
                            lang.text("4. 免责声明", "4. Warranty Disclaimer"),
                            lang.text(
                                "本软件按「现状（AS IS）」提供，不附带任何明示或默示担保。在任何情况下，作者与版权持有人均不对因使用本软件产生的数据损失或直接/间接损害承担责任；建议开启自动备份并妥善做好工程版本管理。",
                                "This software is provided 'AS IS', without warranty of any kind. The authors and copyright holders are not liable for data loss or damages arising from its use; keeping auto-backup enabled is recommended.",
                            ),
                        ),
                    ];
                    for (idx, (head, body)) in clauses.iter().enumerate() {
                        if idx > 0 {
                            ui.add_space(8.0);
                        }
                        ui.label(RichText::new(*head).strong().size(12.2).color(pal.text_primary));
                        ui.add(egui::Label::new(RichText::new(*body).size(11.5).color(pal.text_muted)).wrap());
                    }

                    ui.add_space(10.0);
                    let raw_lbl = if state.show_mit_raw {
                        lang.text("收起 MIT 协议原文", "Hide Original MIT License Text")
                    } else {
                        lang.text("查看 MIT 协议原文", "View Original MIT License Text")
                    };
                    if ui.add(egui::Button::new(RichText::new(raw_lbl).size(11.2).color(pal.accent_primary)).frame(false)).clicked() {
                        state.show_mit_raw = !state.show_mit_raw;
                    }
                    if state.show_mit_raw {
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(MIT_LICENSE_RAW.trim())
                                    .font(FontId::monospace(10.5))
                                    .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                    }
                });
        });

    ui.add_space(12.0);
    let box_stroke = if state.terms_checked {
        Stroke::new(1.4_f32, pal.accent_warm)
    } else {
        Stroke::new(1.2_f32, pal.accent_primary)
    };
    let box_fill = if state.terms_checked {
        Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), 20)
    } else {
        pal.bg_panel
    };
    egui::Frame::new()
        .fill(box_fill)
        .stroke(box_stroke)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut state.terms_checked,
                    RichText::new(lang.text(
                        "我已阅读并同意《丝线 Seric 使用条款与 MIT 开源许可协议》",
                        "I have read and agree to the Seric Terms of Use & MIT License",
                    ))
                    .strong()
                    .size(12.4)
                    .color(pal.text_primary),
                );
            });
        });

    if !state.reopened_from_menu {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            svg_inline(ui, SvgIcon::Animate, 13.0, pal.accent_warm);
            ui.label(RichText::new(lang.text("完成后前往：", "After confirming, start at:")).strong().size(12.0).color(pal.text_primary));
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for (dest, lbl) in [
                (OnboardingLaunch::StartLessonOne, lang.text("从第 1 课开始互动练习", "Start Lesson 1 Sandbox")),
                (OnboardingLaunch::OpenTutorialHub, lang.text("先挑想学的教程章节", "Browse Tutorial Hub")),
                (OnboardingLaunch::EnterWorkspace, lang.text("直接进入工作区", "Enter Workspace Directly")),
            ] {
                if choice_pill(ui, lbl, state.launch == dest, pal).clicked() {
                    state.launch = dest;
                }
            }
        });
    }
}

fn choice_pill(ui: &mut egui::Ui, text: &str, active: bool, pal: &LivePalette) -> egui::Response {
    let fill = if active {
        Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), if pal.is_light { 34 } else { 44 })
    } else {
        pal.bg_panel
    };
    let stroke = if active {
        Stroke::new(1.5_f32, pal.accent_primary)
    } else {
        Stroke::new(1.0_f32, pal.border_subtle)
    };
    let fg = if active { pal.text_primary } else { pal.text_muted };
    let btn = egui::Button::new(RichText::new(text).size(12.0).color(fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(7));
    ui.add(btn)
}

fn paint_theme_swatch_card(
    ui: &mut egui::Ui,
    preset: ThemePreset,
    active: bool,
    lang: Language,
    pal: &LivePalette,
) -> egui::Response {
    let size = Vec2::new(112.0, 56.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let sw = preset.swatches();
    let bg = Color32::from_rgb(sw[0][0], sw[0][1], sw[0][2]);
    let card = Color32::from_rgb(sw[1][0], sw[1][1], sw[1][2]);
    let acc = Color32::from_rgb(sw[2][0], sw[2][1], sw[2][2]);
    let painter = ui.painter();

    painter.rect_filled(rect, CornerRadius::same(8), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(
            if active { 2.0_f32 } else if resp.hovered() { 1.3_f32 } else { 1.0_f32 },
            if active { acc } else if resp.hovered() { pal.text_muted } else { pal.border_subtle },
        ),
        StrokeKind::Inside,
    );
    for (i, c) in [bg, card, acc].into_iter().enumerate() {
        let p = Pos2::new(rect.left() + 14.0 + i as f32 * 13.0, rect.top() + 14.0);
        painter.circle_filled(p, 4.3, c);
        painter.circle_stroke(p, 4.3, Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 120)));
    }
    let txt_col = if preset == ThemePreset::PaperLight {
        Color32::from_rgb(28, 32, 40)
    } else {
        Color32::from_rgb(240, 242, 248)
    };
    let label = preset.label(lang);
    let g = theme::fitted_text(ui, label, FontId::proportional(11.2), txt_col, rect.width() - 14.0, 1);
    painter
        .with_clip_rect(rect)
        .galley(Pos2::new(rect.left() + 8.0, rect.bottom() - g.size().y - 5.0), g, txt_col);
    resp.on_hover_text(label)
}

fn paint_dock_preset_card(
    ui: &mut egui::Ui,
    preset: DockPreset,
    active: bool,
    lang: Language,
    pal: &LivePalette,
) -> egui::Response {
    let size = Vec2::new(112.0, 74.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let bg = if active {
        Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), if pal.is_light { 24 } else { 32 })
    } else {
        pal.bg_panel
    };
    painter.rect_filled(rect, CornerRadius::same(8), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(
            if active { 1.8_f32 } else { 1.0_f32 },
            if active { pal.accent_primary } else if resp.hovered() { pal.text_muted } else { pal.border_subtle },
        ),
        StrokeKind::Inside,
    );

    // 微型工作区结构示意图
    let wire = Rect::from_min_max(Pos2::new(rect.left() + 10.0, rect.top() + 8.0), Pos2::new(rect.right() - 10.0, rect.bottom() - 22.0));
    let vp_col = Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), if active { 140 } else { 78 });
    let side_col = Color32::from_rgba_unmultiplied(pal.text_muted.r(), pal.text_muted.g(), pal.text_muted.b(), 88);
    let tl_col = Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), if active { 155 } else { 95 });
    let g = 2.0_f32;
    let top_b = wire.bottom() - 9.0;
    let tl = Rect::from_min_max(Pos2::new(wire.left(), top_b + g), wire.max);
    match preset {
        DockPreset::LeftOutlinerRightProps => {
            let s = wire.width() * 0.24;
            painter.rect_filled(Rect::from_min_max(wire.min, Pos2::new(wire.left() + s, top_b)), 2.0, side_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.left() + s + g, wire.top()), Pos2::new(wire.right() - s - g, top_b)), 2.0, vp_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.right() - s, wire.top()), Pos2::new(wire.right(), top_b)), 2.0, side_col);
            painter.rect_filled(tl, 2.0, tl_col);
        }
        DockPreset::MergedRightTabs => {
            let s = wire.width() * 0.28;
            painter.rect_filled(Rect::from_min_max(wire.min, Pos2::new(wire.right() - s - g, top_b)), 2.0, vp_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.right() - s, wire.top()), Pos2::new(wire.right(), top_b)), 2.0, side_col);
            painter.rect_filled(tl, 2.0, tl_col);
        }
        DockPreset::RiggingSplitConstraints => {
            let s = wire.width() * 0.23;
            let mid_y = (wire.top() + top_b) * 0.5;
            painter.rect_filled(Rect::from_min_max(wire.min, Pos2::new(wire.left() + s, top_b)), 2.0, side_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.left() + s + g, wire.top()), Pos2::new(wire.right() - s - g, top_b)), 2.0, vp_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.right() - s, wire.top()), Pos2::new(wire.right(), mid_y - 1.0)), 2.0, side_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.right() - s, mid_y + 1.0), Pos2::new(wire.right(), top_b)), 2.0, side_col);
            painter.rect_filled(tl, 2.0, tl_col);
        }
        DockPreset::AnimationDualTrack => {
            let s = wire.width() * 0.26;
            let mid_x = wire.center().x;
            painter.rect_filled(Rect::from_min_max(wire.min, Pos2::new(wire.right() - s - g, top_b)), 2.0, vp_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.right() - s, wire.top()), Pos2::new(wire.right(), top_b)), 2.0, side_col);
            painter.rect_filled(Rect::from_min_max(tl.min, Pos2::new(mid_x - 1.0, tl.bottom())), 2.0, tl_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(mid_x + 1.0, tl.top()), tl.max), 2.0, vp_col);
        }
        _ => {
            let s = wire.width() * 0.28;
            let mid_y = (wire.top() + top_b) * 0.5;
            painter.rect_filled(Rect::from_min_max(wire.min, Pos2::new(wire.right() - s - g, top_b)), 2.0, vp_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.right() - s, wire.top()), Pos2::new(wire.right(), mid_y - 1.0)), 2.0, side_col);
            painter.rect_filled(Rect::from_min_max(Pos2::new(wire.right() - s, mid_y + 1.0), Pos2::new(wire.right(), top_b)), 2.0, side_col);
            painter.rect_filled(tl, 2.0, tl_col);
        }
    }

    let label = dock_short_label(preset, lang);
    let g_txt = theme::fitted_text(ui, label, FontId::proportional(11.0), if active { pal.text_primary } else { pal.text_muted }, rect.width() - 10.0, 1);
    painter.with_clip_rect(rect).galley(
        Pos2::new(rect.center().x - g_txt.size().x * 0.5, rect.bottom() - g_txt.size().y - 4.0),
        g_txt,
        if active { pal.text_primary } else { pal.text_muted },
    );
    resp.on_hover_text(preset.label(lang))
}

fn paint_keymap_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    keys: &str,
    desc: &str,
    active: bool,
    pal: &LivePalette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 82.0), Sense::click());
    let painter = ui.painter();
    let fill = if active {
        Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), if pal.is_light { 24 } else { 32 })
    } else {
        pal.bg_panel
    };
    painter.rect_filled(rect, CornerRadius::same(9), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(9),
        Stroke::new(if active { 1.8_f32 } else { 1.0_f32 }, if active { pal.accent_primary } else { pal.border_subtle }),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(Vec2::new(12.0, 10.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.horizontal(|ui| {
        ui.label(RichText::new(title).strong().size(12.8).color(pal.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(keys).font(FontId::monospace(11.0)).color(if active { pal.accent_warm } else { pal.text_muted }));
        });
    });
    child.add_space(4.0);
    child.add(egui::Label::new(RichText::new(desc).size(11.4).color(pal.text_muted)).wrap());
    resp
}
