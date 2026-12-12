//动画和滑块姿态共享滚动区域，为下方的层级树留出空间。

use crate::app::SericApp;
use crate::ui::icons::{self, Icon};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Margin};
use std::collections::BTreeMap;

//折叠后在标题处显示当前片段，新建入口始终可见。
pub(super) fn show_animations(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let id = ui.make_persistent_id("outliner_animations");
    let height = ui.available_height();
    let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, height >= 220.0);
    let expanded = state.is_open();
    egui::Frame::new().inner_margin(Margin::symmetric(7, 2)).show(ui, |ui| {
        let mut toggle = false;
        let mut header = state.show_header(ui, |ui| {
            let animations = &app.document.skeleton.animations;
            let current = app.document.instance.current_animation.and_then(|i| animations.get(i));
            let caption = lang.text("动画", "Animations");
            let title = match current {
                Some(anim) if !expanded => format!("{caption}   {}", anim.name),
                _ => format!("{caption} ({})", animations.iter().filter(|a| !a.name.starts_with("Param/")).count()),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if svg_icons::svg_icon_btn(ui, SvgIcon::Plus, 13.0, pal.text_primary,
                    lang.text("新建动画片段", "New Animation")).clicked() {
                    app.add_new_animation();
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if !expanded {
                        icons::icon_inline(ui, Icon::Play, 11.0, pal.text_muted);
                    }
                    let label = egui::Label::new(egui::RichText::new(&title).size(pal.font_size))
                        .truncate().sense(egui::Sense::click());
                    toggle = ui.add(label).on_hover_text(title).clicked();
                });
            });
        });
        if toggle {
            header.toggle();
        }
        header.body_unindented(|ui| {
            let mut root = Vec::new();
            let mut folders: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
            let mut poses = Vec::new();
            for (i, anim) in app.document.skeleton.animations.iter().enumerate() {
                match anim.name.split_once('/') {
                    Some(("Param", _)) => poses.push(i),
                    Some((folder, _)) => folders.entry(folder).or_default().push(i),
                    None => root.push(i),
                }
            }
            let mut switch_to = None;
            egui::ScrollArea::vertical()
                .id_salt("outliner_main_anims")
                .min_scrolled_height(22.0)
                .max_height((height * 0.24).clamp(28.0, 126.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut draw_clips = |ui: &mut egui::Ui, items: &[usize]| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(3.0, 2.0);
                            ui.spacing_mut().button_padding = egui::vec2(5.0, 2.0);
                            let fill = theme::selection_fill(pal);
                            ui.visuals_mut().selection.bg_fill = fill;
                            for &i in items {
                                let anim = &app.document.skeleton.animations[i];
                                let name = anim.name.split_once('/').map_or(anim.name.as_str(), |(_, leaf)| leaf);
                                let active = app.document.instance.current_animation == Some(i);
                                let color = if active { theme::text_on_fill(fill) } else { pal.text_muted };
                                let text = egui::RichText::new(name).color(color).size(pal.font_size - 0.5);
                                if ui.selectable_label(active, text)
                                    .on_hover_text(format!("{}  {:.2}s", anim.name, anim.duration)).clicked() {
                                    switch_to = Some(i);
                                }
                            }
                        });
                    };
                    if !root.is_empty() {
                        draw_clips(ui, &root);
                    }
                    for (folder, items) in folders {
                        egui::CollapsingHeader::new(format!("{folder} ({})", items.len()))
                            .id_salt(("outliner_anim_folder", folder))
                            .default_open(true)
                            .show(ui, |ui| draw_clips(ui, &items));
                    }
                    if !poses.is_empty() {
                        let title = format!("{} ({})", lang.text("滑块姿态", "Slider Poses"), poses.len());
                        egui::CollapsingHeader::new(title)
                            .id_salt("outliner_param_anims")
                            .show(ui, |ui| draw_clips(ui, &poses));
                    }
                });
            if let Some(i) = switch_to {
                app.switch_animation(i);
            }
        });
    });
}
