// 偏好设置中的完全可自定义快捷键面板：一键按键录制、修饰键微调、冲突检测与方案导入导出

use crate::app::SericApp;
use crate::config::keymap::{
    CaptureResult, KeymapConfig, KeymapPreset, ShortcutAction, ShortcutCategory,
};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};

// 渲染快捷键设置完整面板，返回是否发生配置修改
pub fn show_keymap_prefs(app: &mut SericApp, ui: &mut egui::Ui) -> bool {
    let lang = app.config.language;
    let mut dirty = false;

    // 先处理正在进行中的按键录制，避免点击按钮当帧误捕获
    if let Some(target_action) = app.capturing_shortcut {
        ui.ctx().request_repaint();
        match KeymapConfig::capture_next_binding(ui.ctx()) {
            CaptureResult::Waiting => {}
            CaptureResult::Cancelled => {
                app.capturing_shortcut = None;
                app.status_message = lang.text("已取消快捷键录制", "Cancelled shortcut capture").to_string();
            }
            CaptureResult::Captured(binding) => {
                let shown = binding.display();
                app.config.keymap.set(target_action, Some(binding));
                app.capturing_shortcut = None;
                dirty = true;
                app.status_message = format!(
                    "{}: {} -> {}",
                    lang.text("已绑定快捷键", "Bound shortcut"),
                    target_action.label(lang),
                    shown
                );
            }
        }
    }

    // 顶部预设与导入导出栏
    theme::sub_panel(ui, lang.text("快捷键方案预设与迁移", "Keymap Presets & IO"), true, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(lang.text("丝线默认方案 (Q/G/R/S)", "Seric Default (Q/G/R/S)"))
                .clicked()
            {
                app.config.keymap = KeymapConfig::from_preset(KeymapPreset::SericDefault);
                app.capturing_shortcut = None;
                dirty = true;
                app.status_message = lang
                    .text("已切换为丝线默认快捷键方案", "Applied Seric default keymap preset")
                    .to_string();
            }
            if ui
                .button(lang.text("经典 W/E/R/K 方案", "Classic W/E/R/K Preset"))
                .clicked()
            {
                app.config.keymap = KeymapConfig::from_preset(KeymapPreset::ClassicWerk);
                app.capturing_shortcut = None;
                dirty = true;
                app.status_message = lang
                    .text("已切换为经典 W/E/R/K 快捷键方案", "Applied Classic W/E/R/K keymap preset")
                    .to_string();
            }
            ui.separator();
            if ui.button(lang.text("导出方案 JSON...", "Export Keymap...")).clicked() {
                export_keymap_dialog(app);
            }
            if ui.button(lang.text("导入方案 JSON...", "Import Keymap...")).clicked() {
                dirty |= import_keymap_dialog(app);
            }
            ui.separator();
            if ui.button(lang.text("全部恢复默认", "Reset All")).clicked() {
                app.config.keymap = KeymapConfig::default();
                app.capturing_shortcut = None;
                dirty = true;
            }
        });
        ui.small(lang.text(
            "点击任意键位按钮即可录制新的任意按键或组合键（支持 Ctrl/Shift/Alt + 字母/数字/功能键/方向键/符号键），点击 × 可清空解绑。",
            "Click any binding button to record a new key combo (Ctrl/Shift/Alt + any key). Click × to unbind.",
        ));
    });

    // 录制提示横幅
    if let Some(action) = app.capturing_shortcut {
        egui::Frame::new()
            .fill(Color32::from_rgb(76, 56, 30))
            .stroke(Stroke::new(1.5_f32, theme::palette().accent_warm))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(
                        egui::RichText::new(format!(
                            "{} 「{}」 — {}",
                            lang.text("正在录制", "Recording"),
                            action.label(lang),
                            lang.text("请直接按下目标组合键，按 Esc 取消", "Press desired key combo, Esc to cancel")
                        ))
                        .color(Color32::WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(lang.text("取消录制", "Cancel Recording")).clicked() {
                            app.capturing_shortcut = None;
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    // 搜索与分类筛选条
    let conflicts_total = app.config.keymap.conflict_action_count();
    ui.horizontal_wrapped(|ui| {
        ui.label(lang.text("搜索:", "Search:"));
        ui.add(
            egui::TextEdit::singleline(&mut app.keymap_search)
                .desired_width(180.0)
                .hint_text(lang.text("功能名称或按键...", "Action or key...")),
        );
        if !app.keymap_search.is_empty() && ui.small_button("×").clicked() {
            app.keymap_search.clear();
        }
        ui.separator();
        if ui
            .selectable_label(app.keymap_filter_category.is_none(), lang.text("全部", "All"))
            .clicked()
        {
            app.keymap_filter_category = None;
        }
        for &cat in ShortcutCategory::ALL {
            if ui
                .selectable_label(app.keymap_filter_category == Some(cat), cat.label(lang))
                .clicked()
            {
                app.keymap_filter_category = Some(cat);
            }
        }
        if conflicts_total > 0 {
            ui.separator();
            let text = format!("⚠ {} ({conflicts_total})", lang.text("仅看冲突", "Conflicts"));
            ui.toggle_value(&mut app.keymap_only_conflicts, egui::RichText::new(text).color(theme::palette().accent_warm));
        } else {
            app.keymap_only_conflicts = false;
        }
    });
    ui.add_space(6.0);

    let query = app.keymap_search.trim().to_lowercase();

    // 分组展示各动作快捷键行
    for &cat in ShortcutCategory::ALL {
        if app.keymap_filter_category.is_some_and(|c| c != cat) {
            continue;
        }
        let actions: Vec<ShortcutAction> = ShortcutAction::ALL
            .iter()
            .copied()
            .filter(|&a| a.category() == cat)
            .filter(|&a| {
                if app.keymap_only_conflicts && app.config.keymap.conflicts_for(a).is_empty() {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                let cur = a.label(lang).to_lowercase();
                let zh = a.label(crate::config::i18n::Language::ZhCn).to_lowercase();
                let en = a.label(crate::config::i18n::Language::EnUs).to_lowercase();
                let key = app.config.keymap.label(a).to_lowercase();
                cur.contains(&query) || zh.contains(&query) || en.contains(&query) || key.contains(&query)
            })
            .collect();

        if actions.is_empty() {
            continue;
        }

        theme::sub_panel(ui, cat.label(lang), true, |ui| {
            for action in actions {
                dirty |= show_action_row(app, ui, action);
            }
        });
    }

    dirty
}

// 绘制单条快捷键配置行（宽屏左右严格分区、窄屏自动折行，完全避免文字与按键重叠）
fn show_action_row(app: &mut SericApp, ui: &mut egui::Ui, action: ShortcutAction) -> bool {
    let lang = app.config.language;
    let pal = theme::palette();
    let mut dirty = false;
    let current = app.config.keymap.get(action).cloned();
    let default_b = action.default_binding(KeymapPreset::SericDefault);
    let is_modified = current != default_b;
    let is_capturing = app.capturing_shortcut == Some(action);
    let conflicts = app.config.keymap.conflicts_for(action);
    let has_conflict = !conflicts.is_empty();

    let row_fill = if is_capturing {
        Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), 36)
    } else {
        pal.bg_panel
    };
    let row_border = if has_conflict || is_capturing {
        pal.accent_warm
    } else {
        pal.border_subtle
    };

    egui::Frame::new()
        .fill(row_fill)
        .stroke(Stroke::new(1.0_f32, row_border))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail = ui.available_width();
            let controls_w = 334.0;

            let draw_label = |ui: &mut egui::Ui| {
                ui.vertical(|ui| {
                    let title = if is_modified {
                        format!("● {}", action.label(lang))
                    } else {
                        action.label(lang).to_string()
                    };
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .size(12.5)
                                .color(if is_modified { pal.accent_warm } else { pal.text_primary }),
                        )
                        .wrap(),
                    );
                    if has_conflict {
                        let names: Vec<&str> = conflicts.iter().map(|c| c.label(lang)).collect();
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{}: {}",
                                    lang.text("按键冲突", "Conflict"),
                                    names.join(", ")
                                ))
                                .size(11.0)
                                .color(pal.accent_warm),
                            )
                            .wrap(),
                        );
                    }
                });
            };

            let mut draw_controls = |ui: &mut egui::Ui| {
                let btn_label = if is_capturing {
                    lang.text("请按键... (Esc取消)", "Press key... (Esc)").to_string()
                } else if let Some(b) = &current {
                    b.display()
                } else {
                    lang.text("未绑定", "Unbound").to_string()
                };
                let fill = if is_capturing {
                    pal.accent_warm
                } else if current.is_some() {
                    pal.bg_subpanel
                } else {
                    pal.bg_input
                };
                let text_col = if is_capturing {
                    if pal.is_light { Color32::WHITE } else { Color32::from_rgb(20, 22, 28) }
                } else if current.is_some() {
                    pal.text_primary
                } else {
                    pal.text_muted
                };
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(btn_label).color(text_col).size(11.5))
                            .min_size(Vec2::new(124.0, 23.0))
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, pal.border_subtle)),
                    )
                    .on_hover_text(lang.text("点击后按下新快捷键组合", "Click then press new key combo"))
                    .clicked()
                {
                    app.capturing_shortcut = if is_capturing { None } else { Some(action) };
                }

                if let Some(mut binding) = current.clone() {
                    let mut mod_changed = false;
                    mod_changed |= toggle_mod_chip(ui, "Ctrl", 36.0, true, &mut binding.ctrl);
                    mod_changed |= toggle_mod_chip(ui, "Shift", 40.0, true, &mut binding.shift);
                    mod_changed |= toggle_mod_chip(ui, "Alt", 32.0, true, &mut binding.alt);
                    if mod_changed {
                        app.config.keymap.set(action, Some(binding));
                        dirty = true;
                    }
                } else {
                    let mut dummy = false;
                    let _ = toggle_mod_chip(ui, "Ctrl", 36.0, false, &mut dummy);
                    let _ = toggle_mod_chip(ui, "Shift", 40.0, false, &mut dummy);
                    let _ = toggle_mod_chip(ui, "Alt", 32.0, false, &mut dummy);
                }

                if ui
                    .add_enabled(
                        current.is_some(),
                        egui::Button::new(egui::RichText::new("×").size(12.0))
                            .min_size(Vec2::new(24.0, 23.0))
                            .corner_radius(CornerRadius::same(4)),
                    )
                    .on_hover_text(lang.text("清除绑定（解绑）", "Clear binding"))
                    .clicked()
                {
                    app.config.keymap.set(action, None);
                    if is_capturing {
                        app.capturing_shortcut = None;
                    }
                    dirty = true;
                }

                if ui
                    .add_enabled(
                        is_modified,
                        egui::Button::new(egui::RichText::new(lang.text("重置", "Reset")).size(11.0))
                            .min_size(Vec2::new(46.0, 23.0))
                            .corner_radius(CornerRadius::same(4)),
                    )
                    .on_hover_text(lang.text("恢复此项默认快捷键", "Reset to default"))
                    .clicked()
                {
                    app.config.keymap.reset_action(action);
                    if is_capturing {
                        app.capturing_shortcut = None;
                    }
                    dirty = true;
                }
            };

            if avail >= 520.0 {
                let left_w = (avail - controls_w - 8.0).max(140.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        draw_label,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            draw_controls(ui);
                        });
                    });
                });
            } else {
                draw_label(ui);
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                    draw_controls(ui);
                });
            }
        });
    ui.add_space(4.0);
    dirty
}

