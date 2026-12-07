// 编辑器主窗口壳层：eframe 帧调度、停靠面板布局与全部悬浮/独立弹窗统筹

use super::{AppScreen, EditorMode, SericApp};
use crate::pages::{
    diagnostics_ui, export_page, preferences, project_manager, start_page, texture_packer_ui,
    updater_ui,
};
use crate::plugins;
use crate::tutorial;
use crate::ui::{curve_editor, outliner, properties, theme, timeline, topbar, viewport};
use eframe::egui::{self, Stroke};

impl eframe::App for SericApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_zoom_factor(self.config.ui_scale.clamp(0.80, 1.50));
        theme::apply_theme_from_config(ctx, &self.config);
        self.poll_plugin_action(ctx);
        export_page::poll_export(self, false);
        if let Some(msg) = self.updater.poll(&self.config.skipped_update_version) {
            self.status_message = msg;
        }
        if self.pending_export.is_some() || self.updater.is_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        self.tutorial.begin_frame();
        let pal = theme::palette();

        if !self.panels.show_preferences_window {
            self.capturing_shortcut = None;
        }
        let frame_dt = ctx.input(|i| i.stable_dt).min(0.05);
        super::backup::tick_auto_backup(self, ctx);
        tutorial::tick_tutorial(self, ctx, frame_dt);

        if self.panels.screen == AppScreen::Editor && ctx.output(|o| o.num_completed_passes == 0) {
            advance_editor_frame(self, ctx, frame_dt);
        }

        topbar::show_topbar(self, ctx);
        topbar::show_statusbar(self, ctx);

        if self.panels.screen == AppScreen::Start {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.bg_panel))
                .show(ctx, |ui| start_page::show_start_page(self, ui));
            show_popup_windows(self, ctx);
            self.handle_shortcuts(ctx);
            return;
        }

        show_editor_dock_layout(self, ctx, pal);
        show_popup_windows(self, ctx);
        self.handle_shortcuts(ctx);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.stop_audio_playback();
        export_page::poll_export(self, true);
        if let Some(gl) = gl
            && let Ok(mut guard) = self.gl_renderer.lock()
        {
            guard.destroy(gl);
        }
    }
}

// 驱动主编辑器的动画播放、实时物理预览与过渡脉冲计时
fn advance_editor_frame(app: &mut SericApp, ctx: &egui::Context, dt: f32) {
    if app.view.mode_switch_pulse > 0.0 {
        app.view.mode_switch_pulse = (app.view.mode_switch_pulse - dt * 2.6).max(0.0);
        if app.config.enable_animations && app.view.mode_switch_pulse > 0.0 {
            ctx.request_repaint();
        } else {
            app.view.mode_switch_pulse = 0.0;
        }
    }
    if let Some((_, ttl)) = &mut app.document.auto_key_feedback {
        *ttl -= dt;
        if *ttl <= 0.0 {
            app.document.auto_key_feedback = None;
        }
    }
    if app.view.mode == EditorMode::Animate && app.document.playing {
        app.clear_pending_manual_edits();
        let speed = app.document.dopesheet.playback_speed.clamp(0.1, 4.0);
        let scaled_dt = dt * speed;
        if let Some((in_t, out_t)) = app.document.dopesheet.preview_range
            && out_t > in_t + 0.01
        {
            if app.document.instance.time < in_t - 1e-4 || app.document.instance.time > out_t + 1e-4 {
                app.document.instance.evaluate_at(&app.document.skeleton, in_t);
            }
            let next_t = app.document.instance.time + scaled_dt;
            if next_t >= out_t {
                if app.document.instance.looping {
                    let span = (out_t - in_t).max(1e-3);
                    let wrapped = in_t + (next_t - in_t).rem_euclid(span);
                    app.document.instance.evaluate_at(&app.document.skeleton, wrapped);
                } else {
                    app.document.instance.evaluate_at(&app.document.skeleton, out_t);
                    app.document.playing = false;
                }
            } else {
                app.document.instance.update(&app.document.skeleton, scaled_dt);
            }
        } else {
            app.document.instance.update(&app.document.skeleton, scaled_dt);
        }
        app.sync_audio_playback();
        app.tick_secondary_skeletons(scaled_dt);
        if let Some(ev) = app.document.instance.triggered_events.last() {
            app.document.event_toast = Some((ev.name.clone(), 0.75));
        }
        if let Some((_, ttl)) = &mut app.document.event_toast {
            *ttl -= dt;
            if *ttl <= 0.0 {
                app.document.event_toast = None;
            }
        }
        app.rebuild_render_data();
        // 播放态跟随显示器刷新率逐帧重绘，避免固定间隔丢帧
        ctx.request_repaint();
    } else if app.physics.live_physics_preview
        && app.has_active_physics()
    {
        app.sync_audio_playback();
        app.tick_secondary_skeletons(dt);
        // 暂停态下保持物理实时解算，方便拖拽骨骼或调风力时直观观察
        app.refresh_pose_with_dt(dt);
        ctx.request_repaint();
    } else {
        app.sync_audio_playback();
        if !app.scene.secondary.is_empty() {
            app.tick_secondary_skeletons(0.0);
        }
    }
}

