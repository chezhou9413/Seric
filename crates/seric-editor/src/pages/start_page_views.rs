// 首页右侧内容视图：多列项目网格、单行紧凑列表、最近打开速览条、最近工程页与模版画廊

use super::start_page::{
    CaseItem, StartPageTab, case_matches_filter, case_tag_color, grid_column_count,
};
use super::templates::{self, ProjectTemplate};
use crate::app::SericApp;
use crate::config::i18n::Language;
use crate::config::settings::RecentProject;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use crate::app::builtin_assets;
use crate::app::templates::build_demo_full;
use std::path::Path;

// 渲染「项目与案例」分区：未筛选时顶部附单行最近速览条，下方按网格或紧凑列表展示
pub(super) fn show_projects_tab(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    let query = app.panels.start_page.search.trim().to_lowercase();
    if query.is_empty() && app.panels.start_page.category.is_empty() && !app.config.recent_projects.is_empty() {
        show_recent_quick_strip(app, ui, lang, pal);
        ui.add_space(12.0);
    }

    let filtered: Vec<(usize, &CaseItem)> = app.cases
        .iter()
        .enumerate()
        .filter(|(_, c)| case_matches_filter(c, &app.panels.start_page.category, &query))
        .collect();

    if filtered.is_empty() {
        show_empty_filter_state(app, ui, lang, pal);
        return;
    }

    let mut open_case_idx: Option<usize> = None;
    if app.panels.start_page.compact_list {
        for (orig_idx, case) in &filtered {
            if case_compact_row(ui, *orig_idx, case, lang, pal) {
                open_case_idx = Some(*orig_idx);
            }
            ui.add_space(4.0);
        }
    } else {
        let cols = grid_column_count(ui.available_width(), 248.0, 4);
        for row in filtered.chunks(cols) {
            ui.columns(cols, |columns| {
                for (ci, (orig_idx, case)) in row.iter().enumerate() {
                    if case_grid_card(&mut columns[ci], *orig_idx, case, lang, pal) {
                        open_case_idx = Some(*orig_idx);
                    }
                }
            });
            ui.add_space(8.0);
        }
    }

    if let Some(idx) = open_case_idx {
        open_case_item(app, ui.ctx(), idx);
    }
}

// 项目页顶部单行「最近打开」速览条（仅占约 1 行高度，不挤占下方项目网格）
fn show_recent_quick_strip(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    let recents = &app.config.recent_projects;
    let max_show = grid_column_count(ui.available_width(), 210.0, 4).min(recents.len());
    let mut open_req: Option<(String, bool)> = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(lang.text("最近打开", "Recently Opened"))
                .size(11.5)
                .strong()
                .color(pal.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if recents.len() > max_show
                && ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{} ({}) ›",
                                lang.text("查看全部", "View all"),
                                recents.len()
                            ))
                            .size(11.0)
                            .color(pal.accent_primary),
                        )
                        .frame(false),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            {
                app.panels.start_page.tab = StartPageTab::Recent;
            }
        });
    });
    ui.add_space(4.0);

    ui.columns(max_show.max(1), |cols| {
        for (i, item) in recents.iter().take(max_show).enumerate() {
            if recent_quick_chip(&mut cols[i], i, item, pal) {
                open_req = Some((item.path.clone(), item.is_package));
            }
        }
    });

    if let Some((path, is_pkg)) = open_req {
        open_recent_path(app, ui.ctx(), &path, is_pkg);
    }
}

fn recent_quick_chip(
    ui: &mut egui::Ui,
    idx: usize,
    item: &RecentProject,
    pal: theme::LivePalette,
) -> bool {
    let hint = short_parent_hint(&item.path);
    let frame = egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let ic = if item.is_package { SvgIcon::PackageIn } else { SvgIcon::Bone };
                svg_icons::svg_inline(ui, ic, 14.0, pal.accent_warm);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(&item.name)
                                .strong()
                                .size(12.0)
                                .color(pal.text_primary),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&hint).size(10.2).color(pal.text_muted),
                        )
                        .truncate(),
                    );
                });
            });
        });

    let resp = ui
        .interact(
            frame.response.rect,
            ui.id().with(("recent_quick_chip", idx)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&item.path);
    if resp.hovered() {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(6),
            Stroke::new(1.2_f32, pal.accent_primary),
            egui::StrokeKind::Inside,
        );
    }
    resp.clicked()
}

