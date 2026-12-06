// 开始欢迎页：居中画廊布局、快捷新建/导入、5 套内置模版、最近工程与开源案例库

use crate::app::{AppScreen, SericApp};
use crate::pages::templates::{self, ProjectTemplate};
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets::{read_package_manifest, scan_sericproj_packages};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use seric_core::demo::create_demo_skeleton;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct CaseItem {
    pub title: String,
    pub path: Option<PathBuf>,
    pub license: String,
    pub bones: usize,
    pub slots: usize,
    pub animations: usize,
    pub textures: usize,
    pub summary: String,
}

// 扫描 samples/ 下全部本地与转换案例工程包
pub fn scan_case_gallery() -> Vec<CaseItem> {
    let mut items = vec![CaseItem {
        title: "丝线灵偶 · 跃起挥斩（官方内置）".to_string(),
        path: None,
        license: "MIT".to_string(),
        bones: 13,
        slots: 22,
        animations: 3,
        textures: 0,
        summary: "演示三段循环动作、叠加发光特效、披风物理飘动、双皮肤换装、事件帧与滑块约束".to_string(),
    }];

    let mut pkg_dirs: Vec<PathBuf> = Vec::new();
    for dir in crate::platform::resource_dirs("samples") {
        pkg_dirs.extend(scan_sericproj_packages(&dir));
    }
    pkg_dirs.sort_by(|a, b| {
        let rank = |p: &Path| {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name.starts_with("dyn_illust") {
                0
            } else if name.starts_with("char_") || name.starts_with("build_char") {
                1
            } else if name.starts_with("enemy_") {
                2
            } else if name.starts_with("token_") {
                3
            } else {
                4
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
    });

    for dir in pkg_dirs {
        let parsed = read_package_manifest(&dir);
        let fallback_name = dir
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "开源案例".to_string());

        let (title, source, license, bones, slots, animations, textures) = match parsed {
            Some(m) => (
                if m.project_name.is_empty() { fallback_name } else { m.project_name },
                if m.source.is_empty() { "本地转换工程".to_string() } else { m.source },
                if m.license.is_empty() { "Spine".to_string() } else { m.license },
                m.bones,
                m.slots,
                m.animations,
                m.textures,
            ),
            None => (fallback_name, "本地工程包".to_string(), "Seric".to_string(), 0, 0, 0, 0),
        };

        let summary = format!("含透明贴图图集与预编译 SRB · {source}");
        items.push(CaseItem {
            title,
            path: Some(dir),
            license,
            bones,
            slots,
            animations,
            textures,
            summary,
        });
    }
    items
}


// 渲染严格居中、在任意分辨率下都不挤压不重叠的开始欢迎页
pub fn show_start_page(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    egui::ScrollArea::vertical()
        .id_salt("start_page_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let content_w = (ui.available_width() - 40.0).clamp(620.0, 1100.0);
            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(content_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        show_hero_banner(app, ui, lang, pal);
                        ui.add_space(14.0);
                        show_templates_section(app, ui);
                        ui.add_space(14.0);
                        show_recent_and_cases_columns(app, ui, lang, pal);
                        ui.add_space(24.0);
                    },
                );
            });
        });
}

