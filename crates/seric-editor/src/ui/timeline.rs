// 底部时间轴与多骨骼/IK/物理摄影表（播放头、分通道 Auto-Key、脏帧提示）

use crate::app::{EditorMode, KeyChannels, PropertyTab, SericApp, TimelineScope};
use crate::config::keymap::ShortcutAction;
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets::{
    self, ROLE_IK_CHAIN, ROLE_IK_TGT, ROLE_PHYS, record_drag_or_edit_undo,
};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use crate::ui::timeline_key_inspector::{
    InspectorAction, apply_curve_to_selected_keys, curve_label, curve_presets,
    show_selected_keyframe_inspector, sync_selection_from_dope_target,
};
use crate::ui::timeline_ops::{
    BoneChannelKind, DopeDragMode, DopeKeyId, DopeKeyTarget, DopesheetState, apply_batch_retime,
    collect_target_times, index_selected_times, quantize_ms, copy_selected_keys, delete_selected_dope_keys,
    offset_cycle_tracks, paste_clipboard_keys, repeat_selected_to_end,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use seric_core::Constraint;

const CHANNEL_W: f32 = 164.0;
const RULER_H: f32 = 24.0;
const ROW_H: f32 = 20.0;

// 摄影表行类型定义
enum DopeRow {
    Summary,
    BoneHeader {
        bone_idx: usize,
        tag: &'static str,
        tag_col: Color32,
        is_primary: bool,
    },
    BoneChannel {
        bone_idx: usize,
        channel: KeyChannels,
        label: &'static str,
        dot_col: Color32,
    },
    IkTrack {
        constraint_idx: usize,
        label: String,
    },
    TransformTrack {
        constraint_idx: usize,
        label: String,
    },
    PathTrack {
        constraint_idx: usize,
        label: String,
    },
    PhysicsTrack {
        constraint_idx: usize,
        label: String,
    },
    SlotColor {
        slot_idx: usize,
        label: String,
    },
    SlotVisible {
        slot_idx: usize,
        label: String,
    },
    SlotAttachment {
        slot_idx: usize,
        label: String,
    },
    DeformTrack {
        slot_idx: usize,
        label: String,
    },
    ParticleRate {
        slot_idx: usize,
        label: String,
    },
    ParticleBurst {
        slot_idx: usize,
        label: String,
    },
    TrailActive {
        slot_idx: usize,
        label: String,
    },
    BlendPadXY {
        pad_idx: usize,
        label: String,
    },
    DrawOrder,
    AudioTrack {
        track_idx: usize,
        label: String,
    },
}

// 渲染底部时间轴面板
pub fn show_timeline(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let duration = app.current_duration();
    let cur_anim_idx = app.document.instance.current_animation;
    app.document.dopesheet.sync_view_bounds(cur_anim_idx, duration);

    // 顶部控制条（左区：动画切换 / 播放传输 / 自动K帧与曲线；右区：当前时间与帧号，宽窄自适应零重叠）
    let pal = theme::palette();
    egui::Frame::new()
        .fill(pal.bg_subheader)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let wide_bar = avail_w >= 680.0;
            let draw_left_controls = |app: &mut SericApp, ui: &mut egui::Ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                ui.spacing_mut().button_padding = Vec2::new(5.0, 2.0);

                // 动画快捷切换组
                let anim_count = app.document.skeleton.animations.len();
                let cur_idx = app.document.instance.current_animation;
                let mut switch_to: Option<usize> = None;

                if anim_count > 0 {
                    if svg_icons::svg_icon_btn(
                        ui,
                        SvgIcon::ArrowLeft,
                        12.0,
                        theme::palette().text_primary,
                        lang.text("切换到上一个动画", "Previous Animation"),
                    )
                    .clicked()
                    {
                        let cur = cur_idx.unwrap_or(0);
                        switch_to = Some((cur + anim_count - 1) % anim_count);
                    }

                    let selected_text = cur_idx
                        .and_then(|i| app.document.skeleton.animations.get(i))
                        .map(|a| format!("{} ({:.2}s)", a.name, a.duration))
                        .unwrap_or_else(|| lang.text("无动画", "No Animation").to_string());

                    let clip_selector = egui::ComboBox::from_id_salt("timeline_anim_selector")
                        .width(118.0)
                        .selected_text(selected_text)
                        .show_ui(ui, |ui| {
                            for i in 0..anim_count {
                                let a = &app.document.skeleton.animations[i];
                                let label = format!("{}  ({:.2}s)", a.name, a.duration);
                                if ui.selectable_label(cur_idx == Some(i), label).clicked() {
                                    switch_to = Some(i);
                                }
                            }
                        });
                    app.record_tutorial_target("timeline_clip", clip_selector.response.rect);

                    if svg_icons::svg_icon_btn(
                        ui,
                        SvgIcon::ArrowRight,
                        12.0,
                        theme::palette().text_primary,
                        lang.text("切换到下一个动画", "Next Animation"),
                    )
                    .clicked()
                    {
                        let cur = cur_idx.unwrap_or(0);
                        switch_to = Some((cur + 1) % anim_count);
                    }
                }
                if svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Plus,
                    12.5,
                    theme::palette().accent_warm,
                    lang.text("新建动画片段", "New Animation"),
                )
                .clicked()
                {
                    app.add_new_animation();
                }

                if let Some(target_idx) = switch_to {
                    app.switch_animation(target_idx);
                }
                ui.separator();

                // 播放传输与倍速
                let start_tip = app.config.keymap.tooltip(lang.text("回到起点", "Jump to Start"), ShortcutAction::JumpStart);
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::SkipStart,
                    Vec2::new(24.0, 22.0),
                    13.0,
                    false,
                    theme::palette().accent_primary,
                    theme::palette().text_primary,
                    &start_tip,
                )
                .clicked()
                {
                    app.seek_to_time(0.0);
                }
                let play_tip = app.config.keymap.tooltip(lang.text("播放 / 暂停", "Play / Pause"), ShortcutAction::PlayPause);
                let play_resp = svg_icons::svg_toggle_btn(
                    ui,
                    if app.document.playing { SvgIcon::Pause } else { SvgIcon::Play },
                    Vec2::new(28.0, 22.0),
                    13.0,
                    app.document.playing,
                    theme::palette().accent_primary,
                    theme::palette().text_primary,
                    &play_tip,
                );
                app.record_tutorial_target("timeline_play", play_resp.rect);
                if play_resp.clicked() {
                    if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
                        app.switch_editor_mode(EditorMode::Animate);
                    }
                    app.toggle_playback();
                    if app.document.playing {
                        app.clear_pending_manual_edits();
                    }
                }
                let end_tip = app.config.keymap.tooltip(lang.text("跳到末尾", "Jump to End"), ShortcutAction::JumpEnd);
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::SkipEnd,
                    Vec2::new(24.0, 22.0),
                    13.0,
                    false,
                    theme::palette().accent_primary,
                    theme::palette().text_primary,
                    &end_tip,
                )
                .clicked()
                {
                    app.seek_to_time(duration);
                }
                let loop_tip = app.config.keymap.tooltip(lang.text("循环播放", "Loop Playback"), ShortcutAction::ToggleLoop);
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::LoopPlay,
                    Vec2::new(24.0, 22.0),
                    13.5,
                    app.document.instance.looping,
                    theme::palette().accent_primary,
                    theme::palette().text_muted,
                    &loop_tip,
                )
                .clicked()
                {
                    app.document.instance.looping = !app.document.instance.looping;
                }
                let spd = app.document.dopesheet.playback_speed;
                egui::ComboBox::from_id_salt("timeline_playback_speed")
                    .width(48.0)
                    .selected_text(egui::RichText::new(format!("{spd:.2}x").replace(".00", "")).size(10.5))
                    .show_ui(ui, |ui| {
                        for v in [0.25_f32, 0.5, 1.0, 1.5, 2.0] {
                            let lbl = format!("{v}x");
                            if ui.selectable_label((spd - v).abs() < 1e-3, lbl).clicked() {
                                app.document.dopesheet.playback_speed = v;
                            }
                        }
                    });

                ui.separator();

                // 分通道自动关键帧录制、IK 链同步、轨道范围与曲线窗口
                let auto_tip = app.config.keymap.tooltip(
                    lang.text(
                        "自动关键帧（按通道精准写入）：开启后仅写入实际改动的通道，拖拽 IK 链骨时自动写目标骨位置",
                        "Auto Keying (Per-Channel): keys only modified channels and redirects IK chain drags to target",
                    ),
                    ShortcutAction::ToggleAutoKey,
                );
                let auto_key_button = svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::Record,
                    Vec2::new(24.0, 22.0),
                    13.5,
                    app.document.auto_key,
                    theme::AUTO_KEY_RED,
                    theme::palette().text_muted,
                    &auto_tip,
                );
                app.record_tutorial_target("timeline_auto_key", auto_key_button.rect.intersect(ui.clip_rect()));
                if auto_key_button.clicked() {
                    app.document.auto_key = !app.document.auto_key;
                    app.status_message = if app.document.auto_key {
                        lang.text("自动关键帧已开启（按通道写入）", "Auto-Key ON (Per-Channel)").to_string()
                    } else {
                        lang.text("自动关键帧已关闭（改动将暂存等待写入）", "Auto-Key OFF (Changes marked dirty)").to_string()
                    };
                }
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::Ik,
                    Vec2::new(24.0, 22.0),
                    13.5,
                    app.document.auto_key_bake_ik,
                    theme::palette().accent_primary,
                    theme::palette().text_muted,
                    lang.text(
                        "IK+链：关闭时自动插帧仅写目标骨位移（推荐）；开启时同步写入 IK 链骨旋转",
                        "IK+Chain: OFF keys IK target only; ON also bakes solved IK chain rotations",
                    ),
                )
                .clicked()
                {
                    app.document.auto_key_bake_ik = !app.document.auto_key_bake_ik;
                }
                let is_all = app.document.timeline_scope == TimelineScope::AllKeyed;
                if svg_icons::svg_toggle_btn(
                    ui,
                    if is_all { SvgIcon::ListAll } else { SvgIcon::Filter },
                    Vec2::new(24.0, 22.0),
                    13.5,
                    is_all,
                    theme::palette().accent_primary,
                    theme::palette().text_muted,
                    lang.text(
                        "切换摄影表范围：全部有关键帧轨道 / 仅当前选中及关联 IK、物理轨道",
                        "Toggle Dope Sheet scope: All Keyed Tracks / Selected & Related Only",
                    ),
                )
                .clicked()
                {
                    app.document.timeline_scope = if is_all {
                        TimelineScope::SelectedAndRelated
                    } else {
                        TimelineScope::AllKeyed
                    };
                }
                if !app.document.dirty_bones.is_empty()
                    && svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::Check,
                        Color32::WHITE,
                        &format!("{}", app.document.dirty_bones.len()),
                        true,
                        theme::AUTO_KEY_RED,
                        lang.text(
                            "提交全部未写入的手动改动到当前时间",
                            "Commit all unsaved manual bone edits at current time",
                        ),
                    )
                    .clicked()
                {
                    app.commit_dirty_keyframes();
                }
                let curve_open = app.document.curve_editor.open_window;
                let graph_tip = app.config.keymap.tooltip(
                    lang.text("弹出 / 关闭曲线编辑器窗口", "Toggle Curve Editor Window"),
                    ShortcutAction::ToggleGraphEditor,
                );
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::Curve,
                    Vec2::new(24.0, 22.0),
                    14.0,
                    curve_open,
                    theme::palette().accent_primary,
                    theme::palette().accent_warm,
                    &graph_tip,
                )
                .clicked()
                {
                    app.toggle_curve_window();
                }
            };

            let draw_timecode = |app: &SericApp, ui: &mut egui::Ui| {
                let fps = app.config.default_fps.max(1) as f32;
                let cur_frame = (app.document.instance.time * fps).round() as u32;
                let end_frame = (duration * fps).round().max(1.0) as u32;
                egui::Frame::new()
                    .fill(pal.bg_input)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!("{:.2}s  F{cur_frame}", app.document.instance.time))
                                .size(11.0)
                                .strong()
                                .color(theme::palette().accent_warm),
                        );
                    });
                ui.label(
                    egui::RichText::new(format!("/ {:.2}s ({end_frame}f)", duration))
                        .size(11.0)
                        .color(pal.text_muted),
                );
            };

            if wide_bar {
                let right_w = 176.0_f32;
                let row_h = 24.0_f32;
                let (row_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::hover());
                let left_rect = Rect::from_min_max(
                    row_rect.min,
                    Pos2::new((row_rect.right() - right_w - 6.0).max(row_rect.left() + 40.0), row_rect.bottom()),
                );
                let right_rect = Rect::from_min_max(
                    Pos2::new(left_rect.right() + 6.0, row_rect.top()),
                    row_rect.max,
                );
                let mut left_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("timeline_bar1_left")
                        .max_rect(left_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                left_ui.set_clip_rect(left_rect);
                draw_left_controls(app, &mut left_ui);

                let mut right_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("timeline_bar1_right")
                        .max_rect(right_rect)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                right_ui.set_clip_rect(right_rect);
                right_ui.spacing_mut().item_spacing.x = 4.0;
                let fps = app.config.default_fps.max(1) as f32;
                let cur_frame = (app.document.instance.time * fps).round() as u32;
                let end_frame = (duration * fps).round().max(1.0) as u32;
                right_ui.label(
                    egui::RichText::new(format!("/ {:.2}s ({end_frame}f)", duration))
                        .size(11.0)
                        .color(pal.text_muted),
                );
                egui::Frame::new()
                    .fill(pal.bg_input)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(&mut right_ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!("{:.2}s  F{cur_frame}", app.document.instance.time))
                                .size(11.0)
                                .strong()
                                .color(theme::palette().accent_warm),
                        );
                    });
            } else {
                ui.horizontal_wrapped(|ui| {
                    draw_left_controls(app, ui);
                    ui.separator();
                    draw_timecode(app, ui);
                });
            }
        });

    // 摄影表扩展工具条（倍速 | 帧/秒与帧吸附 | 预览循环区间 | 多帧批量操作与循环偏移 | 横向缩放）
    show_dopesheet_tools_bar(app, ui, duration);

    // 选中关键帧属性编辑条（单帧改时间/数值/曲线，多帧批量改曲线、复制粘贴、Delete 删除）
    match show_selected_keyframe_inspector(app, ui, duration) {
        InspectorAction::Copy => dopesheet_copy(app),
        InspectorAction::Paste => dopesheet_paste(app, duration),
        InspectorAction::RepeatToEnd => dopesheet_repeat_to_end(app),
        InspectorAction::Delete => dopesheet_delete_selected(app),
        InspectorAction::ClearSelection => app.document.dopesheet.selected_keys.clear(),
        InspectorAction::None => {}
    }

    // 音频轨道存在时在标尺上方提供紧凑 BPM / 起始偏移 / 静音 / 自动口型 / 删除微调条
    if !app.document.skeleton.audio_tracks.is_empty() {
        let mut remove_audio: Option<usize> = None;
        let mut open_lipsync_track: Option<usize> = None;
        egui::Frame::new()
            .fill(pal.bg_panel)
            .stroke(Stroke::new(1.0_f32, pal.border_dark))
            .inner_margin(Margin::symmetric(8, 2))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for ti in 0..app.document.skeleton.audio_tracks.len() {
                        let name = app.document.skeleton.audio_tracks[ti].name.clone();
                        ui.label(egui::RichText::new(format!("♪ {name}")).size(10.5).color(theme::ink_color(Color32::from_rgb(122, 214, 178))));
                        ui.label(egui::RichText::new("BPM").size(10.0).color(pal.text_muted));
                        let mut bpm = app.document.skeleton.audio_tracks[ti].bpm;
                        let r_bpm = ui.add(
                            egui::DragValue::new(&mut bpm)
                                .range(30.0..=300.0)
                                .speed(1.0)
                                .max_decimals(0),
                        );
                        record_drag_or_edit_undo(&r_bpm, &mut app.document.history, &app.document.skeleton);
                        if r_bpm.changed() {
                            app.document.skeleton.audio_tracks[ti].bpm = bpm;
                        }
                        ui.label(egui::RichText::new(lang.text("起点", "Start")).size(10.0).color(pal.text_muted));
                        let mut start_time = app.document.skeleton.audio_tracks[ti].start_time;
                        let r_start = ui.add(
                            egui::DragValue::new(&mut start_time)
                                .range(-10.0..=60.0)
                                .speed(0.05)
                                .suffix("s"),
                        );
                        record_drag_or_edit_undo(&r_start, &mut app.document.history, &app.document.skeleton);
                        if r_start.changed() {
                            app.document.skeleton.audio_tracks[ti].start_time = start_time;
                        }
                        let mut muted = app.document.skeleton.audio_tracks[ti].muted;
                        if ui.checkbox(&mut muted, lang.text("静音", "Mute")).changed() {
                            app.push_history_snapshot();
                            app.document.skeleton.audio_tracks[ti].muted = muted;
                            if muted {
                                app.stop_audio_playback();
                            }
                        }
                        if ui
                            .small_button(
                                egui::RichText::new(lang.text("自动口型", "Lip Sync"))
                                    .size(10.0)
                                    .color(theme::ink_color(Color32::from_rgb(106, 224, 248))),
                            )
                            .on_hover_text(lang.text(
                                "根据当前音轨自动生成嘴部插槽附件帧或下巴/滑块控制骨口型帧",
                                "Generate slot attachment or bone lip-sync keyframes from this audio track",
                            ))
                            .clicked()
                        {
                            open_lipsync_track = Some(ti);
                        }
                        if ui.small_button("×").clicked() {
                            remove_audio = Some(ti);
                        }
                    }
                });
            });
        if let Some(ti) = open_lipsync_track {
            app.open_lipsync_window(Some(ti));
        }
        if let Some(ti) = remove_audio {
            app.push_history_snapshot();
            app.document.skeleton.audio_tracks.remove(ti);
            app.stop_audio_playback();
        }
        // 预先懒加载全部音轨波形峰值，首次失败时将原因写入状态栏
        let paths: Vec<String> = app
            .document
            .skeleton
            .audio_tracks
            .iter()
            .map(|t| t.path.clone())
            .collect();
        for p in paths {
            let had_err = app.audio.load_errors.contains_key(&p);
            if app.audio.ensure_waveform(&p).is_none()
                && !had_err
                && let Some(err) = app.audio.load_errors.get(&p)
            {
                app.status_message = err.clone();
            }
        }
    }

    // 固定顶部时间标尺（左侧标题 + 右侧刻度/预览区间/事件旗帜/选区缩放柄/播放头胶囊）
    let total_w = ui.available_width().max(240.0);
    let (ruler_bar_rect, ruler_resp) =
        ui.allocate_exact_size(Vec2::new(total_w, RULER_H), Sense::click_and_drag());
    let track_left = ruler_bar_rect.left() + CHANNEL_W;
    let track_right = (ruler_bar_rect.right() - 14.0).max(track_left + 40.0);
    let track_w = (track_right - track_left).max(1.0);
    let ruler_rect = Rect::from_min_max(
        Pos2::new(track_left, ruler_bar_rect.top()),
        Pos2::new(track_right, ruler_bar_rect.bottom()),
    );

    use seric_plugin_api::TutorialGoal;
    if let Some(TutorialGoal::EffectKey { time, .. } | TutorialGoal::PathPositionKey { time, .. }
        | TutorialGoal::BonePositionKeys { time: Some(time), .. }) =
        app.tutorial.current_step().map(|step| &step.goal)
    {
        let x = app.document.dopesheet.time_to_x(*time, track_left, track_w);
        let mark = Rect::from_x_y_ranges((x - 12.0)..=(x + 12.0), ruler_rect.y_range());
        let mark = mark.intersect(ruler_rect);
        if ruler_rect.x_range().contains(x) {
            app.record_tutorial_target("lesson_key_time", mark);
        } else {
            app.record_tutorial_target("lesson_ruler_offscreen", ruler_rect);
        }
    }

    // 标尺区支持 Alt+滚轮 / Ctrl+滚轮 横向缩放、Shift+滚轮平移，否则滚轮单帧步进
    handle_timeline_wheel(app, ui, &ruler_resp, track_left, track_w, duration, true);

    // 选区缩放柄命中（严格限定在标尺底边 10px 缩放手柄条上，避免日常移动鼠标误显示双向箭头）
    let scale_span = app.document.dopesheet.selected_time_span();
    let hovered_scale_edge = ruler_resp.hover_pos().and_then(|pos| {
        let (t0, t1) = scale_span?;
        let x0 = app.document.dopesheet.time_to_x(t0, track_left, track_w);
        let x1 = app.document.dopesheet.time_to_x(t1, track_left, track_w);
        if pos.y >= ruler_rect.bottom() - 10.0 && pos.y <= ruler_rect.bottom() + 2.0 {
            if (pos.x - x1).abs() <= 7.0 {
                return Some((false, t0, t1));
            }
            if (pos.x - x0).abs() <= 7.0 {
                return Some((true, t1, t0));
            }
        }
        None
    });
    if hovered_scale_edge.is_some()
        || matches!(app.document.dopesheet.drag, DopeDragMode::ScaleSelected { .. })
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    // 中键拖拽标尺平移时间视野
    if ruler_resp.drag_started_by(egui::PointerButton::Middle)
        && let Some(pos) = ruler_resp.interact_pointer_pos()
    {
        app.document.dopesheet.drag = DopeDragMode::PanView {
            start_x: pos.x,
            orig_min: app.document.dopesheet.view_t_min,
            orig_max: app.document.dopesheet.view_t_max,
        };
    }

    // 左键起拖标尺：优先命中选区缩放柄，否则进入播放头刷写
    if ruler_resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = ruler_resp.interact_pointer_pos()
        && pos.x >= track_left
    {
        if let Some((_, pivot_t, edge_t)) = hovered_scale_edge
            && let Some(ai) = app.document.instance.current_animation
            && let Some(anim) = app.document.skeleton.animations.get(ai)
        {
            app.document.history.begin_drag(&app.document.skeleton);
            app.document.dopesheet.drag = DopeDragMode::ScaleSelected {
                anim_idx: ai,
                pivot_t,
                orig_edge_t: edge_t,
                orig_anim: anim.clone(),
                orig_keys: app.document.dopesheet.selected_keys.clone(),
                moved: false,
            };
        } else {
            app.document.dopesheet.drag = DopeDragMode::ScrubRuler;
        }
    }

    if ruler_resp.clicked_by(egui::PointerButton::Primary)
        && hovered_scale_edge.is_none()
        && let Some(pos) = ruler_resp.interact_pointer_pos()
        && pos.x >= track_left
    {
        let raw_t = app.document.dopesheet.x_to_time(pos.x, track_left, track_w, duration);
        let snapped = app.snap_timeline_time(raw_t);
        app.seek_to_time(snapped);
    }

    paint_ruler_bar(app, ui, ruler_bar_rect, ruler_rect, duration);

    // 可滚动多行摄影表区域（放大状态底部预留 10px 横向视野条）
    let is_zoomed = (app.document.dopesheet.view_t_max - app.document.dopesheet.view_t_min)
        < duration - 1e-3;
    let pan_bar_reserve = if is_zoomed { 12.0 } else { 0.0 };
    let rows = build_dopesheet_rows(app);
    let avail_h = (ui.available_height() - pan_bar_reserve).max(48.0);
    let content_h = (rows.len() as f32 * ROW_H).max(avail_h);
    let mut clicked_bone: Option<(usize, bool)> = None;
    let mut clicked_slot: Option<usize> = None;
    let mut clicked_constraint_bone: Option<usize> = None;
    let mut open_target_tab: Option<PropertyTab> = None;
    let mut clicked_key_target: Option<DopeKeyTarget> = None;
    let mut pending_ctx_action: Option<InspectorAction> = None;
    let mut pending_ctx_curve: Option<seric_core::Curve> = None;
    let mut pending_ctx_open_curve = false;
    let mut pending_toggle_mute_audio: Option<usize> = None;
    let mut timeline_hovered = ruler_resp.hovered();
    let mut body_rect_saved = Rect::NOTHING;
    let mut body_track_left_saved = track_left;
    let mut body_track_w_saved = track_w;

    // 按住 Alt / Ctrl / Shift 滚轮缩放或平移时间轴时暂停纵向滚动，防止滚轮被 ScrollArea 抢走
    let wheel_mod_held = ui.input(|i| {
        i.modifiers.alt || i.modifiers.ctrl || i.modifiers.command || i.modifiers.shift
    });
    egui::ScrollArea::vertical()
        .id_salt("timeline_dopesheet_scroll")
        .max_height(avail_h)
        .auto_shrink([false, false])
        .enable_scrolling(!wheel_mod_held)
        .drag_to_scroll(false)
        .show(ui, |ui| {
            let (body_rect, body_resp) =
                ui.allocate_exact_size(Vec2::new(total_w, content_h), Sense::click_and_drag());
            timeline_hovered |= body_resp.hovered();
            body_rect_saved = body_rect;

            let body_track_left = body_rect.left() + CHANNEL_W;
            let body_track_right = (body_rect.right() - 14.0).max(body_track_left + 40.0);
            let body_track_w = (body_track_right - body_track_left).max(1.0);
            body_track_left_saved = body_track_left;
            body_track_w_saved = body_track_w;

            // Alt+滚轮 / Ctrl+滚轮缩放时间轴，Shift+滚轮平移；未溢出时普通滚轮单帧步进
            handle_timeline_wheel(
                app,
                ui,
                &body_resp,
                body_track_left,
                body_track_w,
                duration,
                content_h <= avail_h + 1.0,
            );

            // 悬停关键帧菱形显示手型指针、拖拽关键帧或视野显示抓取指针，不再误显示水平双向缩放箭头
            let hover_hit = body_resp.hover_pos().and_then(|pos| {
                if pos.x < body_track_left {
                    return None;
                }
                let ai = app.document.instance.current_animation?;
                let anim = app.document.skeleton.animations.get(ai)?;
                let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                let row = (row_idx >= 0).then(|| rows.get(row_idx as usize)).flatten()?;
                let target = row_to_key_target(row)?;
                let t = find_hit_key_time(
                    anim,
                    target,
                    pos.x,
                    body_track_left,
                    body_track_w,
                    &app.document.dopesheet,
                )?;
                Some((target, t))
            });
            if matches!(app.document.dopesheet.drag, DopeDragMode::ScaleSelected { .. }) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            } else if matches!(
                app.document.dopesheet.drag,
                DopeDragMode::MoveSelected { .. } | DopeDragMode::PanView { .. }
            ) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if hover_hit.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }

            // 中键拖拽主体平移时间视野
            if body_resp.drag_started_by(egui::PointerButton::Middle)
                && let Some(pos) = body_resp.interact_pointer_pos()
            {
                app.document.dopesheet.drag = DopeDragMode::PanView {
                    start_x: pos.x,
                    orig_min: app.document.dopesheet.view_t_min,
                    orig_max: app.document.dopesheet.view_t_max,
                };
            }

            //用按下位置判定拖动对象，快速移动超过菱形范围时仍然抓住原帧。
            let additive = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command);
            if body_resp.drag_started_by(egui::PointerButton::Primary)
                && let Some(pos) = ui.input(|i| i.pointer.press_origin())
                && pos.x >= body_track_left
                && let Some(ai) = app.document.instance.current_animation
            {
                let start_hit = app.document.skeleton.animations.get(ai).and_then(|anim| {
                    let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                    let row = (row_idx >= 0).then(|| rows.get(row_idx as usize)).flatten()?;
                    let target = row_to_key_target(row)?;
                    let t = find_hit_key_time(
                        anim,
                        target,
                        pos.x,
                        body_track_left,
                        body_track_w,
                        &app.document.dopesheet,
                    )?;
                    Some((target, t))
                });
                if let Some((target, hit_t)) = start_hit {
                    let hit_id = DopeKeyId::new(target, hit_t);
                    if !app.document.dopesheet.is_key_selected(target, hit_t) {
                        if additive {
                            app.document.dopesheet.selected_keys.push(hit_id);
                        } else {
                            app.document.dopesheet.selected_keys = vec![hit_id];
                        }
                    }
                    clicked_key_target = Some(target);
                    if let Some(orig_anim) = app.document.skeleton.animations.get(ai).cloned() {
                        app.document.history.begin_drag(&app.document.skeleton);
                        let dope = &app.document.dopesheet;
                        let grab_offset = hit_t - dope.x_to_time(pos.x, body_track_left, body_track_w, duration);
                        let (first, last) = dope.selected_keys.iter().map(|k| k.time_sec()).fold((hit_t, hit_t), |(a, b), t| (a.min(t), b.max(t)));
                        app.seek_to_time(hit_t);
                        app.document.dopesheet.drag = DopeDragMode::MoveSelected {
                            anim_idx: ai,
                            anchor_time: hit_t,
                            grab_offset,
                            delta_bounds: (-first.max(0.0), (duration - last).max(0.0)),
                            last_delta: 0.0,
                            orig_anim,
                            orig_keys: app.document.dopesheet.selected_keys.clone(),
                            moved: false,
                        };
                    }
                } else {
                    app.document.dopesheet.drag = DopeDragMode::BoxSelect {
                        start: pos,
                        additive,
                    };
                }
            }

            // 左键单击：点选/多选关键帧菱形、点空白清选并跳转播放头、或点左侧行头选骨/槽
            if body_resp.clicked_by(egui::PointerButton::Primary)
                && let Some(pos) = body_resp.interact_pointer_pos()
            {
                if pos.x >= body_track_left {
                    let hit = app
                        .document
                        .instance
                        .current_animation
                        .and_then(|ai| app.document.skeleton.animations.get(ai))
                        .and_then(|anim| {
                            let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                            let row = (row_idx >= 0).then(|| rows.get(row_idx as usize)).flatten()?;
                            let target = row_to_key_target(row)?;
                            let t = find_hit_key_time(
                                anim,
                                target,
                                pos.x,
                                body_track_left,
                                body_track_w,
                                &app.document.dopesheet,
                            )?;
                            Some((target, t))
                        });
                    if let Some((target, hit_t)) = hit {
                        let id = DopeKeyId::new(target, hit_t);
                        if additive {
                            if let Some(p) = app
                                .document
                                .dopesheet
                                .selected_keys
                                .iter()
                                .position(|k| *k == id)
                            {
                                app.document.dopesheet.selected_keys.remove(p);
                            } else {
                                app.document.dopesheet.selected_keys.push(id);
                            }
                        } else {
                            app.document.dopesheet.selected_keys = vec![id];
                        }
                        clicked_key_target = Some(target);
                        app.seek_to_time(hit_t);
                    } else {
                        if !additive {
                            app.document.dopesheet.selected_keys.clear();
                        }
                        let raw_t = app
                            .document
                            .dopesheet
                            .x_to_time(pos.x, body_track_left, body_track_w, duration);
                        let snapped = app.snap_timeline_time(raw_t);
                        app.seek_to_time(snapped);
                    }
                } else {
                    let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                    if row_idx >= 0
                        && let Some(row) = rows.get(row_idx as usize)
                    {
                        let multi_mod = additive;
                        match row {
                            DopeRow::BoneHeader { bone_idx, .. }
                            | DopeRow::BoneChannel { bone_idx, .. } => {
                                clicked_bone = Some((*bone_idx, multi_mod));
                            }
                            DopeRow::IkTrack { constraint_idx, .. } => {
                                open_target_tab = Some(PropertyTab::Ik);
                                if let Some(Constraint::Ik(ik)) = app.document.skeleton.constraints.get(*constraint_idx) {
                                    clicked_constraint_bone = Some(ik.target_bone);
                                }
                            }
                            DopeRow::TransformTrack { constraint_idx, .. } => {
                                open_target_tab = Some(PropertyTab::Rig);
                                if let Some(Constraint::Transform(tc)) = app.document.skeleton.constraints.get(*constraint_idx) {
                                    clicked_constraint_bone = Some(tc.source_bone);
                                }
                            }
                            DopeRow::PathTrack { constraint_idx, .. } => {
                                open_target_tab = Some(PropertyTab::Rig);
                                if let Some(Constraint::Path(pc)) = app.document.skeleton.constraints.get(*constraint_idx)
                                    && let Some(&b) = pc.bones.first()
                                {
                                    clicked_constraint_bone = Some(b);
                                }
                            }
                            DopeRow::PhysicsTrack { constraint_idx, .. } => {
                                open_target_tab = Some(PropertyTab::Physics);
                                if let Some(Constraint::Physics(p)) = app.document.skeleton.constraints.get(*constraint_idx) {
                                    clicked_constraint_bone = Some(p.bone_index);
                                }
                            }
                            DopeRow::SlotColor { slot_idx, .. }
                            | DopeRow::SlotVisible { slot_idx, .. }
                            | DopeRow::SlotAttachment { slot_idx, .. }
                            | DopeRow::DeformTrack { slot_idx, .. }
                            | DopeRow::ParticleRate { slot_idx, .. }
                            | DopeRow::ParticleBurst { slot_idx, .. }
                            | DopeRow::TrailActive { slot_idx, .. } => {
                                clicked_slot = Some(*slot_idx);
                                open_target_tab = Some(PropertyTab::Slot);
                            }
                            DopeRow::BlendPadXY { .. } => {
                                open_target_tab = Some(PropertyTab::Rig);
                            }
                            DopeRow::AudioTrack { track_idx, .. } => {
                                pending_toggle_mute_audio = Some(*track_idx);
                            }
                            DopeRow::Summary | DopeRow::DrawOrder => {}
                        }
                    }
                }
            }

            // 右键命中关键帧时仅选中并弹出操作菜单（不再直接误删；删除改由 Delete 键或菜单触发）
            if body_resp.secondary_clicked()
                && let Some(pos) = body_resp.interact_pointer_pos()
                && pos.x >= body_track_left
                && let Some(ai) = app.document.instance.current_animation
                && let Some(anim) = app.document.skeleton.animations.get(ai)
            {
                let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                if row_idx >= 0
                    && let Some(row) = rows.get(row_idx as usize)
                    && let Some(target) = row_to_key_target(row)
                    && let Some(hit_t) = find_hit_key_time(
                        anim,
                        target,
                        pos.x,
                        body_track_left,
                        body_track_w,
                        &app.document.dopesheet,
                    )
                {
                    if !app.document.dopesheet.is_key_selected(target, hit_t) {
                        app.document.dopesheet.selected_keys = vec![DopeKeyId::new(target, hit_t)];
                    }
                    clicked_key_target = Some(target);
                    app.seek_to_time(hit_t);
                }
            }

            let ctx_sel_cnt = app.document.dopesheet.selected_keys.len();
            let ctx_clip_cnt = app.document.dopesheet.clipboard.len();
            body_resp.context_menu(|ui| {
                ui.set_min_width(168.0);
                if ui
                    .add_enabled(ctx_sel_cnt > 0, egui::Button::new(lang.text("复制关键帧 (Ctrl+C)", "Copy Keys (Ctrl+C)")))
                    .clicked()
                {
                    pending_ctx_action = Some(InspectorAction::Copy);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(ctx_clip_cnt > 0, egui::Button::new(lang.text("粘贴到当前帧 (Ctrl+V)", "Paste at Playhead (Ctrl+V)")))
                    .clicked()
                {
                    pending_ctx_action = Some(InspectorAction::Paste);
                    ui.close_menu();
                }
                if ctx_sel_cnt > 0 {
                    ui.separator();
                    if ui.add_enabled(ctx_sel_cnt > 1, egui::Button::new(lang.text("循环关键帧到动画末尾", "Repeat Keys to Animation End"))).clicked() {
                        pending_ctx_action = Some(InspectorAction::RepeatToEnd);
                        ui.close_menu();
                    }
                    ui.menu_button(lang.text("设置缓动曲线", "Set Curve"), |ui| {
                        for (lbl, preset) in curve_presets(lang) {
                            if ui.button(lbl).clicked() {
                                pending_ctx_curve = Some(preset);
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button(lang.text("在曲线编辑器中编辑", "Open in Curve Editor")).clicked() {
                        pending_ctx_open_curve = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(egui::RichText::new(lang.text("删除选中关键帧 (Delete)", "Delete Selected (Delete)")).color(theme::AUTO_KEY_RED))
                        .clicked()
                    {
                        pending_ctx_action = Some(InspectorAction::Delete);
                        ui.close_menu();
                    }
                }
            });

            paint_dopesheet_body(
                app,
                ui,
                body_rect,
                body_track_left,
                body_track_w,
                duration,
                &rows,
            );

            // 绘制实时框选蓝色矩形
            if let DopeDragMode::BoxSelect { start, .. } = app.document.dopesheet.drag
                && let Some(cur) = ui.input(|i| i.pointer.hover_pos()).or(body_resp.interact_pointer_pos())
            {
                let sel_rect = Rect::from_two_pos(start, cur);
                let p = ui.painter_at(body_rect);
                p.rect_filled(
                    sel_rect,
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(88, 168, 255, 38),
                );
                p.rect_stroke(
                    sel_rect,
                    CornerRadius::same(2),
                    Stroke::new(1.2_f32, Color32::from_rgb(108, 192, 255)),
                    egui::StrokeKind::Inside,
                );
            }
        });

    // 时间轴处于放大状态时，底部显示紧凑横向视野滑条，可直接拖拽平移或双击全览
    if is_zoomed {
        show_zoom_pan_strip(app, ui, total_w, duration);
    }

    // 统一驱动持续拖拽与释放收尾（覆盖标尺刷写、视野平移、框选、批量平移与边缘缩放）
    let any_down = ui.input(|i| i.pointer.primary_down() || i.pointer.middle_down());
    let cur_ptr = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
    if !matches!(app.document.dopesheet.drag, DopeDragMode::None) {
        let released = ui.input(|i| i.pointer.any_released());
        if (any_down || released) && let Some(pos) = cur_ptr {
            let mut drag = std::mem::replace(&mut app.document.dopesheet.drag, DopeDragMode::None);
            match &mut drag {
                DopeDragMode::ScrubRuler => {
                    let raw_t = app
                        .document
                        .dopesheet
                        .x_to_time(pos.x, track_left, track_w, duration);
                    let snapped = app.snap_timeline_time(raw_t);
                    app.seek_to_time(snapped);
                }
                DopeDragMode::PanView {
                    start_x,
                    orig_min,
                    orig_max,
                } => {
                    let span = (*orig_max - *orig_min).max(1e-4);
                    let dt = -((pos.x - *start_x) / track_w.max(1.0)) * span;
                    let lo = (*orig_min + dt).clamp(0.0, (duration - span).max(0.0));
                    app.document.dopesheet.view_t_min = lo;
                    app.document.dopesheet.view_t_max = (lo + span).min(duration);
                }
                DopeDragMode::MoveSelected {
                    anim_idx,
                    anchor_time,
                    grab_offset,
                    delta_bounds,
                    last_delta,
                    orig_anim,
                    orig_keys,
                    moved,
                } => {
                    let raw_t = app.document.dopesheet.x_to_time(
                        pos.x,
                        body_track_left_saved,
                        body_track_w_saved,
                        duration,
                    );
                    let target_t = app.snap_timeline_time(raw_t + *grab_offset);
                    let dt = (target_t - *anchor_time).clamp(delta_bounds.0, delta_bounds.1);
                    if dt != *last_delta && let Some(anim) = app.document.skeleton.animations.get_mut(*anim_idx) {
                        let new_sel = apply_batch_retime(orig_anim, anim, orig_keys, |t| {
                            (t + dt).clamp(0.0, duration)
                        });
                        app.document.dopesheet.selected_keys = new_sel;
                        *last_delta = dt;
                        *moved = dt != 0.0;
                        app.seek_to_time(*anchor_time + dt);
                    }
                }
                DopeDragMode::ScaleSelected {
                    anim_idx,
                    pivot_t,
                    orig_edge_t,
                    orig_anim,
                    orig_keys,
                    moved,
                } => {
                    let raw_t = app
                        .document
                        .dopesheet
                        .x_to_time(pos.x, track_left, track_w, duration);
                    let new_edge = app.snap_timeline_time(raw_t);
                    let old_span = *orig_edge_t - *pivot_t;
                    if old_span.abs() > 1e-3
                        && let Some(anim) = app.document.skeleton.animations.get_mut(*anim_idx)
                    {
                        let factor = ((new_edge - *pivot_t) / old_span).clamp(0.05, 8.0);
                        let new_sel = apply_batch_retime(orig_anim, anim, orig_keys, |t| {
                            (*pivot_t + (t - *pivot_t) * factor).clamp(0.0, duration)
                        });
                        app.document.dopesheet.selected_keys = new_sel;
                        *moved = (factor - 1.0).abs() > 1e-3;
                        app.refresh_pose();
                    }
                }
                DopeDragMode::BoxSelect { .. } | DopeDragMode::None => {}
            }
            app.document.dopesheet.drag = drag;
        }
        if !any_down {
            let finished = std::mem::replace(&mut app.document.dopesheet.drag, DopeDragMode::None);
            match finished {
                DopeDragMode::BoxSelect { start, additive } => {
                    if let Some(end) = cur_ptr {
                        let sel_rect = Rect::from_two_pos(start, end);
                        if sel_rect.width() > 3.0 || sel_rect.height() > 3.0 {
                            collect_box_selected_keys(
                                app,
                                &rows,
                                body_rect_saved,
                                body_track_left_saved,
                                body_track_w_saved,
                                sel_rect,
                                additive,
                            );
                        }
                    }
                }
                DopeDragMode::MoveSelected { moved, .. }
                | DopeDragMode::ScaleSelected { moved, .. } => {
                    app.document.history.end_drag(moved);
                    if moved {
                        app.refresh_pose();
                    }
                }
                DopeDragMode::ScrubRuler | DopeDragMode::PanView { .. } | DopeDragMode::None => {}
            }
        }
    }

    // 只要悬停时间轴或存在已选关键帧，即可用 Delete 删帧、Ctrl+C/V 复制粘贴（避免 Delete 误删骨骼）
    if (timeline_hovered || !app.document.dopesheet.selected_keys.is_empty())
        && !ui.ctx().wants_keyboard_input()
        && !app.tutorial.show_hub
        && !app.tutorial.show_onboarding_modal
    {
        handle_dopesheet_shortcuts(app, ui, duration, timeline_hovered);
    }

    if let Some((b, multi)) = clicked_bone {
        if multi {
            app.toggle_bone_selection(b);
        } else {
            app.select_single_bone(b);
        }
    } else if let Some(si) = clicked_slot {
        app.select_single_slot(si, false);
    } else if let Some(b) = clicked_constraint_bone {
        app.select_single_bone(b);
    } else if let Some(target) = clicked_key_target {
        sync_selection_from_dope_target(app, target);
    }
    if let Some(tab) = open_target_tab {
        app.open_property_tab(tab);
    }
    if let Some(act) = pending_ctx_action {
        match act {
            InspectorAction::Copy => dopesheet_copy(app),
            InspectorAction::Paste => dopesheet_paste(app, duration),
            InspectorAction::RepeatToEnd => dopesheet_repeat_to_end(app),
            InspectorAction::Delete => dopesheet_delete_selected(app),
            InspectorAction::ClearSelection => app.document.dopesheet.selected_keys.clear(),
            InspectorAction::None => {}
        }
    }
    if let Some(curve) = pending_ctx_curve
        && let Some(ai) = app.document.instance.current_animation
    {
        let sel = app.document.dopesheet.selected_keys.clone();
        app.push_history_snapshot();
        if let Some(anim) = app.document.skeleton.animations.get_mut(ai) {
            let n = apply_curve_to_selected_keys(anim, &sel, curve);
            if n > 0 {
                app.refresh_pose();
                app.status_message = format!("已修改 {n} 帧曲线 → {}", curve_label(curve, lang));
            }
        }
    }
    if pending_ctx_open_curve {
        app.document.curve_editor.open_window = true;
    }
    if let Some(ti) = pending_toggle_mute_audio
        && ti < app.document.skeleton.audio_tracks.len()
    {
        app.push_history_snapshot();
        let track = &mut app.document.skeleton.audio_tracks[ti];
        track.muted = !track.muted;
        if track.muted {
            app.stop_audio_playback();
        }
    }
}

// 摄影表二排紧凑工具条（帧/秒与吸附 | 预览区间 | 关键帧操作 | 音频与工具菜单 | 横向缩放，纯流式换行零重叠）
fn show_dopesheet_tools_bar(app: &mut SericApp, ui: &mut egui::Ui, duration: f32) {
    let lang = app.config.language;
    let pal = theme::palette();
    let fps = app.config.default_fps.max(1);
    let sel_cnt = app.document.dopesheet.selected_keys.len();
    let clip_cnt = app.document.dopesheet.clipboard.len();
    let cur_t = app.document.instance.time;

    egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 3.0);
                ui.spacing_mut().button_padding = Vec2::new(6.0, 1.5);

                // 帧号 / 秒标尺切换 + 整数帧吸附
                if ui
                    .selectable_label(
                        app.document.dopesheet.show_frames,
                        egui::RichText::new(if app.document.dopesheet.show_frames {
                            format!("{fps}f")
                        } else {
                            lang.text("秒(s)", "Sec").to_string()
                        })
                        .size(10.5),
                    )
                    .on_hover_text(lang.text("切换标尺显示单位：秒 / 整数帧", "Toggle ruler units: Seconds / Frames"))
                    .clicked()
                {
                    app.document.dopesheet.show_frames = !app.document.dopesheet.show_frames;
                }
                if ui
                    .selectable_label(
                        app.document.dopesheet.snap_frames,
                        egui::RichText::new(lang.text("帧吸附", "Frame Snap")).size(10.5),
                    )
                    .on_hover_text(lang.text("拖动播放头与关键帧时对齐整数帧网格", "Snap playhead and dragged keys to integer frames"))
                    .clicked()
                {
                    app.document.dopesheet.snap_frames = !app.document.dopesheet.snap_frames;
                }

                ui.separator();
                // 局部预览循环区间 [In .. Out]
                if ui
                    .small_button("[")
                    .on_hover_text(lang.text("设当前播放头为循环预览起点 (In)", "Set preview loop In point"))
                    .clicked()
                {
                    let out_t = app
                        .document
                        .dopesheet
                        .preview_range
                        .map(|(_, b)| b)
                        .unwrap_or(duration);
                    let in_t = cur_t.clamp(0.0, (out_t - 0.02).max(0.0));
                    app.document.dopesheet.preview_range = Some((in_t, out_t.max(in_t + 0.02)));
                }
                if ui
                    .small_button("]")
                    .on_hover_text(lang.text("设当前播放头为循环预览终点 (Out)", "Set preview loop Out point"))
                    .clicked()
                {
                    let in_t = app
                        .document
                        .dopesheet
                        .preview_range
                        .map(|(a, _)| a)
                        .unwrap_or(0.0);
                    let out_t = cur_t.clamp((in_t + 0.02).min(duration), duration);
                    app.document.dopesheet.preview_range = Some((in_t.min(out_t - 0.02).max(0.0), out_t));
                }
                if let Some((a, b)) = app.document.dopesheet.preview_range {
                    ui.label(
                        egui::RichText::new(format!("[{a:.2}..{b:.2}]"))
                            .size(10.2)
                            .color(theme::ink_color(Color32::from_rgb(96, 224, 178))),
                    );
                    if ui
                        .small_button("×")
                        .on_hover_text(lang.text("清除局部预览循环区间", "Clear preview loop range"))
                        .clicked()
                    {
                        app.document.dopesheet.preview_range = None;
                    }
                }

                ui.separator();
                // 关键帧基础剪贴操作
                if sel_cnt > 0 {
                    ui.label(
                        egui::RichText::new(format!("{}{sel_cnt}", lang.text("已选 ", "Sel ")))
                            .size(10.5)
                            .strong()
                            .color(theme::ink_color(Color32::from_rgb(108, 198, 255))),
                    );
                }
                if ui
                    .add_enabled(sel_cnt > 0, egui::Button::new(egui::RichText::new(lang.text("复制", "Copy")).size(10.5)).small())
                    .on_hover_text(lang.text("复制选中关键帧 (Ctrl+C)", "Copy selected keys (Ctrl+C)"))
                    .clicked()
                {
                    dopesheet_copy(app);
                }
                if ui
                    .add_enabled(clip_cnt > 0, egui::Button::new(egui::RichText::new(lang.text("粘贴", "Paste")).size(10.5)).small())
                    .on_hover_text(lang.text("粘贴关键帧到播放头处 (Ctrl+V)", "Paste keys at playhead (Ctrl+V)"))
                    .clicked()
                {
                    dopesheet_paste(app, duration);
                }
                if ui
                    .add_enabled(sel_cnt > 0, egui::Button::new(egui::RichText::new(lang.text("删除", "Del")).size(10.5)).small())
                    .on_hover_text(lang.text("删除选中关键帧 (Delete)", "Delete selected keys (Delete)"))
                    .clicked()
                {
                    dopesheet_delete_selected(app);
                }

                ui.separator();
                // 音频参考与次级动画工具下拉菜单（收拢低频操作，保持主工具条清爽不拥挤）
                let audio_resp = ui
                    .small_button(egui::RichText::new(lang.text("+ 音频", "+ Audio")).size(10.5))
                    .on_hover_text(lang.text("导入本地 WAV 音频（也可在「工具」或「自动口型」载入内置测试音频）", "Import WAV audio waveform (or load built-in test audio from Tools / Lip Sync)"));
                app.record_tutorial_target("btn_add_audio", audio_resp.rect);
                if audio_resp.clicked() {
                    app.import_audio_clip_dialog(ui.ctx());
                }
                let lip_resp = ui
                    .small_button(egui::RichText::new(lang.text("自动口型", "Lip Sync")).size(10.5))
                    .on_hover_text(lang.text(
                        "根据 WAV 配音自动生成口型关键帧（支持嘴部插槽换图、下巴/控制骨驱动与内置测试音频）",
                        "Generate lip-sync keyframes from WAV audio (slot attachments, jaw/slider bone, or built-in test voice)",
                    ));
                app.record_tutorial_target("btn_lipsync", lip_resp.rect);
                if lip_resp.clicked() {
                    app.open_lipsync_window(None);
                }
                if !app.document.skeleton.audio_tracks.is_empty() {
                    if ui
                        .selectable_label(app.audio.show_beats, egui::RichText::new(lang.text("节拍线", "Beats")).size(10.5))
                        .on_hover_text(lang.text("在时间轴显示 BPM 节拍参考线", "Show BPM beat grid"))
                        .clicked()
                    {
                        app.audio.show_beats = !app.audio.show_beats;
                    }
                    if ui
                        .selectable_label(app.audio.beat_snap, egui::RichText::new(lang.text("对拍", "Beat Snap")).size(10.5))
                        .on_hover_text(lang.text("拖动播放头时自动吸附到半拍节拍点", "Snap playhead to half-beat grid"))
                        .clicked()
                    {
                        app.audio.beat_snap = !app.audio.beat_snap;
                    }
                }

                let step_1f = 1.0 / fps as f32;
                let tools_menu_resp = ui.menu_button(
                    egui::RichText::new(format!("{}   ", lang.text("工具", "Tools"))).size(10.5),
                    |ui| {
                    app.tutorial.any_menu_open = true;
                    ui.set_min_width(196.0);
                    if ui.add_enabled(sel_cnt > 1, egui::Button::new(lang.text("循环关键帧到动画末尾", "Repeat Keys to Animation End")))
                        .on_hover_text(lang.text("用前两个时间点的间隔衔接下一轮，保留已有关键帧。", "Repeat with the first spacing between cycles, preserving existing keys."))
                        .clicked() {
                        dopesheet_repeat_to_end(app);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::KeyAdd,
                        pal.accent_warm,
                        lang.text("写入绘制顺序关键帧", "Key Draw Order"),
                        None,
                    )
                    .clicked()
                    {
                        app.key_current_draw_order();
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::Play,
                        Color32::from_rgb(106, 224, 248),
                        lang.text("音频自动口型...", "Audio Auto Lip-Sync..."),
                        None,
                    )
                    .clicked()
                    {
                        app.open_lipsync_window(None);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::Play,
                        pal.accent_warm,
                        lang.text("载入内置测试音频 (AIUEO)", "Load Built-in Test Audio (AIUEO)"),
                        None,
                    )
                    .clicked()
                    {
                        app.load_builtin_demo_audio();
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button(lang.text("偏置补间 (Favor / Breakdown)", "Favor / Breakdown"), |ui| {
                        crate::ui::timeline_polish::show_favor_breakdown_menu(app, ui);
                    });
                    if ui
                        .button(lang.text("清理冗余关键帧 (Key Clean Up)", "Clean Up Redundant Keys"))
                        .on_hover_text(lang.text("删除与线性插值重合的无用关键帧以瘦身动画体积", "Remove redundant keys that match linear interpolation"))
                        .clicked()
                    {
                        crate::ui::timeline_polish::clean_up_current_animation_keys(app);
                        ui.close_menu();
                    }
                    ui.menu_button(lang.text("拆分 / 合并 X/Y 轴轨道", "Separate / Combine X/Y Axes"), |ui| {
                        use crate::ui::timeline_polish::AxisPairKind;
                        for (kind, lbl) in [
                            (AxisPairKind::Translate, lang.text("位移 X/Y", "Translate X/Y")),
                            (AxisPairKind::Scale, lang.text("缩放 X/Y", "Scale X/Y")),
                            (AxisPairKind::Shear, lang.text("斜切 X/Y", "Shear X/Y")),
                        ] {
                            let sep = crate::ui::timeline_polish::is_bone_axis_separated(app, app.selection.selected_bone, kind);
                            let tag = if sep { lang.text("已分离 · 点击合并", "Split · Combine") } else { lang.text("已耦合 · 点击拆分", "Coupled · Split") };
                            if ui.button(format!("{lbl}  [{tag}]")).clicked() {
                                crate::ui::timeline_polish::toggle_separate_xy_for_selected(app, kind);
                                ui.close_menu();
                            }
                        }
                    });
                    ui.separator();
                    ui.menu_button(lang.text("循环偏移 (Offset)", "Cycle Offset"), |ui| {
                        ui.label(
                            egui::RichText::new(if sel_cnt > 0 {
                                lang.text("作用于已选轨道（模时长循环）", "Affects selected tracks (wraps around)")
                            } else {
                                lang.text("作用于整段动画全部轨道", "Affects all tracks in animation")
                            })
                            .size(10.5)
                            .color(pal.text_muted),
                        );
                        ui.separator();
                        for (lbl, dt) in [
                            (lang.text("左移 1 帧 (-1f)", "Shift -1 frame"), -step_1f),
                            (lang.text("右移 1 帧 (+1f)", "Shift +1 frame"), step_1f),
                            (lang.text("左移 3 帧 (-3f)", "Shift -3 frames"), -step_1f * 3.0),
                            (lang.text("右移 3 帧 (+3f)", "Shift +3 frames"), step_1f * 3.0),
                            (lang.text("左移 0.10s", "Shift -0.10s"), -0.10),
                            (lang.text("右移 0.10s", "Shift +0.10s"), 0.10),
                        ] {
                            if ui.button(lbl).clicked() {
                                dopesheet_offset_cycle(app, dt, duration);
                                ui.close_menu();
                            }
                        }
                    });
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::SpeedFast,
                        pal.accent_primary,
                        lang.text("整段动画加速 ×0.8", "Scale Animation ×0.8"),
                        None,
                    )
                    .clicked()
                    {
                        app.scale_active_animation_time(0.8);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::SpeedSlow,
                        pal.accent_primary,
                        lang.text("整段动画放慢 ×1.25", "Scale Animation ×1.25"),
                        None,
                    )
                    .clicked()
                    {
                        app.scale_active_animation_time(1.25);
                        ui.close_menu();
                    }
                    ui.separator();
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::Copy,
                        pal.text_primary,
                        lang.text("复制当前骨骼姿态", "Copy Current Bone Pose"),
                        None,
                    )
                    .clicked()
                    {
                        if let Some(&pose) = app.document.instance.local_poses.get(app.selection.selected_bone) {
                            app.document.copied_pose = Some(pose);
                            app.status_message = lang.text("已复制当前骨骼姿态", "Copied bone pose").to_string();
                        }
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled_ui(app.document.copied_pose.is_some(), |ui| {
                            svg_icons::svg_menu_item(
                                ui,
                                SvgIcon::Paste,
                                pal.text_primary,
                                lang.text("粘贴姿态为关键帧", "Paste Pose as Keyframe"),
                                None,
                            )
                        })
                        .inner
                        .clicked()
                    {
                        if let Some(pose) = app.document.copied_pose {
                            app.push_history_snapshot();
                            app.upsert_pose_keyframe(app.selection.selected_bone, pose);
                            app.document.pending_manual_poses.remove(&app.selection.selected_bone);
                            app.document.dirty_bones.remove(&app.selection.selected_bone);
                            app.refresh_pose();
                            app.status_message = lang.text("已在当前时间粘贴关键帧", "Pasted keyframe").to_string();
                        }
                        ui.close_menu();
                    }
                });
                // 用矢量下拉箭头替代字体缺字符号，避免显示为方块
                let chevron_rect = egui::Rect::from_center_size(
                    egui::Pos2::new(
                        tools_menu_resp.response.rect.right() - 8.5,
                        tools_menu_resp.response.rect.center().y + 0.5,
                    ),
                    egui::Vec2::splat(9.5),
                );
                svg_icons::paint_svg(ui.painter(), chevron_rect, SvgIcon::ChevronDown, pal.text_muted);

                ui.separator();
                // 时间轴横向缩放组（内联流式排列，任何宽度下都不会与左侧按钮重叠）
                let zoom_pct = app.document.dopesheet.zoom_percent(duration);
                let zoomed = zoom_pct > 100;
                if ui
                    .small_button("-")
                    .on_hover_text(lang.text("缩小时间轴视野（Alt+滚轮 / Ctrl+滚轮）", "Zoom out timeline (Alt+Wheel / Ctrl+Wheel)"))
                    .clicked()
                {
                    app.document.dopesheet.zoom_around(cur_t, 1.38, duration);
                }
                let fit_txt = if zoomed {
                    format!("{zoom_pct}%")
                } else {
                    lang.text("全览", "Fit").to_string()
                };
                if ui
                    .selectable_label(zoomed, egui::RichText::new(fit_txt).size(10.5))
                    .on_hover_text(lang.text(
                        "点击复位全览（Alt+滚轮或 Ctrl+滚轮缩放，Shift+滚轮或中键平移）",
                        "Click to fit full duration (Alt/Ctrl+Wheel zoom, Shift+Wheel or Middle-drag pan)",
                    ))
                    .clicked()
                {
                    app.document.dopesheet.fit_all(duration);
                }
                if ui
                    .small_button("+")
                    .on_hover_text(lang.text("放大时间轴局部细节（Alt+滚轮 / Ctrl+滚轮）", "Zoom in timeline (Alt+Wheel / Ctrl+Wheel)"))
                    .clicked()
                {
                    app.document.dopesheet.zoom_around(cur_t, 0.72, duration);
                }
            });
        });
}

