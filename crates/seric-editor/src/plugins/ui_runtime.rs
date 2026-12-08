// 插件 UI 声明式渲染宿主：支持插件创建悬浮窗口并向属性栏/插件栏/视口 HUD/顶栏菜单追加交互控件

use crate::app::SericApp;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};
use serde_json::{Map, Value, json};
use seric_plugin_api::{PluginUiMount, PluginUiNode, PluginUiOp, PluginUiPanel};

type PendingCall = (usize, String, Option<String>);

// 将插件返回的动态 UI 操作指令应用到该插件的持久化面板与控件状态表
pub fn apply_ui_ops(
    panels: &mut Vec<PluginUiPanel>,
    values: &mut Map<String, Value>,
    ops: Vec<PluginUiOp>,
) {
    for op in ops {
        match op {
            PluginUiOp::UpsertPanel { panel } => {
                if let Some(existing) = panels.iter_mut().find(|p| p.id == panel.id) {
                    *existing = panel;
                } else {
                    panels.push(panel);
                }
            }
            PluginUiOp::AppendWidgets { panel_id, widgets } => {
                if let Some(existing) = panels.iter_mut().find(|p| p.id == panel_id) {
                    existing.widgets.extend(widgets);
                }
            }
            PluginUiOp::RemovePanel { panel_id } => {
                panels.retain(|p| p.id != panel_id);
            }
            PluginUiOp::SetOpen { panel_id, open } => {
                if let Some(existing) = panels.iter_mut().find(|p| p.id == panel_id) {
                    existing.open = open;
                }
            }
            PluginUiOp::SetValue { key, value } => {
                values.insert(key, value);
            }
        }
    }
}

// 渲染所有插件创建的独立悬浮工具窗口
pub fn show_plugin_floating_windows(app: &mut SericApp, ctx: &egui::Context) {
    let pal = theme::palette();
    let mut pending: Vec<PendingCall> = Vec::new();
    let plugin_count = app.plugin_host.plugins.len();

    for p_idx in 0..plugin_count {
        let plugin_id = app.plugin_host.plugins[p_idx].manifest.id.clone();
        let panel_count = app.plugin_host.plugins[p_idx].ui_panels.len();
        for u_idx in 0..panel_count {
            let is_win = app.plugin_host.plugins[p_idx].ui_panels[u_idx].mount == PluginUiMount::FloatingWindow;
            if !is_win || !app.plugin_host.plugins[p_idx].ui_panels[u_idx].open {
                continue;
            }
            let panel = app.plugin_host.plugins[p_idx].ui_panels[u_idx].clone();
            let mut open = panel.open;
            let def_w = panel.width.unwrap_or(300.0).clamp(200.0, 960.0);
            let def_h = panel.height.unwrap_or(240.0).clamp(120.0, 760.0);
            let win_id = egui::Id::new(("seric_plugin_win", &plugin_id, &panel.id));

            let win_resp = egui::Window::new(&panel.title)
                .id(win_id)
                .open(&mut open)
                .resizable(true)
                .collapsible(true)
                .fade_in(pal.animations)
                .fade_out(pal.animations)
                .default_size(Vec2::new(def_w, def_h))
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(pal.bg_panel)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .inner_margin(Margin::same(10)),
                )
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("plugin_win_scroll", &plugin_id, &panel.id))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let values = &mut app.plugin_host.plugins[p_idx].ui_values;
                            render_nodes(ui, p_idx, &panel.id, &panel.widgets, values, &mut pending);
                        });
                });
            if let Some(resp) = win_resp {
                app.record_tutorial_target("plugin_floating_window", resp.response.rect);
            }

            app.plugin_host.plugins[p_idx].ui_panels[u_idx].open = open;
        }
    }

    dispatch_pending(app, pending);
}

// 渲染挂载到指定编辑器属性页的插件追加 UI 卡片
pub fn show_plugin_mounted_panels(app: &mut SericApp, ui: &mut egui::Ui, mount: PluginUiMount) {
    let mut pending: Vec<PendingCall> = Vec::new();
    let plugin_count = app.plugin_host.plugins.len();

    for p_idx in 0..plugin_count {
        let panel_count = app.plugin_host.plugins[p_idx].ui_panels.len();
        for u_idx in 0..panel_count {
            if app.plugin_host.plugins[p_idx].ui_panels[u_idx].mount != mount
                || !app.plugin_host.plugins[p_idx].ui_panels[u_idx].open
            {
                continue;
            }
            let panel = app.plugin_host.plugins[p_idx].ui_panels[u_idx].clone();
            let panel_rect = ui
                .scope(|ui| {
                    theme::sub_panel(ui, &panel.title, true, |ui| {
                        let values = &mut app.plugin_host.plugins[p_idx].ui_values;
                        render_nodes(ui, p_idx, &panel.id, &panel.widgets, values, &mut pending);
                    });
                })
                .response
                .rect;
            if mount == PluginUiMount::PropertiesBone {
                let visible = panel_rect.intersect(ui.clip_rect());
                if visible.height() > 12.0 {
                    app.record_tutorial_target("plugin_panel_bone", visible);
                }
            }
        }
    }

    dispatch_pending(app, pending);
}