// 渲染主编辑器停靠区（底部时间轴、左侧插件栏、右侧大纲与属性区、中央 2D 视口）
fn show_editor_dock_layout(app: &mut SericApp, ctx: &egui::Context, pal: theme::LivePalette) {
    let page = app.active_page().clone();
    let anim_dur = if app.config.enable_animations { 0.16 } else { 0.0 };

    let tl_open_t = ctx.animate_bool_with_time(
        egui::Id::new("anim_timeline_dock"),
        page.show_timeline,
        anim_dur,
    );
    if tl_open_t > 0.02 {
        let tl_resp = egui::TopBottomPanel::bottom("seric_timeline")
            .resizable(page.show_timeline)
            .default_height(152.0 * tl_open_t)
            .min_height((112.0 * tl_open_t).max(16.0))
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_timeline)
                    .stroke(Stroke::new(1.0_f32, pal.border_dark)),
            )
            .show(ctx, |ui| {
                if tl_open_t < 0.99 {
                    ui.multiply_opacity(tl_open_t);
                }
                timeline::show_timeline(app, ui);
            });
        app.record_tutorial_target("timeline_bar", tl_resp.response.rect);
    }

    let plg_open_t = ctx.animate_bool_with_time(
        egui::Id::new("anim_plugins_dock"),
        page.show_plugins,
        anim_dur,
    );
    if plg_open_t > 0.02 {
        egui::SidePanel::left("seric_plugins_dock")
            .resizable(page.show_plugins)
            .default_width(250.0 * plg_open_t)
            .min_width((210.0_f32.min(ctx.screen_rect().width() * 0.23) * plg_open_t).max(1.0))
            .max_width((ctx.screen_rect().width() * 0.32).max(1.0))
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_panel)
                    .stroke(Stroke::new(1.0_f32, pal.border_dark)),
            )
            .show(ctx, |ui| {
                if plg_open_t < 0.99 {
                    ui.multiply_opacity(plg_open_t);
                }
                plugins::show_plugin_panel(app, ui);
            });
    }

    let show_right = page.show_outliner || page.show_properties;
    let right_open_t =
        ctx.animate_bool_with_time(egui::Id::new("anim_right_dock"), show_right, anim_dur);
    if right_open_t > 0.02 {
        egui::SidePanel::right("seric_right_dock")
            .resizable(show_right)
            .default_width(316.0 * right_open_t)
            .min_width((276.0_f32.min(ctx.screen_rect().width() * 0.29) * right_open_t).max(1.0))
            .max_width(460.0_f32.min(ctx.screen_rect().width() * 0.40).max(1.0))
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_panel)
                    .stroke(Stroke::new(1.0_f32, pal.border_dark)),
            )
            .show(ctx, |ui| {
                if right_open_t < 0.99 {
                    ui.multiply_opacity(right_open_t);
                }
                match (page.show_outliner, page.show_properties) {
                    (true, true) => {
                        let out_resp = egui::TopBottomPanel::top("outliner_split")
                            .resizable(true)
                            .default_height(236.0)
                            .min_height(130.0)
                            .frame(egui::Frame::new().fill(pal.bg_panel))
                            .show_inside(ui, |ui| outliner::show_outliner(app, ui));
                        let prop_resp = egui::CentralPanel::default()
                            .frame(
                                egui::Frame::new()
                                    .fill(pal.bg_panel)
                                    .stroke(Stroke::new(1.0_f32, pal.border_dark)),
                            )
                            .show_inside(ui, |ui| properties::show_properties(app, ui));
                        app.record_tutorial_target("outliner_panel", out_resp.response.rect);
                        app.record_tutorial_target("properties_rail", prop_resp.response.rect);
                    }
                    (true, false) => {
                        let r = ui.available_rect_before_wrap();
                        outliner::show_outliner(app, ui);
                        app.record_tutorial_target("outliner_panel", r);
                    }
                    (false, true) => {
                        let r = ui.available_rect_before_wrap();
                        properties::show_properties(app, ui);
                        app.record_tutorial_target("properties_rail", r);
                    }
                    (false, false) => {}
                }
            });
    }

    let bg_g = app.config.viewport_bg_gray;
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(egui::Color32::from_rgb(bg_g, bg_g, bg_g)))
        .show(ctx, |ui| {
            viewport::show_viewport(app, ui);
        });
}