// 顶部品牌横幅与快捷新建/导入区
fn show_hero_banner(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: crate::config::i18n::Language,
    pal: theme::LivePalette,
) {
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let row_w = ui.available_width();
            let right_w = 310.0_f32.min(row_w * 0.48);
            let left_w = (row_w - right_w - 12.0).max(200.0);

            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 46.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        icons::icon_inline(ui, Icon::SericLogo, 40.0, pal.accent_warm);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("{}  {}", lang.text("丝线 · Seric 2D", "Seric 2D Studio"), env!("CARGO_PKG_VERSION")))
                                    .size(21.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(lang.text(
                                        "跨引擎 2D 骨骼动画与动效创作套件",
                                        "Cross-engine 2D skeletal animation studio",
                                    ))
                                    .size(12.0)
                                    .color(pal.text_muted),
                                )
                                .wrap(),
                            );
                        });
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(lang.text("进入编辑器", "Open Editor"))
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(pal.accent_primary)
                            .min_size(Vec2::new(118.0, 32.0))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        app.panels.screen = AppScreen::Editor;
                    }

                    let tut_total = app.tutorial.catalog.len();
                    let tut_done = app
                        .tutorial
                        .catalog
                        .iter()
                        .filter(|c| app.config.completed_tutorials.contains(&c.chapter.id))
                        .count();
                    let tut_lbl = if tut_total > 0 {
                        format!(
                            "{} ({tut_done}/{tut_total})",
                            lang.text("互动教程", "Tutorials")
                        )
                    } else {
                        lang.text("互动教程", "Tutorials").to_string()
                    };
                    let tut_fg = if pal.is_light { Color32::WHITE } else { Color32::from_rgb(20, 22, 28) };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tut_lbl).strong().color(tut_fg))
                                .fill(pal.accent_warm)
                                .min_size(Vec2::new(136.0, 32.0))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text(lang.text(
                            "按章节分步练习，带独立沙箱与进度记录",
                            "Step-by-step interactive chapters in isolated sandboxes",
                        ))
                        .clicked()
                    {
                        app.tutorial.show_hub = true;
                    }
                });
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if action_tile(ui, SvgIcon::Plus, lang.text("新建空白工程", "New Project"), pal.accent_warm).clicked() {
                    app.create_blank_project(ui.ctx());
                }
                if action_tile(ui, SvgIcon::FolderOpen, lang.text("打开 .seric 工程", "Open .seric"), pal.accent_primary).clicked() {
                    app.open_seric_dialog(ui.ctx());
                }
                if action_tile(ui, SvgIcon::PackageIn, lang.text("导入工程包 (.sericproj)", "Import Package"), Color32::from_rgb(92, 184, 108)).clicked() {
                    app.import_project_package_dialog(ui.ctx());
                }
                if action_tile(ui, SvgIcon::Layers, lang.text("导入 PSD 图层", "Import PSD"), Color32::from_rgb(104, 174, 245)).clicked() {
                    app.import_psd_dialog(ui.ctx());
                }
                if action_tile(ui, SvgIcon::Dragon, lang.text("导入 DragonBones", "Import DragonBones"), Color32::from_rgb(232, 148, 84)).clicked() {
                    app.import_dragonbones_dialog(ui.ctx());
                }
                if action_tile(ui, SvgIcon::Spine, lang.text("导入 Spine (.json/.skel)", "Import Spine"), Color32::from_rgb(218, 114, 134)).clicked() {
                    app.import_spine_dialog(ui.ctx());
                }
                if action_tile(ui, SvgIcon::Layers, lang.text("导入 Live2D (.model3/.moc3)", "Import Live2D"), Color32::from_rgb(112, 214, 255)).clicked() {
                    app.import_live2d_dialog(ui.ctx());
                }
                if action_tile(ui, SvgIcon::Settings, lang.text("偏好设置", "Preferences"), pal.text_primary).clicked() {
                    app.open_preferences_window(None);
                }
            });
        });
}

// 渲染首页内置 5 套开箱即用模版工程画廊
fn show_templates_section(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let mut open_preset = None;

    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                svg_icons::svg_inline(ui, SvgIcon::Projects, 15.0, pal.accent_warm);
                ui.strong(
                    RichText::new(lang.text("模版工程", "Starter Templates"))
                        .size(14.0)
                        .color(pal.text_primary),
                );
                ui.label(
                    RichText::new(lang.text(
                        "5 套开箱即用的预置骨架，点击即可开始编辑",
                        "5 ready-to-use rigs — click any card to open",
                    ))
                    .size(11.5)
                    .color(pal.text_muted),
                );
            });
            ui.add_space(10.0);

            let avail = ui.available_width();
            let cols_cnt = if avail >= 1020.0 {
                5
            } else if avail >= 660.0 {
                3
            } else {
                2
            };
            for row in templates::STARTER_TEMPLATES.chunks(cols_cnt) {
                ui.columns(cols_cnt, |cols| {
                    for (idx, tpl) in row.iter().enumerate() {
                        if template_card(&mut cols[idx], tpl, lang) {
                            open_preset = Some(tpl.preset);
                        }
                    }
                });
                ui.add_space(8.0);
            }
        });

    if let Some(preset) = open_preset {
        app.open_template_project(ui.ctx(), preset);
    }
}

