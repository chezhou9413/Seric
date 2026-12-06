// 首次启动迎新弹窗与板块化教程中心（严格分层防遮挡、自适应居中、防重叠卡片布局）

use crate::config::i18n::localized;
use super::engine::{CatalogChapter, TutorialSource, start_chapter};
use crate::app::SericApp;
use crate::ui::svg_icons::{SvgIcon, paint_svg, svg_chip_btn, svg_inline};
use crate::ui::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Margin, Order, Pos2, RichText, Sense, Stroke, StrokeKind, Vec2};
use seric_plugin_api::{SandboxPreset, TutorialDifficulty};

// 绘制柔和模态遮罩层，阻挡底层误点且绝不盖住上层弹窗
fn show_modal_scrim(ctx: &egui::Context, id: &str, is_light: bool) {
    let screen = ctx.screen_rect();
    let scrim = if is_light {
        Color32::from_rgba_unmultiplied(24, 28, 38, 64)
    } else {
        Color32::from_rgba_unmultiplied(10, 12, 18, 108)
    };
    egui::Area::new(Id::new(id))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, scrim);
        });
}

// 首次进入编辑器时的友好迎新弹窗（严格位于遮罩之上、完全居中、高度自适应不裁切）
pub fn show_onboarding_modal(app: &mut SericApp, ctx: &egui::Context) {
    if !app.tutorial.show_onboarding_modal {
        return;
    }
    let pal = theme::palette();
    show_modal_scrim(ctx, "seric_onboarding_scrim", pal.is_light);
    let modal = egui::LayerId::new(Order::Tooltip, Id::new("seric_onboarding_modal"));
    ctx.memory_mut(|memory| memory.set_modal_layer(modal));
    let available = (ctx.screen_rect().size() - Vec2::splat(40.0)).max(Vec2::splat(1.0));

    let mut action_start_first = false;
    let mut action_open_hub = false;
    let mut action_skip = false;

    egui::Window::new(localized("欢迎使用丝线"))
        .id(Id::new("seric_onboarding_modal"))
        .order(Order::Tooltip)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_size(Vec2::new(442.0_f32.min(available.x), available.y))
        .max_size(available)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_subpanel)
                .stroke(Stroke::new(1.2_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(24, 22))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 28,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_light { 50 } else { 150 }),
                }),
        )
        .show(ctx, |ui| {
            ui.set_width(442.0_f32.min(ui.available_width()));
            egui::ScrollArea::vertical().max_height((available.y - 12.0).max(1.0)).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                ui.painter().rect_filled(
                    badge_rect,
                    CornerRadius::same(10),
                    Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), 32),
                );
                paint_svg(ui.painter(), badge_rect.shrink(9.0), SvgIcon::Animate, pal.accent_warm);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(localized("欢迎来到丝线 · 2D 骨骼动画工作室"))
                            .strong()
                            .size(17.5)
                            .color(pal.text_primary),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(localized("初次见面，要不要花几分钟在练习沙箱里逛一圈？"))
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                });
            });

            ui.add_space(14.0);
            egui::Frame::new()
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let items = [
                        (SvgIcon::Setup, pal.accent_primary, localized("独立练习沙箱：随便拆骨、改网格都没关系，退出后自动恢复你原来的工程。")),
                        (SvgIcon::Keyboard, pal.accent_warm, localized("边操作边熟悉快捷键：从镜头移动、打关键帧到网格权重、IK 与物理，循序渐进。")),
                        (SvgIcon::Plugin, Color32::from_rgb(112, 206, 168), localized("课程完全可配置：可以在 tutorials 目录自己写 JSON 教程，也支持插件扩展。")),
                    ];
                    for (idx, (ic, col, txt)) in items.iter().enumerate() {
                        if idx > 0 {
                            ui.add_space(8.0);
                        }
                        ui.horizontal(|ui| {
                            svg_inline(ui, *ic, 14.0, *col);
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(RichText::new(*txt).size(12.0).color(pal.text_primary))
                                    .wrap(),
                            );
                        });
                    }
                });

            ui.add_space(16.0);
            let start_fg = if pal.is_light { Color32::WHITE } else { Color32::from_rgb(20, 22, 28) };
            let start_btn = egui::Button::new(
                RichText::new(localized("从第 1 课开始练习"))
                    .strong()
                    .size(13.5)
                    .color(start_fg),
            )
            .fill(pal.accent_warm)
            .corner_radius(CornerRadius::same(7));
            if ui.add_sized([ui.available_width(), 34.0], start_btn).clicked() {
                action_start_first = true;
            }

            ui.add_space(8.0);
            let half = ((ui.available_width() - 8.0) * 0.5).max(120.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let hub_btn = egui::Button::new(RichText::new(localized("先挑想学的章节")).size(12.5))
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .corner_radius(CornerRadius::same(7));
                if ui.add_sized([half, 30.0], hub_btn).clicked() {
                    action_open_hub = true;
                }
                let skip_btn = egui::Button::new(
                    RichText::new(localized("跳过，直接进入画布")).size(12.5).color(pal.text_muted),
                )
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(7));
                if ui.add_sized([half, 30.0], skip_btn).clicked() {
                    action_skip = true;
                }
            });

            ui.add_space(10.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(localized("之后随时可以从首页或顶栏右上角的问号按钮再次打开教程。"))
                        .size(11.0)
                        .color(pal.text_muted),
                );
            });
            });
        });

    if action_start_first {
        if let Some(first_id) = app.tutorial.catalog.first().map(|c| c.chapter.id.clone()) {
            start_chapter(app, ctx, &first_id);
        } else {
            app.tutorial.show_onboarding_modal = false;
            app.tutorial.show_hub = true;
        }
    } else if action_open_hub {
        app.config.onboarding_seen = true;
        app.save_config();
        app.tutorial.show_onboarding_modal = false;
        app.tutorial.show_hub = true;
    } else if action_skip {
        app.config.onboarding_seen = true;
        app.save_config();
        app.tutorial.show_onboarding_modal = false;
    }
}