// 渲染多列网格模式下的单张紧凑项目卡片（整卡可点）
fn case_grid_card(
    ui: &mut egui::Ui,
    idx: usize,
    case: &CaseItem,
    lang: Language,
    pal: theme::LivePalette,
) -> bool {
    let tag_bg = case_tag_color(&case.license);
    let frame = egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(11, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(78.0);
            let avail = ui.available_width();
            let badge_w = (case.license.chars().count() as f32 * 10.5 + 16.0).clamp(38.0, 82.0);
            let title_w = (avail - badge_w - 6.0).max(80.0);

            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, 20.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&case.title)
                                    .strong()
                                    .size(12.4)
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(tag_bg)
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(5, 1))
                        .show(ui, |ui| {
                            ui.label(RichText::new(&case.license).size(9.8).color(Color32::WHITE));
                        });
                });
            });

            ui.add_space(5.0);
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{} {}  ·  {} {}  ·  {} {}  ·  {} {}",
                        lang.text("骨骼", "B"),
                        case.bones,
                        lang.text("插槽", "S"),
                        case.slots,
                        lang.text("动画", "A"),
                        case.animations,
                        lang.text("贴图", "T"),
                        case.textures
                    ))
                    .size(10.6)
                    .color(pal.accent_warm),
                )
                .truncate(),
            );
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&case.summary)
                        .size(10.6)
                        .color(pal.text_muted),
                )
                .truncate(),
            );
        });

    let tip = match &case.path {
        Some(p) => format!("{}\n{}\n{}", case.title, case.summary, p.display()),
        None => format!("{}\n{}", case.title, case.summary),
    };
    let resp = ui
        .interact(
            frame.response.rect,
            ui.id().with(("case_grid_card", idx)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip);
    if resp.hovered() {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(7),
            Stroke::new(1.3_f32, pal.accent_primary),
            egui::StrokeKind::Inside,
        );
    }
    resp.clicked()
}

// 渲染单行紧凑列表条目（每行约 34px，单屏可浏览约 18 个项目）
fn case_compact_row(
    ui: &mut egui::Ui,
    idx: usize,
    case: &CaseItem,
    lang: Language,
    pal: theme::LivePalette,
) -> bool {
    let tag_bg = case_tag_color(&case.license);
    let frame = egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail = ui.available_width();
            let stats_w = if avail >= 640.0 { 240.0 } else { 140.0 };
            let left_w = (avail - stats_w - 8.0).max(120.0);

            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 20.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let (tag_rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 18.0), egui::Sense::hover());
                        ui.painter().rect_filled(tag_rect, CornerRadius::same(3), tag_bg);
                        ui.painter().text(
                            tag_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            &case.license,
                            egui::FontId::proportional(9.8),
                            Color32::WHITE,
                        );
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&case.title)
                                    .strong()
                                    .size(12.2)
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(lang.text("打开 ›", "Open ›"))
                            .size(11.0)
                            .color(pal.accent_primary),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{}{} · {}{} · {}{} · {}{}",
                            lang.text("骨", "B"),
                            case.bones,
                            lang.text("槽", "S"),
                            case.slots,
                            lang.text("动", "A"),
                            case.animations,
                            lang.text("图", "T"),
                            case.textures
                        ))
                        .size(10.6)
                        .color(pal.text_muted),
                    );
                });
            });
        });

    let resp = ui
        .interact(
            frame.response.rect,
            ui.id().with(("case_compact_row", idx)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&case.summary);
    if resp.hovered() {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(5),
            Stroke::new(1.2_f32, pal.accent_primary),
            egui::StrokeKind::Inside,
        );
    }
    resp.clicked()
}

