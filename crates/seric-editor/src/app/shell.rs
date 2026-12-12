// 编辑器主窗口壳层：eframe 帧调度、停靠面板布局与全部悬浮/独立弹窗统筹

use super::{AppScreen, EditorMode, SericApp};
use crate::pages::{
    diagnostics_ui, export_page, preferences, project_manager, start_page, texture_packer_ui,
    updater_ui,
};
use crate::plugins;
use crate::tutorial;
use crate::ui::{
    blend_pad_panel, curve_editor, dock_layout, find_replace_window, lipsync_window,
    metrics_window, preview_window, retarget_window, state_machine_window, theme, topbar,
};
use eframe::egui::{self, Stroke};

impl eframe::App for SericApp {
    //先处理关闭和写盘结果，保存提示最后绘制。
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // 首帧渲染后由 eframe 先显示窗口，紧接着在 handle_viewport_output 中干净地执行 SW_MAXIMIZE 铺满全屏
        let startup_max_key = egui::Id::new("seric_startup_maximize_sent");
        if !ctx.data(|d| d.get_temp::<bool>(startup_max_key).unwrap_or(false)) {
            ctx.data_mut(|d| d.insert_temp(startup_max_key, true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            ctx.request_repaint();
        }
        ctx.set_zoom_factor(self.config.ui_scale.clamp(0.80, 1.50));
        theme::apply_theme_from_config(ctx, &self.config);
        if !self.poll_save(false) && let Some(prompt) = self.save_prompt.as_mut() {
            prompt.error = Some(self.status_message.clone());
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.handle_close_request(ctx);
        }
        if self.exit_confirmed { return; }
        if self.save_prompt.is_none() { self.poll_plugin_action(ctx); }
        export_page::poll_export(self, false);
        if let Some(msg) = self.updater.poll(&self.config.skipped_update_version) {
            self.status_message = msg;
        }
        if self.backup.pending.is_some() || self.pending_export.is_some() || self.updater.is_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        self.tutorial.begin_frame();
        let pal = theme::palette();

        if !self.panels.show_preferences_window {
            self.capturing_shortcut = None;
        }
        let frame_dt = ctx.input(|i| i.stable_dt).min(0.05);
        if self.save_prompt.is_none() {
            super::backup::tick_auto_backup(self, ctx);
            super::asset_watch::tick_texture_hot_reload(self, ctx);
            tutorial::tick_tutorial(self, ctx, frame_dt);
            if self.panels.screen == AppScreen::Editor && ctx.output(|o| o.num_completed_passes == 0) {
                let playback_dt = frame_dt * self.document.dopesheet.playback_speed.clamp(0.1, 4.0);
                state_machine_window::step_state_machine_playtest(self, ctx, playback_dt);
                advance_editor_frame(self, ctx, frame_dt);
            }
        }

        //视口工具会直接读取原始按键和鼠标，绘制底层时暂存这些输入，避免穿透。
        let modal_input = self.save_prompt.is_some().then(|| ctx.input_mut(|i| {
            use std::mem::take;
            (take(&mut i.events), take(&mut i.keys_down), take(&mut i.pointer),
                take(&mut i.smooth_scroll_delta), take(&mut i.raw_scroll_delta))
        }));

        topbar::show_topbar(self, ctx);
        topbar::show_statusbar(self, ctx);

        if self.panels.screen == AppScreen::Start {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.bg_panel))
                .show(ctx, |ui| start_page::show_start_page(self, ui));
        } else {
            show_editor_dock_layout(self, ctx, pal);
        }
        show_popup_windows(self, ctx);
        if let Some(input) = modal_input {
            ctx.input_mut(|i| {
                (i.events, i.keys_down, i.pointer, i.smooth_scroll_delta, i.raw_scroll_delta) = input;
            });
        }
        if self.save_prompt.is_none() && !self.exit_confirmed { self.handle_shortcuts(ctx); }
        self.show_save_prompt(ctx, frame);
        if self.exit_confirmed { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.poll_save(true);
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
        if !app.panels.state_machine_playtest && app.document.instance.playback_finished() {
            app.document.playing = false;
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
    } else if app.physics.live_physics_preview && app.has_active_physics() {
        app.sync_audio_playback();
        app.tick_secondary_skeletons(dt);
        if app.view.particle_solo_preview && app.has_active_particles() {
            app.document.instance.particle_preview_time_offset =
                (app.document.instance.particle_preview_time_offset + dt.clamp(0.0, 0.1)) % 3600.0;
        }
        // 暂停态下保持物理实时解算，方便拖拽骨骼或调风力时直观观察
        app.refresh_pose_with_dt(dt);
        ctx.request_repaint();
    } else if app.view.particle_solo_preview && app.has_active_particles() {
        app.sync_audio_playback();
        // 冻结骨骼与时间轴，原地独立试播世界与局部空间粒子
        app.document.instance.step_particles_preview(&app.document.skeleton, dt);
        app.rebuild_render_data();
        ctx.request_repaint();
    } else {
        app.sync_audio_playback();
        if !app.scene.secondary.is_empty() {
            app.tick_secondary_skeletons(0.0);
        }
    }
}

// 渲染 Blender 风格可自由拆分、合并与拖拽停靠的主工作区
fn show_editor_dock_layout(app: &mut SericApp, ctx: &egui::Context, pal: theme::LivePalette) {
    dock_layout::show_dock_workspace(app, ctx, pal);
}

// 统一渲染全部可拖动、可缩放的独立与悬浮工具窗口
fn show_popup_windows(app: &mut SericApp, ctx: &egui::Context) {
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

    if app.panels.show_lipsync_window {
        let mut open = app.panels.show_lipsync_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_lipsync_popup",
            lang.text("音频自动口型", "Audio Auto Lip-Sync"),
            &mut open,
            [680.0, 520.0],
            [520.0, 400.0],
            |ui| lipsync_window::show_lipsync_window(app, ui),
        );
        let still_open = open && app.panels.show_lipsync_window;
        if !still_open {
            app.document.playing = false;
            app.stop_audio_playback();
        }
        app.panels.show_lipsync_window = still_open;
    }

