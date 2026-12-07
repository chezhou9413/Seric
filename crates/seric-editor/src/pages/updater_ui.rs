// 自动更新提示弹窗与偏好设置「软件更新」面板（用户可自由选择更新、暂不更新或跳过版本）

use crate::app::SericApp;
use crate::app::updater::{self, ReleaseInfo, UpdatePhase};
use crate::config::settings::DEFAULT_UPDATE_REPO_URL;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

// 渲染居中的软件更新选择浮窗（不强制拦截，用户可选择立即更新、暂不更新或跳过该版本）
pub fn show_update_window(app: &mut SericApp, ctx: &egui::Context) {
    if !app.updater.show_modal {
        return;
    }
    let lang = app.config.language;
    let pal = theme::palette();
    let screen = ctx.screen_rect();
    let win_w = 500.0_f32.min((screen.width() - 40.0).max(320.0));
    let win_h = 370.0_f32.min((screen.height() - 60.0).max(240.0));
    let pos = egui::Pos2::new(
        screen.center().x - win_w * 0.5,
        (screen.center().y - win_h * 0.5).max(screen.top() + 36.0),
    );

    let mut open = app.updater.show_modal;
    let mut close_requested = false;
    let mut start_download: Option<ReleaseInfo> = None;
    let mut skip_version: Option<String> = None;
    let mut trigger_retry = false;
    let mut trigger_cancel = false;
    let mut discard_staged: Option<std::path::PathBuf> = None;
    let mut apply_staged: Option<(std::path::PathBuf, std::path::PathBuf)> = None;
    let mut open_url: Option<String> = None;

    egui::Window::new(lang.text("软件更新 · Software Update", "Software Update"))
        .id(egui::Id::new("seric_update_modal"))
        .open(&mut open)
        .resizable(true)
        .collapsible(false)
        .fade_in(pal.animations)
        .fade_out(pal.animations)
        .default_pos(pos)
        .default_size([win_w, win_h])
        .min_size([360.0, 220.0])
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(Margin::symmetric(16, 14)),
        )
        .show(ctx, |ui| {
            let phase = app.updater.phase.clone();
            match phase {
                UpdatePhase::Idle => {
                    ui.label(lang.text("尚未检查更新。", "No update check performed yet."));
                    ui.add_space(10.0);
                    if ui.button(lang.text("立即检查更新", "Check Now")).clicked() {
                        trigger_retry = true;
                    }
                }
                UpdatePhase::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(lang.text(
                                "正在从 Git 仓库检查最新版本...",
                                "Checking Git repository for latest release...",
                            ))
                            .size(13.0)
                            .color(pal.text_primary),
                        );
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(&app.config.update_repo_url)
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                    ui.add_space(14.0);
                    if ui.button(lang.text("转到后台检查", "Hide to Background")).clicked() {
                        close_requested = true;
                    }
                }
                UpdatePhase::UpToDate { latest_version } => {
                    ui.horizontal(|ui| {
                        svg_icons::svg_inline(ui, SvgIcon::Check, 16.0, Color32::from_rgb(92, 214, 142));
                        ui.strong(
                            RichText::new(lang.text("当前已是最新版本", "You're Up to Date"))
                                .size(14.5)
                                .color(pal.text_primary),
                        );
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{}: v{}  ·  {}: v{}",
                            lang.text("当前版本", "Current"),
                            env!("CARGO_PKG_VERSION"),
                            lang.text("仓库最新", "Latest"),
                            latest_version
                        ))
                        .size(12.0)
                        .color(pal.text_muted),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.button(lang.text("重新检查", "Check Again")).clicked() {
                            trigger_retry = true;
                        }
                        if ui.button(lang.text("关闭", "Close")).clicked() {
                            close_requested = true;
                        }
                    });
                }
                UpdatePhase::Available(info) => {
                    show_release_header(ui, &info, lang, pal);
                    ui.add_space(8.0);
                    show_release_notes_box(ui, &info.notes, lang, pal, 150.0);
                    ui.add_space(8.0);

                    let dev_build = updater::is_dev_source_build();
                    let can_auto_install = info.download_url.is_some() && !dev_build;
                    if let Some(name) = &info.asset_name {
                        let mb = info.asset_size as f64 / (1024.0 * 1024.0);
                        ui.label(
                            RichText::new(format!(
                                "{}: {} ({:.1} MB)",
                                lang.text("匹配安装包", "Matched Package"),
                                name,
                                mb
                            ))
                            .size(11.0)
                            .color(pal.text_muted),
                        );
                    } else {
                        ui.label(
                            RichText::new(lang.text(
                                "该发行版暂无当前系统平台的预编译包，可前往 GitHub 发布页查看或源码构建。",
                                "No prebuilt archive for this platform; open the GitHub Release page.",
                            ))
                            .size(11.0)
                            .color(pal.accent_warm),
                        );
                    }
                    if dev_build {
                        ui.label(
                            RichText::new(lang.text(
                                "提示：当前运行在源码开发构建目录中，建议前往发布页下载或通过 git 拉取更新。",
                                "Note: Running from a Cargo dev build; download from the release page or pull via git.",
                            ))
                            .size(10.8)
                            .color(pal.accent_warm),
                        );
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if can_auto_install {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(lang.text("立即更新", "Update Now"))
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(pal.accent_primary)
                                    .min_size(Vec2::new(96.0, 28.0))
                                    .corner_radius(CornerRadius::same(5)),
                                )
                                .clicked()
                            {
                                start_download = Some(info.clone());
                            }
                        } else if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lang.text("打开发布页下载", "Open Release Page"))
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(pal.accent_primary)
                                .min_size(Vec2::new(124.0, 28.0))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            open_url = Some(info.html_url.clone());
                        }

                        if ui
                            .add(
                                egui::Button::new(lang.text("暂不更新", "Not Now"))
                                    .min_size(Vec2::new(82.0, 28.0))
                                    .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            close_requested = true;
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lang.text("跳过此版本", "Skip Version"))
                                        .color(pal.text_muted),
                                )
                                .min_size(Vec2::new(84.0, 28.0))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            skip_version = Some(info.version.clone());
                            close_requested = true;
                        }

                        if can_auto_install
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(lang.text("GitHub 发布页", "Release Page"))
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                        {
                            open_url = Some(info.html_url.clone());
                        }
                    });
                }
                UpdatePhase::Downloading { info, stage } => {
                    show_release_header(ui, &info, lang, pal);
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(8.0);
                        ui.strong(RichText::new(&stage).size(13.0).color(pal.text_primary));
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(lang.text(
                            "下载完成后会自动进行 SHA-256 校验，不会强制关闭编辑器，仍由你确认后再重启。",
                            "SHA-256 integrity is verified automatically; you confirm before restarting.",
                        ))
                        .size(11.2)
                        .color(pal.text_muted),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui.button(lang.text("取消下载", "Cancel Download")).clicked() {
                            trigger_cancel = true;
                        }
                        if ui.button(lang.text("后台下载", "Hide")).clicked() {
                            close_requested = true;
                        }
                    });
                }
                UpdatePhase::ReadyToRestart {
                    info,
                    staged_root,
                    staging_dir,
                } => {
                    ui.horizontal(|ui| {
                        svg_icons::svg_inline(ui, SvgIcon::Check, 16.0, Color32::from_rgb(92, 214, 142));
                        ui.strong(
                            RichText::new(format!(
                                "v{} {}",
                                info.version,
                                lang.text("已下载并完成 SHA-256 校验", "downloaded & SHA-256 verified")
                            ))
                            .size(14.0)
                            .color(pal.text_primary),
                        );
                    });
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(lang.text(
                                "点击「立即重启并更新」后，编辑器将关闭并自动替换安装目录中的程序与随包资源，随后重新启动。你的工程文件、samples/、backups/ 与 seric_config.json 均会保留；如有未保存的工程请先保存。",
                                "Clicking Restart & Update closes the editor, replaces app binaries and bundled resources, and relaunches. User projects, samples/, backups/, and seric_config.json are preserved. Save unsaved work first.",
                            ))
                            .size(11.5)
                            .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lang.text("立即重启并更新", "Restart & Update"))
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(46, 152, 102))
                                .min_size(Vec2::new(124.0, 28.0))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            apply_staged = Some((staged_root.clone(), staging_dir.clone()));
                        }
                        if ui
                            .add(
                                egui::Button::new(lang.text("稍后重启（先保存工程）", "Later"))
                                    .min_size(Vec2::new(110.0, 28.0))
                                    .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            close_requested = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lang.text("放弃本次更新", "Discard"))
                                        .color(pal.text_muted),
                                )
                                .min_size(Vec2::new(86.0, 28.0))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            discard_staged = Some(staging_dir.clone());
                            close_requested = true;
                        }
                    });
                }
                UpdatePhase::Error(message) => {
                    ui.strong(
                        RichText::new(lang.text("更新检查或下载失败", "Update Failed"))
                            .size(14.0)
                            .color(theme::AUTO_KEY_RED),
                    );
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&message)
                                .size(11.8)
                                .color(pal.text_primary),
                        )
                        .wrap(),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button(lang.text("重试检查", "Retry")).clicked() {
                            trigger_retry = true;
                        }
                        if ui.button(lang.text("关闭", "Close")).clicked() {
                            close_requested = true;
                        }
                    });
                }
            }
        });

    app.updater.show_modal = open && !close_requested;
    if trigger_retry {
        app.check_for_updates(true);
    }
    if trigger_cancel {
        app.updater.cancel_download();
        app.status_message = lang.text("已取消自动更新下载", "Cancelled update download").to_string();
    }
    if let Some(info) = start_download {
        app.updater.start_download(info);
    }
    if let Some(ver) = skip_version {
        app.config.skipped_update_version = ver.clone();
        app.save_config();
        app.status_message = format!(
            "{} v{ver}",
            lang.text("已跳过版本提示", "Skipped update prompt for")
        );
    }
    if let Some(dir) = discard_staged {
        let _ = std::fs::remove_dir_all(&dir);
        app.updater.phase = UpdatePhase::Idle;
    }
    if let Some(url) = open_url {
        if let Err(e) = crate::platform::open_url(&url) {
            app.status_message = format!("打开浏览器失败：{e}");
        }
    }
    if let Some((staged_root, staging_dir)) = apply_staged {
        match updater::launch_staged_update_and_prepare_exit(&staged_root, &staging_dir) {
            Ok(()) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(err) => {
                app.updater.phase = UpdatePhase::Error(err.clone());
                app.updater.show_modal = true;
                app.status_message = err;
            }
        }
    }
}

