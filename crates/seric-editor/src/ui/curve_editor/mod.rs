// 曲线编辑器面板主入口（支持底部停靠与独立可缩放弹窗、通道侧栏、切线工具栏与预设缩略图条）

mod canvas;
pub(crate) mod math;
pub mod state;

pub use state::{
    CURVE_PRESETS, CurveChannel, CurveEditorState, CurveTarget, SelectedKey, TangentMode,
};

use crate::app::{EditorMode, SericApp};
use crate::ui::icons::{self, Icon};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Sense, Shape, Stroke, Vec2};
use math::{
    insert_key_on_channel, read_channel_keys, sample_channel_value, set_key_curve,
    update_key_time_value,
};
use seric_core::{Constraint, Curve};
use seric_core::curve::sample_curve;

// 渲染独立可缩放的曲线编辑器弹出窗口（默认适中尺寸，可自由拖角缩放）
pub fn show_curve_editor_window(app: &mut SericApp, ctx: &egui::Context) {
    if !app.document.curve_editor.open_window {
        return;
    }
    if app.document.curve_editor.last_target.is_none() {
        focus_keyed_bone_if_empty(app);
    }
    let lang = app.config.language;
    let screen = ctx.screen_rect();
    let def = Vec2::new(
        800.0_f32.min(screen.width() - 80.0).max(540.0),
        360.0_f32.min(screen.height() - 120.0).max(260.0),
    );
    let pos = Pos2::new(
        screen.center().x - def.x * 0.5,
        (screen.bottom() - def.y - 42.0).max(screen.top() + 40.0),
    );
    let mut open = app.document.curve_editor.open_window;
    egui::Window::new(lang.text("曲线编辑器 · Curve Editor", "Curve Editor"))
        .id(egui::Id::new("seric_curve_window"))
        .open(&mut open)
        .resizable(true)
        .collapsible(true)
        .fade_in(theme::palette().animations)
        .fade_out(theme::palette().animations)
        .default_pos(pos)
        .default_size(def)
        .min_size(Vec2::new(540.0, 260.0))
        .max_size(screen.size() - Vec2::splat(44.0))
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(theme::palette().bg_panel)
                .stroke(Stroke::new(1.0_f32, theme::palette().border_subtle))
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            show_curve_editor_panel(app, ui);
        });
    if !open {
        app.document.curve_editor.open_window = false;
    }
}

// 渲染完整曲线编辑器面板主体（使用内部 Panel 分区，严格贴合窗口缩放尺寸，彻底消除内容溢出导致的窗口自撑大）
pub fn show_curve_editor_panel(app: &mut SericApp, ui: &mut egui::Ui) {
    let pal = theme::palette();
    egui::TopBottomPanel::top("seric_curve_toolbar_panel")
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_subheader)
                .stroke(Stroke::new(1.0_f32, pal.border_dark))
                .inner_margin(Margin::symmetric(8, 3)),
        )
        .show_inside(ui, |ui| show_curve_toolbar(app, ui));

    egui::TopBottomPanel::bottom("seric_curve_presets_panel")
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_header)
                .stroke(Stroke::new(1.0_f32, pal.border_dark))
                .inner_margin(Margin::symmetric(8, 3)),
        )
        .show_inside(ui, |ui| show_preset_strip(app, ui));

    egui::SidePanel::left("seric_curve_channels_panel")
        .resizable(false)
        .exact_width(142.0)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_subpanel)
                .stroke(Stroke::new(1.0_f32, pal.border_dark))
                .inner_margin(Margin::symmetric(5, 4)),
        )
        .show_inside(ui, |ui| show_channel_sidebar(app, ui));

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::palette().bg_panel))
        .show_inside(ui, |ui| {
            canvas::show_curve_canvas(app, ui);
        });
}

