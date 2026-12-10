// 音频自动口型工作台窗口（支持嘴部插槽多附件切换与下巴/滑块控制骨驱动）

use crate::app::SericApp;
use crate::app::lipsync_ops::{LipSyncBoneChannel, LipSyncTargetMode};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use seric_pipeline::{LipSyncAnalysis, LipSyncViseme, LipSyncVisemeMode};

// 绘制自动口型工作台内容（由 shell.rs 居中工具窗调用）
pub fn show_lipsync_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    // 1. 音频轨选择与导入栏
    theme::sub_panel(ui, lang.text("参考音频源 (WAV)", "Reference Audio (WAV)"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            let track_count = app.document.skeleton.audio_tracks.len();
            if track_count == 0 {
                ui.label(
                    egui::RichText::new(lang.text(
                        "当前工程尚未导入参考音频，可导入本地 WAV 或点「载入内置测试音频」立即体验",
                        "No reference audio yet. Import a WAV clip or load the built-in test voice.",
                    ))
                    .color(pal.text_muted),
                );
            } else {
                app.panels.lipsync.audio_track_idx = app.panels.lipsync.audio_track_idx.min(track_count - 1);
                let cur_ti = app.panels.lipsync.audio_track_idx;
                let cur_name = app.document.skeleton.audio_tracks[cur_ti].name.clone();
                ui.label(egui::RichText::new(lang.text("音轨", "Track")).color(pal.text_muted));
                egui::ComboBox::from_id_salt("lipsync_audio_track")
                    .selected_text(&cur_name)
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        for (i, tr) in app.document.skeleton.audio_tracks.iter().enumerate() {
                            ui.selectable_value(
                                &mut app.panels.lipsync.audio_track_idx,
                                i,
                                format!("{} (+{:.2}s)", tr.name, tr.start_time),
                            );
                        }
                    });
                let ti = app.panels.lipsync.audio_track_idx;
                let start_t = app.document.skeleton.audio_tracks[ti].start_time;
                let path = app.document.skeleton.audio_tracks[ti].path.clone();
                if let Some(wav) = app.audio.ensure_waveform(&path) {
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.2}s · {}Hz · {} {:+.2}s",
                            wav.duration_sec,
                            wav.sample_rate,
                            lang.text("起点", "Start"),
                            start_t
                        ))
                        .size(11.0)
                        .color(pal.text_muted),
                    );
                }
            }
            if ui
                .button(lang.text("+ 导入 WAV 音频", "+ Import WAV"))
                .clicked()
            {
                let before = app.document.skeleton.audio_tracks.len();
                app.import_audio_clip_dialog(ui.ctx());
                if app.document.skeleton.audio_tracks.len() > before {
                    app.panels.lipsync.audio_track_idx = app.document.skeleton.audio_tracks.len() - 1;
                }
            }
            let demo_btn = ui
                .button(
                    egui::RichText::new(lang.text("载入内置测试音频", "Load Built-in Test Audio"))
                        .color(pal.accent_warm),
                )
                .on_hover_text(lang.text(
                    "内置 2.6 秒 AIUEO 五元音示范语音（120 BPM），无需外部素材即可体验波形与自动口型",
                    "Load built-in 2.6s AIUEO test voice (120 BPM) to preview waveform & auto lip-sync",
                ));
            app.record_tutorial_menu_item_target("btn_lipsync_demo_audio", demo_btn.rect);
            if demo_btn.clicked() {
                app.load_builtin_demo_audio();
            }
        });
    });

    ui.add_space(4.0);

    // 2. 口型驱动目标配置（插槽附件切换 / 骨骼通道驱动）
    theme::sub_panel(ui, lang.text("口型驱动方式", "Lip-Sync Target"), true, |ui| {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut app.panels.lipsync.target_mode,
                LipSyncTargetMode::SlotAttachment,
                lang.text("插槽附件切换（嘴型插槽）", "Slot Attachments (Mouth Slot)"),
            );
            ui.selectable_value(
                &mut app.panels.lipsync.target_mode,
                LipSyncTargetMode::BoneChannel,
                lang.text("骨骼/控制骨驱动 (下巴/滑块骨)", "Bone / Slider Driver"),
            );
        });
        ui.separator();

        match app.panels.lipsync.target_mode {
            LipSyncTargetMode::SlotAttachment => show_slot_attachment_section(app, ui),
            LipSyncTargetMode::BoneChannel => show_bone_channel_section(app, ui),
        }
    });

    ui.add_space(4.0);

    // 3. 声学分析参数与实时波形/口型预览
    theme::sub_panel(ui, lang.text("声学识别参数与实时预览", "Analysis & Live Preview"), true, |ui| {
        let cfg = &mut app.panels.lipsync.config;
        let is_bone_mode = app.panels.lipsync.target_mode == LipSyncTargetMode::BoneChannel;
        theme::equal_columns_row(ui, 3, 10.0, |ui, ci, _| match ci {
            0 => {
                theme::form_row_with_label_w(ui, lang.text("帧率", "FPS"), 56.0, |ui, w| {
                    ui.add_sized([w, 20.0], egui::DragValue::new(&mut cfg.fps).range(8..=60).speed(1));
                });
            }
            1 => {
                theme::form_row_with_label_w(ui, lang.text("噪声门限", "Gate"), 56.0, |ui, w| {
                    ui.add_sized(
                        [w, 20.0],
                        egui::DragValue::new(&mut cfg.threshold)
                            .range(0.01..=0.55)
                            .speed(0.005)
                            .fixed_decimals(2),
                    );
                });
            }
            _ => {
                theme::form_row_with_label_w(ui, lang.text("灵敏度", "Gain"), 56.0, |ui, w| {
                    ui.add_sized(
                        [w, 20.0],
                        egui::DragValue::new(&mut cfg.sensitivity)
                            .range(0.25..=3.0)
                            .speed(0.03)
                            .fixed_decimals(2),
                    );
                });
            }
        });
        ui.add_space(3.0);
        theme::equal_columns_row(ui, 3, 10.0, |ui, ci, _| match ci {
            0 => {
                theme::form_row_with_label_w(ui, lang.text("平滑", "Smooth"), 56.0, |ui, w| {
                    ui.add_sized(
                        [w, 20.0],
                        egui::DragValue::new(&mut cfg.smoothing)
                            .range(0.0..=0.92)
                            .speed(0.02)
                            .fixed_decimals(2),
                    );
                });
            }
            1 => {
                theme::form_row_with_label_w(ui, lang.text("最短保持", "Min Hold"), 56.0, |ui, w| {
                    ui.add_sized(
                        [w, 20.0],
                        egui::DragValue::new(&mut cfg.min_hold_sec)
                            .range(0.02..=0.25)
                            .speed(0.005)
                            .fixed_decimals(2)
                            .suffix("s"),
                    );
                });
            }
            _ => {
                if is_bone_mode {
                    theme::form_row_with_label_w(ui, lang.text("曲线简化", "Simplify"), 56.0, |ui, w| {
                        ui.add_sized(
                            [w, 20.0],
                            egui::DragValue::new(&mut cfg.curve_simplify_eps)
                                .range(0.005..=0.18)
                                .speed(0.005)
                                .fixed_decimals(3),
                        );
                    });
                }
            }
        });
        ui.add_space(4.0);
        theme::equal_columns_row(ui, 2, 10.0, |ui, ci, _| match ci {
            0 => {
                ui.checkbox(
                    &mut app.panels.lipsync.replace_existing_range,
                    lang.text("覆盖音轨时间区间内既有口型帧", "Replace existing keys in clip range"),
                );
            }
            _ => {
                ui.checkbox(
                    &mut app.panels.lipsync.auto_extend_duration,
                    lang.text("音频较长时自动延长动画时长", "Auto-extend animation duration"),
                );
            }
        });

        ui.add_space(4.0);
        let analysis = app.analyze_selected_lipsync_audio();
        let track = app.document.skeleton.audio_tracks.get(app.panels.lipsync.audio_track_idx);
        let peaks = track.and_then(|t| app.audio.waveform(&t.path))
            .map(|wav| wav.peaks.as_slice()).unwrap_or_default();
        let cur_play_rel = track.map(|t| app.document.instance.time - t.start_time);
        draw_lipsync_preview_strip(
            ui,
            peaks,
            analysis.as_deref(),
            cur_play_rel,
            app.panels.lipsync.target_mode,
            app.panels.lipsync.config.viseme_mode,
        );
        if let Some(ref res) = analysis {
            let summary = match app.panels.lipsync.target_mode {
                LipSyncTargetMode::SlotAttachment => format!(
                    "{}：{} {}（{:.2}s · {} fps）",
                    lang.text("预览分段", "Preview"),
                    res.segments.len(),
                    lang.text("段口型切换", "viseme segments"),
                    res.duration_sec,
                    app.panels.lipsync.config.fps
                ),
                LipSyncTargetMode::BoneChannel => format!(
                    "{}：{} {}（{:.2}s · {} fps）",
                    lang.text("预览包络", "Preview"),
                    res.envelope_keys.len(),
                    lang.text("个骨骼关键帧", "bone keyframes"),
                    res.duration_sec,
                    app.panels.lipsync.config.fps
                ),
            };
            ui.label(egui::RichText::new(summary).size(11.0).color(pal.text_muted));
        }
    });

    ui.add_space(6.0);

    // 4. 底部操作条
    let has_audio = !app.document.skeleton.audio_tracks.is_empty();
    ui.horizontal(|ui| {
        let gen_resp = ui.add_enabled(
            has_audio,
            egui::Button::new(
                egui::RichText::new(lang.text("生成口型关键帧", "Generate Lip-Sync Keys"))
                    .color(Color32::WHITE)
                    .strong(),
            )
            .fill(Color32::from_rgb(38, 146, 132)),
        );
        app.record_tutorial_menu_item_target("btn_lipsync_generate", gen_resp.rect);
        if gen_resp.clicked() {
            app.apply_lipsync_to_animation();
        }
        let playing = app.document.playing;
        let play_resp = ui
            .add_enabled_ui(has_audio || playing, |ui| {
                if playing {
                    svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::Pause,
                        Color32::WHITE,
                        lang.text("停止试听", "Stop Preview"),
                        true,
                        Color32::from_rgb(192, 68, 68),
                        lang.text("停止当前口型与音频试听", "Stop lip-sync audio preview"),
                    )
                } else {
                    svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::Play,
                        pal.accent_primary,
                        lang.text("试听播放", "Preview Play"),
                        false,
                        pal.accent_primary,
                        lang.text("同步播放参考音频与口型动画", "Play audio and lip-sync preview"),
                    )
                }
            })
            .inner;
        app.record_tutorial_menu_item_target("btn_lipsync_play", play_resp.rect);
        if play_resp.clicked() {
            app.toggle_preview_play_lipsync();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(lang.text("关闭", "Close")).clicked() {
                app.panels.show_lipsync_window = false;
                if app.document.playing {
                    app.document.playing = false;
                    app.stop_audio_playback();
                }
            }
        });
    });
}

