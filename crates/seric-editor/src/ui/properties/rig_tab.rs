// 属性栏：独立 IK 约束编辑专页、独立物理编辑专页、以及其他约束（Transform/Path/Slider）与皮肤换装管理页

use super::constraint_filter::{
    SelectedPartScope, constraint_matches_query, show_compact_constraint_selector,
};
use super::{ik_panel, physics_panel};
use crate::app::{EditorMode, PropertyTab, SericApp};
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets::UndoCapture;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32};
use seric_core::{
    Attachment, Constraint, Curve, DriverSource, PhysicsOverride, PropertyDriverTarget,
    PropertyTargetKind, Skin,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConstraintViewFilter {
    IkOnly,
    PhysicsOnly,
    OtherOnly,
    ActiveBone,
}

//在骨骼属性开头展示选中部件关联的 IK 与物理快捷入口及紧凑参数卡片。
pub(super) fn show_bone_constraints(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let scope = SelectedPartScope::from_app(app);
    let (ik, physics) = scope.count_related_ik_physics(&app.document.skeleton);
    let mut pick_tab: Option<crate::app::PropertyTab> = None;
    theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| {
        let (tab, label, count) = if ci == 0 {
            (crate::app::PropertyTab::Ik, lang.text("IK 绑定", "IK binding"), ik)
        } else {
            (crate::app::PropertyTab::Physics, lang.text("物理参数", "Physics"), physics)
        };
        if theme::tidy_button(ui, &format!("{label} ({count})"), w).clicked() {
            pick_tab = Some(tab);
        }
    });
    if let Some(tab) = pick_tab {
        app.physics.rig_filter_selected_only = true;
        app.panels.prop_tab = tab;
    }
    if ik + physics > 0 {
        let bone = app.selection.selected_bone;
        ui.push_id(("bone_constraints", bone), |ui| {
            show_constraints_list(app, ui, ConstraintViewFilter::ActiveBone)
        });
    }
}

// 独立 IK 约束编辑专页（新建统一由大纲底部「+ 新建...」发起，本页专注筛选与参数调试）
pub fn show_ik_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let ik_count = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Ik(_)))
        .count();
    let scope = SelectedPartScope::from_app(app);
    let (rel_ik, _) = scope.count_related_ik_physics(&app.document.skeleton);
    let scope_kind = if scope.from_slot {
        lang.text("当前部件", "Active Part")
    } else {
        lang.text("当前骨骼", "Active Bone")
    };

    theme::sub_panel(
        ui,
        &format!("{} ({ik_count})", lang.text("IK 约束筛选", "IK Constraints")),
        true,
        |ui| {
            ui.label(
                egui::RichText::new(format!("{scope_kind}: {}", scope.display_name))
                    .size(11.0)
                    .color(theme::palette().text_muted),
            );
            if ik_count > 0 {
                ui.add_space(2.0);
                show_filter_toggle(
                    app,
                    ui,
                    &format!("{} ({rel_ik})", lang.text("仅选中部件", "Selected Part")),
                    &format!("{} ({ik_count})", lang.text("显示全部", "Show All")),
                );
                if !app.physics.rig_filter_selected_only && ik_count >= 5 {
                    show_constraint_search_bar(app, ui);
                }
            }
        },
    );

    let shown = show_constraints_list(app, ui, ConstraintViewFilter::IkOnly);
    if ik_count == 0 {
        theme::sub_panel(ui, lang.text("快速上手提示", "Quick Tip"), true, |ui| {
            ui.label(
                egui::RichText::new(lang.text(
                    "选中小腿或前臂后，在大纲底部点「+ 新建... → IK 约束」即可一键创建目标骨或手动绑定 IK。",
                    "Select a limb bone and click '+ New... → IK Constraint' at the bottom of Outliner.",
                ))
                .size(11.0)
                .color(theme::palette().text_muted),
            );
        });
    } else if shown == 0 {
        show_empty_filter_notice(app, ui, &scope.display_name, ik_count, lang.text("IK 约束", "IK constraints"));
    }
}