// 渲染固定宽度修饰键微调芯片按钮（未绑定时置灰占位以保持整表列对齐）
fn toggle_mod_chip(ui: &mut egui::Ui, label: &str, width: f32, enabled: bool, value: &mut bool) -> bool {
    let pal = theme::palette();
    let fill = if enabled && *value { pal.accent_primary } else { pal.bg_input };
    let text_col = if enabled && *value { Color32::WHITE } else { pal.text_muted };
    if ui
        .add_enabled(
            enabled,
            egui::Button::new(egui::RichText::new(label).size(10.5).color(text_col))
                .fill(fill)
                .min_size(Vec2::new(width, 23.0))
                .corner_radius(CornerRadius::same(4)),
        )
        .clicked()
    {
        *value = !*value;
        true
    } else {
        false
    }
}

fn export_keymap_dialog(app: &mut SericApp) {
    let lang = app.config.language;
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Seric Keymap JSON", &["json"])
        .set_file_name("seric_keymap.json")
        .save_file()
    else {
        return;
    };
    match serde_json::to_string_pretty(&app.config.keymap) {
        Ok(json) => match std::fs::write(&path, json) {
            Ok(()) => {
                app.status_message = format!(
                    "{}: {}",
                    lang.text("已导出快捷键方案", "Exported keymap"),
                    path.display()
                );
            }
            Err(e) => app.status_message = format!("写入快捷键文件失败: {e}"),
        },
        Err(e) => app.status_message = format!("序列化快捷键失败: {e}"),
    }
}

fn import_keymap_dialog(app: &mut SericApp) -> bool {
    let lang = app.config.language;
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Seric Keymap JSON", &["json"])
        .pick_file()
    else {
        return false;
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            app.status_message = format!("读取快捷键文件失败: {e}");
            return false;
        }
    };
    match serde_json::from_str::<KeymapConfig>(&text) {
        Ok(mut km) => {
            km.ensure_complete();
            app.config.keymap = km;
            app.capturing_shortcut = None;
            app.status_message = format!(
                "{}: {}",
                lang.text("已导入快捷键方案", "Imported keymap"),
                path.display()
            );
            true
        }
        Err(e) => {
            app.status_message = format!("解析快捷键 JSON 失败: {e}");
            false
        }
    }
}
