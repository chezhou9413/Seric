// 图像与插槽属性页：仅保留选图、绑定骨骼、渲染混合、贴图、序列帧、链接网格与权重数据表

use crate::app::{EditorMode, SericApp};
use crate::config::keymap::ShortcutAction;
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets;
use crate::ui::theme::{self, bone_weight_color};
use eframe::egui::{self, Color32};
use seric_core::{Attachment, BlendMode, Color, LinkedMeshRef, SequenceConfig};


pub(super) fn show_slot_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;

    // 顶部图像与附件快速选择卡片（新建操作已统一收拢至大纲底部「+ 新建...」）
    theme::sub_panel(ui, lang.text("图像与附件选择", "Image & Attachment Picker"), true, |ui| {
        // 全骨架图像下拉快选
        if !app.document.skeleton.slots.is_empty() {
            let cur_label = app
                .selection.selected_slot
                .and_then(|i| app.document.skeleton.slots.get(i))
                .map(|s| s.name.clone())
                .unwrap_or_else(|| lang.text("点击选择要编辑的图像...", "Select an image slot...").to_string());
            let mut pick_slot: Option<usize> = None;
            egui::ComboBox::from_id_salt("image_tab_slot_picker")
                .width(ui.available_width().max(140.0))
                .selected_text(cur_label)
                .show_ui(ui, |ui| {
                    for (si, s) in app.document.skeleton.slots.iter().enumerate() {
                        if ui.selectable_label(app.selection.selected_slot == Some(si), &s.name).clicked() {
                            pick_slot = Some(si);
                        }
                    }
                });
            if let Some(si) = pick_slot {
                app.select_single_slot(si, true);
            }
        }

        // 当前骨骼挂接的图像快捷标签
        let bone_slots: Vec<(usize, String)> = app
            .document.skeleton
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.bone_index == app.selection.selected_bone)
            .map(|(i, s)| (i, s.name.clone()))
            .collect();
        if !bone_slots.is_empty() {
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(lang.text("当前骨图像:", "On Bone:"))
                        .size(10.5)
                        .color(theme::palette().text_muted),
                );
                for (si, name) in bone_slots.into_iter().take(6) {
                    if ui
                        .selectable_label(app.selection.selected_slot == Some(si), egui::RichText::new(name).size(10.5))
                        .clicked()
                    {
                        app.select_single_slot(si, true);
                    }
                }
            });
        }
    });

    let Some(slot_idx) = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len()) else {
        ui.label(
            egui::RichText::new(lang.text(
                "请在上方下拉框选择图像、在视口直接点击图像，或在大纲底部点「+ 新建...」创建图像/路径/遮罩。",
                "Pick an image above, click one in the viewport, or use '+ New...' at the bottom of Outliner.",
            ))
            .size(11.5)
            .color(theme::palette().text_muted),
        );
        return;
    };

    let mut slot_list_mutated = false;
    theme::sub_panel(ui, lang.text("插槽属性、骨骼绑定与层级", "Slot Properties & Layer"), true, |ui| {
        theme::form_row(ui, lang.text("名称", "Name"), |ui, w| {
            let mut slot_name = app.document.skeleton.slots[slot_idx].name.clone();
            let name_resp = ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut slot_name));
            shared_widgets::record_text_edit_undo(&name_resp, &mut app.document.history, &app.document.skeleton);
            if name_resp.changed() {
                app.document.skeleton.slots[slot_idx].name = slot_name;
            }
        });
        // 原地绑定图像到指定骨骼（自动换算局部坐标，保持世界视觉位置不变）
        let cur_bone = app.document.skeleton.slots[slot_idx].bone_index;
        let cur_bname = app
            .document
            .skeleton
            .bones
            .get(cur_bone)
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "-".to_string());
        let mut rebind_bone: Option<usize> = None;
        theme::form_combo(
            ui,
            ("slot_rebind_bone", slot_idx),
            lang.text("绑定骨骼", "Bind Bone"),
            cur_bname,
            |ui| {
                for (bi, b) in app.document.skeleton.bones.iter().enumerate() {
                    if ui.selectable_label(cur_bone == bi, &b.name).clicked() {
                        rebind_bone = Some(bi);
                    }
                }
            },
        );
        if let Some(bi) = rebind_bone {
            app.rebind_slot_to_bone(slot_idx, bi);
        }
        theme::form_row(ui, lang.text("显隐层级", "Display"), |ui, _| {
            let mut vis = app.document.skeleton.slots[slot_idx].visible;
            if ui.checkbox(&mut vis, lang.text("可见", "Visible")).changed() {
                app.push_history_snapshot();
                app.document.skeleton.slots[slot_idx].visible = vis;
                app.refresh_pose();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if icons::flat_icon_button(ui, Icon::Trash, 13.0, theme::AUTO_KEY_RED, lang.text("删除插槽", "Delete Slot"))
                    .clicked()
                {
                    app.remove_slot(slot_idx);
                    slot_list_mutated = true;
                } else if icons::flat_icon_button(ui, Icon::ArrowDown, 13.0, theme::palette().text_primary, lang.text("下移绘制层级", "Move Down"))
                    .clicked()
                {
                    app.step_slot_draw_order(slot_idx, false);
                    slot_list_mutated = true;
                } else if icons::flat_icon_button(ui, Icon::ArrowUp, 13.0, theme::palette().text_primary, lang.text("上移绘制层级", "Move Up"))
                    .clicked()
                {
                    app.step_slot_draw_order(slot_idx, true);
                    slot_list_mutated = true;
                }
            });
        });
        if slot_list_mutated {
            return;
        }

        let mut s_col = app
            .document.instance
            .slot_states
            .get(slot_idx)
            .map(|s| s.color)
            .unwrap_or(app.document.skeleton.slots[slot_idx].color);
        let mut rgba = [s_col.r, s_col.g, s_col.b, s_col.a];
        theme::form_row(ui, lang.text("插槽色", "Slot Tint"), |ui, _| {
            let col_resp = ui.color_edit_button_rgba_unmultiplied(&mut rgba);
            if app.view.mode == EditorMode::Setup {
                let mut col_undo = shared_widgets::UndoCapture::default();
                col_undo.observe_color(ui, &col_resp);
                col_undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            }
            if col_resp.changed() {
                s_col = Color::new(rgba[0], rgba[1], rgba[2], rgba[3]);
                if app.view.mode == EditorMode::Setup {
                    app.document.skeleton.slots[slot_idx].color = s_col;
                    app.refresh_pose();
                } else {
                    app.upsert_slot_color_keyframe(slot_idx, s_col);
                }
            }
            if app.view.mode == EditorMode::Animate {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let cur_vis = app
                        .document.instance
                        .slot_states
                        .get(slot_idx)
                        .map(|s| s.visible)
                        .unwrap_or(true);
                    if icons::flat_icon_button(
                        ui,
                        if cur_vis { Icon::EyeOpen } else { Icon::EyeClosed },
                        13.0,
                        theme::palette().accent_warm,
                        lang.text("在当前帧切换并写入显隐关键帧", "Toggle & Key Slot Visibility"),
                    )
                    .clicked()
                    {
                        app.upsert_slot_visible_keyframe(slot_idx, !cur_vis);
                    }
                    if icons::flat_icon_button(
                        ui,
                        Icon::Keyframe,
                        13.0,
                        theme::KEY_YELLOW,
                        lang.text("在当前帧打插槽颜色关键帧", "Key Slot Color"),
                    )
                    .clicked()
                    {
                        app.upsert_slot_color_keyframe(slot_idx, s_col);
                    }
                });
            }
        });

        let mut d_col = app
            .document.instance
            .slot_states
            .get(slot_idx)
            .map(|s| s.dark_color)
            .unwrap_or(app.document.skeleton.slots[slot_idx].dark_color);
        let mut dark_rgb = [d_col.r, d_col.g, d_col.b];
        theme::form_row(ui, lang.text("暗部染色", "Dark Tint"), |ui, _| {
            let dark_resp = ui.color_edit_button_rgb(&mut dark_rgb);
            if app.view.mode == EditorMode::Setup {
                let mut dark_undo = shared_widgets::UndoCapture::default();
                dark_undo.observe_color(ui, &dark_resp);
                dark_undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            }
            if dark_resp.changed() {
                d_col = Color::new(dark_rgb[0], dark_rgb[1], dark_rgb[2], 0.0);
                if app.view.mode == EditorMode::Setup {
                    app.document.skeleton.slots[slot_idx].dark_color = d_col;
                    app.refresh_pose();
                } else {
                    app.upsert_slot_dark_color_keyframe(slot_idx, d_col);
                }
            }
            if app.view.mode == EditorMode::Animate {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::flat_icon_button(
                        ui,
                        Icon::Keyframe,
                        13.0,
                        theme::KEY_YELLOW,
                        lang.text("在当前帧打暗部染色关键帧", "Key Dark Tint"),
                    )
                    .clicked()
                    {
                        app.upsert_slot_dark_color_keyframe(slot_idx, d_col);
                    }
                });
            }
        });

        let mut blend = app.document.skeleton.slots[slot_idx].blend_mode;
        theme::form_combo(
            ui,
            ("slot_blend_mode", slot_idx),
            lang.text("混合模式", "Blend"),
            blend_label(blend),
            |ui| {
                for m in [BlendMode::Normal, BlendMode::Additive, BlendMode::Multiply, BlendMode::Screen] {
                    ui.selectable_value(&mut blend, m, blend_label(m));
                }
            },
        );
        if blend != app.document.skeleton.slots[slot_idx].blend_mode {
            app.push_history_snapshot();
            app.document.skeleton.slots[slot_idx].blend_mode = blend;
            app.refresh_pose();
        }

        // 动画模式下支持直接切换并写入插槽附件关键帧（含卸下附件为空帧）
        if app.view.mode == EditorMode::Animate {
            let mut candidate_names: Vec<String> = Vec::new();
            if let Some(a) = &app.document.skeleton.slots[slot_idx].attachment {
                candidate_names.push(a.name().to_string());
            }
            for a in &app.document.skeleton.slots[slot_idx].extra_attachments {
                let n = a.name().to_string();
                if !candidate_names.contains(&n) {
                    candidate_names.push(n);
                }
            }
            let cur_att = app
                .document
                .instance
                .resolve_attachment(&app.document.skeleton, slot_idx)
                .map(|a| a.name().to_string());
            let mut key_att: Option<Option<String>> = None;
            theme::form_combo(
                ui,
                ("slot_att_key", slot_idx),
                lang.text("帧附件", "Key Att"),
                cur_att.as_deref().unwrap_or(lang.text("（空/隐藏）", "(None)")),
                |ui| {
                    if ui.selectable_label(cur_att.is_none(), lang.text("（空/隐藏）", "(None)")).clicked() {
                        key_att = Some(None);
                    }
                    for name in &candidate_names {
                        if ui.selectable_label(cur_att.as_deref() == Some(name.as_str()), name).clicked() {
                            key_att = Some(Some(name.clone()));
                        }
                    }
                },
            );
            if let Some(next_att) = key_att {
                app.upsert_slot_attachment_keyframe(slot_idx, next_att);
            }
        }
    });
    if slot_list_mutated {
        return;
    }

    let tex_list: Vec<(u32, String)> = app
        .document.skeleton
        .textures
        .iter()
        .map(|t| (t.id, format!("{} ({}x{})", t.name, t.width, t.height)))
        .collect();
    let bone_names: Vec<String> = app.document.skeleton.bones.iter().map(|b| b.name.clone()).collect();
    let slot_names: Vec<String> = app.document.skeleton.slots.iter().map(|s| s.name.clone()).collect();
    let other_mesh_sources: Vec<(usize, String, String)> = app
        .document
        .skeleton
        .slots
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != slot_idx)
        .filter_map(|(i, s)| match app.document.attachment(i) {
            Some(Attachment::Mesh(m)) if m.parent_mesh.is_none() => {
                Some((i, s.name.clone(), m.name.clone()))
            }
            _ => None,
        })
        .collect();
    let target_mesh_count = app.target_mesh_slots().len();
    let point_world_readout = app.document.instance.evaluate_point_world(&app.document.skeleton, slot_idx);
    let lang = app.config.language;
    let mut do_create_linked = false;
    let mut pending_path_bezier: Option<bool> = None;
    let mut pending_path_smooth = false;
    let mut pending_path_add_knot = false;
    let mut pending_path_del_knot: Option<usize> = None;
    let mut do_unlink_mesh = false;
    let mut do_sync_linked = false;
    let mut pending_link_to: Option<(usize, String)> = None;
    let mut clear_weights = false;
    let mut pending_mirror_weights: Option<bool> = None;
    let mut pending_mirror_partner = false;
    let mut pending_prune_weights = false;
    let mut pending_weld_weights = false;
    let mut pending_particle_act = super::particle_panel::ParticlePanelActions::default();
    let mut pending_trail_act = super::trail_panel::TrailPanelActions::default();
    let mut pending_vertex_weight: Option<(Vec<usize>, usize, f32, bool)> = None;
    let mut att_changed = false;
    let mut att_undo = shared_widgets::UndoCapture::default();
    let orig_att = app.document.attachment(slot_idx).cloned();
    let mut auto_max_bones = app.mesh.weight_auto_max_bones;
    let mut auto_falloff = app.mesh.weight_auto_falloff;
    let mut weight_mirror_x = app.mesh.weight_mirror_x;
    let ptl_live_count = app.document.instance.active_particle_count(slot_idx);
    let tr_live_points = app.document.instance.active_trail_points(slot_idx);
    let is_playing = app.document.playing;
    let mut ptl_solo_preview = app.view.particle_solo_preview;
    let mut ptl_quick_burst = app.view.particle_quick_burst;
    let ptl_key_toggle = app.config.keymap.label(ShortcutAction::InsertKeyframe);
    let ptl_key_burst = app.config.keymap.label(ShortcutAction::KeyAllChannels);
    let partner_slot_name = app
        .find_symmetric_mesh_slot(slot_idx)
        .and_then(|pi| app.document.skeleton.slots.get(pi).map(|s| s.name.clone()));
    let paint_bone = app.mesh.weight_paint_bone.min(bone_names.len().saturating_sub(1));
    let selected_verts = app.selected_mesh_vertex_list(slot_idx);
    let subdiv_summary_lbl = app.image_subdiv_summary(slot_idx).map(|s| s.label());
    let slot_bone_idx = app.document.skeleton.slots[slot_idx].bone_index;

    if let Some(att) = app.document.attachment_mut(slot_idx) {
        match att {
            Attachment::Region(reg) => {
                theme::sub_panel(ui, lang.text("矩形附件、贴图与序列帧", "Region Attachment"), true, |ui| {
                    let current_tex_name = if reg.texture_id == 0 {
                        lang.text("无（纯色块）", "None (Solid)").to_string()
                    } else {
                        tex_list
                            .iter()
                            .find(|(id, _)| *id == reg.texture_id)
                            .map(|(_, n)| n.clone())
                            .unwrap_or_else(|| format!("Texture #{}", reg.texture_id))
                    };
                    theme::form_combo(
                        ui,
                        ("region_tex_pick", slot_idx),
                        lang.text("绑定贴图", "Texture"),
                        current_tex_name,
                        |ui| {
                            if ui.selectable_value(&mut reg.texture_id, 0, lang.text("无（纯色块）", "None (Solid)")).changed() {
                                att_undo.observe_discrete(true);
                                att_changed = true;
                            }
                            for (id, label) in &tex_list {
                                if ui.selectable_value(&mut reg.texture_id, *id, label).changed() {
                                    att_undo.observe_discrete(true);
                                    att_changed = true;
                                }
                            }
                        },
                    );

                    let mut rgba = [reg.color.r, reg.color.g, reg.color.b, reg.color.a];
                    theme::form_row(ui, lang.text("染色", "Color"), |ui, _| {
                        let c_resp = ui.color_edit_button_rgba_unmultiplied(&mut rgba);
                        if att_undo.observe_color(ui, &c_resp) {
                            reg.color = Color::new(rgba[0], rgba[1], rgba[2], rgba[3]);
                            att_changed = true;
                        }
                    });

                    let (rx, ry) = theme::axis_pair_drag_value(
                        ui,
                        lang.text("偏移", "Offset"),
                        &mut reg.x,
                        &mut reg.y,
                        0.5,
                        "",
                        theme::AXIS_X,
                        theme::AXIS_Y,
                    );
                    let rrot = theme::axis_drag_value(ui, lang.text("旋转", "Rot"), theme::AXIS_ROT, &mut reg.rotation, 0.5, "°");
                    let (rw, rh) = theme::axis_pair_drag_value(
                        ui,
                        lang.text("尺寸", "Size"),
                        &mut reg.width,
                        &mut reg.height,
                        1.0,
                        "",
                        theme::AXIS_X,
                        theme::AXIS_Y,
                    );
                    att_changed |= att_undo.observe_drag(&rx)
                        | att_undo.observe_drag(&ry)
                        | att_undo.observe_drag(&rrot)
                        | att_undo.observe_drag(&rw)
                        | att_undo.observe_drag(&rh);
                    reg.width = reg.width.max(1.0);
                    reg.height = reg.height.max(1.0);

                    let mut use_seq = reg.sequence.is_some();
                    if ui.checkbox(&mut use_seq, lang.text("启用序列帧轮播 (Sequence)", "Enable Sequence")).changed() {
                        reg.sequence = use_seq.then_some(SequenceConfig {
                            cols: 4,
                            rows: 1,
                            frame_count: 4,
                            fps: 12.0,
                        });
                        att_undo.observe_discrete(true);
                        att_changed = true;
                    }
                    if let Some(seq) = reg.sequence.as_mut() {
                        ui.horizontal(|ui| {
                            ui.label("列");
                            let rc = ui.add(egui::DragValue::new(&mut seq.cols).range(1..=32));
                            ui.label("行");
                            let rr = ui.add(egui::DragValue::new(&mut seq.rows).range(1..=32));
                            ui.label("FPS");
                            let rf = ui.add(egui::DragValue::new(&mut seq.fps).range(1.0..=60.0));
                            att_changed |= att_undo.observe_drag(&rc)
                                | att_undo.observe_drag(&rr)
                                | att_undo.observe_drag(&rf);
                        });
                        seq.frame_count = (seq.cols * seq.rows).max(1);
                    }
                });
            }
            Attachment::Mesh(mesh) => {
                theme::sub_panel(ui, lang.text("网格属性与链接 (Mesh Data)", "Mesh Data & Links"), true, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} | {}: {}",
                            subdiv_summary_lbl
                                .as_deref()
                                .unwrap_or("-"),
                            lang.text("权重", "Weights"),
                            if mesh.weights.is_empty() { lang.text("刚性", "Rigid") } else { lang.text("已绑定权重", "Weighted") }
                        ))
                        .size(11.5)
                        .color(theme::ink_color(Color32::from_rgb(108, 232, 198))),
                    );
                    let mut rgba = [mesh.color.r, mesh.color.g, mesh.color.b, mesh.color.a];
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(lang.text("染色", "Color")).color(theme::palette().text_muted));
                        let c_resp = ui.color_edit_button_rgba_unmultiplied(&mut rgba);
                        if att_undo.observe_color(ui, &c_resp) {
                            mesh.color = Color::new(rgba[0], rgba[1], rgba[2], rgba[3]);
                            att_changed = true;
                        }
                    });

                    ui.separator();
                    // 跨插槽链接网格同步控制
                    if let Some(lm) = mesh.parent_mesh.as_mut() {
                        let src_slot_lbl = slot_names.get(lm.slot_index).map(String::as_str).unwrap_or("?");
                        ui.colored_label(
                            theme::ink_color(Color32::from_rgb(76, 224, 212)),
                            egui::RichText::new(format!(
                                "{} {} / {}",
                                lang.text("链接源网格:", "Linked To:"),
                                src_slot_lbl,
                                lm.attachment_name
                            ))
                            .size(11.0),
                        );
                        let inh_changed = ui
                            .checkbox(&mut lm.inherit_deform, lang.text("同步继承源网格变形帧", "Inherit Source Deform"))
                            .changed();
                        att_changed |= att_undo.observe_discrete(inh_changed);
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button(lang.text("立即同步拓扑与权重", "Sync Now")).clicked() {
                                do_sync_linked = true;
                            }
                            if ui.small_button(lang.text("解除链接", "Unlink")).clicked() {
                                do_unlink_mesh = true;
                            }
                        });
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button(lang.text("+ 创建链接网格副本", "+ Create Linked Mesh")).clicked() {
                                do_create_linked = true;
                            }
                            if !other_mesh_sources.is_empty() {
                                egui::ComboBox::from_id_salt(("link_mesh_to", slot_idx))
                                    .selected_text(lang.text("链接到已有网格...", "Link to Existing..."))
                                    .show_ui(ui, |ui| {
                                        for (src_si, src_slot, src_att) in &other_mesh_sources {
                                            if ui.selectable_label(false, format!("{src_slot} ({src_att})")).clicked() {
                                                pending_link_to = Some((*src_si, src_att.clone()));
                                            }
                                        }
                                    });
                            }
                        });
                    }
                });

                theme::sub_panel(ui, lang.text("权重参数与顶点明细 (Weight Data)", "Weight Data"), true, |ui| {
                    if target_mesh_count > 1 {
                        ui.colored_label(
                            theme::ink_color(Color32::from_rgb(76, 224, 212)),
                            egui::RichText::new(format!(
                                "已多选 {target_mesh_count} 个网格：权重工具将同步生效"
                            ))
                            .size(11.0),
                        );
                    }
                    theme::form_pair_row(
                        ui,
                        lang.text("最多骨数", "Max Bones"),
                        |ui, w| {
                            ui.add_sized([w, theme::form_row_height()], egui::DragValue::new(&mut auto_max_bones).range(1..=4));
                        },
                        lang.text("距离衰减", "Falloff"),
                        |ui, w| {
                            ui.add_sized(
                                [w, theme::form_row_height()],
                                egui::DragValue::new(&mut auto_falloff).range(1.0..=5.0).speed(0.1).max_decimals(1),
                            );
                        },
                    );
                    if !mesh.weights.is_empty() {
                        ui.add_space(3.0);
                        let w = ui.available_width();
                        if theme::tidy_button(ui, lang.text("恢复刚性绑定", "Restore Rigid Binding"), w).clicked() {
                            clear_weights = true;
                        }
                    }
                    ui.separator();
                    ui.checkbox(
                        &mut weight_mirror_x,
                        lang.text("镜像笔刷 (X 对称实时绘制)", "Mirror Brush (Live X Symmetry)"),
                    )
                    .on_hover_text(lang.text(
                        "开启后，权重笔刷沿 X = 0 同步绘制对侧顶点并自动配对左右骨骼",
                        "Paint mirrored weights across X = 0 with automatic L/R bone pairing",
                    ));
                    ui.add_space(3.0);
                    theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
                        0 => {
                            if theme::tidy_button(ui, lang.text("左 → 右镜像", "Mirror L → R"), w)
                                .on_hover_text(lang.text("按 X = 0 将左侧蒙皮权重对称镜像到右侧", "Mirror weights from left to right across X = 0"))
                                .clicked()
                            {
                                pending_mirror_weights = Some(true);
                            }
                        }
                        _ => {
                            if theme::tidy_button(ui, lang.text("右 → 左镜像", "Mirror R → L"), w)
                                .on_hover_text(lang.text("按 X = 0 将右侧蒙皮权重对称镜像到左侧", "Mirror weights from right to left across X = 0"))
                                .clicked()
                            {
                                pending_mirror_weights = Some(false);
                            }
                        }
                    });
                    ui.add_space(4.0);
                    theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
                        0 => {
                            if theme::tidy_button(ui, lang.text("修剪碎权重", "Prune Weights"), w).clicked() {
                                pending_prune_weights = true;
                            }
                        }
                        _ => {
                            if theme::tidy_button(ui, lang.text("缝合接缝", "Weld Seam"), w).clicked() {
                                pending_weld_weights = true;
                            }
                        }
                    });
                    if let Some(pname) = &partner_slot_name {
                        ui.add_space(4.0);
                        let lbl = format!("{} → {pname}", lang.text("跨网格镜像到", "Mirror →"));
                        let w = ui.available_width();
                        if theme::tidy_button(ui, &lbl, w)
                            .on_hover_text(lang.text("将当前网格权重跨插槽对称镜像到配对网格", "Mirror weights across to symmetric partner mesh"))
                            .clicked()
                        {
                            pending_mirror_partner = true;
                        }
                    }

                    // 单顶点完整影响骨骼明细表（定宽骨名列 + 统一滑杆对齐）
                    if selected_verts.len() == 1 {
                        ui.separator();
                        let vi = selected_verts[0];
                        ui.label(
                            egui::RichText::new(format!("{} #{vi}", lang.text("顶点影响骨骼明细", "Vertex Influences")))
                                .size(11.0)
                                .strong(),
                        );
                        if let Some(list) = mesh.weights.get(vi) && !list.is_empty() {
                            let row_h = theme::form_row_height();
                            for bw in list {
                                let bname = bone_names.get(bw.bone_index).map(String::as_str).unwrap_or("-");
                                let mut pct = (bw.weight * 100.0).round();
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    ui.colored_label(bone_weight_color(bw.bone_index), "●");
                                    ui.add_sized(
                                        [68.0, row_h],
                                        egui::Label::new(egui::RichText::new(bname).size(11.0)).truncate(),
                                    )
                                    .on_hover_text(bname);
                                    let sw = (ui.available_width() - 48.0).max(40.0);
                                    ui.spacing_mut().slider_width = sw;
                                    let w_resp = ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%"));
                                    if att_undo.observe_drag(&w_resp) {
                                        pending_vertex_weight = Some((vec![vi], bw.bone_index, (pct / 100.0).clamp(0.0, 1.0), false));
                                    }
                                });
                            }
                        } else {
                            let s_name = bone_names.get(slot_bone_idx).map(String::as_str).unwrap_or("-");
                            ui.label(
                                egui::RichText::new(format!("{} (100% {s_name})", lang.text("刚性绑定", "Rigid")))
                                    .size(11.0)
                                    .color(theme::palette().text_muted),
                            );
                        }
                        let already_bound = mesh
                            .weights
                            .get(vi)
                            .is_some_and(|l| l.iter().any(|bw| bw.bone_index == paint_bone));
                        if !already_bound
                            && ui
                                .small_button(lang.text("+ 添加当前目标骨到此顶点", "+ Add Target Bone"))
                                .clicked()
                        {
                            pending_vertex_weight = Some((vec![vi], paint_bone, 0.5, true));
                        }
                    }
                });
            }
            Attachment::Clipping(clip) => {
                theme::sub_panel(ui, lang.text("多边形裁剪遮罩 (Clipping)", "Clipping Mask"), true, |ui| {
                    let inv_changed = ui
                        .checkbox(&mut clip.inverted, lang.text("反向裁剪（挖空多边形内部）", "Inverted Clipping (Cutout)"))
                        .changed();
                    att_changed |= att_undo.observe_discrete(inv_changed);
                    let end_label = clip
                        .end_slot
                        .and_then(|ei| slot_names.get(ei))
                        .map(String::as_str)
                        .unwrap_or(lang.text("裁剪至最顶层", "Clip To Top"));
                    theme::form_combo(
                        ui,
                        ("clip_end_slot", slot_idx),
                        lang.text("结束插槽", "End Slot"),
                        end_label,
                        |ui| {
                            if ui.selectable_value(&mut clip.end_slot, None, lang.text("裁剪至最顶层", "Clip To Top")).changed() {
                                att_undo.observe_discrete(true);
                                att_changed = true;
                            }
                            for (si, sn) in slot_names.iter().enumerate() {
                                if ui.selectable_value(&mut clip.end_slot, Some(si), sn).changed() {
                                    att_undo.observe_discrete(true);
                                    att_changed = true;
                                }
                            }
                        },
                    );
                    ui.label(
                        egui::RichText::new(format!("{} 个遮罩顶点", clip.polygon.len()))
                            .size(11.5)
                            .color(theme::palette().text_muted),
                    );
                    att_changed |= shared_widgets::polygon_vertices_editor_ui(
                        ui,
                        &mut clip.polygon,
                        &mut clip.weights,
                        lang,
                        &mut att_undo,
                    );
                });
            }
            Attachment::BoundingBox(bbox) => {
                theme::sub_panel(ui, lang.text("碰撞框附件 (BoundingBox)", "Bounding Box"), true, |ui| {
                    let mut rgba = [bbox.color.r, bbox.color.g, bbox.color.b, bbox.color.a];
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(lang.text("标识色", "Color")).color(theme::palette().text_muted));
                        let c_resp = ui.color_edit_button_rgba_unmultiplied(&mut rgba);
                        if att_undo.observe_color(ui, &c_resp) {
                            bbox.color = Color::new(rgba[0], rgba[1], rgba[2], rgba[3]);
                            att_changed = true;
                        }
                    });
                    ui.label(
                        egui::RichText::new(format!("{} 个多边形顶点（支持运行时命中检测）", bbox.polygon.len()))
                            .size(11.0)
                            .color(theme::palette().text_muted),
                    );
                    att_changed |= shared_widgets::polygon_vertices_editor_ui(
                        ui,
                        &mut bbox.polygon,
                        &mut bbox.weights,
                        lang,
                        &mut att_undo,
                    );
                });
            }
            Attachment::Point(pt) => {
                theme::sub_panel(ui, lang.text("挂点附件 (Point)", "Point Attachment"), true, |ui| {
                    let mut rgba = [pt.color.r, pt.color.g, pt.color.b, pt.color.a];
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(lang.text("标识色", "Color")).color(theme::palette().text_muted));
                        let c_resp = ui.color_edit_button_rgba_unmultiplied(&mut rgba);
                        if att_undo.observe_color(ui, &c_resp) {
                            pt.color = Color::new(rgba[0], rgba[1], rgba[2], rgba[3]);
                            att_changed = true;
                        }
                    });
                    let rx = theme::axis_drag_value(ui, lang.text("局部 X", "Local X"), theme::AXIS_X, &mut pt.x, 0.5, "");
                    let ry = theme::axis_drag_value(ui, lang.text("局部 Y", "Local Y"), theme::AXIS_Y, &mut pt.y, 0.5, "");
                    let rrot = theme::axis_drag_value(ui, lang.text("朝向角", "Rot"), theme::AXIS_ROT, &mut pt.rotation, 1.0, "°");
                    att_changed |= att_undo.observe_drag(&rx)
                        | att_undo.observe_drag(&ry)
                        | att_undo.observe_drag(&rrot);
                    if let Some((wp, wrot)) = point_world_readout {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} ({:.1}, {:.1})  {:.1}°",
                                lang.text("世界坐标:", "World:"),
                                wp.x, wp.y, wrot
                            ))
                            .size(11.0)
                            .color(theme::palette().text_muted),
                        );
                    }
                });
            }
            Attachment::Particle(ptl) => {
                let ptl_ctx = super::particle_panel::ParticlePanelContext {
                    live_count: ptl_live_count,
                    playing: is_playing,
                    solo_preview: &mut ptl_solo_preview,
                    quick_burst: &mut ptl_quick_burst,
                    key_toggle_shortcut: ptl_key_toggle.clone(),
                    key_burst_shortcut: ptl_key_burst.clone(),
                };
                pending_particle_act = super::particle_panel::show_particle_inspector(
                    ui,
                    ptl,
                    &tex_list,
                    lang,
                    &mut att_undo,
                    ptl_ctx,
                );
                att_changed |= pending_particle_act.changed;
            }
            Attachment::Trail(tr) => {
                let tr_ctx = super::trail_panel::TrailPanelContext {
                    live_points: tr_live_points,
                    key_toggle_shortcut: ptl_key_toggle.clone(),
                };
                pending_trail_act = super::trail_panel::show_trail_inspector(
                    ui,
                    tr,
                    &tex_list,
                    lang,
                    &mut att_undo,
                    tr_ctx,
                );
                att_changed |= pending_trail_act.changed;
            }
            Attachment::Path(path) => {
                theme::sub_panel(ui, lang.text("路径附件 (Path)", "Path Attachment"), true, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut bezier = path.is_bezier;
                        if ui
                            .checkbox(&mut bezier, lang.text("三次贝塞尔曲线", "Cubic Bezier"))
                            .on_hover_text(lang.text(
                                "按标准三次贝塞尔每 3 点 [入柄, 锚点, 出柄] 存储，视口可直接拖拽切线手柄",
                                "Cubic Bezier [in, anchor, out] with interactive viewport handles",
                            ))
                            .changed()
                        {
                            pending_path_bezier = Some(bezier);
                        }
                        let closed_changed = ui
                            .checkbox(&mut path.closed, lang.text("闭合路径", "Closed"))
                            .changed();
                        att_changed |= att_undo.observe_discrete(closed_changed);
                    });

                    let valid_bezier = crate::app::path_ops::is_valid_bezier_path(path);
                    if valid_bezier {
                        let knots = path.points.len() / 3;
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .small_button(lang.text("自动平滑切线", "Auto Smooth"))
                                .clicked()
                            {
                                pending_path_smooth = true;
                            }
                            if ui
                                .small_button(lang.text("+ 追加节点", "+ Add Knot"))
                                .clicked()
                            {
                                pending_path_add_knot = true;
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {knots}",
                                    lang.text("锚点数:", "Knots:")
                                ))
                                .size(10.5)
                                .color(theme::palette().text_muted),
                            );
                        });
                        ui.label(
                            egui::RichText::new(lang.text(
                                "视口：拖锚点联动手柄 · 拖柄对齐切线（Shift 对称 / Alt 折角）· Alt+点曲线插点",
                                "Viewport: Drag anchor/handles (Shift sym / Alt break) · Alt+click curve to insert",
                            ))
                            .size(10.0)
                            .color(theme::palette().text_muted),
                        );
                        ui.add_space(4.0);
                        for k in 0..knots {
                            let in_i = k * 3;
                            let an_i = k * 3 + 1;
                            let out_i = k * 3 + 2;
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("K{k}"))
                                        .strong()
                                        .color(theme::ink_color(Color32::from_rgb(80, 225, 175))),
                                );
                                let rx = ui.add(egui::DragValue::new(&mut path.points[an_i].x).speed(1.0).prefix("X:"));
                                let ry = ui.add(egui::DragValue::new(&mut path.points[an_i].y).speed(1.0).prefix("Y:"));
                                att_changed |= att_undo.observe_drag(&rx) | att_undo.observe_drag(&ry);
                                if knots > 2
                                    && ui
                                        .small_button("×")
                                        .on_hover_text(lang.text("删除此贝塞尔节点", "Delete knot"))
                                        .clicked()
                                {
                                    pending_path_del_knot = Some(k);
                                }
                            });
                            if path.closed || k > 0 {
                                ui.horizontal(|ui| {
                                    ui.add_space(14.0);
                                    ui.label(
                                        egui::RichText::new(lang.text("入柄", "In"))
                                            .size(10.0)
                                            .color(theme::palette().text_muted),
                                    );
                                    let rx = ui.add(egui::DragValue::new(&mut path.points[in_i].x).speed(1.0));
                                    let ry = ui.add(egui::DragValue::new(&mut path.points[in_i].y).speed(1.0));
                                    att_changed |= att_undo.observe_drag(&rx) | att_undo.observe_drag(&ry);
                                });
                            }
                            if path.closed || k + 1 < knots {
                                ui.horizontal(|ui| {
                                    ui.add_space(14.0);
                                    ui.label(
                                        egui::RichText::new(lang.text("出柄", "Out"))
                                            .size(10.0)
                                            .color(theme::palette().text_muted),
                                    );
                                    let rx = ui.add(egui::DragValue::new(&mut path.points[out_i].x).speed(1.0));
                                    let ry = ui.add(egui::DragValue::new(&mut path.points[out_i].y).speed(1.0));
                                    att_changed |= att_undo.observe_drag(&rx) | att_undo.observe_drag(&ry);
                                });
                            }
                        }
                    } else {
                        for (pi, pt) in path.points.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("P{pi}"));
                                let rx = ui.add(egui::DragValue::new(&mut pt.x).speed(1.0));
                                let ry = ui.add(egui::DragValue::new(&mut pt.y).speed(1.0));
                                att_changed |= att_undo.observe_drag(&rx) | att_undo.observe_drag(&ry);
                            });
                        }
                    }
                });
            }
        }
    }

    if att_undo.needs_before_snapshot()
        && let Some(prev_att) = orig_att
    {
        let edited_att = app
            .document
            .attachment_mut(slot_idx)
            .map(|cur| std::mem::replace(cur, prev_att));
        att_undo.apply(ui, &mut app.document.history, &app.document.skeleton);
        if let Some(edited) = edited_att
            && let Some(cur) = app.document.attachment_mut(slot_idx)
        {
            *cur = edited;
        }
    } else {
        att_undo.finish(ui, &mut app.document.history);
    }

    app.mesh.weight_auto_max_bones = auto_max_bones;
    app.mesh.weight_auto_falloff = auto_falloff;
    app.mesh.weight_mirror_x = weight_mirror_x;
    app.view.particle_solo_preview = ptl_solo_preview;
    app.view.particle_quick_burst = ptl_quick_burst;

    if pending_particle_act.changed {
        app.tutorial.push_event("particle_modified");
    }
    if pending_trail_act.changed {
        app.tutorial.push_event("trail_modified");
    }
    for (target, rect) in [
        ("preset_glow_dust", pending_particle_act.glow_dust_rect),
        ("preset_energy_arc", pending_trail_act.energy_arc_rect),
        ("property_particle_stop", pending_particle_act.stop_rect),
        ("property_particle_burst", pending_particle_act.burst_rect),
        ("property_trail_start", pending_trail_act.start_rect),
        ("property_trail_cut", pending_trail_act.cut_rect),
    ] {
        if let Some(rect) = rect {
            app.record_tutorial_target(target, rect);
        }
    }
    if let Some(r) = pending_particle_act.presets_rect {
        app.record_tutorial_target("panel_particle_presets", r);
    }
    if let Some(r) = pending_particle_act.key_buttons_rect {
        app.record_tutorial_target("btn_particle_keys", r);
    }
    if let Some(r) = pending_trail_act.presets_rect {
        app.record_tutorial_target("panel_trail_presets", r);
    }
    if let Some(r) = pending_trail_act.key_buttons_rect {
        app.record_tutorial_target("btn_trail_keys", r);
    }
    if let Some(preset) = pending_particle_act.applied_preset
        && let Some(slot) = app.document.skeleton.slots.get_mut(slot_idx)
    {
        slot.blend_mode = preset.recommended_blend();
        if preset == seric_core::ParticlePreset::GlowDust {
            app.tutorial.push_event("particle_glow_dust_applied");
        }
    }
    let need_paused_sim_reset = pending_particle_act.changed
        && !app.document.playing
        && !app.view.particle_solo_preview
        && matches!(
            app.document.attachment(slot_idx),
            Some(Attachment::Particle(p)) if p.world_space && p.prewarm
        );
    if pending_particle_act.reset_sim || need_paused_sim_reset {
        app.reset_particle_sim(slot_idx);
    }
    if let Some(preset) = pending_trail_act.applied_preset
        && let Some(slot) = app.document.skeleton.slots.get_mut(slot_idx)
    {
        slot.blend_mode = match preset {
            seric_core::TrailPreset::SilkRibbon => BlendMode::Normal,
            _ => BlendMode::Additive,
        };
        if preset == seric_core::TrailPreset::EnergyArc {
            app.tutorial.push_event("trail_energy_arc_applied");
        }
    }
    if pending_trail_act.reset_sim {
        app.reset_trail_sim(slot_idx);
    }
    if let Some(active) = pending_trail_act.key_active {
        app.key_trail_active_at_playhead(slot_idx, active);
    } else if let Some(rate) = pending_particle_act.key_rate {
        app.key_particle_rate_at_playhead(slot_idx, rate);
    } else if let Some(burst) = pending_particle_act.key_burst {
        app.key_particle_burst_at_playhead(slot_idx, burst);
    } else if do_create_linked {
        app.create_linked_mesh_from_selected();
    } else if do_unlink_mesh {
        app.unlink_selected_mesh();
    } else if let Some((src_si, src_att)) = pending_link_to {
        app.push_history_snapshot();
        if let Some(Attachment::Mesh(mesh)) = app.document.attachment_mut(slot_idx) {
            mesh.parent_mesh = Some(LinkedMeshRef {
                skin: None,
                slot_index: src_si,
                attachment_name: src_att,
                inherit_deform: true,
            });
        }
        app.document.skeleton.sync_linked_meshes();
        app.refresh_pose();
        app.status_message = "已同步链接网格拓扑与权重".to_string();
    } else if do_sync_linked {
        app.push_history_snapshot();
        app.document.skeleton.sync_linked_meshes();
        app.refresh_pose();
        app.status_message = "已同步链接网格拓扑与权重".to_string();
    } else if clear_weights {
        app.clear_selected_mesh_weights();
    } else if let Some(l2r) = pending_mirror_weights {
        app.mirror_selected_mesh_weights(slot_idx, l2r);
    } else if pending_mirror_partner {
        app.mirror_selected_mesh_weights_to_partner(slot_idx);
    } else if pending_prune_weights {
        app.prune_selected_mesh_weights(slot_idx);
    } else if pending_weld_weights {
        app.weld_selected_mesh_seam_weights(slot_idx);
    } else if let Some((verts, b_idx, new_w, rec_undo)) = pending_vertex_weight {
        app.set_vertices_bone_weight(slot_idx, &verts, b_idx, new_w, rec_undo);
    } else if let Some(enable) = pending_path_bezier {
        app.set_path_bezier_mode(slot_idx, enable);
    } else if pending_path_smooth {
        app.smooth_path_bezier_handles(slot_idx);
    } else if pending_path_add_knot {
        let last_world = app
            .special_attachment_world_points(slot_idx)
            .and_then(|pts| {
                let n = pts.len();
                if n >= 6 && n % 3 == 0 {
                    let last = pts[n - 2];
                    let prev = pts[n - 5];
                    let dx = (last.x - prev.x).clamp(-120.0, 120.0);
                    let dy = (last.y - prev.y).clamp(-120.0, 120.0);
                    Some(seric_core::Vec2::new(
                        last.x + if dx.abs() < 10.0 { 70.0 } else { dx * 0.65 },
                        last.y + dy * 0.35,
                    ))
                } else {
                    None
                }
            })
            .unwrap_or(seric_core::Vec2::new(90.0, 0.0));
        app.insert_bezier_path_knot(slot_idx, None, last_world);
    } else if let Some(k) = pending_path_del_knot {
        app.remove_bezier_path_knot(slot_idx, k);
    } else if att_changed {
        app.refresh_pose();
    }
}



fn blend_label(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "正常 Normal",
        BlendMode::Additive => "叠加发光 Additive",
        BlendMode::Multiply => "正片叠底 Multiply",
        BlendMode::Screen => "滤色 Screen",
    }
}
