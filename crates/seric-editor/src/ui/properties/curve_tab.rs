// 动画参数、事件帧与默认插帧缓动曲线属性页

use crate::app::SericApp;
use crate::ui::{shared_widgets, theme};
use eframe::egui;
use seric_core::Curve;


pub(super) fn show_curve_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    if let Some(anim_idx) = app.document.instance.current_animation {
        theme::sub_panel(ui, lang.text("当前动画与过渡", "Animation & Cross-fade"), true, |ui| {
            theme::form_row(ui, lang.text("名称", "Name"), |ui, w| {
                let mut anim_name = app.document.skeleton.animations[anim_idx].name.clone();
                let name_resp = ui.add_sized(
                    [w, theme::form_row_height()],
                    egui::TextEdit::singleline(&mut anim_name),
                );
                shared_widgets::record_text_edit_undo(&name_resp, &mut app.document.history, &app.document.skeleton);
                if name_resp.changed() {
                    app.document.skeleton.animations[anim_idx].name = anim_name;
                }
            });
            let mut dur = app.document.skeleton.animations[anim_idx].duration;
            let dur_resp = theme::axis_drag_value(ui, lang.text("时长", "Duration"), theme::palette().accent_primary, &mut dur, 0.05, " s");
            shared_widgets::record_drag_or_edit_undo(&dur_resp, &mut app.document.history, &app.document.skeleton);
            if dur_resp.changed() {
                app.document.skeleton.animations[anim_idx].duration = dur.clamp(0.1, 60.0);
            }
            let mut mix = app.document.mix_duration;
            if theme::axis_drag_value(ui, lang.text("过渡", "Cross-fade"), theme::AXIS_Y, &mut mix, 0.02, " s").changed() {
                app.document.mix_duration = mix.clamp(0.0, 2.0);
            }
        });

        theme::sub_panel(ui, lang.text("时间轴事件帧 (Events)", "Timeline Events"), true, |ui| {
            theme::form_row(ui, lang.text("事件名", "Event"), |ui, w| {
                ui.add_sized(
                    [w, theme::form_row_height()],
                    egui::TextEdit::singleline(&mut app.document.new_event_name),
                );
            });
            ui.add_space(4.0);
            let mut add_ev = false;
            let mut del_ev = false;
            theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
                0 => {
                    if theme::tidy_button(ui, lang.text("插入事件帧", "Add Event"), w).clicked() {
                        add_ev = true;
                    }
                }
                _ => {
                    if theme::tidy_button(ui, lang.text("删除当前事件", "Remove Event"), w).clicked() {
                        del_ev = true;
                    }
                }
            });
            if add_ev {
                app.add_event_at_now();
            } else if del_ev {
                app.delete_event_near_now();
            }
            let count = app.document.skeleton.animations[anim_idx].events.len();
            ui.label(
                egui::RichText::new(format!("{}: {count}", lang.text("当前动画事件数", "Events in clip")))
                    .size(11.0)
                    .color(theme::palette().text_muted),
            );
        });
    }

    theme::sub_panel(ui, lang.text("默认插帧缓动与曲线窗口", "Default Curve & Editor"), true, |ui| {
        let presets = [
            (Curve::Linear, lang.text("线性", "Linear")),
            (Curve::Step, lang.text("阶梯", "Stepped")),
            (Curve::EASE_IN_OUT, lang.text("缓入缓出", "EaseInOut")),
            (Curve::EASE_OUT, lang.text("快出慢停", "EaseOut")),
            (Curve::OVERSHOOT, lang.text("弹性回弹", "Overshoot")),
        ];
        let pal = theme::palette();
        for chunk in presets.chunks(3) {
            theme::equal_columns_row(ui, chunk.len(), 5.0, |ui, ci, w| {
                let (cv, lbl) = chunk[ci];
                let active = app.document.active_curve == cv;
                let fill = if active { pal.active_btn_fill } else { pal.bg_input };
                let fg = if active { pal.active_btn_fg } else { pal.text_primary };
                if ui
                    .add_sized(
                        [w, (22.0 * pal.button_scale).clamp(20.0, 28.0)],
                        egui::Button::new(egui::RichText::new(lbl).size(11.0).color(fg))
                            .fill(fill)
                            .corner_radius(egui::CornerRadius::same(4)),
                    )
                    .clicked()
                {
                    app.document.active_curve = cv;
                }
            });
            ui.add_space(4.0);
        }

        ui.add_space(2.0);
        let curve_open = app.document.curve_editor.open_window;
        let mut do_apply = false;
        let mut do_toggle = false;
        theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
            0 => {
                if theme::tidy_button(ui, lang.text("应用到当前帧", "Apply to Key"), w).clicked() {
                    do_apply = true;
                }
            }
            _ => {
                let fill = if curve_open { pal.accent_warm } else { pal.accent_primary };
                let lbl = if curve_open {
                    lang.text("关闭曲线 (F)", "Close Curves")
                } else {
                    lang.text("曲线编辑器 (F)", "Curve Editor")
                };
                if ui
                    .add_sized(
                        [w, (22.0 * pal.button_scale).clamp(20.0, 28.0)],
                        egui::Button::new(egui::RichText::new(lbl).size(11.0).color(theme::text_on_fill(fill)))
                            .fill(fill)
                            .corner_radius(egui::CornerRadius::same(4)),
                    )
                    .clicked()
                {
                    do_toggle = true;
                }
            }
        });
        if do_apply {
            app.apply_active_curve_to_current_key();
        } else if do_toggle {
            app.toggle_curve_window();
        }
    });
}
