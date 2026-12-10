// 时间轴与曲线精修工具：Favor/Breakdown 偏置补间、冗余关键帧清理、X/Y 轴拆分合并与曲线值域缩放

use crate::app::{KeyChannels, SericApp};
use crate::ui::curve_editor::CurveChannel;
use eframe::egui;
use seric_core::BonePose;

// 待拆分或合并 X/Y 轴的骨骼通道类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisPairKind {
    Translate,
    Scale,
    Shear,
}

// 一键清理当前动画中与线性插值完全重合的冗余关键帧，瘦身动画体积
pub fn clean_up_current_animation_keys(app: &mut SericApp) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    app.push_history_snapshot();
    let removed = app
        .document
        .skeleton
        .animations
        .get_mut(ai)
        .map(|a| a.clean_up_redundant_keys(1e-3))
        .unwrap_or(0);
    app.refresh_pose();
    app.status_message = if removed > 0 {
        format!("已清理 {removed} 条冗余关键帧")
    } else {
        "未发现可清理的冗余关键帧".to_string()
    };
}

// 将选中骨骼的位移 / 缩放 / 斜切轨道在「耦合 XY」与「独立 X/Y 轴」之间切换
pub fn toggle_separate_xy_for_selected(app: &mut SericApp, kind: AxisPairKind) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    let bones = if app.selection.selected_bones.is_empty() {
        vec![app.selection.selected_bone]
    } else {
        app.selection.selected_bones.clone()
    };
    app.push_history_snapshot();
    let Some(anim) = app.document.skeleton.animations.get_mut(ai) else {
        return;
    };
    let mut separated_any = false;
    let mut combined_any = false;
    for bi in bones {
        let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bi) else {
            continue;
        };
        match kind {
            AxisPairKind::Translate => {
                if tr.has_separate_translate() {
                    tr.combine_translate();
                    combined_any = true;
                } else {
                    tr.separate_translate();
                    separated_any = true;
                }
            }
            AxisPairKind::Scale => {
                if tr.has_separate_scale() {
                    tr.combine_scale();
                    combined_any = true;
                } else {
                    tr.separate_scale();
                    separated_any = true;
                }
            }
            AxisPairKind::Shear => {
                if tr.has_separate_shear() {
                    tr.combine_shear();
                    combined_any = true;
                } else {
                    tr.separate_shear();
                    separated_any = true;
                }
            }
        }
    }
    app.refresh_pose();
    app.status_message = if separated_any {
        "已将选中骨骼轨道拆分为独立 X / Y 轴（可在曲线编辑器分别调整帧与缓动）".to_string()
    } else if combined_any {
        "已将独立 X / Y 轴合并回耦合轨道".to_string()
    } else {
        "当前选中骨骼尚未包含该通道的关键帧".to_string()
    };
}

// 查询某骨骼的指定通道组是否处于独立 X/Y 分离状态
pub fn is_bone_axis_separated(app: &SericApp, bone_idx: usize, kind: AxisPairKind) -> bool {
    let Some(ai) = app.document.instance.current_animation else {
        return false;
    };
    let Some(tr) = app
        .document
        .skeleton
        .animations
        .get(ai)
        .and_then(|a| a.bone_tracks.iter().find(|t| t.bone_index == bone_idx))
    else {
        return false;
    };
    match kind {
        AxisPairKind::Translate => tr.has_separate_translate(),
        AxisPairKind::Scale => tr.has_separate_scale(),
        AxisPairKind::Shear => tr.has_separate_shear(),
    }
}