// 嘴型插槽多附件映射配置区
fn show_slot_attachment_section(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let slot_count = app.document.skeleton.slots.len();
    if slot_count == 0 {
        ui.label(
            egui::RichText::new(lang.text("当前骨架还没有图像插槽", "No slots in current skeleton"))
                .color(pal.text_muted),
        );
        return;
    }
    app.panels.lipsync.slot_idx = app.panels.lipsync.slot_idx.min(slot_count - 1);
    let slot_idx = app.panels.lipsync.slot_idx;
    let cur_slot_name = app.document.skeleton.slots[slot_idx].name.clone();

    let mut slot_changed = false;
    let mut mode_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(lang.text("嘴部插槽", "Mouth Slot")).color(pal.text_muted));
        egui::ComboBox::from_id_salt("lipsync_slot_pick")
            .selected_text(&cur_slot_name)
            .width(150.0)
            .show_ui(ui, |ui| {
                for (i, s) in app.document.skeleton.slots.iter().enumerate() {
                    let extra_n = s.extra_attachments.len();
                    let lbl = if extra_n > 0 {
                        format!("{} (+{}备选)", s.name, extra_n)
                    } else {
                        s.name.clone()
                    };
                    if ui.selectable_value(&mut app.panels.lipsync.slot_idx, i, lbl).changed() {
                        slot_changed = true;
                    }
                }
            });

        ui.label(egui::RichText::new(lang.text("口型组", "Preset")).color(pal.text_muted));
        if ui
            .selectable_value(
                &mut app.panels.lipsync.config.viseme_mode,
                LipSyncVisemeMode::Vowel6,
                lang.text("AIUEO 6口型", "AIUEO (6)"),
            )
            .changed()
        {
            mode_changed = true;
        }
        if ui
            .selectable_value(
                &mut app.panels.lipsync.config.viseme_mode,
                LipSyncVisemeMode::Openness4,
                lang.text("4级开合", "4-Level Open"),
            )
            .changed()
        {
            mode_changed = true;
        }
        if ui.small_button(lang.text("自动匹配", "Auto Match")).clicked() {
            app.auto_match_lipsync_slot_attachments();
        }
    });
    if slot_changed || mode_changed {
        app.auto_match_lipsync_slot_attachments();
    }

    // 备选附件快捷挂接：支持把工程已有嘴型贴图直接挂到当前插槽的 extra_attachments
    let tex_options: Vec<(u32, String)> = app
        .document
        .skeleton
        .textures
        .iter()
        .map(|t| (t.id, format!("{} ({}×{})", t.name, t.width, t.height)))
        .collect();
    if !tex_options.is_empty() {
        let mut add_tex: Option<u32> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(lang.text("备选附件", "Slot Pool"))
                    .size(11.0)
                    .color(pal.text_muted),
            );
            let cur_pool = app.slot_attachment_names(app.panels.lipsync.slot_idx);
            ui.label(
                egui::RichText::new(format!("{} {}", cur_pool.len(), lang.text("张可用", "available")))
                    .size(11.0)
                    .color(pal.accent_primary),
            );
            ui.menu_button(lang.text("+ 添加贴图到本插槽", "+ Add Texture to Slot"), |ui| {
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for (tid, tlabel) in &tex_options {
                        if ui.button(tlabel).clicked() {
                            add_tex = Some(*tid);
                            ui.close_menu();
                        }
                    }
                });
            });
        });
        if let Some(tid) = add_tex {
            app.add_texture_as_slot_extra_attachment(app.panels.lipsync.slot_idx, tid);
        }
    }

    let candidates = app.slot_attachment_names(app.panels.lipsync.slot_idx);
    let viseme_mode = app.panels.lipsync.config.viseme_mode;
    let active_visemes: &[LipSyncViseme] = match viseme_mode {
        LipSyncVisemeMode::Vowel6 => &LipSyncViseme::ALL,
        LipSyncVisemeMode::Openness4 => &LipSyncViseme::OPENNESS_4,
    };

    ui.add_space(2.0);
    egui::Grid::new("lipsync_viseme_map_grid")
        .num_columns(4)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for pair in active_visemes.chunks(2) {
                for &v in pair {
                    let [r, g, b] = v.color_rgb();
                    ui.horizontal(|ui| {
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(9.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dot_rect.center(), 4.2, Color32::from_rgb(r, g, b));
                        ui.label(egui::RichText::new(v.display_name(viseme_mode)).size(11.0));
                    });
                    let cur = app.panels.lipsync.viseme_attachments[v.index()].clone();
                    egui::ComboBox::from_id_salt(("lipsync_viseme", v.index()))
                        .selected_text(cur.as_deref().unwrap_or(lang.text("（自动回退）", "(Auto Fallback)")))
                        .width(138.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(cur.is_none(), lang.text("（自动回退）", "(Auto Fallback)"))
                                .clicked()
                            {
                                app.panels.lipsync.viseme_attachments[v.index()] = None;
                            }
                            for cname in &candidates {
                                if ui
                                    .selectable_label(cur.as_deref() == Some(cname.as_str()), cname)
                                    .clicked()
                                {
                                    app.panels.lipsync.viseme_attachments[v.index()] = Some(cname.clone());
                                }
                            }
                        });
                }
                ui.end_row();
            }
        });
}