// 渲染左侧「插件侧栏」内单个插件卡片下的嵌入式面板及独立浮窗开关
pub fn show_plugin_dock_extras(app: &mut SericApp, ui: &mut egui::Ui, p_idx: usize) {
    let mut pending: Vec<PendingCall> = Vec::new();
    let Some(plugin) = app.plugin_host.plugins.get(p_idx) else {
        return;
    };
    let panels = plugin.ui_panels.clone();
    if panels.is_empty() {
        return;
    }

    // 浮窗一键开关胶囊行
    let win_indices: Vec<usize> = panels
        .iter()
        .enumerate()
        .filter(|(_, p)| p.mount == PluginUiMount::FloatingWindow)
        .map(|(i, _)| i)
        .collect();
    if !win_indices.is_empty() {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for u_idx in win_indices {
                let p = &panels[u_idx];
                if svg_icons::svg_chip_btn(
                    ui,
                    SvgIcon::Layout,
                    theme::palette().accent_primary,
                    &p.title,
                    p.open,
                    theme::palette().accent_primary,
                    "点击打开或隐藏该插件浮窗",
                )
                .clicked()
                {
                    app.plugin_host.plugins[p_idx].ui_panels[u_idx].open = !p.open;
                }
            }
        });
    }

    // 嵌入式 PluginPanel 控件
    for panel in panels.iter().filter(|p| p.mount == PluginUiMount::PluginPanel && p.open) {
        ui.add_space(4.0);
        ui.separator();
        ui.label(
            egui::RichText::new(&panel.title)
                .size(11.0)
                .strong()
                .color(theme::palette().text_muted),
        );
        let values = &mut app.plugin_host.plugins[p_idx].ui_values;
        render_nodes(ui, p_idx, &panel.id, &panel.widgets, values, &mut pending);
    }

    dispatch_pending(app, pending);
}

// 渲染挂载到视口右下角的插件轻量悬浮 HUD
pub fn show_plugin_viewport_hud(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect) {
    let mut entries: Vec<(usize, PluginUiPanel)> = Vec::new();
    for (p_idx, plugin) in app.plugin_host.plugins.iter().enumerate() {
        for panel in &plugin.ui_panels {
            if panel.mount == PluginUiMount::ViewportHud && panel.open {
                entries.push((p_idx, panel.clone()));
            }
        }
    }
    if entries.is_empty() {
        return;
    }

    let pal = theme::palette();
    let bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(pal.bg_subpanel.r(), pal.bg_subpanel.g(), pal.bg_subpanel.b(), 238)
    } else {
        Color32::from_rgba_unmultiplied(20, 22, 28, 232)
    };
    let anchor = Pos2::new(viewport_rect.right() - 10.0, viewport_rect.bottom() - 10.0);
    let mut pending: Vec<PendingCall> = Vec::new();

    egui::Area::new(egui::Id::new("seric_plugin_viewport_hud"))
        .order(ui.layer_id().order)
        .constrain_to(viewport_rect)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(anchor)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    for (idx, (p_idx, panel)) in entries.iter().enumerate() {
                        if idx > 0 {
                            ui.separator();
                        }
                        ui.label(
                            egui::RichText::new(&panel.title)
                                .size(11.0)
                                .strong()
                                .color(pal.accent_warm),
                        );
                        let values = &mut app.plugin_host.plugins[*p_idx].ui_values;
                        render_nodes(ui, *p_idx, &panel.id, &panel.widgets, values, &mut pending);
                    }
                });
        });

    dispatch_pending(app, pending);
}