// 放大状态下在时间轴底部绘制紧凑横向视野滑条，方便拖动浏览局部时间段
fn show_zoom_pan_strip(app: &mut SericApp, ui: &mut egui::Ui, total_w: f32, duration: f32) {
    let pal = theme::palette();
    let (strip_rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 10.0), Sense::click_and_drag());
    let track_left = strip_rect.left() + CHANNEL_W;
    let track_right = (strip_rect.right() - 14.0).max(track_left + 40.0);
    let track_w = (track_right - track_left).max(1.0);
    let rail = Rect::from_min_max(Pos2::new(track_left, strip_rect.top() + 1.0), Pos2::new(track_right, strip_rect.bottom() - 1.0));
    let dur = duration.max(0.1);
    let t0 = app.document.dopesheet.view_t_min;
    let t1 = app.document.dopesheet.view_t_max;
    let span = (t1 - t0).clamp(0.03, dur);

    if resp.double_clicked() {
        app.document.dopesheet.fit_all(dur);
    } else if resp.dragged_by(egui::PointerButton::Primary) {
        let dx = ui.input(|i| i.pointer.delta().x);
        if dx.abs() > 0.01 {
            app.document.dopesheet.pan_by_time((dx / track_w) * dur, dur);
        }
    } else if resp.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = resp.interact_pointer_pos()
        && pos.x >= track_left
    {
        let target_center = ((pos.x - track_left) / track_w).clamp(0.0, 1.0) * dur;
        let lo = (target_center - span * 0.5).clamp(0.0, (dur - span).max(0.0));
        app.document.dopesheet.view_t_min = lo;
        app.document.dopesheet.view_t_max = (lo + span).min(dur);
    }

    let p = ui.painter_at(strip_rect);
    p.rect_filled(strip_rect, 0.0, pal.bg_header);
    p.rect_filled(rail, CornerRadius::same(3), pal.bg_input);
    let x0 = rail.left() + (app.document.dopesheet.view_t_min / dur) * rail.width();
    let x1 = rail.left() + (app.document.dopesheet.view_t_max / dur) * rail.width();
    let thumb = Rect::from_min_max(
        Pos2::new(x0, rail.top() + 1.0),
        Pos2::new(x1.max(x0 + 18.0).min(rail.right()), rail.bottom() - 1.0),
    );
    let col = if resp.dragged() {
        Color32::from_rgb(108, 198, 255)
    } else if resp.hovered() {
        pal.accent_primary
    } else {
        Color32::from_rgb(76, 134, 198)
    };
    p.rect_filled(thumb, CornerRadius::same(3), col);
}

