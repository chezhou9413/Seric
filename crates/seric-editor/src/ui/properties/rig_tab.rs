// 属性栏：独立 IK 约束编辑专页、独立物理编辑专页、以及其他约束（Transform/Path/Slider）与皮肤换装管理页

use super::{ik_panel, physics_panel};
use crate::app::{EditorMode, PropertyTab, SericApp};
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets::UndoCapture;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius};
use seric_core::{
    Attachment, BlendMode, Color, Constraint, Curve, DriverSource, IkConstraint, PathAttachment,
    PathConstraint, PhysicsConstraint, PhysicsOverride, PropertyDriverTarget, PropertyTargetKind,
    Skin, SliderConstraint, SlotData, TransformConstraint, Vec2 as CoreVec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConstraintViewFilter {
    IkOnly,
    PhysicsOnly,
    OtherOnly,
    ActiveBone,
}

//在骨骼属性开头直接使用现有参数卡片，保留装配编辑和动画打键的同一条路径。
pub(super) fn show_bone_constraints(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let bone = app.selection.selected_bone;
    let mut ik = 0;
    let mut physics = 0;
    for constraint in &app.document.skeleton.constraints {
        match constraint {
            Constraint::Ik(c) if c.target_bone == bone || c.bones.contains(&bone) => ik += 1,
            Constraint::Physics(c) if c.bone_index == bone => physics += 1,
            _ => {}
        }
    }
    ui.horizontal_wrapped(|ui| {
        for (tab, label, count) in [
            (crate::app::PropertyTab::Ik, lang.text("IK 绑定", "IK binding"), ik),
            (crate::app::PropertyTab::Physics, lang.text("物理参数", "Physics"), physics),
        ] {
            if ui.button(format!("{label} ({count})")).clicked() {
                app.physics.rig_filter_selected_only = true;
                app.panels.prop_tab = tab;
            }
        }
    });
    if ik + physics > 0 {
        ui.push_id(("bone_constraints", bone), |ui| show_constraints_list(app, ui, ConstraintViewFilter::ActiveBone));
    }
}

// 独立 IK 约束编辑专页
pub fn show_ik_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let ik_count = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Ik(_)))
        .count();
    let sel = app.selection.selected_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
    let bone_name = app
        .document.skeleton
        .bones
        .get(sel)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "-".to_string());

    theme::sub_panel(
        ui,
        &format!("{} ({ik_count})", lang.text("IK 约束创建与筛选", "IK Constraints")),
        true,
        |ui| {
            ui.label(
                egui::RichText::new(format!("{}: {bone_name}", lang.text("当前骨骼", "Active Bone")))
                    .size(11.0)
                    .color(theme::palette().text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                let create_ik_resp = ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(lang.text("快速生成 IK 和目标骨", "Generate chain and target"))
                                .size(11.5)
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(38, 128, 118))
                        .corner_radius(CornerRadius::same(4)),
                    )
                    .on_hover_text(lang.text(
                        "为当前骨骼自动创建父+子两节 IK 链与可拖拽目标骨，建完即可在视口拖动目标骨驱动肢体",
                        "Auto-create IK chain and draggable target bone at tip",
                    ));
                app.record_tutorial_target("btn_create_ik", create_ik_resp.rect);
                if create_ik_resp.clicked() {
                    app.add_ik_with_target_bone();
                }
                let manual_ik = ui
                    .button(lang.text("手动绑定 IK", "Bind IK manually"))
                    .on_hover_text(lang.text("分别指定父骨、子骨和独立目标骨", "Choose chain bones and a separate target"));
                app.record_tutorial_target("manual_ik", manual_ik.rect);
                if manual_ik.clicked() && !app.document.skeleton.bones.is_empty() {
                    app.push_history_snapshot();
                    let bones = match app.document.skeleton.bones[sel].parent {
                        Some(p) if p > 0 => vec![p, sel],
                        _ => vec![sel],
                    };
                    app.document.skeleton.constraints.push(Constraint::Ik(IkConstraint {
                        name: format!("IK_{}", app.document.skeleton.bones[sel].name),
                        bones,
                        target_bone: 0,
                        mix: 0.8,
                        bend_positive: true,
                        softness: 4.0,
                        compress: false,
                        stretch: false,
                        uniform: false,
                        enabled: true,
                    }));
                    app.refresh_pose();
                }
            });
            if ik_count > 0 {
                ui.add_space(3.0);
                show_filter_toggle(app, ui, lang.text("仅当前骨骼相关", "Selected Bone Only"), lang.text("显示全部", "Show All"));
            }
        },
    );

    let shown = show_constraints_list(app, ui, ConstraintViewFilter::IkOnly);
    if ik_count == 0 {
        theme::sub_panel(ui, lang.text("快速上手提示", "Quick Tip"), true, |ui| {
            ui.label(
                egui::RichText::new(lang.text(
                    "选中小腿或前臂，点「手动绑定 IK」。依次选择链首骨、子骨和链外的目标骨。用移动工具拖动目标，或在动画时间轴给目标的位移打键。",
                    "Select a lower limb and click Bind IK manually. Choose the parent, child and an independent target. Move or key the target to drive the limb.",
                ))
                .size(11.0)
                .color(theme::palette().text_muted),
            );
        });
    } else if shown == 0 {
        ui.label(
            egui::RichText::new(lang.text(
                "当前选中骨骼未关联 IK 约束，可切换“显示全部”查看所有 IK。",
                "No IK on selected bone. Switch to 'Show All' to inspect all IKs.",
            ))
            .size(11.0)
            .color(theme::palette().text_muted),
        );
    }
}

// 独立物理编辑专页
pub fn show_physics_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let phy_count = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Physics(_)))
        .count();
    let sel = app.selection.selected_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
    let bone_name = app
        .document.skeleton
        .bones
        .get(sel)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "-".to_string());

    theme::sub_panel(
        ui,
        &format!("{} ({phy_count})", lang.text("物理约束创建与筛选", "Physics Setup")),
        true,
        |ui| {
            ui.label(
                egui::RichText::new(format!("{}: {bone_name}", lang.text("当前骨骼", "Active Bone")))
                    .size(11.0)
                    .color(theme::palette().text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(lang.text("生成整条物理链", "Generate chain"))
                                .size(11.5)
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(52, 108, 178))
                        .corner_radius(CornerRadius::same(4)),
                    )
                    .on_hover_text(lang.text(
                        "为当前骨骼及后代子链一键生成渐变参数物理链（头发 / 丝带 / 披风 / 尾巴）",
                        "Create a graduated physics chain along this bone and its descendants",
                    ))
                    .clicked()
                {
                    app.add_physics_chain_from_selected();
                }
                let single = ui
                    .add_enabled(!app.has_physics_on_bone(sel), egui::Button::new(lang.text("添加单骨物理", "Add single-bone physics")))
                    .on_hover_text(lang.text("仅为当前选中骨骼添加物理弹簧约束", "Add physics to selected bone"));
                app.record_tutorial_target("single_physics", single.rect);
                if single.clicked() && !app.document.skeleton.bones.is_empty() {
                    app.push_history_snapshot();
                    app.document.skeleton.constraints.push(Constraint::Physics(
                        PhysicsConstraint::new_default(
                            format!("物理_{}", app.document.skeleton.bones[sel].name),
                            sel,
                        ),
                    ));
                    app.document.instance.reset_physics();
                    app.refresh_pose();
                }
            });
            if phy_count > 0 {
                ui.add_space(3.0);
                show_filter_toggle(app, ui, lang.text("仅当前骨骼", "Selected Bone Only"), lang.text("显示全部", "Show All"));
            }
        },
    );

    let shown = show_constraints_list(app, ui, ConstraintViewFilter::PhysicsOnly);
    if phy_count > 0 && shown == 0 {
        ui.label(
            egui::RichText::new(lang.text(
                "当前选中骨骼无物理约束，可切换“显示全部”查看全部物理节点。",
                "No physics on selected bone. Switch to 'Show All'.",
            ))
            .size(11.0)
            .color(theme::palette().text_muted),
        );
    }
    physics_panel::show_physics_sim_panel(app, ui, true);
}