//打开曲线编辑器并切换到指定路径约束轨道
pub fn open_curve_for_path_constraint(app: &mut SericApp, constraint_idx: usize) {
    if !matches!(
        app.document.skeleton.constraints.get(constraint_idx),
        Some(Constraint::Path(_))
    ) {
        return;
    }
    let target = CurveTarget::PathConstraint(constraint_idx);
    app.document.curve_editor.path_target = Some(constraint_idx);
    app.document.curve_editor.selected_keys.clear();
    app.document.curve_editor.context_menu = None;
    app.document.curve_editor.ensure_active_channel_for(target);
    if let Some(ai) = app.document.instance.current_animation {
        let mut best_ch = None;
        let mut best_len = 0usize;
        for &ch in CurveChannel::PATH_CHANNELS.iter() {
            let n = read_channel_keys(&app.document.skeleton, ai, target, ch).len();
            if n > 0 {
                app.document.curve_editor.set_channel_visible(ch, true);
                if n > best_len {
                    best_len = n;
                    best_ch = Some(ch);
                }
            }
        }
        if let Some(ch) = best_ch {
            app.document.curve_editor.active_channel = ch;
        } else {
            app.document.curve_editor.active_channel = CurveChannel::PathPosition;
            app.document
                .curve_editor
                .set_channel_visible(CurveChannel::PathPosition, true);
        }
    }
    app.document.curve_editor.open_window = true;
    app.document.curve_editor.needs_auto_fit = true;
}

//当前选中目标无线段时自动切到含关键帧的骨骼或路径约束，并确保至少一条有帧通道处于可见状态
pub fn focus_keyed_bone_if_empty(app: &mut SericApp) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    let Some(anim) = app.document.skeleton.animations.get(ai) else {
        return;
    };

    if app.document.curve_editor.path_target.is_none() {
        let cur = app.selection.selected_bone;
        let bone_max_keys = |bi: usize| -> usize {
            anim.bone_tracks
                .iter()
                .find(|t| t.bone_index == bi)
                .map(|tr| {
                    tr.translate
                        .len()
                        .max(tr.rotate.len())
                        .max(tr.scale.len())
                        .max(tr.shear.len())
                })
                .unwrap_or(0)
        };

        if bone_max_keys(cur) < 2 {
            let best_bone = anim
                .bone_tracks
                .iter()
                .filter(|tr| tr.bone_index < app.document.skeleton.bones.len())
                .max_by_key(|tr| {
                    let peak = tr
                        .translate
                        .len()
                        .max(tr.rotate.len())
                        .max(tr.scale.len())
                        .max(tr.shear.len());
                    (
                        peak >= 2,
                        peak,
                        tr.translate.len() + tr.rotate.len() + tr.scale.len() + tr.shear.len(),
                    )
                })
                .filter(|tr| {
                    tr.translate.len() + tr.rotate.len() + tr.scale.len() + tr.shear.len() > 0
                })
                .map(|tr| tr.bone_index);
            if let Some(target_bone) = best_bone {
                app.selection.selected_bone = target_bone;
                app.selection.selected_bones = vec![target_bone];
            } else if let Some(ci) = anim
                .path_tracks
                .iter()
                .filter(|tr| {
                    matches!(
                        app.document.skeleton.constraints.get(tr.constraint_index),
                        Some(Constraint::Path(_))
                    )
                })
                .max_by_key(|tr| {
                    let peak = tr.position.len().max(tr.spacing.len()).max(tr.mix.len());
                    (peak >= 2, peak, tr.position.len() + tr.spacing.len() + tr.mix.len())
                })
                .filter(|tr| tr.position.len() + tr.spacing.len() + tr.mix.len() > 0)
                .map(|tr| tr.constraint_index)
            {
                app.document.curve_editor.path_target = Some(ci);
            }
        }
    }

    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    app.document.curve_editor.ensure_active_channel_for(target);
    let channels = CurveChannel::for_target(target);
    let has_visible_curve = channels.iter().any(|&ch| {
        app.document.curve_editor.is_channel_visible(ch)
            && read_channel_keys(&app.document.skeleton, ai, target, ch).len() >= 2
    });
    if !has_visible_curve {
        let mut best_ch = None;
        let mut best_len = 0;
        for &ch in channels {
            let n = read_channel_keys(&app.document.skeleton, ai, target, ch).len();
            if n > 0 {
                app.document.curve_editor.set_channel_visible(ch, true);
                if n > best_len {
                    best_len = n;
                    best_ch = Some(ch);
                }
            }
        }
        if let Some(ch) = best_ch {
            app.document.curve_editor.active_channel = ch;
        }
    }
    app.document.curve_editor.needs_auto_fit = true;
}

