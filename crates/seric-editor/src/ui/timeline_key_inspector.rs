// 摄影表选中关键帧属性编辑条与批量曲线设置（支持直接修改时间、数值、插值曲线及复制粘贴删除）

use crate::app::{PropertyTab, SericApp};
use crate::config::i18n::Language;
use crate::ui::shared_widgets::{UndoCapture, record_drag_or_edit_undo};
use crate::ui::theme;
use crate::ui::timeline_ops::{
    BoneChannelKind, DopeKeyId, DopeKeyTarget, apply_batch_retime,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use seric_core::{Animation, Color, Constraint, Curve};

const KEY_TOL: f32 = 0.008;

// 关键帧属性条触发的快捷动作（交由 timeline 统一执行复制/粘贴/删除）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorAction {
    None,
    Copy,
    Paste,
    RepeatToEnd,
    Delete,
    ClearSelection,
}

// 预置缓动曲线列表
pub fn curve_presets(lang: Language) -> [(&'static str, Curve); 5] {
    [
        (lang.text("线性 Linear", "Linear"), Curve::Linear),
        (lang.text("缓入缓出 EaseInOut", "Ease In-Out"), Curve::EASE_IN_OUT),
        (lang.text("缓出 EaseOut", "Ease Out"), Curve::EASE_OUT),
        (lang.text("回弹 Overshoot", "Overshoot"), Curve::OVERSHOOT),
        (lang.text("阶梯 Step", "Stepped"), Curve::Step),
    ]
}

// 读取曲线的简短显示名
pub fn curve_label(curve: Curve, lang: Language) -> &'static str {
    match curve {
        Curve::Linear => lang.text("线性", "Linear"),
        Curve::Step => lang.text("阶梯", "Step"),
        Curve::Bezier { cx1, cy1, cx2, cy2 } => {
            if (cx1 - 0.42).abs() < 0.02
                && cy1.abs() < 0.02
                && (cx2 - 0.58).abs() < 0.02
                && (cy2 - 1.0).abs() < 0.02
            {
                lang.text("缓入缓出", "EaseInOut")
            } else if (cx1 - 0.16).abs() < 0.02
                && (cy1 - 1.0).abs() < 0.02
                && (cx2 - 0.3).abs() < 0.02
                && (cy2 - 1.0).abs() < 0.02
            {
                lang.text("缓出", "EaseOut")
            } else if (cx1 - 0.34).abs() < 0.02
                && (cy1 - 1.35).abs() < 0.02
                && (cx2 - 0.64).abs() < 0.02
                && (cy2 - 1.0).abs() < 0.02
            {
                lang.text("回弹", "Overshoot")
            } else {
                lang.text("贝塞尔", "Bezier")
            }
        }
    }
}

// 点击关键帧时同步选中对应的骨骼、插槽或约束所属对象，方便视口与右侧属性面板联动
pub fn sync_selection_from_dope_target(app: &mut SericApp, target: DopeKeyTarget) {
    match target {
        DopeKeyTarget::BoneHeader { bone_idx } | DopeKeyTarget::BoneChannel { bone_idx, .. } => {
            if bone_idx < app.document.skeleton.bones.len() {
                app.select_single_bone(bone_idx);
            }
        }
        DopeKeyTarget::IkTrack { constraint_idx } => {
            if let Some(Constraint::Ik(ik)) = app.document.skeleton.constraints.get(constraint_idx) {
                app.select_single_bone(ik.target_bone);
                app.open_property_tab(PropertyTab::Ik);
            }
        }
        DopeKeyTarget::TransformTrack { constraint_idx } => {
            if let Some(Constraint::Transform(tc)) = app.document.skeleton.constraints.get(constraint_idx) {
                app.select_single_bone(tc.source_bone);
                app.open_property_tab(PropertyTab::Rig);
            }
        }
        DopeKeyTarget::PathTrack { constraint_idx } => {
            if let Some(Constraint::Path(pc)) = app.document.skeleton.constraints.get(constraint_idx) {
                if let Some(&b) = pc.bones.first() {
                    app.select_single_bone(b);
                }
                app.open_property_tab(PropertyTab::Rig);
            }
        }
        DopeKeyTarget::PhysicsTrack { constraint_idx } => {
            if let Some(Constraint::Physics(p)) = app.document.skeleton.constraints.get(constraint_idx) {
                app.select_single_bone(p.bone_index);
                app.open_property_tab(PropertyTab::Physics);
            }
        }
        DopeKeyTarget::SlotColor { slot_idx }
        | DopeKeyTarget::SlotVisible { slot_idx }
        | DopeKeyTarget::SlotAttachment { slot_idx }
        | DopeKeyTarget::DeformTrack { slot_idx }
        | DopeKeyTarget::ParticleRate { slot_idx }
        | DopeKeyTarget::ParticleBurst { slot_idx }
        | DopeKeyTarget::TrailActive { slot_idx } => {
            if slot_idx < app.document.skeleton.slots.len() {
                app.select_single_slot(slot_idx, false);
                app.open_property_tab(PropertyTab::Slot);
            }
        }
        DopeKeyTarget::BlendPadXY { pad_idx } => {
            if pad_idx < app.document.skeleton.blend_pads.len() {
                app.open_property_tab(PropertyTab::Rig);
            }
        }
        DopeKeyTarget::Summary | DopeKeyTarget::DrawOrder => {}
    }
}

