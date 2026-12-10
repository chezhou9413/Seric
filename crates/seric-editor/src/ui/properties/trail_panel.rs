// 动态刀光与丝带拖尾属性面板（预设切换、三段色渐变条、单骨/双挂点模式与时间轴关键帧）

use crate::config::i18n::Language;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::{shared_widgets, theme};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Vec2};
use seric_core::{
    Color, MAX_TRAIL_SUBDIVISIONS, TrailAttachment, TrailPreset, eval_trail_color,
};

// 拖尾面板延迟执行的动作
#[derive(Default)]
pub(super) struct TrailPanelActions {
    pub changed: bool,
    pub applied_preset: Option<TrailPreset>,
    pub key_active: Option<bool>,
    pub reset_sim: bool,
    pub presets_rect: Option<Rect>,
    pub key_buttons_rect: Option<Rect>,
    pub energy_arc_rect: Option<Rect>,
    pub start_rect: Option<Rect>,
    pub cut_rect: Option<Rect>,
}

// 传入拖尾面板的运行态上下文
pub(super) struct TrailPanelContext {
    pub live_points: u32,
    pub key_toggle_shortcut: String,
}

fn trail_preset_label(preset: TrailPreset, lang: Language) -> &'static str {
    match preset {
        TrailPreset::SwordSlash => lang.text("弯月刀光", "Sword Slash"),
        TrailPreset::SilkRibbon => lang.text("飘逸丝带", "Silk Ribbon"),
        TrailPreset::EnergyArc => lang.text("奥术弧光", "Energy Arc"),
        TrailPreset::CometFlame => lang.text("流星尾焰", "Comet Flame"),
    }
}

// 绘制带棋盘透明底纹的拖尾头→中→尾三段渐变实时预览条
fn draw_trail_gradient_bar(ui: &mut egui::Ui, tr: &TrailAttachment, lang: Language) {
    let width = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 16.0), egui::Sense::hover());
    let painter = ui.painter();
    let pal = theme::palette();

    let cell = 4.0_f32;
    let c_dark = if pal.is_light {
        Color32::from_rgb(206, 212, 222)
    } else {
        Color32::from_rgb(36, 40, 48)
    };
    let c_light = if pal.is_light {
        Color32::from_rgb(232, 236, 244)
    } else {
        Color32::from_rgb(56, 60, 70)
    };
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for r in 0..rows {
        for c in 0..cols {
            let min = Pos2::new(rect.left() + c as f32 * cell, rect.top() + r as f32 * cell);
            let max = Pos2::new((min.x + cell).min(rect.right()), (min.y + cell).min(rect.bottom()));
            painter.rect_filled(
                Rect::from_min_max(min, max),
                CornerRadius::ZERO,
                if (r + c) % 2 == 0 { c_dark } else { c_light },
            );
        }
    }

    let steps = 28usize;
    let step_w = rect.width() / steps as f32;
    for i in 0..steps {
        let u = (i as f32 + 0.5) / steps as f32;
        let c = eval_trail_color(tr, u);
        let col = Color32::from_rgba_unmultiplied(
            (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        );
        let x0 = rect.left() + i as f32 * step_w;
        let x1 = if i + 1 == steps { rect.right() } else { x0 + step_w + 0.5 };
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, rect.bottom())),
            CornerRadius::ZERO,
            col,
        );
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, pal.border_subtle),
        StrokeKind::Inside,
    );
    resp.on_hover_text(lang.text(
        "拖尾生命周期颜色与透明度预览（左 0% 头部 → 中 50% → 右 100% 尾端消散）",
        "Trail gradient preview from head (0%) to tail fade-out (100%)",
    ));
}

fn color_edit_core(ui: &mut egui::Ui, c: &mut Color) -> bool {
    let mut rgba = [
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ];
    let changed = ui.color_edit_button_srgba_unmultiplied(&mut rgba).changed();
    if changed {
        *c = Color::new(
            rgba[0] as f32 / 255.0,
            rgba[1] as f32 / 255.0,
            rgba[2] as f32 / 255.0,
            rgba[3] as f32 / 255.0,
        );
    }
    changed
}

