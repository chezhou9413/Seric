// 交互教程实时浮层（焦点聚光灯、内嵌动画示范、可拖动步骤引导卡、鼓励横幅与礼花）

use crate::config::i18n::localized;
use super::text::{lesson_text, shortcut};
use super::demo_stage::show_demo_stage;
use super::engine::{
    advance_tutorial_step, exit_tutorial, is_window_maximized_or_fullscreen, next_chapter_id,
    reset_current_sandbox, start_chapter_now,
};
use super::focus::paint_tutorial_focus;
use crate::app::SericApp;
use crate::ui::svg_icons::{SvgIcon, svg_chip_btn, svg_inline};
use crate::ui::theme;
use eframe::egui::{
    self, Color32, CornerRadius, Id, LayerId, Margin, Order, Pos2, Rect, RichText, Stroke,
    StrokeKind, Vec2,
};
use seric_plugin_api::{TutorialDemo, TutorialGoal};

// 绘制教程前景元素：顶层礼花、鼓励横幅、焦点模式遮罩与可拖动步骤引导卡
pub fn show_tutorial_overlays(app: &mut SericApp, ctx: &egui::Context) {
    // 1. 礼花粒子始终绘于最顶层（纯视觉层，不阻挡任何点击）
    app.tutorial.confetti.paint(ctx);

    // 2. 顶部鼓励横幅（适配亮/暗主题，不阻挡鼠标）
    if let Some((msg, ttl)) = &app.tutorial.cheer_banner {
        paint_cheer_banner(ctx, localized(msg), *ttl);
    }

    // 打开教程目录或迎新弹窗时暂隐步骤卡与聚光灯，避免双层弹窗打架
    if app.tutorial.show_hub || app.tutorial.show_onboarding_modal {
        app.tutorial.step_card_rect = None;
        return;
    }

    // 3. 进入教程前若窗口未全屏/最大化，先弹出醒目全屏提醒，全屏后再正式开始
    if let Some(ch_id) = app.tutorial.pending_fullscreen_chapter.clone() {
        app.tutorial.step_card_rect = None;
        if is_window_maximized_or_fullscreen(ctx) {
            start_chapter_now(app, ctx, &ch_id);
        } else if app.tutorial.pending_fullscreen_wait_sec > 0.0 {
            ctx.request_repaint();
            return;
        } else {
            show_fullscreen_prompt(app, ctx, &ch_id);
            return;
        }
    }


    // 4. 活跃教程的步骤引导卡（默认停靠画布左下偏上，避开右侧大纲/属性区与左侧工具栏）
    let Some(snapshot) = app.tutorial.active.as_ref().map(|a| {
        (
            a.chapter.id.as_str(),
            a.chapter.title.as_str(),
            a.chapter.complete_cheer.as_str(),
            a.step_index,
            a.chapter.steps.len(),
            a.chapter.steps.get(a.step_index),
            a.completed,
            a.hint_expanded,
            app.tutorial.sandbox_backup.is_some(),
            app.tutorial.focus_mode,
            app.tutorial.show_demo_anim,
            app.tutorial.card_collapsed,
        )
    }) else {
        app.tutorial.step_card_rect = None;
        return;
    };

    let (
        ch_id,
        ch_title,
        complete_cheer,
        step_idx,
        total_steps,
        cur_step,
        completed,
        mut hint_open,
        has_backup,
        mut focus_mode,
        mut show_demo_anim,
        mut card_collapsed,
    ) = snapshot;
    let pal = theme::palette();
    let next_id = completed.then(|| next_chapter_id(app, ch_id)).flatten();
    let viewport_rect = app.tutorial.frame_targets.get("viewport_canvas").copied();
    let focus = super::focus::current_focus(app);
    let avoid_target = focus.as_ref().map(|f| f.rect);

    let mut do_next = false;
    let mut do_skip = false;
    let mut do_reset = false;
    let mut do_open_hub = false;
    let mut do_exit_restore = false;
    let mut do_exit_keep = false;
    let mut do_next_chapter: Option<String> = None;

    let mut card_user_dragged = app.tutorial.card_user_dragged;
    let win_resp = super::card::show(ctx, completed, viewport_rect, avoid_target, card_collapsed, &mut card_user_dragged, |ui| {
            // 顶部状态、折叠开关与关闭栏（可拖动卡片避免遮挡任何工作区按钮）
            ui.horizontal(|ui| {
                let badge_col = if has_backup {
                    Color32::from_rgb(72, 188, 158)
                } else {
                    pal.accent_primary
                };
                let badge_txt = if card_collapsed {
                    localized("教程引导（拖动可移）")
                } else if has_backup {
                    localized("沙箱练习中 · 可拖动")
                } else {
                    localized("教程引导中 · 可拖动")
                };
                ui.label(RichText::new(badge_txt).size(10.5).color(badge_col));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text(localized("中途退出教程并还原原工程"))
                        .clicked()
                    {
                        do_exit_restore = true;
                    }
                    if ui
                        .small_button(if card_collapsed { "▸" } else { "▾" })
                        .on_hover_text(if card_collapsed {
                            localized("展开教程卡片")
                        } else {
                            localized("收起为迷你条，露出完整画布")
                        })
                        .clicked()
                    {
                        card_collapsed = !card_collapsed;
                    }
                    ui.label(
                        RichText::new(format!("{} {}/{}", localized("步骤"), (step_idx + 1).min(total_steps), total_steps))
                            .monospace()
                            .size(11.0)
                            .color(pal.accent_warm),
                    );
                });
            });

            if card_collapsed {
                return;
            }

            // 独立一行显示章节标题（允许换行，绝不和步骤计数重合）
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                svg_inline(
                    ui,
                    if completed { SvgIcon::Check } else { SvgIcon::Help },
                    14.0,
                    if completed {
                        Color32::from_rgb(76, 198, 142)
                    } else {
                        pal.accent_warm
                    },
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(localized(&ch_title))
                            .strong()
                            .size(12.5)
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
            });

            // 分段进度条
            ui.add_space(6.0);
            let (dots_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), egui::Sense::hover());
            if total_steps > 0 {
                let gap = 4.0;
                let seg_w = ((dots_rect.width() - gap * (total_steps.saturating_sub(1) as f32)) / total_steps as f32).max(6.0);
                for i in 0..total_steps {
                    let x0 = dots_rect.left() + i as f32 * (seg_w + gap);
                    let r = Rect::from_min_size(Pos2::new(x0, dots_rect.top()), Vec2::new(seg_w, 5.0));
                    let col = if completed || i < step_idx {
                        Color32::from_rgb(76, 198, 142)
                    } else if i == step_idx {
                        pal.accent_warm
                    } else {
                        pal.border_subtle
                    };
                    ui.painter().rect_filled(r, CornerRadius::same(2), col);
                }
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            if completed {
                ui.label(
                    RichText::new(localized("本章完成"))
                        .strong()
                        .size(15.0)
                        .color(theme::ink_color(Color32::from_rgb(76, 198, 142))),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(RichText::new(localized(&complete_cheer)).size(12.5).color(pal.text_primary))
                        .wrap(),
                );
                ui.add_space(12.0);
                if let Some(nid) = next_id {
                    let fg = if pal.is_light { Color32::WHITE } else { Color32::from_rgb(18, 22, 28) };
                    let btn = egui::Button::new(RichText::new(localized("进入下一章")).strong().size(13.0).color(fg))
                        .fill(pal.accent_warm)
                        .corner_radius(CornerRadius::same(6));
                    if ui.add_sized([ui.available_width(), 30.0], btn).clicked() {
                        do_next_chapter = Some(nid);
                    }
                    ui.add_space(6.0);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    if ui.button(localized("章节目录")).clicked() {
                        do_open_hub = true;
                    }
                    if has_backup {
                        if ui.button(localized("留在沙箱继续试")).clicked() {
                            do_exit_keep = true;
                        }
                        if ui.button(localized("退出并还原")).clicked() {
                            do_exit_restore = true;
                        }
                    } else if ui.button(localized("结束教程")).clicked() {
                        do_exit_restore = true;
                    }
                });
            } else if let Some(step) = cur_step {
                let keycap = step.shortcut.as_deref().map(|s| shortcut(&app.config.keymap, s));
                ui.add(
                    egui::Label::new(
                        RichText::new(localized(&step.title))
                            .strong()
                            .size(13.5)
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(lesson_text(&app.config.keymap, &step.instruction).as_ref())
                            .size(12.5)
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );

                //收尾卡只需确认，省去没有对应手势的示范。
                let has_demo = step.demo.is_some() || !matches!(step.goal, TutorialGoal::ClickNext);
                //焦点聚光灯与动画示范快捷切换条
                let has_focus = step.highlight_target.is_some();
                if has_demo || has_focus {
                    ui.add_space(7.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        if has_focus && svg_chip_btn(
                            ui,
                            SvgIcon::Crosshair,
                            pal.accent_warm,
                            if focus_mode { localized("焦点模式：开") } else { localized("焦点模式：关") },
                            focus_mode,
                            pal.accent_warm,
                            localized("开关焦点模式：用聚光灯框出这一步要点的位置，其余区域柔和压暗"),
                        )
                        .clicked()
                        {
                            focus_mode = !focus_mode;
                        }
                        if has_demo && svg_chip_btn(
                            ui,
                            SvgIcon::Film,
                            pal.accent_primary,
                            if show_demo_anim { localized("动画示范：开") } else { localized("动画示范：关") },
                            show_demo_anim,
                            pal.accent_primary,
                            localized("显示或收起这一步的动态操作示范"),
                        )
                        .clicked()
                        {
                            show_demo_anim = !show_demo_anim;
                        }
                    });
                }

                // 步骤内嵌微型动画示范小剧场
                if has_demo && show_demo_anim {
                    ui.add_space(6.0);
                    let demo = step.demo.unwrap_or_else(|| TutorialDemo::infer(&step.goal));
                    show_demo_stage(ui, demo, keycap.as_deref());
                }

                // 快捷键提示键帽
                if let Some(sc) = keycap.as_deref() {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        svg_inline(ui, SvgIcon::Keyboard, 13.0, pal.accent_warm);
                        ui.label(RichText::new(localized("快捷键：")).size(11.5).color(pal.text_muted));
                        draw_keycap(ui, sc, pal.accent_warm);
                    });
                }

                // 可展开提示
                if let Some(hint) = &step.hint {
                    ui.add_space(6.0);
                    let toggle_lbl = if hint_open { localized("▾ 收起提示") } else { localized("▸ 需要一点提示？") };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(toggle_lbl).size(11.5).color(pal.accent_primary))
                                .frame(false),
                        )
                        .clicked()
                    {
                        hint_open = !hint_open;
                    }
                    if hint_open {
                        egui::Frame::new()
                            .fill(pal.bg_panel)
                            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(9, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(RichText::new(lesson_text(&app.config.keymap, hint).as_ref()).size(11.5).color(pal.text_muted))
                                        .wrap(),
                                );
                            });
                    }
                }

                ui.add_space(10.0);
                if matches!(step.goal, TutorialGoal::ClickNext) {
                    let fg = if pal.is_light { Color32::WHITE } else { Color32::from_rgb(18, 22, 28) };
                    let btn = egui::Button::new(RichText::new(localized("知道了，下一步")).strong().size(12.5).color(fg))
                        .fill(pal.accent_warm)
                        .corner_radius(CornerRadius::same(6));
                    if ui.add_sized([ui.available_width(), 28.0], btn).clicked() {
                        do_next = true;
                    }
                } else {
                    ui.horizontal(|ui| {
                        let t = ctx.input(|i| i.time) as f32;
                        let pulse = ((t * 3.8).sin() * 0.5 + 0.5) * 150.0 + 100.0;
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            dot.center(),
                            3.5,
                            Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), pulse as u8),
                        );
                        ui.label(
                            RichText::new(localized("在界面中完成这一步即可自动推进"))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                        ctx.request_repaint();
                    });
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui.small_button(localized("跳过")).clicked() {
                        do_skip = true;
                    }
                    if ui.small_button(localized("重置沙箱")).on_hover_text(localized("恢复本课初始沙箱状态")).clicked() {
                        do_reset = true;
                    }
                    if ui.small_button(localized("换一章")).clicked() {
                        do_open_hub = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(RichText::new(localized("退出")).color(Color32::from_rgb(225, 108, 108)))
                            .on_hover_text(localized("中途退出教程并还原原工程"))
                            .clicked()
                        {
                            do_exit_restore = true;
                        }
                    });
                });
            }
        });

    if let Some(inner) = win_resp {
        app.tutorial.step_card_rect = Some(inner.rect);
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        paint_tutorial_focus(app, ctx, dt, inner.layer_id, focus);
    }

    app.tutorial.focus_mode = focus_mode;
    app.tutorial.show_demo_anim = show_demo_anim;
    app.tutorial.card_collapsed = card_collapsed;
    app.tutorial.card_user_dragged = card_user_dragged;
    if let Some(act) = app.tutorial.active.as_mut() {
        act.hint_expanded = hint_open;
    }

    if do_next {
        advance_tutorial_step(app, ctx, false);
    } else if do_skip {
        advance_tutorial_step(app, ctx, true);
    } else if do_reset {
        reset_current_sandbox(app, ctx);
    } else if do_open_hub {
        app.tutorial.show_hub = true;
    } else if do_exit_restore {
        exit_tutorial(app, ctx, true);
    } else if do_exit_keep {
        exit_tutorial(app, ctx, false);
    } else if let Some(nid) = do_next_chapter {
        super::engine::start_chapter(app, ctx, &nid);
    }
}

