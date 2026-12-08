// 首次启动沉浸式引导向导：精确居中实底分栏、动效进场、丝线步骤进度条与条款确认提交

mod stage;
mod steps;

use crate::app::{AppScreen, SericApp};
use crate::config::dock::DockPreset;
use crate::tutorial::engine::start_chapter;
use crate::ui::theme::{self, LivePalette};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Margin, Order, Pos2, Rect, RichText, Sense,
    Stroke, Vec2,
};

const STEP_COUNT: usize = 4;

// 引导完成后的启程去向
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnboardingLaunch {
    #[default]
    StartLessonOne,
    OpenTutorialHub,
    EnterWorkspace,
}

// 首次引导向导的运行时动效与表单状态
#[derive(Debug, Clone)]
pub struct OnboardingState {
    pub step: usize,
    pub selected_dock: DockPreset,
    pub launch: OnboardingLaunch,
    pub terms_checked: bool,
    pub show_mit_raw: bool,
    pub reopened_from_menu: bool,
    clock: f32,
    entrance: f32,
    step_transition: f32,
    step_dir: f32,
    rail_progress: f32,
    seal_bloom: f32,
    colors: stage::StageColors,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            step: 0,
            selected_dock: DockPreset::ClassicRight,
            launch: OnboardingLaunch::StartLessonOne,
            terms_checked: false,
            show_mit_raw: false,
            reopened_from_menu: false,
            clock: 0.0,
            entrance: 0.0,
            step_transition: 1.0,
            step_dir: 1.0,
            rail_progress: 0.0,
            seal_bloom: 0.0,
            colors: stage::StageColors::default(),
        }
    }
}

impl OnboardingState {
    // 打开向导并重置进场动效（从菜单重新打开时默认预勾已同意状态）
    pub fn open(&mut self, already_accepted: bool, from_menu: bool) {
        self.step = 0;
        self.terms_checked = already_accepted;
        self.reopened_from_menu = from_menu;
        self.show_mit_raw = false;
        self.launch = if from_menu {
            OnboardingLaunch::EnterWorkspace
        } else {
            OnboardingLaunch::StartLessonOne
        };
        self.entrance = 0.0;
        self.step_transition = 1.0;
        self.step_dir = 1.0;
        self.rail_progress = 0.0;
        self.seal_bloom = if already_accepted { 1.0 } else { 0.0 };
    }

    fn goto_step(&mut self, next: usize) {
        let clamped = next.min(STEP_COUNT - 1);
        if clamped != self.step {
            self.step_dir = if clamped > self.step { 1.0 } else { -1.0 };
            self.step = clamped;
            self.step_transition = 0.0;
        }
    }

    // 推进所有平滑过渡动画，关闭动效偏好时保持静止省电
    fn tick(&mut self, ctx: &egui::Context, pal: &LivePalette, viewport_gray: u8, dt: f32, animate: bool) {
        self.colors.update(pal, viewport_gray, dt, animate);
        if !animate {
            self.entrance = 1.0;
            self.step_transition = 1.0;
            self.rail_progress = self.step as f32;
            self.seal_bloom = if self.terms_checked { 1.0 } else { 0.0 };
            return;
        }
        self.clock += dt;
        self.entrance = (self.entrance + dt * 2.8).min(1.0);
        self.step_transition = (self.step_transition + dt * 4.4).min(1.0);
        self.rail_progress += (self.step as f32 - self.rail_progress) * (dt * 10.0).min(1.0);
        let seal_target = if self.terms_checked { 1.0 } else { 0.0 };
        self.seal_bloom += (seal_target - self.seal_bloom) * (dt * 7.5).min(1.0);
        ctx.request_repaint();
    }
}

