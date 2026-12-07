// 交互式曲线画布：动态网格、直接拖曲线、控制点拖拽、双侧切线手柄、双击加点与右键菜单

#[path = "painting.rs"]
mod painting;
use painting::{draw_all_curves_and_handles, draw_canvas_backdrop_and_grid, draw_playhead_and_box};
use super::math::{
    ChannelKey, apply_auto_smooth_key, apply_curve_body_drag, apply_flat_tangents,
    apply_handle_drag, delete_channel_keys, insert_key_on_channel,
    read_channel_keys, sample_channel_value, sample_segment_value, segment_handles_world,
    set_key_curve, update_key_time_value,
};
use super::state::{
    ContextMenuState, CurveChannel, CurveTarget, DragAction, SelectedKey, TangentMode,
};
use seric_core::Constraint;
use crate::app::{EditorMode, SericApp};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use seric_core::Curve;

const Y_AXIS_W: f32 = 46.0;
const RULER_H: f32 = 22.0;
const HANDLE_HIT_R: f32 = 9.5;
const KEY_HIT_R: f32 = 9.5;
const CURVE_HIT_DIST: f32 = 7.5;

#[derive(Clone, Copy)]
struct GraphView {
    plot_rect: Rect,
    t_min: f32,
    t_max: f32,
    v_min: f32,
    v_max: f32,
}

impl GraphView {
    fn t_to_x(&self, t: f32) -> f32 {
        let span = (self.t_max - self.t_min).max(1e-4);
        self.plot_rect.left() + (t - self.t_min) / span * self.plot_rect.width()
    }

    fn v_to_y(&self, v: f32) -> f32 {
        let span = (self.v_max - self.v_min).max(1e-4);
        self.plot_rect.bottom() - (v - self.v_min) / span * self.plot_rect.height()
    }

    fn to_screen(&self, t: f32, v: f32) -> Pos2 {
        Pos2::new(self.t_to_x(t), self.v_to_y(v))
    }

    fn x_to_t(&self, x: f32) -> f32 {
        let span = (self.t_max - self.t_min).max(1e-4);
        self.t_min + ((x - self.plot_rect.left()) / self.plot_rect.width().max(1.0)) * span
    }

    fn y_to_v(&self, y: f32) -> f32 {
        let span = (self.v_max - self.v_min).max(1e-4);
        self.v_min + ((self.plot_rect.bottom() - y) / self.plot_rect.height().max(1.0)) * span
    }
}

#[derive(Clone, Copy)]
enum HoverTarget {
    Handle { channel: CurveChannel, key_index: usize, is_out: bool },
    Key { channel: CurveChannel, key_index: usize },
    Curve { channel: CurveChannel, seg_index: usize, u_param: f32 },
}

// 渲染并驱动交互式曲线画布
pub(super) fn show_curve_canvas(app: &mut SericApp, ui: &mut egui::Ui) {
    let duration = app.current_duration();
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    app.document.curve_editor.ensure_active_channel_for(target);
    let anim_idx = app.document.instance.current_animation;

    // 切换编辑目标或动画时自动适配视口并清空过期选区
    if app.document.curve_editor.last_target != Some(target)
        || app.document.curve_editor.last_anim != anim_idx
    {
        app.document.curve_editor.last_target = Some(target);
        app.document.curve_editor.last_anim = anim_idx;
        app.document.curve_editor.selected_keys.clear();
        app.document.curve_editor.drag = DragAction::None;
        app.document.curve_editor.context_menu = None;
        app.document.curve_editor.needs_auto_fit = true;
    }
    if app.document.curve_editor.needs_auto_fit {
        auto_fit_view(app);
        app.document.curve_editor.needs_auto_fit = false;
    }

    let avail = ui.available_size();
    let total_size = Vec2::new(avail.x.max(200.0), avail.y.max(120.0));
    let (full_rect, response) = ui.allocate_exact_size(total_size, Sense::click_and_drag());

    let plot_rect = Rect::from_min_max(
        Pos2::new(full_rect.left() + Y_AXIS_W, full_rect.top() + RULER_H),
        Pos2::new(full_rect.right() - 4.0, full_rect.bottom() - 4.0),
    );
    let ruler_rect = Rect::from_min_max(
        Pos2::new(plot_rect.left(), full_rect.top()),
        Pos2::new(plot_rect.right(), plot_rect.top()),
    );
    let y_axis_rect = Rect::from_min_max(
        Pos2::new(full_rect.left(), plot_rect.top()),
        Pos2::new(plot_rect.left(), plot_rect.bottom()),
    );

    let view = GraphView {
        plot_rect,
        t_min: app.document.curve_editor.view_t_min,
        t_max: app.document.curve_editor.view_t_max,
        v_min: app.document.curve_editor.view_v_min,
        v_max: app.document.curve_editor.view_v_max,
    };

    // 先处理滚轮缩放（悬停在画布内即时响应）
    if response.hovered() {
        handle_wheel_zoom(app, ui, view);
    }

    // 收集当前目标全部可见通道的关键帧快照（用于命中检测与绘制）
    let mut channel_data: [Vec<ChannelKey>; CurveChannel::COUNT] = Default::default();
    if let Some(ai) = anim_idx {
        for &ch in CurveChannel::for_target(target) {
            if app.document.curve_editor.is_channel_visible(ch) {
                channel_data[ch.index()] = read_channel_keys(&app.document.skeleton, ai, target, ch);
            }
        }
    }

    let hover_pos = response.hover_pos();
    let hover = if matches!(app.document.curve_editor.drag, DragAction::None) {
        hover_pos
            .filter(|p| plot_rect.contains(*p))
            .and_then(|p| hit_test_canvas(app, target, view, &channel_data, p))
    } else {
        None
    };

    // 处理鼠标点击、双击加点、拖拽、框选、平移与 Delete 删除
    handle_canvas_interactions(
        app,
        target,
        ui,
        &response,
        view,
        ruler_rect,
        &channel_data,
        hover,
        duration,
    );

    // 仅在输入可能改变曲线时重新读取这一帧的关键点
    if (response.dragged()
        || response.clicked()
        || response.double_clicked()
        || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))))
        && let Some(ai) = anim_idx
    {
        for &ch in CurveChannel::for_target(target) {
            if app.document.curve_editor.is_channel_visible(ch) {
                channel_data[ch.index()] = read_channel_keys(&app.document.skeleton, ai, target, ch);
            }
        }
    }

    let view = GraphView {
        plot_rect,
        t_min: app.document.curve_editor.view_t_min,
        t_max: app.document.curve_editor.view_t_max,
        v_min: app.document.curve_editor.view_v_min,
        v_max: app.document.curve_editor.view_v_max,
    };

    // 绘制背景、网格、坐标刻度、所有曲线、控制点、切线手柄与播放头
    draw_canvas_backdrop_and_grid(ui, full_rect, ruler_rect, y_axis_rect, view, duration);
    draw_all_curves_and_handles(app, ui, view, target, &channel_data, hover);
    draw_playhead_and_box(app, ui, ruler_rect, view);

    // 鼠标指针反馈
    if matches!(
        app.document.curve_editor.drag,
        DragAction::Pan { .. }
            | DragAction::MoveKeys { .. }
            | DragAction::MoveHandle { .. }
            | DragAction::DragCurveBody { .. }
    ) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if let Some(h) = hover {
        match h {
            HoverTarget::Handle { .. } | HoverTarget::Curve { .. } => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            HoverTarget::Key { .. } => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
    }

    // 右键菜单弹窗
    show_context_menu(app, ui);
}