fn draw_keycap(ui: &mut egui::Ui, key: &str, accent: Color32) {
    let font = egui::FontId::monospace(11.5);
    let galley = ui.painter().layout_no_wrap(key.to_string(), font, accent);
    let sz = Vec2::new(galley.size().x + 14.0, galley.size().y + 6.0);
    let (rect, _) = ui.allocate_exact_size(sz, egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(5),
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24),
    );
    ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, accent), StrokeKind::Inside);
    ui.painter().galley(rect.min + Vec2::new(7.0, 3.0), galley, accent);
}

// 进入教程前若窗口尚未全屏或最大化，弹出居中提醒，全屏后再正式进入沙箱
fn show_fullscreen_prompt(app: &mut SericApp, ctx: &egui::Context, chapter_id: &str) {
    let pal = theme::palette();
    let screen = ctx.screen_rect();
    let ch_title = app
        .tutorial
        .catalog
        .iter()
        .find(|c| c.chapter.id == chapter_id)
        .map(|c| localized(&c.chapter.title).to_owned())
        .unwrap_or_default();

    let scrim = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("seric_tut_fs_scrim")));
    let alpha = if pal.is_light { 100 } else { 150 };
    scrim.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(10, 14, 20, alpha));

    let mut do_maximize = false;
    let mut do_fullscreen = false;
    let mut do_continue_windowed = false;
    let mut do_cancel = false;
    let dialog_w = (screen.width() - 48.0).clamp(300.0, 440.0);

    egui::Window::new(localized("建议全屏后再开始教程"))
        .id(Id::new("seric_tut_fullscreen_prompt"))
        .order(Order::Tooltip)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .min_width(dialog_w)
        .max_width(dialog_w)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.5_f32, pal.accent_warm))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(dialog_w - 36.0);
            ui.horizontal(|ui| {
                svg_inline(ui, SvgIcon::FitView, 20.0, pal.accent_warm);
                ui.label(
                    RichText::new(localized("建议先全屏或最大化窗口再开始教程"))
                        .size(15.0)
                        .strong()
                        .color(pal.text_primary),
                );
            });
            if !ch_title.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("{}：{ch_title}", localized("即将开始")))
                        .size(12.0)
                        .color(pal.accent_primary),
                );
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(localized(
                    "当前窗口尚未全屏或最大化，画布、大纲、右侧属性栏、底部时间轴与教程卡片可能会显示不全或相互遮挡。请先全屏/最大化，或点下方按钮一键展开后自动开始。",
                ))
                .size(12.5)
                .color(pal.text_muted),
            );
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(localized("最大化窗口并开始"))
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(pal.accent_primary)
                        .min_size(Vec2::new(140.0, 32.0)),
                    )
                    .clicked()
                {
                    do_maximize = true;
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(localized("全屏模式并开始"))
                                .color(pal.text_primary),
                        )
                        .min_size(Vec2::new(120.0, 32.0)),
                    )
                    .clicked()
                {
                    do_fullscreen = true;
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(localized("取消")).color(pal.text_muted),
                        )
                        .min_size(Vec2::new(64.0, 32.0)),
                    )
                    .clicked()
                {
                    do_cancel = true;
                }
            });
            ui.add_space(6.0);
            if ui
                .small_button(
                    RichText::new(localized("仍以当前窗口尺寸开始"))
                        .size(11.0)
                        .color(pal.text_muted),
                )
                .clicked()
            {
                do_continue_windowed = true;
            }
        });

    if do_maximize {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        app.tutorial.pending_fullscreen_wait_sec = 0.35;
        ctx.request_repaint();
    } else if do_fullscreen {
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        app.tutorial.pending_fullscreen_wait_sec = 0.35;
        ctx.request_repaint();
    } else if do_continue_windowed {
        start_chapter_now(app, ctx, chapter_id);
    } else if do_cancel {
        app.tutorial.pending_fullscreen_chapter = None;
        app.tutorial.pending_fullscreen_wait_sec = 0.0;
        app.tutorial.show_hub = true;
    }
}