//统计某骨骼在当前动画中的关键帧总数，供曲线窗口下拉框提示
fn bone_total_keys(app: &SericApp, bone_idx: usize) -> usize {
    let Some(ai) = app.document.instance.current_animation else {
        return 0;
    };
    let Some(tr) = app
        .document
        .skeleton
        .animations
        .get(ai)
        .and_then(|a| a.bone_tracks.iter().find(|t| t.bone_index == bone_idx))
    else {
        return 0;
    };
    tr.translate.len() + tr.rotate.len() + tr.scale.len() + tr.shear.len()
}

//统计某路径约束在当前动画中的关键帧总数，供曲线窗口下拉框提示
fn path_total_keys(app: &SericApp, constraint_idx: usize) -> usize {
    let Some(ai) = app.document.instance.current_animation else {
        return 0;
    };
    let Some(tr) = app
        .document
        .skeleton
        .animations
        .get(ai)
        .and_then(|a| a.path_tracks.iter().find(|t| t.constraint_index == constraint_idx))
    else {
        return 0;
    };
    tr.position.len() + tr.spacing.len() + tr.mix.len()
}

// 渲染顶部切线模式、加删点、控制点精确坐标与适配工具栏
fn show_curve_toolbar(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    app.document.curve_editor.ensure_active_channel_for(target);
    let target_label = match target {
        CurveTarget::Bone(bi) => app
            .document
            .skeleton
            .bones
            .get(bi)
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "-".to_string()),
        CurveTarget::PathConstraint(ci) => match app.document.skeleton.constraints.get(ci) {
            Some(Constraint::Path(pc)) => format!(
                "{} {}",
                lang.text("[路径]", "[Path]"),
                pc.name
            ),
            _ => "-".to_string(),
        },
    };

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        icons::icon_inline(ui, Icon::Curve, 13.0, theme::palette().accent_warm);
                let path_entries: Vec<(usize, String, usize)> = app
                    .document
                    .skeleton
                    .constraints
                    .iter()
                    .enumerate()
                    .filter_map(|(i, c)| match c {
                        Constraint::Path(pc) => Some((i, pc.name.clone(), path_total_keys(app, i))),
                        _ => None,
                    })
                    .collect();
                let bone_entries: Vec<(usize, String, usize)> = app
                    .document
                    .skeleton
                    .bones
                    .iter()
                    .enumerate()
                    .map(|(i, b)| (i, b.name.clone(), bone_total_keys(app, i)))
                    .collect();
                let mut picked_target = target;
                let selected_col = match target {
                    CurveTarget::PathConstraint(_) => Color32::from_rgb(100, 226, 178),
                    CurveTarget::Bone(_) => theme::palette().text_primary,
                };
                egui::ComboBox::from_id_salt("seric_curve_bone_picker")
                    .selected_text(
                        egui::RichText::new(&target_label)
                            .size(11.5)
                            .strong()
                            .color(selected_col),
                    )
                    .width(142.0)
                    .show_ui(ui, |ui| {
                        if !path_entries.is_empty() {
                            ui.label(
                                egui::RichText::new(lang.text("路径约束", "Path Constraints"))
                                    .size(10.0)
                                    .color(theme::ink_color(Color32::from_rgb(100, 226, 178))),
                            );
                            for (ci, name, count) in &path_entries {
                                let label = if *count > 0 {
                                    format!("{} {name} ({count})", lang.text("[路径]", "[Path]"))
                                } else {
                                    format!("{} {name}", lang.text("[路径]", "[Path]"))
                                };
                                let text = egui::RichText::new(label).size(11.5).color(if *count > 0 {
                                    theme::ink_color(Color32::from_rgb(100, 226, 178))
                                } else {
                                    theme::palette().text_muted
                                });
                                let item = CurveTarget::PathConstraint(*ci);
                                if ui.selectable_label(picked_target == item, text).clicked() {
                                    picked_target = item;
                                }
                            }
                            ui.separator();
                        }
                        for (bi, name, count) in &bone_entries {
                            let label = if *count > 0 {
                                format!("{name} ({count})")
                            } else {
                                name.clone()
                            };
                            let text = egui::RichText::new(label).size(11.5).color(if *count > 0 {
                                theme::palette().text_primary
                            } else {
                                theme::palette().text_muted
                            });
                            let item = CurveTarget::Bone(*bi);
                            if ui.selectable_label(picked_target == item, text).clicked() {
                                picked_target = item;
                            }
                        }
                    });
                if picked_target != target {
                    match picked_target {
                        CurveTarget::Bone(bi) => {
                            app.document.curve_editor.path_target = None;
                            app.selection.selected_bone = bi;
                            app.selection.selected_bones = vec![bi];
                        }
                        CurveTarget::PathConstraint(ci) => {
                            app.document.curve_editor.path_target = Some(ci);
                        }
                    }
                    app.document.curve_editor.ensure_active_channel_for(picked_target);
                    app.document.curve_editor.needs_auto_fit = true;
                }
                ui.separator();

                if svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::KeyAdd,
                    13.5,
                    Color32::from_rgb(92, 224, 152),
                    lang.text(
                        "在当前播放头位置向激活通道插入控制点（也可直接在曲线上双击加点）",
                        "Insert keyframe at playhead on active channel (or double-click curve)",
                    ),
                )
                .clicked()
                {
                    insert_key_at_playhead(app, app.document.curve_editor.active_channel);
                }

                let has_sel = !app.document.curve_editor.selected_keys.is_empty();
                if ui
                    .add_enabled_ui(has_sel, |ui| {
                        svg_icons::svg_icon_btn(
                            ui,
                            SvgIcon::Trash,
                            13.0,
                            theme::AUTO_KEY_RED,
                            lang.text("删除选中控制点 (Delete)", "Delete selected keys (Delete)"),
                        )
                    })
                    .inner
                    .clicked()
                {
                    canvas::delete_selected_keys(app);
                }

                if has_sel {
                    ui.separator();
                    for (lbl, factor, tip) in [
                        ("×0.85", 0.85_f32, lang.text("缩小选中关键帧振幅", "Scale selected key values ×0.85")),
                        ("×1.15", 1.15_f32, lang.text("放大选中关键帧振幅", "Scale selected key values ×1.15")),
                        ("×-1", -1.0_f32, lang.text("镜像反转选中关键帧数值", "Invert selected key values")),
                    ] {
                        if ui.small_button(lbl).on_hover_text(tip).clicked() {
                            crate::ui::timeline_polish::scale_selected_curve_values(app, factor);
                        }
                    }
                }
                if let CurveTarget::Bone(bi) = target {
                    let pair = match app.document.curve_editor.active_channel {
                        CurveChannel::PosX | CurveChannel::PosY => Some(crate::ui::timeline_polish::AxisPairKind::Translate),
                        CurveChannel::ScaleX | CurveChannel::ScaleY => Some(crate::ui::timeline_polish::AxisPairKind::Scale),
                        CurveChannel::ShearX | CurveChannel::ShearY => Some(crate::ui::timeline_polish::AxisPairKind::Shear),
                        _ => None,
                    };
                    if let Some(kind) = pair {
                        let sep = crate::ui::timeline_polish::is_bone_axis_separated(app, bi, kind);
                        let lbl = if sep {
                            lang.text("合并 XY", "Combine XY")
                        } else {
                            lang.text("拆分 X/Y", "Separate X/Y")
                        };
                        if ui
                            .small_button(lbl)
                            .on_hover_text(lang.text("在耦合 XY 与独立 X/Y 轴轨道之间切换", "Toggle coupled XY vs independent X/Y axis curves"))
                            .clicked()
                        {
                            crate::ui::timeline_polish::toggle_separate_xy_for_selected(app, kind);
                        }
                    }
                }

                ui.separator();

                // 查询主选控制点当前切线模式用于按钮高亮
                let active_mode = current_selected_tangent_mode(app);
                for mode in [
                    TangentMode::Auto,
                    TangentMode::Aligned,
                    TangentMode::Broken,
                    TangentMode::Linear,
                    TangentMode::Step,
                ] {
                    let selected = has_sel && active_mode == Some(mode);
                    let resp = ui.add_enabled(
                        has_sel,
                        egui::Button::new(
                            egui::RichText::new(mode.label(lang))
                                .size(10.5)
                                .color(if selected { Color32::WHITE } else { theme::palette().text_primary }),
                        )
                        .fill(if selected { theme::palette().accent_primary } else { theme::palette().bg_input })
                        .corner_radius(CornerRadius::same(3))
                        .small(),
                    );
                    if resp.clicked() {
                        canvas::apply_tangent_mode_to_selected(app, mode);
                    }
                }
                if ui
                    .add_enabled(
                        has_sel,
                        egui::Button::new(egui::RichText::new(lang.text("扁平", "Flat")).size(10.5))
                            .fill(theme::palette().bg_input)
                            .corner_radius(CornerRadius::same(3))
                            .small(),
                    )
                    .on_hover_text(lang.text("将选中点双侧切线拉平（水平切线）", "Flatten both tangents"))
                    .clicked()
                {
                    canvas::apply_flat_to_selected(app);
                }

                // 选中控制点时直接提供精确时间/数值拖拽框
                if let Some(sk) = app.document.curve_editor.primary_selected()
                    && let Some(ai) = app.document.instance.current_animation
                {
                    let cur_target = app
                        .document
                        .curve_editor
                        .active_target(app.selection.selected_bone, &app.document.skeleton);
                    let keys = read_channel_keys(&app.document.skeleton, ai, cur_target, sk.channel);
                    if let Some(k) = keys.get(sk.index).copied() {
                        ui.separator();
                        let mut t = k.time;
                        let mut v = k.value;
                        ui.label(egui::RichText::new("t").size(10.5).color(theme::palette().text_muted));
                        let t_resp = ui.add(
                            egui::DragValue::new(&mut t)
                                .speed(0.01)
                                .range(0.0..=120.0)
                                .suffix("s")
                                .max_decimals(3),
                        );
                        ui.label(egui::RichText::new("v").size(10.5).color(sk.channel.color()));
                        let v_speed = if sk.channel.is_unit_ratio() {
                            0.01
                        } else if matches!(sk.channel, CurveChannel::ScaleX | CurveChannel::ScaleY) {
                            0.02
                        } else {
                            0.5
                        };
                        let v_resp = ui.add(
                            egui::DragValue::new(&mut v)
                                .speed(v_speed)
                                .suffix(sk.channel.unit())
                                .max_decimals(3),
                        );
                        let started = t_resp.drag_started() || v_resp.drag_started();
                        let stopped = t_resp.drag_stopped() || v_resp.drag_stopped();
                        let direct_edit = crate::ui::shared_widgets::is_direct_edit(&t_resp)
                            || crate::ui::shared_widgets::is_direct_edit(&v_resp);
                        if started {
                            app.document.history.begin_drag(&app.document.skeleton);
                        }
                        if direct_edit && !started && !stopped {
                            app.push_history_snapshot();
                        }
                        if t_resp.changed() || v_resp.changed() {
                            if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
                                app.switch_editor_mode(EditorMode::Animate);
                            }
                            let new_idx = update_key_time_value(
                                &mut app.document.skeleton,
                                ai,
                                cur_target,
                                sk.channel,
                                sk.index,
                                t,
                                v,
                            );
                            app.document.curve_editor.move_tangent_mode(
                                cur_target,
                                sk.channel,
                                k.time,
                                t,
                            );
                            if let Some(last) = app.document.curve_editor.selected_keys.last_mut() {
                                last.index = new_idx;
                            }
                            app.refresh_pose();
                        }
                        if stopped {
                            app.document.history.end_drag(true);
                        }
                    }
                }

                ui.separator();
                if svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::FitView,
                    13.5,
                    theme::palette().text_primary,
                    lang.text("自动缩放适配全部可见曲线", "Auto-frame visible curves"),
                )
                .clicked()
                {
                    canvas::auto_fit_view(app);
                }
    });
}