// 自动适配时间轴与可见通道的纵轴数值范围
pub(super) fn auto_fit_view(app: &mut SericApp) {
    let duration = app.current_duration().max(0.2);
    let pad_t = (duration * 0.06).max(0.04);
    app.document.curve_editor.view_t_min = -pad_t;
    app.document.curve_editor.view_t_max = duration + pad_t;

    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    app.document.curve_editor.ensure_active_channel_for(target);
    let active = app.document.curve_editor.active_channel;

    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    if let Some(ai) = app.document.instance.current_animation {
        for &ch in CurveChannel::for_target(target) {
            if !app.document.curve_editor.is_channel_visible(ch) {
                continue;
            }
            let keys = read_channel_keys(&app.document.skeleton, ai, target, ch);
            for k in &keys {
                min_v = min_v.min(k.value);
                max_v = max_v.max(k.value);
            }
            // 把贝塞尔控制柄也纳入视野范围，避免高回弹曲线被裁切
            for win in keys.windows(2) {
                if let Some(((_, v1), (_, v2))) = segment_handles_world(win[0], win[1]) {
                    min_v = min_v.min(v1).min(v2);
                    max_v = max_v.max(v1).max(v2);
                }
            }
        }
    }

    if !min_v.is_finite() || !max_v.is_finite() {
        let base = match target {
            CurveTarget::Bone(bi) => app
                .document
                .skeleton
                .bones
                .get(bi)
                .map(|b| active.setup_value(&b.setup))
                .unwrap_or(0.0),
            CurveTarget::PathConstraint(ci) => match app.document.skeleton.constraints.get(ci) {
                Some(Constraint::Path(pc)) => active.path_default_value(pc),
                _ => 0.0,
            },
        };
        let half = if active.is_unit_ratio() {
            0.8
        } else if matches!(active, CurveChannel::ScaleX | CurveChannel::ScaleY) {
            1.5
        } else {
            60.0
        };
        app.document.curve_editor.view_v_min = base - half;
        app.document.curve_editor.view_v_max = base + half;
    } else {
        let min_span = if active.is_unit_ratio() {
            0.2
        } else if matches!(active, CurveChannel::ScaleX | CurveChannel::ScaleY) {
            0.4
        } else {
            4.0
        };
        let span = (max_v - min_v).max(min_span);
        let pad = span * 0.22;
        app.document.curve_editor.view_v_min = min_v - pad;
        app.document.curve_editor.view_v_max = max_v + pad;
    }
}