// Spine 下巴骨 / 滑块控制骨通道配置区
fn show_bone_channel_section(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let bone_count = app.document.skeleton.bones.len();
    if bone_count == 0 {
        return;
    }
    app.panels.lipsync.bone_idx = app.panels.lipsync.bone_idx.min(bone_count - 1);
    let cur_bone_name = app.document.skeleton.bones[app.panels.lipsync.bone_idx].name.clone();

    let mut bone_changed = false;
    let mut chan_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(lang.text("驱动骨骼", "Target Bone")).color(pal.text_muted));
        egui::ComboBox::from_id_salt("lipsync_bone_pick")
            .selected_text(&cur_bone_name)
            .width(155.0)
            .show_ui(ui, |ui| {
                for (i, b) in app.document.skeleton.bones.iter().enumerate() {
                    if ui.selectable_value(&mut app.panels.lipsync.bone_idx, i, &b.name).changed() {
                        bone_changed = true;
                    }
                }
            });

        ui.label(egui::RichText::new(lang.text("通道", "Channel")).color(pal.text_muted));
        let cur_ch = app.panels.lipsync.bone_channel;
        let (cz, ce) = cur_ch.label_pair();
        egui::ComboBox::from_id_salt("lipsync_bone_channel")
            .selected_text(lang.text(cz, ce))
            .width(120.0)
            .show_ui(ui, |ui| {
                for ch in LipSyncBoneChannel::ALL {
                    let (zh, en) = ch.label_pair();
                    if ui
                        .selectable_value(&mut app.panels.lipsync.bone_channel, ch, lang.text(zh, en))
                        .changed()
                    {
                        chan_changed = true;
                    }
                }
            });
    });

    if bone_changed {
        let bi = app.panels.lipsync.bone_idx;
        app.sync_lipsync_bone_defaults(bi);
    } else if chan_changed {
        let (closed, open) = app.panels.lipsync.bone_channel.default_range();
        app.panels.lipsync.bone_closed_value = closed;
        app.panels.lipsync.bone_open_value = open;
    }

    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(lang.text("闭口值", "Closed")).color(pal.text_muted));
        ui.add(
            egui::DragValue::new(&mut app.panels.lipsync.bone_closed_value)
                .speed(0.2)
                .fixed_decimals(2),
        );
        ui.label(egui::RichText::new(lang.text("最大张口值", "Max Open")).color(pal.text_muted));
        ui.add(
            egui::DragValue::new(&mut app.panels.lipsync.bone_open_value)
                .speed(0.2)
                .fixed_decimals(2),
        );
        if ui.small_button(lang.text("默认范围", "Reset")).clicked() {
            let bi = app.panels.lipsync.bone_idx;
            app.sync_lipsync_bone_defaults(bi);
        }
    });
}

