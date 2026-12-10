// 粒子发射器属性面板（实时统计、原地试播、三段色渐变条、距离发射、涡旋扰动与严格对齐的模块化网格）

use crate::config::i18n::Language;
use crate::ui::svg_icons::SvgIcon;
use crate::ui::{shared_widgets, svg_icons, theme};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Vec2};
use seric_core::{
    Color, MAX_PARTICLES_LIMIT, ParticleAttachment, ParticleEmitterShape,
    ParticlePreset, ParticleSoftShape, SequenceConfig, eval_particle_color,
};

// 粒子面板触发的延迟动作（避免在附件可变借用期间再次借用 SericApp）
#[derive(Default)]
pub(super) struct ParticlePanelActions {
    pub changed: bool,
    pub applied_preset: Option<ParticlePreset>,
    pub key_rate: Option<f32>,
    pub key_burst: Option<u32>,
    pub reset_sim: bool,
    pub presets_rect: Option<Rect>,
    pub key_buttons_rect: Option<Rect>,
    pub glow_dust_rect: Option<Rect>,
    pub stop_rect: Option<Rect>,
    pub burst_rect: Option<Rect>,
}

// 传入粒子面板的实时运行态上下文（与附件借用分离）
pub(super) struct ParticlePanelContext<'a> {
    pub live_count: u32,
    pub playing: bool,
    pub solo_preview: &'a mut bool,
    pub quick_burst: &'a mut u32,
    pub key_toggle_shortcut: String,
    pub key_burst_shortcut: String,
}

pub(super) fn preset_label(preset: ParticlePreset, lang: Language) -> &'static str {
    match preset {
        ParticlePreset::Sparks => lang.text("火星", "Sparks"),
        ParticlePreset::GlowDust => lang.text("光尘", "Glow Dust"),
        ParticlePreset::Smoke => lang.text("烟雾", "Smoke"),
        ParticlePreset::Petals => lang.text("飘瓣", "Petals"),
        ParticlePreset::BurstRing => lang.text("爆发环", "Burst Ring"),
        ParticlePreset::MagicTrail => lang.text("魔法拖尾", "Magic Trail"),
    }
}

// 绘制带透明棋盘底纹的粒子生命周期三段色 + 淡入淡出实时渐变预览条
fn draw_particle_gradient_bar(ui: &mut egui::Ui, ptl: &ParticleAttachment, lang: Language) {
    let width = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 18.0), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let pal = theme::palette();

    let cell = 6.0_f32;
    let c_a = if pal.is_light { Color32::from_rgb(218, 222, 228) } else { Color32::from_rgb(46, 50, 58) };
    let c_b = if pal.is_light { Color32::from_rgb(192, 198, 206) } else { Color32::from_rgb(32, 36, 44) };
    painter.rect_filled(rect, CornerRadius::same(3), c_a);
    let cols = (rect.width() / cell).ceil() as usize;
    let rows = (rect.height() / cell).ceil() as usize;
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 1 {
                let x0 = rect.left() + c as f32 * cell;
                let y0 = rect.top() + r as f32 * cell;
                let tile = Rect::from_min_max(
                    Pos2::new(x0, y0),
                    Pos2::new((x0 + cell).min(rect.right()), (y0 + cell).min(rect.bottom())),
                );
                painter.rect_filled(tile, CornerRadius::ZERO, c_b);
            }
        }
    }

    let steps = 36usize;
    let seg_w = rect.width() / steps as f32;
    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let col = eval_particle_color(ptl, t, Color::WHITE);
        let c32 = Color32::from_rgba_unmultiplied(
            (col.r.clamp(0.0, 1.0) * 255.0) as u8,
            (col.g.clamp(0.0, 1.0) * 255.0) as u8,
            (col.b.clamp(0.0, 1.0) * 255.0) as u8,
            (col.a.clamp(0.0, 1.0) * 255.0) as u8,
        );
        let x0 = rect.left() + i as f32 * seg_w;
        let x1 = (x0 + seg_w + 0.5).min(rect.right());
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, rect.bottom())),
            CornerRadius::ZERO,
            c32,
        );
    }

    let mid_x = rect.center().x;
    painter.line_segment(
        [Pos2::new(mid_x, rect.top() + 1.0), Pos2::new(mid_x, rect.bottom() - 1.0)],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
    );
    if ptl.fade_in > 0.01 {
        let fx = rect.left() + rect.width() * ptl.fade_in.clamp(0.0, 0.49);
        painter.line_segment(
            [Pos2::new(fx, rect.bottom() - 5.0), Pos2::new(fx, rect.bottom())],
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 224, 128, 190)),
        );
    }
    if ptl.fade_out > 0.01 {
        let fx = rect.right() - rect.width() * ptl.fade_out.clamp(0.0, 0.49);
        painter.line_segment(
            [Pos2::new(fx, rect.bottom() - 5.0), Pos2::new(fx, rect.bottom())],
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 224, 128, 190)),
        );
    }
    painter.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0_f32, pal.border_dark), StrokeKind::Inside);

    resp.on_hover_text(lang.text(
        "粒子从出生 (0%) → 中期 (50%) → 消亡 (100%) 的色彩与淡入/淡出预览",
        "Color and fade-in/out preview across particle lifetime (0% -> 50% -> 100%)",
    ));
}