// 统一渲染全部可拖动、可缩放的独立与悬浮工具窗口
fn show_popup_windows(app: &mut SericApp, ctx: &egui::Context) {
    topbar::show_page_manager_window(app, ctx);
    if app.panels.screen == AppScreen::Editor {
        curve_editor::show_curve_editor_window(app, ctx);
    }

    let screen = ctx.screen_rect();
    let lang = app.config.language;
    let pal = theme::palette();

    if app.panels.show_export_window {
        let mut open = app.panels.show_export_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_export_popup",
            lang.text("导出中心 · Export Studio", "Export Studio"),
            &mut open,
            [840.0, 520.0],
            [580.0, 380.0],
            |ui| export_page::show_export_page(app, ui),
        );
        app.panels.show_export_window = open;
    }

    if app.panels.show_preferences_window {
        show_preferences_os_window(app, ctx, screen);
    }

    if app.panels.show_projects_window {
        let mut open = app.panels.show_projects_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_projects_popup",
            lang.text("工程管理与导入 · Projects", "Project Manager"),
            &mut open,
            [860.0, 540.0],
            [620.0, 380.0],
            |ui| project_manager::show_project_manager(app, ui),
        );
        app.panels.show_projects_window = open;
    }

    if app.panels.show_texture_tool_window {
        let mut open = app.panels.show_texture_tool_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_texture_tool_popup",
            lang.text(
                "纹理打包器 & 解包器 · Texture Packer / Unpacker",
                "Texture Packer & Unpacker",
            ),
            &mut open,
            [900.0, 560.0],
            [640.0, 400.0],
            |ui| texture_packer_ui::show_texture_tool_window(app, ui),
        );
        app.panels.show_texture_tool_window = open;
    }

    if app.panels.show_diagnostics_window {
        let mut open = app.panels.show_diagnostics_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_diagnostics_popup",
            lang.text("工程诊断与一键修复 · Diagnostics", "Project Diagnostics & Repair"),
            &mut open,
            [720.0, 480.0],
            [520.0, 340.0],
            |ui| diagnostics_ui::show_diagnostics_window(app, ui),
        );
        app.panels.show_diagnostics_window = open;
    }

    plugins::ui_runtime::show_plugin_floating_windows(app, ctx);
    updater_ui::show_update_window(app, ctx);
    tutorial::show_onboarding_modal(app, ctx);
    tutorial::show_tutorial_hub_window(app, ctx);
    tutorial::show_tutorial_overlays(app, ctx);
}

// 渲染居中、限幅、可缩放的统一工具浮窗（消除多处重复窗口样板）
#[allow(clippy::too_many_arguments)]
fn centered_tool_window(
    ctx: &egui::Context,
    screen: egui::Rect,
    pal: theme::LivePalette,
    id: &str,
    title: &str,
    open: &mut bool,
    preferred: [f32; 2],
    min_sz: [f32; 2],
    content: impl FnOnce(&mut egui::Ui),
) {
    let available = (screen.size() - egui::Vec2::new(36.0, 54.0)).max(egui::Vec2::splat(1.0));
    let minimum = egui::Vec2::from(min_sz).min(available);
    let def = egui::Vec2::from(preferred).min(available).max(minimum);
    let pos = egui::Pos2::new(
        screen.center().x - def.x * 0.5,
        (screen.center().y - def.y * 0.5).max(screen.top() + 34.0),
    );
    egui::Window::new(title)
        .id(egui::Id::new(id))
        .open(open)
        .resizable(true)
        .collapsible(false)
        .fade_in(pal.animations)
        .fade_out(pal.animations)
        .default_pos(pos)
        .default_size(def)
        .min_size(minimum)
        .max_size(available)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(egui::Margin::same(0)),
        )
        .show(ctx, content);
}

// 偏好设置独立操作系统桌面窗口，支持跨屏拖拽并与主窗口实时联动
fn show_preferences_os_window(
    app: &mut SericApp,
    ctx: &egui::Context,
    screen: egui::Rect,
) {
    let lang = app.config.language;
    let vp_id = egui::ViewportId::from_hash_of("seric_preferences_os_window");
    let mut builder = egui::ViewportBuilder::default()
        .with_title(lang.text("丝线 · 偏好设置 (Preferences)", "Seric Preferences"))
        .with_inner_size([920.0, 620.0])
        .with_min_inner_size([680.0, 440.0])
        .with_resizable(true);
    if let Some(icon) = crate::load_app_icon() {
        builder = builder.with_icon(icon);
    }
    ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, class| {
        vp_ctx.set_zoom_factor(app.config.ui_scale.clamp(0.80, 1.50));
        theme::apply_theme_from_config(vp_ctx, &app.config);
        let live_pal = theme::palette();
        if class == egui::ViewportClass::Embedded {
            let mut open = app.panels.show_preferences_window;
            centered_tool_window(
                vp_ctx,
                screen,
                live_pal,
                "seric_prefs_popup",
                lang.text("偏好设置与快捷键", "Preferences"),
                &mut open,
                [900.0, 580.0],
                [660.0, 420.0],
                |ui| preferences::show_preferences_page(app, ui),
            );
            app.panels.show_preferences_window = open;
        } else {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(live_pal.bg_panel)
                        .inner_margin(egui::Margin::same(0)),
                )
                .show(vp_ctx, |ui| preferences::show_preferences_page(app, ui));
            theme::apply_theme_from_config(vp_ctx, &app.config);
            if vp_ctx.input(|i| i.viewport().close_requested()) {
                app.panels.show_preferences_window = false;
            }
        }
    });
}
