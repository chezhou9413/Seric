// 骨骼基础信息、多选/IK 角色提示与分通道关键帧变换属性页

use crate::app::{EditorMode, FlipAxis, KeyChannels, PropertyTab, SericApp};
use crate::config::i18n::Language;
use crate::config::keymap::ShortcutAction;
use crate::ui::shared_widgets::{is_direct_edit, record_drag_or_edit_undo, record_text_edit_undo};
use crate::ui::theme;
use eframe::egui::{self, Color32};
use seric_core::InheritMode;

pub(super) fn show_bone_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    app.sanitize_bone_selection();
    let idx = app.selection.selected_bone;
    if idx >= app.document.skeleton.bones.len() {
        ui.label(lang.text("未选中骨骼", "No bone selected"));
        return;
    }

    super::rig_tab::show_bone_constraints(app, ui);

    // 多骨骼选区提示与快捷选链工具
    if app.selection.selected_bones.len() > 1 {
        theme::sub_panel(ui, lang.text("多骨骼选区", "Multi-Bone Selection"), true, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{}: {} ({}: {})",
                    lang.text("已选骨骼", "Selected"),
                    app.selection.selected_bones.len(),
                    lang.text("主骨", "Active"),
                    app.document.skeleton.bones[idx].name
                ))
                .size(11.5)
                .color(theme::ink_color(Color32::from_rgb(245, 206, 98))),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(lang.text("仅保留主骨", "Keep Active Only")).clicked() {
                    app.select_single_bone(idx);
                }
                if app.view.mode == EditorMode::Animate
                    && ui.small_button(lang.text("批量插帧 (I)", "Key All Selected")).clicked()
                {
                    app.insert_keyframe_smart();
                }
            });
        });
    }

    // IK 角色明确提示（目标骨 / 受控链骨互跳）
    if app.is_ik_target_bone(idx) {
        let driven_count: usize = app
            .ik_constraints_for_target(idx)
            .into_iter()
            .filter_map(|ci| match app.document.skeleton.constraints.get(ci) {
                Some(seric_core::Constraint::Ik(ik)) => Some(ik.bones.len()),
                _ => None,
            })
            .sum();
        theme::sub_panel(ui, lang.text("IK 目标控制器", "IK Target Controller"), true, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "当前骨骼驱动 {driven_count} 根 IK 链骨。自动关键帧默认仅写入本目标骨通道。"
                ))
                .size(11.0)
                .color(theme::ink_color(Color32::from_rgb(76, 224, 198))),
            );
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut app.document.auto_key_bake_ik,
                    lang.text("自动插帧同步写链骨旋转", "Auto-Key IK Chain"),
                );
                if ui.small_button(lang.text("打开 IK 面板", "IK Panel")).clicked() {
                    app.panels.prop_tab = PropertyTab::Ik;
                }
            });
        });
    } else if let Some((_, target_bone)) = app.find_active_ik_for_bone(idx) {
        let tgt_name = app
            .document.skeleton
            .bones
            .get(target_bone)
            .map(|b| b.name.clone())
            .unwrap_or_default();
        theme::sub_panel(ui, lang.text("受 IK 约束控制", "Controlled by IK"), true, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "由目标骨 '{tgt_name}' 驱动。在动画模式用移动工具拖拽将自动重定向到目标骨。"
                ))
                .size(11.0)
                .color(theme::ink_color(Color32::from_rgb(76, 224, 198))),
            );
            ui.horizontal(|ui| {
                if ui.small_button(lang.text("选中目标骨", "Select Target")).clicked() {
                    app.select_single_bone(target_bone);
                }
                if ui.small_button(lang.text("查看 IK 参数", "Inspect IK")).clicked() {
                    app.panels.prop_tab = PropertyTab::Ik;
                }
            });
        });
    }

    theme::sub_panel(ui, lang.text("骨骼信息", "Bone Data"), true, |ui| {
        theme::form_row(ui, lang.text("名称", "Name"), |ui, w| {
            let mut name = app.document.skeleton.bones[idx].name.clone();
            let r = ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut name));
            record_text_edit_undo(&r, &mut app.document.history, &app.document.skeleton);
            if r.changed() {
                app.document.skeleton.bones[idx].name = name;
            }
        });
        let parent_text = app.document.skeleton.bones[idx]
            .parent
            .and_then(|p| app.document.skeleton.bones.get(p))
            .map(|b| b.name.clone())
            .unwrap_or_else(|| lang.text("无（根骨骼）", "None (Root)").to_string());
        theme::form_row(ui, lang.text("父级", "Parent"), |ui, w| {
            let btn_w = 58.0_f32;
            let text_w = (w - btn_w - 6.0).max(36.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_sized(
                    [text_w, theme::form_row_height()],
                    egui::Label::new(
                        egui::RichText::new(&parent_text)
                            .size(11.5)
                            .color(theme::palette().text_primary),
                    )
                    .truncate(),
                )
                .on_hover_text(&parent_text);
                if theme::tidy_button(ui, lang.text("选子链", "Chain"), btn_w)
                    .on_hover_text(lang.text("选中当前骨骼及其全部子骨骼", "Select this bone and all descendants"))
                    .clicked()
                {
                    app.select_bone_chain(idx);
                }
            });
        });

        let mut len = app.document.skeleton.bones[idx].length;
        let r = theme::axis_drag_value(ui, lang.text("骨长", "Bone Length"), theme::palette().accent_warm, &mut len, 1.0, " px");
        record_drag_or_edit_undo(&r, &mut app.document.history, &app.document.skeleton);
        if r.changed() {
            app.document.skeleton.bones[idx].length = len.clamp(0.0, 500.0);
            app.refresh_pose();
        }

        let mut inherit = app.document.skeleton.bones[idx].inherit;
        theme::form_combo(
            ui,
            ("bone_inherit_mode", idx),
            lang.text("继承模式", "Inherit"),
            inherit_label(inherit, lang),
            |ui| {
                for m in [
                    InheritMode::Normal,
                    InheritMode::OnlyTranslation,
                    InheritMode::NoRotation,
                    InheritMode::NoScale,
                    InheritMode::NoScaleOrReflection,
                ] {
                    ui.selectable_value(&mut inherit, m, inherit_label(m, lang));
                }
            },
        );
        if inherit != app.document.skeleton.bones[idx].inherit {
            app.push_history_snapshot();
            app.document.skeleton.bones[idx].inherit = inherit;
            app.refresh_pose();
        }
    });

    let pose_title = match app.view.mode {
        EditorMode::Setup => lang.text("变换（Setup 装配姿态）", "Transform (Setup)"),
        EditorMode::Animate => lang.text("变换（Animate 分通道插帧）", "Transform (Animate)"),
    };
    theme::sub_panel(ui, pose_title, true, |ui| {
        let mut pose = app.editable_pose(idx);

        let mut started = false;
        let mut stopped = false;
        let mut direct_edit = false;
        let mut changed_ch = KeyChannels::NONE;

        let mut channel_key_click: Option<KeyChannels> = None;
        let show_dot = app.view.mode == EditorMode::Animate;
        let row_h = theme::form_row_height();
        let dot_reserve = if show_dot { 22.0 } else { 0.0 };

        // 位置通道 + 独立关键帧状态菱形（预留右侧 22px 菱形列，杜绝挤出卡片边界）
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let ctrl_w = (ui.available_width() - dot_reserve).max(110.0);
            let (rx, ry) = ui
                .allocate_ui_with_layout(
                    egui::Vec2::new(ctrl_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        theme::axis_pair_drag_value(
                            ui,
                            lang.text("位置", "Pos"),
                            &mut pose.x,
                            &mut pose.y,
                            0.5,
                            "",
                            theme::AXIS_X,
                            theme::AXIS_Y,
                        )
                    },
                )
                .inner;
            started |= rx.drag_started() || ry.drag_started();
            stopped |= rx.drag_stopped() || ry.drag_stopped();
            direct_edit |= is_direct_edit(&rx) || is_direct_edit(&ry);
            if rx.changed() || ry.changed() {
                changed_ch.translate = true;
            }
            if show_dot && channel_key_dot(ui, app, idx, KeyChannels::TRANSLATE) {
                channel_key_click = Some(KeyChannels::TRANSLATE);
            }
        });

        // 旋转通道 + 独立关键帧状态菱形
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let ctrl_w = (ui.available_width() - dot_reserve).max(110.0);
            let rr = ui
                .allocate_ui_with_layout(
                    egui::Vec2::new(ctrl_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        theme::axis_drag_value(ui, lang.text("旋转", "Rot"), theme::AXIS_ROT, &mut pose.rotation, 0.5, "°")
                    },
                )
                .inner;
            started |= rr.drag_started();
            stopped |= rr.drag_stopped();
            direct_edit |= is_direct_edit(&rr);
            if rr.changed() {
                changed_ch.rotate = true;
            }
            if show_dot && channel_key_dot(ui, app, idx, KeyChannels::ROTATE) {
                channel_key_click = Some(KeyChannels::ROTATE);
            }
        });

        // 缩放通道 + 独立关键帧状态菱形
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let ctrl_w = (ui.available_width() - dot_reserve).max(110.0);
            let (rsx, rsy) = ui
                .allocate_ui_with_layout(
                    egui::Vec2::new(ctrl_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        theme::axis_pair_drag_value(
                            ui,
                            lang.text("缩放", "Scale"),
                            &mut pose.scale_x,
                            &mut pose.scale_y,
                            0.02,
                            "",
                            theme::AXIS_X,
                            theme::AXIS_Y,
                        )
                    },
                )
                .inner;
            started |= rsx.drag_started() || rsy.drag_started();
            stopped |= rsx.drag_stopped() || rsy.drag_stopped();
            direct_edit |= is_direct_edit(&rsx) || is_direct_edit(&rsy);
            if rsx.changed() || rsy.changed() {
                changed_ch.scale = true;
            }
            if show_dot && channel_key_dot(ui, app, idx, KeyChannels::SCALE) {
                channel_key_click = Some(KeyChannels::SCALE);
            }
        });

        // 斜切通道 + 独立关键帧状态菱形
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let ctrl_w = (ui.available_width() - dot_reserve).max(110.0);
            let (rshx, rshy) = ui
                .allocate_ui_with_layout(
                    egui::Vec2::new(ctrl_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        theme::axis_pair_drag_value(
                            ui,
                            lang.text("斜切", "Shear"),
                            &mut pose.shear_x,
                            &mut pose.shear_y,
                            0.5,
                            "°",
                            theme::palette().accent_warm,
                            theme::palette().accent_warm,
                        )
                    },
                )
                .inner;
            started |= rshx.drag_started() || rshy.drag_started();
            stopped |= rshx.drag_stopped() || rshy.drag_stopped();
            direct_edit |= is_direct_edit(&rshx) || is_direct_edit(&rshy);
            if rshx.changed() || rshy.changed() {
                changed_ch.shear = true;
            }
            if show_dot && channel_key_dot(ui, app, idx, KeyChannels::SHEAR) {
                channel_key_click = Some(KeyChannels::SHEAR);
            }
        });

        if started {
            app.document.history.begin_drag(&app.document.skeleton);
        }
        if direct_edit && !started && !stopped {
            app.push_history_snapshot();
        }
        if !changed_ch.is_empty() {
            app.document.playing = false;
            app.apply_edited_pose_channels(idx, pose, changed_ch);
        }
        if stopped {
            app.document.history.end_drag(true);
        }

        if let Some(ch) = channel_key_click {
            let is_dirty = app
                .document.dirty_bones
                .get(&idx)
                .is_some_and(|d| !d.remove(ch).eq(d));
            let has_key = app.has_channel_key_near_now(idx, ch);
            app.push_history_snapshot();
            if has_key && !is_dirty {
                app.delete_pose_channels_near_now(idx, ch);
                app.refresh_pose();
                app.status_message = format!("已删除 {} 通道在 {:.2}s 的关键帧", ch.label(lang), app.document.instance.time);
            } else {
                app.upsert_pose_channels(idx, pose, ch);
                if let Some(d) = app.document.dirty_bones.get_mut(&idx) {
                    *d = d.remove(ch);
                    if d.is_empty() {
                        app.document.dirty_bones.remove(&idx);
                        app.document.pending_manual_poses.remove(&idx);
                    }
                }
                app.refresh_pose();
                app.status_message = format!("已在 {:.2}s 写入 {} 关键帧", app.document.instance.time, ch.label(lang));
            }
        }

        if app.view.mode == EditorMode::Animate {
            ui.add_space(6.0);
            let has_dirty = !app.document.dirty_bones.is_empty();
            let key_lbl = app.config.keymap.label(ShortcutAction::InsertKeyframe);
            let del_tip = app.config.keymap.tooltip(
                lang.text("删除当前播放头附近的关键帧", "Delete keyframes near playhead"),
                ShortcutAction::DeleteKeyframe,
            );
            let insert_label = if has_dirty {
                format!("{} ({})", lang.text("写入暂存帧", "Commit Dirty"), app.document.dirty_bones.len())
            } else if app.selection.selected_bones.len() > 1 {
                format!("{} ({})", lang.text("批量插帧", "Key Selected"), app.selection.selected_bones.len())
            } else {
                format!("{} ({key_lbl})", lang.text("插入关键帧", "Insert Key"))
            };
            let mut do_insert = false;
            let mut do_delete = false;
            let mut do_discard = false;
            theme::equal_columns_row(ui, if has_dirty { 3 } else { 2 }, 6.0, |ui, ci, w| match ci {
                0 => {
                    if theme::tidy_button(ui, &insert_label, w)
                        .on_hover_text(app.config.keymap.tooltip(
                            lang.text("为当前选中骨骼插入关键帧", "Insert keyframes for selected bone(s)"),
                            ShortcutAction::InsertKeyframe,
                        ))
                        .clicked()
                    {
                        do_insert = true;
                    }
                }
                1 => {
                    if theme::tidy_button(ui, lang.text("删除当前帧", "Delete Key"), w)
                        .on_hover_text(&del_tip)
                        .clicked()
                    {
                        do_delete = true;
                    }
                }
                _ => {
                    if theme::tidy_button(ui, lang.text("放弃暂存", "Discard"), w).clicked() {
                        do_discard = true;
                    }
                }
            });
            if do_insert {
                app.insert_keyframe_smart();
            } else if do_delete {
                app.delete_keyframe_near_now();
            } else if do_discard {
                app.clear_pending_manual_edits();
                app.refresh_pose();
                app.status_message = "已放弃当前帧未写入的关键帧改动".to_string();
            }
        }
    });

    // 内置骨骼操作区：2×3 严格等宽整齐网格（复制粘贴 / 镜像复制 / 原地翻转）
    theme::sub_panel(
        ui,
        lang.text("镜像、翻转与复制粘贴", "Mirror, Flip & Copy/Paste"),
        true,
        |ui| {
            let can_mirror = app.selection.selected_bones.iter().any(|&b| b > 0);
            let clip_cnt = app.document.bone_clipboard.nodes.len();
            let paste_lbl = if clip_cnt > 0 {
                format!("{} ({clip_cnt})", lang.text("粘贴骨骼", "Paste Bones"))
            } else {
                lang.text("粘贴骨骼", "Paste Bones").to_string()
            };
            let mut pending_op: Option<u8> = None;
            theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
                0 => {
                    if theme::tidy_button(ui, lang.text("复制骨骼", "Copy Bones"), w)
                        .on_hover_text(lang.text(
                            "复制当前选中骨骼及其子链（Setup 模式下也可用 Ctrl+C）",
                            "Copy selected bone(s) and subtree (Ctrl+C in Setup mode)",
                        ))
                        .clicked()
                    {
                        pending_op = Some(1);
                    }
                }
                _ => {
                    if ui
                        .add_enabled_ui(clip_cnt > 0, |ui| theme::tidy_button(ui, &paste_lbl, w))
                        .inner
                        .on_hover_text(lang.text(
                            "粘贴到当前骨骼下；停留在原骨骼直接粘贴则生成同级副本（Setup 模式下也可用 Ctrl+V）",
                            "Paste under selected bone, or as sibling when staying on source bone (Ctrl+V in Setup)",
                        ))
                        .clicked()
                    {
                        pending_op = Some(2);
                    }
                }
            });
            ui.add_space(4.0);
            theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
                0 => {
                    if ui
                        .add_enabled_ui(can_mirror, |ui| {
                            theme::tidy_button(ui, lang.text("水平镜像复制", "Mirror H"), w)
                        })
                        .inner
                        .on_hover_text(lang.text(
                            "按根骨中线水平镜像复制选中骨骼及整条子链，自动互换左右命名（需选中非根骨）",
                            "Mirror-clone selected non-root bone(s) and subtree horizontally across root X",
                        ))
                        .clicked()
                    {
                        pending_op = Some(3);
                    }
                }
                _ => {
                    if ui
                        .add_enabled_ui(can_mirror, |ui| {
                            theme::tidy_button(ui, lang.text("垂直镜像复制", "Mirror V"), w)
                        })
                        .inner
                        .on_hover_text(lang.text(
                            "按根骨水平线垂直镜像复制选中骨骼及整条子链，自动互换上下命名（需选中非根骨）",
                            "Mirror-clone selected non-root bone(s) and subtree vertically across root Y",
                        ))
                        .clicked()
                    {
                        pending_op = Some(4);
                    }
                }
            });
            ui.add_space(4.0);
            theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
                0 => {
                    if theme::tidy_button(ui, lang.text("水平翻转", "Flip H"), w)
                        .on_hover_text(lang.text(
                            "围绕当前骨骼枢轴按世界水平方向翻转（支持任意角度父骨及 Setup / Animate 双模式）",
                            "Flip selected bone(s) horizontally in world space around pivot",
                        ))
                        .clicked()
                    {
                        pending_op = Some(5);
                    }
                }
                _ => {
                    if theme::tidy_button(ui, lang.text("垂直翻转", "Flip V"), w)
                        .on_hover_text(lang.text(
                            "围绕当前骨骼枢轴按世界垂直方向翻转（支持任意角度父骨及 Setup / Animate 双模式）",
                            "Flip selected bone(s) vertically in world space around pivot",
                        ))
                        .clicked()
                    {
                        pending_op = Some(6);
                    }
                }
            });
            match pending_op {
                Some(1) => { app.copy_selected_bones(); }
                Some(2) => { app.paste_copied_bones(); }
                Some(3) => { app.mirror_selected_bones(FlipAxis::Horizontal); }
                Some(4) => { app.mirror_selected_bones(FlipAxis::Vertical); }
                Some(5) => { app.flip_selected_bones(FlipAxis::Horizontal); }
                Some(6) => { app.flip_selected_bones(FlipAxis::Vertical); }
                _ => {}
            }
        },
    );

    super::control_bone_panel::show_control_bone_panel(app, ui, idx);
}

