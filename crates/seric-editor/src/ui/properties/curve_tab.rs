// 动画参数、事件帧与默认插帧缓动曲线属性页

use crate::app::SericApp;
use crate::ui::icons::{self, Icon};
use crate::ui::{shared_widgets, theme};
use eframe::egui::{self, Color32};
use seric_core::Curve;


pub(super) fn show_curve_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    if let Some(anim_idx) = app.document.instance.current_animation {
        theme::sub_panel(ui, lang.text("当前动画与过渡", "Animation & Cross-fade"), true, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(lang.text("名称", "Name")).color(theme::palette().text_muted));
                let mut anim_name = app.document.skeleton.animations[anim_idx].name.clone();
                let name_resp = ui.text_edit_singleline(&mut anim_name);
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
            ui.horizontal(|ui| {
                icons::icon_inline(ui, Icon::EventFlag, 14.0, theme::palette().accent_warm);
                ui.text_edit_singleline(&mut app.document.new_event_name);
            });
            ui.horizontal(|ui| {
                if ui.button(lang.text("插入事件帧", "Add Event")).clicked() {
                    app.add_event_at_now();
                }
                if ui.button(lang.text("删除当前事件", "Remove Event")).clicked() {
                    app.delete_event_near_now();
                }
            });
            let count = app.document.skeleton.animations[anim_idx].events.len();
            ui.label(
                egui::RichText::new(format!("{}: {count}", lang.text("当前动画事件数", "Events in clip")))
                    .size(11.5)
                    .color(theme::palette().text_muted),
            );
        });
    }

    theme::sub_panel(ui, lang.text("默认插帧缓动与曲线窗口", "Default Curve & Editor"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(app.document.active_curve == Curve::Linear, lang.text("线性", "Linear")).clicked() {
                app.document.active_curve = Curve::Linear;
            }
            if ui.selectable_label(app.document.active_curve == Curve::Step, lang.text("阶梯", "Stepped")).clicked() {
                app.document.active_curve = Curve::Step;
            }
            if ui.selectable_label(app.document.active_curve == Curve::EASE_IN_OUT, lang.text("缓入缓出", "EaseInOut")).clicked() {
                app.document.active_curve = Curve::EASE_IN_OUT;
            }
            if ui.selectable_label(app.document.active_curve == Curve::EASE_OUT, lang.text("快出慢停", "EaseOut")).clicked() {
                app.document.active_curve = Curve::EASE_OUT;
            }
            if ui.selectable_label(app.document.active_curve == Curve::OVERSHOOT, lang.text("弹性回弹", "Overshoot")).clicked() {
                app.document.active_curve = Curve::OVERSHOOT;
            }
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button(lang.text("应用到当前帧", "Apply to Key")).clicked() {
                app.apply_active_curve_to_current_key();
            }
            let curve_open = app.document.curve_editor.open_window;
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(if curve_open {
                            lang.text("关闭曲线窗口 (F)", "Close Curves (F)")
                        } else {
                            lang.text("弹出曲线编辑器 (F)", "Open Curve Editor (F)")
                        })
                        .color(Color32::WHITE),
                    )
                    .fill(if curve_open { theme::palette().accent_warm } else { theme::palette().accent_primary }),
                )
                .clicked()
            {
                app.toggle_curve_window();
            }
        });
    });
}