// 渲染左侧通道显隐、激活切换与快速加点列表
fn show_channel_sidebar(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let ai = app.document.instance.current_animation;
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    app.document.curve_editor.ensure_active_channel_for(target);
    let channels = CurveChannel::for_target(target);

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for &ch in channels {
            let count = ai
                .map(|a| read_channel_keys(&app.document.skeleton, a, target, ch).len())
                .unwrap_or(0);
            let visible = app.document.curve_editor.is_channel_visible(ch);
            let active = app.document.curve_editor.active_channel == ch;
            let row_fill = if active {
                Color32::from_rgb(48, 66, 94)
            } else {
                Color32::TRANSPARENT
            };

            egui::Frame::new()
                .fill(row_fill)
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::symmetric(4, 2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let eye = if visible { Icon::EyeOpen } else { Icon::EyeClosed };
                        let eye_col = if visible {
                            ch.color()
                        } else {
                            Color32::from_rgb(86, 92, 106)
                        };
                        if icons::flat_icon_button(
                            ui,
                            eye,
                            11.0,
                            eye_col,
                            lang.text("显示 / 隐藏该曲线通道", "Toggle channel visibility"),
                        )
                        .clicked()
                        {
                            app.document.curve_editor.set_channel_visible(ch, !visible);
                            app.document.curve_editor.needs_auto_fit = true;
                        }

                        let lbl_col = if active {
                            Color32::WHITE
                        } else if visible {
                            theme::palette().text_primary
                        } else {
                            theme::palette().text_muted
                        };
                        let resp = ui.add(
                            egui::Label::new(
                                egui::RichText::new(ch.label(lang)).size(11.0).color(lbl_col),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if resp.clicked() {
                            app.document.curve_editor.active_channel = ch;
                            app.document.curve_editor.set_channel_visible(ch, true);
                        }
                        if resp.double_clicked() {
                            for &other in channels {
                                app.document.curve_editor.set_channel_visible(other, other == ch);
                            }
                            app.document.curve_editor.active_channel = ch;
                            app.document.curve_editor.needs_auto_fit = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icons::flat_icon_button(
                                ui,
                                Icon::Plus,
                                10.0,
                                theme::palette().text_muted,
                                lang.text("在当前时间插入此通道控制点", "Add keyframe at playhead"),
                            )
                            .clicked()
                            {
                                insert_key_at_playhead(app, ch);
                            }
                            if count > 0 {
                                ui.label(
                                    egui::RichText::new(format!("{count}"))
                                        .size(10.0)
                                        .color(ch.color()),
                                );
                            }
                        });
                    });
                });
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if svg_icons::svg_icon_btn(
                ui,
                SvgIcon::ListAll,
                13.0,
                theme::palette().text_primary,
                lang.text("显示全部通道", "Show All Channels"),
            )
            .clicked()
            {
                for &ch in channels {
                    app.document.curve_editor.set_channel_visible(ch, true);
                }
                app.document.curve_editor.needs_auto_fit = true;
            }
            if svg_icons::svg_icon_btn(
                ui,
                SvgIcon::Solo,
                13.0,
                theme::palette().accent_warm,
                lang.text("仅显示当前激活通道", "Solo Active Channel"),
            )
            .clicked()
            {
                let cur = app.document.curve_editor.active_channel;
                for &ch in channels {
                    app.document.curve_editor.set_channel_visible(ch, ch == cur);
                }
                app.document.curve_editor.needs_auto_fit = true;
            }
        });
    });
}