// 独立物理编辑专页（新建统一由大纲底部「+ 新建...」发起，本页专注筛选、调参与风场模拟）
pub fn show_physics_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let phy_count = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Physics(_)))
        .count();
    let scope = SelectedPartScope::from_app(app);
    let (_, rel_phy) = scope.count_related_ik_physics(&app.document.skeleton);
    let scope_kind = if scope.from_slot {
        lang.text("当前部件", "Active Part")
    } else {
        lang.text("当前骨骼", "Active Bone")
    };

    theme::sub_panel(
        ui,
        &format!("{} ({phy_count})", lang.text("物理约束筛选", "Physics Setup")),
        true,
        |ui| {
            ui.label(
                egui::RichText::new(format!("{scope_kind}: {}", scope.display_name))
                    .size(11.0)
                    .color(theme::palette().text_muted),
            );
            if phy_count > 0 {
                ui.add_space(2.0);
                show_filter_toggle(
                    app,
                    ui,
                    &format!("{} ({rel_phy})", lang.text("仅选中部件", "Selected Part")),
                    &format!("{} ({phy_count})", lang.text("显示全部", "Show All")),
                );
                if !app.physics.rig_filter_selected_only && phy_count >= 5 {
                    show_constraint_search_bar(app, ui);
                }
            }
        },
    );

    let shown = show_constraints_list(app, ui, ConstraintViewFilter::PhysicsOnly);
    if phy_count > 0 && shown == 0 {
        show_empty_filter_notice(app, ui, &scope.display_name, phy_count, lang.text("物理约束", "physics constraints"));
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
                let skel = &app.document.skeleton;
                let skin = &skel.skins[edit_skin];
                let mut name = skin.name.clone();
                let mut skin_undo = UndoCapture::default();
                let name_changed = ui.horizontal(|ui| {
                    ui.label(lang.text("名称:", "Name:"));
                    skin_undo.observe_text(&ui.text_edit_singleline(&mut name))
                }).inner;
                let mut changed_constraints = Vec::new();
                let mut changed_bones = Vec::new();
                ui.label(
                    egui::RichText::new(lang.text("勾选仅在此皮肤激活时启用的约束：", "Constraints active only with this skin:"))
                        .size(10.5)
                        .color(theme::palette().text_muted),
                );
                for (ci, constraint) in skel.constraints.iter().enumerate() {
                    let mut scoped = skin.constraints.contains(&ci);
                    if ui.checkbox(&mut scoped, constraint.name()).changed() {
                        changed_constraints.push((ci, scoped));
                    }
                }
                if !skel.bones.is_empty() {
                    ui.label(
                        egui::RichText::new(lang.text("专属骨骼：", "Skin Bones:"))
                            .size(10.5)
                            .color(theme::palette().text_muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for (bi, bone) in skel.bones.iter().enumerate().skip(1) {
                            let mut scoped = skin.bones.contains(&bi);
                            if ui.checkbox(&mut scoped, &bone.name).changed() {
                                changed_bones.push((bi, scoped));
                            }
                        }
                    });
                }
                //先记录改动前的工程，再只写回面板实际编辑过的字段。
                let scope_changed = skin_undo.observe_discrete(!changed_constraints.is_empty() || !changed_bones.is_empty());
                skin_undo.apply(ui, &mut app.document.history, skel);
                if name_changed || scope_changed {
                    let skin = &mut app.document.skeleton.skins[edit_skin];
                    if name_changed { skin.name = name; }
                    for (members, changes) in [(&mut skin.constraints, changed_constraints), (&mut skin.bones, changed_bones)] {
                        for (index, enabled) in changes {
                            if enabled { members.push(index); } else { members.retain(|&i| i != index); }
                        }
                    }
                    app.refresh_pose();
                }
            });
        }
    });

    crate::ui::blend_pad_panel::show_blend_pad_section(app, ui);

    let shown = show_constraints_list(app, ui, ConstraintViewFilter::OtherOnly);
    if shown == 0 {
        ui.colored_label(
            Color32::from_rgb(155, 155, 155),
            lang.text(
                "暂无变换、路径或滑块约束，请在大纲底部点「+ 新建...」创建。",
                "No Transform, Path, or Slider constraints yet. Use '+ New...' at the bottom of Outliner.",
            ),
        );
    }
}