// 板块化互动教程中心窗口（居中定位、位于遮罩之上、卡片宽松防重叠）
pub fn show_tutorial_hub_window(app: &mut SericApp, ctx: &egui::Context) {
    if !app.tutorial.show_hub {
        return;
    }
    let pal = theme::palette();
    let screen = ctx.screen_rect();
    show_modal_scrim(ctx, "seric_tutorial_hub_scrim", pal.is_light);

    let modal = egui::LayerId::new(Order::Tooltip, Id::new("seric_tutorial_hub"));
    ctx.memory_mut(|memory| memory.set_modal_layer(modal));
    let available = (screen.size() - Vec2::splat(48.0)).max(Vec2::splat(1.0));
    let win_w = 880.0_f32.min(available.x);
    let win_h = 600.0_f32.min(available.y);
    let win_pos = Pos2::new(
        screen.center().x - win_w * 0.5,
        (screen.center().y - win_h * 0.5).max(screen.top() + 34.0),
    );

    let mut open = app.tutorial.show_hub;
    let mut start_id: Option<String> = None;
    let mut want_reload = false;
    let mut want_open_dir = false;
    let mut want_export = false;

    egui::Window::new(localized("丝线教程中心"))
        .id(Id::new("seric_tutorial_hub"))
        .order(Order::Tooltip)
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_pos(win_pos)
        .default_size(Vec2::new(win_w, win_h))
        .min_size(Vec2::new(620.0, 440.0).min(available))
        .max_size(available)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(pal.bg_subpanel)
                .stroke(Stroke::new(1.2_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(16, 12)),
        )
        .show(ctx, |ui| {
            let total = app.tutorial.catalog.len();
            let done_cnt = app
                .tutorial
                .catalog
                .iter()
                .filter(|c| app.config.completed_tutorials.contains(&c.chapter.id))
                .count();

            // 顶部总览与目录管理按钮
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                svg_inline(ui, SvgIcon::Help, 16.0, pal.accent_warm);
                ui.label(
                    RichText::new(localized("按板块自选章节，在沙箱里边试边学，退出即还原原工程"))
                        .strong()
                        .size(13.5)
                        .color(pal.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if svg_chip_btn(
                        ui,
                        SvgIcon::FolderOpen,
                        pal.accent_primary,
                        localized("打开教程目录"),
                        false,
                        pal.accent_primary,
                        localized("在文件管理器中打开 tutorials 目录"),
                    )
                    .clicked()
                    {
                        want_open_dir = true;
                    }
                    if svg_chip_btn(
                        ui,
                        SvgIcon::Sync,
                        Color32::from_rgb(112, 206, 168),
                        localized("刷新课程列表"),
                        false,
                        pal.accent_primary,
                        localized("重新读取 tutorials 目录与插件自带课程"),
                    )
                    .clicked()
                    {
                        want_reload = true;
                    }
                });
            });

            // 进度条
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
                let ratio = if total == 0 { 0.0 } else { done_cnt as f32 / total as f32 };
                let bar = egui::ProgressBar::new(ratio)
                    .desired_height(15.0)
                    .desired_width(220.0)
                    .fill(if done_cnt == total && total > 0 {
                        Color32::from_rgb(84, 198, 142)
                    } else {
                        pal.accent_warm
                    })
                    .text(format!("{} {done_cnt} / {total}", localized("已完成")));
                ui.add(bar);
                let note = if done_cnt == total && total > 0 {
                    localized("全部章节都走过一遍了，随时可以重温或试试自制课程。")
                } else {
                    localized("不限顺序，想先学哪一章直接点进去就行。")
                };
                ui.label(RichText::new(note).size(11.5).color(pal.text_muted));
            });

            // 板块筛选条
            ui.add_space(8.0);
            let mut categories: Vec<String> = Vec::new();
            for item in &app.tutorial.catalog {
                if !categories.contains(&item.chapter.category) {
                    categories.push(item.chapter.category.clone());
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                let all_active = app.tutorial.filter_category.is_none();
                if ui
                    .selectable_label(all_active, format!("{} ({total})", localized("全部板块")))
                    .clicked()
                {
                    app.tutorial.filter_category = None;
                }
                for cat in &categories {
                    let active = app.tutorial.filter_category.as_deref() == Some(cat.as_str());
                    if ui.selectable_label(active, localized(cat)).clicked() {
                        app.tutorial.filter_category = Some(cat.clone());
                    }
                }
            });

            if !app.tutorial.load_errors.is_empty() {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(180, 52, 58, 32))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(220, 90, 96)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        for err in &app.tutorial.load_errors {
                            ui.label(RichText::new(err).size(11.5).color(Color32::from_rgb(235, 118, 124)));
                        }
                    });
            }

            ui.add_space(6.0);
            ui.separator();

            // 章节卡片滚动区
            let footer_reserve = 58.0;
            let scroll_h = (ui.available_height() - footer_reserve).max(36.0);
            egui::ScrollArea::vertical()
                .id_salt("seric_tutorial_hub_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    let filtered_cats: Vec<String> = match &app.tutorial.filter_category {
                        Some(c) => vec![c.clone()],
                        None => categories,
                    };
                    for cat in filtered_cats {
                        let items: Vec<&CatalogChapter> = app
                            .tutorial
                            .catalog
                            .iter()
                            .filter(|entry| entry.chapter.category == cat)
                            .collect();
                        if items.is_empty() {
                            continue;
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(localized(&cat))
                                .strong()
                                .size(13.5)
                                .color(pal.accent_warm),
                        );
                        ui.add_space(6.0);

                        let cols_cnt = if ui.available_width() >= 700.0 { 2 } else { 1 };
                        for row in items.chunks(cols_cnt) {
                            if cols_cnt == 1 {
                                let entry = row[0];
                                let completed = app.config.completed_tutorials.contains(&entry.chapter.id);
                                let is_active = app.tutorial.active.as_ref().is_some_and(|a| a.chapter.id == entry.chapter.id);
                                if draw_chapter_card(ui, entry, completed, is_active, &app.config.keymap) {
                                    start_id = Some(entry.chapter.id.clone());
                                }
                            } else {
                                ui.columns(2, |cols| {
                                    for (ci, entry) in row.iter().enumerate() {
                                        let completed = app.config.completed_tutorials.contains(&entry.chapter.id);
                                        let is_active = app.tutorial.active.as_ref().is_some_and(|a| a.chapter.id == entry.chapter.id);
                                        if draw_chapter_card(&mut cols[ci], entry, completed, is_active, &app.config.keymap) {
                                            start_id = Some(entry.chapter.id.clone());
                                        }
                                    }
                                });
                            }
                            ui.add_space(8.0);
                        }
                    }
                });

            ui.separator();
            ui.add_space(4.0);
            // 底部自定义课程工具栏（自动换行，绝不挤压重合）
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                svg_inline(ui, SvgIcon::Tools, 14.0, pal.text_muted);
                ui.label(RichText::new(localized("自制教程 JSON:")).size(12.0).color(pal.text_muted));
                ui.add_sized(
                    [165.0, 22.0],
                    egui::TextEdit::singleline(&mut app.tutorial.new_pack_id)
                        .hint_text("my_custom_course"),
                );
                if ui.button(localized("生成模板到 tutorials/")).clicked() {
                    want_export = true;
                }
                ui.label(
                    RichText::new(localized("（插件也可在 manifest.tutorials 中追加章节）"))
                        .size(11.0)
                        .color(pal.text_muted),
                );
            });
        });

    app.tutorial.show_hub = open;

    if want_reload {
        app.tutorial.reload_catalog(&app.plugin_host.plugins);
        app.status_message = format!("{} ({})", localized("课程列表已刷新"), app.tutorial.catalog.len());
    }
    if want_open_dir {
        let dir = app.tutorial.tutorials_dir.clone();
        if let Err(err) = std::fs::create_dir_all(&dir)
            .and_then(|()| crate::platform::open_folder(&dir))
        {
            app.status_message = format!("{} · {} · {err}", localized("无法打开课程目录"), dir.display());
        }
    }
    if want_export {
        let stem = app.tutorial.new_pack_id.clone();
        match app.tutorial.export_template(&stem) {
            Ok(path) => {
                app.tutorial.reload_catalog(&app.plugin_host.plugins);
                app.status_message = format!("{} · {}", localized("教程模板已载入"), path.display());
            }
            Err(err) => {
                app.status_message = err;
            }
        }
    }
    if let Some(id) = start_id {
        start_chapter(app, ctx, &id);
    }
}