// 处理时间轴滚轮交互：Alt+滚轮 / Ctrl+滚轮缩放时间视野，Shift+滚轮或横向滚轮平移，普通滚轮单帧步进
fn handle_timeline_wheel(
    app: &mut SericApp,
    ui: &egui::Ui,
    response: &egui::Response,
    track_left: f32,
    track_w: f32,
    duration: f32,
    allow_step: bool,
) {
    if !response.hovered() {
        return;
    }
    let (scroll_y, raw_y, scroll_x, zoom_d, alt, ctrl, shift, hover_pos) = ui.input(|i| {
        (
            i.smooth_scroll_delta.y,
            i.raw_scroll_delta.y,
            i.smooth_scroll_delta.x,
            i.zoom_delta(),
            i.modifiers.alt,
            i.modifiers.ctrl || i.modifiers.command,
            i.modifiers.shift,
            i.pointer.hover_pos(),
        )
    });
    let anchor_t = hover_pos
        .filter(|p| p.x >= track_left)
        .map(|p| app.document.dopesheet.x_to_time(p.x, track_left, track_w, duration))
        .unwrap_or(app.document.instance.time);

    if (zoom_d - 1.0).abs() > 1e-3 {
        let factor = (1.0 / zoom_d).clamp(0.55, 1.85);
        app.document.dopesheet.zoom_around(anchor_t, factor, duration);
        return;
    }

    let dy = if scroll_y.abs() > 0.1 { scroll_y } else { raw_y };
    if (alt || ctrl) && dy.abs() > 0.1 {
        let factor = (-dy * 0.0035).exp().clamp(0.65, 1.55);
        app.document.dopesheet.zoom_around(anchor_t, factor, duration);
        return;
    }

    let span = (app.document.dopesheet.view_t_max - app.document.dopesheet.view_t_min).max(1e-4);
    let is_zoomed = span < duration - 1e-3;
    if is_zoomed && shift && dy.abs() > 0.1 {
        let dt = -(dy / track_w.max(120.0)) * span * 2.2;
        app.document.dopesheet.pan_by_time(dt, duration);
        return;
    }
    if is_zoomed && scroll_x.abs() > 0.5 {
        let dt = -(scroll_x / track_w.max(120.0)) * span * 1.5;
        app.document.dopesheet.pan_by_time(dt, duration);
        return;
    }

    if allow_step && !alt && !ctrl && !shift && scroll_y.abs() > 2.0 {
        let step = 1.0 / app.config.default_fps.max(1) as f32;
        let delta = if scroll_y > 0.0 { -step } else { step };
        let next_t = (app.document.instance.time + delta).clamp(0.0, duration);
        app.seek_to_time(next_t);
    }
}