fn show_filter_toggle(app: &mut SericApp, ui: &mut egui::Ui, only_label: &str, all_label: &str) {
    let pal = theme::palette();
    let row_h = (22.0 * pal.button_scale).clamp(20.0, 28.0);
    theme::equal_columns_row(ui, 2, 5.0, |ui, ci, w| {
        let (is_only, lbl) = if ci == 0 { (true, only_label) } else { (false, all_label) };
        let active = app.physics.rig_filter_selected_only == is_only;
        let fill = if active { pal.active_btn_fill } else { pal.bg_input };
        let fg = if active { pal.active_btn_fg } else { pal.text_primary };
        if ui
            .add_sized(
                [w, row_h],
                egui::Button::new(egui::RichText::new(lbl).size(11.0).color(fg))
                    .fill(fill)
                    .corner_radius(egui::CornerRadius::same(4)),
            )
            .clicked()
        {
            app.physics.rig_filter_selected_only = is_only;
        }
    });
}

// 在显示全部约束较多时提供紧凑搜索栏，按约束名或关联骨骼名快速过滤
fn show_constraint_search_bar(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let clear_w = if app.physics.constraint_search.is_empty() { 0.0 } else { 22.0 };
        let w = (ui.available_width() - clear_w).max(60.0);
        ui.add(
            egui::TextEdit::singleline(&mut app.physics.constraint_search)
                .desired_width(w)
                .hint_text(lang.text("搜索约束名或骨骼...", "Filter by name or bone...")),
        );
        if !app.physics.constraint_search.is_empty()
            && ui.small_button("×").on_hover_text(lang.text("清空搜索", "Clear")).clicked()
        {
            app.physics.constraint_search.clear();
        }
    });
}

// 过滤后无条目时展示清晰定位提示与一键切回全部按钮
fn show_empty_filter_notice(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    part_name: &str,
    total: usize,
    kind_name: &str,
) {
    let lang = app.config.language;
    ui.add_space(2.0);
    if app.physics.rig_filter_selected_only {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "当前选中「{part_name}」未关联{kind_name}（共 {total} 项）。"
                ))
                .size(11.0)
                .color(theme::palette().text_muted),
            );
            if ui
                .small_button(format!("{} ({total})", lang.text("显示全部", "Show All")))
                .clicked()
            {
                app.physics.rig_filter_selected_only = false;
            }
        });
    } else if !app.physics.constraint_search.trim().is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(lang.text("没有匹配当前搜索词的约束。", "No constraints match search."))
                    .size(11.0)
                    .color(theme::palette().text_muted),
            );
            if ui.small_button(lang.text("清空搜索", "Clear")).clicked() {
                app.physics.constraint_search.clear();
            }
        });
    }
}