// 绘制首次进入引导向导（按全屏视口精确居中定位、实底零透字、底部操作栏固定不裁切）
pub fn show_onboarding_wizard(app: &mut SericApp, ctx: &egui::Context) {
    if !app.tutorial.show_onboarding_modal {
        return;
    }

    let pal = theme::palette();
    let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
    let animate = app.config.enable_animations;
    let vp_gray = app.config.viewport_bg_gray;
    app.onboarding.tick(ctx, &pal, vp_gray, dt, animate);

    let entrance_ease = 1.0 - (1.0 - app.onboarding.entrance).powi(3);
    paint_backdrop(ctx, &pal, entrance_ease);

    let modal_id = Id::new("seric_onboarding_modal");
    ctx.memory_mut(|m| m.set_modal_layer(egui::LayerId::new(Order::Tooltip, modal_id)));

    let screen = ctx.screen_rect();
    let margin = Vec2::new(48.0, 40.0);
    let max_size = (screen.size() - margin).max(Vec2::new(420.0, 360.0));
    let win_w = (screen.width() * 0.80).clamp(960.0, 1180.0).min(max_size.x);
    let win_h = (screen.height() * 0.82).clamp(620.0, 740.0).min(max_size.y);
    let y_offset = (1.0 - entrance_ease) * 16.0;
    let panel_rect = Rect::from_center_size(
        screen.center() + Vec2::new(0.0, y_offset),
        Vec2::new(win_w, win_h),
    );

    let mut dirty = false;
    let mut action_finish = false;
    let mut action_dismiss_reopen = false;
    let mut action_quit = false;

    egui::Area::new(modal_id)
        .order(Order::Tooltip)
        .fixed_pos(panel_rect.min)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(pal.bg_subpanel)
                .stroke(Stroke::new(1.2_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::ZERO)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 18],
                    blur: 44,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(
                        0,
                        0,
                        0,
                        if pal.is_light { 72 } else { 205 },
                    ),
                })
                .show(ui, |ui| {
                    // 先显式占满整张面板尺寸，确保背景与阴影严格贴合全尺寸不塌缩
                    let (full_rect, _) =
                        ui.allocate_exact_size(Vec2::new(win_w, win_h), Sense::hover());

                    let show_stage = win_w >= 760.0;
                    let stage_w = if show_stage {
                        (win_w * 0.40).clamp(340.0, 456.0)
                    } else {
                        0.0
                    };

                    if show_stage {
                        let stage_rect = Rect::from_min_size(
                            full_rect.min,
                            Vec2::new(stage_w, full_rect.height()),
                        );
                        stage::paint_hero_stage(ui, stage_rect, app, &app.onboarding);
                    }

                    let right_outer = Rect::from_min_max(
                        Pos2::new(full_rect.left() + stage_w, full_rect.top()),
                        full_rect.max,
                    );
                    let right_rect = right_outer.shrink2(Vec2::new(34.0, 26.0));

                    // 显式切分顶部丝线步进条、中部可滚动作业区、底部固定操作栏，杜绝裁切与重叠
                    let rail_h = 40.0_f32;
                    let footer_h = 56.0_f32;
                    let rail_rect = Rect::from_min_size(
                        right_rect.min,
                        Vec2::new(right_rect.width(), rail_h),
                    );
                    let footer_rect = Rect::from_min_max(
                        Pos2::new(right_rect.left(), right_rect.bottom() - footer_h),
                        right_rect.max,
                    );
                    let body_rect = Rect::from_min_max(
                        Pos2::new(right_rect.left(), rail_rect.bottom() + 14.0),
                        Pos2::new(right_rect.right(), footer_rect.top() - 12.0),
                    );

                    // 1) 顶部丝线步骤导航栏
                    let mut rail_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rail_rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    if let Some(clicked_step) = show_step_rail(&mut rail_ui, app, &pal) {
                        app.onboarding.goto_step(clicked_step);
                    }

                    // 2) 中部内容区（仅在步骤切换时轻微水平滑入并裁剪在 body_rect 内）
                    let slide_ease = 1.0 - (1.0 - app.onboarding.step_transition).powi(3);
                    let slide_dx = (1.0 - slide_ease) * 20.0 * app.onboarding.step_dir;
                    let shifted_body = body_rect.translate(Vec2::new(slide_dx, 0.0));
                    let mut body_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(shifted_body)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    body_ui.set_clip_rect(body_rect);

                    let mut state = app.onboarding.clone();
                    egui::ScrollArea::vertical()
                        .id_salt(("onboarding_step_body", state.step))
                        .max_height(body_rect.height().max(120.0))
                        .auto_shrink([false, false])
                        .show(&mut body_ui, |ui| {
                            ui.set_width((body_rect.width() - 10.0).max(200.0));
                            match state.step {
                                0 => steps::show_welcome_step(app, ui, &pal),
                                1 => dirty |= steps::show_style_step(app, &mut state, ui, &pal),
                                2 => dirty |= steps::show_prefs_step(app, ui, &pal),
                                _ => steps::show_terms_step(app, &mut state, ui, &pal),
                            }
                            ui.add_space(10.0);
                        });
                    app.onboarding = state;

                    // 3) 底部固定导航与提交操作栏
                    ui.painter().line_segment(
                        [
                            Pos2::new(footer_rect.left(), footer_rect.top()),
                            Pos2::new(footer_rect.right(), footer_rect.top()),
                        ],
                        Stroke::new(1.0_f32, pal.border_subtle),
                    );
                    let footer_inner = Rect::from_min_max(
                        Pos2::new(footer_rect.left(), footer_rect.top() + 14.0),
                        footer_rect.max,
                    );
                    let mut footer_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(footer_inner)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );

                    let lang = app.config.language;
                    let step = app.onboarding.step;
                    let can_enter = app.onboarding.terms_checked;
                    let reopened = app.onboarding.reopened_from_menu && app.config.terms_accepted;

                    if step > 0 {
                        let prev_btn = egui::Button::new(RichText::new(lang.text("上一步", "Back")).size(13.0))
                            .fill(pal.bg_panel)
                            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                            .corner_radius(CornerRadius::same(8));
                        if footer_ui.add_sized([92.0, 36.0], prev_btn).clicked() {
                            app.onboarding.goto_step(step - 1);
                        }
                    } else if reopened {
                        let close_btn = egui::Button::new(
                            RichText::new(lang.text("返回编辑器", "Return to Editor"))
                                .size(12.5)
                                .color(pal.text_muted),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .corner_radius(CornerRadius::same(8));
                        if footer_ui.add_sized([102.0, 36.0], close_btn).clicked() {
                            action_dismiss_reopen = true;
                        }
                    } else {
                        let quit_btn = egui::Button::new(
                            RichText::new(lang.text("暂不进入并退出", "Exit"))
                                .size(12.5)
                                .color(pal.text_muted),
                        )
                        .fill(Color32::TRANSPARENT)
                        .frame(false);
                        if footer_ui.add_sized([106.0, 36.0], quit_btn).clicked() {
                            action_quit = true;
                        }
                    }

                    footer_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let primary_fg = if pal.is_light {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(18, 20, 26)
                        };
                        if step < STEP_COUNT - 1 {
                            let next_lbl = if step == 0 {
                                lang.text("开始布置工作台", "Customize Studio")
                            } else {
                                lang.text("下一步", "Continue")
                            };
                            let next_btn = egui::Button::new(
                                RichText::new(next_lbl).strong().size(13.5).color(primary_fg),
                            )
                            .fill(pal.accent_warm)
                            .corner_radius(CornerRadius::same(8));
                            if ui.add_sized([148.0, 36.0], next_btn).clicked() {
                                app.onboarding.goto_step(step + 1);
                            }
                        } else {
                            let finish_lbl = if reopened {
                                lang.text("保存并返回工作室", "Save & Return")
                            } else {
                                lang.text("同意条款并进入丝线", "Agree & Enter Seric")
                            };
                            let finish_fill = if can_enter { pal.accent_warm } else { pal.bg_elevated };
                            let finish_fg = if can_enter { primary_fg } else { pal.text_muted };
                            let finish_btn = egui::Button::new(
                                RichText::new(finish_lbl).strong().size(13.5).color(finish_fg),
                            )
                            .fill(finish_fill)
                            .corner_radius(CornerRadius::same(8));
                            let resp = ui.add_enabled_ui(can_enter, |ui| {
                                ui.add_sized([184.0, 36.0], finish_btn)
                            });
                            if resp.inner.clicked() {
                                action_finish = true;
                            }
                            if !can_enter {
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(lang.text("请先勾选同意条款", "Accept terms first"))
                                        .size(12.0)
                                        .color(pal.text_muted),
                                );
                            }
                        }
                    });
                });
        });

    if dirty {
        app.save_config();
    }

    if action_quit {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    } else if action_dismiss_reopen {
        app.tutorial.show_onboarding_modal = false;
        app.save_config();
    } else if action_finish && app.onboarding.terms_checked {
        app.config.onboarding_seen = true;
        app.config.terms_accepted = true;
        app.save_config();
        app.tutorial.show_onboarding_modal = false;
        if !app.onboarding.reopened_from_menu {
            match app.onboarding.launch {
                OnboardingLaunch::StartLessonOne => {
                    if let Some(first_id) = app.tutorial.catalog.first().map(|c| c.chapter.id.clone()) {
                        start_chapter(app, ctx, &first_id);
                    } else {
                        app.tutorial.show_hub = true;
                    }
                }
                OnboardingLaunch::OpenTutorialHub => {
                    app.tutorial.show_hub = true;
                }
                OnboardingLaunch::EnterWorkspace => {
                    app.panels.screen = if app.config.start_on_welcome {
                        AppScreen::Start
                    } else {
                        AppScreen::Editor
                    };
                }
            }
        }
    }
}