// 在顶栏「插件」菜单中列出所有插件浮窗开关与 TopbarMenu 按钮
pub fn show_plugin_menu_extras(app: &mut SericApp, ui: &mut egui::Ui) {
    let mut pending: Vec<PendingCall> = Vec::new();
    let plugin_count = app.plugin_host.plugins.len();
    let mut any_extra = false;

    for p_idx in 0..plugin_count {
        let panel_count = app.plugin_host.plugins[p_idx].ui_panels.len();
        for u_idx in 0..panel_count {
            let mount = app.plugin_host.plugins[p_idx].ui_panels[u_idx].mount;
            if mount == PluginUiMount::FloatingWindow {
                if !any_extra {
                    ui.separator();
                    any_extra = true;
                }
                let title = app.plugin_host.plugins[p_idx].ui_panels[u_idx].title.clone();
                let mut open = app.plugin_host.plugins[p_idx].ui_panels[u_idx].open;
                if svg_icons::svg_menu_checkbox(ui, SvgIcon::Layout, theme::palette().accent_primary, &mut open, &title) {
                    app.plugin_host.plugins[p_idx].ui_panels[u_idx].open = open;
                }
            } else if mount == PluginUiMount::TopbarMenu {
                let panel = app.plugin_host.plugins[p_idx].ui_panels[u_idx].clone();
                if !any_extra {
                    ui.separator();
                    any_extra = true;
                }
                for node in &panel.widgets {
                    if let PluginUiNode::Button { action_id, label, icon, .. } = node {
                        let svg = icon.as_deref().and_then(SvgIcon::from_name).unwrap_or(SvgIcon::Plugin);
                        if svg_icons::svg_menu_item(ui, svg, theme::palette().accent_warm, label, None).clicked() {
                            pending.push((p_idx, action_id.clone(), Some(panel.id.clone())));
                            ui.close_menu();
                        }
                    }
                }
            }
        }
    }

    dispatch_pending(app, pending);
}

fn dispatch_pending(app: &mut SericApp, pending: Vec<PendingCall>) {
    for (p_idx, action_id, source) in pending {
        app.run_plugin_action_from(p_idx, &action_id, source);
    }
}