// 按专页过滤条件渲染对应的约束紧凑列表与当前聚焦详情卡，返回匹配到的约束总数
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
    let scope = SelectedPartScope::from_app(app);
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
    let search_lower = if !only_sel && matches!(filter, ConstraintViewFilter::IkOnly | ConstraintViewFilter::PhysicsOnly) {
        app.physics.constraint_search.trim().to_lowercase()
    } else {
        String::new()
    };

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
    let mut pending_key_path_rect: Option<egui::Rect> = None;
    let mut pending_path_pos_slider_rect: Option<egui::Rect> = None;
    let mut pending_phy_key: Option<(usize, PhysicsOverride)> = None;
    let mut pending_phy_del: Option<usize> = None;

    // 收集当前过滤条件下的全部可见约束下标
    let visible_indices: Vec<usize> = app
        .document
        .skeleton
        .constraints
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let matches_filter = match (c, filter) {
                (Constraint::Ik(_) | Constraint::Physics(_) | Constraint::Path(_), ConstraintViewFilter::ActiveBone) => {
                    scope.matches_constraint(c)
                }
                (Constraint::Ik(ik), ConstraintViewFilter::IkOnly) => {
                    (!only_sel || scope.matches_ik(ik))
                        && constraint_matches_query(c, &bone_names, &search_lower)
                }
                (Constraint::Physics(p), ConstraintViewFilter::PhysicsOnly) => {
                    (!only_sel || scope.matches_physics(p))
                        && constraint_matches_query(c, &bone_names, &search_lower)
                }
                (
                    Constraint::Transform(_) | Constraint::Path(_) | Constraint::Slider(_),
                    ConstraintViewFilter::OtherOnly,
                ) => true,
                _ => false,
            };
            matches_filter.then_some(i)
        })
        .collect();
    let shown_count = visible_indices.len();
    if visible_indices.is_empty() {
        return 0;
    }

    // 物理 / IK / 选中部件模式采用“紧凑单行选择列表 + 仅展开当前 1 张详情卡”，彻底解决多约束时整栏过长的问题
    let use_master_detail = filter != ConstraintViewFilter::OtherOnly;
    let render_indices: Vec<usize> = if use_master_detail {
        let bone_tab_focus_id = egui::Id::new("seric_bone_tab_active_constraint");
        let saved_active = match filter {
            ConstraintViewFilter::IkOnly => app.physics.active_ik_constraint,
            ConstraintViewFilter::PhysicsOnly => app.physics.active_physics_constraint,
            ConstraintViewFilter::ActiveBone => ui.ctx().data(|d| d.get_temp(bone_tab_focus_id)),
            ConstraintViewFilter::OtherOnly => None,
        };
        let mut active_idx = saved_active
            .filter(|idx| visible_indices.contains(idx))
            .unwrap_or(visible_indices[0]);

        if visible_indices.len() > 1 {
            let (salt, accent) = match filter {
                ConstraintViewFilter::IkOnly => ("ik_compact_list", Color32::from_rgb(76, 232, 208)),
                ConstraintViewFilter::PhysicsOnly => ("phy_compact_list", Color32::from_rgb(112, 186, 255)),
                _ => ("bone_con_compact_list", theme::palette().accent_warm),
            };
            let list_act = show_compact_constraint_selector(
                ui,
                salt,
                &app.document.skeleton.constraints,
                &bone_names,
                &visible_indices,
                active_idx,
                accent,
                lang.text("在视口中定位关联骨骼", "Locate associated bone in viewport"),
            );
            if let Some(sel_ci) = list_act.selected {
                active_idx = sel_ci;
            }
            if let Some(toggle_ci) = list_act.toggle_enabled
                && toggle_ci < app.document.skeleton.constraints.len()
            {
                app.push_history_snapshot();
                match &mut app.document.skeleton.constraints[toggle_ci] {
                    Constraint::Ik(x) => x.enabled = !x.enabled,
                    Constraint::Physics(x) => {
                        x.enabled = !x.enabled;
                        reset_sim = true;
                    }
                    _ => {}
                }
                changed = true;
            }
            if let Some(b) = list_act.locate_bone {
                pending_select_bone = Some(b);
            }
            if let Some(bs) = list_act.locate_bones {
                pending_select_bones = Some(bs);
            }
            ui.add_space(4.0);
        }

        match filter {
            ConstraintViewFilter::IkOnly => app.physics.active_ik_constraint = Some(active_idx),
            ConstraintViewFilter::PhysicsOnly => app.physics.active_physics_constraint = Some(active_idx),
            ConstraintViewFilter::ActiveBone => ui.ctx().data_mut(|d| d.insert_temp(bone_tab_focus_id, active_idx)),
            ConstraintViewFilter::OtherOnly => {}
        }
        vec![active_idx]
    } else {
        visible_indices
    };

    for i in render_indices {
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
                    let goal_field = app.tutorial.current_step().and_then(|step| match &step.goal {
                        seric_plugin_api::TutorialGoal::PhysicsParameter { bone, field, .. }
                            if bone_names.get(p.bone_index) == Some(bone) => Some(field.as_str()),
                        _ => None,
                    });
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
                        goal_field,
                        &mut card_undo,
                    );
                    if let Some(rect) = act.goal_rect {
                        app.tutorial.record_target("physics_parameter", rect);
                    }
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
                                lang.text("无关键帧", "No Keyframes")
                            };
                            ui.colored_label(badge_col, egui::RichText::new(badge_txt).size(10.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if tc_has_key && ui.small_button(lang.text("删帧", "Del")).clicked() {
                                    pending_tc_del = Some(i);
                                }
                                if svg_icons::svg_chip_btn(
                                    ui,
                                    SvgIcon::KeyAdd,
                                    theme::palette().accent_warm,
                                    lang.text("记录变换帧", "Record Transform Key"),
                                    false,
                                    theme::palette().accent_warm,
                                    lang.text("在当前播放头插入变换约束混合关键帧", "Insert transform constraint mix keyframe at playhead"),
                                )
                                .clicked()
                                {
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
                                    ui.label(lang.text("（请在大纲底部点「+ 新建... → 路径」）", "(Use '+ New... → Path' in Outliner)"));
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
                            seric_core::PathSpacingMode::Proportional => lang.text("按比例铺满", "Proportional"),
                        };
                        egui::ComboBox::from_id_salt(("path_spc", i))
                            .selected_text(spc_txt)
                            .show_ui(ui, |ui| {
                                let c1 = ui.selectable_value(&mut pc.spacing_mode, seric_core::PathSpacingMode::Length, lang.text("按骨长", "Length")).changed();
                                let c2 = ui.selectable_value(&mut pc.spacing_mode, seric_core::PathSpacingMode::Fixed, lang.text("固定间距", "Fixed")).changed();
                                let c3 = ui.selectable_value(&mut pc.spacing_mode, seric_core::PathSpacingMode::Percent, lang.text("百分比间距", "Percent")).changed();
                                let c4 = ui.selectable_value(&mut pc.spacing_mode, seric_core::PathSpacingMode::Proportional, lang.text("按比例铺满", "Proportional")).changed();
                                changed |= card_undo.observe_discrete(c1 || c2 || c3 || c4);
                            });
                        let rot_txt = match pc.rotate_mode {
                            seric_core::PathRotateMode::Tangent => lang.text("切线朝向", "Tangent"),
                            seric_core::PathRotateMode::Chain => lang.text("链式对齐", "Chain"),
                            seric_core::PathRotateMode::ChainScale => lang.text("链式拉伸", "Chain Scale"),
                        };
                        egui::ComboBox::from_id_salt(("path_rot", i))
                            .selected_text(rot_txt)
                            .show_ui(ui, |ui| {
                                let r1 = ui.selectable_value(&mut pc.rotate_mode, seric_core::PathRotateMode::Tangent, lang.text("切线朝向", "Tangent")).changed();
                                let r2 = ui.selectable_value(&mut pc.rotate_mode, seric_core::PathRotateMode::Chain, lang.text("链式对齐", "Chain")).changed();
                                let r3 = ui.selectable_value(&mut pc.rotate_mode, seric_core::PathRotateMode::ChainScale, lang.text("链式拉伸", "Chain Scale")).changed();
                                changed |= card_undo.observe_discrete(r1 || r2 || r3);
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
                                lang.text("无关键帧", "No Keyframes")
                            };
                            ui.colored_label(badge_col, egui::RichText::new(badge_txt).size(10.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if pc_has_key && ui.small_button(lang.text("删帧", "Del")).clicked() {
                                    pending_pc_del = Some(i);
                                }
                                let key_path_resp = svg_icons::svg_chip_btn(
                                    ui,
                                    SvgIcon::KeyAdd,
                                    theme::palette().accent_warm,
                                    lang.text("记录路径帧", "Record Path Key"),
                                    false,
                                    theme::palette().accent_warm,
                                    lang.text("在当前播放头插入路径进度、间距与混合关键帧", "Insert path position/spacing/mix keyframe at playhead"),
                                );
                                pending_key_path_rect.get_or_insert(key_path_resp.rect);
                                if key_path_resp.clicked() {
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
                        let r_pos_row = ui.horizontal(|ui| {
                            ui.add(egui::Slider::new(&mut pos, 0.0..=1.0).text(lang.text("路径进度", "Path Position")))
                        });
                        let r_pos = r_pos_row.inner;
                        let slider_vis = r_pos_row.response.rect.intersect(ui.clip_rect());
                        if slider_vis.height() > 8.0 {
                            pending_path_pos_slider_rect.get_or_insert(slider_vis);
                        }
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
    if let Some(rect) = pending_key_path_rect {
        app.record_tutorial_target("btn_key_path", rect);
    }
    if let Some(rect) = pending_path_pos_slider_rect {
        app.record_tutorial_target("slider_path_position", rect);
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
        for slot in [
            &mut app.physics.active_ik_constraint,
            &mut app.physics.active_physics_constraint,
        ] {
            if let Some(cur) = *slot {
                if cur == idx {
                    *slot = None;
                } else if cur > idx {
                    *slot = Some(cur - 1);
                }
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
            for slot in [
                &mut app.physics.active_ik_constraint,
                &mut app.physics.active_physics_constraint,
            ] {
                if *slot == Some(a) {
                    *slot = Some(b);
                } else if *slot == Some(b) {
                    *slot = Some(a);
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
    (!t.keys.is_empty(), t.keys.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS))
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
    (!t.keys.is_empty(), t.keys.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS))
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
    let near = t.position.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
        || t.spacing.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
        || t.mix.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS);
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
    (!t.keys.is_empty(), t.keys.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS))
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