fn paint_backdrop(ctx: &egui::Context, pal: &LivePalette, alpha_scale: f32) {
    let screen = ctx.screen_rect();
    let max_alpha = if pal.is_light { 164.0 } else { 216.0 };
    let a = (max_alpha * alpha_scale).round().clamp(0.0, 255.0) as u8;
    let fill = if pal.is_light {
        Color32::from_rgba_unmultiplied(24, 30, 42, a)
    } else {
        Color32::from_rgba_unmultiplied(8, 10, 15, a)
    };
    egui::Area::new(Id::new("seric_onboarding_scrim"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0.0, fill);
        });
}

// 顶部可点击的丝线步骤轨道（连线随当前步平滑延展）
fn show_step_rail(ui: &mut egui::Ui, app: &SericApp, pal: &LivePalette) -> Option<usize> {
    let lang = app.config.language;
    let titles = [
        lang.text("欢迎", "Welcome"),
        lang.text("样式与配色", "Style & Color"),
        lang.text("引导设置", "Setup"),
        lang.text("服务条款", "Terms"),
    ];
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
    let painter = ui.painter();
    let pad = 34.0_f32;
    let span = (rect.width() - pad * 2.0).max(140.0);
    let y_line = rect.top() + 11.0;

    let x0 = rect.left() + pad;
    let x_end = x0 + span;
    painter.line_segment(
        [Pos2::new(x0, y_line), Pos2::new(x_end, y_line)],
        Stroke::new(1.6_f32, pal.border_subtle),
    );
    let frac = (app.onboarding.rail_progress / (STEP_COUNT - 1) as f32).clamp(0.0, 1.0);
    painter.line_segment(
        [Pos2::new(x0, y_line), Pos2::new(x0 + span * frac, y_line)],
        Stroke::new(2.2_f32, pal.accent_warm),
    );

    let mut clicked = None;
    for (idx, label) in titles.iter().enumerate() {
        let u = idx as f32 / (STEP_COUNT - 1) as f32;
        let cx = x0 + span * u;
        let hit = Rect::from_center_size(Pos2::new(cx, rect.center().y), Vec2::new(94.0, 38.0));
        let resp = ui.interact(hit, Id::new(("onboarding_step_node", idx)), Sense::click());
        if resp.clicked() {
            clicked = Some(idx);
        }

        let is_cur = idx == app.onboarding.step;
        let is_done = idx < app.onboarding.step;
        let dot_r = if is_cur { 6.0 } else { 4.5 };
        let dot_fill = if is_cur {
            pal.accent_warm
        } else if is_done {
            pal.accent_primary
        } else {
            pal.bg_subpanel
        };
        let dot_stroke = if is_cur {
            pal.accent_warm
        } else if is_done || resp.hovered() {
            pal.accent_primary
        } else {
            pal.border_subtle
        };
        if is_cur {
            painter.circle_filled(
                Pos2::new(cx, y_line),
                11.0,
                Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), 36),
            );
        }
        painter.circle_filled(Pos2::new(cx, y_line), dot_r, dot_fill);
        painter.circle_stroke(Pos2::new(cx, y_line), dot_r, Stroke::new(1.5_f32, dot_stroke));

        let text_col = if is_cur {
            pal.text_primary
        } else if is_done || resp.hovered() {
            pal.accent_primary
        } else {
            pal.text_muted
        };
        painter.text(
            Pos2::new(cx, rect.bottom() - 6.0),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(if is_cur { 12.2 } else { 11.5 }),
            text_col,
        );
    }
    clicked
}
