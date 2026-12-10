// 右下属性编辑器外壳：对象身份条与左侧带标签图标导航栏

mod bone_tab;
mod constraint_filter;
mod control_bone_panel;
mod curve_tab;
mod ik_panel;
mod particle_panel;
mod physics_panel;
mod rig_tab;
mod slot_tab;
mod trail_panel;

use crate::app::{EditorMode, PropertyTab, SericApp};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use seric_core::Constraint;

// 渲染属性编辑器主面板
pub fn show_properties(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let ik_count = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Ik(_)))
        .count();
    let phy_count = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Physics(_)))
        .count();

    let scope = constraint_filter::SelectedPartScope::from_app(app);
    let (rel_ik, rel_phy) = scope.count_related_ik_physics(&app.document.skeleton);

    let pal = theme::palette();
    // 顶部对象身份条：清楚标明当前编辑专页与目标对象
    egui::Frame::new()
        .fill(pal.bg_subheader)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let target_name = match app.panels.prop_tab {
                    PropertyTab::Slot => app
                        .selection.selected_slot
                        .and_then(|i| app.document.skeleton.slots.get(i))
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| lang.text("未选图像", "No Image").to_string()),
                    PropertyTab::Ik => {
                        if app.physics.rig_filter_selected_only {
                            format!("{} ({rel_ik}/{ik_count})", scope.display_name)
                        } else {
                            format!("{ik_count} {}", lang.text("项", "items"))
                        }
                    }
                    PropertyTab::Physics => {
                        if app.physics.rig_filter_selected_only {
                            format!("{} ({rel_phy}/{phy_count})", scope.display_name)
                        } else {
                            format!("{phy_count} {}", lang.text("项", "items"))
                        }
                    }
                    _ => {
                        let base = app
                            .document.skeleton
                            .bones
                            .get(app.selection.selected_bone)
                            .map(|b| b.name.as_str())
                            .unwrap_or(lang.text("未选骨骼", "No Bone Selected"));
                        if app.selection.selected_bones.len() > 1 {
                            format!("{base} (+{})", app.selection.selected_bones.len() - 1)
                        } else {
                            base.to_string()
                        }
                    }
                };
                let (tab_icon, tab_label, icon_col) = match app.panels.prop_tab {
                    PropertyTab::Bone => (SvgIcon::Bone, lang.text("骨骼编辑", "Bone"), theme::palette().accent_warm),
                    PropertyTab::Slot => (SvgIcon::ImageAdd, lang.text("图像编辑", "Image"), Color32::from_rgb(122, 214, 152)),
                    PropertyTab::Ik => (SvgIcon::Ik, lang.text("IK 约束", "IK"), Color32::from_rgb(76, 232, 208)),
                    PropertyTab::Physics => (SvgIcon::Physics, lang.text("物理编辑", "Physics"), Color32::from_rgb(112, 186, 255)),
                    PropertyTab::Rig => (SvgIcon::Link, lang.text("约束与换装", "Rig"), theme::palette().accent_warm),
                    PropertyTab::Curve => (SvgIcon::Curve, lang.text("动画与曲线", "Curve"), theme::palette().accent_warm),
                };
                svg_icons::svg_inline(ui, tab_icon, 14.0, icon_col);
                ui.strong(egui::RichText::new(format!("{tab_label} · {target_name}")).size(pal.font_size));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (badge, col) = match app.view.mode {
                        EditorMode::Setup => (lang.text("物体态", "Object"), theme::palette().accent_primary),
                        EditorMode::Animate => (lang.text("动画帧", "Animation Keys"), theme::palette().accent_warm),
                    };
                    egui::Frame::new()
                        .fill(col)
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(5, 1))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(badge).size(10.5).color(theme::text_on_fill(col)));
                        });
                });
            });
        });

    ui.horizontal_top(|ui| {
        // 最左侧竖排 6 枚专页导航栏（带清晰名称与实时约束数量角标，避免功能藏在深处）
        egui::Frame::new()
            .fill(pal.bg_header)
            .stroke(Stroke::new(1.0_f32, pal.border_dark))
            .inner_margin(Margin::symmetric(3, 6))
            .show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let tabs = [
                        (
                            PropertyTab::Bone,
                            SvgIcon::Bone,
                            lang.text("骨骼", "Bone"),
                            lang.text("骨骼基础信息与位移/旋转/缩放关键帧", "Bone Transform"),
                            theme::palette().accent_warm,
                            0usize,
                        ),
                        (
                            PropertyTab::Slot,
                            SvgIcon::ImageAdd,
                            lang.text("图像", "Image"),
                            lang.text("图像贴图、染色、混合模式、序列帧、网格与 FFD 变形", "Image, Texture, Mesh & FFD"),
                            Color32::from_rgb(122, 214, 152),
                            0usize,
                        ),
                        (
                            PropertyTab::Ik,
                            SvgIcon::Ik,
                            "IK",
                            lang.text("IK 反向动力学约束创建、目标骨与关键帧编辑", "IK Constraints Editor"),
                            Color32::from_rgb(76, 232, 208),
                            ik_count,
                        ),
                        (
                            PropertyTab::Physics,
                            SvgIcon::Physics,
                            lang.text("物理", "Phy"),
                            lang.text("物理弹簧约束、物理链、风场预览与关键帧烘焙", "Physics Sim & Constraints"),
                            Color32::from_rgb(112, 186, 255),
                            phy_count,
                        ),
                        (
                            PropertyTab::Rig,
                            SvgIcon::Link,
                            lang.text("约束", "Rig"),
                            lang.text("变换 / 路径 / 滑块约束与皮肤换装", "Transform, Path, Slider & Skins"),
                            theme::palette().accent_warm,
                            0usize,
                        ),
                        (
                            PropertyTab::Curve,
                            SvgIcon::Curve,
                            lang.text("曲线", "Curve"),
                            lang.text("动画参数、事件帧与曲线编辑器入口", "Animation, Events & Curves"),
                            theme::palette().accent_warm,
                            0usize,
                        ),
                    ];
                    let bs = pal.button_scale.clamp(0.85, 1.3);
                    let rail_sz = Vec2::new((44.0 * bs).round(), (40.0 * bs).round());
                    for (tab, icon, short_label, tip, accent, count_badge) in tabs {
                        let active = app.panels.prop_tab == tab;
                        let caption = theme::fitted_text(ui, short_label, egui::FontId::proportional((pal.font_size - 2.2).max(9.5)),
                            Color32::PLACEHOLDER, rail_sz.x - 4.0, usize::MAX);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(rail_sz.x, rail_sz.y.max(22.0 + caption.size().y)), Sense::click());
                        let tab_target = match tab {
                            PropertyTab::Bone => "prop_tab_bone",
                            PropertyTab::Slot => "prop_tab_slot",
                            PropertyTab::Ik => "prop_tab_ik",
                            PropertyTab::Physics => "prop_tab_physics",
                            PropertyTab::Rig => "prop_tab_rig",
                            PropertyTab::Curve => "prop_tab_curve",
                        };
                        app.record_tutorial_target(tab_target, rect);
                        let fill = if active {
                            if pal.mono_white_buttons { pal.active_btn_fill } else { pal.bg_subpanel }
                        } else if resp.hovered() {
                            pal.bg_input_hover
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
                        if active && !pal.mono_white_buttons {
                            let indicator = Rect::from_min_max(
                                Pos2::new(rect.left(), rect.top() + 5.0),
                                Pos2::new(rect.left() + 2.5, rect.bottom() - 5.0),
                            );
                            ui.painter().rect_filled(indicator, CornerRadius::same(1), accent);
                        }
                        let icon_rect = Rect::from_center_size(
                            Pos2::new(rect.center().x + 0.5, rect.top() + rail_sz.y * 0.36),
                            Vec2::splat(15.0 * bs.clamp(0.9, 1.2)),
                        );
                        let active_icon_col = if pal.mono_white_buttons { pal.active_btn_fg } else { accent };
                        let active_txt_col = if pal.mono_white_buttons { pal.active_btn_fg } else { pal.text_primary };
                        svg_icons::paint_svg(
                            ui.painter(),
                            icon_rect,
                            icon,
                            if active { active_icon_col } else { pal.text_muted },
                        );
                        ui.painter().with_clip_rect(rect).galley(
                            egui::pos2(rect.center().x - caption.size().x * 0.5, rect.bottom() - caption.size().y - 2.0), caption,
                            if active { active_txt_col } else { pal.text_muted },
                        );
                        if count_badge > 0 {
                            let b_txt = if count_badge > 99 { "99+".to_string() } else { count_badge.to_string() };
                            let b_rect = Rect::from_min_size(
                                Pos2::new(rect.right() - 15.0, rect.top() + 2.0),
                                Vec2::new(14.0, 12.0),
                            );
                            ui.painter().rect_filled(
                                b_rect,
                                CornerRadius::same(6),
                                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 200),
                            );
                            ui.painter().text(
                                b_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                b_txt,
                                egui::FontId::proportional(8.5),
                                Color32::from_rgb(16, 20, 26),
                            );
                        }
                        if resp.on_hover_text(tip).clicked() {
                            app.panels.prop_tab = tab;
                        }
                    }
                });
            });

        //属性区独立纵向排版，各卡片共享导航栏右侧的可用宽度。
        let size = ui.available_size();
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("props_scroll", app.panels.prop_tab as u8))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin::symmetric(6, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().slider_width = (ui.available_width() * 0.34).clamp(32.0, 105.0);
                            match app.panels.prop_tab {
                                PropertyTab::Bone => {
                                    bone_tab::show_bone_tab(app, ui);
                                    crate::plugins::ui_runtime::show_plugin_mounted_panels(
                                        app,
                                        ui,
                                        seric_plugin_api::PluginUiMount::PropertiesBone,
                                    );
                                }
                                PropertyTab::Slot => {
                                    slot_tab::show_slot_tab(app, ui);
                                    crate::plugins::ui_runtime::show_plugin_mounted_panels(
                                        app,
                                        ui,
                                        seric_plugin_api::PluginUiMount::PropertiesSlot,
                                    );
                                }
                                PropertyTab::Ik => {
                                    rig_tab::show_ik_tab(app, ui);
                                    crate::plugins::ui_runtime::show_plugin_mounted_panels(
                                        app,
                                        ui,
                                        seric_plugin_api::PluginUiMount::PropertiesIk,
                                    );
                                }
                                PropertyTab::Physics => {
                                    rig_tab::show_physics_tab(app, ui);
                                    crate::plugins::ui_runtime::show_plugin_mounted_panels(
                                        app,
                                        ui,
                                        seric_plugin_api::PluginUiMount::PropertiesPhysics,
                                    );
                                }
                                PropertyTab::Rig => rig_tab::show_rig_tab(app, ui),
                                PropertyTab::Curve => curve_tab::show_curve_tab(app, ui),
                            }
                        });
                });
        });
    });
}