// 其他约束（Transform / Path / Slider）与皮肤换装管理页
pub fn show_rig_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;

    // 多皮肤叠加与皮肤专属骨骼/约束管理卡片
    theme::sub_panel(ui, lang.text("皮肤叠加与专属装配 (Multi-Skin)", "Multi-Skin Stack"), true, |ui| {
        let active_stack: Vec<usize> = app.document.instance.effective_skins().to_vec();
        ui.horizontal_wrapped(|ui| {
            svg_icons::svg_inline(ui, SvgIcon::Layers, 15.0, theme::palette().accent_warm);
            let active_none = active_stack.is_empty();
            if ui
                .selectable_label(active_none, lang.text("默认底座", "Default"))
                .clicked()
            {
                app.document.instance.set_skins(&app.document.skeleton, &[]);
                app.refresh_pose();
            }
            for i in 0..app.document.skeleton.skins.len() {
                let mut on = active_stack.contains(&i);
                let name = app.document.skeleton.skins[i].name.clone();
                if ui.checkbox(&mut on, name).changed() {
                    app.document.instance.toggle_skin(&app.document.skeleton, i);
                    app.tutorial.push_event("toggle_multi_skin");
                    app.refresh_pose();
                }
            }
        });
        if active_stack.len() > 1 {
            let names: Vec<&str> = active_stack
                .iter()
                .filter_map(|&si| app.document.skeleton.skins.get(si).map(|s| s.name.as_str()))
                .collect();
            ui.label(
                egui::RichText::new(format!("{} {}", lang.text("当前叠加顺序:", "Stack:"), names.join(" + ")))
                    .size(10.5)
                    .color(theme::palette().accent_primary),
            );
        }
        ui.add_space(4.0);
        if ui.small_button(lang.text("+ 新建皮肤", "+ New Skin")).clicked() {
            app.push_history_snapshot();
            let idx = app.document.skeleton.skins.len() + 1;
            app.document.skeleton.skins.push(Skin {
                name: format!("皮肤_{idx}"),
                entries: Vec::new(),
                bones: Vec::new(),
                constraints: Vec::new(),
            });
            let new_idx = app.document.skeleton.skins.len() - 1;
            app.document.instance.toggle_skin(&app.document.skeleton, new_idx);
            app.refresh_pose();
        }

        // 编辑最后一个激活皮肤的专属骨骼与专属约束归属
        if let Some(&edit_skin) = app.document.instance.effective_skins().last()
            && edit_skin < app.document.skeleton.skins.len()
        {
            let bone_names: Vec<String> = app.document.skeleton.bones.iter().map(|b| b.name.clone()).collect();
            let constraint_names: Vec<String> = app
                .document
                .skeleton
                .constraints
                .iter()
                .map(|c| c.name().to_string())
                .collect();
            let orig_skin = app.document.skeleton.skins[edit_skin].clone();
            let mut skin_undo = UndoCapture::default();
            let mut skin_changed = false;
            egui::CollapsingHeader::new(
                egui::RichText::new(format!(
                    "{} ({})",
                    lang.text("皮肤专属骨骼 / 约束", "Skin-Scoped Bones / Constraints"),
                    app.document.skeleton.skins[edit_skin].name
                ))
                .size(11.0),
            )
            .id_salt(("skin_scope_editor", edit_skin))
            .show(ui, |ui| {
                let skin = &mut app.document.skeleton.skins[edit_skin];
                ui.horizontal(|ui| {
                    ui.label(lang.text("名称:", "Name:"));
                    let name_resp = ui.text_edit_singleline(&mut skin.name);
                    skin_changed |= skin_undo.observe_text(&name_resp);
                });
                ui.label(
                    egui::RichText::new(lang.text("勾选仅在此皮肤激活时启用的约束：", "Constraints active only with this skin:"))
                        .size(10.5)
                        .color(theme::palette().text_muted),
                );
                for (ci, cn) in constraint_names.iter().enumerate() {
                    let mut scoped = skin.constraints.contains(&ci);
                    if ui.checkbox(&mut scoped, cn).changed() {
                        if scoped {
                            if !skin.constraints.contains(&ci) {
                                skin.constraints.push(ci);
                            }
                        } else {
                            skin.constraints.retain(|&x| x != ci);
                        }
                        skin_undo.observe_discrete(true);
                        skin_changed = true;
                    }
                }
                if !bone_names.is_empty() {
                    ui.label(
                        egui::RichText::new(lang.text("专属骨骼：", "Skin Bones:"))
                            .size(10.5)
                            .color(theme::palette().text_muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for (bi, bn) in bone_names.iter().enumerate().skip(1) {
                            let mut scoped = skin.bones.contains(&bi);
                            if ui.checkbox(&mut scoped, bn).changed() {
                                if scoped {
                                    if !skin.bones.contains(&bi) {
                                        skin.bones.push(bi);
                                    }
                                } else {
                                    skin.bones.retain(|&x| x != bi);
                                }
                                skin_undo.observe_discrete(true);
                                skin_changed = true;
                            }
                        }
                    });
                }
            });
            if skin_undo.needs_before_snapshot() {
                let edited = std::mem::replace(&mut app.document.skeleton.skins[edit_skin], orig_skin);
                skin_undo.apply(ui, &mut app.document.history, &app.document.skeleton);
                app.document.skeleton.skins[edit_skin] = edited;
            } else {
                skin_undo.finish(ui, &mut app.document.history);
            }
            if skin_changed {
                app.refresh_pose();
            }
        }
    });

    // 一键创建控制骨向导（总控骨 / 可视化滑轨控制骨 / 自由控制骨）
    theme::sub_panel(ui, lang.text("一键创建控制骨 (Control Bones)", "Control Bone Wizards"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(lang.text("+ 总控骨 (Transform)", "+ Control Bone"))
                .on_hover_text(lang.text(
                    "为当前选中的单根或多根骨骼生成圆环控制骨并自动绑定 Transform 相对变换约束",
                    "Create a Circle control bone driving selected bone(s) via Transform constraint",
                ))
                .clicked()
            {
                app.add_transform_control_bone_for_selected();
            }
            if ui
                .small_button(lang.text("+ 横向滑块骨", "+ H-Slider Bone"))
                .on_hover_text(lang.text(
                    "创建带可视化水平滑轨与 ±60px 限位的控制骨，并自动绑定 Slider 驱动约束",
                    "Create a horizontal slider control bone with visible rail and bound Slider constraint",
                ))
                .clicked()
            {
                app.add_slider_control_bone(false);
            }
            if ui
                .small_button(lang.text("+ 竖向滑块骨", "+ V-Slider Bone"))
                .on_hover_text(lang.text(
                    "创建带可视化竖直滑轨与 ±60px 限位的控制骨，并自动绑定 Slider 驱动约束",
                    "Create a vertical slider control bone with visible rail and bound Slider constraint",
                ))
                .clicked()
            {
                app.add_slider_control_bone(true);
            }
            if ui
                .small_button(lang.text("+ 自由控制骨", "+ Free Control"))
                .on_hover_text(lang.text(
                    "在根骨骼下新建一根独立菱形控制骨，可自行挂接任意约束",
                    "Create a standalone Diamond control bone under root",
                ))
                .clicked()
            {
                app.add_free_control_bone(seric_core::BoneControlShape::Diamond);
            }
        });
    });

    // 添加变换 / 路径 / 滑块约束
    theme::sub_panel(ui, lang.text("添加变换 / 路径 / 滑块约束", "Add Transform / Path / Slider"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            let sel = app.selection.selected_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
            if ui
                .small_button("+ Transform")
                .on_hover_text(lang.text("添加跨属性变换约束", "Add Transform Constraint"))
                .clicked()
            {
                app.push_history_snapshot();
                app.document.skeleton.constraints.push(Constraint::Transform(TransformConstraint {
                    name: format!("变换_{}", app.document.skeleton.bones[sel].name),
                    source_bone: 1.min(app.document.skeleton.bones.len() - 1),
                    target_bones: vec![sel],
                    translate_mix: 0.0,
                    rotate_mix: 0.5,
                    scale_mix: 0.0,
                    shear_mix: 0.0,
                    translate_x_to_rotate: 0.0,
                    offset_rotation: 0.0,
                    offset_x: 0.0,
                    offset_y: 0.0,
                    offset_scale_x: 0.0,
                    offset_scale_y: 0.0,
                    offset_shear_y: 0.0,
                    local: true,
                    relative: true,
                }));
                app.refresh_pose();
            }
            if ui
                .small_button("+ Path")
                .on_hover_text(lang.text(
                    "添加路径跟随约束（自动匹配已有路径插槽并绑定当前选中骨骼；若尚无路径则自动在根骨新建）",
                    "Add Path Constraint (auto-picks existing Path slot and binds selected bone(s))",
                ))
                .clicked()
            {
                app.push_history_snapshot();
                // 优先取当前选中的路径插槽，其次取工程内最近创建的路径插槽，否则在根骨自动新建一条三次贝塞尔路径
                let path_slot = app
                    .selection
                    .selected_slot
                    .filter(|&si| {
                        app.document
                            .skeleton
                            .slots
                            .get(si)
                            .is_some_and(|s| matches!(s.attachment, Some(Attachment::Path(_))))
                    })
                    .or_else(|| {
                        app.document
                            .skeleton
                            .slots
                            .iter()
                            .rposition(|s| matches!(s.attachment, Some(Attachment::Path(_))))
                    })
                    .unwrap_or_else(|| {
                        let n = app.document.skeleton.slots.len() + 1;
                        let pts = crate::app::path_ops::anchors_to_bezier_points(
                            &[
                                CoreVec2::new(-90.0, 0.0),
                                CoreVec2::new(0.0, 56.0),
                                CoreVec2::new(90.0, 0.0),
                            ],
                            false,
                        );
                        app.document.skeleton.slots.push(SlotData {
                            name: format!("路径_{n}"),
                            bone_index: 0,
                            color: Color::WHITE,
                            dark_color: Color::BLACK_ZERO,
                            blend_mode: BlendMode::Normal,
                            visible: true,
                            attachment: Some(Attachment::Path(PathAttachment {
                                name: format!("path_{n}"),
                                points: pts,
                                closed: false,
                                weights: Vec::new(),
                                is_bezier: true,
                            })),
                            extra_attachments: Vec::new(),
                        });
                        app.document.skeleton.slots.len() - 1
                    });
                let owner_bone = app
                    .document
                    .skeleton
                    .slots
                    .get(path_slot)
                    .map(|s| s.bone_index)
                    .unwrap_or(0);
                let mut target_bones: Vec<usize> = app
                    .selection
                    .selected_bones
                    .iter()
                    .copied()
                    .filter(|&b| b < app.document.skeleton.bones.len() && b != owner_bone)
                    .collect();
                if target_bones.is_empty() {
                    if sel != owner_bone {
                        target_bones.push(sel);
                    } else if app.document.skeleton.bones.len() > 1 {
                        target_bones.push(1);
                    } else {
                        target_bones.push(sel);
                    }
                }
                let path_name = app
                    .document
                    .skeleton
                    .slots
                    .get(path_slot)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| format!("路径_{}", path_slot + 1));
                app.document.skeleton.constraints.push(Constraint::Path(PathConstraint {
                    name: format!("路径约束_{}", app.document.skeleton.constraints.len() + 1),
                    path_slot,
                    bones: target_bones.clone(),
                    position: 0.0,
                    spacing: 32.0,
                    mix_position: 1.0,
                    mix_rotate: 1.0,
                    position_percent: true,
                    spacing_mode: seric_core::PathSpacingMode::Length,
                    offset_rotation: 0.0,
                }));
                app.refresh_pose();
                app.status_message = format!(
                    "已将 {} 根骨骼绑定到路径插槽 '{}'（可在卡片中随时切换路径与增删跟随骨骼）",
                    target_bones.len(),
                    path_name
                );
            }
            if ui
                .small_button("+ Slider / 属性驱动")
                .on_hover_text(lang.text("添加滑块与通用属性驱动约束", "Add Slider / Property Driver"))
                .clicked()
            {
                app.push_history_snapshot();
                let anim_idx = app.document.instance.current_animation.unwrap_or(0);
                app.document.skeleton.constraints.push(Constraint::Slider(SliderConstraint {
                    name: format!("驱动_{}", app.document.skeleton.constraints.len() + 1),
                    animation_index: anim_idx,
                    value: 0.0,
                    mix: 1.0,
                    driver_bone: None,
                    driver_min_x: -60.0,
                    driver_max_x: 60.0,
                    driver_source: DriverSource::Manual,
                    drive_properties_only: false,
                    targets: Vec::new(),
                }));
                app.refresh_pose();
            }
        });
    });

    let shown = show_constraints_list(app, ui, ConstraintViewFilter::OtherOnly);
    if shown == 0 {
        ui.colored_label(
            Color32::from_rgb(155, 155, 155),
            lang.text(
                "暂无变换、路径或滑块约束，可点击上方按钮创建。",
                "No Transform, Path, or Slider constraints yet.",
            ),
        );
    }
}