fn paint_cheer_banner(ctx: &egui::Context, msg: &str, ttl: f32) {
    let pal = theme::palette();
    let screen = ctx.screen_rect();
    let alpha = (ttl.clamp(0.0, 0.55) / 0.55 * 255.0) as u8;
    let painter = ctx.layer_painter(LayerId::new(Order::Debug, Id::new("seric_cheer_banner")));
    let font = egui::FontId::proportional(14.0);
    let text_col = Color32::from_rgba_unmultiplied(
        pal.text_primary.r(),
        pal.text_primary.g(),
        pal.text_primary.b(),
        alpha,
    );
    let max_w = (screen.width() - 96.0).clamp(260.0, 560.0);
    let galley = painter.layout(msg.to_string(), font, text_col, max_w);
    let pad = Vec2::new(22.0, 10.0);
    let sz = galley.size() + pad * 2.0;
    let lift = (0.55 - ttl.min(0.55)) * 20.0;
    let center = Pos2::new(screen.center().x, screen.top() + 72.0 - lift);
    let rect = Rect::from_center_size(center, sz);
    let bg = pal.bg_elevated;
    painter.rect_filled(
        rect,
        CornerRadius::same(16),
        Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), (alpha as f32 * 0.95) as u8),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(16),
        Stroke::new(
            1.4_f32,
            Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), alpha),
        ),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, text_col);
}