fn handle_wheel_zoom(app: &mut SericApp, ui: &egui::Ui, view: GraphView) {
    let (scroll_y, ctrl, shift, cursor) = ui.input(|i| {
        (
            i.smooth_scroll_delta.y,
            i.modifiers.ctrl || i.modifiers.command,
            i.modifiers.shift,
            i.pointer.hover_pos(),
        )
    });
    if scroll_y.abs() <= 0.1 {
        return;
    }
    let factor = (1.0 - scroll_y * 0.0018).clamp(0.75, 1.35);
    let anchor = cursor.unwrap_or_else(|| view.plot_rect.center());
    let zoom_x = !shift || ctrl;
    let zoom_y = !ctrl || shift;

    if zoom_x {
        let at = view.x_to_t(anchor.x);
        let span = ((app.document.curve_editor.view_t_max - app.document.curve_editor.view_t_min) * factor).clamp(0.05, 120.0);
        let ratio = ((anchor.x - view.plot_rect.left()) / view.plot_rect.width().max(1.0)).clamp(0.0, 1.0);
        app.document.curve_editor.view_t_min = at - span * ratio;
        app.document.curve_editor.view_t_max = app.document.curve_editor.view_t_min + span;
    }
    if zoom_y {
        let av = view.y_to_v(anchor.y);
        let span = ((app.document.curve_editor.view_v_max - app.document.curve_editor.view_v_min) * factor).clamp(0.05, 10000.0);
        let ratio = ((view.plot_rect.bottom() - anchor.y) / view.plot_rect.height().max(1.0)).clamp(0.0, 1.0);
        app.document.curve_editor.view_v_min = av - span * ratio;
        app.document.curve_editor.view_v_max = app.document.curve_editor.view_v_min + span;
    }
}

fn hit_test_canvas(
    app: &SericApp,
    target: CurveTarget,
    view: GraphView,
    channel_data: &[Vec<ChannelKey>; CurveChannel::COUNT],
    cursor: Pos2,
) -> Option<HoverTarget> {
    // 1. 优先命中已选控制点的左右切线手柄
    let mut best_handle: Option<(HoverTarget, f32)> = None;
    for sel in &app.document.curve_editor.selected_keys {
        let keys = &channel_data[sel.channel.index()];
        if sel.index >= keys.len() {
            continue;
        }
        // 入切线手柄（前一段的 P2）
        if sel.index > 0
            && let Some((_, (t2, v2))) = segment_handles_world(keys[sel.index - 1], keys[sel.index])
        {
            let p = view.to_screen(t2, v2);
            let d = p.distance(cursor);
            if d <= HANDLE_HIT_R && best_handle.is_none_or(|(_, bd)| d < bd) {
                best_handle = Some((
                    HoverTarget::Handle {
                        channel: sel.channel,
                        key_index: sel.index,
                        is_out: false,
                    },
                    d,
                ));
            }
        }
        // 出切线手柄（当前段的 P1）
        if sel.index + 1 < keys.len()
            && let Some(((t1, v1), _)) = segment_handles_world(keys[sel.index], keys[sel.index + 1])
        {
            let p = view.to_screen(t1, v1);
            let d = p.distance(cursor);
            if d <= HANDLE_HIT_R && best_handle.is_none_or(|(_, bd)| d < bd) {
                best_handle = Some((
                    HoverTarget::Handle {
                        channel: sel.channel,
                        key_index: sel.index,
                        is_out: true,
                    },
                    d,
                ));
            }
        }
    }
    if let Some((target, _)) = best_handle {
        return Some(target);
    }

    // 2. 命中控制点菱形（优先当前激活通道）
    let mut best_key: Option<(HoverTarget, f32)> = None;
    for ch in ordered_channels(target, app.document.curve_editor.active_channel) {
        if !app.document.curve_editor.is_channel_visible(ch) {
            continue;
        }
        for (ki, k) in channel_data[ch.index()].iter().enumerate() {
            let p = view.to_screen(k.time, k.value);
            let d = p.distance(cursor);
            let bias = if ch == app.document.curve_editor.active_channel { -1.5 } else { 0.0 };
            if d <= KEY_HIT_R && best_key.is_none_or(|(_, bd)| d + bias < bd) {
                best_key = Some((HoverTarget::Key { channel: ch, key_index: ki }, d + bias));
            }
        }
    }
    if let Some((target, _)) = best_key {
        return Some(target);
    }

    // 3. 命中曲线本体线段（可直接抓曲线弯曲或双击插点）
    let mut best_curve: Option<(HoverTarget, f32)> = None;
    for ch in ordered_channels(target, app.document.curve_editor.active_channel) {
        if !app.document.curve_editor.is_channel_visible(ch) {
            continue;
        }
        let keys = &channel_data[ch.index()];
        for seg in 0..keys.len().saturating_sub(1) {
            let a = keys[seg];
            let b = keys[seg + 1];
            let x0 = view.t_to_x(a.time);
            let x1 = view.t_to_x(b.time);
            if cursor.x < x0 - CURVE_HIT_DIST || cursor.x > x1 + CURVE_HIT_DIST {
                continue;
            }
            let steps = 20usize;
            let mut prev = view.to_screen(a.time, a.value);
            for s in 1..=steps {
                let f = s as f32 / steps as f32;
                let t = a.time + (b.time - a.time) * f;
                let v = sample_segment_value(a, b, f);
                let cur = view.to_screen(t, v);
                let d = dist_to_segment(cursor, prev, cur);
                if d <= CURVE_HIT_DIST && best_curve.is_none_or(|(_, bd)| d < bd) {
                    let u_est = ((cursor.x - x0) / (x1 - x0).max(1.0)).clamp(0.12, 0.88);
                    best_curve = Some((
                        HoverTarget::Curve {
                            channel: ch,
                            seg_index: seg,
                            u_param: u_est,
                        },
                        d,
                    ));
                }
                prev = cur;
            }
        }
    }
    best_curve.map(|(t, _)| t)
}

