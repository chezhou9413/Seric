// 批量查找与替换命名 + 皮肤批量复制与前缀换皮窗口（含实时匹配预览与撤销保护）

use crate::app::SericApp;
use crate::ui::theme;
use eframe::egui::{self, CornerRadius, Margin, Stroke};
use seric_core::{Attachment, Constraint, Skin};

// 查找替换与皮肤换皮面板临时表单状态
#[derive(Clone)]
struct FindReplaceForm {
    find: String,
    replace: String,
    scope_bones: bool,
    scope_slots: bool,
    scope_attachments: bool,
    scope_anims: bool,
    scope_skins: bool,
    scope_constraints: bool,
    // 皮肤批量复制换皮参数
    src_skin_idx: usize,
    new_skin_name: String,
    skin_old_prefix: String,
    skin_new_prefix: String,
}

impl Default for FindReplaceForm {
    fn default() -> Self {
        Self {
            find: String::new(),
            replace: String::new(),
            scope_bones: true,
            scope_slots: true,
            scope_attachments: true,
            scope_anims: true,
            scope_skins: true,
            scope_constraints: true,
            src_skin_idx: 0,
            new_skin_name: "skin_copy".to_string(),
            skin_old_prefix: String::new(),
            skin_new_prefix: String::new(),
        }
    }
}