fn template_card(
    ui: &mut egui::Ui,
    tpl: &ProjectTemplate,
    lang: crate::config::i18n::Language,
) -> bool {
    let pal = theme::palette();
    let accent = Color32::from_rgb(tpl.accent_rgb[0], tpl.accent_rgb[1], tpl.accent_rgb[2]);
    let mut clicked = false;
    let frame_resp = egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(11, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(132.0);
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                ui.painter().rect_filled(
                    ir,
                    CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 30),
                );
                svg_icons::paint_svg(ui.painter(), ir.shrink(5.0), tpl.icon, accent);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(lang.text(tpl.tag_zh, tpl.tag_en))
                                    .size(10.0)
                                    .color(accent),
                            );
                        });
                });
            });
            ui.add_space(7.0);
            ui.add(
                egui::Label::new(
                    RichText::new(lang.text(tpl.title_zh, tpl.title_en))
                        .strong()
                        .size(12.5)
                        .color(pal.text_primary),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(lang.text(tpl.desc_zh, tpl.desc_en))
                        .size(11.0)
                        .color(pal.text_muted),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            if ui
                .add_sized(
                    [ui.available_width(), 24.0],
                    egui::Button::new(
                        RichText::new(lang.text("使用此模版", "Use Template"))
                            .size(11.5)
                            .color(pal.text_primary),
                    )
                    .fill(pal.bg_elevated)
                    .corner_radius(CornerRadius::same(5)),
                )
                .clicked()
            {
                clicked = true;
            }
        });
    if frame_resp.response.hovered() {
        ui.painter().rect_stroke(
            frame_resp.response.rect,
            CornerRadius::same(7),
            Stroke::new(1.2_f32, accent),
            egui::StrokeKind::Inside,
        );
    }
    clicked
}

// 下方双栏：左栏最近工程 + 右栏本地工程与案例库（全部采用两行防重叠卡片）
fn show_recent_and_cases_columns(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: crate::config::i18n::Language,
    pal: theme::LivePalette,
) {
    let use_two_cols = ui.available_width() >= 760.0;
    if use_two_cols {
        ui.columns(2, |cols| {
            show_recent_projects_card(app, &mut cols[0], lang, pal);
            show_cases_gallery_card(app, &mut cols[1], lang, pal);
        });
    } else {
        show_recent_projects_card(app, ui, lang, pal);
        ui.add_space(12.0);
        show_cases_gallery_card(app, ui, lang, pal);
    }
}

fn show_recent_projects_card(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: crate::config::i18n::Language,
    pal: theme::LivePalette,
) {
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(340.0);
            ui.horizontal(|ui| {
                ui.strong(RichText::new(lang.text("最近工程", "Recent Projects")).size(14.0).color(pal.text_primary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(lang.text("工程管理", "Manage")).clicked() {
                        app.open_projects_window();
                    }
                });
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(6.0);

            if app.config.recent_projects.is_empty() {
                ui.add_space(16.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(lang.text(
                            "暂无最近打开的工程，可以从上方模版新建，或从右侧案例库一键打开。",
                            "No recent projects yet. Pick a template above or open a case on the right.",
                        ))
                        .color(pal.text_muted),
                    )
                    .wrap(),
                );
                return;
            }

            let recents = app.config.recent_projects.clone();
            let mut open_req: Option<(String, bool)> = None;
            let mut remove_idx: Option<usize> = None;

            for (idx, item) in recents.iter().enumerate() {
                egui::Frame::new()
                    .fill(pal.bg_panel)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let avail = ui.available_width();
                        let name_w = (avail - 104.0).max(100.0);
                        // 第一行：名称与操作按钮严格分区，不重叠
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(name_w, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let ic = if item.is_package { SvgIcon::PackageIn } else { SvgIcon::Bone };
                                    svg_icons::svg_inline(ui, ic, 14.0, pal.accent_warm);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&item.name)
                                                .strong()
                                                .size(12.5)
                                                .color(pal.text_primary),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if svg_icons::svg_icon_btn(ui, SvgIcon::Trash, 12.5, pal.text_muted, lang.text("移除记录", "Remove")).clicked() {
                                    remove_idx = Some(idx);
                                }
                                if ui.small_button(lang.text("打开", "Open")).clicked() {
                                    open_req = Some((item.path.clone(), item.is_package));
                                }
                            });
                        });
                        // 第二行：完整路径独立换行展示
                        ui.add_space(3.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&item.path)
                                    .size(10.8)
                                    .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(6.0);
            }

            if let Some(idx) = remove_idx {
                app.config.recent_projects.remove(idx);
                app.save_config();
            }
            if let Some((path, is_pkg)) = open_req {
                if is_pkg {
                    app.open_project_package_path(ui.ctx(), Path::new(&path));
                } else {
                    app.open_seric_file_path(ui.ctx(), Path::new(&path));
                }
            }
        });
}