fn show_filter_toggle(app: &mut SericApp, ui: &mut egui::Ui, only_label: &str, all_label: &str) {
    ui.horizontal(|ui| {
        if ui.selectable_label(!app.physics.rig_filter_selected_only, all_label).clicked() {
            app.physics.rig_filter_selected_only = false;
        }
        if ui.selectable_label(app.physics.rig_filter_selected_only, only_label).clicked() {
            app.physics.rig_filter_selected_only = true;
        }
    });
}

// 按专页过滤条件渲染对应的约束编辑卡片列表，返回实际显示的条目数
fn show_constraints_list(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    filter: ConstraintViewFilter,
) -> usize {
    let lang = app.config.language;
    let bone_names: Vec<String> = app.document.skeleton.bones.iter().map(|b| b.name.clone()).collect();
    let bone_parents: Vec<Option<usize>> = app.document.skeleton.bones.iter().map(|b| b.parent).collect();
    let slot_names: Vec<String> = app.document.skeleton.slots.iter().map(|s| s.name.clone()).collect();
    let constraint_names: Vec<String> = app.document.skeleton.constraints.iter().map(|c| c.name().to_string()).collect();
    let anim_names: Vec<String> = app.document.skeleton.animations.iter().map(|a| a.name.clone()).collect();
    let total_constraints = app.document.skeleton.constraints.len();
    let total_physics = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Physics(_)))
        .count();
    let selected_bone = app.selection.selected_bone;
    let selected_bones_snap = app.selection.selected_bones.clone();
    let path_slots: Vec<(usize, String, usize)> = app
        .document
        .skeleton
        .slots
        .iter()
        .enumerate()
        .filter_map(|(si, s)| {
            if matches!(s.attachment, Some(Attachment::Path(_))) {
                let owner = bone_names.get(s.bone_index).map(String::as_str).unwrap_or("-");
                Some((si, format!("{} ({owner})", s.name), s.bone_index))
            } else {
                None
            }
        })
        .collect();
    let is_animate = app.view.mode == EditorMode::Animate;
    let auto_key = app.document.auto_key;
    let cur_anim_idx = app.document.instance.current_animation;
    let cur_time = app.document.instance.time;
    let only_sel = app.physics.rig_filter_selected_only && filter != ConstraintViewFilter::OtherOnly;

    let mut remove_idx: Option<usize> = None;
    let mut swap_pair: Option<(usize, usize)> = None;
    let mut sync_physics_from: Option<usize> = None;
    let mut changed = false;
    let mut reset_sim = false;
    let mut pending_select_bone: Option<usize> = None;
    let mut pending_select_bones: Option<Vec<usize>> = None;
    let mut pending_edit_path_slot: Option<usize> = None;
    let mut pending_ik_key: Option<(usize, f32, f32, bool, bool, bool)> = None;
    let mut pending_ik_del: Option<usize> = None;
    let mut pending_tc_key: Option<(usize, f32, f32, f32, f32)> = None;
    let mut pending_tc_del: Option<usize> = None;
    let mut pending_pc_key: Option<(usize, f32, f32, f32, f32)> = None;
    let mut pending_pc_del: Option<usize> = None;
    let mut pending_pc_curve: Option<usize> = None;
    let mut pending_phy_key: Option<(usize, PhysicsOverride)> = None;
    let mut pending_phy_del: Option<usize> = None;
    let mut shown_count = 0usize;

    for i in 0..app.document.skeleton.constraints.len() {
        let matches_filter = match (&app.document.skeleton.constraints[i], filter) {
            (Constraint::Ik(ik), ConstraintViewFilter::ActiveBone) =>
                ik.target_bone == selected_bone || ik.bones.contains(&selected_bone),
            (Constraint::Physics(p), ConstraintViewFilter::ActiveBone) => p.bone_index == selected_bone,
            (Constraint::Path(pc), ConstraintViewFilter::ActiveBone) => pc.bones.contains(&selected_bone),
            (Constraint::Ik(ik), ConstraintViewFilter::IkOnly) => {
                !only_sel
                    || app.is_bone_selected(ik.target_bone)
                    || ik.bones.iter().any(|&b| app.is_bone_selected(b))
            }
            (Constraint::Physics(p), ConstraintViewFilter::PhysicsOnly) => {
                !only_sel || app.is_bone_selected(p.bone_index)
            }
            (
                Constraint::Transform(_) | Constraint::Path(_) | Constraint::Slider(_),
                ConstraintViewFilter::OtherOnly,
            ) => true,
            _ => false,
        };
        if !matches_filter {
            continue;
        }
        shown_count += 1;

        let title = app.document.skeleton.constraints[i].name().to_string();
        let kind_label = constraint_kind_label(&app.document.skeleton.constraints[i]);

        // 预先提取动画覆盖状态与轨道路由信息，避免与约束可变借用冲突
        let (eff_ik, ik_has_track, ik_has_key) = match &app.document.skeleton.constraints[i] {
            Constraint::Ik(ik) => {
                let eff = app.effective_ik_state(i, ik);
                let (ht, hk) = query_ik_track_state(
                    cur_anim_idx.and_then(|ai| app.document.skeleton.animations.get(ai)),
                    i,
                    cur_time,
                );
                (eff, ht, hk)
            }
            _ => ((0.0, 0.0, true, false, false), false, false),
        };
        let (eff_tc, tc_has_track, tc_has_key) = match &app.document.skeleton.constraints[i] {
            Constraint::Transform(tc) => {
                let eff = app.effective_transform_state(i, tc);
                let (ht, hk) = query_transform_track_state(
                    cur_anim_idx.and_then(|ai| app.document.skeleton.animations.get(ai)),
                    i,
                    cur_time,
                );
                (eff, ht, hk)
            }
            _ => ((0.0, 0.0, 0.0, 0.0), false, false),
        };
        let (eff_pc, pc_has_track, pc_has_key) = match &app.document.skeleton.constraints[i] {
            Constraint::Path(pc) => {
                let eff = app.effective_path_state(i, pc);
                let (ht, hk) = query_path_track_state(
                    cur_anim_idx.and_then(|ai| app.document.skeleton.animations.get(ai)),
                    i,
                    cur_time,
                );
                (eff, ht, hk)
            }
            _ => ((0.0, 0.0, 1.0, 1.0), false, false),
        };
        let (eff_phy, phy_has_track, phy_has_key) = match &app.document.skeleton.constraints[i] {
            Constraint::Physics(p) => {
                let eff = app.effective_physics_state(i, p);
                let (ht, hk) = query_physics_track_state(
                    cur_anim_idx.and_then(|ai| app.document.skeleton.animations.get(ai)),
                    i,
                    cur_time,
                );
                (eff, ht, hk)
            }
            _ => (PhysicsOverride::default(), false, false),
        };

        let orig_constraint = app.document.skeleton.constraints[i].clone();
        let mut card_undo = UndoCapture::default();

        theme::sub_panel(ui, &title, true, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(
                    theme::palette().text_muted,
                    format!("#{} · {kind_label}", i + 1),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::flat_icon_button(
                        ui,
                        Icon::Trash,
                        12.0,
                        theme::AUTO_KEY_RED,
                        lang.text("删除约束", "Delete Constraint"),
                    )
                    .clicked()
                    {
                        remove_idx = Some(i);
                    }
                    if i + 1 < total_constraints
                        && icons::flat_icon_button(
                            ui,
                            Icon::ArrowDown,
                            11.5,
                            theme::palette().text_muted,
                            lang.text("下移求值顺序（稍后求解）", "Move constraint order down"),
                        )
                        .clicked()
                    {
                        swap_pair = Some((i, i + 1));
                    }
                    if i > 0
                        && icons::flat_icon_button(
                            ui,
                            Icon::ArrowUp,
                            11.5,
                            theme::palette().text_muted,
                            lang.text("上移求值顺序（更早求解）", "Move constraint order up"),
                        )
                        .clicked()
                    {
                        swap_pair = Some((i - 1, i));
                    }
                });
            });

            match &mut app.document.skeleton.constraints[i] {
                Constraint::Physics(p) => {
                    let act = physics_panel::show_physics_constraint_card(
                        ui,
                        lang,
                        i,
                        total_physics,
                        p,
                        &bone_names,
                        is_animate,
                        auto_key,
                        phy_has_track,
                        phy_has_key,
                        eff_phy,
                        &mut card_undo,
                    );
                    changed |= act.setup_changed;
                    reset_sim |= act.reset_sim;
                    if let Some(b) = act.select_bone {
                        pending_select_bone = Some(b);
                    }
                    if let Some(ov) = act.key_params {
                        pending_phy_key = Some((i, ov));
                    }
                    if act.delete_key {
                        pending_phy_del = Some(i);
                    }
                    if act.sync_dynamics_to_all {
                        sync_physics_from = Some(i);
                    }
                }
                Constraint::Slider(s) => {
                    let src_label = |src: DriverSource| match src {
                        DriverSource::Manual => lang.text("手动滑块", "Manual"),
                        DriverSource::BoneX => lang.text("驱动骨 X 位移", "Bone X"),
                        DriverSource::BoneY => lang.text("驱动骨 Y 位移", "Bone Y"),
                        DriverSource::BoneRotation => lang.text("驱动骨旋转角", "Bone Rot"),
                        DriverSource::BoneScaleX => lang.text("驱动骨 X 缩放", "Bone Scale X"),
                        DriverSource::BoneScaleY => lang.text("驱动骨 Y 缩放", "Bone Scale Y"),
                    };
                    egui::ComboBox::from_id_salt(("slider_src", i))
                        .selected_text(format!("{}: {}", lang.text("驱动源", "Source"), src_label(s.driver_source)))
                        .show_ui(ui, |ui| {
                            for src in [
                                DriverSource::Manual,
                                DriverSource::BoneX,
                                DriverSource::BoneY,
                                DriverSource::BoneRotation,
                                DriverSource::BoneScaleX,
                                DriverSource::BoneScaleY,
                            ] {
                                let c = ui.selectable_value(&mut s.driver_source, src, src_label(src)).changed();
                                changed |= card_undo.observe_discrete(c);
                            }
                        });

                    if s.driver_source != DriverSource::Manual {
                        let drv_name = s
                            .driver_bone
                            .and_then(|bi| bone_names.get(bi))
                            .map(String::as_str)
                            .unwrap_or(lang.text("选择驱动骨...", "Pick Driver Bone..."));
                        egui::ComboBox::from_id_salt(("slider_drv_bone", i))
                            .selected_text(drv_name)
                            .show_ui(ui, |ui| {
                                for (bi, bn) in bone_names.iter().enumerate() {
                                    let c = ui.selectable_value(&mut s.driver_bone, Some(bi), bn).changed();
                                    changed |= card_undo.observe_discrete(c);
                                }
                            });
                        ui.horizontal(|ui| {
                            ui.label(lang.text("输入范围", "In"));
                            let r_min = ui.add(egui::DragValue::new(&mut s.driver_min_x).speed(1.0));
                            ui.label("→");
                            let r_max = ui.add(egui::DragValue::new(&mut s.driver_max_x).speed(1.0));
                            changed |= card_undo.observe_drag(&r_min) | card_undo.observe_drag(&r_max);
                        });
                    } else {
                        let r_val = ui.add(egui::Slider::new(&mut s.value, 0.0..=1.0).text(lang.text("滑块值", "Value")));
                        changed |= card_undo.observe_drag(&r_val);
                    }

                    let r_mix = ui.add(egui::Slider::new(&mut s.mix, 0.0..=1.0).text(lang.text("混合权重", "Mix")));
                    changed |= card_undo.observe_drag(&r_mix);
                    let po_ch = ui
                        .checkbox(&mut s.drive_properties_only, lang.text("仅驱动下方属性目标（不叠动画）", "Properties Only"))
                        .changed();
                    changed |= card_undo.observe_discrete(po_ch);

                    if !s.drive_properties_only && !anim_names.is_empty() {
                        let cur = anim_names
                            .get(s.animation_index)
                            .map(String::as_str)
                            .unwrap_or("-");
                        egui::ComboBox::from_id_salt(("slider_anim", i))
                            .selected_text(format!("{}: {cur}", lang.text("叠加动画", "Anim")))
                            .show_ui(ui, |ui| {
                                for (ai, an) in anim_names.iter().enumerate() {
                                    let c = ui.selectable_value(&mut s.animation_index, ai, an).changed();
                                    changed |= card_undo.observe_discrete(c);
                                }
                            });
                    }

                    // 通用属性驱动目标列表
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} ({})",
                                lang.text("属性驱动目标", "Property Targets"),
                                s.targets.len()
                            ))
                            .size(11.0)
                            .color(theme::palette().text_muted),
                        );
                        if ui.small_button(lang.text("+ 添加目标", "+ Target")).clicked() {
                            s.targets.push(PropertyDriverTarget {
                                kind: PropertyTargetKind::BoneRotation,
                                target_index: selected_bone,
                                min_value: -30.0,
                                max_value: 30.0,
                                additive: true,
                                curve: Curve::Linear,
                            });
                            card_undo.observe_discrete(true);
                            changed = true;
                        }
                    });
                    let kind_label = |k: PropertyTargetKind| match k {
                        PropertyTargetKind::BoneRotation => lang.text("骨骼旋转", "Bone Rot"),
                        PropertyTargetKind::BoneTranslateX => lang.text("骨骼位移 X", "Bone X"),
                        PropertyTargetKind::BoneTranslateY => lang.text("骨骼位移 Y", "Bone Y"),
                        PropertyTargetKind::BoneScaleX => lang.text("骨骼缩放 X", "Bone Sx"),
                        PropertyTargetKind::BoneScaleY => lang.text("骨骼缩放 Y", "Bone Sy"),
                        PropertyTargetKind::BoneShearX => lang.text("骨骼斜切 X", "Bone ShX"),
                        PropertyTargetKind::SlotAlpha => lang.text("插槽透明度", "Slot Alpha"),
                        PropertyTargetKind::IkMix => lang.text("IK 混合度", "IK Mix"),
                        PropertyTargetKind::PhysicsWind => lang.text("物理风力", "Phy Wind"),
                        PropertyTargetKind::PhysicsStrength => lang.text("物理力度", "Phy Str"),
                        PropertyTargetKind::PhysicsMix => lang.text("物理混合度", "Phy Mix"),
                        PropertyTargetKind::PathPosition => lang.text("路径进度", "Path Pos"),
                        PropertyTargetKind::TransformMix => lang.text("变换混合度", "Trans Mix"),
                    };
                    let mut remove_tgt: Option<usize> = None;
                    for (ti, tgt) in s.targets.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            egui::ComboBox::from_id_salt(("drv_kind", i, ti))
                                .width(86.0)
                                .selected_text(kind_label(tgt.kind))
                                .show_ui(ui, |ui| {
                                    for k in [
                                        PropertyTargetKind::BoneRotation,
                                        PropertyTargetKind::BoneTranslateX,
                                        PropertyTargetKind::BoneTranslateY,
                                        PropertyTargetKind::BoneScaleX,
                                        PropertyTargetKind::BoneScaleY,
                                        PropertyTargetKind::BoneShearX,
                                        PropertyTargetKind::SlotAlpha,
                                        PropertyTargetKind::IkMix,
                                        PropertyTargetKind::PhysicsWind,
                                        PropertyTargetKind::PhysicsStrength,
                                        PropertyTargetKind::PhysicsMix,
                                        PropertyTargetKind::PathPosition,
                                        PropertyTargetKind::TransformMix,
                                    ] {
                                        let c = ui.selectable_value(&mut tgt.kind, k, kind_label(k)).changed();
                                        changed |= card_undo.observe_discrete(c);
                                    }
                                });
                            let list: &[String] = match tgt.kind {
                                PropertyTargetKind::SlotAlpha => &slot_names,
                                PropertyTargetKind::IkMix
                                | PropertyTargetKind::PhysicsWind
                                | PropertyTargetKind::PhysicsStrength
                                | PropertyTargetKind::PhysicsMix
                                | PropertyTargetKind::PathPosition
                                | PropertyTargetKind::TransformMix => &constraint_names,
                                _ => &bone_names,
                            };
                            let t_lbl = list.get(tgt.target_index).map(String::as_str).unwrap_or("-");
                            egui::ComboBox::from_id_salt(("drv_idx", i, ti))
                                .width(82.0)
                                .selected_text(t_lbl)
                                .show_ui(ui, |ui| {
                                    for (idx, nm) in list.iter().enumerate() {
                                        let c = ui.selectable_value(&mut tgt.target_index, idx, nm).changed();
                                        changed |= card_undo.observe_discrete(c);
                                    }
                                });
                            let r_min = ui.add(egui::DragValue::new(&mut tgt.min_value).speed(0.5));
                            ui.label("→");
                            let r_max = ui.add(egui::DragValue::new(&mut tgt.max_value).speed(0.5));
                            let add_ch = ui.checkbox(&mut tgt.additive, lang.text("叠加", "Add")).changed();
                            changed |= card_undo.observe_drag(&r_min)
                                | card_undo.observe_drag(&r_max)
                                | card_undo.observe_discrete(add_ch);
                            if ui.small_button("×").clicked() {
                                remove_tgt = Some(ti);
                            }
                        });
                    }
                    if let Some(ti) = remove_tgt {
                        s.targets.remove(ti);
                        card_undo.observe_discrete(true);
                        changed = true;
                    }
                }
                Constraint::Ik(ik) => {
                    let act = ik_panel::show_ik_constraint_card(
                        ui,
                        lang,
                        i,
                        ik,
                        &bone_names,
                        &bone_parents,
                        selected_bone,
                        is_animate,
                        auto_key,
                        ik_has_track,
                        ik_has_key,
                        eff_ik,
                        &mut card_undo,
                    );
                    changed |= act.setup_changed;
                    if let Some(b) = act.select_bone {
                        pending_select_bone = Some(b);
                    }
                    if let Some(bs) = act.select_bones {
                        pending_select_bones = Some(bs);
                    }
                    if let Some((m, s, b, comp, str_f)) = act.key_params {
                        pending_ik_key = Some((i, m, s, b, comp, str_f));
                    }
                    if act.delete_key {
                        pending_ik_del = Some(i);
                    }
                }
                Constraint::Transform(tc) => {
                    ui.horizontal_wrapped(|ui| {
                        let c_loc = ui.checkbox(&mut tc.local, lang.text("局部", "Local")).changed();
                        let c_rel = ui.checkbox(&mut tc.relative, lang.text("相对", "Relative")).changed();
                        changed |= card_undo.observe_discrete(c_loc || c_rel);
                    });
                    if is_animate {
                        let (mut rm, mut tm, mut sm, mut shm) = eff_tc;
                        let key_mode = auto_key || tc_has_track;
                        ui.horizontal(|ui| {
                            let badge_col = if tc_has_key {
                                theme::KEY_YELLOW
                            } else if tc_has_track {
                                theme::palette().accent_warm
                            } else {
                                theme::palette().text_muted
                            };
                            let badge_txt = if tc_has_key {
                                lang.text("◆ 当前有变换帧", "◆ Keyed")
                            } else if tc_has_track {
                                lang.text("◇ 已挂载轨道", "◇ Tracked")
                            } else {
                                lang.text("未K帧", "No Track")
                            };
                            ui.colored_label(badge_col, egui::RichText::new(badge_txt).size(10.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if tc_has_key && ui.small_button(lang.text("删帧", "Del")).clicked() {
                                    pending_tc_del = Some(i);
                                }
                                if ui.small_button(lang.text("K 变换帧", "Key Transform")).clicked() {
                                    pending_tc_key = Some((i, rm, tm, sm, shm));
                                }
                            });
                        });
                        let r_tm = ui.add(egui::Slider::new(&mut tm, -1.0..=1.0).text(lang.text("位移", "Pos")));
                        let r_rm = ui.add(egui::Slider::new(&mut rm, -1.0..=1.0).text(lang.text("旋转", "Rot")));
                        let r_sm = ui.add(egui::Slider::new(&mut sm, -1.0..=1.0).text(lang.text("缩放", "Scale")));
                        let r_shm = ui.add(egui::Slider::new(&mut shm, -1.0..=1.0).text(lang.text("斜切", "Shear")));
                        let mut tc_changed = false;
                        for r in [&r_tm, &r_rm, &r_sm, &r_shm] {
                            if !key_mode {
                                tc_changed |= card_undo.observe_drag(r);
                            } else {
                                tc_changed |= r.changed();
                            }
                        }
                        if tc_changed {
                            if key_mode {
                                pending_tc_key = Some((i, rm, tm, sm, shm));
                            } else {
                                tc.rotate_mix = rm;
                                tc.translate_mix = tm;
                                tc.scale_mix = sm;
                                tc.shear_mix = shm;
                                changed = true;
                            }
                        }
                    } else {
                        let r_tm = ui.add(egui::Slider::new(&mut tc.translate_mix, -1.0..=1.0).text(lang.text("位移", "Pos")));
                        let r_rm = ui.add(egui::Slider::new(&mut tc.rotate_mix, -1.0..=1.0).text(lang.text("旋转", "Rot")));
                        let r_sm = ui.add(egui::Slider::new(&mut tc.scale_mix, -1.0..=1.0).text(lang.text("缩放", "Scale")));
                        let r_shm = ui.add(egui::Slider::new(&mut tc.shear_mix, -1.0..=1.0).text(lang.text("斜切", "Shear")));
                        changed |= card_undo.observe_drag(&r_tm)
                            | card_undo.observe_drag(&r_rm)
                            | card_undo.observe_drag(&r_sm)
                            | card_undo.observe_drag(&r_shm);
                    }
                    let r_x2r = theme::axis_drag_value(
                        ui,
                        "X→Rot",
                        theme::palette().accent_warm,
                        &mut tc.translate_x_to_rotate,
                        0.05,
                        "",
                    );
                    changed |= card_undo.observe_drag(&r_x2r);
                }
                Constraint::Path(pc) => {
                    // 1. 绑定路径插槽选择器 + 一键跳到视口编辑曲线形状
                    let cur_path_label = path_slots
                        .iter()
                        .find(|(si, _, _)| *si == pc.path_slot)
                        .map(|(_, lbl, _)| lbl.clone())
                        .unwrap_or_else(|| {
                            format!(
                                "⚠ #{} ({})",
                                pc.path_slot,
                                lang.text("非路径插槽", "Not a Path Slot")
                            )
                        });
                    let valid_path_slot = path_slots.iter().any(|(si, _, _)| *si == pc.path_slot);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(lang.text("路径插槽:", "Path Slot:"))
                                .size(11.0)
                                .color(if valid_path_slot {
                                    theme::palette().text_muted
                                } else {
                                    theme::AUTO_KEY_RED
                                }),
                        );
                        egui::ComboBox::from_id_salt(("path_slot_pick", i))
                            .selected_text(&cur_path_label)
                            .width(128.0)
                            .show_ui(ui, |ui| {
                                if path_slots.is_empty() {
                                    ui.label(lang.text("（请先在图像页点 + 路径）", "(Create a Path slot first)"));
                                } else {
                                    for (si, lbl, _) in &path_slots {
                                        let ch = ui.selectable_value(&mut pc.path_slot, *si, lbl).changed();
                                        changed |= card_undo.observe_discrete(ch);
                                    }
                                }
                            });
                        if valid_path_slot
                            && ui
                                .small_button(lang.text("编辑路径", "Edit Path"))
                                .on_hover_text(lang.text(
                                    "选中此路径插槽以在视口直接拖动贝塞尔节点与手柄",
                                    "Select this path slot to edit Bezier handles in viewport",
                                ))
                                .clicked()
                        {
                            pending_edit_path_slot = Some(pc.path_slot);
                        }
                    });

                    // 2. 跟随骨骼列表（支持单骨/多骨链增删与一键绑定当前选骨）
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(lang.text("跟随骨骼:", "Bones:"))
                                .size(11.0)
                                .color(theme::palette().text_muted),
                        );
                        let mut remove_b_pos: Option<usize> = None;
                        for (pos_i, &bi) in pc.bones.iter().enumerate() {
                            let bname = bone_names.get(bi).map(String::as_str).unwrap_or("?");
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 1.0;
                                if ui.small_button(bname).clicked() {
                                    pending_select_bone = Some(bi);
                                }
                                if pc.bones.len() > 1 && ui.small_button("×").clicked() {
                                    remove_b_pos = Some(pos_i);
                                }
                            });
                        }
                        if let Some(pos_i) = remove_b_pos {
                            pc.bones.remove(pos_i);
                            changed |= card_undo.observe_discrete(true);
                        }
                        let mut add_bone_pick: Option<usize> = None;
                        egui::ComboBox::from_id_salt(("path_add_bone", i))
                            .selected_text(lang.text("+ 添骨", "+ Bone"))
                            .width(72.0)
                            .show_ui(ui, |ui| {
                                for (bi, bn) in bone_names.iter().enumerate() {
                                    if !pc.bones.contains(&bi) && ui.selectable_label(false, bn).clicked() {
                                        add_bone_pick = Some(bi);
                                    }
                                }
                            });
                        if let Some(bi) = add_bone_pick {
                            pc.bones.push(bi);
                            changed |= card_undo.observe_discrete(true);
                        }
                        if ui
                            .small_button(lang.text("绑当前选骨", "Bind Selected"))
                            .on_hover_text(lang.text(
                                "将当前在视口/大纲中选中的骨骼设为本路径约束的跟随骨骼",
                                "Set currently selected bone(s) as this path constraint's driven bones",
                            ))
                            .clicked()
                        {
                            let owner_b = path_slots
                                .iter()
                                .find(|(si, _, _)| *si == pc.path_slot)
                                .map(|(_, _, ob)| *ob);
                            let picked: Vec<usize> = selected_bones_snap
                                .iter()
                                .copied()
                                .filter(|&b| Some(b) != owner_b)
                                .collect();
                            let next = if picked.is_empty() {
                                vec![selected_bone]
                            } else {
                                picked
                            };
                            if pc.bones != next {
                                pc.bones = next;
                                changed |= card_undo.observe_discrete(true);
                            }
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        let pct_ch = ui.checkbox(&mut pc.position_percent, lang.text("百分比进度", "Pct Pos")).changed();
                        changed |= card_undo.observe_discrete(pct_ch);
                        let spc_txt = match pc.spacing_mode {
                            seric_core::PathSpacingMode::Fixed => lang.text("固定间距", "Fixed"),
                            seric_core::PathSpacingMode::Percent => lang.text("百分比间距", "Percent"),
                            seric_core::PathSpacingMode::Length => lang.text("按骨长", "Length"),
                        };
                        egui::ComboBox::from_id_salt(("path_spc", i))
                            .selected_text(spc_txt)
                            .show_ui(ui, |ui| {
                                let c1 = ui.selectable_value(&mut pc.spacing_mode, seric_core::PathSpacingMode::Length, lang.text("按骨长", "Length")).changed();
                                let c2 = ui.selectable_value(&mut pc.spacing_mode, seric_core::PathSpacingMode::Fixed, lang.text("固定间距", "Fixed")).changed();
                                let c3 = ui.selectable_value(&mut pc.spacing_mode, seric_core::PathSpacingMode::Percent, lang.text("百分比间距", "Percent")).changed();
                                changed |= card_undo.observe_discrete(c1 || c2 || c3);
                            });
                    });
                    let r_off = theme::axis_drag_value(
                        ui,
                        lang.text("朝向偏移", "Rot Offset"),
                        theme::AXIS_ROT,
                        &mut pc.offset_rotation,
                        1.0,
                        "°",
                    );
                    changed |= card_undo.observe_drag(&r_off);
                    if is_animate {
                        let (mut pos, mut spc, mut mr, mut mp) = eff_pc;
                        let key_mode = auto_key || pc_has_track;
                        ui.horizontal(|ui| {
                            let badge_col = if pc_has_key {
                                theme::KEY_YELLOW
                            } else if pc_has_track {
                                Color32::from_rgb(196, 152, 255)
                            } else {
                                theme::palette().text_muted
                            };
                            let badge_txt = if pc_has_key {
                                lang.text("◆ 当前有路径帧", "◆ Keyed")
                            } else if pc_has_track {
                                lang.text("◇ 已挂载轨道", "◇ Tracked")
                            } else {
                                lang.text("未K帧", "No Track")
                            };
                            ui.colored_label(badge_col, egui::RichText::new(badge_txt).size(10.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if pc_has_key && ui.small_button(lang.text("删帧", "Del")).clicked() {
                                    pending_pc_del = Some(i);
                                }
                                if ui.small_button(lang.text("K 路径帧", "Key Path")).clicked() {
                                    pending_pc_key = Some((i, pos, spc, mr, mp));
                                }
                                if ui
                                    .small_button(lang.text("曲线", "Curve"))
                                    .on_hover_text(lang.text(
                                        "在曲线编辑器中调节此路径约束的进度/间距/混合缓动曲线",
                                        "Edit path progress/spacing/mix easing curves in Curve Editor",
                                    ))
                                    .clicked()
                                {
                                    pending_pc_curve = Some(i);
                                }
                            });
                        });
                        let r_pos = ui.add(egui::Slider::new(&mut pos, 0.0..=1.0).text(lang.text("路径进度", "Path Position")));
                        let r_spc = theme::axis_drag_value(ui, lang.text("间距", "Gap"), theme::AXIS_Y, &mut spc, 1.0, "");
                        let r_mp = ui.add(egui::Slider::new(&mut mp, 0.0..=1.0).text("Pos Mix"));
                        let r_mr = ui.add(egui::Slider::new(&mut mr, 0.0..=1.0).text("Rot Mix"));
                        let mut pc_changed = false;
                        for r in [&r_pos, &r_spc, &r_mp, &r_mr] {
                            if !key_mode {
                                pc_changed |= card_undo.observe_drag(r);
                            } else {
                                pc_changed |= r.changed();
                            }
                        }
                        if pc_changed {
                            if key_mode {
                                pending_pc_key = Some((i, pos, spc, mr, mp));
                            } else {
                                pc.position = pos;
                                pc.spacing = spc;
                                pc.mix_rotate = mr;
                                pc.mix_position = mp;
                                changed = true;
                            }
                        }
                    } else {
                        let r_pos = ui.add(egui::Slider::new(&mut pc.position, 0.0..=1.0).text(lang.text("路径进度", "Path Position")));
                        let r_spc = theme::axis_drag_value(
                            ui,
                            lang.text("间距", "Gap"),
                            theme::AXIS_Y,
                            &mut pc.spacing,
                            1.0,
                            "",
                        );
                        let r_mp = ui.add(egui::Slider::new(&mut pc.mix_position, 0.0..=1.0).text("Pos Mix"));
                        let r_mr = ui.add(egui::Slider::new(&mut pc.mix_rotate, 0.0..=1.0).text("Rot Mix"));
                        changed |= card_undo.observe_drag(&r_pos)
                            | card_undo.observe_drag(&r_spc)
                            | card_undo.observe_drag(&r_mp)
                            | card_undo.observe_drag(&r_mr);
                    }
                }
            }
        });

        if card_undo.needs_before_snapshot() {
            let edited = std::mem::replace(&mut app.document.skeleton.constraints[i], orig_constraint);
            card_undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            app.document.skeleton.constraints[i] = edited;
        } else {
            card_undo.finish(ui, &mut app.document.history);
        }
    }

    if let Some(b) = pending_select_bone {
        app.select_single_bone(b);
    }
    if let Some(bs) = pending_select_bones {
        app.set_bone_selection(bs);
    }
    if let Some(si) = pending_edit_path_slot {
        app.select_single_slot(si, false);
        app.open_property_tab(PropertyTab::Slot);
    }
    if let Some((ci, m, s, b, comp, str_f)) = pending_ik_key {
        app.upsert_ik_keyframe(ci, m, s, b, comp, str_f);
    }
    if let Some(ci) = pending_ik_del {
        app.push_history_snapshot();
        app.delete_ik_keyframe_near_now(ci);
    }
    if let Some((ci, rm, tm, sm, shm)) = pending_tc_key {
        app.upsert_transform_keyframe(ci, rm, tm, sm, shm);
    }
    if let Some(ci) = pending_tc_del {
        app.push_history_snapshot();
        app.delete_transform_keyframe_near_now(ci);
    }
    if let Some((ci, pos, spc, mr, mp)) = pending_pc_key {
        app.upsert_path_keyframe(ci, pos, spc, mr, mp);
    }
    if let Some(ci) = pending_pc_del {
        app.push_history_snapshot();
        app.delete_path_keyframe_near_now(ci);
    }
    if let Some(ci) = pending_pc_curve {
        crate::ui::curve_editor::open_curve_for_path_constraint(app, ci);
    }
    if let Some((ci, ov)) = pending_phy_key {
        app.upsert_physics_keyframe(ci, ov);
    }
    if let Some(ci) = pending_phy_del {
        app.push_history_snapshot();
        app.delete_physics_keyframe_near_now(ci);
    }
    if let Some(src_idx) = sync_physics_from
        && let Some(Constraint::Physics(src)) = app.document.skeleton.constraints.get(src_idx).cloned()
    {
        app.push_history_snapshot();
        for c in &mut app.document.skeleton.constraints {
            if let Constraint::Physics(dst) = c {
                dst.mix = src.mix;
                dst.inertia = src.inertia;
                dst.strength = src.strength;
                dst.damping = src.damping;
                dst.mass = src.mass;
                dst.wind = src.wind;
                dst.wind_angle = src.wind_angle;
                dst.wind_turbulence = src.wind_turbulence;
                dst.gravity = src.gravity;
                dst.gravity_angle = src.gravity_angle;
                dst.step = src.step;
            }
        }
        app.document.instance.reset_physics();
        app.refresh_pose();
        app.status_message = lang
            .text("已将动力学与风场参数同步到全部物理约束", "Synced physics parameters to all nodes")
            .to_string();
    }

    if let Some(idx) = remove_idx {
        app.push_history_snapshot();
        app.document.skeleton.constraints.remove(idx);
        remap_constraint_tracks_after_remove(&mut app.document.skeleton.animations, idx);
        if let Some(pt) = app.document.curve_editor.path_target {
            if pt == idx {
                app.document.curve_editor.path_target = None;
            } else if pt > idx {
                app.document.curve_editor.path_target = Some(pt - 1);
            }
        }
        app.document.instance.reset_physics();
        app.refresh_pose();
    } else if let Some((a, b)) = swap_pair {
        if a < app.document.skeleton.constraints.len() && b < app.document.skeleton.constraints.len() {
            app.push_history_snapshot();
            app.document.skeleton.constraints.swap(a, b);
            swap_constraint_tracks(&mut app.document.skeleton.animations, a, b);
            if let Some(pt) = app.document.curve_editor.path_target {
                if pt == a {
                    app.document.curve_editor.path_target = Some(b);
                } else if pt == b {
                    app.document.curve_editor.path_target = Some(a);
                }
            }
            app.document.instance.reset_physics();
            app.refresh_pose();
        }
    } else if reset_sim {
        app.document.instance.reset_physics();
        app.refresh_pose();
    } else if changed {
        app.refresh_pose();
    }

    shown_count
}