// 渲染「批量查找替换与皮肤批量换皮」浮窗内容
pub fn show_find_replace_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let id = egui::Id::new("seric_find_replace_form");
    let mut form: FindReplaceForm = ui.ctx().data(|d| d.get_temp(id).unwrap_or_default());

    theme::sub_panel(ui, lang.text("批量查找与替换命名 (Find & Replace)", "Batch Find & Replace Names"), true, |ui| {
        theme::equal_columns_row(ui, 2, 10.0, |ui, ci, _| match ci {
            0 => {
                theme::form_row_with_label_w(ui, lang.text("查找", "Find"), 52.0, |ui, w| {
                    ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut form.find).hint_text("arm_L / skin_a/"));
                });
            }
            _ => {
                theme::form_row_with_label_w(ui, lang.text("替换为", "Replace"), 52.0, |ui, w| {
                    ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut form.replace).hint_text("arm_R / skin_b/"));
                });
            }
        });
        ui.add_space(4.0);
        theme::equal_columns_row(ui, 6, 6.0, |ui, ci, _| match ci {
            0 => { ui.checkbox(&mut form.scope_bones, lang.text("骨骼", "Bones")); }
            1 => { ui.checkbox(&mut form.scope_slots, lang.text("插槽", "Slots")); }
            2 => { ui.checkbox(&mut form.scope_attachments, lang.text("附件", "Attach")); }
            3 => { ui.checkbox(&mut form.scope_anims, lang.text("动画", "Anims")); }
            4 => { ui.checkbox(&mut form.scope_skins, lang.text("皮肤", "Skins")); }
            _ => { ui.checkbox(&mut form.scope_constraints, lang.text("约束", "Rig")); }
        });

        let preview = collect_matches(app, &form);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    lang.text("匹配项", "Matches"),
                    preview.len()
                ))
                .size(11.5)
                .color(if preview.is_empty() { pal.text_muted } else { pal.accent_warm }),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !form.find.is_empty() && !preview.is_empty(),
                        egui::Button::new(lang.text("执行全部替换", "Replace All")),
                    )
                    .clicked()
                {
                    let n = apply_find_replace(app, &form);
                    app.status_message = format!("已批量替换 {n} 处名称");
                }
            });
        });

        if !preview.is_empty() {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("find_replace_preview")
                        .max_height(110.0)
                        .show(ui, |ui| {
                            for (kind, old_n, new_n) in preview.iter().take(40) {
                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        egui::Vec2::new(50.0, 18.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.label(egui::RichText::new(*kind).size(10.5).color(pal.accent_primary));
                                        },
                                    );
                                    ui.label(egui::RichText::new(old_n).size(11.0).color(pal.text_muted));
                                    ui.label("→");
                                    ui.label(egui::RichText::new(new_n).size(11.0).strong().color(pal.text_primary));
                                });
                            }
                        });
                });
        }
    });

    ui.add_space(8.0);
    theme::sub_panel(ui, lang.text("皮肤批量复制与占位符前缀替换", "Duplicate Skin & Remap Placeholders"), true, |ui| {
        if app.document.skeleton.skins.is_empty() {
            ui.label(
                egui::RichText::new(lang.text("当前工程尚无皮肤，可先在「约束与换装」面板新建皮肤。", "No skins yet. Create one in the Rig & Skins tab first."))
                    .size(11.5)
                    .color(pal.text_muted),
            );
        } else {
            form.src_skin_idx = form.src_skin_idx.min(app.document.skeleton.skins.len() - 1);
            let skin_names: Vec<String> = app.document.skeleton.skins.iter().map(|s| s.name.clone()).collect();
            theme::equal_columns_row(ui, 2, 10.0, |ui, ci, _| match ci {
                0 => {
                    theme::form_row_with_label_w(ui, lang.text("源皮肤", "Source"), 68.0, |ui, w| {
                        egui::ComboBox::from_id_salt("dup_skin_source")
                            .width(w)
                            .selected_text(&skin_names[form.src_skin_idx])
                            .show_ui(ui, |ui| {
                                for (i, n) in skin_names.iter().enumerate() {
                                    ui.selectable_value(&mut form.src_skin_idx, i, n);
                                }
                            });
                    });
                }
                _ => {
                    theme::form_row_with_label_w(ui, lang.text("新皮肤名", "New Name"), 68.0, |ui, w| {
                        ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut form.new_skin_name));
                    });
                }
            });
            ui.add_space(4.0);
            theme::equal_columns_row(ui, 2, 10.0, |ui, ci, _| match ci {
                0 => {
                    theme::form_row_with_label_w(ui, lang.text("原附件前缀", "Old Prefix"), 68.0, |ui, w| {
                        ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut form.skin_old_prefix).hint_text("skin_a/"));
                    });
                }
                _ => {
                    theme::form_row_with_label_w(ui, lang.text("新附件前缀", "New Prefix"), 68.0, |ui, w| {
                        ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut form.skin_new_prefix).hint_text("skin_b/"));
                    });
                }
            });
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::tidy_button(ui, lang.text("复制并重映射皮肤", "Duplicate & Remap"), 148.0).clicked() {
                    let count = duplicate_and_remap_skin(app, &form);
                    app.status_message = format!("已复制新皮肤「{}」，重映射 {count} 个占位附件", form.new_skin_name);
                }
            });
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(id, form));
}

fn collect_matches(app: &SericApp, f: &FindReplaceForm) -> Vec<(&'static str, String, String)> {
    if f.find.is_empty() {
        return Vec::new();
    }
    let skel = &app.document.skeleton;
    let mut out = Vec::new();
    let mut push = |tag: &'static str, name: &str| {
        if name.contains(&f.find) {
            out.push((tag, name.to_string(), name.replace(&f.find, &f.replace)));
        }
    };
    if f.scope_bones {
        for b in &skel.bones { push("[骨]", &b.name); }
    }
    if f.scope_slots {
        for s in &skel.slots { push("[槽]", &s.name); }
    }
    if f.scope_attachments {
        for s in &skel.slots {
            if let Some(a) = &s.attachment { push("[附]", a.name()); }
            for a in &s.extra_attachments { push("[附]", a.name()); }
        }
    }
    if f.scope_anims {
        for a in &skel.animations { push("[动]", &a.name); }
    }
    if f.scope_skins {
        for s in &skel.skins { push("[皮]", &s.name); }
    }
    if f.scope_constraints {
        for c in &skel.constraints { push("[约]", constraint_name(c)); }
    }
    out
}