#[allow(clippy::too_many_arguments)]
fn handle_canvas_interactions(
    app: &mut SericApp,
    target: CurveTarget,
    ui: &egui::Ui,
    response: &egui::Response,
    view: GraphView,
    ruler_rect: Rect,
    channel_data: &[Vec<ChannelKey>; CurveChannel::COUNT],
    hover: Option<HoverTarget>,
    duration: f32,
) {
    let Some(anim_idx) = app.document.instance.current_animation else {
        return;
    };
    let (additive, shift, alt) = ui.input(|i| {
        (
            i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command,
            i.modifiers.shift,
            i.modifiers.alt,
        )
    });

    // Delete / Backspace 删除选中的控制点
    if response.hovered()
        && !app.document.curve_editor.selected_keys.is_empty()
        && !ui.ctx().wants_keyboard_input()
        && !app.tutorial.show_hub && !app.tutorial.show_onboarding_modal
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
            || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace))
    {
        delete_selected_keys(app);
        return;
    }

    // 双击：在曲线上或空白处直接添加控制点（曲线上自动做 De Casteljau 细分保形）
    if response.double_clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
        && view.plot_rect.contains(pos)
    {
        app.document.curve_editor.context_menu = None;
        let t = view.x_to_t(pos.x).max(0.0);
        let (target_ch, target_val, on_curve) = match hover {
            Some(HoverTarget::Curve { channel, .. }) => {
                let sampled = sample_channel_value(&app.document.skeleton, anim_idx, target, channel, t)
                    .unwrap_or_else(|| view.y_to_v(pos.y));
                (channel, sampled, true)
            }
            _ => (app.document.curve_editor.active_channel, view.y_to_v(pos.y), false),
        };
        app.push_history_snapshot();
        if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
            app.switch_editor_mode(EditorMode::Animate);
        }
        if let Some(new_idx) = insert_key_on_channel(
            &mut app.document.skeleton,
            anim_idx,
            target,
            target_ch,
            t,
            target_val,
            app.document.active_curve,
            on_curve,
        ) {
            app.document.curve_editor.active_channel = target_ch;
            app.document.curve_editor.set_channel_visible(target_ch, true);
            app.document.curve_editor.selected_keys = vec![SelectedKey {
                channel: target_ch,
                index: new_idx,
            }];
            app.document.curve_editor
                .set_tangent_mode(target, target_ch, t, TangentMode::Aligned);
            app.refresh_pose();
            app.status_message = format!(
                "已在 {} @ {:.2}s 插入控制点（值 {:.2}）",
                target_ch.label(app.config.language),
                t,
                target_val
            );
        }
        return;
    }

    // 右键单击弹出切线与加删点快捷菜单
    if response.secondary_clicked()
        && let Some(pos) = response.interact_pointer_pos()
        && view.plot_rect.contains(pos)
    {
        let (ch, hit_key) = match hover {
            Some(HoverTarget::Key { channel, key_index }) => {
                let sk = SelectedKey { channel, index: key_index };
                if !app.document.curve_editor.is_selected(channel, key_index) {
                    app.document.curve_editor.selected_keys = vec![sk];
                }
                app.document.curve_editor.active_channel = channel;
                (channel, Some(sk))
            }
            Some(HoverTarget::Curve { channel, .. }) => (channel, None),
            _ => (app.document.curve_editor.active_channel, None),
        };
        app.document.curve_editor.context_menu = Some(ContextMenuState {
            screen_pos: pos,
            time: view.x_to_t(pos.x).max(0.0),
            value: view.y_to_v(pos.y),
            channel: ch,
            hit_key,
        });
        return;
    }

    // 左键单击：标尺跳转 / 选中控制点 / 点空白清除选区
    if response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        app.document.curve_editor.context_menu = None;
        if ruler_rect.contains(pos) {
            let t = view.x_to_t(pos.x).clamp(0.0, duration);
            app.seek_to_time(t);
        } else if view.plot_rect.contains(pos) {
            match hover {
                Some(HoverTarget::Key { channel, key_index }) => {
                    app.document.curve_editor.active_channel = channel;
                    let sk = SelectedKey { channel, index: key_index };
                    if additive {
                        if let Some(p) = app.document.curve_editor.selected_keys.iter().position(|k| *k == sk) {
                            app.document.curve_editor.selected_keys.remove(p);
                        } else {
                            app.document.curve_editor.selected_keys.push(sk);
                        }
                    } else {
                        app.document.curve_editor.selected_keys = vec![sk];
                    }
                    if let Some(k) = channel_data[channel.index()].get(key_index) {
                        app.seek_to_time(k.time);
                    }
                }
                Some(HoverTarget::Curve { channel, .. }) => {
                    app.document.curve_editor.active_channel = channel;
                }
                Some(HoverTarget::Handle { .. }) => {}
                None => {
                    if !additive {
                        app.document.curve_editor.selected_keys.clear();
                    }
                }
            }
        }
    }

    // 中键或右键拖拽平移画布
    if (response.drag_started_by(egui::PointerButton::Middle)
        || response.drag_started_by(egui::PointerButton::Secondary))
        && let Some(pos) = response.interact_pointer_pos()
    {
        app.document.curve_editor.context_menu = None;
        app.document.curve_editor.drag = DragAction::Pan {
            start_pos: pos,
            orig_t_min: app.document.curve_editor.view_t_min,
            orig_t_max: app.document.curve_editor.view_t_max,
            orig_v_min: app.document.curve_editor.view_v_min,
            orig_v_max: app.document.curve_editor.view_v_max,
        };
    }

    // 左键开始拖拽：按标尺 / 手柄 / 控制点 / 曲线本体 / 框选分派
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        app.document.curve_editor.context_menu = None;
        if ruler_rect.contains(pos) {
            app.document.curve_editor.drag = DragAction::ScrubRuler;
        } else if view.plot_rect.contains(pos) {
            let start_hit = hit_test_canvas(app, target, view, channel_data, pos);
            match start_hit {
                Some(HoverTarget::Handle { channel, key_index, is_out }) => {
                    app.document.history.begin_drag(&app.document.skeleton);
                    app.document.curve_editor.drag_dirty = false;
                    app.document.curve_editor.active_channel = channel;
                    app.document.curve_editor.drag = DragAction::MoveHandle {
                        channel,
                        key_index,
                        is_out,
                    };
                }
                Some(HoverTarget::Key { channel, key_index }) => {
                    app.document.history.begin_drag(&app.document.skeleton);
                    app.document.curve_editor.drag_dirty = false;
                    app.document.curve_editor.active_channel = channel;
                    let sk = SelectedKey { channel, index: key_index };
                    if !app.document.curve_editor.is_selected(channel, key_index) {
                        if additive {
                            app.document.curve_editor.selected_keys.push(sk);
                        } else {
                            app.document.curve_editor.selected_keys = vec![sk];
                        }
                    }
                    let mut snapshots = Vec::new();
                    let mut live_indices = Vec::new();
                    for sel in &app.document.curve_editor.selected_keys {
                        if let Some(k) = channel_data[sel.channel.index()].get(sel.index) {
                            snapshots.push((sel.channel, sel.index, k.time, k.value));
                            live_indices.push((sel.channel, sel.index));
                        }
                    }
                    app.document.curve_editor.drag = DragAction::MoveKeys {
                        start_pos: pos,
                        snapshots,
                        live_indices,
                    };
                }
                Some(HoverTarget::Curve { channel, seg_index, u_param }) => {
                    app.document.history.begin_drag(&app.document.skeleton);
                    app.document.curve_editor.drag_dirty = false;
                    app.document.curve_editor.active_channel = channel;
                    // 自动选中该段两端控制点以实时露出手柄
                    app.document.curve_editor.selected_keys = vec![
                        SelectedKey { channel, index: seg_index },
                        SelectedKey { channel, index: seg_index + 1 },
                    ];
                    app.document.curve_editor.drag = DragAction::DragCurveBody {
                        channel,
                        seg_index,
                        u_param,
                        prev_ptr: pos,
                    };
                }
                None => {
                    app.document.curve_editor.drag = DragAction::BoxSelect { start: pos };
                }
            }
        }
    }

    // 持续拖拽更新
    if (response.dragged_by(egui::PointerButton::Primary)
        || response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary))
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
    {
        let drag_clone = app.document.curve_editor.drag.clone();
        match drag_clone {
            DragAction::None | DragAction::BoxSelect { .. } => {}
            DragAction::ScrubRuler => {
                let t = view.x_to_t(pos.x).clamp(0.0, duration);
                app.seek_to_time(t);
            }
            DragAction::Pan {
                start_pos,
                orig_t_min,
                orig_t_max,
                orig_v_min,
                orig_v_max,
            } => {
                let delta = pos - start_pos;
                let dt = -delta.x / view.plot_rect.width().max(1.0) * (orig_t_max - orig_t_min);
                let dv = delta.y / view.plot_rect.height().max(1.0) * (orig_v_max - orig_v_min);
                app.document.curve_editor.view_t_min = orig_t_min + dt;
                app.document.curve_editor.view_t_max = orig_t_max + dt;
                app.document.curve_editor.view_v_min = orig_v_min + dv;
                app.document.curve_editor.view_v_max = orig_v_max + dv;
            }
            DragAction::MoveKeys {
                start_pos,
                snapshots,
                mut live_indices,
            } => {
                let mut delta = pos - start_pos;
                // 按住 Shift 锁定单轴拖拽（仅水平移时间或仅竖直改数值）
                if shift {
                    if delta.x.abs() >= delta.y.abs() {
                        delta.y = 0.0;
                    } else {
                        delta.x = 0.0;
                    }
                }
                let dt = delta.x / view.plot_rect.width().max(1.0) * (view.t_max - view.t_min);
                let dv = -delta.y / view.plot_rect.height().max(1.0) * (view.v_max - view.v_min);

                if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
                    app.switch_editor_mode(EditorMode::Animate);
                }
                app.document.playing = false;
                for (i, &(ch, _orig_idx, orig_t, orig_v)) in snapshots.iter().enumerate() {
                    let cur_idx = live_indices[i].1;
                    let prev_t = read_channel_keys(&app.document.skeleton, anim_idx, target, ch)
                        .get(cur_idx)
                        .map(|k| k.time);
                    let new_t = (orig_t + dt).max(0.0);
                    let new_v = orig_v + dv;
                    let updated = update_key_time_value(
                        &mut app.document.skeleton,
                        anim_idx,
                        target,
                        ch,
                        cur_idx,
                        new_t,
                        new_v,
                    );
                    if let Some(old_t) = prev_t {
                        app.document.curve_editor
                            .move_tangent_mode(target, ch, old_t, new_t);
                    }
                    for (axis, index) in &mut live_indices {
                        if axis.track() != ch.track() { continue; }
                        if *index == cur_idx { *index = updated; }
                        else if cur_idx < *index && *index <= updated { *index -= 1; }
                        else if updated <= *index && *index < cur_idx { *index += 1; }
                    }
                }
                app.document.curve_editor.selected_keys = live_indices
                    .iter()
                    .map(|&(channel, index)| SelectedKey { channel, index })
                    .collect();
                app.document.curve_editor.drag = DragAction::MoveKeys {
                    start_pos,
                    snapshots,
                    live_indices,
                };
                app.document.curve_editor.drag_dirty = true;
                app.refresh_pose();
            }
            DragAction::MoveHandle {
                channel,
                key_index,
                is_out,
            } => {
                let target_t = view.x_to_t(pos.x);
                let target_v = view.y_to_v(pos.y);
                let keys = read_channel_keys(&app.document.skeleton, anim_idx, target, channel);
                let (key_time, cur_curve) = keys
                    .get(key_index)
                    .map(|k| (k.time, k.curve))
                    .unwrap_or((0.0, Curve::Linear));
                let mode = app
                    .document.curve_editor
                    .tangent_mode_for(target, channel, key_time, cur_curve);
                if alt {
                    app.document.curve_editor
                        .set_tangent_mode(target, channel, key_time, TangentMode::Broken);
                } else if matches!(mode, TangentMode::Linear | TangentMode::Step) {
                    app.document.curve_editor
                        .set_tangent_mode(target, channel, key_time, TangentMode::Aligned);
                }
                if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
                    app.switch_editor_mode(EditorMode::Animate);
                }
                app.document.playing = false;
                apply_handle_drag(
                    &mut app.document.skeleton,
                    anim_idx,
                    target,
                    channel,
                    key_index,
                    is_out,
                    target_t,
                    target_v,
                    mode,
                    alt,
                );
                app.document.curve_editor.drag_dirty = true;
                app.refresh_pose();
            }
            DragAction::DragCurveBody {
                channel,
                seg_index,
                u_param,
                prev_ptr,
            } => {
                let step = pos - prev_ptr;
                if step.length_sq() > 0.04 {
                    let dt = step.x / view.plot_rect.width().max(1.0) * (view.t_max - view.t_min);
                    let dv = -step.y / view.plot_rect.height().max(1.0) * (view.v_max - view.v_min);
                    if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
                        app.switch_editor_mode(EditorMode::Animate);
                    }
                    app.document.playing = false;
                    let bent = apply_curve_body_drag(
                        &mut app.document.skeleton,
                        anim_idx,
                        target,
                        channel,
                        seg_index,
                        u_param,
                        dt,
                        dv,
                    );
                    if bent {
                        app.document.curve_editor.drag = DragAction::DragCurveBody {
                            channel,
                            seg_index,
                            u_param,
                            prev_ptr: pos,
                        };
                        app.document.curve_editor.drag_dirty = true;
                        app.refresh_pose();
                    } else if step.y.abs() > 2.0 {
                        // 水平等值段向上下拖拽时，无缝在光标处插入控制点并转入拖点弯曲
                        let t = view.x_to_t(pos.x).max(0.0);
                        let v = view.y_to_v(pos.y);
                        if let Some(new_idx) = insert_key_on_channel(
                            &mut app.document.skeleton,
                            anim_idx,
                            target,
                            channel,
                            t,
                            v,
                            Curve::EASE_IN_OUT,
                            false,
                        ) {
                            app.document.curve_editor.selected_keys = vec![SelectedKey {
                                channel,
                                index: new_idx,
                            }];
                            app.document.curve_editor.drag = DragAction::MoveKeys {
                                start_pos: pos,
                                snapshots: vec![(channel, new_idx, t, v)],
                                live_indices: vec![(channel, new_idx)],
                            };
                            app.document.curve_editor.drag_dirty = true;
                            app.refresh_pose();
                        }
                    }
                }
            }
        }
    }

    // 结束拖拽：完成框选或提交 Undo 历史点
    if response.drag_stopped_by(egui::PointerButton::Primary)
        || response.drag_stopped_by(egui::PointerButton::Middle)
        || response.drag_stopped_by(egui::PointerButton::Secondary)
    {
        let finished = std::mem::replace(&mut app.document.curve_editor.drag, DragAction::None);
        match finished {
            DragAction::BoxSelect { start } => {
                if let Some(end) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos()) {
                    let sel_rect = Rect::from_two_pos(start, end);
                    if sel_rect.width() > 4.0 || sel_rect.height() > 4.0 {
                        let mut picked = if additive {
                            app.document.curve_editor.selected_keys.clone()
                        } else {
                            Vec::new()
                        };
                        for &ch in CurveChannel::for_target(target) {
                            if !app.document.curve_editor.is_channel_visible(ch) {
                                continue;
                            }
                            for (ki, k) in channel_data[ch.index()].iter().enumerate() {
                                let sp = view.to_screen(k.time, k.value);
                                let sk = SelectedKey { channel: ch, index: ki };
                                if sel_rect.contains(sp) && !picked.contains(&sk) {
                                    picked.push(sk);
                                }
                            }
                        }
                        if let Some(last) = picked.last() {
                            app.document.curve_editor.active_channel = last.channel;
                        }
                        app.document.curve_editor.selected_keys = picked;
                    }
                }
            }
            DragAction::MoveKeys { .. }
            | DragAction::MoveHandle { .. }
            | DragAction::DragCurveBody { .. } => {
                app.document.history.end_drag(app.document.curve_editor.drag_dirty);
                app.document.curve_editor.drag_dirty = false;
            }
            DragAction::None | DragAction::Pan { .. } | DragAction::ScrubRuler => {}
        }
    }
}