// 在前后相邻关键帧之间按偏置比例（-1.0 贴向前帧，0.0 中间，+1.0 贴向后帧）生成 Breakdown 偏置补间帧
pub fn apply_favor_breakdown(app: &mut SericApp, bias: f32) -> usize {
    let Some(ai) = app.document.instance.current_animation else {
        return 0;
    };
    let now = app.document.instance.time;
    let bones = if app.selection.selected_bones.is_empty() {
        vec![app.selection.selected_bone]
    } else {
        app.selection.selected_bones.clone()
    };
    let Some(anim) = app.document.skeleton.animations.get(ai) else {
        return 0;
    };

    // 先收集选中骨骼在当前时刻前后的最近关键帧时刻
    let mut prev_t: Option<f32> = None;
    let mut next_t: Option<f32> = None;
    for &bi in &bones {
        if let Some(tr) = anim.bone_tracks.iter().find(|t| t.bone_index == bi) {
            let times = tr
                .translate
                .iter()
                .map(|k| k.time)
                .chain(tr.translate_x.iter().map(|k| k.time))
                .chain(tr.translate_y.iter().map(|k| k.time))
                .chain(tr.rotate.iter().map(|k| k.time))
                .chain(tr.scale.iter().map(|k| k.time))
                .chain(tr.scale_x.iter().map(|k| k.time))
                .chain(tr.scale_y.iter().map(|k| k.time))
                .chain(tr.shear.iter().map(|k| k.time))
                .chain(tr.shear_x.iter().map(|k| k.time))
                .chain(tr.shear_y.iter().map(|k| k.time));
            for t in times {
                if t < now - 0.005 {
                    prev_t = Some(prev_t.map_or(t, |p| p.max(t)));
                } else if t > now + 0.005 {
                    next_t = Some(next_t.map_or(t, |n| n.min(t)));
                }
            }
        }
    }
    let (Some(ta), Some(tb)) = (prev_t, next_t) else {
        return 0;
    };

    // 分别在 ta 与 tb 时刻评估选中骨骼姿态并按 alpha 混合
    let mut probe = seric_core::SkeletonInstance::new(&app.document.skeleton);
    probe.physics_enabled = false;
    probe.set_animation(&app.document.skeleton, Some(ai), false);
    probe.evaluate_at(&app.document.skeleton, ta);
    let poses_a: Vec<BonePose> = bones.iter().map(|&bi| probe.local_poses[bi]).collect();
    probe.evaluate_at(&app.document.skeleton, tb);
    let poses_b: Vec<BonePose> = bones.iter().map(|&bi| probe.local_poses[bi]).collect();

    let alpha = ((bias + 1.0) * 0.5).clamp(0.0, 1.0);
    let edits: Vec<(usize, BonePose)> = bones
        .iter()
        .enumerate()
        .map(|(i, &bi)| (bi, poses_a[i].lerp(poses_b[i], alpha)))
        .collect();

    app.push_history_snapshot();
    app.document.playing = false;
    let prev_auto = app.document.auto_key;
    app.document.auto_key = true;
    app.apply_edited_poses(&edits, KeyChannels::ALL, None);
    app.document.auto_key = prev_auto;
    app.status_message = format!(
        "已插入偏置补间帧（偏向 {:.0}%，区间 {:.2}s ~ {:.2}s）",
        bias * 100.0,
        ta,
        tb
    );
    edits.len()
}

// 渲染时间轴菜单内的 Favor / Breakdown 快捷偏置补间面板
pub fn show_favor_breakdown_menu(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let id = egui::Id::new("seric_favor_bias");
    let mut bias = ui.ctx().data(|d| d.get_temp::<f32>(id).unwrap_or(0.0));
    ui.label(
        egui::RichText::new(lang.text("在前后两帧之间生成偏置补间姿态", "Bias pose between prev & next keys"))
            .size(11.0)
            .color(crate::ui::theme::palette().text_muted),
    );
    ui.add(
        egui::Slider::new(&mut bias, -1.0..=1.0)
            .fixed_decimals(2)
            .text(lang.text("偏置 (-前/+后)", "Bias (-Prev/+Next)")),
    );
    ui.ctx().data_mut(|d| d.insert_temp(id, bias));
    ui.horizontal(|ui| {
        for (lbl, v) in [("-50%", -0.5_f32), ("0%", 0.0), ("+50%", 0.5)] {
            if ui.small_button(lbl).clicked() {
                apply_favor_breakdown(app, v);
                ui.close_menu();
            }
        }
        if ui.button(lang.text("插入补间帧", "Insert")).clicked() {
            apply_favor_breakdown(app, bias);
            ui.close_menu();
        }
    });
}

// 按指定倍率缩放曲线编辑器中选中控制点的纵轴数值（围绕平均值缩放，支持放大/衰减/反转）
pub fn scale_selected_curve_values(app: &mut SericApp, factor: f32) -> usize {
    let Some(ai) = app.document.instance.current_animation else {
        return 0;
    };
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    let sel = app.document.curve_editor.selected_keys.clone();
    if sel.is_empty() {
        return 0;
    }
    app.push_history_snapshot();

    // 按通道分组计算每通道选中控制点的均值并做缩放
    let mut by_ch: std::collections::HashMap<CurveChannel, Vec<usize>> = std::collections::HashMap::new();
    for sk in sel {
        by_ch.entry(sk.channel).or_default().push(sk.index);
    }
    let mut updated = 0usize;
    for (ch, mut indices) in by_ch {
        indices.sort_unstable();
        indices.dedup();
        let keys = crate::ui::curve_editor::math::read_channel_keys(&app.document.skeleton, ai, target, ch);
        let vals: Vec<f32> = indices.iter().filter_map(|&i| keys.get(i).map(|k| k.value)).collect();
        if vals.is_empty() {
            continue;
        }
        let pivot = if vals.len() == 1 {
            match ch {
                CurveChannel::ScaleX | CurveChannel::ScaleY => 1.0,
                _ => 0.0,
            }
        } else {
            vals.iter().sum::<f32>() / vals.len() as f32
        };
        for &idx in &indices {
            if let Some(k) = keys.get(idx) {
                let next_v = pivot + (k.value - pivot) * factor;
                crate::ui::curve_editor::math::update_key_time_value(
                    &mut app.document.skeleton,
                    ai,
                    target,
                    ch,
                    idx,
                    k.time,
                    next_v,
                );
                updated += 1;
            }
        }
    }
    if updated > 0 {
        app.refresh_pose();
        app.status_message = format!("已按 ×{factor:.2} 缩放 {updated} 个曲线关键帧数值");
    }
    updated
}
