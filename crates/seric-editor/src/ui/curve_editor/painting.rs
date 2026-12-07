//曲线画布的网格、曲线段、切线手柄与播放头绘制。
use super::super::math::{ChannelKey, nice_grid_step, sample_segment_value, segment_handles_world};
use super::super::state::{CurveChannel, CurveTarget, DragAction, TangentMode};
use super::{GraphView, HoverTarget};
use crate::app::SericApp;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2};
use seric_core::Curve;

// 绘制背景、动画有效区高亮、动态 1-2-5 网格线与双轴数值刻度
pub(super) fn draw_canvas_backdrop_and_grid(
    ui: &egui::Ui,
    full_rect: Rect,
    ruler_rect: Rect,
    y_axis_rect: Rect,
    view: GraphView,
    duration: f32,
) {
    let pal = theme::palette();
    let bg_painter = ui.painter_at(full_rect);
    bg_painter.rect_filled(full_rect, 0.0, pal.bg_timeline);
    bg_painter.rect_filled(ruler_rect, 0.0, pal.bg_header);
    bg_painter.rect_filled(y_axis_rect, 0.0, pal.bg_subheader);

    let plot_painter = ui.painter_at(view.plot_rect);
    // 动画有效区间 [0, duration] 轻微提亮以区分片段范围
    let x0 = view
        .t_to_x(0.0)
        .clamp(view.plot_rect.left(), view.plot_rect.right());
    let x1 = view
        .t_to_x(duration)
        .clamp(view.plot_rect.left(), view.plot_rect.right());
    if x1 > x0 {
        plot_painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(x0, view.plot_rect.top()),
                Pos2::new(x1, view.plot_rect.bottom()),
            ),
            0.0,
            pal.bg_subpanel,
        );
    }

    // 垂直时间网格线 + 顶部标尺刻度
    let t_step = nice_grid_step(
        view.t_max - view.t_min,
        (view.plot_rect.width() / 72.0).max(3.0),
    );
    let t_first = (view.t_min / t_step).floor() as i32;
    let t_last = (view.t_max / t_step).ceil() as i32;
    let minor_stroke = Stroke::new(1.0_f32, pal.border_subtle.gamma_multiply(0.55));
    let major_stroke = Stroke::new(1.0_f32, pal.border_subtle);

    for idx in t_first..=t_last {
        let t = idx as f32 * t_step;
        let x = view.t_to_x(t);
        if x >= view.plot_rect.left() && x <= view.plot_rect.right() {
            plot_painter.line_segment(
                [
                    Pos2::new(x, view.plot_rect.top()),
                    Pos2::new(x, view.plot_rect.bottom()),
                ],
                major_stroke,
            );
            bg_painter.line_segment(
                [
                    Pos2::new(x, ruler_rect.bottom() - 5.0),
                    Pos2::new(x, ruler_rect.bottom()),
                ],
                Stroke::new(1.0_f32, theme::palette().text_muted),
            );
            bg_painter.text(
                Pos2::new(x + 3.0, ruler_rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                format!("{t:.2}s"),
                egui::FontId::proportional(10.0),
                theme::palette().text_muted,
            );
        }
        // 半格辅助细线
        let mid_x = view.t_to_x(t + t_step * 0.5);
        if mid_x >= view.plot_rect.left() && mid_x <= view.plot_rect.right() {
            plot_painter.line_segment(
                [
                    Pos2::new(mid_x, view.plot_rect.top()),
                    Pos2::new(mid_x, view.plot_rect.bottom()),
                ],
                minor_stroke,
            );
        }
    }

    // 水平数值网格线 + 左侧数值刻度
    let v_step = nice_grid_step(
        view.v_max - view.v_min,
        (view.plot_rect.height() / 36.0).max(3.0),
    );
    let v_first = (view.v_min / v_step).floor() as i32;
    let v_last = (view.v_max / v_step).ceil() as i32;
    for idx in v_first..=v_last {
        let v = idx as f32 * v_step;
        let y = view.v_to_y(v);
        if y < view.plot_rect.top() || y > view.plot_rect.bottom() {
            continue;
        }
        let is_zero = v.abs() < v_step * 0.01;
        plot_painter.line_segment(
            [
                Pos2::new(view.plot_rect.left(), y),
                Pos2::new(view.plot_rect.right(), y),
            ],
            if is_zero {
                Stroke::new(1.3_f32, pal.text_muted)
            } else {
                major_stroke
            },
        );
        let label = if v_step < 1.0 {
            format!("{v:.2}")
        } else {
            format!("{v:.0}")
        };
        bg_painter.text(
            Pos2::new(y_axis_rect.right() - 5.0, y),
            egui::Align2::RIGHT_CENTER,
            label,
            egui::FontId::proportional(10.0),
            if is_zero {
                theme::palette().text_primary
            } else {
                theme::palette().text_muted
            },
        );
    }

    // 动画起止边界线
    for edge_t in [0.0_f32, duration] {
        let ex = view.t_to_x(edge_t);
        if ex >= view.plot_rect.left() && ex <= view.plot_rect.right() {
            plot_painter.line_segment(
                [
                    Pos2::new(ex, view.plot_rect.top()),
                    Pos2::new(ex, view.plot_rect.bottom()),
                ],
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(110, 148, 210, 120)),
            );
        }
    }

    // 分隔框线
    bg_painter.line_segment(
        [
            Pos2::new(view.plot_rect.left(), full_rect.top()),
            Pos2::new(view.plot_rect.left(), full_rect.bottom()),
        ],
        Stroke::new(1.0_f32, theme::palette().border_dark),
    );
    bg_painter.line_segment(
        [
            Pos2::new(full_rect.left(), view.plot_rect.top()),
            Pos2::new(full_rect.right(), view.plot_rect.top()),
        ],
        Stroke::new(1.0_f32, theme::palette().border_dark),
    );
}