fn show_cases_gallery_card(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: crate::config::i18n::Language,
    pal: theme::LivePalette,
) {
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(340.0);
            ui.horizontal(|ui| {
                ui.strong(
                    RichText::new(lang.text("本地工程与案例库", "Projects & Cases"))
                        .size(14.0)
                        .color(pal.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if svg_icons::svg_icon_btn(ui, SvgIcon::Reload, 13.5, pal.text_primary, lang.text("刷新案例库", "Refresh Cases")).clicked() {
                        app.cases = scan_case_gallery();
                    }
                });
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(6.0);

            let cases = app.cases.clone();
            for case in &cases {
                egui::Frame::new()
                    .fill(pal.bg_panel)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let avail = ui.available_width();
                        let title_w = (avail - 92.0).max(120.0);
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(title_w, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&case.title)
                                                .strong()
                                                .size(12.8)
                                                .color(pal.text_primary),
                                        )
                                        .truncate(),
                                    );
                                    let tag_bg = match case.license.as_str() {
                                        "动态立绘" => Color32::from_rgb(122, 68, 158),
                                        "六星皮肤" | "基建" => Color32::from_rgb(46, 102, 166),
                                        "Boss" => Color32::from_rgb(158, 62, 62),
                                        "召唤物" => Color32::from_rgb(146, 104, 42),
                                        _ => Color32::from_rgb(52, 98, 72),
                                    };
                                    egui::Frame::new()
                                        .fill(tag_bg)
                                        .corner_radius(CornerRadius::same(3))
                                        .inner_margin(Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(&case.license).size(10.0).color(Color32::WHITE));
                                        });
                                },
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(lang.text("打开", "Open")).size(11.5).color(Color32::WHITE),
                                        )
                                        .fill(pal.accent_primary)
                                        .min_size(Vec2::new(62.0, 22.0))
                                        .corner_radius(CornerRadius::same(4)),
                                    )
                                    .clicked()
                                {
                                    match &case.path {
                                        Some(dir) => app.open_project_package_path(ui.ctx(), dir),
                                        None => {
                                            let demo = create_demo_skeleton();
                                            app.replace_skeleton(
                                                ui.ctx(),
                                                demo,
                                                "已打开官方演示：丝线灵偶 · 跃起挥斩".to_string(),
                                            );
                                        }
                                    }
                                    app.document.playing = true;
                                    app.panels.screen = AppScreen::Editor;
                                }
                            });
                        });
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(format!(
                                "{} {}  ·  {} {}  ·  {} {}  ·  {} {}",
                                lang.text("骨骼", "Bones"),
                                case.bones,
                                lang.text("插槽", "Slots"),
                                case.slots,
                                lang.text("动画", "Anims"),
                                case.animations,
                                lang.text("贴图", "Tex"),
                                case.textures
                            ))
                            .size(11.0)
                            .color(pal.accent_warm),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&case.summary)
                                    .size(11.0)
                                    .color(pal.text_muted),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(6.0);
            }
        });
}

fn action_tile(ui: &mut egui::Ui, icon: SvgIcon, label: &str, tint: Color32) -> egui::Response {
    let pal = theme::palette();
    let width = ui.max_rect().width().max(1.0);
    let galley = theme::fitted_text(ui, label, egui::FontId::proportional(pal.font_size), pal.text_primary, width - 43.0, 1);
    let btn_w = (galley.size().x + 44.0).max(132.0).min(width);
    let clipped = galley.elided;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, (34.0 * pal.button_scale).max(galley.size().y + 8.0)), egui::Sense::click());
    let hover_t = if pal.animations {
        ui.ctx().animate_bool_with_time(resp.id.with("tile_h"), resp.hovered(), 0.14)
    } else if resp.hovered() {
        1.0
    } else {
        0.0
    };
    let fill = if hover_t > 0.5 { pal.bg_elevated } else { pal.bg_panel };
    let border = if hover_t > 0.5 {
        if pal.is_light { pal.accent_primary } else { Color32::from_rgba_unmultiplied(245, 248, 255, 130) }
    } else {
        pal.border_subtle
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::splat(15.0),
    );
    svg_icons::paint_svg(ui.painter(), icon_rect, icon, tint);
    ui.painter().with_clip_rect(rect).galley(
        egui::Pos2::new(rect.left() + 33.0, rect.center().y - galley.size().y * 0.5),
        galley,
        pal.text_primary,
    );
    if clipped { resp.on_hover_text(label) } else { resp }
}
