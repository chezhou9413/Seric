// 底部时间轴与多骨骼/IK/物理摄影表（播放头、分通道 Auto-Key、脏帧提示）

use crate::app::{EditorMode, KeyChannels, PropertyTab, SericApp, TimelineScope};
use crate::config::keymap::ShortcutAction;
use crate::ui::curve_editor;
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets::{
    self, ROLE_IK_CHAIN, ROLE_IK_TGT, ROLE_PHYS, record_drag_or_edit_undo,
};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use seric_core::Constraint;

const CHANNEL_W: f32 = 152.0;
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

    // 顶部控制条（动画切换 | Auto-Key 与 IK 链同步 | 播放传输 | 范围与脏帧 | 右侧帧号）
    let pal = theme::palette();
    egui::Frame::new()
        .fill(pal.bg_subheader)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.5;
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

                    egui::ComboBox::from_id_salt("timeline_anim_selector")
                        .width(124.0)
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

                // 分通道自动关键帧录制圆点
                let auto_tip = app.config.keymap.tooltip(
                    lang.text(
                        "自动关键帧（按通道精准写入）：开启后仅写入实际改动的通道，拖拽 IK 链骨时自动写目标骨位置",
                        "Auto Keying (Per-Channel): keys only modified channels and redirects IK chain drags to target",
                    ),
                    ShortcutAction::ToggleAutoKey,
                );
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::Record,
                    Vec2::new(24.0, 22.0),
                    13.5,
                    app.document.auto_key,
                    theme::AUTO_KEY_RED,
                    theme::palette().text_muted,
                    &auto_tip,
                )
                .clicked()
                {
                    app.document.auto_key = !app.document.auto_key;
                    app.status_message = if app.document.auto_key {
                        lang.text("自动关键帧已开启（按通道写入）", "Auto-Key ON (Per-Channel)").to_string()
                    } else {
                        lang.text("自动关键帧已关闭（改动将标记为待 K 脏帧）", "Auto-Key OFF (Changes marked dirty)").to_string()
                    };
                }

                // IK 目标写入时是否同步烘焙链骨旋转开关（SVG 图标）
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::Ik,
                    Vec2::new(24.0, 22.0),
                    13.5,
                    app.document.auto_key_bake_ik,
                    theme::palette().accent_primary,
                    theme::palette().text_muted,
                    lang.text(
                        "IK+链：关闭时自动K帧仅写目标骨位移（推荐）；开启时同步写入 IK 链骨旋转",
                        "IK+Chain: OFF keys IK target only; ON also bakes solved IK chain rotations",
                    ),
                )
                .clicked()
                {
                    app.document.auto_key_bake_ik = !app.document.auto_key_bake_ik;
                }

                // 摄影表轨道展示范围切换（全部有帧 / 仅选中及关联，SVG 图标）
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

                // 未写入脏帧快捷提交按钮
                if !app.document.dirty_bones.is_empty()
                    && svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::Check,
                        Color32::WHITE,
                        &format!("{}", app.document.dirty_bones.len()),
                        true,
                        theme::AUTO_KEY_RED,
                        lang.text(
                            "提交全部未 K 帧手动改动到当前时间",
                            "Commit all unsaved manual bone edits at current time",
                        ),
                    )
                    .clicked()
                {
                    app.commit_dirty_keyframes();
                }

                ui.separator();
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
                    app.document.playing = !app.document.playing;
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

                curve_editor::show_timeline_extra_controls(app, ui);

                // 音频参考轨道导入、节拍吸附与绘制顺序一键打帧
                ui.separator();
                let audio_resp = ui
                    .small_button(lang.text("+ 音频", "+ Audio"))
                    .on_hover_text(lang.text("导入本地 WAV 音频并在时间轴显示波形与节拍线", "Import WAV audio waveform for lip-sync & beat timing"));
                app.record_tutorial_target("btn_add_audio", audio_resp.rect);
                if audio_resp.clicked() {
                    app.import_audio_clip_dialog();
                }
                if !app.document.skeleton.audio_tracks.is_empty() {
                    if ui
                        .selectable_label(app.audio.show_beats, lang.text("节拍线", "Beats"))
                        .on_hover_text(lang.text("在时间轴显示 BPM 节拍参考线", "Show BPM beat grid"))
                        .clicked()
                    {
                        app.audio.show_beats = !app.audio.show_beats;
                    }
                    if ui
                        .selectable_label(app.audio.beat_snap, lang.text("对拍吸附", "Snap"))
                        .on_hover_text(lang.text("拖动播放头时自动吸附到半拍节拍点", "Snap playhead to half-beat grid"))
                        .clicked()
                    {
                        app.audio.beat_snap = !app.audio.beat_snap;
                    }
                }
                if ui
                    .small_button(lang.text("◆ 顺序帧", "◆ Order"))
                    .on_hover_text(lang.text("在当前时间写入插槽绘制顺序关键帧", "Key current draw order at playhead"))
                    .clicked()
                {
                    app.key_current_draw_order();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let fps = app.config.default_fps.max(1) as f32;
                    let cur_frame = (app.document.instance.time * fps).round() as u32;
                    let end_frame = (duration * fps).round().max(1.0) as u32;
                    ui.label(
                        egui::RichText::new(format!("/ {:.2}s ({end_frame}f)", duration))
                            .size(11.5)
                            .color(pal.text_muted),
                    );
                    egui::Frame::new()
                        .fill(pal.bg_input)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.2}s  F{cur_frame}", app.document.instance.time))
                                    .size(11.5)
                                    .strong()
                                    .color(theme::palette().accent_warm),
                            );
                        });
                });
            });
        });

    // 音频轨道存在时在标尺上方提供紧凑 BPM / 起始偏移 / 静音 / 删除微调条
    if !app.document.skeleton.audio_tracks.is_empty() {
        let mut remove_audio: Option<usize> = None;
        egui::Frame::new()
            .fill(pal.bg_panel)
            .stroke(Stroke::new(1.0_f32, pal.border_dark))
            .inner_margin(Margin::symmetric(8, 2))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for ti in 0..app.document.skeleton.audio_tracks.len() {
                        let name = app.document.skeleton.audio_tracks[ti].name.clone();
                        ui.label(egui::RichText::new(format!("♪ {name}")).size(10.5).color(Color32::from_rgb(122, 214, 178)));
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
                        if ui.small_button("×").clicked() {
                            remove_audio = Some(ti);
                        }
                    }
                });
            });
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

    // 固定顶部时间标尺（左侧标题 + 右侧刻度/事件旗帜/播放头胶囊）
    let total_w = ui.available_width().max(240.0);
    let (ruler_bar_rect, ruler_resp) =
        ui.allocate_exact_size(Vec2::new(total_w, RULER_H), Sense::click_and_drag());
    handle_wheel_step(app, ui, &ruler_resp, duration);

    let track_left = ruler_bar_rect.left() + CHANNEL_W;
    let track_right = (ruler_bar_rect.right() - 14.0).max(track_left + 40.0);
    let track_w = (track_right - track_left).max(1.0);
    let ruler_rect = Rect::from_min_max(
        Pos2::new(track_left, ruler_bar_rect.top()),
        Pos2::new(track_right, ruler_bar_rect.bottom()),
    );

    let (active_bpm, beat_start) = app
        .document
        .skeleton
        .audio_tracks
        .iter()
        .find(|t| !t.muted)
        .or_else(|| app.document.skeleton.audio_tracks.first())
        .map(|t| (t.bpm, t.start_time))
        .unwrap_or((120.0, 0.0));

    if (ruler_resp.clicked() || ruler_resp.dragged())
        && let Some(pos) = ruler_resp.interact_pointer_pos()
        && pos.x >= track_left
    {
        let frac = ((pos.x - track_left) / track_w).clamp(0.0, 1.0);
        let raw_t = frac * duration;
        app.seek_to_time(app.audio.snap_time(raw_t, active_bpm, beat_start).clamp(0.0, duration));
    }

    paint_ruler_bar(app, ui, ruler_bar_rect, ruler_rect, duration);

    // 可滚动多行摄影表区域
    let rows = build_dopesheet_rows(app);
    let avail_h = ui.available_height().max(60.0);
    let content_h = (rows.len() as f32 * ROW_H).max(avail_h);
    let mut clicked_bone: Option<(usize, bool)> = None;
    let mut clicked_slot: Option<usize> = None;
    let mut clicked_constraint_bone: Option<usize> = None;
    let mut open_target_tab: Option<PropertyTab> = None;
    let mut pending_del_target: Option<(DopeKeyTarget, f32, f32)> = None;
    let mut pending_toggle_mute_audio: Option<usize> = None;
    let drag_state_id = egui::Id::new("seric_dope_key_drag");

    egui::ScrollArea::vertical()
        .id_salt("timeline_dopesheet_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (body_rect, body_resp) =
                ui.allocate_exact_size(Vec2::new(total_w, content_h), Sense::click_and_drag());

            // 内容未超出视窗时允许滚轮单帧步进；超出时保留滚轮上下滚动轨道列表
            if content_h <= avail_h + 1.0 {
                handle_wheel_step(app, ui, &body_resp, duration);
            }

            let body_track_left = body_rect.left() + CHANNEL_W;
            let body_track_right = (body_rect.right() - 14.0).max(body_track_left + 40.0);
            let body_track_w = (body_track_right - body_track_left).max(1.0);

            let mut active_key_drag: Option<DopeKeyDrag> =
                ui.ctx().data(|d| d.get_temp(drag_state_id));

            // 悬停在关键帧菱形上或拖拽重定时显示水平拖动光标
            if active_key_drag.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            } else if let Some(hover_pos) = body_resp.hover_pos()
                && hover_pos.x >= body_track_left
                && let Some(ai) = app.document.instance.current_animation
                && let Some(anim) = app.document.skeleton.animations.get(ai)
            {
                let row_idx = ((hover_pos.y - body_rect.top()) / ROW_H).floor() as isize;
                if row_idx >= 0
                    && let Some(row) = rows.get(row_idx as usize)
                    && let Some(target) = row_to_key_target(row)
                    && find_hit_key_time(anim, target, hover_pos.x, body_track_left, body_track_w, duration).is_some()
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
            }

            // 左键开始拖拽时优先命中关键帧菱形以水平移动时间
            if body_resp.drag_started_by(egui::PointerButton::Primary)
                && let Some(pos) = body_resp.interact_pointer_pos()
                && pos.x >= body_track_left
                && let Some(ai) = app.document.instance.current_animation
                && let Some(anim) = app.document.skeleton.animations.get(ai)
            {
                let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                if row_idx >= 0
                    && let Some(row) = rows.get(row_idx as usize)
                    && let Some(target) = row_to_key_target(row)
                    && let Some(hit_t) = find_hit_key_time(anim, target, pos.x, body_track_left, body_track_w, duration)
                {
                    app.document.history.begin_drag(&app.document.skeleton);
                    app.seek_to_time(hit_t);
                    active_key_drag = Some(DopeKeyDrag {
                        anim_idx: ai,
                        target,
                        current_time: hit_t,
                        moved: false,
                    });
                    ui.ctx().data_mut(|d| d.insert_temp(drag_state_id, active_key_drag.unwrap()));
                }
            }

            if body_resp.dragged_by(egui::PointerButton::Primary)
                && let Some(pos) = body_resp.interact_pointer_pos()
            {
                if let Some(mut drag) = active_key_drag {
                    let frac = ((pos.x - body_track_left) / body_track_w).clamp(0.0, 1.0);
                    let raw_t = frac * duration;
                    let new_t = app.audio.snap_time(raw_t, active_bpm, beat_start).clamp(0.0, duration);
                    if (new_t - drag.current_time).abs() > 1e-4
                        && let Some(anim) = app.document.skeleton.animations.get_mut(drag.anim_idx)
                        && retime_target_key(anim, drag.target, drag.current_time, new_t)
                    {
                        drag.current_time = new_t;
                        drag.moved = true;
                        ui.ctx().data_mut(|d| d.insert_temp(drag_state_id, drag));
                        app.seek_to_time(new_t);
                    }
                    active_key_drag = Some(drag);
                } else if pos.x >= body_track_left {
                    let frac = ((pos.x - body_track_left) / body_track_w).clamp(0.0, 1.0);
                    let raw_t = frac * duration;
                    app.seek_to_time(app.audio.snap_time(raw_t, active_bpm, beat_start).clamp(0.0, duration));
                }
            }

            if let Some(drag) = active_key_drag
                && (body_resp.drag_stopped_by(egui::PointerButton::Primary)
                    || !ui.input(|i| i.pointer.primary_down()))
            {
                ui.ctx().data_mut(|d| d.remove::<DopeKeyDrag>(drag_state_id));
                app.document.history.end_drag(drag.moved);
            }

            if body_resp.clicked_by(egui::PointerButton::Primary)
                && let Some(pos) = body_resp.interact_pointer_pos()
            {
                if pos.x >= body_track_left {
                    let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                    let hit_t = (row_idx >= 0)
                        .then(|| rows.get(row_idx as usize))
                        .flatten()
                        .and_then(row_to_key_target)
                        .and_then(|target| {
                            let anim = app
                                .document
                                .instance
                                .current_animation
                                .and_then(|ai| app.document.skeleton.animations.get(ai))?;
                            find_hit_key_time(anim, target, pos.x, body_track_left, body_track_w, duration)
                        });
                    let seek_t = hit_t.unwrap_or_else(|| {
                        let frac = ((pos.x - body_track_left) / body_track_w).clamp(0.0, 1.0);
                        app.audio
                            .snap_time(frac * duration, active_bpm, beat_start)
                            .clamp(0.0, duration)
                    });
                    app.seek_to_time(seek_t);
                } else {
                    let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                    if row_idx >= 0
                        && let Some(row) = rows.get(row_idx as usize)
                    {
                        let multi_mod = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command);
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
                            | DopeRow::DeformTrack { slot_idx, .. } => {
                                clicked_slot = Some(*slot_idx);
                                open_target_tab = Some(PropertyTab::Slot);
                            }
                            DopeRow::AudioTrack { track_idx, .. } => {
                                pending_toggle_mute_audio = Some(*track_idx);
                            }
                            DopeRow::Summary | DopeRow::DrawOrder => {}
                        }
                    }
                }
            }
            // 右键点击摄影表行可删除指针位置或播放头附近的关键帧（覆盖骨骼、约束、插槽、变形与绘制顺序）
            if body_resp.secondary_clicked()
                && let Some(pos) = body_resp.interact_pointer_pos()
            {
                let row_idx = ((pos.y - body_rect.top()) / ROW_H).floor() as isize;
                if row_idx >= 0
                    && let Some(row) = rows.get(row_idx as usize)
                    && let Some(target) = row_to_key_target(row)
                {
                    let (del_t, tol) = if pos.x >= body_track_left {
                        let hit = app
                            .document
                            .instance
                            .current_animation
                            .and_then(|ai| app.document.skeleton.animations.get(ai))
                            .and_then(|anim| {
                                find_hit_key_time(anim, target, pos.x, body_track_left, body_track_w, duration)
                            });
                        if let Some(t) = hit {
                            (t, 0.008)
                        } else {
                            let frac = ((pos.x - body_track_left) / body_track_w).clamp(0.0, 1.0);
                            (frac * duration, 0.025)
                        }
                    } else {
                        (app.document.instance.time, 0.025)
                    };
                    pending_del_target = Some((target, del_t, tol));
                }
            }

            paint_dopesheet_body(
                app,
                ui,
                body_rect,
                body_track_left,
                body_track_w,
                duration,
                &rows,
            );
        });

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
    }
    if let Some(tab) = open_target_tab {
        app.open_property_tab(tab);
    }
    if let Some((target, del_t, tol)) = pending_del_target
        && let Some(ai) = app.document.instance.current_animation
    {
        let has_hit = app
            .document
            .skeleton
            .animations
            .get(ai)
            .is_some_and(|a| collect_target_times(a, target).iter().any(|&t| (t - del_t).abs() < tol));
        if has_hit {
            app.push_history_snapshot();
            if let Some(anim) = app.document.skeleton.animations.get_mut(ai)
                && delete_target_keys_near(anim, target, del_t, tol)
            {
                app.refresh_pose();
                app.status_message = format!(
                    "{} ({:.2}s)",
                    lang.text("已删除关键帧", "Deleted keyframe"),
                    del_t
                );
            }
        }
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

fn handle_wheel_step(app: &mut SericApp, ui: &egui::Ui, response: &egui::Response, duration: f32) {
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 2.0 {
            let step = 1.0 / app.config.default_fps.max(1) as f32;
            let delta = if scroll > 0.0 { -step } else { step };
            let next_t = (app.document.instance.time + delta).clamp(0.0, duration);
            app.seek_to_time(next_t);
        }
    }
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
    let painter = ui.painter_at(bar_rect);
    painter.rect_filled(
        Rect::from_min_max(bar_rect.min, Pos2::new(ruler_rect.left(), bar_rect.bottom())),
        0.0,
        pal.bg_panel,
    );
    painter.rect_filled(ruler_rect, 0.0, pal.bg_header);
    painter.line_segment(
        [Pos2::new(ruler_rect.left(), bar_rect.top()), Pos2::new(ruler_rect.left(), bar_rect.bottom())],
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
    painter.text(
        Pos2::new(bar_rect.left() + 8.0, bar_rect.center().y),
        egui::Align2::LEFT_CENTER,
        sel_title,
        egui::FontId::proportional(11.5),
        theme::palette().accent_warm,
    );

    let ticks = 10;
    for i in 0..=ticks {
        let frac = i as f32 / ticks as f32;
        let x = ruler_rect.left() + frac * ruler_rect.width();
        painter.line_segment(
            [Pos2::new(x, ruler_rect.bottom() - 6.0), Pos2::new(x, ruler_rect.bottom())],
            Stroke::new(1.0_f32, theme::palette().border_subtle),
        );
        painter.text(
            Pos2::new(x + 3.0, ruler_rect.top() + 4.0),
            egui::Align2::LEFT_TOP,
            format!("{:.1}s", frac * duration),
            egui::FontId::proportional(10.5),
            theme::palette().text_muted,
        );
    }

    // 标尺上的动画事件旗帜
    if let Some(anim_idx) = app.document.instance.current_animation
        && let Some(anim) = app.document.skeleton.animations.get(anim_idx)
    {
        for ev in &anim.events {
            let frac = (ev.time / duration).clamp(0.0, 1.0);
            let x = ruler_rect.left() + frac * ruler_rect.width();
            let flag_rect = Rect::from_min_size(Pos2::new(x - 5.0, ruler_rect.top() + 3.0), Vec2::splat(14.0));
            icons::paint_icon(&painter, flag_rect, Icon::EventFlag, theme::palette().accent_warm);
            painter.text(
                Pos2::new(x + 9.0, ruler_rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                &ev.name,
                egui::FontId::proportional(10.0),
                theme::palette().accent_warm,
            );
        }
    }

    // 蓝色胶囊播放头
    let head_frac = (app.document.instance.time / duration).clamp(0.0, 1.0);
    let head_x = ruler_rect.left() + head_frac * ruler_rect.width();
    let badge = Rect::from_center_size(
        Pos2::new(head_x, ruler_rect.center().y),
        Vec2::new(42.0, 17.0),
    );
    painter.rect_filled(badge, CornerRadius::same(3), theme::palette().accent_primary);
    painter.text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        format!("{:.2}", app.document.instance.time),
        egui::FontId::proportional(10.5),
        Color32::WHITE,
    );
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

    // 纵向时间刻度参考线
    let ticks = 10;
    for i in 0..=ticks {
        let frac = i as f32 / ticks as f32;
        let x = track_left + frac * track_w;
        painter.line_segment(
            [Pos2::new(x, body_rect.top()), Pos2::new(x, body_rect.bottom())],
            Stroke::new(1.0_f32, pal.border_subtle),
        );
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
        let beat_sec = 60.0 / bpm;
        let mut idx = 0usize;
        let mut t = track.start_time.rem_euclid(beat_sec);
        while t <= duration + 1e-4 && idx < 400 {
            let x = track_left + (t / duration).clamp(0.0, 1.0) * track_w;
            let strong = idx.is_multiple_of(4);
            let col = if strong {
                Color32::from_rgba_unmultiplied(112, 224, 178, 86)
            } else {
                Color32::from_rgba_unmultiplied(112, 224, 178, 36)
            };
            painter.line_segment(
                [Pos2::new(x, body_rect.top()), Pos2::new(x, body_rect.bottom())],
                Stroke::new(if strong { 1.2_f32 } else { 0.8_f32 }, col),
            );
            t += beat_sec;
            idx += 1;
        }
    }

    // 仅绘制落入当前滚动可视区的摄影表行，740 骨全轨展开模式同样保持 O(可视行数) 开销
    let clip = ui.clip_rect();
    let first_row = ((clip.top() - body_rect.top()) / ROW_H).floor().max(0.0) as usize;
    let last_row = (((clip.bottom() - body_rect.top()) / ROW_H).ceil().max(0.0) as usize)
        .min(rows.len());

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

        match row {
            DopeRow::Summary => {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(body_rect.left(), y_top), Pos2::new(track_left, y_top + ROW_H)),
                    0.0,
                    pal.bg_subheader,
                );
                painter.text(
                    Pos2::new(body_rect.left() + 8.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    lang.text("◆ 总览 Summary", "◆ Summary"),
                    egui::FontId::proportional(11.0),
                    pal.text_primary,
                );
                if let Some(a) = anim {
                    draw_summary_keys_bucketed(
                        &painter,
                        a,
                        track_left,
                        track_w,
                        y_mid,
                        duration,
                        app.document.instance.time,
                        theme::palette().text_primary,
                    );
                }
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
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, dot_c);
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
                painter.text(
                    Pos2::new(body_rect.left() + 18.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(11.0),
                    if *is_primary { Color32::WHITE } else { theme::palette().text_primary },
                );
                if let Some(a) = anim {
                    let times = collect_bone_all_times(a, *bone_idx);
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, theme::KEY_YELLOW);
                }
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
                painter.circle_filled(Pos2::new(body_rect.left() + 20.0, y_mid), 2.8, c);
                painter.text(
                    Pos2::new(body_rect.left() + 28.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    *label,
                    egui::FontId::proportional(10.5),
                    if dirty_ch { theme::AUTO_KEY_RED } else { theme::palette().text_muted },
                );
                if let Some(a) = anim
                    && let Some(track) = a.bone_tracks.iter().find(|t| t.bone_index == *bone_idx)
                {
                    let times: Vec<f32> = if channel.translate {
                        track.translate.iter().map(|k| k.time).collect()
                    } else if channel.rotate {
                        track.rotate.iter().map(|k| k.time).collect()
                    } else if channel.scale {
                        track.scale.iter().map(|k| k.time).collect()
                    } else {
                        track.shear.iter().map(|k| k.time).collect()
                    };
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, theme::KEY_YELLOW);
                }
            }
            DopeRow::IkTrack { constraint_idx, label } => {
                let col = Color32::from_rgb(76, 224, 198);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(
                    Pos2::new(body_rect.left() + 18.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(10.5),
                    col,
                );
                if let Some(a) = anim
                    && let Some(track) = a.ik_tracks.iter().find(|t| t.constraint_index == *constraint_idx)
                {
                    let times: Vec<f32> = track.keys.iter().map(|k| k.time).collect();
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::TransformTrack { constraint_idx, label } => {
                let col = theme::palette().accent_warm;
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(
                    Pos2::new(body_rect.left() + 18.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(10.5),
                    col,
                );
                if let Some(a) = anim
                    && let Some(track) = a.transform_tracks.iter().find(|t| t.constraint_index == *constraint_idx)
                {
                    let times: Vec<f32> = track.keys.iter().map(|k| k.time).collect();
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::PathTrack { constraint_idx, label } => {
                let col = Color32::from_rgb(196, 152, 255);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(
                    Pos2::new(body_rect.left() + 18.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(10.5),
                    col,
                );
                if let Some(a) = anim
                    && let Some(track) = a.path_tracks.iter().find(|t| t.constraint_index == *constraint_idx)
                {
                    let mut times: Vec<f32> = track.position.iter().map(|k| k.time).collect();
                    times.extend(track.spacing.iter().map(|k| k.time));
                    times.extend(track.mix.iter().map(|k| k.time));
                    dedup_times(&mut times);
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::PhysicsTrack { constraint_idx, label } => {
                let col = Color32::from_rgb(106, 178, 255);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(
                    Pos2::new(body_rect.left() + 18.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(10.5),
                    col,
                );
                if let Some(a) = anim
                    && let Some(track) = a.physics_tracks.iter().find(|t| t.constraint_index == *constraint_idx)
                {
                    let times: Vec<f32> = track.keys.iter().map(|k| k.time).collect();
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::SlotColor { slot_idx, label } => {
                let col = Color32::from_rgb(245, 162, 112);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(Pos2::new(body_rect.left() + 18.0, y_mid), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(10.5), col);
                if let Some(a) = anim
                    && let Some(tr) = a.slot_tracks.iter().find(|t| t.slot_index == *slot_idx)
                {
                    let mut times: Vec<f32> = tr.color.iter().map(|k| k.time).collect();
                    times.extend(tr.dark_color.iter().map(|k| k.time));
                    dedup_times(&mut times);
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::SlotVisible { slot_idx, label } => {
                let col = Color32::from_rgb(138, 210, 152);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(Pos2::new(body_rect.left() + 18.0, y_mid), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(10.5), col);
                if let Some(a) = anim
                    && let Some(tr) = a.slot_tracks.iter().find(|t| t.slot_index == *slot_idx)
                {
                    let times: Vec<f32> = tr.visible.iter().map(|k| k.time).collect();
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::SlotAttachment { slot_idx, label } => {
                let col = Color32::from_rgb(236, 198, 96);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(Pos2::new(body_rect.left() + 18.0, y_mid), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(10.5), col);
                if let Some(a) = anim
                    && let Some(tr) = a.slot_tracks.iter().find(|t| t.slot_index == *slot_idx)
                {
                    let times: Vec<f32> = tr.attachment.iter().map(|k| k.time).collect();
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::DeformTrack { slot_idx, label } => {
                let col = Color32::from_rgb(92, 224, 212);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(Pos2::new(body_rect.left() + 18.0, y_mid), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(10.5), col);
                if let Some(a) = anim {
                    let mut times: Vec<f32> = a
                        .deform_tracks
                        .iter()
                        .filter(|t| t.slot_index == *slot_idx)
                        .flat_map(|t| t.keys.iter().map(|k| k.time))
                        .collect();
                    dedup_times(&mut times);
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::DrawOrder => {
                let col = Color32::from_rgb(218, 138, 255);
                painter.circle_filled(Pos2::new(body_rect.left() + 10.0, y_mid), 3.0, col);
                painter.text(
                    Pos2::new(body_rect.left() + 18.0, y_mid),
                    egui::Align2::LEFT_CENTER,
                    lang.text("[绘制顺序] DrawOrder", "[DrawOrder]"),
                    egui::FontId::proportional(10.5),
                    col,
                );
                if let Some(a) = anim {
                    let times: Vec<f32> = a.draw_order.iter().map(|k| k.time).collect();
                    draw_row_keys(&painter, &times, track_left, track_w, y_mid, duration, app.document.instance.time, col);
                }
            }
            DopeRow::AudioTrack { track_idx, label } => {
                if let Some(tr) = app.document.skeleton.audio_tracks.get(*track_idx) {
                    let col = if tr.muted {
                        theme::palette().text_muted
                    } else {
                        Color32::from_rgb(104, 222, 168)
                    };
                    painter.text(
                        Pos2::new(body_rect.left() + 10.0, y_mid),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(10.5),
                        col,
                    );
                    if let Some(wav) = app.audio.waveforms.get(&tr.path) {
                        let start_x = track_left + (tr.start_time / duration) * track_w;
                        let end_x = track_left + ((tr.start_time + wav.duration_sec) / duration) * track_w;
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
    let head_frac = (app.document.instance.time / duration).clamp(0.0, 1.0);
    let head_x = track_left + head_frac * track_w;
    painter.line_segment(
        [Pos2::new(head_x, body_rect.top()), Pos2::new(head_x, body_rect.bottom())],
        Stroke::new(2.0_f32, theme::palette().accent_primary),
    );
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
            label: lang.text("位置 Translate", "Translate"),
            dot_col: theme::AXIS_Y,
        });
        rows.push(DopeRow::BoneChannel {
            bone_idx: b,
            channel: KeyChannels::ROTATE,
            label: lang.text("旋转 Rotate", "Rotate"),
            dot_col: theme::KEY_YELLOW,
        });
        rows.push(DopeRow::BoneChannel {
            bone_idx: b,
            channel: KeyChannels::SCALE,
            label: lang.text("缩放 Scale", "Scale"),
            dot_col: theme::AXIS_ROT,
        });
        rows.push(DopeRow::BoneChannel {
            bone_idx: b,
            channel: KeyChannels::SHEAR,
            label: lang.text("斜切 Shear", "Shear"),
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
                    let has_any = !tr.translate.is_empty()
                        || !tr.rotate.is_empty()
                        || !tr.scale.is_empty()
                        || !tr.shear.is_empty();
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

// 屏幕像素分桶去重绘制总览关键帧（零排序、O(总帧数)，避免 700 骨叠加绘制数千个重影菱形）
#[allow(clippy::too_many_arguments)]
fn draw_summary_keys_bucketed(
    painter: &egui::Painter,
    anim: &seric_core::Animation,
    track_left: f32,
    track_w: f32,
    y_mid: f32,
    duration: f32,
    now: f32,
    base_col: Color32,
) {
    let bucket_count = ((track_w / 3.0).ceil() as usize).clamp(32, 1024);
    let mut buckets = vec![0u8; bucket_count];
    let inv_dur = 1.0 / duration.max(1e-4);
    let max_b = bucket_count - 1;

    let mut mark = |t: f32| {
        let frac = (t * inv_dur).clamp(0.0, 1.0);
        let bi = ((frac * max_b as f32).round() as usize).min(max_b);
        let flag = if (t - now).abs() < 0.025 { 2 } else { 1 };
        if flag > buckets[bi] {
            buckets[bi] = flag;
        }
    };

    for tr in &anim.bone_tracks {
        for k in &tr.translate { mark(k.time); }
        for k in &tr.rotate { mark(k.time); }
        for k in &tr.scale { mark(k.time); }
        for k in &tr.shear { mark(k.time); }
    }
    for tr in &anim.ik_tracks {
        for k in &tr.keys { mark(k.time); }
    }
    for tr in &anim.transform_tracks {
        for k in &tr.keys { mark(k.time); }
    }
    for tr in &anim.path_tracks {
        for k in &tr.position { mark(k.time); }
        for k in &tr.spacing { mark(k.time); }
        for k in &tr.mix { mark(k.time); }
    }
    for tr in &anim.physics_tracks {
        for k in &tr.keys { mark(k.time); }
    }
    for tr in &anim.slot_tracks {
        for k in &tr.color { mark(k.time); }
        for k in &tr.dark_color { mark(k.time); }
        for k in &tr.visible { mark(k.time); }
        for k in &tr.attachment { mark(k.time); }
    }
    for tr in &anim.deform_tracks {
        for k in &tr.keys { mark(k.time); }
    }
    for k in &anim.draw_order {
        mark(k.time);
    }

    for (bi, &flag) in buckets.iter().enumerate() {
        if flag == 0 {
            continue;
        }
        let frac = bi as f32 / max_b as f32;
        let x = track_left + frac * track_w;
        let near = flag == 2;
        let fill = if near { theme::palette().accent_warm } else { base_col };
        shared_widgets::draw_diamond(
            painter,
            Pos2::new(x, y_mid),
            if near { 5.0 } else { 4.1 },
            fill,
            Stroke::new(1.0_f32, theme::palette().border_dark),
        );
    }
}

fn collect_bone_all_times(anim: &seric_core::Animation, bone_idx: usize) -> Vec<f32> {
    let mut times = Vec::new();
    if let Some(tr) = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx) {
        times.extend(tr.translate.iter().map(|k| k.time));
        times.extend(tr.rotate.iter().map(|k| k.time));
        times.extend(tr.scale.iter().map(|k| k.time));
        times.extend(tr.shear.iter().map(|k| k.time));
    }
    dedup_times(&mut times);
    times
}

fn dedup_times(times: &mut Vec<f32>) {
    times.sort_by(|a, b| a.total_cmp(b));
    let mut out = Vec::with_capacity(times.len());
    for t in times.drain(..) {
        if out.last().is_none_or(|prev: &f32| (t - *prev).abs() > 0.005) {
            out.push(t);
        }
    }
    *times = out;
}

#[allow(clippy::too_many_arguments)]
fn draw_row_keys(
    painter: &egui::Painter,
    times: &[f32],
    track_left: f32,
    track_w: f32,
    y_mid: f32,
    duration: f32,
    now: f32,
    base_col: Color32,
) {
    let border = Stroke::new(1.0_f32, theme::palette().border_dark);
    for &t in times {
        let frac = (t / duration).clamp(0.0, 1.0);
        let x = track_left + frac * track_w;
        let near = (t - now).abs() < 0.025;
        let fill = if near { theme::palette().accent_warm } else { base_col };
        shared_widgets::draw_diamond(painter, Pos2::new(x, y_mid), if near { 5.0 } else { 4.1 }, fill, border);
    }
}

// 摄影表可重定时/删除的轨道目标
#[derive(Clone, Copy)]
enum DopeKeyTarget {
    BoneHeader { bone_idx: usize },
    BoneChannel { bone_idx: usize, channel: KeyChannels },
    IkTrack { constraint_idx: usize },
    TransformTrack { constraint_idx: usize },
    PathTrack { constraint_idx: usize },
    PhysicsTrack { constraint_idx: usize },
    SlotColor { slot_idx: usize },
    SlotVisible { slot_idx: usize },
    SlotAttachment { slot_idx: usize },
    DeformTrack { slot_idx: usize },
    DrawOrder,
}

// 摄影表左键水平拖拽关键帧的临时状态
#[derive(Clone, Copy)]
struct DopeKeyDrag {
    anim_idx: usize,
    target: DopeKeyTarget,
    current_time: f32,
    moved: bool,
}

fn row_to_key_target(row: &DopeRow) -> Option<DopeKeyTarget> {
    match *row {
        DopeRow::BoneHeader { bone_idx, .. } => Some(DopeKeyTarget::BoneHeader { bone_idx }),
        DopeRow::BoneChannel { bone_idx, channel, .. } => {
            Some(DopeKeyTarget::BoneChannel { bone_idx, channel })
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
        DopeRow::DrawOrder => Some(DopeKeyTarget::DrawOrder),
        DopeRow::Summary | DopeRow::AudioTrack { .. } => None,
    }
}

// 收集指定轨道目标的全部关键帧时间点
fn collect_target_times(anim: &seric_core::Animation, target: DopeKeyTarget) -> Vec<f32> {
    match target {
        DopeKeyTarget::BoneHeader { bone_idx } => collect_bone_all_times(anim, bone_idx),
        DopeKeyTarget::BoneChannel { bone_idx, channel } => {
            let Some(tr) = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx) else {
                return Vec::new();
            };
            if channel.translate {
                tr.translate.iter().map(|k| k.time).collect()
            } else if channel.rotate {
                tr.rotate.iter().map(|k| k.time).collect()
            } else if channel.scale {
                tr.scale.iter().map(|k| k.time).collect()
            } else {
                tr.shear.iter().map(|k| k.time).collect()
            }
        }
        DopeKeyTarget::IkTrack { constraint_idx } => anim
            .ik_tracks
            .iter()
            .find(|t| t.constraint_index == constraint_idx)
            .map(|t| t.keys.iter().map(|k| k.time).collect())
            .unwrap_or_default(),
        DopeKeyTarget::TransformTrack { constraint_idx } => anim
            .transform_tracks
            .iter()
            .find(|t| t.constraint_index == constraint_idx)
            .map(|t| t.keys.iter().map(|k| k.time).collect())
            .unwrap_or_default(),
        DopeKeyTarget::PathTrack { constraint_idx } => {
            let mut times = Vec::new();
            if let Some(tr) = anim.path_tracks.iter().find(|t| t.constraint_index == constraint_idx) {
                times.extend(tr.position.iter().map(|k| k.time));
                times.extend(tr.spacing.iter().map(|k| k.time));
                times.extend(tr.mix.iter().map(|k| k.time));
                dedup_times(&mut times);
            }
            times
        }
        DopeKeyTarget::PhysicsTrack { constraint_idx } => anim
            .physics_tracks
            .iter()
            .find(|t| t.constraint_index == constraint_idx)
            .map(|t| t.keys.iter().map(|k| k.time).collect())
            .unwrap_or_default(),
        DopeKeyTarget::SlotColor { slot_idx } => {
            let mut times = Vec::new();
            if let Some(tr) = anim.slot_tracks.iter().find(|t| t.slot_index == slot_idx) {
                times.extend(tr.color.iter().map(|k| k.time));
                times.extend(tr.dark_color.iter().map(|k| k.time));
                dedup_times(&mut times);
            }
            times
        }
        DopeKeyTarget::SlotVisible { slot_idx } => anim
            .slot_tracks
            .iter()
            .find(|t| t.slot_index == slot_idx)
            .map(|t| t.visible.iter().map(|k| k.time).collect())
            .unwrap_or_default(),
        DopeKeyTarget::SlotAttachment { slot_idx } => anim
            .slot_tracks
            .iter()
            .find(|t| t.slot_index == slot_idx)
            .map(|t| t.attachment.iter().map(|k| k.time).collect())
            .unwrap_or_default(),
        DopeKeyTarget::DeformTrack { slot_idx } => {
            let mut times: Vec<f32> = anim
                .deform_tracks
                .iter()
                .filter(|t| t.slot_index == slot_idx)
                .flat_map(|t| t.keys.iter().map(|k| k.time))
                .collect();
            dedup_times(&mut times);
            times
        }
        DopeKeyTarget::DrawOrder => anim.draw_order.iter().map(|k| k.time).collect(),
    }
}

// 在屏幕 X 坐标 ±6.5px 容差内拾取目标轨道上最近的关键帧时间
fn find_hit_key_time(
    anim: &seric_core::Animation,
    target: DopeKeyTarget,
    click_x: f32,
    track_left: f32,
    track_w: f32,
    duration: f32,
) -> Option<f32> {
    let inv_dur = 1.0 / duration.max(1e-4);
    collect_target_times(anim, target)
        .into_iter()
        .filter_map(|t| {
            let x = track_left + (t * inv_dur).clamp(0.0, 1.0) * track_w;
            let dist = (x - click_x).abs();
            (dist <= 6.5).then_some((t, dist))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _)| t)
}

fn retime_nearest_key<T, F, S>(keys: &mut [T], old_t: f32, new_t: f32, get_t: F, set_t: S) -> bool
where
    F: Fn(&T) -> f32,
    S: Fn(&mut T, f32),
{
    let best = keys
        .iter()
        .enumerate()
        .filter_map(|(i, k)| {
            let d = (get_t(k) - old_t).abs();
            (d < 0.008).then_some((i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    if let Some(i) = best {
        set_t(&mut keys[i], new_t);
        keys.sort_by(|a, b| get_t(a).total_cmp(&get_t(b)));
        true
    } else {
        false
    }
}

// 将目标轨道在 old_t 处的关键帧移动到 new_t 并保持时间升序
fn retime_target_key(
    anim: &mut seric_core::Animation,
    target: DopeKeyTarget,
    old_t: f32,
    new_t: f32,
) -> bool {
    match target {
        DopeKeyTarget::BoneHeader { bone_idx } => {
            let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) else {
                return false;
            };
            let mut m = false;
            m |= retime_nearest_key(&mut tr.translate, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m |= retime_nearest_key(&mut tr.rotate, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m |= retime_nearest_key(&mut tr.scale, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m |= retime_nearest_key(&mut tr.shear, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m
        }
        DopeKeyTarget::BoneChannel { bone_idx, channel } => {
            let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) else {
                return false;
            };
            if channel.translate {
                retime_nearest_key(&mut tr.translate, old_t, new_t, |k| k.time, |k, t| k.time = t)
            } else if channel.rotate {
                retime_nearest_key(&mut tr.rotate, old_t, new_t, |k| k.time, |k, t| k.time = t)
            } else if channel.scale {
                retime_nearest_key(&mut tr.scale, old_t, new_t, |k| k.time, |k, t| k.time = t)
            } else {
                retime_nearest_key(&mut tr.shear, old_t, new_t, |k| k.time, |k, t| k.time = t)
            }
        }
        DopeKeyTarget::IkTrack { constraint_idx } => anim
            .ik_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
            .is_some_and(|tr| retime_nearest_key(&mut tr.keys, old_t, new_t, |k| k.time, |k, t| k.time = t)),
        DopeKeyTarget::TransformTrack { constraint_idx } => anim
            .transform_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
            .is_some_and(|tr| retime_nearest_key(&mut tr.keys, old_t, new_t, |k| k.time, |k, t| k.time = t)),
        DopeKeyTarget::PathTrack { constraint_idx } => {
            let Some(tr) = anim.path_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) else {
                return false;
            };
            let mut m = false;
            m |= retime_nearest_key(&mut tr.position, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m |= retime_nearest_key(&mut tr.spacing, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m |= retime_nearest_key(&mut tr.mix, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m
        }
        DopeKeyTarget::PhysicsTrack { constraint_idx } => anim
            .physics_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
            .is_some_and(|tr| retime_nearest_key(&mut tr.keys, old_t, new_t, |k| k.time, |k, t| k.time = t)),
        DopeKeyTarget::SlotColor { slot_idx } => {
            let Some(tr) = anim.slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx) else {
                return false;
            };
            let mut m = false;
            m |= retime_nearest_key(&mut tr.color, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m |= retime_nearest_key(&mut tr.dark_color, old_t, new_t, |k| k.time, |k, t| k.time = t);
            m
        }
        DopeKeyTarget::SlotVisible { slot_idx } => anim
            .slot_tracks
            .iter_mut()
            .find(|t| t.slot_index == slot_idx)
            .is_some_and(|tr| retime_nearest_key(&mut tr.visible, old_t, new_t, |k| k.time, |k, t| k.time = t)),
        DopeKeyTarget::SlotAttachment { slot_idx } => anim
            .slot_tracks
            .iter_mut()
            .find(|t| t.slot_index == slot_idx)
            .is_some_and(|tr| retime_nearest_key(&mut tr.attachment, old_t, new_t, |k| k.time, |k, t| k.time = t)),
        DopeKeyTarget::DeformTrack { slot_idx } => {
            let mut m = false;
            for tr in anim.deform_tracks.iter_mut().filter(|t| t.slot_index == slot_idx) {
                m |= retime_nearest_key(&mut tr.keys, old_t, new_t, |k| k.time, |k, t| k.time = t);
            }
            m
        }
        DopeKeyTarget::DrawOrder => {
            retime_nearest_key(&mut anim.draw_order, old_t, new_t, |k| k.time, |k, t| k.time = t)
        }
    }
}

fn retain_outside_tol<T, F>(keys: &mut Vec<T>, target_t: f32, tol: f32, get_t: F) -> bool
where
    F: Fn(&T) -> f32,
{
    let before = keys.len();
    keys.retain(|k| (get_t(k) - target_t).abs() >= tol);
    keys.len() != before
}

// 删除目标轨道在 target_t ± tol 内的关键帧
fn delete_target_keys_near(
    anim: &mut seric_core::Animation,
    target: DopeKeyTarget,
    target_t: f32,
    tol: f32,
) -> bool {
    match target {
        DopeKeyTarget::BoneHeader { bone_idx } => {
            let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) else {
                return false;
            };
            let mut d = false;
            d |= retain_outside_tol(&mut tr.translate, target_t, tol, |k| k.time);
            d |= retain_outside_tol(&mut tr.rotate, target_t, tol, |k| k.time);
            d |= retain_outside_tol(&mut tr.scale, target_t, tol, |k| k.time);
            d |= retain_outside_tol(&mut tr.shear, target_t, tol, |k| k.time);
            d
        }
        DopeKeyTarget::BoneChannel { bone_idx, channel } => {
            let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) else {
                return false;
            };
            if channel.translate {
                retain_outside_tol(&mut tr.translate, target_t, tol, |k| k.time)
            } else if channel.rotate {
                retain_outside_tol(&mut tr.rotate, target_t, tol, |k| k.time)
            } else if channel.scale {
                retain_outside_tol(&mut tr.scale, target_t, tol, |k| k.time)
            } else {
                retain_outside_tol(&mut tr.shear, target_t, tol, |k| k.time)
            }
        }
        DopeKeyTarget::IkTrack { constraint_idx } => anim
            .ik_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
            .is_some_and(|tr| retain_outside_tol(&mut tr.keys, target_t, tol, |k| k.time)),
        DopeKeyTarget::TransformTrack { constraint_idx } => anim
            .transform_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
            .is_some_and(|tr| retain_outside_tol(&mut tr.keys, target_t, tol, |k| k.time)),
        DopeKeyTarget::PathTrack { constraint_idx } => {
            let Some(tr) = anim.path_tracks.iter_mut().find(|t| t.constraint_index == constraint_idx) else {
                return false;
            };
            let mut d = false;
            d |= retain_outside_tol(&mut tr.position, target_t, tol, |k| k.time);
            d |= retain_outside_tol(&mut tr.spacing, target_t, tol, |k| k.time);
            d |= retain_outside_tol(&mut tr.mix, target_t, tol, |k| k.time);
            d
        }
        DopeKeyTarget::PhysicsTrack { constraint_idx } => anim
            .physics_tracks
            .iter_mut()
            .find(|t| t.constraint_index == constraint_idx)
            .is_some_and(|tr| retain_outside_tol(&mut tr.keys, target_t, tol, |k| k.time)),
        DopeKeyTarget::SlotColor { slot_idx } => {
            let Some(tr) = anim.slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx) else {
                return false;
            };
            let mut d = false;
            d |= retain_outside_tol(&mut tr.color, target_t, tol, |k| k.time);
            d |= retain_outside_tol(&mut tr.dark_color, target_t, tol, |k| k.time);
            d
        }
        DopeKeyTarget::SlotVisible { slot_idx } => anim
            .slot_tracks
            .iter_mut()
            .find(|t| t.slot_index == slot_idx)
            .is_some_and(|tr| retain_outside_tol(&mut tr.visible, target_t, tol, |k| k.time)),
        DopeKeyTarget::SlotAttachment { slot_idx } => anim
            .slot_tracks
            .iter_mut()
            .find(|t| t.slot_index == slot_idx)
            .is_some_and(|tr| retain_outside_tol(&mut tr.attachment, target_t, tol, |k| k.time)),
        DopeKeyTarget::DeformTrack { slot_idx } => {
            let mut d = false;
            for tr in anim.deform_tracks.iter_mut().filter(|t| t.slot_index == slot_idx) {
                d |= retain_outside_tol(&mut tr.keys, target_t, tol, |k| k.time);
            }
            d
        }
        DopeKeyTarget::DrawOrder => retain_outside_tol(&mut anim.draw_order, target_t, tol, |k| k.time),
    }
}