fn apply_find_replace(app: &mut SericApp, f: &FindReplaceForm) -> usize {
    app.push_history_snapshot();
    let skel = &mut app.document.skeleton;
    let mut count = 0usize;
    let mut rep = |s: &mut String| {
        if s.contains(&f.find) {
            *s = s.replace(&f.find, &f.replace);
            count += 1;
        }
    };
    if f.scope_bones {
        for b in &mut skel.bones { rep(&mut b.name); }
    }
    if f.scope_slots {
        for s in &mut skel.slots { rep(&mut s.name); }
    }
    if f.scope_attachments {
        for s in &mut skel.slots {
            if let Some(a) = &mut s.attachment { rep(attachment_name_mut(a)); }
            for a in &mut s.extra_attachments { rep(attachment_name_mut(a)); }
        }
        for skin in &mut skel.skins {
            for e in &mut skin.entries { rep(attachment_name_mut(&mut e.attachment)); }
        }
        for anim in &mut skel.animations {
            for st in &mut anim.slot_tracks {
                for k in &mut st.attachment {
                    if let Some(n) = &mut k.name { rep(n); }
                }
            }
            for dt in &mut anim.deform_tracks {
                if let Some(n) = &mut dt.attachment_name { rep(n); }
            }
        }
    }
    if f.scope_anims {
        for a in &mut skel.animations { rep(&mut a.name); }
    }
    if f.scope_skins {
        for s in &mut skel.skins { rep(&mut s.name); }
    }
    if f.scope_constraints {
        for c in &mut skel.constraints { rep(constraint_name_mut(c)); }
    }
    app.refresh_pose();
    count
}

fn duplicate_and_remap_skin(app: &mut SericApp, f: &FindReplaceForm) -> usize {
    let Some(src) = app.document.skeleton.skins.get(f.src_skin_idx).cloned() else {
        return 0;
    };
    app.push_history_snapshot();
    let mut cloned: Skin = src;
    cloned.name = if f.new_skin_name.trim().is_empty() {
        format!("{}_copy", cloned.name)
    } else {
        f.new_skin_name.trim().to_string()
    };
    let mut remapped = 0usize;
    if !f.skin_old_prefix.is_empty() {
        for entry in &mut cloned.entries {
            let name = attachment_name_mut(&mut entry.attachment);
            if name.contains(&f.skin_old_prefix) {
                *name = name.replace(&f.skin_old_prefix, &f.skin_new_prefix);
                remapped += 1;
            }
        }
    }
    let new_idx = app.document.skeleton.skins.len();
    app.document.skeleton.skins.push(cloned);
    app.document.instance.set_skin(&app.document.skeleton, Some(new_idx));
    app.refresh_pose();
    remapped
}

fn attachment_name_mut(att: &mut Attachment) -> &mut String {
    match att {
        Attachment::Region(r) => &mut r.name,
        Attachment::Mesh(m) => &mut m.name,
        Attachment::Clipping(c) => &mut c.name,
        Attachment::Path(p) => &mut p.name,
        Attachment::BoundingBox(b) => &mut b.name,
        Attachment::Point(pt) => &mut pt.name,
        Attachment::Particle(ptl) => &mut ptl.name,
        Attachment::Trail(tr) => &mut tr.name,
    }
}

fn constraint_name(c: &Constraint) -> &str {
    match c {
        Constraint::Ik(v) => &v.name,
        Constraint::Transform(v) => &v.name,
        Constraint::Path(v) => &v.name,
        Constraint::Physics(v) => &v.name,
        Constraint::Slider(v) => &v.name,
    }
}

fn constraint_name_mut(c: &mut Constraint) -> &mut String {
    match c {
        Constraint::Ik(v) => &mut v.name,
        Constraint::Transform(v) => &mut v.name,
        Constraint::Path(v) => &mut v.name,
        Constraint::Physics(v) => &mut v.name,
        Constraint::Slider(v) => &mut v.name,
    }
}
