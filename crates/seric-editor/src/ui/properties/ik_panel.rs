// 属性栏 IK 反向动力学约束编辑卡片（名称/启停/链骨/目标骨/正反向/混合/软度/压缩拉伸）

use crate::config::i18n::Language;
use crate::ui::shared_widgets::UndoCapture;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32};
use seric_core::IkConstraint;

// IK 卡片交互返回动作（由 rig_tab 统一应用选择与关键帧写入）
#[derive(Default)]
pub(super) struct IkCardAction {
    pub setup_changed: bool,
    pub select_bone: Option<usize>,
    pub select_bones: Option<Vec<usize>>,
    pub key_params: Option<(f32, f32, bool, bool, bool)>,
    pub delete_key: bool,
}

// 渲染单条 IK 约束的完整参数编辑卡片
#[allow(clippy::too_many_arguments)]
pub(super) fn show_ik_constraint_card(
    ui: &mut egui::Ui,
    lang: Language,
    idx: usize,
    ik: &mut IkConstraint,
    bone_names: &[String],
    bone_parents: &[Option<usize>],
    selected_bone: usize,
    is_animate: bool,
    auto_key: bool,
    has_track: bool,
    has_key_now: bool,
    effective: (f32, f32, bool, bool, bool),
    undo: &mut UndoCapture,
) -> IkCardAction {
    let mut act = IkCardAction::default();
    let key_mode = is_animate && (auto_key || has_track);

    // 启用开关 + 可编辑约束名称
    ui.horizontal(|ui| {
        if ui.checkbox(&mut ik.enabled, lang.text("启用", "On")).changed() {
            undo.observe_discrete(true);
            act.setup_changed = true;
        }
        let name_resp = ui.add(
            egui::TextEdit::singleline(&mut ik.name)
                .desired_width(ui.available_width().max(72.0)),
        );
        undo.observe_text(&name_resp);
    });

    // 链骨编辑区（支持 1 骨瞄准与 2 骨解析自由切换与直接改选骨骼）
    ui.horizontal(|ui| {
        let mode_tag = if ik.bones.len() >= 2 {
            lang.text("双骨链", "2-Bone")
        } else {
            lang.text("单骨瞄准", "1-Bone")
        };
        ui.label(
            egui::RichText::new(format!("{} ({mode_tag})", lang.text("受控链骨", "Chain Bones")))
                .size(11.0)
                .color(theme::ink_color(Color32::from_rgb(76, 224, 198))),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !ik.bones.is_empty()
                && svg_icons::svg_icon_btn(ui, SvgIcon::Chain, 12.5, Color32::from_rgb(76, 224, 198), lang.text("在视口选中整条 IK 链骨", "Select IK Chain Bones")).clicked()
            {
                act.select_bones = Some(ik.bones.clone());
            }
            if ik.bones.len() == 1 && let Some(child) = bone_parents.iter().position(|&p| p == Some(ik.bones[0]))
                && svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::BoneAdd,
                    12.5,
                    theme::palette().accent_warm,
                    lang.text("补全第 2 节子骨（转为双骨解析 IK）", "Add 2nd Bone (2-Bone IK)"),
                )
                .clicked()
                {
                    ik.bones.push(child);
                    undo.observe_discrete(true);
                    act.setup_changed = true;
                }
        });
    });

    if !bone_names.is_empty() {
        let mut remove_second = false;
        for slot_i in 0..ik.bones.len().min(2) {
            let cur_b = ik.bones[slot_i];
            let cur_name = bone_names.get(cur_b).map(String::as_str).unwrap_or("-");
            let lbl = if slot_i == 0 {
                lang.text("链首骨", "First bone")
            } else {
                lang.text("子骨", "Child bone")
            };
            theme::form_row(ui, lbl, |ui, w| {
                let btns_w = if slot_i == 1 { 46.0 } else { 24.0 };
                let combo_w = (w - btns_w).max(64.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    egui::ComboBox::from_id_salt(("ik_chain_bone", idx, slot_i))
                        .width(combo_w)
                        .selected_text(cur_name)
                        .show_ui(ui, |ui| {
                            for (bi, bn) in bone_names.iter().enumerate() {
                                if ui.selectable_value(&mut ik.bones[slot_i], bi, bn).changed() {
                                    undo.observe_discrete(true);
                                    act.setup_changed = true;
                                }
                            }
                        });
                    if svg_icons::svg_icon_btn(
                        ui,
                        SvgIcon::Crosshair,
                        12.0,
                        theme::palette().accent_primary,
                        lang.text("填入当前视口选中的骨骼", "Use Currently Selected Bone"),
                    )
                    .clicked()
                        && selected_bone < bone_names.len()
                    {
                        ik.bones[slot_i] = selected_bone;
                        undo.observe_discrete(true);
                        act.setup_changed = true;
                    }
                    if slot_i == 1
                        && svg_icons::svg_icon_btn(
                            ui,
                            SvgIcon::Close,
                            11.5,
                            theme::AUTO_KEY_RED,
                            lang.text("移除第 2 节骨骼（改为单骨瞄准 IK）", "Remove 2nd bone (1-bone aim IK)"),
                        )
                        .clicked()
                    {
                        remove_second = true;
                    }
                });
            });
        }
        if remove_second && ik.bones.len() > 1 {
            ik.bones.truncate(1);
            undo.observe_discrete(true);
            act.setup_changed = true;
        }
    }

    // 目标骨骼编辑区
    if !bone_names.is_empty() {
        let cur = bone_names.get(ik.target_bone).map(String::as_str).unwrap_or("-");
        theme::form_row(ui, lang.text("目标骨", "Target Bone"), |ui, w| {
            let combo_w = (w - 46.0).max(64.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                egui::ComboBox::from_id_salt(("ik_tgt", idx))
                    .width(combo_w)
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for (bi, bn) in bone_names.iter().enumerate() {
                            if ui.selectable_value(&mut ik.target_bone, bi, bn).changed() {
                                undo.observe_discrete(true);
                                act.setup_changed = true;
                            }
                        }
                    });
                if svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Crosshair,
                    12.0,
                    theme::palette().accent_warm,
                    lang.text("将当前选中骨骼设为 IK 目标骨", "Set Selected Bone as Target"),
                )
                .clicked()
                    && selected_bone < bone_names.len()
                {
                    ik.target_bone = selected_bone;
                    undo.observe_discrete(true);
                    act.setup_changed = true;
                }
                if svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Solo,
                    12.0,
                    Color32::from_rgb(76, 224, 198),
                    lang.text("在视口选中此目标骨", "Select Target Bone"),
                )
                .clicked()
                {
                    act.select_bone = Some(ik.target_bone);
                }
            });
        });
    }

    ui.separator();

    // 动画关键帧状态条与可 K 帧参数区（混合 / 软度 / 正反向弯曲 / 压缩 / 拉伸 / 等比）
    let (mut eff_mix, mut eff_soft, mut eff_bend, mut eff_comp, mut eff_str) = if is_animate {
        effective
    } else {
        (ik.mix, ik.softness, ik.bend_positive, ik.compress, ik.stretch)
    };

    if is_animate {
        ui.horizontal(|ui| {
            let badge_col = if has_key_now {
                theme::KEY_YELLOW
            } else if has_track {
                theme::palette().accent_primary
            } else {
                theme::palette().text_muted
            };
            let badge_txt = if has_key_now {
                lang.text("◆ 当前有 IK 帧", "◆ Keyed")
            } else if has_track {
                lang.text("◇ 已挂载 IK 轨", "◇ Tracked")
            } else {
                lang.text("无关键帧（修改写入基准）", "Unkeyed")
            };
            ui.colored_label(badge_col, egui::RichText::new(badge_txt).size(10.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if has_key_now
                    && svg_icons::svg_icon_btn(ui, SvgIcon::KeyDel, 12.5, theme::AUTO_KEY_RED, lang.text("删除当前 IK 帧", "Delete IK Key")).clicked()
                {
                    act.delete_key = true;
                }
                if svg_icons::svg_icon_btn(ui, SvgIcon::KeyAdd, 12.5, theme::KEY_YELLOW, lang.text("写入 IK 关键帧", "Insert IK Keyframe")).clicked() {
                    act.key_params = Some((eff_mix, eff_soft, eff_bend, eff_comp, eff_str));
                }
            });
        });
    }

    let mut ik_changed = false;
    let mix_resp = theme::parameter_slider(ui, &mut eff_mix, 0.0..=1.0, lang.text("混合", "Mix"))
        .on_hover_text(lang.text(
            "IK 约束影响权重（0=完全沿用原始 FK 旋转，1=完全对准目标骨）",
            "IK blend factor (0 = FK only, 1 = full IK)",
        ));
    let soft_resp = theme::parameter_slider(ui, &mut eff_soft, 0.0..=200.0, lang.text("软度", "Softness"))
        .on_hover_text(lang.text(
            "双骨接近伸直时的缓冲距离（像素），可消除膝盖/手肘伸直瞬间的突跳",
            "Softening distance before full extension to prevent knee/elbow pop",
        ));
    if !key_mode {
        ik_changed |= undo.observe_drag(&mix_resp) | undo.observe_drag(&soft_resp);
    } else {
        ik_changed |= mix_resp.changed() || soft_resp.changed();
    }

    // 正向/反向弯曲 SVG 胶囊切换按钮（统一左标签对齐）
    theme::form_row(ui, lang.text("弯曲方向", "Bend"), |ui, _| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if svg_icons::svg_chip_btn(
                ui,
                SvgIcon::BendPos,
                Color32::from_rgb(76, 224, 198),
                lang.text("正向", "Pos"),
                eff_bend,
                Color32::from_rgb(38, 134, 122),
                lang.text("正向弯曲 (+1)", "Bend Positive (+1)"),
            )
            .clicked()
                && !eff_bend
            {
                eff_bend = true;
                if !key_mode {
                    undo.observe_discrete(true);
                }
                ik_changed = true;
            }
            if svg_icons::svg_chip_btn(
                ui,
                SvgIcon::BendNeg,
                theme::palette().accent_warm,
                lang.text("反向", "Neg"),
                !eff_bend,
                Color32::from_rgb(172, 92, 58),
                lang.text("反向弯曲 (-1)", "Bend Negative (-1)"),
            )
            .clicked()
                && eff_bend
            {
                eff_bend = false;
                if !key_mode {
                    undo.observe_discrete(true);
                }
                ik_changed = true;
            }
        });
    });

    ui.horizontal_wrapped(|ui| {
        let comp_ch = ui
            .checkbox(&mut eff_comp, lang.text("压缩 (Compress)", "Compress"))
            .on_hover_text(lang.text(
                "目标骨近于最小可达距离时自动缩放压缩骨骼（单骨与双骨均生效）",
                "Compress bone scale when target is closer than minimum reach",
            ))
            .changed();
        let str_ch = ui
            .checkbox(&mut eff_str, lang.text("拉伸 (Stretch)", "Stretch"))
            .on_hover_text(lang.text(
                "目标骨超出最大臂展时自动拉长骨骼追随目标",
                "Stretch bone scale when target exceeds maximum reach",
            ))
            .changed();
        if !key_mode {
            undo.observe_discrete(comp_ch || str_ch);
        }
        ik_changed |= comp_ch || str_ch;
        let uni_ch = ui
            .checkbox(&mut ik.uniform, lang.text("等比 (Uniform)", "Uniform"))
            .on_hover_text(lang.text(
                "压缩或拉伸时同步缩放 X/Y 轴保持粗细比例不变",
                "Scale both X and Y uniformly when compressing or stretching",
            ))
            .changed();
        act.setup_changed |= undo.observe_discrete(uni_ch);
    });

    if ik_changed {
        eff_soft = eff_soft.max(0.0);
        if key_mode {
            act.key_params = Some((eff_mix, eff_soft, eff_bend, eff_comp, eff_str));
        } else {
            ik.mix = eff_mix;
            ik.softness = eff_soft;
            ik.bend_positive = eff_bend;
            ik.compress = eff_comp;
            ik.stretch = eff_str;
            act.setup_changed = true;
        }
    }

    act
}