fn handle_dopesheet_shortcuts(
    app: &mut SericApp,
    ui: &egui::Ui,
    duration: f32,
    timeline_hovered: bool,
) {
    let has_sel = !app.document.dopesheet.selected_keys.is_empty();
    if has_sel && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::C)) {
        dopesheet_copy(app);
    }
    if !app.document.dopesheet.clipboard.is_empty()
        && (timeline_hovered || has_sel)
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::V))
    {
        dopesheet_paste(app, duration);
    }
    if has_sel
        && ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
        })
    {
        dopesheet_delete_selected(app);
    }
    if timeline_hovered
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A))
        && let Some(ai) = app.document.instance.current_animation
        && let Some(anim) = app.document.skeleton.animations.get(ai)
    {
        app.document.dopesheet.selected_keys = collect_target_times(anim, DopeKeyTarget::Summary, f32::NEG_INFINITY..=f32::INFINITY)
            .into_iter()
            .map(|t| DopeKeyId::new(DopeKeyTarget::Summary, t))
            .collect();
    }
    if timeline_hovered
        && has_sel
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        app.document.dopesheet.selected_keys.clear();
    }
}

fn dopesheet_copy(app: &mut SericApp) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    let Some(anim) = app.document.skeleton.animations.get(ai) else {
        return;
    };
    let entries = copy_selected_keys(anim, &app.document.dopesheet.selected_keys);
    let count = entries.len();
    app.document.dopesheet.clipboard_revision = app.document.skeleton.topology_revision;
    app.document.dopesheet.clipboard = entries;
    if count > 0 {
        app.status_message = format!("已复制 {count} 条摄影表关键帧");
    }
}