// 渲染底部预设曲线缩略图条（点击直接应用到选中关键帧或当前段）
fn show_preset_strip(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(
            egui::RichText::new(lang.text("曲线预设", "Presets"))
                .size(10.5)
                .color(theme::palette().text_muted),
        );
        for preset in CURVE_PRESETS {
            let tip = lang.text(preset.name_zh, preset.name_en);
            let active = app.document.active_curve == preset.curve;
            if mini_curve_preset_button(ui, preset.curve, active, tip).clicked() {
                app.document.active_curve = preset.curve;
                apply_preset_curve(app, preset.curve);
            }
        }
        // 用户自定义收藏的贝塞尔曲线预设
        let mut apply_custom = None;
        let mut remove_custom = None;
        for (idx, (name, c)) in app.config.custom_curve_presets.iter().enumerate() {
            let curve = Curve::Bezier { cx1: c[0], cy1: c[1], cx2: c[2], cy2: c[3] };
            let active = app.document.active_curve == curve;
            let resp = mini_curve_preset_button(ui, curve, active, &format!("{name}（右键删除）"));
            if resp.clicked() {
                apply_custom = Some(curve);
            } else if resp.secondary_clicked() {
                remove_custom = Some(idx);
            }
        }
        if let Some(curve) = apply_custom {
            app.document.active_curve = curve;
            apply_preset_curve(app, curve);
        }
        if let Some(idx) = remove_custom {
            app.config.custom_curve_presets.remove(idx);
            app.save_config();
        }
        if let Curve::Bezier { cx1, cy1, cx2, cy2 } = app.document.active_curve
            && ui
                .small_button(lang.text("+ 收藏", "+ Save"))
                .on_hover_text(lang.text("将当前贝塞尔缓动曲线保存为常用预设", "Save current Bezier curve as custom preset"))
                .clicked()
        {
            let name = format!("自定义 #{}", app.config.custom_curve_presets.len() + 1);
            app.config.custom_curve_presets.push((name, [cx1, cy1, cx2, cy2]));
            app.save_config();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            svg_icons::svg_icon_btn(
                ui,
                SvgIcon::Help,
                13.5,
                theme::palette().text_muted,
                lang.text(
                    "操作提示：\n• 双击曲线或空白处：插入控制点\n• 拖动曲线本体或手柄：实时弯曲形变\n• 按住 Alt 拖手柄：断开对称折角\n• 按住 Shift 拖点：锁定单轴移动\n• 中键 / 右键拖动：平移画布\n• 滚轮缩放（Ctrl 横轴 / Shift 纵轴）",
                    "Controls:\n• Double-click: Insert key\n• Drag curve/handles: Reshape\n• Alt+Drag handle: Break tangent\n• Shift+Drag key: Lock axis\n• MMB/RMB drag: Pan\n• Wheel: Zoom (Ctrl X / Shift Y)",
                ),
            );
        });
    });
}