// 渲染「最近工程」独立分区（支持多列网格与单行紧凑列表、搜索过滤与移除记录）
pub(super) fn show_recent_tab(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    let recents = &app.config.recent_projects;
    if recents.is_empty() {
        ui.add_space(28.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(lang.text(
                    "暂无最近打开的工程，可以从左侧创建新工程，或前往「项目与案例」直接打开。",
                    "No recent projects yet. Create a new project or browse Projects & Cases.",
                ))
                .color(pal.text_muted),
            );
            ui.add_space(10.0);
            if ui.button(lang.text("浏览项目与案例", "Browse Projects")).clicked() {
                app.panels.start_page.tab = StartPageTab::Projects;
            }
        });
        return;
    }

    let query = app.panels.start_page.search.trim().to_lowercase();
    let filtered: Vec<(usize, &RecentProject)> = recents
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            query.is_empty()
                || r.name.to_lowercase().contains(&query)
                || r.path.to_lowercase().contains(&query)
        })
        .collect();

    if filtered.is_empty() {
        show_empty_filter_state(app, ui, lang, pal);
        return;
    }

    let mut open_req: Option<(String, bool)> = None;
    let mut remove_idx: Option<usize> = None;

    if app.panels.start_page.compact_list {
        for (orig_idx, item) in &filtered {
            let (open, remove) = recent_item_card(ui, *orig_idx, item, true, lang, pal);
            if open {
                open_req = Some((item.path.clone(), item.is_package));
            }
            if remove {
                remove_idx = Some(*orig_idx);
            }
            ui.add_space(4.0);
        }
    } else {
        let cols = grid_column_count(ui.available_width(), 280.0, 3);
        for row in filtered.chunks(cols) {
            ui.columns(cols, |columns| {
                for (ci, (orig_idx, item)) in row.iter().enumerate() {
                    let (open, remove) =
                        recent_item_card(&mut columns[ci], *orig_idx, item, false, lang, pal);
                    if open {
                        open_req = Some((item.path.clone(), item.is_package));
                    }
                    if remove {
                        remove_idx = Some(*orig_idx);
                    }
                }
            });
            ui.add_space(8.0);
        }
    }

    if let Some(idx) = remove_idx {
        app.config.recent_projects.remove(idx);
        app.save_config();
    }
    if let Some((path, is_pkg)) = open_req {
        open_recent_path(app, ui.ctx(), &path, is_pkg);
    }
}

fn recent_item_card(
    ui: &mut egui::Ui,
    idx: usize,
    item: &RecentProject,
    compact: bool,
    lang: Language,
    pal: theme::LivePalette,
) -> (bool, bool) {
    let mut open = false;
    let mut remove = false;
    let mut hovered_body = false;
    let frame = egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, if compact { 6 } else { 9 }))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail = ui.available_width();
            let main_w = (avail - 32.0).max(100.0);

            ui.horizontal(|ui| {
                let body = ui.allocate_ui_with_layout(
                    Vec2::new(main_w, if compact { 20.0 } else { 38.0 }),
                    if compact {
                        egui::Layout::left_to_right(egui::Align::Center)
                    } else {
                        egui::Layout::top_down(egui::Align::Min)
                    },
                    |ui| {
                        let ic = if item.is_package { SvgIcon::PackageIn } else { SvgIcon::Bone };
                        if compact {
                            svg_icons::svg_inline(ui, ic, 13.5, pal.accent_warm);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.name)
                                        .strong()
                                        .size(12.2)
                                        .color(pal.text_primary),
                                )
                                .truncate(),
                            );
                            ui.add_space(8.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.path)
                                        .size(10.5)
                                        .color(pal.text_muted),
                                )
                                .truncate(),
                            );
                        } else {
                            ui.horizontal(|ui| {
                                svg_icons::svg_inline(ui, ic, 14.0, pal.accent_warm);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&item.name)
                                            .strong()
                                            .size(12.4)
                                            .color(pal.text_primary),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.add_space(3.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.path)
                                        .size(10.5)
                                        .color(pal.text_muted),
                                )
                                .truncate(),
                            );
                        }
                    },
                );
                let body_resp = ui
                    .interact(
                        body.response.rect,
                        ui.id().with(("recent_open", idx)),
                        egui::Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(&item.path);
                if body_resp.hovered() {
                    hovered_body = true;
                }
                if body_resp.clicked() {
                    open = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if svg_icons::svg_icon_btn(
                        ui,
                        SvgIcon::Trash,
                        12.5,
                        pal.text_muted,
                        lang.text("移除最近记录", "Remove from recent"),
                    )
                    .clicked()
                    {
                        remove = true;
                    }
                });
            });
        });

    if hovered_body || frame.response.hovered() {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(6),
            Stroke::new(1.1_f32, pal.accent_primary),
            egui::StrokeKind::Inside,
        );
    }
    (open, remove)
}