// 绘制全部可见通道曲线、控制点菱形以及选中控制点的左右切线手柄
pub(super) fn draw_all_curves_and_handles(
    app: &SericApp,
    ui: &egui::Ui,
    view: GraphView,
    target: CurveTarget,
    channel_data: &[Vec<ChannelKey>; CurveChannel::COUNT],
    hover: Option<HoverTarget>,
) {
    let painter = ui.painter_at(view.plot_rect);

    // 先绘制非激活通道，最后绘制激活通道使其始终位于最上层
    let mut draw_order: Vec<CurveChannel> = CurveChannel::for_target(target)
        .iter()
        .copied()
        .filter(|&c| {
            app.document.curve_editor.is_channel_visible(c)
                && c != app.document.curve_editor.active_channel
        })
        .collect();
    if CurveChannel::for_target(target).contains(&app.document.curve_editor.active_channel)
        && app
            .document
            .curve_editor
            .is_channel_visible(app.document.curve_editor.active_channel)
    {
        draw_order.push(app.document.curve_editor.active_channel);
    }

    let has_any_visible_key = draw_order.iter().any(|ch| !channel_data[ch.index()].is_empty());
    if !has_any_visible_key {
        let lang = app.config.language;
        let target_label = match target {
            CurveTarget::Bone(bi) => app
                .document
                .skeleton
                .bones
                .get(bi)
                .map(|b| format!("{}「{}」", lang.text("骨骼", "bone"), b.name))
                .unwrap_or_else(|| "-".to_string()),
            CurveTarget::PathConstraint(ci) => match app.document.skeleton.constraints.get(ci) {
                Some(seric_core::Constraint::Path(pc)) => {
                    format!("{}「{}」", lang.text("路径约束", "path constraint"), pc.name)
                }
                _ => "-".to_string(),
            },
        };
        let msg = if lang == crate::config::i18n::Language::ZhCn {
            format!("{target_label} 在当前可见通道暂无关键帧 · 可在左上角切换有帧目标或双击画布加点")
        } else {
            format!("No keyframes on {target_label} in visible channels — pick another target above or double-click to insert")
        };
        painter.text(
            view.plot_rect.center(),
            egui::Align2::CENTER_CENTER,
            msg,
            egui::FontId::proportional(12.0),
            theme::palette().text_muted,
        );
        return;
    }

    for ch in draw_order {
        let keys = &channel_data[ch.index()];
        if keys.is_empty() {
            continue;
        }
        let is_active_ch = ch == app.document.curve_editor.active_channel;
        let base_col = ch.color();
        let line_col = if is_active_ch {
            base_col
        } else {
            Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), 175)
        };

        // 绘制曲线前后水平延展虚线（单帧通道略提亮，避免与零轴重合时难以辨认）
        let first = keys[0];
        let last = *keys.last().unwrap();
        let ext_alpha = if keys.len() == 1 { 150 } else { 85 };
        let ext_stroke = Stroke::new(
            if keys.len() == 1 { 1.4_f32 } else { 1.0_f32 },
            Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), ext_alpha),
        );
        let first_pt = view.to_screen(first.time, first.value);
        if first_pt.x > view.plot_rect.left() {
            painter.line_segment(
                [Pos2::new(view.plot_rect.left(), first_pt.y), first_pt],
                ext_stroke,
            );
        }
        let last_pt = view.to_screen(last.time, last.value);
        if last_pt.x < view.plot_rect.right() {
            painter.line_segment(
                [last_pt, Pos2::new(view.plot_rect.right(), last_pt.y)],
                ext_stroke,
            );
        }

        // 逐段高精度绘制三次贝塞尔 / 线性 / 阶梯曲线
        for seg in 0..keys.len().saturating_sub(1) {
            let a = keys[seg];
            let b = keys[seg + 1];
            let seg_hovered = matches!(
                hover,
                Some(HoverTarget::Curve { channel, seg_index, .. }) if channel == ch && seg_index == seg
            ) || matches!(
                app.document.curve_editor.drag,
                DragAction::DragCurveBody { channel, seg_index, .. } if channel == ch && seg_index == seg
            );
            let width = if seg_hovered {
                3.2_f32
            } else if is_active_ch {
                2.2_f32
            } else {
                1.5_f32
            };
            let stroke = Stroke::new(
                width,
                if seg_hovered {
                    theme::palette().text_primary
                } else {
                    line_col
                },
            );

            if a.curve == Curve::Step {
                let p0 = view.to_screen(a.time, a.value);
                let corner = view.to_screen(b.time, a.value);
                let p1 = view.to_screen(b.time, b.value);
                painter.add(Shape::line(vec![p0, corner, p1], stroke));
            } else {
                let sub = if a.curve == Curve::Linear { 2 } else { 28 };
                let mut pts = Vec::with_capacity(sub + 1);
                for s in 0..=sub {
                    let f = s as f32 / sub as f32;
                    let t = a.time + (b.time - a.time) * f;
                    let v = sample_segment_value(a, b, f);
                    pts.push(view.to_screen(t, v));
                }
                painter.add(Shape::line(pts, stroke));
            }
        }

        // 先为选中控制点绘制左右切线手柄（置于曲线上、菱形之下）
        for (ki, k) in keys.iter().enumerate() {
            if !app.document.curve_editor.is_selected(ch, ki) {
                continue;
            }
            let kp = view.to_screen(k.time, k.value);
            let mode = app
                .document
                .curve_editor
                .tangent_mode_for(target, ch, k.time, k.curve);
            let is_broken = mode == TangentMode::Broken;

            // 左（入）手柄
            if ki > 0
                && let Some((_, (t2, v2))) = segment_handles_world(keys[ki - 1], *k)
            {
                let hp = view.to_screen(t2, v2);
                let active_h = matches!(
                    hover,
                    Some(HoverTarget::Handle { channel, key_index, is_out: false })
                        if channel == ch && key_index == ki
                ) || matches!(
                    app.document.curve_editor.drag,
                    DragAction::MoveHandle { channel, key_index, is_out: false }
                        if channel == ch && key_index == ki
                );
                draw_tangent_handle(
                    &painter,
                    kp,
                    hp,
                    active_h,
                    is_broken,
                    keys[ki - 1].curve == Curve::Linear,
                );
            }
            // 右（出）手柄
            if ki + 1 < keys.len()
                && let Some(((t1, v1), _)) = segment_handles_world(*k, keys[ki + 1])
            {
                let hp = view.to_screen(t1, v1);
                let active_h = matches!(
                    hover,
                    Some(HoverTarget::Handle { channel, key_index, is_out: true })
                        if channel == ch && key_index == ki
                ) || matches!(
                    app.document.curve_editor.drag,
                    DragAction::MoveHandle { channel, key_index, is_out: true }
                        if channel == ch && key_index == ki
                );
                draw_tangent_handle(
                    &painter,
                    kp,
                    hp,
                    active_h,
                    is_broken,
                    k.curve == Curve::Linear,
                );
            }
        }

        // 绘制控制点菱形（选中态发光金白菱形）
        for (ki, k) in keys.iter().enumerate() {
            let p = view.to_screen(k.time, k.value);
            let selected = app.document.curve_editor.is_selected(ch, ki);
            let hovered = matches!(
                hover,
                Some(HoverTarget::Key { channel, key_index }) if channel == ch && key_index == ki
            );
            let r = if selected {
                5.6
            } else if hovered {
                5.2
            } else if is_active_ch {
                4.2
            } else {
                3.4
            };
            let fill = if selected {
                Color32::from_rgb(255, 224, 112)
            } else if hovered {
                theme::palette().text_primary
            } else {
                line_col
            };
            let border = if selected {
                Stroke::new(1.5_f32, theme::palette().text_primary)
            } else {
                Stroke::new(1.0_f32, theme::palette().border_dark)
            };
            crate::ui::shared_widgets::draw_diamond(&painter, p, r, fill, border);

            // 拖拽控制点时贴边显示精确数值胶囊
            if selected && matches!(app.document.curve_editor.drag, DragAction::MoveKeys { .. }) {
                let tag = format!("{:.2}s, {:.1}{}", k.time, k.value, ch.unit());
                let g = painter.layout_no_wrap(
                    tag,
                    egui::FontId::proportional(10.5),
                    theme::palette().text_primary,
                );
                let box_r = Rect::from_min_size(
                    Pos2::new(p.x + 9.0, (p.y - 22.0).max(view.plot_rect.top() + 2.0)),
                    Vec2::new(g.size().x + 10.0, 17.0),
                );
                painter.rect_filled(box_r, CornerRadius::same(3), theme::palette().bg_elevated);
                painter.rect_stroke(
                    box_r,
                    CornerRadius::same(3),
                    Stroke::new(1.0_f32, base_col),
                    egui::StrokeKind::Inside,
                );
                painter.galley(
                    Pos2::new(box_r.left() + 5.0, box_r.center().y - g.size().y * 0.5),
                    g,
                    theme::palette().text_primary,
                );
            }
        }
    }
}