// 渲染刀光与丝带拖尾的完整属性检查器
pub(super) fn show_trail_inspector(
    ui: &mut egui::Ui,
    tr: &mut TrailAttachment,
    tex_list: &[(u32, String)],
    lang: Language,
    undo: &mut shared_widgets::UndoCapture,
    ctx: TrailPanelContext,
) -> TrailPanelActions {
    let mut act = TrailPanelActions::default();
    let pal = theme::palette();
    let row_h = theme::form_row_height();
    let accent = Color32::from_rgb(76, 198, 255);

    // 1. 顶部主控卡：状态计数、2×2 预设、三段渐变色与时间轴关键帧
    theme::sub_panel(ui, lang.text("动态刀光与丝带拖尾 (Trail)", "Dynamic Ribbon & Trail"), true, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            svg_icons::svg_inline(ui, SvgIcon::Trail, 13.0, accent);
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    lang.text("样条段", "Segs"),
                    ctx.live_points
                ))
                .size(11.0)
                .strong()
                .color(if ctx.live_points > 0 { accent } else { pal.text_muted }),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Reset,
                    12.5,
                    pal.text_muted,
                    lang.text("清空场上拖尾残影", "Clear trail history"),
                )
                .clicked()
                {
                    act.reset_sim = true;
                }
            });
        });
        ui.add_space(4.0);

        let mut presets_rect: Option<Rect> = None;
        for chunk in TrailPreset::ALL.chunks(2) {
            theme::equal_columns_row(ui, 2, 5.0, |ui, ci, w| {
                let preset = chunk[ci];
                let r = theme::tidy_button(ui, trail_preset_label(preset, lang), w);
                if preset == TrailPreset::EnergyArc {
                    act.energy_arc_rect = Some(r.rect.intersect(ui.clip_rect()));
                }
                presets_rect = Some(presets_rect.map_or(r.rect, |acc| acc.union(r.rect)));
                if r.clicked() {
                    tr.apply_preset(preset);
                    act.applied_preset = Some(preset);
                    act.reset_sim = true;
                    act.changed |= undo.observe_discrete(true);
                }
            });
            ui.add_space(4.0);
        }
        act.presets_rect = presets_rect;

        draw_trail_gradient_bar(ui, tr, lang);
        ui.add_space(3.0);
        theme::equal_columns_row(ui, 3, 6.0, |ui, ci, _| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                match ci {
                    0 => {
                        ui.label(egui::RichText::new("0%").size(10.0).color(pal.text_muted));
                        if color_edit_core(ui, &mut tr.color_start) {
                            act.changed |= undo.observe_discrete(true);
                        }
                    }
                    1 => {
                        ui.label(egui::RichText::new("50%").size(10.0).color(pal.text_muted));
                        if color_edit_core(ui, &mut tr.color_mid) {
                            act.changed |= undo.observe_discrete(true);
                        }
                    }
                    _ => {
                        ui.label(egui::RichText::new("100%").size(10.0).color(pal.text_muted));
                        if color_edit_core(ui, &mut tr.color_end) {
                            act.changed |= undo.observe_discrete(true);
                        }
                    }
                }
            });
        });
        ui.add_space(3.0);
        let (rfi, rfo) = theme::form_pair_row(
            ui,
            lang.text("淡入", "FadeIn"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.fade_in).range(0.0..=0.49).speed(0.01).max_decimals(2)),
            lang.text("淡出", "FadeOut"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.fade_out).range(0.0..=0.85).speed(0.01).max_decimals(2)),
        );
        act.changed |= undo.observe_drag(&rfi) | undo.observe_drag(&rfo);

        ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            svg_icons::svg_inline(ui, SvgIcon::KeyAdd, 12.5, pal.accent_warm);
            ui.label(
                egui::RichText::new(lang.text("时间轴关键帧", "Timeline Keyframes"))
                    .size(11.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} {}",
                        ctx.key_toggle_shortcut,
                        lang.text("切换启停", "Toggle")
                    ))
                    .size(10.0)
                    .color(pal.text_muted),
                );
            });
        });
        ui.add_space(4.0);
        let mut key_rect: Option<Rect> = None;
        theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
            0 => {
                let r = theme::tidy_button(ui, lang.text("开启拖尾", "Start Trail"), w)
                    .on_hover_text(lang.text("在当前播放头插入关键帧：开始绘制拖尾弧面", "Insert keyframe: start emitting trail"));
                key_rect = Some(key_rect.map_or(r.rect, |acc| acc.union(r.rect)));
                act.start_rect = Some(r.rect.intersect(ui.clip_rect()));
                if r.clicked() {
                    act.key_active = Some(true);
                }
            }
            _ => {
                let r = theme::tidy_button(ui, lang.text("断开拖尾", "Cut Trail"), w)
                    .on_hover_text(lang.text("在当前播放头插入关键帧：停止绘制并自然淡出（下次开启不拉丝）", "Insert keyframe: stop and cleanly break trail"));
                key_rect = Some(key_rect.map_or(r.rect, |acc| acc.union(r.rect)));
                act.cut_rect = Some(r.rect.intersect(ui.clip_rect()));
                if r.clicked() {
                    act.key_active = Some(false);
                }
            }
        });
        act.key_buttons_rect = key_rect;
    });

    // 2. 形态、端点与平滑细分参数
    theme::sub_panel(ui, lang.text("形态与样条参数 (Shape & Spline)", "Shape & Spline"), true, |ui| {
        let btn_h = (22.0 * pal.button_scale).clamp(20.0, 28.0);
        theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| {
            let target_dual = ci == 0;
            let active = tr.dual_edge == target_dual;
            let fill = if active { pal.active_btn_fill } else { pal.bg_input };
            let fg = if active { pal.active_btn_fg } else { pal.text_primary };
            let lbl = if target_dual {
                lang.text("双挂点刀光 (A↔B)", "Blade Edge (A↔B)")
            } else {
                lang.text("单骨丝带", "Single Ribbon")
            };
            if ui
                .add_sized(
                    [w, btn_h],
                    egui::Button::new(egui::RichText::new(lbl).size(11.0).color(fg))
                        .fill(fill)
                        .corner_radius(CornerRadius::same(4)),
                )
                .clicked()
                && tr.dual_edge != target_dual
            {
                tr.dual_edge = target_dual;
                act.reset_sim = true;
                act.changed |= undo.observe_discrete(true);
            }
        });
        ui.add_space(4.0);

        if tr.dual_edge {
            let (rax, ray) = theme::axis_pair_drag_value(
                ui,
                lang.text("柄端 A", "Tip A"),
                &mut tr.tip_a.x,
                &mut tr.tip_a.y,
                0.5,
                "",
                theme::AXIS_X,
                theme::AXIS_Y,
            );
            let (rbx, rby) = theme::axis_pair_drag_value(
                ui,
                lang.text("刃尖 B", "Tip B"),
                &mut tr.tip_b.x,
                &mut tr.tip_b.y,
                0.5,
                "",
                theme::AXIS_X,
                theme::AXIS_Y,
            );
            act.changed |= undo.observe_drag(&rax)
                | undo.observe_drag(&ray)
                | undo.observe_drag(&rbx)
                | undo.observe_drag(&rby);
            ui.label(
                egui::RichText::new(lang.text(
                    "提示：可直接在视口拖动蓝/白发光柄 A、B 贴合剑刃两端",
                    "Tip: Drag glowing handles A & B directly onto blade endpoints in viewport",
                ))
                .size(10.0)
                .color(pal.text_muted),
            );
        } else {
            let (rax, ray) = theme::axis_pair_drag_value(
                ui,
                lang.text("挂点偏移", "Offset"),
                &mut tr.tip_a.x,
                &mut tr.tip_a.y,
                0.5,
                "",
                theme::AXIS_X,
                theme::AXIS_Y,
            );
            let (rws, rwe) = theme::form_pair_row(
                ui,
                lang.text("起点宽", "Start W"),
                |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.width_start).range(0.5..=240.0).speed(0.5)),
                lang.text("尾端宽", "End W"),
                |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.width_end).range(0.0..=240.0).speed(0.5)),
            );
            act.changed |= undo.observe_drag(&rax)
                | undo.observe_drag(&ray)
                | undo.observe_drag(&rws)
                | undo.observe_drag(&rwe);
        }

        ui.add_space(3.0);
        let (rl, rsub) = theme::form_pair_row(
            ui,
            lang.text("存活时长", "Life"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.lifetime).range(0.03..=3.0).speed(0.02).suffix("s")),
            lang.text("弧线细分", "Subdiv"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.subdivisions).range(1..=MAX_TRAIL_SUBDIVISIONS)),
        );
        act.changed |= undo.observe_drag(&rl) | undo.observe_drag(&rsub);
        ui.add_space(2.0);
        let (rms, pre_changed) = theme::form_pair_row(
            ui,
            lang.text("最小步长", "Min Step"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.min_step).range(0.5..=40.0).speed(0.25).suffix("px")),
            lang.text("循环预热", "Prewarm"),
            |ui, _| ui.checkbox(&mut tr.prewarm, lang.text("无缝", "Loop")).changed(),
        );
        act.changed |= undo.observe_drag(&rms) | undo.observe_discrete(pre_changed);
    });

    // 3. 贴图与默认开关（默认折叠）
    theme::sub_panel(ui, lang.text("贴图与 UV (Texture & UV)", "Texture & UV"), false, |ui| {
        let cur_tex_name = if tr.texture_id == 0 {
            lang.text("无（内置柔边高亮带）", "None (Procedural Soft Trail)").to_string()
        } else {
            tex_list
                .iter()
                .find(|(id, _)| *id == tr.texture_id)
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| format!("#{}", tr.texture_id))
        };
        let mut next_tex = tr.texture_id;
        theme::form_combo(ui, "trail_tex_combo", lang.text("拖尾贴图", "Texture"), cur_tex_name, |ui| {
            ui.selectable_value(&mut next_tex, 0, lang.text("无（内置柔边高亮带）", "None (Procedural Soft Trail)"));
            for (tid, tname) in tex_list {
                ui.selectable_value(&mut next_tex, *tid, tname);
            }
        });
        if next_tex != tr.texture_id {
            tr.texture_id = next_tex;
            act.changed |= undo.observe_discrete(true);
        }
        let (ru, en_ch) = theme::form_pair_row(
            ui,
            lang.text("UV 平铺", "UV Tile"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut tr.uv_tile).range(0.1..=16.0).speed(0.1).max_decimals(2)),
            lang.text("默认开启", "Enabled"),
            |ui, _| ui.checkbox(&mut tr.enabled, "").changed(),
        );
        act.changed |= undo.observe_drag(&ru) | undo.observe_discrete(en_ch);
    });

    act
}