// 独立的约束专板（IK / 物理 / 变换·路径·滑块·皮肤），可与属性面板分开排版或合并成页签
pub fn show_constraints_panel(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let ik_count = app
        .document
        .skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Ik(_)))
        .count();
    let phy_count = app
        .document
        .skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Physics(_)))
        .count();
    let rig_count = app
        .document
        .skeleton
        .constraints
        .len()
        .saturating_sub(ik_count + phy_count);

    let sub_id = egui::Id::new("seric_constraints_panel_subtab");
    let mut sub_tab: u8 = ui.ctx().data(|d| d.get_temp(sub_id).unwrap_or(2));

    egui::Frame::new()
        .fill(pal.bg_subheader)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let items = [
                    (0u8, SvgIcon::Ik, format!("IK ({ik_count})"), Color32::from_rgb(76, 232, 208)),
                    (1u8, SvgIcon::Physics, format!("{} ({phy_count})", lang.text("物理", "Physics")), Color32::from_rgb(112, 186, 255)),
                    (2u8, SvgIcon::Link, format!("{} ({rig_count})", lang.text("变换/路径/滑块", "Rig/Path")), pal.accent_warm),
                ];
                for (idx, icon, label, col) in items {
                    let active = sub_tab == idx;
                    if svg_icons::svg_chip_btn(ui, icon, col, &label, active, col, &label).clicked() {
                        sub_tab = idx;
                    }
                }
            });
        });
    ui.ctx().data_mut(|d| d.insert_temp(sub_id, sub_tab));

    egui::ScrollArea::vertical()
        .id_salt(("constraints_panel_scroll", sub_tab))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(6, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().slider_width = (ui.available_width() * 0.34).clamp(32.0, 105.0);
                    match sub_tab {
                        0 => {
                            rig_tab::show_ik_tab(app, ui);
                            crate::plugins::ui_runtime::show_plugin_mounted_panels(
                                app,
                                ui,
                                seric_plugin_api::PluginUiMount::PropertiesIk,
                            );
                        }
                        1 => {
                            rig_tab::show_physics_tab(app, ui);
                            crate::plugins::ui_runtime::show_plugin_mounted_panels(
                                app,
                                ui,
                                seric_plugin_api::PluginUiMount::PropertiesPhysics,
                            );
                        }
                        _ => rig_tab::show_rig_tab(app, ui),
                    }
                });
        });
}