// 渲染偏好设置 -> 常规页中的「软件更新（Git 仓库源）」配置卡片
pub fn show_update_prefs_section(app: &mut SericApp, ui: &mut egui::Ui) -> bool {
    let lang = app.config.language;
    let pal = theme::palette();
    let mut dirty = false;

    theme::sub_panel(
        ui,
        lang.text("软件自动更新（Git 仓库源）", "Software Updates (Git Repository)"),
        true,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}: v{}",
                        lang.text("当前版本", "Current Version"),
                        env!("CARGO_PKG_VERSION")
                    ))
                    .strong()
                    .color(pal.text_primary),
                );
                ui.add_space(8.0);
                let (status_txt, status_col) = match &app.updater.phase {
                    UpdatePhase::Idle => (lang.text("尚未检查", "Not checked").to_string(), pal.text_muted),
                    UpdatePhase::Checking => {
                        (lang.text("正在检查更新...", "Checking...").to_string(), pal.accent_warm)
                    }
                    UpdatePhase::UpToDate { latest_version } => (
                        format!("{} (v{latest_version})", lang.text("已是最新", "Up to date")),
                        Color32::from_rgb(92, 214, 142),
                    ),
                    UpdatePhase::Available(info) => (
                        format!("{} v{}", lang.text("发现新版本", "Available"), info.version),
                        pal.accent_warm,
                    ),
                    UpdatePhase::Downloading { stage, .. } => (stage.clone(), pal.accent_primary),
                    UpdatePhase::ReadyToRestart { info, .. } => (
                        format!("v{} {}", info.version, lang.text("已就绪，待重启更新", "ready to restart")),
                        Color32::from_rgb(92, 214, 142),
                    ),
                    UpdatePhase::Error(message) => (message.clone(), theme::AUTO_KEY_RED),
                };
                ui.label(RichText::new(status_txt).size(11.5).color(status_col));
            });

            ui.add_space(4.0);
            dirty |= ui
                .checkbox(
                    &mut app.config.auto_check_updates,
                    lang.text(
                        "启动时自动检查更新（发现新版本后弹窗询问，可选择更新或跳过）",
                        "Check for updates on startup (always asks before updating)",
                    ),
                )
                .changed();

            ui.add_space(4.0);
            ui.label(lang.text("Git 仓库更新源（GitHub Releases）:", "Git Update Repository (GitHub Releases):"));
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 88.0).max(80.0);
                dirty |= ui
                    .add(
                        egui::TextEdit::singleline(&mut app.config.update_repo_url)
                            .desired_width(w)
                            .hint_text(DEFAULT_UPDATE_REPO_URL),
                    )
                    .changed();
                if ui.button(lang.text("恢复默认", "Default")).clicked() {
                    app.config.update_repo_url = DEFAULT_UPDATE_REPO_URL.to_string();
                    dirty = true;
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let busy = app.updater.is_busy();
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(lang.text("立即检查更新", "Check for Updates")),
                    )
                    .clicked()
                {
                    app.check_for_updates(true);
                }
                if app.updater.available_version().is_some()
                    && ui.button(lang.text("查看更新详情", "View Update")).clicked()
                {
                    app.updater.show_modal = true;
                }
                if !app.config.skipped_update_version.is_empty() {
                    let lbl = format!(
                        "{} (v{})",
                        lang.text("清除已跳过版本", "Clear Skipped"),
                        app.config.skipped_update_version
                    );
                    if ui.button(lbl).clicked() {
                        app.config.skipped_update_version.clear();
                        dirty = true;
                    }
                }
            });
        },
    );

    dirty
}