// 渲染「内置模版」分区（响应式多列卡片画廊）
pub(super) fn show_templates_tab(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    let query = app.panels.start_page.search.trim().to_lowercase();
    let list: Vec<&ProjectTemplate> = templates::STARTER_TEMPLATES
        .iter()
        .filter(|t| {
            query.is_empty()
                || t.title_zh.to_lowercase().contains(&query)
                || t.title_en.to_lowercase().contains(&query)
                || t.desc_zh.to_lowercase().contains(&query)
                || t.desc_en.to_lowercase().contains(&query)
                || t.tag_zh.to_lowercase().contains(&query)
                || t.tag_en.to_lowercase().contains(&query)
        })
        .collect();

    if list.is_empty() {
        show_empty_filter_state(app, ui, lang, pal);
        return;
    }

    let mut open_preset = None;
    let cols = grid_column_count(ui.available_width(), 240.0, 3);
    for row in list.chunks(cols) {
        ui.columns(cols, |columns| {
            for (ci, tpl) in row.iter().enumerate() {
                if template_card(&mut columns[ci], tpl, lang, pal) {
                    open_preset = Some(tpl.preset);
                }
            }
        });
        ui.add_space(10.0);
    }

    if let Some(preset) = open_preset {
        app.open_template_project(ui.ctx(), preset);
    }
}

fn template_card(
    ui: &mut egui::Ui,
    tpl: &ProjectTemplate,
    lang: Language,
    pal: theme::LivePalette,
) -> bool {
    let accent = Color32::from_rgb(tpl.accent_rgb[0], tpl.accent_rgb[1], tpl.accent_rgb[2]);
    let mut clicked = false;
    let frame_resp = egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(12, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(132.0);
            ui.horizontal(|ui| {
                let thumb_sz = Vec2::splat(40.0);
                let (ir, _) = ui.allocate_exact_size(thumb_sz, egui::Sense::hover());
                ui.painter().rect_filled(
                    ir,
                    CornerRadius::same(7),
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26),
                );
                if let Some(tex) = builtin_assets::preview_texture_handle(ui.ctx(), tpl.preview) {
                    let sz = tex.size_vec2();
                    let inner = ir.shrink(3.0);
                    let sc = (inner.width() / sz.x.max(1.0)).min(inner.height() / sz.y.max(1.0));
                    let draw_r = egui::Rect::from_center_size(inner.center(), sz * sc);
                    ui.painter().image(
                        tex.id(),
                        draw_r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    svg_icons::paint_svg(ui.painter(), ir.shrink(9.0), tpl.icon, accent);
                }
                ui.painter().rect_stroke(
                    ir,
                    CornerRadius::same(7),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 72)),
                    egui::StrokeKind::Inside,
                );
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
                        .size(12.8)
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
            ui.add_space(10.0);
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
                .on_hover_cursor(egui::CursorIcon::PointingHand)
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

fn show_empty_filter_state(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    ui.add_space(32.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(lang.text("没有匹配当前搜索或分类条件的项目", "No matching projects found"))
                .size(13.0)
                .color(pal.text_muted),
        );
        ui.add_space(8.0);
        if ui
            .button(lang.text("重置搜索与筛选", "Reset Search & Filters"))
            .clicked()
        {
            app.panels.start_page.search.clear();
            app.panels.start_page.category.clear();
        }
    });
}

//只取用户点选的工程路径，列表绘制直接借用目录条目。
fn open_case_item(app: &mut SericApp, ctx: &egui::Context, idx: usize) {
    let opened = match app.cases[idx].path.clone().as_deref() {
        Some(p) if p.is_file() => app.open_seric_file_path(ctx, p),
        Some(dir) => app.open_project_package_path(ctx, dir),
        None => {
            let demo = build_demo_full();
            app.replace_skeleton(
                ctx,
                demo,
                "已打开官方演示：丝线灵偶 · 跃起挥斩".to_string(),
            )
        }
    };
    if opened { app.document.playing = true; }
}

fn open_recent_path(app: &mut SericApp, ctx: &egui::Context, path: &str, is_pkg: bool) {
    if is_pkg {
        app.open_project_package_path(ctx, Path::new(path));
    } else {
        app.open_seric_file_path(ctx, Path::new(path));
    }
}

fn short_parent_hint(path: &str) -> String {
    let p = Path::new(path);
    match p.parent().and_then(|d| d.file_name()).and_then(|s| s.to_str()) {
        Some(dir) if !dir.is_empty() => dir.to_string(),
        _ => path.to_string(),
    }
}