fn dopesheet_paste(app: &mut SericApp, duration: f32) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    if app.document.dopesheet.clipboard.is_empty() {
        return;
    }
    if app.document.dopesheet.clipboard_revision != app.document.skeleton.topology_revision {
        app.document.dopesheet.clipboard.clear();
        app.status_message = "骨架结构已更改，请重新复制关键帧".into();
        return;
    }
    let paste_t = app.document.instance.time;
    let mut candidate = app.document.skeleton.clone();
    if let Some(anim) = candidate.animations.get_mut(ai) {
        let pasted = paste_clipboard_keys(anim, &app.document.dopesheet.clipboard, paste_t, duration);
        if let Err(err) = seric_core::compile_skeleton(&mut candidate) {
            app.status_message = format!("粘贴失败：{err}");
            return;
        }
        //粘贴只改变动画，校验产生的临时拓扑版本不带回文档。
        candidate.topology_revision = app.document.skeleton.topology_revision;
        app.document.history.record(std::mem::replace(&mut app.document.skeleton, candidate));
        let n = pasted.len();
        app.document.dopesheet.selected_keys = pasted;
        app.refresh_pose();
        app.status_message = format!("已在 {paste_t:.2}s 粘贴 {n} 个关键帧");
    }
}

//将循环结果作为一次可撤销的编辑提交，保留原选区和剪贴板。
fn dopesheet_repeat_to_end(app: &mut SericApp) {
    let Some(ai) = app.document.instance.current_animation else { return };
    let Some(mut anim) = app.document.skeleton.animations.get(ai).cloned() else { return };
    let lang = app.config.language;
    match repeat_selected_to_end(&mut anim, &app.document.dopesheet.selected_keys) {
        None => app.status_message = lang.text("请选择至少两个不同时间的关键帧", "Select keys at two or more different times").to_owned(),
        Some(0) => app.status_message = lang.text("动画末尾前没有可填入的空位", "No unoccupied key times remain before the end").to_owned(),
        Some(count) => {
            app.push_history_snapshot();
            app.document.skeleton.animations[ai] = anim;
            app.refresh_pose();
            app.status_message = format!("{} {count}", lang.text("循环生成的关键帧数", "Repeated keys added"));
        }
    }
}

