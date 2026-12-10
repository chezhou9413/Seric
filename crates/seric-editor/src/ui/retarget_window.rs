// 跨骨架动作重定向工具窗口：支持从多骨架对照或磁盘工程导入动画，自动语义映射骨骼与身高比例补偿

use crate::app::{SericApp, WorkMode};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use seric_core::{
    RetargetBonePair, RetargetOptions, SkeletonData, auto_map_retarget_bones,
    estimate_height_ratio, retarget_animation,
};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

// 动作重定向窗口临时状态
#[derive(Clone, Default)]
pub(crate) struct RetargetWindowState {
    // 选中的源骨架来源：None = 从磁盘载入的外部骨架，Some(i) = 场景副骨架索引 i
    scene_source_idx: Option<usize>,
    disk_skeleton: Option<SkeletonData>,
    //骨名与父子关系决定映射，装配姿态或文档修订变化时单独更新身高比。
    mapping_signature: Option<u64>,
    revisions: Option<(u64, u64, u64, u64)>,
    height_ratio: f32,
    pairs: Vec<RetargetBonePair>,
    selected_anims: HashSet<usize>,
    only_mapped: bool,
    options: RetargetOptions,
    use_custom_scale: bool,
    custom_scale_val: f32,
    load_error: Option<String>,
}

impl RetargetWindowState {
    //教程用这组选区核对右栏当前显示的动作数量。
    pub(crate) fn only_first_clip_selected(&self) -> bool {
        self.scene_source_idx == Some(0) && self.selected_anims.len() == 1 && self.selected_anims.contains(&0)
    }

    //显式更换动作来源时重新选择动画和匹配骨骼。
    fn select_source(&mut self, index: Option<usize>) {
        self.scene_source_idx = index;
        self.revisions = None;
        self.mapping_signature = None;
    }
}

// 从磁盘读取外部源骨架（支持 .seric / .json / .srb）
fn load_source_skeleton_from_disk(path: &std::path::Path) -> Result<SkeletonData, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "seric" {
        let bytes = std::fs::read(path).map_err(|e| format!("读取 .seric 失败: {e}"))?;
        if seric_pipeline::single_file::is_single_file_bundle(&bytes) {
            let bundle = seric_pipeline::single_file::Bundle::parse(&bytes)?;
            let json_bytes = bundle.project_json()?;
            let raw = std::str::from_utf8(json_bytes).map_err(|e| format!("工程 JSON 非有效 UTF-8: {e}"))?;
            seric_core::from_json_str(raw)
        } else {
            let raw = std::str::from_utf8(&bytes).map_err(|e| format!("读取工程 JSON 失败: {e}"))?;
            seric_core::from_json_str(raw)
        }
    } else if ext == "srb" {
        let bytes = std::fs::read(path).map_err(|e| format!("读取 .srb 失败: {e}"))?;
        seric_core::decode_srb(&bytes)
    } else {
        let raw = std::fs::read_to_string(path).map_err(|e| format!("读取工程 JSON 失败: {e}"))?;
        seric_core::from_json_str(&raw)
    }
}