    if app.panels.show_preview_window {
        let mut open = app.panels.show_preview_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_multitrack_preview_popup",
            lang.text("多轨道动作混合预览 (Preview)", "Multi-Track Mix Preview"),
            &mut open,
            [520.0, 520.0],
            [400.0, 340.0],
            |ui| preview_window::show_preview_window(app, ui),
        );
        app.panels.show_preview_window = open;
    }

    if app.panels.show_metrics_window {
        let mut open = app.panels.show_metrics_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_metrics_popup",
            lang.text("性能指标与过绘统计 (Metrics)", "Performance Metrics & Overdraw"),
            &mut open,
            [440.0, 360.0],
            [360.0, 280.0],
            |ui| metrics_window::show_metrics_window(app, ui),
        );
        app.panels.show_metrics_window = open;
    }

    if app.panels.show_find_replace_window {
        let mut open = app.panels.show_find_replace_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_find_replace_popup",
            lang.text("批量查找替换与皮肤换皮", "Find & Replace / Skin Remap"),
            &mut open,
            [560.0, 480.0],
            [440.0, 340.0],
            |ui| find_replace_window::show_find_replace_window(app, ui),
        );
        app.panels.show_find_replace_window = open;
    }

    if app.panels.show_blend_pad_window {
        let mut open = app.panels.show_blend_pad_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_blend_pad_popup",
            lang.text("2.5D 二维姿态混合盘 (Blend Pad)", "2.5D Pose Blend Pad"),
            &mut open,
            [360.0, 520.0],
            [300.0, 380.0],
            |ui| blend_pad_panel::show_blend_pad_window(app, ui),
        );
        app.panels.show_blend_pad_window = open;
    }

    if app.panels.show_state_machine_window {
        let mut open = app.panels.show_state_machine_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_state_machine_popup",
            lang.text("动画状态机与试玩台 (State Machine)", "State Machine & Playtest"),
            &mut open,
            [860.0, 560.0],
            [620.0, 400.0],
            |ui| state_machine_window::show_state_machine_window(app, ui),
        );
        if !open && app.panels.state_machine_playtest {
            state_machine_window::stop_state_machine_playtest(app);
        }
        app.panels.show_state_machine_window = open;
    }

    if app.panels.show_retarget_window {
        let mut open = app.panels.show_retarget_window;
        centered_tool_window(
            ctx,
            screen,
            pal,
            "seric_retarget_popup",
            lang.text("跨骨架动作重定向 (Animation Retargeting)", "Cross-Skeleton Retargeting"),
            &mut open,
            [740.0, 520.0],
            [560.0, 380.0],
            |ui| retarget_window::show_retarget_window(app, ui),
        );
        app.panels.show_retarget_window = open;
    }

    plugins::ui_runtime::show_plugin_floating_windows(app, ctx);
    updater_ui::show_update_window(app, ctx);
    crate::pages::onboarding::show_onboarding_wizard(app, ctx);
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
                .show(vp_ctx, |ui| {
                    if app.save_prompt.is_some() { ui.disable(); }
                    preferences::show_preferences_page(app, ui);
                });
            theme::apply_theme_from_config(vp_ctx, &app.config);
            if vp_ctx.input(|i| i.viewport().close_requested()) {
                app.panels.show_preferences_window = false;
            }
        }
    });
}