fn draw_chapter_card(
    ui: &mut egui::Ui,
    entry: &CatalogChapter,
    completed: bool,
    is_active: bool,
    keymap: &crate::config::keymap::KeymapConfig,
) -> bool {
    let pal = theme::palette();
    let ch = &entry.chapter;
    let (diff_txt, diff_col) = match ch.difficulty {
        TutorialDifficulty::Beginner => (localized("入门"), Color32::from_rgb(76, 188, 138)),
        TutorialDifficulty::Intermediate => (localized("进阶"), Color32::from_rgb(226, 158, 56)),
        TutorialDifficulty::Advanced => (localized("高级"), Color32::from_rgb(222, 102, 132)),
    };
    let icon = ch
        .icon
        .as_deref()
        .and_then(SvgIcon::from_name)
        .unwrap_or(SvgIcon::Help);
    let src_tag = match &entry.source {
        TutorialSource::Builtin => localized("官方").to_string(),
        TutorialSource::External(_) => localized("自定义 JSON").to_string(),
        TutorialSource::Plugin(name) => format!("{} · {name}", localized("插件")),
    };
    let sandbox_tag = match ch.sandbox {
        SandboxPreset::None => localized("当前工程"),
        SandboxPreset::Blank => localized("空白沙箱"),
        SandboxPreset::HumanoidIk => localized("IK 沙箱"),
        SandboxPreset::RibbonRigging => localized("丝带绑定练习"),
        SandboxPreset::IkRigging => localized("双骨 IK 绑定练习"),
        SandboxPreset::SkinningPractice => localized("手工蒙皮练习"),
        SandboxPreset::PhysicsPortrait => localized("物理沙箱"),
        SandboxPreset::MeshPractice => localized("网格沙箱"),
        SandboxPreset::ProStudio => localized("进阶工坊"),
        SandboxPreset::DemoFull => localized("演示沙箱"),
    };

    let border = if is_active {
        Stroke::new(1.5_f32, pal.accent_warm)
    } else if completed {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(76, 188, 138, 130))
    } else {
        Stroke::new(1.0_f32, pal.border_subtle)
    };

    let mut clicked = false;
    egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(border)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // 标题行（自动换行，防溢出）
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                ui.painter().rect_filled(
                    ir,
                    CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(diff_col.r(), diff_col.g(), diff_col.b(), 28),
                );
                paint_svg(ui.painter(), ir.shrink(5.0), icon, diff_col);
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(localized(&ch.title))
                            .strong()
                            .size(13.0)
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
            });

            // 标签行（自动换行，防截断）
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                pill_tag(ui, diff_txt, diff_col);
                pill_tag(ui, &format!("{} {}", ch.steps.len(), localized("步")), pal.text_muted);
                pill_tag(ui, sandbox_tag, pal.accent_primary);
                pill_tag(ui, &src_tag, Color32::from_rgb(156, 136, 218));
                if completed {
                    pill_tag(ui, localized("已完成"), Color32::from_rgb(76, 188, 138));
                }
            });

            // 简介正文
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(RichText::new(super::text::lesson_text(keymap, &ch.summary).as_ref()).size(11.5).color(pal.text_muted)).wrap(),
            );

            // 底部元信息与进入按钮（分清左右空间防重叠）
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.label(
                    RichText::new(format!("{} · {}", localized(&entry.pack_name), entry.author))
                        .size(10.5)
                        .color(pal.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_txt = if is_active {
                        localized("重新练习")
                    } else if completed {
                        localized("再练一遍")
                    } else {
                        localized("开始练习")
                    };
                    let btn_fill = if completed { pal.bg_elevated } else { pal.accent_primary };
                    let txt_col = if completed { pal.text_primary } else { Color32::WHITE };
                    let btn = egui::Button::new(RichText::new(btn_txt).size(11.5).color(txt_col))
                        .fill(btn_fill)
                        .min_size(Vec2::new(76.0, 24.0))
                        .corner_radius(CornerRadius::same(5));
                    if ui.add(btn).clicked() {
                        clicked = true;
                    }
                });
            });
        });
    clicked
}

fn pill_tag(ui: &mut egui::Ui, text: &str, col: Color32) {
    let font = egui::FontId::proportional(10.0);
    let g = ui.painter().layout_no_wrap(text.to_string(), font, col);
    let sz = Vec2::new(g.size().x + 10.0, g.size().y + 4.0);
    let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 24),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 88)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.min + Vec2::new(5.0, 2.0), g, col);
}