// 删除当前全部选中的曲线控制点
pub(super) fn delete_selected_keys(app: &mut SericApp) {
    let Some(anim_idx) = app.document.instance.current_animation else {
        return;
    };
    if app.document.curve_editor.selected_keys.is_empty() {
        return;
    }
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    let del_times: Vec<(CurveChannel, f32)> = app
        .document
        .curve_editor
        .selected_keys
        .iter()
        .filter_map(|sk| {
            read_channel_keys(&app.document.skeleton, anim_idx, target, sk.channel)
                .get(sk.index)
                .map(|k| (sk.channel, k.time))
        })
        .collect();
    app.push_history_snapshot();
    let mut total = 0usize;
    let track_roots: &[CurveChannel] = match target {
        CurveTarget::Bone(_) => &[
            CurveChannel::PosX,
            CurveChannel::ScaleX,
            CurveChannel::ShearX,
            CurveChannel::Rotate,
        ],
        CurveTarget::PathConstraint(_) => &[
            CurveChannel::PathPosition,
            CurveChannel::PathSpacing,
            CurveChannel::PathMixRotate,
        ],
    };
    for &ch in track_roots {
        let idxs: Vec<usize> = app
            .document.curve_editor
            .selected_keys
            .iter()
            .filter(|k| k.channel.track() == ch)
            .map(|k| k.index)
            .collect();
        if !idxs.is_empty() {
            total += delete_channel_keys(&mut app.document.skeleton, anim_idx, target, ch, idxs);
        }
    }
    for (ch, kt) in del_times {
        app.document.curve_editor.remove_tangent_mode(target, ch, kt);
    }
    app.document.curve_editor.selected_keys.clear();
    if total > 0 {
        app.refresh_pose();
        app.status_message = format!("已删除 {total} 个曲线控制点");
    }
}

