// 插件工作区侧栏面板：按 JS / Python / Lua / DLL 标识展示插件并支持一键创建脚本模板

use super::PluginRuntime;
use crate::app::SericApp;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};

// 渲染左侧可停靠的多语言插件面板
pub fn show_plugin_panel(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    egui::Frame::new()
        .fill(pal.bg_subheader)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icons::icon_inline(ui, Icon::Plugin, 14.0, theme::palette().accent_warm);
                ui.label(egui::RichText::new(lang.text("脚本与原生插件", "Plugins"))
                    .strong().size(12.5).color(pal.text_primary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::ui::svg_icons::svg_icon_btn(
                        ui, crate::ui::svg_icons::SvgIcon::Close, 15.0, pal.text_primary,
                        lang.text("关闭插件侧栏", "Close plugin sidebar"),
                    ).clicked() {
                        app.active_page_mut().show_plugins = false;
                        app.save_config();
                    }
                    if icons::flat_icon_button(
                        ui,
                        Icon::Reload,
                        14.0,
                        theme::palette().text_primary,
                        lang.text("热重载插件目录", "Reload plugins"),
                    )
                    .clicked()
                    {
                        app.reload_plugins();
                    }
                });
            });
        });

    // 一键脚手架栏：直接生成 JS / Python / Lua 示例插件
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(lang.text("一键新建脚本插件模板", "New Script Plugin"))
                    .size(11.5)
                    .color(pal.text_muted),
            );
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                for (rt, label) in [
                    (PluginRuntime::JavaScript, "+ JS"),
                    (PluginRuntime::Python, "+ Python"),
                    (PluginRuntime::Lua, "+ Lua"),
                ] {
                    if ui.small_button(label).clicked() {
                        match app.plugin_host.scaffold_script_plugin(rt) {
                            Ok(dir) => {
                                app.reload_plugins();
                                app.status_message = format!("已生成 {} 插件模板: {}", rt.badge(), dir.display());
                            }
                            Err(err) => app.status_message = err,
                        }
                    }
                }
            });
        });

    egui::ScrollArea::vertical()
        .id_salt("plugins_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    let mut approval = None;
                    for (path, digest) in &app.plugin_host.awaiting_trust {
                        ui.label(lang.text("未加载的原生插件", "Disabled native plugin"));
                        ui.label(path.display().to_string());
                        ui.monospace(format!("SHA-256 {digest}"));
                        if ui.button(lang.text("信任此版本并加载", "Trust this version and load")).clicked()
                            && rfd::MessageDialog::new()
                                .set_title(lang.text("确认插件来源", "Confirm plugin source"))
                                .set_description(format!("{}\n{}\nSHA-256 {digest}", lang.text(
                                    "加载会运行本机代码，仅在确认来源可信时继续。",
                                    "Loading runs native code. Continue only if you trust this source.",
                                ), path.display()))
                                .set_buttons(rfd::MessageButtons::OkCancel)
                                .show() == rfd::MessageDialogResult::Ok
                        {
                            approval = Some((path.clone(), digest.clone()));
                        }
                        ui.separator();
                    }
                    if let Some((path, digest)) = approval {
                        app.config.trusted_native_plugins.insert(path, digest);
                        app.save_config();
                        app.reload_plugins();
                    }
                    if !app.plugin_host.errors.is_empty() {
                        theme::sub_panel(ui, lang.text("加载告警", "Load Warnings"), true, |ui| {
                            for err in &app.plugin_host.errors {
                                ui.label(egui::RichText::new(err).size(11.0).color(theme::AUTO_KEY_RED));
                            }
                        });
                    }

                    if app.plugin_host.plugins.is_empty() && app.plugin_host.awaiting_trust.is_empty() {
                        ui.label(
                            egui::RichText::new(lang.text(
                                "plugins/ 目录下暂无插件，点击上方 + JS / + Python / + Lua 即可创建。",
                                "No plugins found. Click + JS / + Python / + Lua above to scaffold one.",
                            ))
                            .size(12.0)
                            .color(theme::palette().text_muted),
                        );
                        return;
                    }

                    let plugin_count = app.plugin_host.plugins.len();
                    let mut pending_call: Option<(usize, String)> = None;
                    for idx in 0..plugin_count {
                        let (title, runtime, file_name, description, actions) = {
                            let plugin = &app.plugin_host.plugins[idx];
                            (
                                format!("{}  v{}", plugin.manifest.name, plugin.manifest.version),
                                plugin.runtime,
                                plugin.file_name.clone(),
                                plugin.manifest.description.clone(),
                                plugin.manifest.actions.clone(),
                            )
                        };
                        theme::sub_panel(ui, &title, true, |ui| {
                            ui.horizontal(|ui| {
                                runtime_badge(ui, runtime);
                                ui.label(
                                    egui::RichText::new(&file_name)
                                        .size(11.0)
                                        .color(pal.text_muted),
                                );
                            });
                            if !description.is_empty() {
                                ui.label(
                                    egui::RichText::new(&description)
                                        .size(11.5)
                                        .color(pal.text_muted),
                                );
                            }
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                for act in &actions {
                                    let label = lang.text(&act.label_zh, &act.label_en);
                                    if ui
                                        .button(label)
                                        .on_hover_text(&act.description)
                                        .clicked()
                                    {
                                        pending_call = Some((idx, act.id.clone()));
                                    }
                                }
                            });
                            super::ui_runtime::show_plugin_dock_extras(app, ui, idx);
                        });
                    }
                    if let Some((p_idx, action_id)) = pending_call {
                        app.run_plugin_action(p_idx, &action_id);
                    }
                });
        });
}

// 渲染带语言专属色的运行时徽章（JS 橙 / PY 蓝 / LUA 青 / DLL 灰）
pub fn runtime_badge(ui: &mut egui::Ui, runtime: PluginRuntime) {
    let col = match runtime {
        PluginRuntime::JavaScript => theme::palette().accent_warm,
        PluginRuntime::Python => theme::palette().accent_primary,
        PluginRuntime::Lua => theme::palette().accent_primary,
        PluginRuntime::NativeDll => theme::palette().bg_elevated,
    };
    egui::Frame::new()
        .fill(col)
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(runtime.badge())
                    .size(10.0)
                    .strong()
                    .color(Color32::WHITE),
            );
        });
}