// 绘制带真实微缩贝塞尔形状的预设图标按钮
fn mini_curve_preset_button(
    ui: &mut egui::Ui,
    curve: Curve,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 22.0), Sense::click());
    let fill = if active {
        Color32::from_rgb(48, 76, 118)
    } else if resp.hovered() {
        theme::palette().bg_input_hover
    } else {
        theme::palette().bg_input
    };
    let border = if active {
        theme::palette().accent_primary
    } else {
        theme::palette().border_subtle
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), fill);
    p.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

    let inner = rect.shrink2(Vec2::new(5.0, 4.0));
    let mut pts = Vec::with_capacity(17);
    for i in 0..=16 {
        let u = i as f32 / 16.0;
        let y = sample_curve(curve, u).clamp(-0.25, 1.35);
        let sy = inner.bottom() - ((y + 0.1) / 1.25).clamp(0.0, 1.0) * inner.height();
        pts.push(Pos2::new(inner.left() + u * inner.width(), sy));
    }
    p.add(Shape::line(
        pts,
        Stroke::new(1.5_f32, if active { Color32::WHITE } else { theme::palette().accent_warm }),
    ));
    resp.on_hover_text(tooltip)
}

// 在当前播放头时间向指定通道插入控制点
fn insert_key_at_playhead(app: &mut SericApp, ch: CurveChannel) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    let time = (app.document.instance.time * 100.0).round() / 100.0;
    let val = sample_channel_value(&app.document.skeleton, ai, target, ch, time).unwrap_or_else(|| {
        match target {
            CurveTarget::Bone(bi) => app
                .document
                .skeleton
                .bones
                .get(bi)
                .map(|b| ch.setup_value(&b.setup))
                .unwrap_or(0.0),
            CurveTarget::PathConstraint(ci) => match app.document.skeleton.constraints.get(ci) {
                Some(Constraint::Path(pc)) => {
                    let (pos, spc, mr, mp) = app.effective_path_state(ci, pc);
                    match ch {
                        CurveChannel::PathPosition => pos,
                        CurveChannel::PathSpacing => spc,
                        CurveChannel::PathMixRotate => mr,
                        CurveChannel::PathMixPosition => mp,
                        _ => 0.0,
                    }
                }
                _ => 0.0,
            },
        }
    });
    app.push_history_snapshot();
    if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
        app.switch_editor_mode(EditorMode::Animate);
    }
    if let Some(idx) = insert_key_on_channel(
        &mut app.document.skeleton,
        ai,
        target,
        ch,
        time,
        val,
        app.document.active_curve,
        true,
    ) {
        app.document.curve_editor.active_channel = ch;
        app.document.curve_editor.set_channel_visible(ch, true);
        app.document.curve_editor.selected_keys = vec![SelectedKey { channel: ch, index: idx }];
        app.document.curve_editor
            .set_tangent_mode(target, ch, time, TangentMode::Aligned);
        app.refresh_pose();
        app.status_message = format!(
            "已在 {} @ {time:.2}s 插入控制点",
            ch.label(app.config.language)
        );
    }
}