// 将指定切线模式批量应用到所有选中的控制点
pub(super) fn apply_tangent_mode_to_selected(app: &mut SericApp, mode: TangentMode) {
    let Some(anim_idx) = app.document.instance.current_animation else {
        return;
    };
    if app.document.curve_editor.selected_keys.is_empty() {
        return;
    }
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    app.push_history_snapshot();
    let selected = app.document.curve_editor.selected_keys.clone();
    for sk in selected {
        let keys = read_channel_keys(&app.document.skeleton, anim_idx, target, sk.channel);
        if let Some(k) = keys.get(sk.index) {
            app.document.curve_editor
                .set_tangent_mode(target, sk.channel, k.time, mode);
        }
        match mode {
            TangentMode::Auto => {
                apply_auto_smooth_key(&mut app.document.skeleton, anim_idx, target, sk.channel, sk.index);
            }
            TangentMode::Linear => {
                set_key_curve(&mut app.document.skeleton, anim_idx, target, sk.channel, sk.index, Curve::Linear);
            }
            TangentMode::Step => {
                set_key_curve(&mut app.document.skeleton, anim_idx, target, sk.channel, sk.index, Curve::Step);
            }
            TangentMode::Aligned | TangentMode::Broken => {
                if let Some(k) = keys.get(sk.index)
                    && !matches!(k.curve, Curve::Bezier { .. })
                {
                    set_key_curve(
                        &mut app.document.skeleton,
                        anim_idx,
                        target,
                        sk.channel,
                        sk.index,
                        Curve::EASE_IN_OUT,
                    );
                }
            }
        }
    }
    app.refresh_pose();
}