// 渲染单通道关键帧状态菱形按钮（红=未存脏修改，黄=当前帧有键，灰=无键）
fn channel_key_dot(ui: &mut egui::Ui, app: &SericApp, bone_idx: usize, ch: KeyChannels) -> bool {
    let dirty = app
        .document.dirty_bones
        .get(&bone_idx)
        .is_some_and(|d| (ch.translate && d.translate) || (ch.rotate && d.rotate) || (ch.scale && d.scale) || (ch.shear && d.shear));
    let keyed = app.has_channel_key_near_now(bone_idx, ch);
    let (col, tip) = if dirty {
        (theme::AUTO_KEY_RED, "当前通道有未写入的改动（点击写入单通道关键帧）")
    } else if keyed {
        (theme::KEY_YELLOW, "当前时间已有该通道关键帧（点击删除）")
    } else {
        (theme::palette().text_muted, "当前时间无该通道关键帧（点击写入）")
    };
    ui.add(
        egui::Button::new(egui::RichText::new("◆").size(11.0).color(col))
            .frame(false)
            .min_size(egui::Vec2::new(16.0, 16.0)),
    )
    .on_hover_text(tip)
    .clicked()
}

fn inherit_label(mode: InheritMode, lang: Language) -> &'static str {
    match mode {
        InheritMode::Normal => lang.text("正常继承", "Normal"),
        InheritMode::OnlyTranslation => lang.text("仅继承位移", "Only Translation"),
        InheritMode::NoRotation => lang.text("不继承旋转与镜像", "No Rotation/Reflection"),
        InheritMode::NoScale => lang.text("不继承缩放", "No Scale"),
        InheritMode::NoScaleOrReflection => lang.text("不继承缩放与镜像", "No Scale/Reflection"),
    }
}