// 将预设曲线应用到全部选中控制点（若未选中点则应用到当前激活通道播放头所在段）
fn apply_preset_curve(app: &mut SericApp, curve: Curve) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    let mode = match curve {
        Curve::Linear => TangentMode::Linear,
        Curve::Step => TangentMode::Step,
        Curve::Bezier { .. } => TangentMode::Aligned,
    };

    if !app.document.curve_editor.selected_keys.is_empty() {
        app.push_history_snapshot();
        let selected = app.document.curve_editor.selected_keys.clone();
        for sk in selected {
            let key_time = read_channel_keys(&app.document.skeleton, ai, target, sk.channel)
                .get(sk.index)
                .map(|k| k.time);
            set_key_curve(&mut app.document.skeleton, ai, target, sk.channel, sk.index, curve);
            if let Some(kt) = key_time {
                app.document.curve_editor
                    .set_tangent_mode(target, sk.channel, kt, mode);
            }
        }
        app.refresh_pose();
        return;
    }

    let ch = app.document.curve_editor.active_channel;
    let keys = read_channel_keys(&app.document.skeleton, ai, target, ch);
    if keys.len() >= 2 {
        let pos = keys.partition_point(|k| k.time <= app.document.instance.time).saturating_sub(1);
        let seg = pos.min(keys.len() - 2);
        app.push_history_snapshot();
        set_key_curve(&mut app.document.skeleton, ai, target, ch, seg, curve);
        app.document.curve_editor.set_tangent_mode(target, ch, keys[seg].time, mode);
        app.refresh_pose();
    }
}

fn current_selected_tangent_mode(app: &SericApp) -> Option<TangentMode> {
    let sk = app.document.curve_editor.primary_selected()?;
    let ai = app.document.instance.current_animation?;
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    let keys = read_channel_keys(&app.document.skeleton, ai, target, sk.channel);
    let k = keys.get(sk.index)?;
    Some(
        app.document.curve_editor
            .tangent_mode_for(target, sk.channel, k.time, k.curve),
    )
}