// 将扁平水平切线应用到选中的控制点
pub(super) fn apply_flat_to_selected(app: &mut SericApp) {
    let Some(anim_idx) = app.document.instance.current_animation else {
        return;
    };
    if app.document.curve_editor.selected_keys.is_empty() {
        return;
    }
    let target = app
        .document
        .curve_editor
        .active_target(app.selection.selected_bone, &app.document.skeleton);
    app.push_history_snapshot();
    let selected = app.document.curve_editor.selected_keys.clone();
    for sk in selected {
        if let Some(k) = read_channel_keys(&app.document.skeleton, anim_idx, target, sk.channel).get(sk.index) {
            app.document.curve_editor
                .set_tangent_mode(target, sk.channel, k.time, TangentMode::Aligned);
        }
        apply_flat_tangents(&mut app.document.skeleton, anim_idx, target, sk.channel, sk.index);
    }
    app.refresh_pose();
}

// 右键弹出菜单（添加/删除控制点、切线模式与画布适配）
fn show_context_menu(app: &mut SericApp, ui: &egui::Ui) {
    let Some(menu) = app.document.curve_editor.context_menu else {
        return;
    };
    let lang = app.config.language;
    let mut close = false;
    let area = egui::Area::new(egui::Id::new("curve_editor_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu.screen_pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .fill(theme::palette().bg_subpanel)
                .stroke(Stroke::new(1.0_f32, theme::palette().border_subtle))
                .corner_radius(CornerRadius::same(5))
                .show(ui, |ui| {
                    ui.set_min_width(184.0);
                    if menu.hit_key.is_some() {
                        if svg_icons::svg_menu_item(ui, SvgIcon::Curve, theme::palette().accent_primary, lang.text("自动平滑 (Auto)", "Clamped Auto"), None).clicked() {
                            apply_tangent_mode_to_selected(app, TangentMode::Auto);
                            close = true;
                        }
                        if svg_icons::svg_menu_item(ui, SvgIcon::Link, theme::palette().accent_primary, lang.text("镜像对齐 (Aligned)", "Aligned"), None).clicked() {
                            apply_tangent_mode_to_selected(app, TangentMode::Aligned);
                            close = true;
                        }
                        if svg_icons::svg_menu_item(ui, SvgIcon::MeshKnife, theme::palette().accent_warm, lang.text("自由折角 (Broken)", "Broken"), None).clicked() {
                            apply_tangent_mode_to_selected(app, TangentMode::Broken);
                            close = true;
                        }
                        if svg_icons::svg_menu_item(ui, SvgIcon::ArrowRight, theme::palette().text_primary, lang.text("扁平切线 (Flat)", "Flat"), None).clicked() {
                            apply_flat_to_selected(app);
                            close = true;
                        }
                        ui.separator();
                        if svg_icons::svg_menu_item(ui, SvgIcon::FalloffLinear, theme::palette().text_primary, lang.text("线性 (Linear)", "Linear"), None).clicked() {
                            apply_tangent_mode_to_selected(app, TangentMode::Linear);
                            close = true;
                        }
                        if svg_icons::svg_menu_item(ui, SvgIcon::FalloffHard, theme::palette().text_muted, lang.text("阶梯 (Step)", "Constant / Step"), None).clicked() {
                            apply_tangent_mode_to_selected(app, TangentMode::Step);
                            close = true;
                        }
                        ui.separator();
                        if svg_icons::svg_menu_item(ui, SvgIcon::Trash, theme::AUTO_KEY_RED, lang.text("删除控制点", "Delete Control Point"), Some("Del")).clicked() {
                            delete_selected_keys(app);
                            close = true;
                        }
                    } else {
                        if svg_icons::svg_menu_item(ui, SvgIcon::KeyAdd, Color32::from_rgb(92, 224, 152), lang.text("在此添加控制点", "Add Keyframe"), None)
                            .clicked()
                            && let Some(ai) = app.document.instance.current_animation
                        {
                            let target = app
                                .document
                                .curve_editor
                                .active_target(app.selection.selected_bone, &app.document.skeleton);
                            app.push_history_snapshot();
                            if app.view.mode != EditorMode::Animate || app.mesh.mesh_edit_mode {
                                app.switch_editor_mode(EditorMode::Animate);
                            }
                            if let Some(idx) = insert_key_on_channel(
                                &mut app.document.skeleton,
                                ai,
                                target,
                                menu.channel,
                                menu.time,
                                menu.value,
                                app.document.active_curve,
                                true,
                            ) {
                                app.document.curve_editor.selected_keys = vec![SelectedKey {
                                    channel: menu.channel,
                                    index: idx,
                                }];
                                app.document.curve_editor.set_tangent_mode(
                                    target,
                                    menu.channel,
                                    menu.time,
                                    TangentMode::Aligned,
                                );
                                app.document.curve_editor.set_channel_visible(menu.channel, true);
                                app.refresh_pose();
                            }
                            close = true;
                        }
                        if svg_icons::svg_menu_item(ui, SvgIcon::FitView, theme::palette().text_primary, lang.text("适配画布视野", "Frame Curves"), None).clicked() {
                            auto_fit_view(app);
                            close = true;
                        }
                    }
                });
        });

    if close
        || (ui.input(|i| i.pointer.any_pressed())
            && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| !area.response.rect.contains(p)))
    {
        app.document.curve_editor.context_menu = None;
    }
}

fn ordered_channels(target: CurveTarget, active: CurveChannel) -> Vec<CurveChannel> {
    let all = CurveChannel::for_target(target);
    let mut list = Vec::with_capacity(all.len());
    if all.contains(&active) {
        list.push(active);
    }
    for &ch in all {
        if ch != active {
            list.push(ch);
        }
    }
    list
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq <= 1e-4 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}