// 渲染粒子发射器模块化参数编辑区（全部采用定宽左标签与等宽网格，杜绝锯齿拥挤）
pub(super) fn show_particle_inspector(
    ui: &mut egui::Ui,
    ptl: &mut ParticleAttachment,
    tex_list: &[(u32, String)],
    lang: Language,
    undo: &mut shared_widgets::UndoCapture,
    ctx: ParticlePanelContext<'_>,
) -> ParticlePanelActions {
    let mut act = ParticlePanelActions::default();
    let pal = theme::palette();
    let row_h = theme::form_row_height();

    // 1. 顶部核心控制卡：活跃状态条、3×2 等宽预设网格、三段色渐变条与 2 行对齐 K 帧条
    theme::sub_panel(ui, lang.text("内置粒子发射器 (Particle)", "Particle Emitter"), true, |ui| {
        let max_n = ptl.max_particles.clamp(1, MAX_PARTICLES_LIMIT);
        ui.horizontal(|ui| {
            let near_cap = ctx.live_count >= max_n.saturating_sub(max_n / 10).max(1);
            let cnt_col = if near_cap { Color32::from_rgb(255, 168, 72) } else { pal.text_primary };
            ui.label(
                egui::RichText::new(format!("{}: {} / {}", lang.text("活跃", "Live"), ctx.live_count, max_n))
                    .size(11.0)
                    .strong()
                    .color(cnt_col),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if theme::tidy_button(ui, lang.text("重置", "Reset"), 44.0).clicked() {
                    act.reset_sim = true;
                }
                if !ctx.playing {
                    let solo = *ctx.solo_preview;
                    if svg_icons::svg_chip_btn(
                        ui,
                        if solo { SvgIcon::Pause } else { SvgIcon::Play },
                        Color32::from_rgb(255, 168, 76),
                        if solo { lang.text("暂停试播", "Pause") } else { lang.text("原地试播", "Preview") },
                        solo,
                        Color32::from_rgb(218, 120, 42),
                        lang.text("暂停状态下原地连续预览粒子流动，不推进时间轴与骨骼动作", "Preview particles in place"),
                    )
                    .clicked()
                    {
                        *ctx.solo_preview = !solo;
                    }
                }
            });
        });

        ui.add_space(4.0);
        ui.label(egui::RichText::new(lang.text("风格预设", "Presets")).size(10.0).color(pal.text_muted));
        let mut presets_union: Option<Rect> = None;
        for row_presets in ParticlePreset::ALL.chunks(3) {
            let r = theme::equal_columns_row(ui, 3, 5.0, |ui, ci, w| {
                let Some(&preset) = row_presets.get(ci) else { return };
                let button = theme::tidy_button(ui, preset_label(preset, lang), w);
                if preset == ParticlePreset::GlowDust {
                    act.glow_dust_rect = Some(button.rect.intersect(ui.clip_rect()));
                }
                if button.clicked() {
                    let keep_name = ptl.name.clone();
                    let keep_x = ptl.x;
                    let keep_y = ptl.y;
                    let keep_rot = ptl.rotation;
                    *ptl = ParticleAttachment::from_preset(keep_name, preset);
                    ptl.x = keep_x;
                    ptl.y = keep_y;
                    ptl.rotation = keep_rot;
                    undo.observe_discrete(true);
                    act.applied_preset = Some(preset);
                    act.reset_sim = true;
                    act.changed = true;
                }
            });
            presets_union = Some(match presets_union {
                Some(prev) => prev.union(r.rect),
                None => r.rect,
            });
            ui.add_space(4.0);
        }
        if let Some(pr) = presets_union
            && ui.is_rect_visible(pr)
        {
            act.presets_rect = Some(pr);
        }

        draw_particle_gradient_bar(ui, ptl, lang);
        ui.add_space(3.0);
        // 三段颜色严格按 3 等分对齐在渐变条 0% / 50% / 100% 下方
        theme::equal_columns_row(ui, 3, 6.0, |ui, ci, _| {
            let (lbl, col_ref) = match ci {
                0 => (lang.text("初色", "Start"), &mut ptl.color_start),
                1 => (lang.text("中色", "Mid"), &mut ptl.color_mid),
                _ => (lang.text("终色", "End"), &mut ptl.color_end),
            };
            ui.label(egui::RichText::new(lbl).size(10.5).color(pal.text_muted));
            let mut rgba = [col_ref.r, col_ref.g, col_ref.b, col_ref.a];
            let resp = ui.color_edit_button_rgba_unmultiplied(&mut rgba);
            if undo.observe_color(ui, &resp) {
                *col_ref = Color::new(rgba[0], rgba[1], rgba[2], rgba[3]);
                act.changed = true;
            }
        });
        ui.add_space(3.0);
        let (rfi, rfo) = theme::form_pair_row(
            ui,
            lang.text("淡入", "FadeIn"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.fade_in).range(0.0..=0.49).speed(0.01).max_decimals(2)),
            lang.text("淡出", "FadeOut"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.fade_out).range(0.0..=0.49).speed(0.01).max_decimals(2)),
        );
        act.changed |= undo.observe_drag(&rfi) | undo.observe_drag(&rfo);

        ui.separator();
        let key_hint = format!(
            "{} {} · {} {}",
            ctx.key_toggle_shortcut,
            lang.text("启停", "Toggle"),
            ctx.key_burst_shortcut,
            lang.text("爆发", "Burst"),
        );
        let hdr = ui.horizontal(|ui| {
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
                    egui::RichText::new(&key_hint)
                        .size(10.0)
                        .color(pal.text_muted),
                )
                .on_hover_text(lang.text(
                    "在动画模式下选中本粒子发射器可直接按快捷键在当前播放头插入关键帧",
                    "Use shortcuts in Animate mode while this particle slot is selected",
                ));
            });
        });
        ui.add_space(4.0);
        let on_tip = format!(
            "{} ({})",
            lang.text("在当前播放头插入关键帧：粒子发射倍率设为 100%", "Insert keyframe at playhead: set emit rate to 100%"),
            ctx.key_toggle_shortcut,
        );
        let off_tip = format!(
            "{} ({})",
            lang.text("在当前播放头插入关键帧：粒子发射倍率设为 0%（已有粒子自然消散）", "Insert keyframe at playhead: set emit rate to 0%"),
            ctx.key_toggle_shortcut,
        );
        let burst_tip = format!(
            "{} ({})",
            lang.text("在当前播放头插入一次指定颗数的瞬时爆发关键帧", "Insert an instant particle burst keyframe at playhead"),
            ctx.key_burst_shortcut,
        );
        let kr1 = theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
            0 => {
                if theme::tidy_button(ui, lang.text("开启发射 (100%)", "Emit On (100%)"), w)
                    .on_hover_text(&on_tip)
                    .clicked()
                {
                    act.key_rate = Some(1.0);
                }
            }
            _ => {
                let button = theme::tidy_button(ui, lang.text("停止发射 (0%)", "Emit Off (0%)"), w).on_hover_text(&off_tip);
                act.stop_rect = Some(button.rect.intersect(ui.clip_rect()));
                if button.clicked() {
                    act.key_rate = Some(0.0);
                }
            }
        });
        ui.add_space(4.0);
        *ctx.quick_burst = (*ctx.quick_burst).clamp(1, max_n);
        let kr2 = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let count_w = 64.0_f32;
            let btn_w = (ui.available_width() - count_w - 6.0).max(60.0);
            let button = theme::tidy_button(ui, lang.text("插入瞬时爆发", "Insert Burst"), btn_w).on_hover_text(&burst_tip);
            act.burst_rect = Some(button.rect.intersect(ui.clip_rect()));
            if button.clicked() {
                act.key_burst = Some(*ctx.quick_burst);
            }
            ui.add_sized(
                [count_w, (22.0 * pal.button_scale).clamp(20.0, 28.0)],
                egui::DragValue::new(ctx.quick_burst).range(1..=max_n).speed(1.0).suffix(lang.text("颗", "")),
            );
        });
        let kr_union = hdr.response.rect.union(kr1.rect).union(kr2.response.rect);
        if ui.is_rect_visible(kr_union) {
            act.key_buttons_rect = Some(kr_union);
        }
    });

    // 2. 发射区域与速率（统一双列与左定宽标签）
    theme::sub_panel(ui, lang.text("发射与形状 (Emission & Shape)", "Emission & Shape"), true, |ui| {
        theme::equal_columns_row(ui, 2, 6.0, |ui, ci, _| match ci {
            0 => {
                if ui
                    .checkbox(&mut ptl.world_space, lang.text("世界空间拖尾", "World Trail"))
                    .on_hover_text(lang.text(
                        "开启后粒子留在世界坐标形成移动拖尾并支持按距离发射；关闭则纯解析局部跟随骨骼",
                        "Leave world-space trails and support distance emission",
                    ))
                    .changed()
                {
                    act.reset_sim = true;
                    act.changed |= undo.observe_discrete(true);
                }
            }
            _ => {
                if ui
                    .checkbox(&mut ptl.prewarm, lang.text("循环预热", "Prewarm"))
                    .on_hover_text(lang.text("首帧即铺满稳定粒子，待机循环首尾无缝衔接", "Pre-fill steady state for seamless looping"))
                    .changed()
                {
                    act.reset_sim = true;
                    act.changed |= undo.observe_discrete(true);
                }
            }
        });
        ui.add_space(3.0);

        let (rr, rd) = theme::form_pair_row(
            ui,
            lang.text("速率", "Rate"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.emit_rate).range(0.0..=600.0).speed(0.5).suffix("/s")),
            lang.text("移动密度", "Over Dist"),
            |ui, w| {
                ui.add_sized(
                    [w, row_h],
                    egui::DragValue::new(&mut ptl.emit_over_distance)
                        .range(0.0..=2.0)
                        .speed(0.01)
                        .max_decimals(2)
                        .suffix("/px"),
                )
                .on_hover_text(lang.text(
                    "按发射器世界位移距离追加发射（需开启世界空间）：静止不堆积，挥剑越快越密集",
                    "Emit per pixel moved (world space): dense on fast swings, clean when idle",
                ))
            },
        );
        act.changed |= undo.observe_drag(&rr) | undo.observe_drag(&rd);
        ui.add_space(2.0);
        let (rb, rm) = theme::form_pair_row(
            ui,
            lang.text("初爆", "Burst"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.burst_count).range(0..=MAX_PARTICLES_LIMIT)),
            lang.text("上限", "Max"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.max_particles).range(1..=MAX_PARTICLES_LIMIT)),
        );
        act.changed |= undo.observe_drag(&rb) | undo.observe_drag(&rm);
        ui.add_space(3.0);

        let shape_idx = match ptl.shape {
            ParticleEmitterShape::Point => 0u8,
            ParticleEmitterShape::Circle { .. } => 1,
            ParticleEmitterShape::Ring { .. } => 2,
            ParticleEmitterShape::Line { .. } => 3,
            ParticleEmitterShape::Box { .. } => 4,
        };
        let shape_name = |idx: u8| match idx {
            1 => lang.text("圆形区域", "Circle"),
            2 => lang.text("圆环边缘", "Ring"),
            3 => lang.text("线段发射", "Line"),
            4 => lang.text("矩形区域", "Box"),
            _ => lang.text("单点发射", "Point"),
        };
        let mut next_shape = shape_idx;
        theme::form_combo(ui, "ptl_emit_shape", lang.text("发射形状", "Shape"), shape_name(shape_idx), |ui| {
            for idx in 0..=4u8 {
                ui.selectable_value(&mut next_shape, idx, shape_name(idx));
            }
        });
        if next_shape != shape_idx {
            ptl.shape = match next_shape {
                1 => ParticleEmitterShape::Circle { radius: 24.0 },
                2 => ParticleEmitterShape::Ring { radius: 28.0 },
                3 => ParticleEmitterShape::Line { half_length: 60.0 },
                4 => ParticleEmitterShape::Box { half_width: 48.0, half_height: 24.0 },
                _ => ParticleEmitterShape::Point,
            };
            act.changed |= undo.observe_discrete(true);
        }
        match &mut ptl.shape {
            ParticleEmitterShape::Point => {}
            ParticleEmitterShape::Circle { radius } | ParticleEmitterShape::Ring { radius } => {
                theme::form_row(ui, lang.text("半径", "Radius"), |ui, w| {
                    let r = ui.add_sized([w, row_h], egui::DragValue::new(radius).range(0.0..=600.0).speed(1.0));
                    act.changed |= undo.observe_drag(&r);
                });
            }
            ParticleEmitterShape::Line { half_length } => {
                theme::form_row(ui, lang.text("半长", "Half Len"), |ui, w| {
                    let r = ui.add_sized([w, row_h], egui::DragValue::new(half_length).range(0.0..=600.0).speed(1.0));
                    act.changed |= undo.observe_drag(&r);
                });
            }
            ParticleEmitterShape::Box { half_width, half_height } => {
                let (rw, rh) = theme::form_pair_row(
                    ui,
                    lang.text("半宽", "Half W"),
                    |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(half_width).range(0.0..=600.0).speed(1.0)),
                    lang.text("半高", "Half H"),
                    |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(half_height).range(0.0..=600.0).speed(1.0)),
                );
                act.changed |= undo.observe_drag(&rw) | undo.observe_drag(&rh);
            }
        }

        let (rx, ry) = theme::axis_pair_drag_value(
            ui,
            lang.text("偏移", "Offset"),
            &mut ptl.x,
            &mut ptl.y,
            0.5,
            "",
            theme::AXIS_X,
            theme::AXIS_Y,
        );
        let rrot = theme::axis_drag_value(ui, lang.text("旋转", "Rot"), theme::AXIS_ROT, &mut ptl.rotation, 1.0, "°");
        act.changed |= undo.observe_drag(&rx) | undo.observe_drag(&ry) | undo.observe_drag(&rrot);
    });

    // 3. 运动学、重力与轻量涡旋扰动（默认折叠保持面板清爽）
    theme::sub_panel(ui, lang.text("运动、力学与扰动 (Motion & Noise)", "Motion & Noise"), false, |ui| {
        let (rl, rlv) = theme::form_pair_row(
            ui,
            lang.text("寿命", "Life"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.lifetime).range(0.05..=20.0).speed(0.05).suffix("s")),
            lang.text("随机 ±", "Var ±"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.lifetime_var).range(0.0..=0.9).speed(0.02).max_decimals(2)),
        );
        act.changed |= undo.observe_drag(&rl) | undo.observe_drag(&rlv);
        ui.add_space(2.0);
        let (rs, rsv) = theme::form_pair_row(
            ui,
            lang.text("初速", "Speed"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.speed).range(0.0..=1500.0).speed(2.0)),
            lang.text("随机 ±", "Var ±"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.speed_var).range(0.0..=0.95).speed(0.02).max_decimals(2)),
        );
        act.changed |= undo.observe_drag(&rs) | undo.observe_drag(&rsv);
        ui.add_space(2.0);
        let (ra, rsp) = theme::form_pair_row(
            ui,
            lang.text("发射角", "Angle"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.angle_deg).speed(1.0).suffix("°")),
            lang.text("张角", "Spread"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.spread_deg).range(0.0..=360.0).speed(1.0).suffix("°")),
        );
        act.changed |= undo.observe_drag(&ra) | undo.observe_drag(&rsp);
        ui.add_space(2.0);
        let (rgx, rgy) = theme::axis_pair_drag_value(
            ui,
            lang.text("重力", "Grav"),
            &mut ptl.gravity_x,
            &mut ptl.gravity_y,
            2.0,
            "",
            theme::AXIS_X,
            theme::AXIS_Y,
        );
        act.changed |= undo.observe_drag(&rgx) | undo.observe_drag(&rgy);
        ui.add_space(2.0);
        let (rdrag, al_changed) = theme::form_pair_row(
            ui,
            lang.text("阻尼", "Drag"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.drag).range(0.0..=12.0).speed(0.05).max_decimals(2)),
            lang.text("朝向", "Align"),
            |ui, _| ui.checkbox(&mut ptl.align_to_velocity, lang.text("随速度", "Vel")).changed(),
        );
        act.changed |= undo.observe_drag(&rdrag) | undo.observe_discrete(al_changed);
        ui.add_space(2.0);
        let (rn, rnf) = theme::form_pair_row(
            ui,
            lang.text("扰动", "Noise"),
            |ui, w| {
                ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.noise_strength).range(0.0..=400.0).speed(1.5))
                    .on_hover_text(lang.text("为花瓣、萤火虫、轻烟叠加自然柔和的正弦摆动（0 关闭）", "Organic harmonic swirl turbulence (0 = off)"))
            },
            lang.text("频率", "Freq"),
            |ui, w| {
                ui.add_sized(
                    [w, row_h],
                    egui::DragValue::new(&mut ptl.noise_frequency).range(0.1..=12.0).speed(0.05).max_decimals(2).suffix("Hz"),
                )
            },
        );
        act.changed |= undo.observe_drag(&rn) | undo.observe_drag(&rnf);
    });

    // 4. 外观贴图、尺寸、自旋与序列帧（默认折叠按需展开）
    theme::sub_panel(ui, lang.text("外观、尺寸与序列帧 (Visual & Size)", "Visual & Size"), false, |ui| {
        let cur_tex_name = if ptl.texture_id == 0 {
            lang.text("无（内置程序化发光）", "None (Procedural Glow)").to_string()
        } else {
            tex_list
                .iter()
                .find(|(id, _)| *id == ptl.texture_id)
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| format!("#{}", ptl.texture_id))
        };
        theme::form_combo(ui, "ptl_sprite_tex", lang.text("粒子贴图", "Sprite"), cur_tex_name, |ui| {
            if ui.selectable_value(&mut ptl.texture_id, 0, lang.text("无（内置程序化发光）", "None (Procedural Glow)")).changed() {
                ptl.uv = [0.0, 0.0, 1.0, 1.0];
                act.changed |= undo.observe_discrete(true);
            }
            for (tid, name) in tex_list {
                if ui.selectable_value(&mut ptl.texture_id, *tid, name).changed() {
                    ptl.uv = [0.0, 0.0, 1.0, 1.0];
                    act.changed |= undo.observe_discrete(true);
                }
            }
        });

        if ptl.texture_id == 0 {
            let soft_lbl = |s: ParticleSoftShape| match s {
                ParticleSoftShape::SoftGlow => lang.text("柔光圆", "Soft Glow"),
                ParticleSoftShape::Quad => lang.text("实心方片", "Solid Quad"),
                ParticleSoftShape::Sparkle => lang.text("四角星芒", "Sparkle Star"),
                ParticleSoftShape::Ring => lang.text("发光圆环", "Glow Ring"),
            };
            theme::form_combo(ui, "ptl_soft_shape", lang.text("内置外形", "Shape"), soft_lbl(ptl.soft_shape), |ui| {
                for s in [
                    ParticleSoftShape::SoftGlow,
                    ParticleSoftShape::Sparkle,
                    ParticleSoftShape::Ring,
                    ParticleSoftShape::Quad,
                ] {
                    if ui.selectable_value(&mut ptl.soft_shape, s, soft_lbl(s)).changed() {
                        act.changed |= undo.observe_discrete(true);
                    }
                }
            });
        } else {
            let mut has_seq = ptl.sequence.is_some();
            if ui.checkbox(&mut has_seq, lang.text("启用序列帧翻页 (Flipbook)", "Flipbook Sequence")).changed() {
                ptl.sequence = if has_seq {
                    Some(SequenceConfig { cols: 2, rows: 2, frame_count: 4, fps: 12.0 })
                } else {
                    None
                };
                act.changed |= undo.observe_discrete(true);
            }
            if let Some(seq) = ptl.sequence.as_mut() {
                theme::equal_columns_row(ui, 3, 5.0, |ui, ci, _| match ci {
                    0 => {
                        ui.label(egui::RichText::new(lang.text("列", "C")).size(10.5).color(pal.text_muted));
                        let r = ui.add(egui::DragValue::new(&mut seq.cols).range(1..=16));
                        act.changed |= undo.observe_drag(&r);
                    }
                    1 => {
                        ui.label(egui::RichText::new(lang.text("行", "R")).size(10.5).color(pal.text_muted));
                        let r = ui.add(egui::DragValue::new(&mut seq.rows).range(1..=16));
                        act.changed |= undo.observe_drag(&r);
                    }
                    _ => {
                        ui.label(egui::RichText::new(lang.text("帧", "F")).size(10.5).color(pal.text_muted));
                        let r = ui.add(egui::DragValue::new(&mut seq.frame_count).range(1..=256));
                        act.changed |= undo.observe_drag(&r);
                    }
                });
            }
        }

        ui.add_space(2.0);
        let (rs0, rs1) = theme::form_pair_row(
            ui,
            lang.text("初大", "Size0"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.size_start).range(0.5..=400.0).speed(0.5)),
            lang.text("终大", "Size1"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.size_end).range(0.0..=400.0).speed(0.5)),
        );
        act.changed |= undo.observe_drag(&rs0) | undo.observe_drag(&rs1);
        ui.add_space(2.0);
        let (rsv, rspin) = theme::form_pair_row(
            ui,
            lang.text("大小 ±", "Size ±"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.size_var).range(0.0..=0.9).speed(0.02).max_decimals(2)),
            lang.text("自旋", "Spin"),
            |ui, w| ui.add_sized([w, row_h], egui::DragValue::new(&mut ptl.spin_deg).speed(2.0).suffix("°/s")),
        );
        act.changed |= undo.observe_drag(&rsv) | undo.observe_drag(&rspin);
        ui.add_space(2.0);
        theme::form_row(ui, lang.text("随机种子", "Seed"), |ui, w| {
            let btn_w = 46.0_f32;
            let dw = (w - btn_w - 6.0).max(48.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let rsd = ui.add_sized([dw, row_h], egui::DragValue::new(&mut ptl.seed).range(0..=999_999));
                act.changed |= undo.observe_drag(&rsd);
                if theme::tidy_button(ui, lang.text("随机", "Rand"), btn_w).clicked() {
                    ptl.seed = ptl.seed.wrapping_mul(1664525).wrapping_add(1013904223) % 999_999;
                    act.reset_sim = true;
                    act.changed |= undo.observe_discrete(true);
                }
            });
        });
    });

    act
}