// 交换两条约束的求值顺序后同步交换所有动画中的约束轨道索引
fn swap_constraint_tracks(anims: &mut [seric_core::Animation], a: usize, b: usize) {
    let remap = |idx: &mut usize| {
        if *idx == a {
            *idx = b;
        } else if *idx == b {
            *idx = a;
        }
    };
    for anim in anims {
        for t in &mut anim.ik_tracks {
            remap(&mut t.constraint_index);
        }
        for t in &mut anim.transform_tracks {
            remap(&mut t.constraint_index);
        }
        for t in &mut anim.path_tracks {
            remap(&mut t.constraint_index);
        }
        for t in &mut anim.physics_tracks {
            remap(&mut t.constraint_index);
        }
    }
}

fn query_ik_track_state(anim: Option<&seric_core::Animation>, ci: usize, now: f32) -> (bool, bool) {
    let Some(a) = anim else { return (false, false) };
    let Some(t) = a.ik_tracks.iter().find(|t| t.constraint_index == ci) else {
        return (false, false);
    };
    (!t.keys.is_empty(), t.keys.iter().any(|k| (k.time - now).abs() < 0.025))
}

fn query_transform_track_state(
    anim: Option<&seric_core::Animation>,
    ci: usize,
    now: f32,
) -> (bool, bool) {
    let Some(a) = anim else { return (false, false) };
    let Some(t) = a.transform_tracks.iter().find(|t| t.constraint_index == ci) else {
        return (false, false);
    };
    (!t.keys.is_empty(), t.keys.iter().any(|k| (k.time - now).abs() < 0.025))
}