// 渲染「跨骨架动作重定向」浮窗内容
pub fn show_retarget_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let mut st = std::mem::take(&mut app.panels.retarget);
    if st.custom_scale_val <= 0.01 {
        st.custom_scale_val = 1.0;
    }

    // 若多骨架场景里有对照骨架且尚未选定源，自动默认选中第 0 个对照骨架
    if st.disk_skeleton.is_none()
        && st.scene_source_idx.is_none()
        && !app.scene.secondary.is_empty()
    {
        st.select_source(Some(0));
    }
    if let Some(si) = st.scene_source_idx
        && si >= app.scene.secondary.len()
    {
        st.select_source((!app.scene.secondary.is_empty()).then_some(0));
    }

    // 1. 源骨架选择卡片
    theme::sub_panel(ui, lang.text("源骨架与身高比例", "Source Skeleton & Height Ratio"), true, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let cur_src_lbl = if let Some(si) = st.scene_source_idx
                && let Some(sec) = app.scene.secondary.get(si)
            {
                format!("{} · {}", lang.text("场景对照", "Scene"), sec.document.skeleton.name)
            } else if let Some(ref sk) = st.disk_skeleton {
                format!("{} · {}", lang.text("外部工程", "File"), sk.name)
            } else {
                lang.text("请选择源骨架...", "Select source skeleton...").to_string()
            };
            let btn_w = 152.0_f32;
            let combo_w = (ui.available_width() - btn_w - 8.0).max(120.0);
            let source = egui::ComboBox::from_id_salt("retarget_source_combo")
                .width(combo_w)
                .selected_text(cur_src_lbl)
                .show_ui(ui, |ui| {
                    for (i, sec) in app.scene.secondary.iter().enumerate() {
                        let lbl = format!(
                            "{} · {} ({}骨 / {}动作)",
                            lang.text("场景对照", "Scene"),
                            sec.document.skeleton.name,
                            sec.document.skeleton.bones.len(),
                            sec.document.skeleton.animations.len(),
                        );
                        if ui.selectable_label(st.scene_source_idx == Some(i), lbl).clicked() {
                            st.select_source(Some(i));
                        }
                    }
                    if let Some(ref sk) = st.disk_skeleton {
                        let lbl = format!(
                            "{} · {} ({}骨 / {}动作)",
                            lang.text("外部工程", "File"),
                            sk.name,
                            sk.bones.len(),
                            sk.animations.len(),
                        );
                        if ui.selectable_label(st.scene_source_idx.is_none(), lbl).clicked() {
                            st.select_source(None);
                        }
                    }
                });
            if st.scene_source_idx != Some(0) {
                app.tutorial.record_menu_item_target("retarget_choose_clip", source.response.rect.intersect(ui.clip_rect()));
            }
            if theme::tidy_button(ui, lang.text("从磁盘导入源工程...", "Load Source File..."), btn_w).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Seric Skeleton", &["seric", "json", "srb"])
                    .pick_file()
            {
                match load_source_skeleton_from_disk(&path) {
                    Ok(sk) => {
                        st.disk_skeleton = Some(sk);
                        st.select_source(None);
                        st.load_error = None;
                    }
                    Err(err) => {
                        st.load_error = Some(err);
                    }
                }
            }
        });

        if let Some(ref err) = st.load_error {
            ui.add_space(3.0);
            ui.colored_label(theme::AUTO_KEY_RED, err);
        }
    });

    // 解析当前选定的源骨架
    let src_skel = if let Some(si) = st.scene_source_idx {
        app.scene.secondary.get(si).map(|s| &s.document.skeleton)
    } else {
        st.disk_skeleton.as_ref()
    };

    let Some(src) = src_skel else {
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(pal.bg_subpanel)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    svg_icons::svg_inline(ui, SvgIcon::Retarget, 30.0, pal.accent_primary);
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(lang.text(
                            "请先从磁盘导入源角色工程，或在右侧大纲「多骨架场景」里导入对照骨架。",
                            "Load a source project file above or add a secondary skeleton in Outliner Scene Skeletons.",
                        ))
                        .size(12.0)
                        .color(pal.text_muted),
                    );
                });
            });
        app.panels.retarget = st;
        return;
    };

    let dst = &app.document.skeleton;
    let source_revision = st.scene_source_idx.map_or(0, |i| app.scene.secondary[i].document.history.revision());
    let revisions = (src.topology_revision, source_revision, dst.topology_revision, app.document.history.revision());
    if st.revisions != Some(revisions) {
        let mut signature = DefaultHasher::new();
        for skeleton in [src, dst] {
            skeleton.bones.len().hash(&mut signature);
            for bone in &skeleton.bones {
                bone.name.hash(&mut signature);
                bone.parent.hash(&mut signature);
            }
        }
        let signature = signature.finish();
        if st.mapping_signature != Some(signature) {
            st.pairs = auto_map_retarget_bones(src, dst);
            st.selected_anims = (0..src.animations.len()).collect();
            st.mapping_signature = Some(signature);
        }
        st.selected_anims.retain(|&i| i < src.animations.len());
        st.height_ratio = estimate_height_ratio(src, dst, &st.pairs);
        st.revisions = Some(revisions);
    }

    let auto_ratio = st.height_ratio;
    let mapped_count = st.pairs.len();

    ui.add_space(4.0);
    // 概要对比条
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "{}「{}」({}骨) → {}「{}」({}骨) · {} {:.2}x",
                lang.text("源", "Src"),
                src.name,
                src.bones.len(),
                lang.text("目标", "Dst"),
                dst.name,
                dst.bones.len(),
                lang.text("估算身高比", "Height Ratio"),
                auto_ratio,
            ))
            .size(11.0)
            .color(pal.accent_primary),
        );
    });

    ui.add_space(4.0);
    let total_w = ui.available_width();
    let right_w = (total_w * 0.42).clamp(220.0, 290.0);
    let left_w = (total_w - right_w - 10.0).max(260.0);
    let body_h = (ui.available_height() - 42.0).max(200.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        // 左列：语义骨骼映射表（严格定宽列对齐）
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, body_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                theme::sub_panel(
                    ui,
                    &format!("{} ({mapped_count}/{})", lang.text("骨骼映射表", "Bone Mapping"), src.bones.len()),
                    true,
                    |ui| {
                        theme::equal_columns_row(ui, 3, 5.0, |ui, ci, w| match ci {
                            0 => {
                                if theme::tidy_button(ui, lang.text("智能匹配", "Auto Map"), w).clicked() {
                                    st.pairs = auto_map_retarget_bones(src, dst);
                                }
                            }
                            1 => {
                                if theme::tidy_button(ui, lang.text("清空映射", "Clear"), w).clicked() {
                                    st.pairs.clear();
                                }
                            }
                            _ => {
                                ui.checkbox(&mut st.only_mapped, lang.text("仅已匹配", "Mapped"));
                            }
                        });
                        ui.add_space(4.0);

                        let mapped_rows = st.only_mapped.then(|| st.pairs.iter().map(|p| p.src_bone).collect::<Vec<_>>());
                        let row_count = mapped_rows.as_ref().map_or(src.bones.len(), Vec::len);
                        let row_height = ui.spacing().interact_size.y.max(22.0);
                        egui::ScrollArea::vertical()
                            .id_salt("retarget_bone_map_scroll")
                            .max_height((body_h - 68.0).max(120.0))
                            .auto_shrink([false, false])
                            .show_rows(ui, row_height, row_count, |ui, rows| {
                                for row in rows {
                                    let si = mapped_rows.as_ref().map_or(row, |indices| indices[row]);
                                    let sb = &src.bones[si];
                                    let position = st.pairs.binary_search_by_key(&si, |p| p.src_bone);
                                    let existing_pos = position.ok();
                                    let role = existing_pos
                                        .and_then(|pos| st.pairs[pos].role)
                                        .or_else(|| seric_core::infer_bone_role(&sb.name, si == 0 && sb.parent.is_none()));
                                    let mut picked_dst: Option<usize> = existing_pos.map(|pos| st.pairs[pos].dst_bone);
                                    let mut flip = existing_pos.is_some_and(|pos| st.pairs[pos].flip_rotation);

                                    let row_w = ui.available_width();
                                    let src_w = 88.0_f32;
                                    let role_w = 54.0_f32;
                                    let flip_w = 42.0_f32;
                                    let dst_w = (row_w - src_w - role_w - flip_w - 20.0).max(78.0);

                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(src_w, 22.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(&sb.name)
                                                            .size(11.0)
                                                            .color(if picked_dst.is_some() { pal.text_primary } else { pal.text_muted }),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&sb.name);
                                            },
                                        );
                                        let (badge_r, _) = ui.allocate_exact_size(Vec2::new(role_w, 18.0), egui::Sense::hover());
                                        if let Some(r) = role {
                                            ui.painter().rect_filled(
                                                badge_r,
                                                CornerRadius::same(3),
                                                Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), 36),
                                            );
                                            ui.painter().text(
                                                badge_r.center(),
                                                egui::Align2::CENTER_CENTER,
                                                r.label(lang.locale_code().starts_with("zh")),
                                                egui::FontId::proportional(9.5),
                                                pal.accent_primary,
                                            );
                                        }
                                        let cur_dst_lbl = picked_dst
                                            .and_then(|di| dst.bones.get(di))
                                            .map_or(lang.text("— 忽略 —", "— Skip —"), |bone| bone.name.as_str());
                                        let prev_dst = picked_dst;
                                        egui::ComboBox::from_id_salt(("retarget_dst", si))
                                            .width(dst_w)
                                            .selected_text(cur_dst_lbl)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut picked_dst, None, lang.text("— 忽略 —", "— Skip —"));
                                                for (di, bone) in dst.bones.iter().enumerate() {
                                                    ui.selectable_value(&mut picked_dst, Some(di), &bone.name);
                                                }
                                            });
                                        let flip_changed = ui
                                            .add_enabled(picked_dst.is_some(), egui::Checkbox::new(&mut flip, lang.text("反", "Inv")))
                                            .on_hover_text(lang.text("反转此骨骼旋转方向（左右骨架朝向相反时勾选）", "Invert rotation delta"))
                                            .changed();

                                        if picked_dst != prev_dst || flip_changed {
                                            match (position, picked_dst) {
                                                (Ok(pos), Some(di)) => {
                                                    st.pairs[pos].dst_bone = di;
                                                    st.pairs[pos].flip_rotation = flip;
                                                }
                                                (Ok(pos), None) => {
                                                    st.pairs.remove(pos);
                                                }
                                                (Err(pos), Some(di)) => {
                                                    st.pairs.insert(pos, RetargetBonePair {
                                                        src_bone: si,
                                                        dst_bone: di,
                                                        role,
                                                        flip_rotation: flip,
                                                    });
                                                }
                                                (Err(_), None) => {}
                                            }
                                        }
                                    });
                                }
                            });
                    },
                );
            },
        );

        // 右列：源动画清单与重定向选项
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, body_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                theme::sub_panel(
                    ui,
                    &format!("{} ({}/{})", lang.text("待迁移源动画", "Source Animations"), st.selected_anims.len(), src.animations.len()),
                    true,
                    |ui| {
                        theme::equal_columns_row(ui, 2, 5.0, |ui, ci, w| match ci {
                            0 => {
                                if theme::tidy_button(ui, lang.text("全选", "Select All"), w).clicked() {
                                    st.selected_anims = (0..src.animations.len()).collect();
                                }
                            }
                            _ => {
                                let clear = theme::tidy_button(ui, lang.text("全不选", "Clear All"), w);
                                if st.scene_source_idx == Some(0) && st.selected_anims.iter().any(|&i| i != 0) {
                                    app.tutorial.record_menu_item_target("retarget_choose_clip", clear.rect.intersect(ui.clip_rect()));
                                }
                                if clear.clicked() {
                                    st.selected_anims.clear();
                                }
                            }
                        });
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .id_salt("retarget_anim_scroll")
                            .max_height((body_h * 0.44).max(88.0))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (ai, anim) in src.animations.iter().enumerate() {
                                    let mut checked = st.selected_anims.contains(&ai);
                                    let lbl = format!("{} ({:.2}s · {}轨)", anim.name, anim.duration, anim.bone_tracks.len());
                                    let response = ui.checkbox(&mut checked, lbl);
                                    if st.scene_source_idx == Some(0) && ai == 0 && st.selected_anims.is_empty() {
                                        app.tutorial.record_menu_item_target("retarget_choose_clip", response.rect.intersect(ui.clip_rect()));
                                    }
                                    if response.changed() {
                                        if checked {
                                            st.selected_anims.insert(ai);
                                        } else {
                                            st.selected_anims.remove(&ai);
                                        }
                                    }
                                }
                            });
                    },
                );

                ui.add_space(4.0);
                theme::sub_panel(ui, lang.text("补偿与命名选项", "Retarget Options"), true, |ui| {
                    ui.checkbox(
                        &mut st.options.scale_root_translation,
                        lang.text("按身高比例缩放位移动画（防脚底漂浮）", "Scale root/limb translation by height ratio"),
                    );
                    ui.checkbox(
                        &mut st.options.transfer_scale_shear,
                        lang.text("同步迁移缩放与斜切通道", "Transfer scale & shear channels"),
                    );
                    ui.checkbox(
                        &mut st.options.copy_events,
                        lang.text("同步拷贝时间轴事件帧", "Copy timeline events"),
                    );
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut st.use_custom_scale, lang.text("手动位移倍率", "Custom Scale"));
                        if st.use_custom_scale {
                            ui.add_sized([66.0, 20.0], egui::DragValue::new(&mut st.custom_scale_val).range(0.1..=6.0).speed(0.05).suffix("x"));
                        }
                    });
                    theme::form_row_with_label_w(ui, lang.text("名称后缀", "Suffix"), 56.0, |ui, w| {
                        ui.add_sized(
                            [w, theme::form_row_height()],
                            egui::TextEdit::singleline(&mut st.options.name_suffix).hint_text("_retarget"),
                        );
                    });
                });
            },
        );
    });

    ui.add_space(6.0);
    // 底部执行栏
    let can_run = !st.pairs.is_empty() && !st.selected_anims.is_empty();
    let sel_n = st.selected_anims.len();
    let mut execute = false;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(lang.text(
                "重定向后的动作会完整保留原始缓动曲线，并支持 Ctrl+Z 一键撤销。",
                "Retargeted clips keep original curves and support full Ctrl+Z undo.",
            ))
            .size(11.0)
            .color(pal.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let btn_lbl = format!(
                "{} ({sel_n})",
                lang.text("迁移选中动画到当前骨架", "Retarget Selected Clips")
            );
            let btn_h = (26.0 * pal.button_scale).clamp(24.0, 32.0);
            let exec_resp = ui.add_enabled(
                can_run,
                egui::Button::new(egui::RichText::new(btn_lbl).size(12.0).strong().color(Color32::WHITE))
                    .fill(pal.accent_primary)
                    .min_size(Vec2::new(190.0, btn_h))
                    .corner_radius(CornerRadius::same(5)),
            );
            app.tutorial.record_menu_item_target("btn_retarget_exec", exec_resp.rect);
            execute = exec_resp.clicked();
        });
    });

    if execute {
        st.options.custom_scale = Some(if st.use_custom_scale { st.custom_scale_val } else { auto_ratio });
        let clips: Vec<_> = (0..src.animations.len())
            .filter(|ai| st.selected_anims.contains(ai))
            .filter_map(|ai| retarget_animation(src, ai, dst, &st.pairs, &st.options))
            .collect();
        if clips.is_empty() {
            app.status_message = "所选动作没有可迁移的轨道，请检查骨骼映射".to_owned();
        } else {
            app.push_history_snapshot();
            let first = app.document.skeleton.animations.len();
            let count = clips.len();
            let mut names: HashSet<_> = app.document.skeleton.animations.iter().map(|a| a.name.clone()).collect();
            for mut anim in clips {
                if !names.insert(anim.name.clone()) {
                    let base = std::mem::take(&mut anim.name);
                    for suffix in 2.. {
                        let name = format!("{base}_{suffix}");
                        if names.insert(name.clone()) {
                            anim.name = name;
                            break;
                        }
                    }
                }
                app.document.skeleton.animations.push(anim);
            }
            app.document.instance.set_animation(&app.document.skeleton, Some(first), true);
            app.set_work_mode(WorkMode::Animate);
            app.document.playing = false;
            app.tutorial.push_event("retarget_applied");
            app.status_message = format!("已成功重定向 {count} 条动画到当前骨架「{}」", app.document.skeleton.name);
        }
    }

    app.panels.retarget = st;
}