fn draw_tangent_handle(
    painter: &egui::Painter,
    anchor: Pos2,
    knob: Pos2,
    active: bool,
    is_broken: bool,
    is_linear_hint: bool,
) {
    let arm_col = if active {
        theme::palette().text_primary
    } else if is_broken {
        Color32::from_rgba_unmultiplied(96, 228, 212, 210)
    } else if is_linear_hint {
        Color32::from_rgba_unmultiplied(185, 196, 216, 130)
    } else {
        Color32::from_rgba_unmultiplied(248, 186, 86, 215)
    };
    painter.line_segment(
        [anchor, knob],
        Stroke::new(if active { 1.7_f32 } else { 1.25_f32 }, arm_col),
    );

    let knob_r = if active { 5.2 } else { 4.2 };
    let knob_fill = if active {
        theme::palette().text_primary
    } else if is_broken {
        Color32::from_rgb(76, 224, 198)
    } else {
        theme::palette().accent_warm
    };
    if is_broken {
        // 自由折角手柄用方形提示已断开对称联动
        let sq = Rect::from_center_size(knob, Vec2::splat(knob_r * 1.8));
        painter.rect_filled(sq, CornerRadius::same(1), knob_fill);
        painter.rect_stroke(
            sq,
            CornerRadius::same(1),
            Stroke::new(1.1_f32, theme::palette().border_dark),
            egui::StrokeKind::Outside,
        );
    } else {
        painter.circle_filled(knob, knob_r, knob_fill);
        painter.circle_stroke(
            knob,
            knob_r,
            Stroke::new(1.1_f32, theme::palette().border_dark),
        );
    }
}