// 批量修改所有选中关键帧的插值曲线，返回受影响的帧数量
pub fn apply_curve_to_selected_keys(
    anim: &mut Animation,
    selected: &[DopeKeyId],
    curve: Curve,
) -> usize {
    let mut updated = 0usize;
    let mut set_if = |t: f32, target_t: f32, dst: &mut Curve| {
        if (t - target_t).abs() < KEY_TOL {
            *dst = curve;
            updated += 1;
        }
    };
    for &id in selected {
        let t0 = id.time_sec();
        match id.target {
            DopeKeyTarget::Summary => {
                for tr in &mut anim.bone_tracks {
                    for k in &mut tr.translate { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.rotate { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.scale { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.shear { set_if(k.time, t0, &mut k.curve); }
                }
                for tr in &mut anim.ik_tracks {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
                for tr in &mut anim.transform_tracks {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
                for tr in &mut anim.path_tracks {
                    for k in &mut tr.position { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.spacing { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.mix { set_if(k.time, t0, &mut k.curve); }
                }
                for tr in &mut anim.physics_tracks {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
                for tr in &mut anim.slot_tracks {
                    for k in &mut tr.color { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.dark_color { set_if(k.time, t0, &mut k.curve); }
                }
                for tr in &mut anim.deform_tracks {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
                for tr in &mut anim.blend_pad_tracks {
                    for k in &mut tr.xy { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::BoneHeader { bone_idx } => {
                if let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) {
                    for k in &mut tr.translate { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.rotate { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.scale { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.shear { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::BoneChannel { bone_idx, channel } => {
                if let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) {
                    match channel {
                        BoneChannelKind::Translate => {
                            for k in &mut tr.translate { set_if(k.time, t0, &mut k.curve); }
                        }
                        BoneChannelKind::Rotate => {
                            for k in &mut tr.rotate { set_if(k.time, t0, &mut k.curve); }
                        }
                        BoneChannelKind::Scale => {
                            for k in &mut tr.scale { set_if(k.time, t0, &mut k.curve); }
                        }
                        BoneChannelKind::Shear => {
                            for k in &mut tr.shear { set_if(k.time, t0, &mut k.curve); }
                        }
                    }
                }
            }
            DopeKeyTarget::IkTrack { constraint_idx } => {
                if let Some(tr) = anim.ik_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::TransformTrack { constraint_idx } => {
                if let Some(tr) = anim.transform_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::PathTrack { constraint_idx } => {
                if let Some(tr) = anim.path_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) {
                    for k in &mut tr.position { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.spacing { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.mix { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::PhysicsTrack { constraint_idx } => {
                if let Some(tr) = anim.physics_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::SlotColor { slot_idx } => {
                if let Some(tr) = anim.slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx) {
                    for k in &mut tr.color { set_if(k.time, t0, &mut k.curve); }
                    for k in &mut tr.dark_color { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::DeformTrack { slot_idx } => {
                for tr in anim.deform_tracks.iter_mut().filter(|t| t.slot_index == slot_idx) {
                    for k in &mut tr.keys { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::ParticleRate { slot_idx } => {
                if let Some(tr) = anim.particle_tracks.iter_mut().find(|t| t.slot_index == slot_idx) {
                    for k in &mut tr.rate_scale { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::BlendPadXY { pad_idx } => {
                if let Some(tr) = anim.blend_pad_tracks.iter_mut().find(|t| t.pad_index == pad_idx) {
                    for k in &mut tr.xy { set_if(k.time, t0, &mut k.curve); }
                }
            }
            DopeKeyTarget::ParticleBurst { .. }
            | DopeKeyTarget::TrailActive { .. }
            | DopeKeyTarget::SlotVisible { .. }
            | DopeKeyTarget::SlotAttachment { .. }
            | DopeKeyTarget::DrawOrder => {}
        }
    }
    updated
}

// 渲染时间轴内嵌的选中关键帧属性编辑条（单帧可改时间/数值/曲线，多帧可批量改曲线与复制删除）
pub fn show_selected_keyframe_inspector(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    duration: f32,
) -> InspectorAction {
    let sel_len = app.document.dopesheet.selected_keys.len();
    if sel_len == 0 {
        return InspectorAction::None;
    }
    let Some(ai) = app.document.instance.current_animation else {
        return InspectorAction::None;
    };
    if ai >= app.document.skeleton.animations.len() {
        return InspectorAction::None;
    }

    let lang = app.config.language;
    let fps = app.config.default_fps.max(1) as f32;
    let clip_cnt = app.document.dopesheet.clipboard.len();
    let mut action = InspectorAction::None;
    let mut pending_curve: Option<Curve> = None;
    let mut pending_retime: Option<(DopeKeyId, f32)> = None;
    let mut open_curve_win = false;

    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(28, 44, 62, 235))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(76, 152, 224)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                ui.spacing_mut().button_padding = Vec2::new(5.0, 1.5);

                if sel_len == 1 {
                    let id = app.document.dopesheet.selected_keys[0];
                    let title = describe_target(app, id.target);
                    ui.label(
                        egui::RichText::new(format!("◆ {title}"))
                            .size(11.0)
                            .strong()
                            .color(theme::ink_color(Color32::from_rgb(120, 214, 255))),
                    );

                    // 精确时间编辑（按当前帧/秒单位显示，改后同步重定时并跟随播放头）
                    let mut key_t = id.time_sec();
                    let time_resp = if app.document.dopesheet.show_frames {
                        let mut frame_f = (key_t * fps).round();
                        let max_f = (duration * fps).round().max(1.0);
                        let r = ui.add(
                            egui::DragValue::new(&mut frame_f)
                                .range(0.0..=max_f)
                                .speed(0.25)
                                .prefix("F")
                                .max_decimals(0),
                        );
                        if r.changed() {
                            key_t = (frame_f / fps).clamp(0.0, duration);
                        }
                        r
                    } else {
                        ui.add(
                            egui::DragValue::new(&mut key_t)
                                .range(0.0..=duration)
                                .speed(0.01)
                                .suffix("s")
                                .max_decimals(2),
                        )
                    };
                    record_drag_or_edit_undo(&time_resp, &mut app.document.history, &app.document.skeleton);
                    if time_resp.changed() && (key_t - id.time_sec()).abs() > 1e-4 {
                        pending_retime = Some((id, key_t));
                    }

                    ui.separator();
                    if edit_single_key_values(app, ui, ai, id) {
                        app.refresh_pose();
                    }

                    if let Some(cur_curve) = read_single_key_curve(&app.document.skeleton.animations[ai], id) {
                        ui.separator();
                        show_curve_combo(ui, "key_inspector_curve_single", Some(cur_curve), lang, &mut pending_curve);
                        if ui.small_button(lang.text("曲线编辑", "Curves")).clicked() {
                            open_curve_win = true;
                        }
                    }
                } else {
                    let span_txt = app
                        .document
                        .dopesheet
                        .selected_time_span()
                        .map(|(a, b)| format!(" ({a:.2}s..{b:.2}s)"))
                        .unwrap_or_default();
                    ui.label(
                        egui::RichText::new(format!(
                            "◆ {}{sel_len}{}{span_txt}",
                            lang.text("已选 ", "Selected "),
                            lang.text(" 个关键帧", " keys")
                        ))
                        .size(11.0)
                        .strong()
                        .color(theme::ink_color(Color32::from_rgb(120, 214, 255))),
                    );
                    ui.separator();
                    show_curve_combo(ui, "key_inspector_curve_multi", None, lang, &mut pending_curve);
                    if ui.small_button(lang.text("循环到末尾", "Repeat to End"))
                        .on_hover_text(lang.text("按选区的节奏重复关键帧，直到动画结束", "Repeat the selected keys at their original spacing until the animation ends"))
                        .clicked()
                    {
                        action = InspectorAction::RepeatToEnd;
                    }
                }

                ui.separator();
                if ui
                    .small_button(lang.text("复制", "Copy"))
                    .on_hover_text(lang.text("复制选中关键帧 (Ctrl+C)", "Copy selected keys (Ctrl+C)"))
                    .clicked()
                {
                    action = InspectorAction::Copy;
                }
                if ui
                    .add_enabled(clip_cnt > 0, egui::Button::new(lang.text("粘贴", "Paste")).small())
                    .on_hover_text(lang.text("粘贴已复制的关键帧到当前播放头 (Ctrl+V)", "Paste keys at playhead (Ctrl+V)"))
                    .clicked()
                {
                    action = InspectorAction::Paste;
                }
                if ui
                    .small_button(egui::RichText::new(lang.text("删除", "Delete")).color(theme::AUTO_KEY_RED))
                    .on_hover_text(lang.text("删除选中关键帧 (Delete)", "Delete selected keys (Delete)"))
                    .clicked()
                {
                    action = InspectorAction::Delete;
                }
                if ui
                    .small_button("×")
                    .on_hover_text(lang.text("取消关键帧选择 (Esc)", "Clear key selection (Esc)"))
                    .clicked()
                {
                    action = InspectorAction::ClearSelection;
                }
            });
        });

    if let Some((old_id, new_t)) = pending_retime {
        let orig = app.document.skeleton.animations[ai].clone();
        let new_sel = apply_batch_retime(
            &orig,
            &mut app.document.skeleton.animations[ai],
            &[old_id],
            |_| new_t,
        );
        app.document.dopesheet.selected_keys = new_sel;
        app.seek_to_time(new_t);
    }
    if let Some(curve) = pending_curve {
        let sel = app.document.dopesheet.selected_keys.clone();
        app.push_history_snapshot();
        let n = apply_curve_to_selected_keys(&mut app.document.skeleton.animations[ai], &sel, curve);
        if n > 0 {
            app.refresh_pose();
            app.status_message = format!(
                "{} {n} {} → {}",
                lang.text("已修改", "Updated"),
                lang.text("帧曲线", "key curve(s)"),
                curve_label(curve, lang)
            );
        }
    }
    if open_curve_win {
        app.document.curve_editor.open_window = true;
    }

    action
}

fn show_curve_combo(
    ui: &mut egui::Ui,
    id_salt: &'static str,
    current: Option<Curve>,
    lang: Language,
    out: &mut Option<Curve>,
) {
    let text = current
        .map(|c| curve_label(c, lang))
        .unwrap_or_else(|| lang.text("批量设曲线", "Set Curve"));
    egui::ComboBox::from_id_salt(id_salt)
        .width(86.0)
        .selected_text(egui::RichText::new(text).size(10.5))
        .show_ui(ui, |ui| {
            for (lbl, preset) in curve_presets(lang) {
                let active = current.is_some_and(|c| c == preset);
                if ui.selectable_label(active, lbl).clicked() {
                    *out = Some(preset);
                }
            }
        });
}

fn describe_target(app: &SericApp, target: DopeKeyTarget) -> String {
    let lang = app.config.language;
    let bone_name = |i: usize| {
        app.document
            .skeleton
            .bones
            .get(i)
            .map(|b| b.name.as_str())
            .unwrap_or("?")
    };
    let slot_name = |i: usize| {
        app.document
            .skeleton
            .slots
            .get(i)
            .map(|s| s.name.as_str())
            .unwrap_or("?")
    };
    let con_name = |i: usize| {
        app.document
            .skeleton
            .constraints
            .get(i)
            .map(|c| c.name())
            .unwrap_or("?")
    };
    match target {
        DopeKeyTarget::Summary => lang.text("总览整列", "Summary Column").to_string(),
        DopeKeyTarget::BoneHeader { bone_idx } => format!("{} · {}", bone_name(bone_idx), lang.text("骨骼帧", "Bone")),
        DopeKeyTarget::BoneChannel { bone_idx, channel } => {
            let ch = match channel {
                BoneChannelKind::Translate => lang.text("位置", "Translate"),
                BoneChannelKind::Rotate => lang.text("旋转", "Rotate"),
                BoneChannelKind::Scale => lang.text("缩放", "Scale"),
                BoneChannelKind::Shear => lang.text("斜切", "Shear"),
            };
            format!("{} · {ch}", bone_name(bone_idx))
        }
        DopeKeyTarget::IkTrack { constraint_idx } => format!("IK · {}", con_name(constraint_idx)),
        DopeKeyTarget::TransformTrack { constraint_idx } => format!("{} · {}", lang.text("变换", "Transform"), con_name(constraint_idx)),
        DopeKeyTarget::PathTrack { constraint_idx } => format!("{} · {}", lang.text("路径", "Path"), con_name(constraint_idx)),
        DopeKeyTarget::PhysicsTrack { constraint_idx } => format!("{} · {}", lang.text("物理", "Physics"), con_name(constraint_idx)),
        DopeKeyTarget::SlotColor { slot_idx } => format!("{} · {}", slot_name(slot_idx), lang.text("颜色", "Color")),
        DopeKeyTarget::SlotVisible { slot_idx } => format!("{} · {}", slot_name(slot_idx), lang.text("可见", "Visible")),
        DopeKeyTarget::SlotAttachment { slot_idx } => format!("{} · {}", slot_name(slot_idx), lang.text("附件", "Attachment")),
        DopeKeyTarget::DeformTrack { slot_idx } => format!("{} · FFD", slot_name(slot_idx)),
        DopeKeyTarget::ParticleRate { slot_idx } => format!("{} · {}", slot_name(slot_idx), lang.text("粒子倍率", "Emit Rate")),
        DopeKeyTarget::ParticleBurst { slot_idx } => format!("{} · {}", slot_name(slot_idx), lang.text("粒子爆发", "Burst")),
        DopeKeyTarget::TrailActive { slot_idx } => format!("{} · {}", slot_name(slot_idx), lang.text("刀光开关", "Trail")),
        DopeKeyTarget::BlendPadXY { pad_idx } => {
            let pname = app
                .document
                .skeleton
                .blend_pads
                .get(pad_idx)
                .map(|p| p.name.as_str())
                .unwrap_or("?");
            format!("{pname} · XY")
        }
        DopeKeyTarget::DrawOrder => lang.text("绘制顺序", "Draw Order").to_string(),
    }
}

fn read_single_key_curve(anim: &Animation, id: DopeKeyId) -> Option<Curve> {
    let t0 = id.time_sec();
    match id.target {
        DopeKeyTarget::BoneChannel { bone_idx, channel } => {
            let tr = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx)?;
            match channel {
                BoneChannelKind::Translate => tr.translate.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve),
                BoneChannelKind::Rotate => tr.rotate.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve),
                BoneChannelKind::Scale => tr.scale.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve),
                BoneChannelKind::Shear => tr.shear.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve),
            }
        }
        DopeKeyTarget::BoneHeader { bone_idx } => {
            let tr = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx)?;
            tr.rotate.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve)
                .or_else(|| tr.translate.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve))
                .or_else(|| tr.scale.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve))
                .or_else(|| tr.shear.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve))
        }
        DopeKeyTarget::IkTrack { constraint_idx } => anim
            .ik_tracks
            .iter()
            .find(|t| t.constraint_index == constraint_idx)
            .and_then(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
            .map(|k| k.curve),
        DopeKeyTarget::TransformTrack { constraint_idx } => anim
            .transform_tracks
            .iter()
            .find(|t| t.constraint_index == constraint_idx)
            .and_then(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
            .map(|k| k.curve),
        DopeKeyTarget::PathTrack { constraint_idx } => {
            let tr = anim.path_tracks.iter().find(|t| t.constraint_index == constraint_idx)?;
            tr.position.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve)
                .or_else(|| tr.spacing.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve))
                .or_else(|| tr.mix.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.curve))
        }
        DopeKeyTarget::PhysicsTrack { constraint_idx } => anim
            .physics_tracks
            .iter()
            .find(|t| t.constraint_index == constraint_idx)
            .and_then(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
            .map(|k| k.curve),
        DopeKeyTarget::SlotColor { slot_idx } => anim
            .slot_tracks
            .iter()
            .find(|t| t.slot_index == slot_idx)
            .and_then(|tr| tr.color.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
            .map(|k| k.curve),
        DopeKeyTarget::DeformTrack { slot_idx } => anim
            .deform_tracks
            .iter()
            .filter(|t| t.slot_index == slot_idx)
            .find_map(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
            .map(|k| k.curve),
        DopeKeyTarget::ParticleRate { slot_idx } => anim
            .particle_tracks
            .iter()
            .find(|t| t.slot_index == slot_idx)
            .and_then(|tr| tr.rate_scale.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
            .map(|k| k.curve),
        DopeKeyTarget::BlendPadXY { pad_idx } => anim
            .blend_pad_tracks
            .iter()
            .find(|t| t.pad_index == pad_idx)
            .and_then(|tr| tr.xy.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
            .map(|k| k.curve),
        DopeKeyTarget::Summary => Some(Curve::Linear),
        DopeKeyTarget::ParticleBurst { .. }
        | DopeKeyTarget::TrailActive { .. }
        | DopeKeyTarget::SlotVisible { .. }
        | DopeKeyTarget::SlotAttachment { .. }
        | DopeKeyTarget::DrawOrder => None,
    }
}

// 渲染单个选中关键帧的具体数值编辑控件（先采集变更前撤销快照，再写回骨架），返回是否有属性变更
fn edit_single_key_values(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    anim_idx: usize,
    id: DopeKeyId,
) -> bool {
    let lang = app.config.language;
    let t0 = id.time_sec();
    let mut undo = UndoCapture::default();

    match id.target {
        DopeKeyTarget::BoneChannel { bone_idx, channel } => {
            let Some(tr) = app.document.skeleton.animations[anim_idx]
                .bone_tracks
                .iter()
                .find(|t| t.bone_index == bone_idx)
            else {
                return false;
            };
            match channel {
                BoneChannelKind::Translate => {
                    let Some(k) = tr.translate.iter().find(|k| (k.time - t0).abs() < KEY_TOL) else { return false };
                    let (mut x, mut y) = (k.x, k.y);
                    let rx = ui.add(egui::DragValue::new(&mut x).speed(0.5).prefix("X ").max_decimals(1));
                    let ry = ui.add(egui::DragValue::new(&mut y).speed(0.5).prefix("Y ").max_decimals(1));
                    let ch = undo.observe_drag(&rx) | undo.observe_drag(&ry);
                    undo.apply(ui, &mut app.document.history, &app.document.skeleton);
                    if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx)
                        && let Some(k) = tr.translate.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
                    {
                        k.x = x;
                        k.y = y;
                    }
                    ch
                }
                BoneChannelKind::Rotate => {
                    let Some(k) = tr.rotate.iter().find(|k| (k.time - t0).abs() < KEY_TOL) else { return false };
                    let mut v = k.value;
                    let r = ui.add(egui::DragValue::new(&mut v).speed(0.5).suffix("°").max_decimals(1));
                    let ch = undo.observe_drag(&r);
                    undo.apply(ui, &mut app.document.history, &app.document.skeleton);
                    if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx)
                        && let Some(k) = tr.rotate.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
                    {
                        k.value = v;
                    }
                    ch
                }
                BoneChannelKind::Scale => {
                    let Some(k) = tr.scale.iter().find(|k| (k.time - t0).abs() < KEY_TOL) else { return false };
                    let (mut x, mut y) = (k.x, k.y);
                    let rx = ui.add(egui::DragValue::new(&mut x).speed(0.02).prefix("SX ").max_decimals(2));
                    let ry = ui.add(egui::DragValue::new(&mut y).speed(0.02).prefix("SY ").max_decimals(2));
                    let ch = undo.observe_drag(&rx) | undo.observe_drag(&ry);
                    undo.apply(ui, &mut app.document.history, &app.document.skeleton);
                    if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx)
                        && let Some(k) = tr.scale.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
                    {
                        k.x = x;
                        k.y = y;
                    }
                    ch
                }
                BoneChannelKind::Shear => {
                    let Some(k) = tr.shear.iter().find(|k| (k.time - t0).abs() < KEY_TOL) else { return false };
                    let (mut x, mut y) = (k.x, k.y);
                    let rx = ui.add(egui::DragValue::new(&mut x).speed(0.5).prefix("ShX ").suffix("°").max_decimals(1));
                    let ry = ui.add(egui::DragValue::new(&mut y).speed(0.5).prefix("ShY ").suffix("°").max_decimals(1));
                    let ch = undo.observe_drag(&rx) | undo.observe_drag(&ry);
                    undo.apply(ui, &mut app.document.history, &app.document.skeleton);
                    if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx)
                        && let Some(k) = tr.shear.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
                    {
                        k.x = x;
                        k.y = y;
                    }
                    ch
                }
            }
        }
        DopeKeyTarget::BoneHeader { bone_idx } => {
            let Some(tr) = app.document.skeleton.animations[anim_idx]
                .bone_tracks
                .iter()
                .find(|t| t.bone_index == bone_idx)
            else {
                return false;
            };
            let mut tr_xy = tr.translate.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| (k.x, k.y));
            let mut rot_v = tr.rotate.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.value);
            let mut sc_xy = tr.scale.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| (k.x, k.y));
            let mut sh_xy = tr.shear.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| (k.x, k.y));
            let mut ch = false;
            if let Some((x, y)) = &mut tr_xy {
                let rx = ui.add(egui::DragValue::new(x).speed(0.5).prefix("X ").max_decimals(1));
                let ry = ui.add(egui::DragValue::new(y).speed(0.5).prefix("Y ").max_decimals(1));
                ch |= undo.observe_drag(&rx) | undo.observe_drag(&ry);
            }
            if let Some(v) = &mut rot_v {
                let r = ui.add(egui::DragValue::new(v).speed(0.5).prefix("R ").suffix("°").max_decimals(1));
                ch |= undo.observe_drag(&r);
            }
            if let Some((x, y)) = &mut sc_xy {
                let rx = ui.add(egui::DragValue::new(x).speed(0.02).prefix("SX ").max_decimals(2));
                let ry = ui.add(egui::DragValue::new(y).speed(0.02).prefix("SY ").max_decimals(2));
                ch |= undo.observe_drag(&rx) | undo.observe_drag(&ry);
            }
            if let Some((x, y)) = &mut sh_xy {
                let rx = ui.add(egui::DragValue::new(x).speed(0.5).prefix("ShX ").max_decimals(1));
                let ry = ui.add(egui::DragValue::new(y).speed(0.5).prefix("ShY ").max_decimals(1));
                ch |= undo.observe_drag(&rx) | undo.observe_drag(&ry);
            }
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) {
                if let (Some((x, y)), Some(k)) = (tr_xy, tr.translate.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)) {
                    k.x = x; k.y = y;
                }
                if let (Some(v), Some(k)) = (rot_v, tr.rotate.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)) {
                    k.value = v;
                }
                if let (Some((x, y)), Some(k)) = (sc_xy, tr.scale.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)) {
                    k.x = x; k.y = y;
                }
                if let (Some((x, y)), Some(k)) = (sh_xy, tr.shear.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)) {
                    k.x = x; k.y = y;
                }
            }
            ch
        }
        DopeKeyTarget::IkTrack { constraint_idx } => {
            let Some(k) = app.document.skeleton.animations[anim_idx]
                .ik_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
                .and_then(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .copied()
            else {
                return false;
            };
            let (mut mix, mut soft, mut bend) = (k.mix, k.softness, k.bend_positive);
            let rm = ui.add(egui::DragValue::new(&mut mix).range(0.0..=1.0).speed(0.02).prefix("Mix ").max_decimals(2));
            let rs = ui.add(egui::DragValue::new(&mut soft).range(0.0..=200.0).speed(0.5).prefix("Soft ").max_decimals(1));
            let ch = undo.observe_drag(&rm)
                | undo.observe_drag(&rs)
                | undo.observe_discrete(ui.checkbox(&mut bend, lang.text("正向", "Bend+")).changed());
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].ik_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx)
                && let Some(dst) = tr.keys.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.mix = mix;
                dst.softness = soft;
                dst.bend_positive = bend;
            }
            ch
        }
        DopeKeyTarget::TransformTrack { constraint_idx } => {
            let Some(k) = app.document.skeleton.animations[anim_idx]
                .transform_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
                .and_then(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .copied()
            else {
                return false;
            };
            let (mut rm, mut tm, mut sm, mut shm) = (k.rotate_mix, k.translate_mix, k.scale_mix, k.shear_mix);
            let r1 = ui.add(egui::DragValue::new(&mut rm).range(-1.0..=1.0).speed(0.02).prefix("R ").max_decimals(2));
            let r2 = ui.add(egui::DragValue::new(&mut tm).range(-1.0..=1.0).speed(0.02).prefix("T ").max_decimals(2));
            let r3 = ui.add(egui::DragValue::new(&mut sm).range(-1.0..=1.0).speed(0.02).prefix("S ").max_decimals(2));
            let r4 = ui.add(egui::DragValue::new(&mut shm).range(-1.0..=1.0).speed(0.02).prefix("Sh ").max_decimals(2));
            let ch = undo.observe_drag(&r1) | undo.observe_drag(&r2) | undo.observe_drag(&r3) | undo.observe_drag(&r4);
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].transform_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx)
                && let Some(dst) = tr.keys.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.rotate_mix = rm;
                dst.translate_mix = tm;
                dst.scale_mix = sm;
                dst.shear_mix = shm;
            }
            ch
        }
        DopeKeyTarget::PathTrack { constraint_idx } => {
            let Some(tr) = app.document.skeleton.animations[anim_idx]
                .path_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
            else {
                return false;
            };
            let mut pos = tr.position.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.value);
            let mut spc = tr.spacing.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| k.value);
            let mut mix = tr.mix.iter().find(|k| (k.time - t0).abs() < KEY_TOL).map(|k| (k.x, k.y));
            let mut ch = false;
            if let Some(v) = &mut pos {
                let r = ui.add(egui::DragValue::new(v).speed(0.01).prefix("Pos ").max_decimals(3));
                ch |= undo.observe_drag(&r);
            }
            if let Some(v) = &mut spc {
                let r = ui.add(egui::DragValue::new(v).speed(0.01).prefix("Spc ").max_decimals(3));
                ch |= undo.observe_drag(&r);
            }
            if let Some((rx_v, tx_v)) = &mut mix {
                let r1 = ui.add(egui::DragValue::new(rx_v).range(0.0..=1.0).speed(0.02).prefix("RMix ").max_decimals(2));
                let r2 = ui.add(egui::DragValue::new(tx_v).range(0.0..=1.0).speed(0.02).prefix("TMix ").max_decimals(2));
                ch |= undo.observe_drag(&r1) | undo.observe_drag(&r2);
            }
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].path_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) {
                if let (Some(v), Some(k)) = (pos, tr.position.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)) {
                    k.value = v;
                }
                if let (Some(v), Some(k)) = (spc, tr.spacing.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)) {
                    k.value = v;
                }
                if let (Some((x, y)), Some(k)) = (mix, tr.mix.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)) {
                    k.x = x; k.y = y;
                }
            }
            ch
        }
        DopeKeyTarget::PhysicsTrack { constraint_idx } => {
            let Some(k) = app.document.skeleton.animations[anim_idx]
                .physics_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
                .and_then(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .copied()
            else {
                return false;
            };
            let (mut mix, mut wind, mut grav) = (k.mix, k.wind, k.gravity);
            let rm = ui.add(egui::DragValue::new(&mut mix).range(0.0..=1.0).speed(0.02).prefix("Mix ").max_decimals(2));
            let rw = ui.add(egui::DragValue::new(&mut wind).speed(0.5).prefix("Wind ").max_decimals(1));
            let rg = ui.add(egui::DragValue::new(&mut grav).speed(0.5).prefix("Grav ").max_decimals(1));
            let ch = undo.observe_drag(&rm) | undo.observe_drag(&rw) | undo.observe_drag(&rg);
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].physics_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx)
                && let Some(dst) = tr.keys.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.mix = mix;
                dst.wind = wind;
                dst.gravity = grav;
            }
            ch
        }
        DopeKeyTarget::SlotColor { slot_idx } => {
            let Some(k) = app.document.skeleton.animations[anim_idx]
                .slot_tracks
                .iter()
                .find(|t| t.slot_index == slot_idx)
                .and_then(|tr| tr.color.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .copied()
            else {
                return false;
            };
            let mut rgba = [k.color.r, k.color.g, k.color.b, k.color.a];
            let cr = ui.color_edit_button_rgba_unmultiplied(&mut rgba);
            let ch = undo.observe_color(ui, &cr);
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx)
                && let Some(dst) = tr.color.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.color = Color::new(rgba[0], rgba[1], rgba[2], rgba[3]);
            }
            ch
        }
        DopeKeyTarget::SlotVisible { slot_idx } => {
            let Some(mut vis) = app.document.skeleton.animations[anim_idx]
                .slot_tracks
                .iter()
                .find(|t| t.slot_index == slot_idx)
                .and_then(|tr| tr.visible.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .map(|k| k.visible)
            else {
                return false;
            };
            let ch = undo.observe_discrete(ui.checkbox(&mut vis, lang.text("可见", "Visible")).changed());
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch && let Some(tr) = app.document.skeleton.animations[anim_idx].slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx)
                && let Some(dst) = tr.visible.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.visible = vis;
            }
            ch
        }
        DopeKeyTarget::ParticleRate { slot_idx } => {
            let Some(mut pct) = app.document.skeleton.animations[anim_idx]
                .particle_tracks
                .iter()
                .find(|t| t.slot_index == slot_idx)
                .and_then(|tr| tr.rate_scale.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .map(|k| k.value * 100.0)
            else {
                return false;
            };
            let r = ui.add(
                egui::DragValue::new(&mut pct)
                    .range(0.0..=1000.0)
                    .speed(2.0)
                    .prefix(lang.text("倍率 ", "Rate "))
                    .suffix("%"),
            );
            let ch = undo.observe_drag(&r);
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch
                && let Some(tr) = app.document.skeleton.animations[anim_idx].particle_tracks.iter_mut().find(|t| t.slot_index == slot_idx)
                && let Some(dst) = tr.rate_scale.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.value = (pct / 100.0).clamp(0.0, 10.0);
            }
            ch
        }
        DopeKeyTarget::ParticleBurst { slot_idx } => {
            let Some(mut cnt) = app.document.skeleton.animations[anim_idx]
                .particle_tracks
                .iter()
                .find(|t| t.slot_index == slot_idx)
                .and_then(|tr| tr.burst.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .map(|k| k.value.round().max(0.0) as u32)
            else {
                return false;
            };
            let r = ui.add(
                egui::DragValue::new(&mut cnt)
                    .range(0..=seric_core::MAX_PARTICLES_LIMIT)
                    .prefix(lang.text("爆发 ", "Burst ")),
            );
            let ch = undo.observe_drag(&r);
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch
                && let Some(tr) = app.document.skeleton.animations[anim_idx].particle_tracks.iter_mut().find(|t| t.slot_index == slot_idx)
                && let Some(dst) = tr.burst.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.value = cnt as f32;
            }
            ch
        }
        DopeKeyTarget::SlotAttachment { slot_idx } => {
            let mut choices: Vec<Option<String>> = vec![None];
            if let Some(slot) = app.document.skeleton.slots.get(slot_idx) {
                if let Some(att) = &slot.attachment {
                    choices.push(Some(att.name().to_owned()));
                }
                for att in &slot.extra_attachments {
                    let n = Some(att.name().to_owned());
                    if !choices.contains(&n) {
                        choices.push(n);
                    }
                }
            }
            let Some(cur_name) = app.document.skeleton.animations[anim_idx]
                .slot_tracks
                .iter()
                .find(|t| t.slot_index == slot_idx)
                .and_then(|tr| tr.attachment.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .map(|k| k.name.clone())
            else {
                return false;
            };
            let cur_lbl = cur_name.as_deref().unwrap_or(lang.text("(隐藏)", "(None)"));
            let mut next_pick: Option<Option<String>> = None;
            egui::ComboBox::from_id_salt("key_inspector_slot_att")
                .width(96.0)
                .selected_text(cur_lbl)
                .show_ui(ui, |ui| {
                    for ch in &choices {
                        let lbl = ch.as_deref().unwrap_or(lang.text("(隐藏)", "(None)"));
                        if ui.selectable_label(&cur_name == ch, lbl).clicked() {
                            next_pick = Some(ch.clone());
                        }
                    }
                });
            let ch = undo.observe_discrete(next_pick.is_some());
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if let Some(np) = next_pick
                && let Some(tr) = app.document.skeleton.animations[anim_idx].slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx)
                && let Some(dst) = tr.attachment.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.name = np;
            }
            ch
        }
        DopeKeyTarget::DeformTrack { slot_idx } => {
            let count = app.document.skeleton.animations[anim_idx]
                .deform_tracks
                .iter()
                .filter(|t| t.slot_index == slot_idx)
                .find_map(|tr| tr.keys.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .map(|k| k.offsets.len())
                .unwrap_or(0);
            ui.label(
                egui::RichText::new(format!("{count} {}", lang.text("顶点偏移", "vertex offsets")))
                    .size(10.5)
                    .color(theme::palette().text_muted),
            );
            false
        }
        DopeKeyTarget::DrawOrder => {
            let count = app.document.skeleton.animations[anim_idx]
                .draw_order
                .iter()
                .find(|k| (k.time - t0).abs() < KEY_TOL)
                .map(|k| k.order.len())
                .unwrap_or(0);
            ui.label(
                egui::RichText::new(format!("{count} {}", lang.text("插槽排序", "slot order")))
                    .size(10.5)
                    .color(theme::palette().text_muted),
            );
            false
        }
        DopeKeyTarget::TrailActive { slot_idx } => {
            let Some(mut active) = app.document.skeleton.animations[anim_idx]
                .trail_tracks
                .iter()
                .find(|t| t.slot_index == slot_idx)
                .and_then(|tr| tr.active.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .map(|k| k.value > 0.5)
            else {
                return false;
            };
            let r = ui.checkbox(&mut active, lang.text("开启刀光", "Trail Active"));
            let ch = undo.observe_discrete(r.changed());
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch
                && let Some(tr) = app.document.skeleton.animations[anim_idx]
                    .trail_tracks
                    .iter_mut()
                    .find(|t| t.slot_index == slot_idx)
                && let Some(dst) = tr.active.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.value = if active { 1.0 } else { 0.0 };
            }
            ch
        }
        DopeKeyTarget::BlendPadXY { pad_idx } => {
            let Some((mut x, mut y)) = app.document.skeleton.animations[anim_idx]
                .blend_pad_tracks
                .iter()
                .find(|t| t.pad_index == pad_idx)
                .and_then(|tr| tr.xy.iter().find(|k| (k.time - t0).abs() < KEY_TOL))
                .map(|k| (k.x, k.y))
            else {
                return false;
            };
            let rx = ui.add(egui::DragValue::new(&mut x).range(-1.0..=1.0).speed(0.02).prefix("X ").fixed_decimals(2));
            let ry = ui.add(egui::DragValue::new(&mut y).range(-1.0..=1.0).speed(0.02).prefix("Y ").fixed_decimals(2));
            let ch = undo.observe_drag(&rx) | undo.observe_drag(&ry);
            undo.apply(ui, &mut app.document.history, &app.document.skeleton);
            if ch
                && let Some(tr) = app.document.skeleton.animations[anim_idx]
                    .blend_pad_tracks
                    .iter_mut()
                    .find(|t| t.pad_index == pad_idx)
                && let Some(dst) = tr.xy.iter_mut().find(|k| (k.time - t0).abs() < KEY_TOL)
            {
                dst.x = x.clamp(-1.0, 1.0);
                dst.y = y.clamp(-1.0, 1.0);
            }
            ch
        }
        DopeKeyTarget::Summary => {
            ui.label(
                egui::RichText::new(lang.text("整列关键帧（可批量改时间、曲线、复制或删除）", "Whole-column keys"))
                    .size(10.5)
                    .color(theme::palette().text_muted),
            );
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::{BoneTrack, KeyframeF32, KeyframeVec2};

    #[test]
    fn curve_edit_updates_selected_single_and_batch_keys() {
        let mut anim = Animation {
            name: "test".to_string(),
            duration: 1.0,
            bone_tracks: vec![BoneTrack {
                bone_index: 1,
                translate: vec![KeyframeVec2 { time: 0.2, x: 5.0, y: 10.0, curve: Curve::Linear }],
                rotate: vec![
                    KeyframeF32 { time: 0.2, value: 15.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.6, value: 45.0, curve: Curve::Linear },
                ],
                scale: Vec::new(),
                shear: Vec::new(),
                ..Default::default()
            }],
            slot_tracks: Vec::new(),
            deform_tracks: Vec::new(),
            ik_tracks: Vec::new(),
            transform_tracks: Vec::new(),
            path_tracks: Vec::new(),
            physics_tracks: Vec::new(),
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
            draw_order: Vec::new(),
            events: Vec::new(),
        };

        let sel = vec![
            DopeKeyId::new(DopeKeyTarget::BoneChannel { bone_idx: 1, channel: BoneChannelKind::Rotate }, 0.2),
            DopeKeyId::new(DopeKeyTarget::BoneChannel { bone_idx: 1, channel: BoneChannelKind::Translate }, 0.2),
        ];
        let n = apply_curve_to_selected_keys(&mut anim, &sel, Curve::EASE_IN_OUT);
        assert_eq!(n, 2);
        assert_eq!(anim.bone_tracks[0].rotate[0].curve, Curve::EASE_IN_OUT);
        assert_eq!(anim.bone_tracks[0].translate[0].curve, Curve::EASE_IN_OUT);
        assert_eq!(anim.bone_tracks[0].rotate[1].curve, Curve::Linear);
    }
}
