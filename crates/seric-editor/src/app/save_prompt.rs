//关闭或替换工程时，在主视口里完成保存决定。
use super::SericApp;
use crate::ui::{svg_icons::{self, SvgIcon}, theme};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2, ViewportCommand, ViewportId};

type ContinueAction = Box<dyn FnOnce(&mut SericApp, &egui::Context)>;

//保留发起请求时的文件、模板或操作，取消时直接释放。
pub(super) struct SavePrompt {
    next: ContinueAction,
    pub(super) error: Option<String>,
    focus_save: bool,
}

//点击遮罩不会作出选择。
enum Choice {
    Save,
    Proceed,
    Cancel,
}

impl SericApp {
    //工程没有更改时直接继续，已有提示时保留最早的请求。
    pub(crate) fn with_save_confirmation(
        &mut self, ctx: &egui::Context, next: impl FnOnce(&mut Self, &egui::Context) + 'static,
    ) {
        if self.save_prompt.is_some() { return; }
        if self.backup.pending.is_none() && !self.has_unsaved_changes() {
            next(self, ctx);
            return;
        }
        self.stop_audio_playback();
        self.save_prompt = Some(SavePrompt { next: Box::new(next), error: None, focus_save: true });
        ctx.memory_mut(|m| {
            m.close_popup();
            if let Some(id) = m.focused() { m.surrender_focus(id); }
        });
        //从偏好设置恢复备份时请求来自独立视口，提示仍由主窗口承载。
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    //在真实工程上判断是否有更改，练习副本不写回用户文件。
    fn with_exit_confirmation(
        &mut self, ctx: &egui::Context, next: impl FnOnce(&mut Self, &egui::Context) + 'static,
    ) {
        if self.tutorial.sandbox_backup.is_some() {
            crate::tutorial::exit_tutorial(self, ctx, true);
        }
        self.with_save_confirmation(ctx, next);
    }

    //系统关闭事件须在当帧拦截，用户确认后再发起一次关闭。
    pub(super) fn handle_close_request(&mut self, ctx: &egui::Context) {
        if self.exit_confirmed { return; }
        self.with_exit_confirmation(ctx, |app, _| app.exit_confirmed = true);
        if !self.exit_confirmed {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
    }

    //更新程序只在保存决定完成后启动，启动失败时继续保留当前工程。
    pub(crate) fn request_update_exit(&mut self, ctx: &egui::Context) {
        self.with_exit_confirmation(ctx, |app, _| match app.updater.apply_staged() {
            Ok(()) => app.exit_confirmed = true,
            Err(err) => {
                app.updater.phase = super::updater::UpdatePhase::Error(err.clone());
                app.updater.show_modal = true;
                app.status_message = err;
            }
        });
    }

    //保存完成且没有新修改，或用户明确选择不保存时，才执行原操作。
    pub(super) fn show_save_prompt(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(mut prompt) = self.save_prompt.take() else { return; };
        let saving = self.backup.pending.is_some();
        let ready = !saving && prompt.error.is_none() && !self.has_unsaved_changes();
        let choice = if ready { Some(Choice::Proceed) } else { prompt.show(self, ctx, saving) };
        match choice {
            Some(Choice::Proceed) => {
                (prompt.next)(self, ctx);
                ctx.request_repaint();
                return;
            }
            Some(Choice::Cancel) => {
                ctx.request_repaint();
                return;
            }
            Some(Choice::Save) => {
                let path = if let Some((path, _)) = &self.backup.file {
                    Some(path.clone())
                } else {
                    let picked = self.save_file_picker(false).set_parent(frame).save_file();
                    Self::reset_focus_after_dialog(ctx);
                    picked
                };
                if let Some(path) = path {
                    self.queue_save(Some(path), false);
                    prompt.error = self.backup.pending.is_none().then(|| self.status_message.clone());
                }
                prompt.focus_save = true;
                ctx.request_repaint();
            }
            None => {}
        }
        self.save_prompt = Some(prompt);
    }
}

impl SavePrompt {
    //在所有工作区、教程和浮窗之上绘制，按钮沿用编辑器的主题和键盘焦点。
    fn show(&mut self, app: &SericApp, ctx: &egui::Context, saving: bool) -> Option<Choice> {
        let pal = theme::palette();
        let lang = app.config.language;
        let name = app.backup.file.as_ref()
            .and_then(|(path, _)| path.file_name()?.to_str())
            .unwrap_or(&app.document.skeleton.name);
        let id = egui::Id::new("seric_unsaved_project");
        let area = egui::Modal::default_area(id).order(egui::Order::TOP).fade_in(false);
        let frame = egui::Frame::popup(&ctx.style())
            .fill(pal.bg_panel)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .inner_margin(egui::Margin::symmetric(20, 17))
            .corner_radius(6);
        let modal = egui::Modal::new(id)
            .area(area)
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(if pal.is_light { 72 } else { 138 }))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 72.0).clamp(220.0, 388.0));
                let title = if saving {
                    lang.text("正在保存工程…", "Saving project…")
                } else if self.error.is_some() {
                    lang.text("保存未完成", "Save failed")
                } else {
                    lang.text("要保存更改吗？", "Save changes?")
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    if saving {
                        ui.add(egui::Spinner::new().size(18.0).color(pal.accent_primary));
                    } else {
                        svg_icons::svg_inline(ui, SvgIcon::Save, 18.0, pal.accent_primary);
                    }
                    ui.heading(RichText::new(title).strong().color(pal.text_primary));
                });
                ui.add_space(9.0);
                let label = ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
                if let Some((path, _)) = &app.backup.file {
                    label.on_hover_text(path.display().to_string());
                } else {
                    label.on_hover_text(name);
                }
                if saving { return None; }
                if let Some(error) = &self.error {
                    egui::ScrollArea::vertical().max_height(84.0).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(error).color(pal.accent_warm)).wrap());
                    });
                } else {
                    ui.label(RichText::new(lang.text(
                        "离开后，未保存的更改将丢失。",
                        "Unsaved changes will be lost.",
                    )).color(pal.text_muted));
                }
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(7.0);
                let mut choice = None;
                ui.horizontal(|ui| {
                    let h = (28.0 * pal.button_scale).max(pal.font_size + 12.0);
                    let w = (ui.available_width() * 0.23).min(80.0);
                    let discard = egui::Button::new(lang.text("不保存", "Don't Save"))
                        .min_size(Vec2::new(w, h)).frame(false);
                    if ui.add(discard).clicked() { choice = Some(Choice::Proceed); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let save = ui.add(egui::Button::new(
                            RichText::new(lang.text("保存", "Save")).strong().color(pal.active_btn_fg),
                        ).fill(pal.active_btn_fill).min_size(Vec2::new(w, h)));
                        if self.focus_save && !ui.is_sizing_pass() {
                            save.request_focus();
                            self.focus_save = false;
                        }
                        if save.clicked() { choice = Some(Choice::Save); }
                        let cancel = egui::Button::new(lang.text("取消", "Cancel")).min_size(Vec2::new(w, h));
                        if ui.add(cancel).clicked() { choice = Some(Choice::Cancel); }
                    });
                });
                choice
            });
        if !saving && modal.is_top_modal && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            return Some(Choice::Cancel);
        }
        modal.inner
    }
}