fn dopesheet_delete_selected(app: &mut SericApp) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    if app.document.dopesheet.selected_keys.is_empty() {
        return;
    }
    let keys = app.document.dopesheet.selected_keys.clone();
    app.push_history_snapshot();
    if let Some(anim) = app.document.skeleton.animations.get_mut(ai) {
        let n = delete_selected_dope_keys(anim, &keys);
        app.document.dopesheet.selected_keys.clear();
        if n > 0 {
            app.refresh_pose();
            app.status_message = format!("已批量删除 {n} 条关键帧");
        }
    }
}

fn dopesheet_offset_cycle(app: &mut SericApp, delta_t: f32, duration: f32) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    let sel = app.document.dopesheet.selected_keys.clone();
    app.push_history_snapshot();
    if let Some(anim) = app.document.skeleton.animations.get_mut(ai) {
        let n = offset_cycle_tracks(anim, &sel, delta_t, duration);
        app.document.dopesheet.selected_keys.clear();
        if n > 0 {
            app.refresh_pose();
            app.status_message = format!("已循环偏移 {n} 条关键帧（{delta_t:+.3}s）");
        }
    }
}

fn collect_box_selected_keys(
    app: &mut SericApp,
    rows: &[DopeRow],
    body_rect: Rect,
    track_left: f32,
    track_w: f32,
    sel_rect: Rect,
    additive: bool,
) {
    let Some(ai) = app.document.instance.current_animation else {
        return;
    };
    let Some(anim) = app.document.skeleton.animations.get(ai) else {
        return;
    };
    let mut picked = if additive {
        app.document.dopesheet.selected_keys.clone()
    } else {
        Vec::new()
    };
    let dope = &app.document.dopesheet;
    let min_t = dope.x_to_time(sel_rect.left() - 4.0, track_left, track_w, anim.duration);
    let max_t = dope.x_to_time(sel_rect.right() + 4.0, track_left, track_w, anim.duration);
    let mut seen = index_selected_times(&picked);
    let summary_only = sel_rect.bottom() <= body_rect.top() + ROW_H + 2.0;
    for (r, row) in rows.iter().enumerate() {
        let y_mid = body_rect.top() + r as f32 * ROW_H + ROW_H * 0.5;
        if y_mid < sel_rect.top() - 4.0 || y_mid > sel_rect.bottom() + 4.0 {
            continue;
        }
        let Some(target) = row_to_key_target(row) else {
            continue;
        };
        if target == DopeKeyTarget::Summary && !summary_only {
            continue;
        }
        for t in collect_target_times(anim, target, min_t..=max_t) {
            let x = app.document.dopesheet.time_to_x(t, track_left, track_w);
            if x >= sel_rect.left() - 4.0 && x <= sel_rect.right() + 4.0 {
                let id = DopeKeyId::new(target, t);
                if seen.entry(target).or_default().insert(id.time_ms) {
                    picked.push(id);
                }
            }
        }
    }
    app.document.dopesheet.selected_keys = picked;
}

// 计算适应当前缩放视野的整洁时间刻度步长（支持帧/秒两种显示单位）
fn compute_ruler_ticks(dope: &DopesheetState, fps: u32, track_w: f32) -> Vec<(f32, String)> {
    let t0 = dope.view_t_min;
    let t1 = dope.view_t_max;
    let span = (t1 - t0).max(1e-4);
    let target_ticks = (track_w / 72.0).clamp(4.0, 18.0);
    let mut out = Vec::new();
    if dope.show_frames {
        let f = fps.max(1) as f32;
        let raw_step_f = (span * f) / target_ticks;
        let step_f = [1.0_f32, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0]
            .into_iter()
            .find(|&s| s >= raw_step_f)
            .unwrap_or(600.0);
        let first = ((t0 * f) / step_f).floor() as i32;
        let last = ((t1 * f) / step_f).ceil() as i32;
        for idx in first..=last {
            let fr = idx as f32 * step_f;
            let t = fr / f;
            if t >= t0 - 1e-4 && t <= t1 + 1e-4 {
                out.push((t, format!("{}f", fr.round() as i32)));
            }
        }
    } else {
        let raw = span / target_ticks;
        let exp = raw.log10().floor();
        let mag = 10.0_f32.powf(exp);
        let norm = raw / mag;
        let step = mag * if norm < 1.5 { 1.0 } else if norm < 3.5 { 2.0 } else if norm < 7.5 { 5.0 } else { 10.0 };
        let first = (t0 / step).floor() as i32;
        let last = (t1 / step).ceil() as i32;
        for idx in first..=last {
            let t = idx as f32 * step;
            if t >= t0 - 1e-4 && t <= t1 + 1e-4 {
                let lbl = if step < 0.1 {
                    format!("{t:.2}s")
                } else {
                    format!("{t:.1}s")
                };
                out.push((t, lbl));
            }
        }
    }
    out
}

fn paint_ruler_bar(
    app: &SericApp,
    ui: &egui::Ui,
    bar_rect: Rect,
    ruler_rect: Rect,
    duration: f32,
) {
    let lang = app.config.language;
    let pal = theme::palette();
    let dope = &app.document.dopesheet;
    let fps = app.config.default_fps.max(1);
    let track_left = ruler_rect.left();
    let track_w = ruler_rect.width().max(1.0);
    let painter = ui.painter_at(bar_rect);
    painter.rect_filled(
        Rect::from_min_max(bar_rect.min, Pos2::new(track_left, bar_rect.bottom())),
        0.0,
        pal.bg_panel,
    );
    painter.rect_filled(ruler_rect, 0.0, pal.bg_header);
    painter.line_segment(
        [Pos2::new(track_left, bar_rect.top()), Pos2::new(track_left, bar_rect.bottom())],
        Stroke::new(1.0_f32, pal.border_dark),
    );
    painter.line_segment(
        [Pos2::new(bar_rect.left(), bar_rect.bottom() - 0.5), Pos2::new(bar_rect.right(), bar_rect.bottom() - 0.5)],
        Stroke::new(1.0_f32, pal.border_dark),
    );

    let sel_title = if app.selection.selected_bones.len() > 1 {
        format!(
            "{} (+{})",
            app.document.skeleton.bones.get(app.selection.selected_bone).map(|b| b.name.as_str()).unwrap_or("-"),
            app.selection.selected_bones.len() - 1
        )
    } else {
        app.document.skeleton
            .bones
            .get(app.selection.selected_bone)
            .map(|b| b.name.clone())
            .unwrap_or_else(|| lang.text("无骨骼", "No Bone").to_string())
    };
    let left_clip = Rect::from_min_max(bar_rect.min, Pos2::new((track_left - 4.0).max(bar_rect.left()), bar_rect.bottom()));
    ui.painter_at(left_clip).text(
        Pos2::new(bar_rect.left() + 8.0, bar_rect.center().y),
        egui::Align2::LEFT_CENTER,
        sel_title,
        egui::FontId::proportional(11.5),
        theme::palette().accent_warm,
    );

    let ruler_painter = ui.painter_at(ruler_rect);

    // 预计算蓝色播放头胶囊区域（贴边限幅，避免 0.00s 时被左边界截断，同时用于避让刻度文字防重叠）
    let head_x = dope.time_to_x(app.document.instance.time.clamp(0.0, duration), track_left, track_w);
    let head_visible = head_x >= ruler_rect.left() - 22.0 && head_x <= ruler_rect.right() + 22.0;
    let badge_rect = if head_visible {
        let badge_cx = head_x.clamp(ruler_rect.left() + 21.0, (ruler_rect.right() - 21.0).max(ruler_rect.left() + 21.0));
        Some(Rect::from_center_size(Pos2::new(badge_cx, ruler_rect.center().y), Vec2::new(42.0, 17.0)))
    } else {
        None
    };

    // 局部预览循环区间高亮带
    if let Some((in_t, out_t)) = dope.preview_range {
        let x0 = dope.time_to_x(in_t, track_left, track_w).clamp(ruler_rect.left(), ruler_rect.right());
        let x1 = dope.time_to_x(out_t, track_left, track_w).clamp(ruler_rect.left(), ruler_rect.right());
        if x1 > x0 + 1.0 {
            let band = Rect::from_min_max(Pos2::new(x0, ruler_rect.top()), Pos2::new(x1, ruler_rect.bottom()));
            ruler_painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(72, 212, 166, 38));
            let edge_col = Color32::from_rgb(88, 226, 178);
            ruler_painter.line_segment([Pos2::new(x0, ruler_rect.top()), Pos2::new(x0, ruler_rect.bottom())], Stroke::new(2.0_f32, edge_col));
            ruler_painter.line_segment([Pos2::new(x1, ruler_rect.top()), Pos2::new(x1, ruler_rect.bottom())], Stroke::new(2.0_f32, edge_col));
        }
    }

    for (t, label) in compute_ruler_ticks(dope, fps, track_w) {
        let x = dope.time_to_x(t, track_left, track_w);
        if x < ruler_rect.left() - 2.0 || x > ruler_rect.right() + 2.0 {
            continue;
        }
        ruler_painter.line_segment(
            [Pos2::new(x, ruler_rect.bottom() - 6.0), Pos2::new(x, ruler_rect.bottom())],
            Stroke::new(1.0_f32, theme::palette().border_subtle),
        );
        let label_x = x + 3.0;
        let label_est_w = label.len() as f32 * 6.2;
        let collides_badge = badge_rect.is_some_and(|b| {
            label_x < b.right() + 3.0 && (label_x + label_est_w) > b.left() - 3.0
        });
        if !collides_badge && label_x + label_est_w <= ruler_rect.right() - 2.0 {
            ruler_painter.text(
                Pos2::new(label_x, ruler_rect.top() + 3.0),
                egui::Align2::LEFT_TOP,
                label,
                egui::FontId::proportional(10.2),
                theme::palette().text_muted,
            );
        }
    }

    // 标尺上的动画事件旗帜
    if let Some(anim_idx) = app.document.instance.current_animation
        && let Some(anim) = app.document.skeleton.animations.get(anim_idx)
    {
        for ev in &anim.events {
            let x = dope.time_to_x(ev.time, track_left, track_w);
            if x < ruler_rect.left() - 8.0 || x > ruler_rect.right() + 8.0 {
                continue;
            }
            let flag_rect = Rect::from_min_size(Pos2::new(x - 5.0, ruler_rect.top() + 3.0), Vec2::splat(14.0));
            icons::paint_icon(&ruler_painter, flag_rect, Icon::EventFlag, theme::palette().accent_warm);
            let txt_x = x + 9.0;
            if badge_rect.is_none_or(|b| txt_x > b.right() + 3.0 || txt_x + 44.0 < b.left()) {
                ruler_painter.text(
                    Pos2::new(txt_x, ruler_rect.top() + 4.0),
                    egui::Align2::LEFT_TOP,
                    &ev.name,
                    egui::FontId::proportional(10.0),
                    theme::palette().accent_warm,
                );
            }
        }
    }

    // 多选关键帧时间括号与左右边缘缩放柄（类似 Spine 摄影表框选缩放）
    if let Some((t0, t1)) = dope.selected_time_span() {
        let x0 = dope.time_to_x(t0, track_left, track_w);
        let x1 = dope.time_to_x(t1, track_left, track_w);
        let bar_y = ruler_rect.bottom() - 4.0;
        let col = Color32::from_rgb(108, 206, 255);
        ruler_painter.rect_filled(
            Rect::from_min_max(Pos2::new(x0, bar_y - 2.0), Pos2::new(x1, ruler_rect.bottom())),
            CornerRadius::same(1),
            Color32::from_rgba_unmultiplied(108, 206, 255, 92),
        );
        ruler_painter.line_segment([Pos2::new(x0, bar_y), Pos2::new(x1, bar_y)], Stroke::new(2.0_f32, col));
        for hx in [x0, x1] {
            let handle = Rect::from_center_size(Pos2::new(hx, bar_y), Vec2::new(7.0, 9.0));
            ruler_painter.rect_filled(handle, CornerRadius::same(2), col);
            ruler_painter.rect_stroke(handle, CornerRadius::same(2), Stroke::new(1.0_f32, pal.border_dark), egui::StrokeKind::Inside);
        }
    }

    //播放头数字随主题强调色选择前景色。
    if let Some(badge) = badge_rect {
        let badge_txt = if dope.show_frames {
            format!("{}f", (app.document.instance.time * fps as f32).round() as i32)
        } else {
            format!("{:.2}", app.document.instance.time)
        };
        ruler_painter.rect_filled(badge, CornerRadius::same(3), theme::palette().accent_primary);
        ruler_painter.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            badge_txt,
            egui::FontId::proportional(10.5),
            theme::text_on_fill(pal.accent_primary),
        );
    }
}

