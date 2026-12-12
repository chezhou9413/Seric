//属性页签、当前对象和独立约束面板。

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
use eframe::egui::{self, Margin};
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

    let pal = theme::palette();
    let icon = show_property_tabs(app, ui, ik_count, phy_count);
    let target_name = match app.panels.prop_tab {
        PropertyTab::Slot => app
            .selection.selected_slot
            .and_then(|i| app.document.skeleton.slots.get(i))
            .map(|s| s.name.clone())
            .unwrap_or_else(|| lang.text("未选图像", "No Image").to_string()),
        PropertyTab::Ik | PropertyTab::Physics => {
            let is_ik = app.panels.prop_tab == PropertyTab::Ik;
            let total = if is_ik { ik_count } else { phy_count };
            if app.physics.rig_filter_selected_only {
                let scope = constraint_filter::SelectedPartScope::from_app(app);
                let (ik, physics) = scope.count_related_ik_physics(&app.document.skeleton);
                let related = if is_ik { ik } else { physics };
                format!("{} ({related}/{total})", scope.display_name)
            } else {
                format!("{total} {}", lang.text("项", "items"))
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

    let mode = match app.view.mode {
        EditorMode::Setup => lang.text("初始姿态", "Setup pose"),
        EditorMode::Animate => lang.text("动画帧", "Animation Keys"),
    };
    egui::Frame::new()
        .inner_margin(Margin::symmetric(9, 1))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                svg_icons::svg_inline(ui, icon, 14.0, pal.text_muted);
                let font = egui::FontId::proportional(pal.font_size - 1.0);
                let mode_text = ui.painter().layout_no_wrap(mode.to_owned(), font, pal.text_muted);
                let width = ui.available_width();
                let show_mode = width > mode_text.size().x + 80.0;
                let name_width = if show_mode { width - mode_text.size().x - 10.0 } else { width };
                let name = theme::fitted_text(ui, &target_name, egui::FontId::proportional(pal.font_size + 0.5),
                    pal.text_primary, name_width, 1);
                let height = name.size().y.max(ui.spacing().interact_size.y);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
                let painter = ui.painter().with_clip_rect(rect);
                painter.galley(rect.left_center() - egui::vec2(0.0, name.size().y * 0.5), name, pal.text_primary);
                if show_mode {
                    let pos = rect.right_center() - egui::vec2(mode_text.size().x, mode_text.size().y * 0.5);
                    painter.galley(pos, mode_text, pal.text_muted);
                }
                resp.on_hover_text(format!("{target_name}\n{mode}"));
            });
        });

    egui::ScrollArea::vertical()
        .id_salt(("props_scroll", app.panels.prop_tab as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(4, 3))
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
}

//页签固定在属性区顶部，正文独立滚动，各页保留自己的滚动位置。
fn show_property_tabs(app: &mut SericApp, ui: &mut egui::Ui, ik_count: usize, phy_count: usize) -> SvgIcon {
    let lang = app.config.language;
    let tabs = [
        (PropertyTab::Bone, SvgIcon::Bone, "prop_tab_bone", lang.text("骨骼", "Bone"),
            lang.text("基础信息与位移、旋转、缩放关键帧", "Bone transforms and keys")),
        (PropertyTab::Slot, SvgIcon::ImageAdd, "prop_tab_slot", lang.text("图像", "Image"),
            lang.text("贴图、染色、混合模式、序列帧、网格与变形", "Textures, tint, blending, sequences, mesh and FFD")),
        (PropertyTab::Ik, SvgIcon::Ik, "prop_tab_ik", "IK",
            lang.text("反向动力学约束、目标骨与关键帧", "IK constraints, targets and keys")),
        (PropertyTab::Physics, SvgIcon::Physics, "prop_tab_physics", lang.text("物理", "Physics"),
            lang.text("物理弹簧、物理链、风场预览与关键帧烘焙", "Springs, chains, wind and baking")),
        (PropertyTab::Rig, SvgIcon::Link, "prop_tab_rig", lang.text("约束", "Rig"),
            lang.text("变换、路径、滑块约束与皮肤换装", "Transform, path, slider and skins")),
        (PropertyTab::Curve, SvgIcon::Curve, "prop_tab_curve", lang.text("曲线", "Curve"),
            lang.text("动画参数、事件帧与曲线编辑器", "Animation, events and curves")),
    ];
    let mut selected_icon = SvgIcon::Bone;
    egui::Frame::new().fill(theme::palette().bg_header).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let width = ui.available_width() / tabs.len() as f32;
            for (tab, icon, target, label, tip) in tabs {
                let active = app.panels.prop_tab == tab;
                let count = match tab {
                    PropertyTab::Ik => ik_count,
                    PropertyTab::Physics => phy_count,
                    _ => 0,
                };
                let counted;
                let caption = if count > 0 {
                    counted = format!("{label} {count}");
                    let font = egui::FontId::proportional((theme::palette().font_size - 0.5).max(10.0));
                    let size = ui.painter().layout_no_wrap(counted.clone(), font, ui.visuals().text_color()).size();
                    if size.x + 6.0 <= width { counted.as_str() } else { label }
                } else {
                    label
                };
                let resp = svg_icons::panel_tab(ui, width, icon, caption, active);
                app.record_tutorial_target(target, resp.rect);
                if resp.clicked() {
                    app.panels.prop_tab = tab;
                }
                if app.panels.prop_tab == tab {
                    selected_icon = icon;
                }
                resp.on_hover_ui(|ui| {
                    if count > 0 {
                        ui.strong(format!("{label} ({count})"));
                    } else {
                        ui.strong(label);
                    }
                    ui.label(tip);
                });
            }
        });
    });
    selected_icon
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

    egui::Frame::new().fill(pal.bg_header).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let items = [
                (0u8, SvgIcon::Ik, format!("IK ({ik_count})")),
                (1u8, SvgIcon::Physics, format!("{} ({phy_count})", lang.text("物理", "Physics"))),
                (2u8, SvgIcon::Link, format!("{} ({rig_count})", lang.text("约束", "Rig/Path"))),
            ];
            let width = ui.available_width() / items.len() as f32;
            for (idx, icon, label) in items {
                let resp = svg_icons::panel_tab(ui, width, icon, &label, sub_tab == idx);
                if resp.on_hover_text(label).clicked() {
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