fn show_release_header(
    ui: &mut egui::Ui,
    info: &ReleaseInfo,
    lang: crate::config::i18n::Language,
    pal: theme::LivePalette,
) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(
            RichText::new(format!(
                "{}: v{}  →  v{}",
                lang.text("发现新版本", "New Version"),
                env!("CARGO_PKG_VERSION"),
                info.version
            ))
            .size(15.0)
            .color(pal.text_primary),
        );
        egui::Frame::new()
            .fill(pal.bg_subpanel)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(&info.repo_slug)
                        .size(10.5)
                        .color(pal.accent_warm),
                );
            });
    });
    if !info.published_at.is_empty() {
        let date = info.published_at.split('T').next().unwrap_or(&info.published_at);
        ui.label(
            RichText::new(format!("{} · {}", info.title, date))
                .size(11.2)
                .color(pal.text_muted),
        );
    }
}

fn show_release_notes_box(
    ui: &mut egui::Ui,
    notes: &str,
    lang: crate::config::i18n::Language,
    pal: theme::LivePalette,
    max_h: f32,
) {
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("seric_update_notes_scroll")
                .max_height(max_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let body = if notes.trim().is_empty() {
                        lang.text("该版本未填写更新说明。", "No release notes provided.")
                    } else {
                        notes.trim()
                    };
                    ui.add(
                        egui::Label::new(RichText::new(body).size(11.5).color(pal.text_primary))
                            .wrap(),
                    );
                });
        });
}
