// 编辑器内多轨道动作混合预览窗口：支持同时叠加 6 条动画轨道并实时调试混合时长、权重与倍速

use crate::app::{EditorMode, SericApp};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use seric_core::playback::TrackOptions;

const MAX_PREVIEW_TRACKS: usize = 6;

// 多轨道混合预览面板的单轨控制配置（存于 egui 临时状态，不污染工程文件）
#[derive(Clone)]
struct PreviewTrackSlot {
    anim_idx: Option<usize>,
    looping: bool,
    alpha: f32,
    speed: f32,
    mix_duration: f32,
}

impl Default for PreviewTrackSlot {
    fn default() -> Self {
        Self {
            anim_idx: None,
            looping: true,
            alpha: 1.0,
            speed: 1.0,
            mix_duration: 0.22,
        }
    }
}

// 渲染多轨道混合预览面板主体，直接驱动当前骨架实例的 Track 0..5 并实时显示在主视口
pub fn show_preview_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    let state_id = egui::Id::new("seric_multitrack_preview_slots");
    let mut slots: Vec<PreviewTrackSlot> = ui.ctx().data(|d| {
        d.get_temp::<Vec<PreviewTrackSlot>>(state_id).unwrap_or_else(|| {
            let mut v = vec![PreviewTrackSlot::default(); MAX_PREVIEW_TRACKS];
            v[0].anim_idx = app.document.instance.current_animation;
            v[0].mix_duration = app.document.mix_duration;
            v
        })
    });
    if slots.len() < MAX_PREVIEW_TRACKS {
        slots.resize_with(MAX_PREVIEW_TRACKS, PreviewTrackSlot::default);
    }

    // 同步当前实际正在播放的轨道状态到 UI
    for (ti, slot) in slots.iter_mut().enumerate() {
        if let Some(entry) = app.document.instance.tracks.get(&ti) {
            slot.anim_idx = Some(entry.anim_index);
            slot.looping = entry.looping;
            slot.alpha = entry.alpha;
            slot.speed = entry.speed;
        }
    }

    let anim_names: Vec<String> = app
        .document
        .skeleton
        .animations
        .iter()
        .map(|a| format!("{} ({:.2}s)", a.name, a.duration))
        .collect();

    // 顶部控制栏：播放/暂停、全局倍速、清空副轨
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let play_resp = if app.document.playing {
            svg_icons::svg_chip_btn(
                ui,
                SvgIcon::Pause,
                Color32::WHITE,
                lang.text("暂停预览", "Pause"),
                true,
                pal.accent_warm,
                lang.text("暂停多轨道混合预览", "Pause multi-track preview"),
            )
        } else {
            svg_icons::svg_chip_btn(
                ui,
                SvgIcon::Play,
                pal.accent_primary,
                lang.text("播放混合预览", "Play Mix"),
                false,
                pal.accent_primary,
                lang.text("开始播放多轨道动画混合预览", "Start multi-track mix preview"),
            )
        };
        if play_resp.clicked() {
            if app.view.mode != EditorMode::Animate {
                app.switch_editor_mode(EditorMode::Animate);
            }
            app.document.playing = !app.document.playing;
        }

        ui.label(egui::RichText::new(lang.text("全局倍速", "Speed")).size(11.0).color(pal.text_muted));
        ui.add_sized(
            [62.0, 20.0],
            egui::DragValue::new(&mut app.document.dopesheet.playback_speed)
                .range(0.1..=3.0)
                .speed(0.05)
                .suffix("x"),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if svg_icons::svg_chip_btn(
                ui,
                SvgIcon::StateMachine,
                Color32::from_rgb(76, 218, 152),
                lang.text("状态机试玩", "State Machine"),
                app.panels.show_state_machine_window,
                pal.accent_primary,
                lang.text("打开可视化动画状态机与键盘试玩台", "Open Visual State Machine & Playtest Studio"),
            )
            .clicked()
            {
                app.panels.show_state_machine_window = true;
            }
            if theme::tidy_button(
                ui,
                lang.text("清空全部副轨 (1~5)", "Clear Tracks (1~5)"),
                132.0,
            )
            .clicked()
            {
                for ti in 1..MAX_PREVIEW_TRACKS {
                    app.document.instance.set_track(&app.document.skeleton, ti, None, true, 1.0, 0.0);
                    slots[ti].anim_idx = None;
                }
                app.refresh_pose();
                app.status_message = "已清空全部多轨道叠加副轨".to_string();
            }
        });
    });

    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(lang.text(
            "高编号轨道会按权重叠加在低编号轨道之上（如 Track 0 跑步 + Track 1 瞄准 + Track 2 眨眼），切换动作时按混合时长自动平滑过渡。",
            "Higher tracks blend over lower tracks (e.g. Track 0 Run + Track 1 Aim + Track 2 Blink) with smooth cross-fade mix.",
        ))
        .size(11.0)
        .color(pal.text_muted),
    );
    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("multitrack_preview_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (ti, slot) in slots.iter_mut().enumerate() {
                let entry_info = app.document.instance.tracks.get(&ti).map(|e| {
                    let dur = app
                        .document
                        .skeleton
                        .animations
                        .get(e.anim_index)
                        .map(|a| a.duration.max(0.01))
                        .unwrap_or(1.0);
                    (e.time, dur, e.mix_duration, e.mix_time)
                });
                let is_active = entry_info.is_some();

                egui::Frame::new()
                    .fill(if is_active { pal.bg_subpanel } else { pal.bg_panel })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_active { pal.accent_primary } else { pal.border_subtle },
                    ))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let row_w = ui.available_width();
                        let combo_w = (row_w - 54.0 - 114.0 - 20.0).max(120.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let tag_col = if ti == 0 { pal.accent_warm } else if is_active { pal.accent_primary } else { pal.text_muted };
                            ui.allocate_ui_with_layout(
                                Vec2::new(54.0, theme::form_row_height()),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Track {ti}"))
                                            .strong()
                                            .size(12.0)
                                            .color(tag_col),
                                    );
                                },
                            );

                            let cur_label = slot
                                .anim_idx
                                .and_then(|i| anim_names.get(i))
                                .cloned()
                                .unwrap_or_else(|| lang.text("— 空轨道 —", "— Empty —").to_string());
                            let mut picked = slot.anim_idx;
                            egui::ComboBox::from_id_salt(("preview_track_anim", ti))
                                .width(combo_w)
                                .selected_text(cur_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut picked, None, lang.text("— 空轨道 —", "— Empty —"));
                                    for (ai, name) in anim_names.iter().enumerate() {
                                        ui.selectable_value(&mut picked, Some(ai), name);
                                    }
                                });
                            if picked != slot.anim_idx {
                                slot.anim_idx = picked;
                                apply_preview_track(app, ti, slot);
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                if ti > 0
                                    && ui
                                        .add_enabled(
                                            is_active,
                                            egui::Button::new(egui::RichText::new(lang.text("清空", "Clear")).size(11.0))
                                                .min_size(Vec2::new(48.0, 22.0))
                                                .corner_radius(CornerRadius::same(4)),
                                        )
                                        .clicked()
                                {
                                    slot.anim_idx = None;
                                    app.document.instance.set_track(&app.document.skeleton, ti, None, true, 1.0, 0.0);
                                    app.refresh_pose();
                                } else if ti == 0 {
                                    ui.allocate_exact_size(Vec2::new(48.0, 22.0), egui::Sense::hover());
                                }
                                if ui
                                    .add_enabled(
                                        slot.anim_idx.is_some(),
                                        egui::Button::new(egui::RichText::new(lang.text("触发", "Play")).size(11.0))
                                            .min_size(Vec2::new(48.0, 22.0))
                                            .corner_radius(CornerRadius::same(4)),
                                    )
                                    .clicked()
                                {
                                    apply_preview_track(app, ti, slot);
                                }
                            });
                        });

                        ui.add_space(4.0);
                        let mut changed_opts = false;
                        theme::equal_columns_row(ui, 4, 8.0, |ui, ci, _| match ci {
                            0 => {
                                changed_opts |= ui
                                    .checkbox(&mut slot.looping, lang.text("循环", "Loop"))
                                    .changed();
                            }
                            1 => {
                                theme::form_row_with_label_w(ui, lang.text("权重", "Alpha"), 34.0, |ui, w| {
                                    changed_opts |= ui
                                        .add_sized([w, 20.0], egui::DragValue::new(&mut slot.alpha).range(0.0..=1.0).speed(0.02).max_decimals(2))
                                        .changed();
                                });
                            }
                            2 => {
                                theme::form_row_with_label_w(ui, lang.text("倍速", "Speed"), 34.0, |ui, w| {
                                    changed_opts |= ui
                                        .add_sized([w, 20.0], egui::DragValue::new(&mut slot.speed).range(0.0..=4.0).speed(0.05).suffix("x"))
                                        .changed();
                                });
                            }
                            _ => {
                                theme::form_row_with_label_w(ui, lang.text("过渡", "Mix"), 34.0, |ui, w| {
                                    ui.add_sized([w, 20.0], egui::DragValue::new(&mut slot.mix_duration).range(0.0..=1.5).speed(0.02).suffix("s"));
                                });
                            }
                        });
                        if changed_opts && is_active {
                            let _ = app.document.instance.configure_track(
                                &app.document.skeleton,
                                ti,
                                TrackOptions {
                                    speed: Some(slot.speed),
                                    alpha: Some(slot.alpha),
                                    looping: Some(slot.looping),
                                    ..Default::default()
                                },
                            );
                        }

                        if let Some((cur_t, dur, mix_d, mix_t)) = entry_info {
                            ui.add_space(3.0);
                            let frac = (cur_t / dur).clamp(0.0, 1.0);
                            let (bar_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), egui::Sense::hover());
                            ui.painter().rect_filled(bar_r, 2.5, pal.bg_input);
                            let fill_w = bar_r.width() * frac;
                            let fill_r = egui::Rect::from_min_size(bar_r.min, Vec2::new(fill_w, bar_r.height()));
                            let bar_col = if mix_d > 0.0 && mix_t < mix_d {
                                pal.accent_warm
                            } else {
                                Color32::from_rgb(86, 168, 240)
                            };
                            ui.painter().rect_filled(fill_r, 2.5, bar_col);
                        }
                    });
                ui.add_space(5.0);
            }
        });

    ui.ctx().data_mut(|d| d.insert_temp(state_id, slots));
}

fn apply_preview_track(app: &mut SericApp, track_idx: usize, slot: &PreviewTrackSlot) {
    if app.view.mode != EditorMode::Animate {
        app.switch_editor_mode(EditorMode::Animate);
    }
    app.document.instance.set_track(
        &app.document.skeleton,
        track_idx,
        slot.anim_idx,
        slot.looping,
        slot.alpha,
        slot.mix_duration,
    );
    if slot.anim_idx.is_some() {
        let _ = app.document.instance.configure_track(
            &app.document.skeleton,
            track_idx,
            TrackOptions {
                speed: Some(slot.speed),
                alpha: Some(slot.alpha),
                looping: Some(slot.looping),
                ..Default::default()
            },
        );
        app.document.playing = true;
    }
    app.refresh_pose();
}