// 绘制实时波形、骨骼开合包络曲线、彩色口型分段条与同步播放头
fn draw_lipsync_preview_strip(
    ui: &mut egui::Ui,
    peaks: &[f32],
    analysis: Option<&LipSyncAnalysis>,
    playhead_rel_time: Option<f32>,
    target_mode: LipSyncTargetMode,
    viseme_mode: LipSyncVisemeMode,
) {
    let pal = theme::palette();
    let desired = Vec2::new(ui.available_width().max(260.0), 82.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(4), pal.bg_timeline);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, pal.border_dark), egui::StrokeKind::Inside);

    let wave_rect = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + 48.0));
    let seg_rect = Rect::from_min_max(Pos2::new(rect.min.x, wave_rect.max.y), rect.max);

    // 1. 音频波形柱
    if !peaks.is_empty() {
        let mid_y = wave_rect.center().y;
        let max_half = wave_rect.height() * 0.44;
        let w = wave_rect.width();
        let n = peaks.len();
        let step = (w / n as f32).max(1.0);
        let col = Color32::from_rgba_unmultiplied(110, 198, 172, 130);
        for (i, &pk) in peaks.iter().enumerate() {
            let x = wave_rect.left() + (i as f32 + 0.5) * w / n as f32;
            let h = (pk.clamp(0.0, 1.0) * max_half).max(1.0);
            painter.line_segment(
                [Pos2::new(x, mid_y - h), Pos2::new(x, mid_y + h)],
                Stroke::new(step.min(2.2), col),
            );
        }
    }

    let Some(res) = analysis else {
        return;
    };
    let dur = res.duration_sec.max(1e-4);

    // 2. 实时张口包络曲线（骨骼模式高亮关键帧点）
    if res.envelope_keys.len() >= 2 {
        let curve_col = if target_mode == LipSyncTargetMode::BoneChannel {
            Color32::from_rgb(255, 196, 86)
        } else {
            Color32::from_rgba_unmultiplied(255, 214, 108, 165)
        };
        let pts: Vec<Pos2> = res
            .envelope_keys
            .iter()
            .map(|&(t, v)| {
                let x = wave_rect.left() + (t / dur).clamp(0.0, 1.0) * wave_rect.width();
                let y = wave_rect.bottom() - 3.0 - v.clamp(0.0, 1.0) * (wave_rect.height() - 8.0);
                Pos2::new(x, y)
            })
            .collect();
        for seg in pts.windows(2) {
            painter.line_segment([seg[0], seg[1]], Stroke::new(1.6_f32, curve_col));
        }
        if target_mode == LipSyncTargetMode::BoneChannel {
            for &p in &pts {
                painter.circle_filled(p, 2.3, Color32::from_rgb(255, 224, 132));
            }
        }
    }

    // 3. 底部彩色口型分段条
    painter.line_segment(
        [Pos2::new(rect.left(), seg_rect.top()), Pos2::new(rect.right(), seg_rect.top())],
        Stroke::new(1.0_f32, pal.border_dark),
    );
    for seg in &res.segments {
        let x0 = seg_rect.left() + (seg.start_time / dur).clamp(0.0, 1.0) * seg_rect.width();
        let x1 = seg_rect.left() + (seg.end_time / dur).clamp(0.0, 1.0) * seg_rect.width();
        if x1 - x0 < 0.8 {
            continue;
        }
        let r = Rect::from_min_max(Pos2::new(x0, seg_rect.top() + 3.0), Pos2::new(x1, seg_rect.bottom() - 3.0));
        let [cr, cg, cb] = seg.viseme.color_rgb();
        let alpha = if seg.viseme == LipSyncViseme::Rest { 110 } else { 205 };
        painter.rect_filled(r, CornerRadius::same(2), Color32::from_rgba_unmultiplied(cr, cg, cb, alpha));
        if r.width() >= 14.0 {
            let lbl = seg.viseme.short_label(viseme_mode);
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                lbl,
                egui::FontId::proportional(10.5),
                Color32::WHITE,
            );
        }
    }

    // 4. 当前播放头同步红金标线（试听回放时实时扫过波形与口型块）
    if let Some(rel_t) = playhead_rel_time
        && rel_t >= 0.0
        && rel_t <= dur
    {
        let px = rect.left() + (rel_t / dur) * rect.width();
        painter.line_segment(
            [Pos2::new(px, rect.top() + 1.0), Pos2::new(px, rect.bottom() - 1.0)],
            Stroke::new(1.6_f32, Color32::from_rgb(255, 112, 92)),
        );
    }
}