fn paint_dopesheet_body(
    app: &SericApp,
    ui: &egui::Ui,
    body_rect: Rect,
    track_left: f32,
    track_w: f32,
    duration: f32,
    rows: &[DopeRow],
) {
    let lang = app.config.language;
    let dope = &app.document.dopesheet;
    let fps = app.config.default_fps.max(1);
    let painter = ui.painter_at(body_rect);
    let anim = app
        .document.instance
        .current_animation
        .and_then(|ai| app.document.skeleton.animations.get(ai));

    let pal = theme::palette();
    painter.rect_filled(body_rect, 0.0, pal.bg_timeline);
    painter.rect_filled(
        Rect::from_min_max(body_rect.min, Pos2::new(track_left, body_rect.bottom())),
        0.0,
        pal.bg_panel,
    );
    painter.line_segment(
        [Pos2::new(track_left, body_rect.top()), Pos2::new(track_left, body_rect.bottom())],
        Stroke::new(1.0_f32, pal.border_dark),
    );

    // 纵向时间刻度参考线（与缩放后的标尺严格对齐）
    for (t, _) in compute_ruler_ticks(dope, fps, track_w) {
        let x = dope.time_to_x(t, track_left, track_w);
        if x < track_left || x > track_left + track_w {
            continue;
        }
        painter.line_segment(
            [Pos2::new(x, body_rect.top()), Pos2::new(x, body_rect.bottom())],
            Stroke::new(1.0_f32, pal.border_subtle),
        );
    }

    // 预览循环区间边界竖线
    if let Some((in_t, out_t)) = dope.preview_range {
        let col = Color32::from_rgba_unmultiplied(88, 226, 178, 95);
        for edge_t in [in_t, out_t] {
            let x = dope.time_to_x(edge_t, track_left, track_w);
            if x >= track_left && x <= track_left + track_w {
                painter.line_segment(
                    [Pos2::new(x, body_rect.top()), Pos2::new(x, body_rect.bottom())],
                    Stroke::new(1.2_f32, col),
                );
            }
        }
    }

    // BPM 节拍参考线（存在音频轨道且开启节拍线时叠加显示）
    if app.audio.show_beats
        && let Some(track) = app
            .document
            .skeleton
            .audio_tracks
            .iter()
            .find(|t| !t.muted)
            .or_else(|| app.document.skeleton.audio_tracks.first())
    {
        let bpm = track.bpm.clamp(30.0, 300.0);
        let beat_sec = 60.0 / f64::from(bpm);
        let origin = f64::from(track.start_time);
        let span = f64::from(dope.view_t_max - dope.view_t_min);
        let pixels_per_beat = beat_sec * f64::from(track_w.max(1.0)) / span.max(1e-4);
        //缩小时只保留间距足够的整小节，放大时从当前可见的第一拍开始绘制。
        let step = if pixels_per_beat >= 4.0 { 1.0 } else { (1.0 / pixels_per_beat).ceil() * 4.0 };
        let interval = beat_sec * step;
        let first = ((f64::from(dope.view_t_min) - origin) / interval).ceil() as i64;
        let last = ((f64::from(dope.view_t_max.min(duration)) - origin) / interval).floor() as i64;
        for index in first..=last {
            let t = (origin + index as f64 * interval) as f32;
            let x = dope.time_to_x(t, track_left, track_w);
            let strong = step >= 4.0 || index.rem_euclid(4) == 0;
            let alpha = if strong { 86 } else { 36 };
            let color = Color32::from_rgba_unmultiplied(112, 224, 178, alpha);
            painter.line_segment(
                [Pos2::new(x, body_rect.top()), Pos2::new(x, body_rect.bottom())],
                Stroke::new(if strong { 1.2_f32 } else { 0.8_f32 }, color),
            );
        }
    }

    // 左侧轨道名严格裁剪在 CHANNEL_W 内，防止长名称越界重叠右侧关键帧菱形
    let label_clip = Rect::from_min_max(
        body_rect.min,
        Pos2::new((track_left - 4.0).max(body_rect.left()), body_rect.bottom()),
    )
    .intersect(ui.clip_rect());
    let label_painter = ui.painter_at(label_clip);

    // 仅绘制落入当前滚动可视区的摄影表行，740 骨全轨展开模式同样保持 O(可视行数) 开销
    let clip = ui.clip_rect();
    let first_row = ((clip.top() - body_rect.top()) / ROW_H).floor().max(0.0) as usize;
    let last_row = (((clip.bottom() - body_rect.top()) / ROW_H).ceil().max(0.0) as usize)
        .min(rows.len());

    let selected = index_selected_times(&dope.selected_keys);
    let edge_time = (dope.view_t_max - dope.view_t_min) * 6.0 / track_w.max(1.0);
    let visible = (dope.view_t_min - edge_time)..=(dope.view_t_max + edge_time);
    for (r, row) in rows.iter().enumerate().skip(first_row).take(last_row.saturating_sub(first_row)) {
        let y_top = body_rect.top() + r as f32 * ROW_H;
        let y_mid = y_top + ROW_H * 0.5;

        if r % 2 == 1 {
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(track_left + 1.0, y_top),
                    Pos2::new(body_rect.right(), y_top + ROW_H),
                ),
                0.0,
                pal.bg_subheader,
            );
        }
        painter.line_segment(
            [Pos2::new(body_rect.left(), y_top), Pos2::new(body_rect.right(), y_top)],
            Stroke::new(1.0_f32, pal.border_dark),
        );

        let draw_keys = |color| {
            if let Some(anim) = anim && let Some(target) = row_to_key_target(row) {
                let times = collect_target_times(anim, target, visible.clone());
                draw_row_keys(&painter, selected.get(&target), &times, track_left, track_w, y_mid, dope, app.document.instance.time, color);
            }
        };
        let draw_labeled_track = |label: &str, color| {
            label_painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, color);
            label_painter.text(Pos2::new(body_rect.left() + 18.0, y_mid), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(10.5), color);
            draw_keys(color);
        };
        match row {
            DopeRow::Summary => {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(body_rect.left(), y_top), Pos2::new(track_left, y_top + ROW_H)),
                    0.0,
                    pal.bg_subheader,
                );
                label_painter.text(
                    Pos2::new(body_rect.left() + 8.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    lang.text("◆ 总览", "◆ Summary"),
                    egui::FontId::proportional(11.0),
                    pal.text_primary,
                );
                draw_keys(pal.text_primary);
            }
            DopeRow::BoneHeader { bone_idx, tag, tag_col, is_primary } => {
                if *is_primary {
                    painter.rect_filled(
                        Rect::from_min_max(Pos2::new(body_rect.left(), y_top), Pos2::new(track_left, y_top + ROW_H)),
                        0.0,
                        theme::palette().bg_subpanel,
                    );
                }
                let is_dirty = app.document.dirty_bones.contains_key(bone_idx);
                let dot_c = if is_dirty {
                    theme::AUTO_KEY_RED
                } else if *is_primary {
                    theme::palette().accent_warm
                } else {
                    *tag_col
                };
                label_painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, dot_c);
                let name = app
                    .document.skeleton
                    .bones
                    .get(*bone_idx)
                    .map(|b| b.name.as_str())
                    .unwrap_or("?");
                let label = if tag.is_empty() {
                    name.to_string()
                } else {
                    format!("{name} {tag}")
                };
                label_painter.text(
                    Pos2::new(body_rect.left() + 18.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(11.0),
                    if *is_primary { pal.accent_primary } else { pal.text_primary },
                );
                draw_keys(theme::KEY_YELLOW);
            }
            DopeRow::BoneChannel { bone_idx, channel, label, dot_col } => {
                let dirty_ch = app
                    .document.dirty_bones
                    .get(bone_idx)
                    .is_some_and(|d| channel_intersects(*d, *channel));
                let has_key = app.has_channel_key_near_now(*bone_idx, *channel);
                let c = if dirty_ch {
                    theme::AUTO_KEY_RED
                } else if has_key {
                    theme::KEY_YELLOW
                } else {
                    *dot_col
                };
                label_painter.circle_filled(Pos2::new(body_rect.left() + 20.0, y_mid), 2.8, c);
                label_painter.text(
                    Pos2::new(body_rect.left() + 28.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    *label,
                    egui::FontId::proportional(10.5),
                    if dirty_ch { theme::AUTO_KEY_RED } else { theme::palette().text_muted },
                );
                draw_keys(theme::KEY_YELLOW);
            }
            DopeRow::IkTrack { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(76, 224, 198))),
            DopeRow::TransformTrack { label, .. } => draw_labeled_track(label, theme::palette().accent_warm),
            DopeRow::PathTrack { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(196, 152, 255))),
            DopeRow::PhysicsTrack { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(106, 178, 255))),
            DopeRow::SlotColor { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(245, 162, 112))),
            DopeRow::SlotVisible { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(138, 210, 152))),
            DopeRow::SlotAttachment { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(236, 198, 96))),
            DopeRow::DeformTrack { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(92, 224, 212))),
            DopeRow::ParticleRate { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(255, 166, 76))),
            DopeRow::ParticleBurst { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(255, 118, 96))),
            DopeRow::TrailActive { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(86, 206, 255))),
            DopeRow::BlendPadXY { label, .. } => draw_labeled_track(label, theme::ink_color(Color32::from_rgb(138, 198, 255))),
            DopeRow::DrawOrder => draw_labeled_track(lang.text("[绘制顺序] DrawOrder", "[DrawOrder]"), theme::ink_color(Color32::from_rgb(218, 138, 255))),
            DopeRow::AudioTrack { track_idx, label } => {
                if let Some(tr) = app.document.skeleton.audio_tracks.get(*track_idx) {
                    let col = if tr.muted {
                        theme::palette().text_muted
                    } else {
                        theme::ink_color(Color32::from_rgb(104, 222, 168))
                    };
                    label_painter.text(
                        Pos2::new(body_rect.left() + 10.0, y_mid),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(10.5),
                        col,
                    );
                    if let Some(wav) = app.audio.waveform(&tr.path) {
                        let start_x = dope.time_to_x(tr.start_time, track_left, track_w);
                        let end_x = dope.time_to_x(tr.start_time + wav.duration_sec, track_left, track_w);
                        let clip_l = start_x.max(track_left);
                        let clip_r = end_x.min(track_left + track_w);
                        if clip_r > clip_l + 2.0 {
                            let bg_rect = Rect::from_min_max(Pos2::new(clip_l, y_top + 2.0), Pos2::new(clip_r, y_top + ROW_H - 2.0));
                            painter.rect_filled(bg_rect, CornerRadius::same(2), Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26));
                            let peaks = &wav.peaks;
                            let half_h = (ROW_H - 5.0) * 0.5;
                            let total_span = (end_x - start_x).max(1.0);
                            for (bi, &pk) in peaks.iter().enumerate() {
                                let bx = start_x + (bi as f32 + 0.5) / peaks.len().max(1) as f32 * total_span;
                                if bx < track_left || bx > track_left + track_w {
                                    continue;
                                }
                                let amp = (pk * half_h).max(1.2);
                                painter.line_segment(
                                    [Pos2::new(bx, y_mid - amp), Pos2::new(bx, y_mid + amp)],
                                    Stroke::new(1.3_f32, col),
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // 贯穿摄影表的垂直蓝色播放头线
    let head_x = dope.time_to_x(app.document.instance.time.clamp(0.0, duration), track_left, track_w);
    if head_x >= track_left && head_x <= track_left + track_w {
        painter.line_segment(
            [Pos2::new(head_x, body_rect.top()), Pos2::new(head_x, body_rect.bottom())],
            Stroke::new(2.0_f32, theme::palette().accent_primary),
        );
    }
}

// 按当前范围组装多骨骼与全约束摄影表行列表（O(N) 位表去重 + 预建角色表）
fn build_dopesheet_rows(app: &SericApp) -> Vec<DopeRow> {
    let lang = app.config.language;
    let bone_count = app.document.skeleton.bones.len();
    let mut rows = vec![DopeRow::Summary];
    let anim = app
        .document.instance
        .current_animation
        .and_then(|ai| app.document.skeleton.animations.get(ai));

    // 复用预建骨骼角色位表，避免 AllKeyed 模式下每根骨骼重复遍历约束表
    let roles = shared_widgets::build_bone_roles(&app.document.skeleton);
    let role_tag = |b: usize| -> (&'static str, Color32) {
        let r = roles.get(b).copied().unwrap_or(0);
        if (r & ROLE_IK_TGT) != 0 {
            ("[IK目]", Color32::from_rgb(76, 224, 198))
        } else if (r & ROLE_IK_CHAIN) != 0 {
            ("[IK链]", Color32::from_rgb(76, 224, 198))
        } else if (r & ROLE_PHYS) != 0 {
            ("[物理]", Color32::from_rgb(106, 178, 255))
        } else {
            ("", theme::palette().text_muted)
        }
    };

    let mut listed = vec![false; bone_count];
    let b = app.selection.selected_bone;
    if b < bone_count {
        listed[b] = true;
        let (tag, tag_col) = role_tag(b);
        rows.push(DopeRow::BoneHeader { bone_idx: b, tag, tag_col, is_primary: true });
        rows.push(DopeRow::BoneChannel {
            bone_idx: b,
            channel: KeyChannels::TRANSLATE,
            label: lang.text("位置", "Translate"),
            dot_col: theme::AXIS_Y,
        });
        rows.push(DopeRow::BoneChannel {
            bone_idx: b,
            channel: KeyChannels::ROTATE,
            label: lang.text("旋转", "Rotate"),
            dot_col: theme::KEY_YELLOW,
        });
        rows.push(DopeRow::BoneChannel {
            bone_idx: b,
            channel: KeyChannels::SCALE,
            label: lang.text("缩放", "Scale"),
            dot_col: theme::AXIS_ROT,
        });
        rows.push(DopeRow::BoneChannel {
            bone_idx: b,
            channel: KeyChannels::SHEAR,
            label: lang.text("斜切", "Shear"),
            dot_col: theme::palette().accent_warm,
        });
    }

    match app.document.timeline_scope {
        TimelineScope::SelectedAndRelated => {
            for &b in &app.selection.selected_bones {
                if b < bone_count && !listed[b] {
                    listed[b] = true;
                    rows.push(DopeRow::BoneHeader {
                        bone_idx: b,
                        tag: "[多选]",
                        tag_col: Color32::from_rgb(245, 206, 98),
                        is_primary: false,
                    });
                }
            }
            for &b in &app.selection.selected_bones {
                if let Some((_, tgt)) = app.find_active_ik_for_bone(b)
                    && tgt < bone_count
                    && !listed[tgt]
                {
                    listed[tgt] = true;
                    rows.push(DopeRow::BoneHeader {
                        bone_idx: tgt,
                        tag: "[IK目标]",
                        tag_col: Color32::from_rgb(76, 224, 198),
                        is_primary: false,
                    });
                }
                for ci in app.ik_constraints_for_target(b) {
                    if let Some(Constraint::Ik(ik)) = app.document.skeleton.constraints.get(ci) {
                        for &cb in &ik.bones {
                            if cb < bone_count && !listed[cb] {
                                listed[cb] = true;
                                rows.push(DopeRow::BoneHeader {
                                    bone_idx: cb,
                                    tag: "[IK链]",
                                    tag_col: Color32::from_rgb(76, 224, 198),
                                    is_primary: false,
                                });
                            }
                        }
                    }
                }
            }
        }
        TimelineScope::AllKeyed => {
            for &b in &app.selection.selected_bones {
                if b < bone_count && !listed[b] {
                    listed[b] = true;
                    let (tag, tag_col) = role_tag(b);
                    rows.push(DopeRow::BoneHeader { bone_idx: b, tag, tag_col, is_primary: false });
                }
            }
            if let Some(a) = anim {
                for tr in &a.bone_tracks {
                    let has_any = !tr.is_empty();
                    if has_any && tr.bone_index < bone_count && !listed[tr.bone_index] {
                        listed[tr.bone_index] = true;
                        let (tag, tag_col) = role_tag(tr.bone_index);
                        rows.push(DopeRow::BoneHeader {
                            bone_idx: tr.bone_index,
                            tag,
                            tag_col,
                            is_primary: false,
                        });
                    }
                }
            }
        }
    }

    // 约束参数轨道（IK 权重轨道 / 物理风力与权重轨道）
    for (ci, c) in app.document.skeleton.constraints.iter().enumerate() {
        match c {
            Constraint::Ik(ik) => {
                let has_keys = anim.is_some_and(|a| {
                    a.ik_tracks.iter().any(|t| t.constraint_index == ci && !t.keys.is_empty())
                });
                let related = app.is_bone_selected(ik.target_bone)
                    || ik.bones.iter().any(|&b| app.is_bone_selected(b));
                if has_keys || related {
                    rows.push(DopeRow::IkTrack {
                        constraint_idx: ci,
                        label: format!("[IK] {}", ik.name),
                    });
                }
            }
            Constraint::Transform(tc) => {
                let has_keys = anim.is_some_and(|a| {
                    a.transform_tracks.iter().any(|t| t.constraint_index == ci && !t.keys.is_empty())
                });
                let related = app.is_bone_selected(tc.source_bone)
                    || tc.target_bones.iter().any(|&b| app.is_bone_selected(b));
                if has_keys || related {
                    rows.push(DopeRow::TransformTrack {
                        constraint_idx: ci,
                        label: format!("[变换] {}", tc.name),
                    });
                }
            }
            Constraint::Path(pc) => {
                let has_keys = anim.is_some_and(|a| {
                    a.path_tracks.iter().any(|t| {
                        t.constraint_index == ci
                            && (!t.position.is_empty() || !t.spacing.is_empty() || !t.mix.is_empty())
                    })
                });
                let related = pc.bones.iter().any(|&b| app.is_bone_selected(b));
                if has_keys || related {
                    rows.push(DopeRow::PathTrack {
                        constraint_idx: ci,
                        label: format!("[路径] {}", pc.name),
                    });
                }
            }
            Constraint::Physics(p) => {
                let has_keys = anim.is_some_and(|a| {
                    a.physics_tracks.iter().any(|t| t.constraint_index == ci && !t.keys.is_empty())
                });
                let related = app.is_bone_selected(p.bone_index);
                if has_keys || related {
                    rows.push(DopeRow::PhysicsTrack {
                        constraint_idx: ci,
                        label: format!("[物理] {}", p.name),
                    });
                }
            }
            _ => {}
        }
    }

    // 插槽颜色/显隐/附件切换与网格 FFD 变形轨道（完整覆盖摄影表通道）
    let mut shown_slot_set = vec![false; app.document.skeleton.slots.len()];
    if let Some(a) = anim {
        for tr in &a.slot_tracks {
            if tr.slot_index >= app.document.skeleton.slots.len() {
                continue;
            }
            let sname = &app.document.skeleton.slots[tr.slot_index].name;
            if !tr.color.is_empty() || !tr.dark_color.is_empty() {
                rows.push(DopeRow::SlotColor {
                    slot_idx: tr.slot_index,
                    label: format!("[色] {sname}"),
                });
                shown_slot_set[tr.slot_index] = true;
            }
            if !tr.visible.is_empty() {
                rows.push(DopeRow::SlotVisible {
                    slot_idx: tr.slot_index,
                    label: format!("[显] {sname}"),
                });
                shown_slot_set[tr.slot_index] = true;
            }
            if !tr.attachment.is_empty() {
                rows.push(DopeRow::SlotAttachment {
                    slot_idx: tr.slot_index,
                    label: format!("[件] {sname}"),
                });
                shown_slot_set[tr.slot_index] = true;
            }
        }
        let mut listed_deform = vec![false; app.document.skeleton.slots.len()];
        for dt in &a.deform_tracks {
            if dt.slot_index < app.document.skeleton.slots.len()
                && !dt.keys.is_empty()
                && !listed_deform[dt.slot_index]
            {
                listed_deform[dt.slot_index] = true;
                rows.push(DopeRow::DeformTrack {
                    slot_idx: dt.slot_index,
                    label: format!("[变形] {}", app.document.skeleton.slots[dt.slot_index].name),
                });
            }
        }
        for pt in &a.particle_tracks {
            if pt.slot_index < app.document.skeleton.slots.len() {
                let sname = &app.document.skeleton.slots[pt.slot_index].name;
                if !pt.rate_scale.is_empty() {
                    rows.push(DopeRow::ParticleRate {
                        slot_idx: pt.slot_index,
                        label: format!("[粒子倍率] {sname}"),
                    });
                }
                if !pt.burst.is_empty() {
                    rows.push(DopeRow::ParticleBurst {
                        slot_idx: pt.slot_index,
                        label: format!("[粒子爆发] {sname}"),
                    });
                }
            }
        }
        for tt in &a.trail_tracks {
            if tt.slot_index < app.document.skeleton.slots.len() && !tt.active.is_empty() {
                let sname = &app.document.skeleton.slots[tt.slot_index].name;
                rows.push(DopeRow::TrailActive {
                    slot_idx: tt.slot_index,
                    label: format!("[刀光拖尾] {sname}"),
                });
            }
        }
        for bt in &a.blend_pad_tracks {
            if bt.pad_index < app.document.skeleton.blend_pads.len() && !bt.xy.is_empty() {
                let pname = &app.document.skeleton.blend_pads[bt.pad_index].name;
                rows.push(DopeRow::BlendPadXY {
                    pad_idx: bt.pad_index,
                    label: format!("[2.5D盘] {pname}"),
                });
            }
        }
    }
    // 当前选中的插槽即使尚无帧，也提供颜色与附件行方便查看或右键管理
    if let Some(si) = app.selection.selected_slot
        && si < app.document.skeleton.slots.len()
        && !shown_slot_set[si]
    {
        let sname = &app.document.skeleton.slots[si].name;
        rows.push(DopeRow::SlotColor {
            slot_idx: si,
            label: format!("[色] {sname}"),
        });
    }

    // 绘制顺序轨道（有关键帧或存在绘制顺序分组时显示）
    if anim.is_some_and(|a| !a.draw_order.is_empty())
        || !app.document.skeleton.draw_order_groups.is_empty()
    {
        rows.push(DopeRow::DrawOrder);
    }

    // 音频波形轨道
    for (ti, tr) in app.document.skeleton.audio_tracks.iter().enumerate() {
        let prefix = if tr.muted { "🔇" } else { "♪" };
        rows.push(DopeRow::AudioTrack {
            track_idx: ti,
            label: format!("{prefix} {} ({:.0}BPM)", tr.name, tr.bpm),
        });
    }

    rows
}

fn channel_intersects(a: KeyChannels, b: KeyChannels) -> bool {
    (a.translate && b.translate)
        || (a.rotate && b.rotate)
        || (a.scale && b.scale)
        || (a.shear && b.shear)
}

// 按视口缩放映射绘制单行关键帧菱形，并高亮选中与当前帧
#[allow(clippy::too_many_arguments)]
fn draw_row_keys(
    painter: &egui::Painter,
    selected_times: Option<&std::collections::HashSet<i64>>,
    times: &[f32],
    track_left: f32,
    track_w: f32,
    y_mid: f32,
    dope: &DopesheetState,
    now: f32,
    base_col: Color32,
) {
    let border_default = Stroke::new(1.0_f32, theme::palette().border_dark);
    let border_selected = Stroke::new(1.3_f32, Color32::WHITE);
    let selected_fill = Color32::from_rgb(98, 206, 255);
    let right_limit = track_left + track_w + 6.0;
    let left_limit = track_left - 6.0;

    for &t in times {
        let x = dope.time_to_x(t, track_left, track_w);
        if x < left_limit || x > right_limit {
            continue;
        }
        let selected = selected_times.is_some_and(|keys| keys.contains(&quantize_ms(t)));
        let near = (t - now).abs() <= crate::app::KEY_EPS;
        let (radius, fill, border) = if selected {
            (5.3, selected_fill, border_selected)
        } else if near {
            (5.0, theme::palette().accent_warm, border_default)
        } else {
            (4.1, base_col, border_default)
        };
        shared_widgets::draw_diamond(painter, Pos2::new(x, y_mid), radius, fill, border);
    }
}

// 将摄影表行转换为可选择与编辑的轨道目标
fn row_to_key_target(row: &DopeRow) -> Option<DopeKeyTarget> {
    match *row {
        DopeRow::Summary => Some(DopeKeyTarget::Summary),
        DopeRow::BoneHeader { bone_idx, .. } => Some(DopeKeyTarget::BoneHeader { bone_idx }),
        DopeRow::BoneChannel { bone_idx, channel, .. } => {
            let kind = if channel.translate {
                BoneChannelKind::Translate
            } else if channel.rotate {
                BoneChannelKind::Rotate
            } else if channel.scale {
                BoneChannelKind::Scale
            } else {
                BoneChannelKind::Shear
            };
            Some(DopeKeyTarget::BoneChannel { bone_idx, channel: kind })
        }
        DopeRow::IkTrack { constraint_idx, .. } => Some(DopeKeyTarget::IkTrack { constraint_idx }),
        DopeRow::TransformTrack { constraint_idx, .. } => {
            Some(DopeKeyTarget::TransformTrack { constraint_idx })
        }
        DopeRow::PathTrack { constraint_idx, .. } => Some(DopeKeyTarget::PathTrack { constraint_idx }),
        DopeRow::PhysicsTrack { constraint_idx, .. } => {
            Some(DopeKeyTarget::PhysicsTrack { constraint_idx })
        }
        DopeRow::SlotColor { slot_idx, .. } => Some(DopeKeyTarget::SlotColor { slot_idx }),
        DopeRow::SlotVisible { slot_idx, .. } => Some(DopeKeyTarget::SlotVisible { slot_idx }),
        DopeRow::SlotAttachment { slot_idx, .. } => Some(DopeKeyTarget::SlotAttachment { slot_idx }),
        DopeRow::DeformTrack { slot_idx, .. } => Some(DopeKeyTarget::DeformTrack { slot_idx }),
        DopeRow::ParticleRate { slot_idx, .. } => Some(DopeKeyTarget::ParticleRate { slot_idx }),
        DopeRow::ParticleBurst { slot_idx, .. } => Some(DopeKeyTarget::ParticleBurst { slot_idx }),
        DopeRow::TrailActive { slot_idx, .. } => Some(DopeKeyTarget::TrailActive { slot_idx }),
        DopeRow::BlendPadXY { pad_idx, .. } => Some(DopeKeyTarget::BlendPadXY { pad_idx }),
        DopeRow::DrawOrder => Some(DopeKeyTarget::DrawOrder),
        DopeRow::AudioTrack { .. } => None,
    }
}

// 在屏幕 X 坐标 ±8.5px 容差内拾取目标轨道上最近的关键帧时间
fn find_hit_key_time(
    anim: &seric_core::Animation,
    target: DopeKeyTarget,
    cursor_x: f32,
    track_left: f32,
    track_w: f32,
    dope: &DopesheetState,
) -> Option<f32> {
    let min_t = dope.x_to_time(cursor_x - 8.5, track_left, track_w, anim.duration);
    let max_t = dope.x_to_time(cursor_x + 8.5, track_left, track_w, anim.duration);
    collect_target_times(anim, target, min_t..=max_t)
        .into_iter()
        .filter_map(|t| {
            let x = dope.time_to_x(t, track_left, track_w);
            let dist = (x - cursor_x).abs();
            (dist <= 8.5).then_some((t, dist))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _)| t)
}