pub(super) fn draw_playhead_and_box(
    app: &SericApp,
    ui: &egui::Ui,
    ruler_rect: Rect,
    view: GraphView,
) {
    let plot_painter = ui.painter_at(view.plot_rect);
    let head_x = view.t_to_x(app.document.instance.time);
    if head_x >= view.plot_rect.left() && head_x <= view.plot_rect.right() {
        plot_painter.line_segment(
            [
                Pos2::new(head_x, view.plot_rect.top()),
                Pos2::new(head_x, view.plot_rect.bottom()),
            ],
            Stroke::new(1.8_f32, theme::palette().accent_primary),
        );
        let ruler_painter = ui.painter_at(ruler_rect.expand(24.0));
        let badge = Rect::from_center_size(
            Pos2::new(head_x, ruler_rect.center().y),
            Vec2::new(42.0, 16.0),
        );
        ruler_painter.rect_filled(
            badge,
            CornerRadius::same(3),
            theme::palette().accent_primary,
        );
        ruler_painter.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:.2}", app.document.instance.time),
            egui::FontId::proportional(10.5),
            theme::palette().text_primary,
        );
    }

    // 框选矩形
    if let DragAction::BoxSelect { start } = app.document.curve_editor.drag
        && let Some(cur) = ui.input(|i| i.pointer.hover_pos())
    {
        let r = Rect::from_two_pos(start, cur);
        plot_painter.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(82, 152, 240, 38));
        plot_painter.rect_stroke(
            r,
            2.0,
            Stroke::new(1.2_f32, Color32::from_rgb(104, 178, 255)),
            egui::StrokeKind::Inside,
        );
    }
}
