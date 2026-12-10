// 集中式工程体检、问题定位与一键修复窗口

use crate::app::{PropertyTab, SericApp};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use seric_core::{DiagnosticSeverity, DiagnosticTarget};

// 渲染工程诊断与一键修复窗口内容
pub fn show_diagnostics_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    let total = app.cached_diagnostics.len();
    let err_cnt = app
        .cached_diagnostics
        .iter()
        .filter(|i| i.severity == DiagnosticSeverity::Error)
        .count();
    let warn_cnt = app
        .cached_diagnostics
        .iter()
        .filter(|i| i.severity == DiagnosticSeverity::Warning)
        .count();
    let info_cnt = total.saturating_sub(err_cnt + warn_cnt);
    let fixable_cnt = app
        .cached_diagnostics
        .iter()
        .filter(|i| i.fix.is_some())
        .count();

    // 顶部概览与操作条
    egui::TopBottomPanel::top("seric_diag_header")
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_subheader)
                .stroke(Stroke::new(1.0_f32, pal.border_dark))
                .inner_margin(Margin::symmetric(12, 8)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                draw_stat_pill(
                    ui,
                    &format!("{} {err_cnt}", lang.text("严重错误", "Errors")),
                    if err_cnt > 0 { theme::AUTO_KEY_RED } else { pal.text_muted },
                );
                draw_stat_pill(
                    ui,
                    &format!("{} {warn_cnt}", lang.text("警告", "Warnings")),
                    if warn_cnt > 0 { pal.accent_warm } else { pal.text_muted },
                );
                draw_stat_pill(
                    ui,
                    &format!("{} {info_cnt}", lang.text("建议", "Info")),
                    if info_cnt > 0 { pal.accent_primary } else { pal.text_muted },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if fixable_cnt > 0 {
                        let fix_resp = ui.add(
                            egui::Button::new(
                                egui::RichText::new(format!(
                                    "{} ({fixable_cnt})",
                                    lang.text("一键修复全部", "Fix All")
                                ))
                                .color(pal.active_btn_fg)
                                .strong(),
                            )
                            .fill(pal.active_btn_fill)
                            .corner_radius(CornerRadius::same(5)),
                        );
                        app.record_tutorial_target("btn_diag_fix_all", fix_resp.rect);
                        if fix_resp.clicked() {
                            app.repair_all_diagnostics();
                        }
                    }
                    if svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::Reload,
                        pal.accent_primary,
                        lang.text("重新体检", "Re-Scan"),
                        false,
                        pal.accent_primary,
                        lang.text("重新扫描骨骼、插槽、贴图、链接网格、皮肤与动画轨道", "Re-run project diagnostics"),
                    )
                    .clicked()
                    {
                        app.refresh_diagnostics();
                    }
                });
            });
        });

    let mut jump_target: Option<DiagnosticTarget> = None;
    let mut fix_index: Option<usize> = None;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(pal.bg_panel).inner_margin(Margin::same(12)))
        .show_inside(ui, |ui| {
            if app.cached_diagnostics.is_empty() {
                ui.add_space(36.0);
                ui.vertical_centered(|ui| {
                    svg_icons::svg_inline(ui, SvgIcon::Check, 36.0, pal.accent_primary);
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(lang.text(
                            "工程体检全部通过，未发现结构、贴图或权重异常！",
                            "All checks passed. No structural, texture, or rigging issues found.",
                        ))
                        .size(14.5)
                        .strong()
                        .color(pal.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(lang.text(
                            "检查项涵盖：重名骨骼/插槽、缺失贴图路径、无效链接网格、蒙皮权重归一化、反向裁剪闭合度、约束与动画轨道索引。",
                            "Covers duplicate names, missing textures, broken linked meshes, weight normalization, clipping polygons, and track indices.",
                        ))
                        .size(11.5)
                        .color(pal.text_muted),
                    );
                });
                return;
            }

            egui::ScrollArea::vertical()
                .id_salt("diag_issues_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (idx, issue) in app.cached_diagnostics.iter().enumerate() {
                        let (sev_label, sev_col) = match issue.severity {
                            DiagnosticSeverity::Error => (lang.text("错误", "ERR"), theme::AUTO_KEY_RED),
                            DiagnosticSeverity::Warning => (lang.text("警告", "WARN"), pal.accent_warm),
                            DiagnosticSeverity::Info => (lang.text("提示", "INFO"), pal.accent_primary),
                        };
                        egui::Frame::new()
                            .fill(pal.bg_subpanel)
                            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let row_w = ui.available_width();
                                let badge_w = 46.0;
                                let btn_h = (22.0 * pal.button_scale).clamp(20.0, 26.0);
                                let actions_w = 114.0;
                                let title_w = (row_w - badge_w - actions_w - 18.0).max(120.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(badge_w, 20.0), egui::Sense::hover());
                                    ui.painter().rect_filled(
                                        badge_rect,
                                        CornerRadius::same(4),
                                        Color32::from_rgba_unmultiplied(sev_col.r(), sev_col.g(), sev_col.b(), 34),
                                    );
                                    ui.painter().rect_stroke(
                                        badge_rect,
                                        CornerRadius::same(4),
                                        Stroke::new(1.0_f32, sev_col),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        badge_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        sev_label,
                                        egui::FontId::proportional(10.5),
                                        sev_col,
                                    );

                                    ui.allocate_ui_with_layout(
                                        Vec2::new(title_w, btn_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(&issue.title)
                                                        .size(12.5)
                                                        .strong()
                                                        .color(pal.text_primary),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&issue.title);
                                        },
                                    );

                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if issue.fix.is_some()
                                            && ui
                                                .add_sized(
                                                    [52.0, btn_h],
                                                    egui::Button::new(
                                                        egui::RichText::new(lang.text("修复", "Fix"))
                                                            .size(11.0)
                                                            .color(pal.active_btn_fg),
                                                    )
                                                    .fill(pal.active_btn_fill)
                                                    .corner_radius(CornerRadius::same(4)),
                                                )
                                                .clicked()
                                        {
                                            fix_index = Some(idx);
                                        }
                                        if !matches!(issue.target, DiagnosticTarget::Skeleton)
                                            && theme::tidy_button(ui, lang.text("定位", "Locate"), 52.0).clicked()
                                        {
                                            jump_target = Some(issue.target);
                                        }
                                    });
                                });
                                ui.add_space(3.0);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&issue.detail)
                                            .size(11.5)
                                            .color(pal.text_muted),
                                    )
                                    .wrap(),
                                );
                            });
                        ui.add_space(6.0);
                    }
                });
        });

    if let Some(i) = fix_index {
        app.repair_single_diagnostic(i);
    }
    if let Some(target) = jump_target {
        match target {
            DiagnosticTarget::Bone(bi) => {
                app.select_single_bone(bi);
                app.open_property_tab(PropertyTab::Bone);
            }
            DiagnosticTarget::Slot(si) => {
                app.select_single_slot(si, true);
                app.open_property_tab(PropertyTab::Slot);
            }
            DiagnosticTarget::Constraint(ci) => {
                if let Some(c) = app.document.skeleton.constraints.get(ci) {
                    match c {
                        seric_core::Constraint::Ik(_) => app.open_property_tab(PropertyTab::Ik),
                        seric_core::Constraint::Physics(_) => app.open_property_tab(PropertyTab::Physics),
                        _ => app.open_property_tab(PropertyTab::Rig),
                    }
                }
            }
            DiagnosticTarget::Animation(ai) => {
                app.switch_animation(ai);
            }
            DiagnosticTarget::Skin(_) => {
                app.open_property_tab(PropertyTab::Rig);
            }
            DiagnosticTarget::Texture(_) | DiagnosticTarget::Skeleton => {}
        }
    }
}

fn draw_stat_pill(ui: &mut egui::Ui, text: &str, col: Color32) {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26))
        .stroke(Stroke::new(1.0_f32, col))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).strong().color(col));
        });
}