fn query_path_track_state(
    anim: Option<&seric_core::Animation>,
    ci: usize,
    now: f32,
) -> (bool, bool) {
    let Some(a) = anim else { return (false, false) };
    let Some(t) = a.path_tracks.iter().find(|t| t.constraint_index == ci) else {
        return (false, false);
    };
    let has_any = !t.position.is_empty() || !t.spacing.is_empty() || !t.mix.is_empty();
    let near = t.position.iter().any(|k| (k.time - now).abs() < 0.025)
        || t.spacing.iter().any(|k| (k.time - now).abs() < 0.025)
        || t.mix.iter().any(|k| (k.time - now).abs() < 0.025);
    (has_any, near)
}

fn query_physics_track_state(
    anim: Option<&seric_core::Animation>,
    ci: usize,
    now: f32,
) -> (bool, bool) {
    let Some(a) = anim else { return (false, false) };
    let Some(t) = a.physics_tracks.iter().find(|t| t.constraint_index == ci) else {
        return (false, false);
    };
    (!t.keys.is_empty(), t.keys.iter().any(|k| (k.time - now).abs() < 0.025))
}

// 删除约束后同步清理并重映射全部动画中的约束轨道索引
fn remap_constraint_tracks_after_remove(anims: &mut [seric_core::Animation], removed_idx: usize) {
    for anim in anims {
        anim.ik_tracks.retain(|t| t.constraint_index != removed_idx);
        for t in &mut anim.ik_tracks {
            if t.constraint_index > removed_idx {
                t.constraint_index -= 1;
            }
        }
        anim.transform_tracks.retain(|t| t.constraint_index != removed_idx);
        for t in &mut anim.transform_tracks {
            if t.constraint_index > removed_idx {
                t.constraint_index -= 1;
            }
        }
        anim.path_tracks.retain(|t| t.constraint_index != removed_idx);
        for t in &mut anim.path_tracks {
            if t.constraint_index > removed_idx {
                t.constraint_index -= 1;
            }
        }
        anim.physics_tracks.retain(|t| t.constraint_index != removed_idx);
        for t in &mut anim.physics_tracks {
            if t.constraint_index > removed_idx {
                t.constraint_index -= 1;
            }
        }
    }
}

fn constraint_kind_label(c: &Constraint) -> &'static str {
    match c {
        Constraint::Ik(_) => "IK 反向动力学",
        Constraint::Transform(_) => "Transform 变换约束",
        Constraint::Path(_) => "Path 路径约束",
        Constraint::Physics(_) => "Physics 物理弹簧",
        Constraint::Slider(_) => "Slider 动画滑块",
    }
}