fn render_nodes(
    ui: &mut egui::Ui,
    p_idx: usize,
    panel_id: &str,
    nodes: &[PluginUiNode],
    values: &mut Map<String, Value>,
    pending: &mut Vec<PendingCall>,
) {
    let pal = theme::palette();
    for node in nodes {
        match node {
            PluginUiNode::Row { spacing, children } => {
                ui.horizontal_wrapped(|ui| {
                    if let Some(sp) = spacing {
                        ui.spacing_mut().item_spacing.x = *sp;
                    }
                    render_nodes(ui, p_idx, panel_id, children, values, pending);
                });
            }
            PluginUiNode::Column { spacing, children } => {
                ui.vertical(|ui| {
                    if let Some(sp) = spacing {
                        ui.spacing_mut().item_spacing.y = *sp;
                    }
                    render_nodes(ui, p_idx, panel_id, children, values, pending);
                });
            }
            PluginUiNode::Section { title, default_open, children } => {
                theme::sub_panel(ui, title, *default_open, |ui| {
                    render_nodes(ui, p_idx, panel_id, children, values, pending);
                });
            }
            PluginUiNode::Separator => {
                ui.separator();
            }
            PluginUiNode::Spacer { size } => {
                ui.add_space(*size);
            }
            PluginUiNode::Label { text, muted, bold, size, color } => {
                let mut rt = egui::RichText::new(text).size(size.unwrap_or(pal.font_size));
                if *bold {
                    rt = rt.strong();
                }
                let col = if let Some([r, g, b]) = color {
                    Color32::from_rgb(*r, *g, *b)
                } else if *muted {
                    pal.text_muted
                } else {
                    pal.text_primary
                };
                ui.label(rt.color(col));
            }
            PluginUiNode::Badge { text, color } => {
                let fill = color
                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                    .unwrap_or(pal.accent_primary);
                egui::Frame::new()
                    .fill(fill)
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(text).size(10.5).strong().color(Color32::WHITE));
                    });
            }
            PluginUiNode::Progress { value, text } => {
                let mut bar = egui::ProgressBar::new(value.clamp(0.0, 1.0)).desired_height(14.0);
                if let Some(t) = text {
                    bar = bar.text(t);
                }
                ui.add(bar);
            }
            PluginUiNode::Button { action_id, label, icon, accent, tooltip, fill_width } => {
                let tip = tooltip.as_deref().unwrap_or("");
                let clicked = if let Some(svg) = icon.as_deref().and_then(SvgIcon::from_name)
                    && !*fill_width
                {
                    let acc = accent
                        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                        .unwrap_or(pal.accent_primary);
                    svg_icons::svg_chip_btn(ui, svg, acc, label, false, acc, tip).clicked()
                } else {
                    let mut btn = egui::Button::new(label);
                    if let Some([r, g, b]) = accent {
                        btn = btn.fill(Color32::from_rgb(*r, *g, *b));
                    }
                    let resp = if *fill_width {
                        ui.add_sized([ui.available_width(), (24.0 * pal.button_scale).round()], btn)
                    } else {
                        ui.add(btn)
                    };
                    if !tip.is_empty() {
                        resp.on_hover_text(tip).clicked()
                    } else {
                        resp.clicked()
                    }
                };
                if clicked {
                    pending.push((p_idx, action_id.clone(), Some(panel_id.to_string())));
                }
            }
            PluginUiNode::Checkbox { key, label, default, action_id } => {
                let mut val = values.get(key).and_then(Value::as_bool).unwrap_or(*default);
                if ui.checkbox(&mut val, label).changed() {
                    values.insert(key.clone(), Value::Bool(val));
                    if let Some(aid) = action_id {
                        pending.push((p_idx, aid.clone(), Some(panel_id.to_string())));
                    }
                }
            }
            PluginUiNode::Slider { key, label, min, max, default, suffix, action_id } => {
                let mut val = values.get(key).and_then(Value::as_f64).map(|v| v as f32).unwrap_or(*default);
                let mut sl = egui::Slider::new(&mut val, *min..=*max).text(label);
                if let Some(suf) = suffix {
                    sl = sl.suffix(suf);
                }
                let resp = ui.add(sl);
                if resp.changed() {
                    values.insert(key.clone(), json!(val));
                    if let Some(aid) = action_id
                        && (resp.drag_stopped() || !resp.dragged())
                    {
                        pending.push((p_idx, aid.clone(), Some(panel_id.to_string())));
                    }
                }
            }
            PluginUiNode::DragFloat { key, label, min, max, speed, default, suffix, action_id } => {
                let mut val = values.get(key).and_then(Value::as_f64).map(|v| v as f32).unwrap_or(*default);
                ui.horizontal(|ui| {
                    if !label.is_empty() {
                        ui.label(label);
                    }
                    let mut dv = egui::DragValue::new(&mut val).speed(speed.unwrap_or(0.5) as f64);
                    if let (Some(lo), Some(hi)) = (min, max) {
                        dv = dv.range(*lo..=*hi);
                    }
                    if let Some(suf) = suffix {
                        dv = dv.suffix(suf);
                    }
                    let resp = ui.add(dv);
                    if resp.changed() {
                        values.insert(key.clone(), json!(val));
                        if let Some(aid) = action_id
                            && (resp.drag_stopped() || !resp.dragged())
                        {
                            pending.push((p_idx, aid.clone(), Some(panel_id.to_string())));
                        }
                    }
                });
            }
            PluginUiNode::TextInput { key, label, placeholder, default, action_id } => {
                let mut val = values
                    .get(key)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| default.clone());
                ui.horizontal(|ui| {
                    if !label.is_empty() {
                        ui.label(label);
                    }
                    let mut te = egui::TextEdit::singleline(&mut val);
                    if let Some(ph) = placeholder {
                        te = te.hint_text(ph);
                    }
                    let resp = ui.add(te);
                    if resp.changed() {
                        values.insert(key.clone(), Value::String(val.clone()));
                    }
                    if let Some(aid) = action_id
                        && resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        pending.push((p_idx, aid.clone(), Some(panel_id.to_string())));
                    }
                });
            }
            PluginUiNode::Select { key, label, options, default, action_id } => {
                let mut val = values
                    .get(key)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| default.clone());
                let prev = val.clone();
                ui.horizontal(|ui| {
                    if !label.is_empty() {
                        ui.label(label);
                    }
                    egui::ComboBox::from_id_salt(("plg_sel", p_idx, panel_id, key))
                        .selected_text(&val)
                        .show_ui(ui, |ui| {
                            for opt in options {
                                ui.selectable_value(&mut val, opt.clone(), opt);
                            }
                        });
                });
                if val != prev {
                    values.insert(key.clone(), Value::String(val));
                    if let Some(aid) = action_id {
                        pending.push((p_idx, aid.clone(), Some(panel_id.to_string())));
                    }
                }
            }
            PluginUiNode::ColorPicker { key, label, default_rgb, action_id } => {
                let mut rgb = values
                    .get(key)
                    .and_then(Value::as_array)
                    .filter(|a| a.len() == 3)
                    .map(|a| {
                        [
                            a[0].as_u64().unwrap_or(default_rgb[0] as u64).min(255) as u8,
                            a[1].as_u64().unwrap_or(default_rgb[1] as u64).min(255) as u8,
                            a[2].as_u64().unwrap_or(default_rgb[2] as u64).min(255) as u8,
                        ]
                    })
                    .unwrap_or(*default_rgb);
                ui.horizontal(|ui| {
                    if !label.is_empty() {
                        ui.label(label);
                    }
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        values.insert(key.clone(), json!(rgb));
                        if let Some(aid) = action_id {
                            pending.push((p_idx, aid.clone(), Some(panel_id.to_string())));
                        }
                    }
                });
            }
        }
    }
}
