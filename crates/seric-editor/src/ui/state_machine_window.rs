// 交互式动画状态机、1D 混合树可视化编排与按键试玩台（原生深浅主题融入，支持键盘实时操控角色）

use crate::app::{SericApp, WorkMode};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};
use seric_core::{
    AnimStateNode, Blend1DStop, BlendTree1D, CompareOp, PlaytestKeyAction, StateMachineData,
    StateParam, StateParamKind, StateTransition, TransitionCondition, Vec2 as CoreVec2,
};

#[derive(Clone, Default)]
struct SmUiState {
    selected_state: Option<usize>,
    selected_transition: Option<usize>,
    linking_from: Option<usize>,
    new_param_name: String,
    pan: Vec2,
}

fn load_sm_ui(ctx: &egui::Context) -> SmUiState {
    ctx.data(|d| d.get_temp(egui::Id::new("seric_sm_ui_state")).unwrap_or_default())
}

fn save_sm_ui(ctx: &egui::Context, st: SmUiState) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("seric_sm_ui_state"), st));
}

//按所配置的键名读取试玩输入。
fn key_from_name(name: &str) -> Option<egui::Key> {
    if name.trim().eq_ignore_ascii_case("space") {
        Some(egui::Key::Space)
    } else {
        egui::Key::from_name(name.trim())
    }
}

//试玩按键只改变当前实例，按住的同名参数优先于已释放的按键。
pub fn step_state_machine_playtest(app: &mut SericApp, ctx: &egui::Context, dt: f32) {
    if !app.panels.state_machine_playtest { return; }
    let Some(sm) = &app.document.skeleton.state_machine else {
        stop_state_machine_playtest(app);
        return;
    };
    if !app.panels.show_state_machine_window || !app.document.playing || app.work_mode() != WorkMode::Animate
        || sm.states.is_empty() || app.document.skeleton.animations.is_empty()
    {
        stop_state_machine_playtest(app);
        return;
    }
    let mut rt = std::mem::take(&mut app.document.instance.state_machine_rt);
    let keyboard_captured = ctx.wants_keyboard_input();
    ctx.input(|input| {
        for rule in &sm.key_bindings {
            if let PlaytestKeyAction::HoldFloat { param, released_value, .. } = &rule.action {
                rt.set_float(param, *released_value);
            }
        }
        if keyboard_captured { return; }
        for rule in &sm.key_bindings {
            let Some(key) = key_from_name(&rule.key_name) else { continue };
            match &rule.action {
                PlaytestKeyAction::HoldFloat { param, pressed_value, flip_x, .. } if input.key_down(key) => {
                    rt.set_float(param, *pressed_value);
                    if *flip_x != 0 { rt.facing_x = Some(*flip_x); }
                }
                PlaytestKeyAction::ToggleBool { param } if input.key_pressed(key) => {
                    if let Some(value) = rt.resolve_bool(sm, param) { rt.set_bool(param, !value); }
                }
                PlaytestKeyAction::FireTrigger { param } if input.key_pressed(key) => rt.fire_trigger(param),
                _ => {}
            }
        }
    });
    let previous_state = rt.active_state;
    rt.step(sm, &app.document.skeleton, &mut app.document.instance, dt);
    if rt.active_state != previous_state {
        app.tutorial.push_event("sm_transitioned");
        if rt.last_transition.and_then(|i| sm.transitions.get(i)).is_some_and(|transition| {
            transition.conditions.iter().any(|condition| matches!(condition, TransitionCondition::Trigger { param } if param == "attack"))
        }) {
            app.tutorial.push_event("sm_attack_played");
        }
    }
    app.document.instance.state_machine_rt = rt;
    ctx.request_repaint();
}

//退出试玩时清除临时输入并停在当前帧。
pub fn stop_state_machine_playtest(app: &mut SericApp) {
    app.panels.state_machine_playtest = false;
    app.document.playing = false;
    let rt = &mut app.document.instance.state_machine_rt;
    rt.facing_x = None;
    rt.float_overrides.clear();
    rt.bool_overrides.clear();
    rt.active_triggers.clear();
    app.refresh_pose();
}

//试玩通过动画模式的统一入口展开时间轴。
fn start_state_machine_playtest(app: &mut SericApp) {
    app.set_work_mode(WorkMode::Animate);
    if let Some(sm) = &app.document.skeleton.state_machine {
        let mut rt = std::mem::take(&mut app.document.instance.state_machine_rt);
        rt.reset(sm, &app.document.skeleton, &mut app.document.instance);
        app.document.instance.state_machine_rt = rt;
    }
    app.panels.state_machine_playtest = true;
    app.document.playing = true;
}

// 渲染「动画状态机与试玩台」窗口主体
pub fn show_state_machine_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let before = app.document.skeleton.state_machine.clone();
    let revision = app.document.history.revision();
    draw_state_machine(app, ui);
    let key = egui::Id::new(("sm_edit", app.document.id));
    let gesture = ui.ctx().dragged_id().or_else(|| ui.memory(|m| m.focused()));
    let previous = ui.data(|data| data.get_temp::<(egui::Id, u64)>(key));
    let changed = before != app.document.skeleton.state_machine;
    if changed && revision == app.document.history.revision() {
        if gesture.is_some_and(|id| previous == Some((id, revision))) {
            app.document.history.continue_edit();
        } else {
            let mut snapshot = app.document.skeleton.clone();
            snapshot.state_machine = before;
            app.document.history.record(snapshot);
        }
    }
    ui.data_mut(|data| {
        if let Some(id) = gesture && (changed || previous == Some((id, revision))) {
            data.insert_temp(key, (id, app.document.history.revision()));
        } else {
            data.remove::<(egui::Id, u64)>(key);
        }
    });
}

//绘制状态机工具栏、画布与属性区。
fn draw_state_machine(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let mut ui_st = load_sm_ui(ui.ctx());

    // 1. 顶部工具条
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let has_sm = app.document.skeleton.state_machine.is_some();
        let play_on = app.panels.state_machine_playtest;

        if has_sm {
            let play_resp = svg_icons::svg_chip_btn(
                ui,
                if play_on { SvgIcon::Pause } else { SvgIcon::Play },
                if play_on { Color32::WHITE } else { Color32::from_rgb(76, 206, 146) },
                if play_on {
                    lang.text("停止试玩", "Stop Playtest")
                } else {
                    lang.text("开启键盘试玩", "Start Playtest")
                },
                play_on,
                Color32::from_rgb(38, 152, 108),
                lang.text(
                    "开启后可用键盘 A/D/Space/J 等直接操控画布中的角色实时跑跳挥斩",
                    "Drive the live character in viewport with keyboard controls",
                ),
            );
            app.record_tutorial_menu_item_target("btn_sm_playtest", play_resp.rect);
            if play_resp.clicked() {
                if play_on {
                    stop_state_machine_playtest(app);
                } else {
                    start_state_machine_playtest(app);
                }
            }
        }

        let autogen_resp = svg_icons::svg_chip_btn(
            ui,
            SvgIcon::StateMachine,
            pal.accent_primary,
            lang.text("智能生成状态机", "Auto Generate"),
            false,
            pal.accent_primary,
            lang.text("根据当前骨架已有动画自动生成节点、过渡连线与试玩快捷键", "Auto-build nodes, transitions & playtest keys from current animations"),
        );
        app.record_tutorial_menu_item_target("btn_sm_autogen", autogen_resp.rect);
        if autogen_resp.clicked() {
            app.push_history_snapshot();
            let sm = StateMachineData::auto_generate_from_skeleton(&app.document.skeleton);
            let mut rt = std::mem::take(&mut app.document.instance.state_machine_rt);
            rt.reset(&sm, &app.document.skeleton, &mut app.document.instance);
            app.document.instance.state_machine_rt = rt;
            app.document.skeleton.state_machine = Some(sm);
            app.tutorial.push_event("sm_initialized");
            ui_st.selected_state = Some(0);
            ui_st.selected_transition = None;
            ui_st.linking_from = None;
            app.status_message = "已根据现有动画智能生成状态机与试玩按键".to_string();
        }

        if has_sm {
            if theme::tidy_button(ui, lang.text("+ 添加状态", "+ Add State"), 82.0).clicked()
                && !app.document.skeleton.animations.is_empty()
            {
                app.push_history_snapshot();
                if let Some(ref mut sm) = app.document.skeleton.state_machine {
                    let n = sm.states.len();
                    let ai = n % app.document.skeleton.animations.len();
                    sm.states.push(AnimStateNode {
                        name: app.document.skeleton.animations[ai].name.clone(),
                        anim_index: ai,
                        looping: true,
                        speed: 1.0,
                        pos: CoreVec2::new(100.0 + (n as f32 % 3.0) * 190.0, 90.0 + (n / 3) as f32 * 96.0),
                        blend_1d: None,
                    });
                    ui_st.selected_state = Some(n);
                    ui_st.selected_transition = None;
                }
            }
            if theme::tidy_button(ui, lang.text("重置入口", "Reset"), 72.0).clicked()
                && let Some(ref sm) = app.document.skeleton.state_machine
            {
                let mut rt = std::mem::take(&mut app.document.instance.state_machine_rt);
                rt.reset(sm, &app.document.skeleton, &mut app.document.instance);
                app.document.instance.state_machine_rt = rt;
            }
        }
    });

    ui.add_space(6.0);
    if app.document.skeleton.state_machine.is_none() {
        egui::Frame::new()
            .fill(pal.bg_subpanel)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    svg_icons::svg_inline(ui, SvgIcon::StateMachine, 32.0, pal.accent_primary);
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(lang.text("尚未为此骨架配置动画状态机", "No State Machine Yet"))
                            .size(14.0)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(lang.text(
                            "点击上方「智能生成状态机」，自动识别待机、移动与攻击动作，即可在视口用键盘直接试玩衔接效果并随 .srb 一起导出。",
                            "Click Auto Generate above to build a playable state graph from your animations and export it inside .srb.",
                        ))
                        .size(11.5)
                        .color(pal.text_muted),
                    );
                });
            });
        save_sm_ui(ui.ctx(), ui_st);
        return;
    }

    let anim_names: Vec<String> = app
        .document
        .skeleton
        .animations
        .iter()
        .map(|a| a.name.clone())
        .collect();
    let total_w = ui.available_width();
    let right_w = (total_w * 0.36).clamp(250.0, 320.0);
    let left_w = (total_w - right_w - 10.0).max(260.0);
    let body_h = (ui.available_height() - 4.0).max(260.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        // 左侧：可视化状态节点画布
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, body_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                draw_state_graph_canvas(app, ui, &mut ui_st, Vec2::new(left_w, body_h));
            },
        );

        // 右侧：实时参数试玩区 + 节点/连线属性编辑区
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, body_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("sm_inspector_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        show_sm_params_and_playtest(app, ui, &mut ui_st);
                        ui.add_space(6.0);
                        show_sm_selection_inspector(app, ui, &mut ui_st, &anim_names);
                    });
            },
        );
    });

    save_sm_ui(ui.ctx(), ui_st);
}

// 绘制交互式状态机节点连线画布（支持节点拖拽、点击连线、运行态进度条与过渡脉冲高亮）
fn draw_state_graph_canvas(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    ui_st: &mut SmUiState,
    size: Vec2,
) {
    let lang = app.config.language;
    let pal = theme::palette();
    let (rect, bg_resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(8), pal.bg_input);
    painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, pal.border_subtle), StrokeKind::Inside);

    // 柔和点阵背景
    let dot_col = Color32::from_rgba_unmultiplied(pal.text_muted.r(), pal.text_muted.g(), pal.text_muted.b(), 44);
    let step = 22.0;
    let ox = ui_st.pan.x.rem_euclid(step);
    let oy = ui_st.pan.y.rem_euclid(step);
    let mut y = rect.top() + oy;
    while y < rect.bottom() {
        let mut x = rect.left() + ox;
        while x < rect.right() {
            painter.circle_filled(Pos2::new(x, y), 1.0, dot_col);
            x += step;
        }
        y += step;
    }

    // 中键或空白区拖拽平移画布
    app.record_tutorial_menu_item_target("sm_canvas", rect);
    if bg_resp.dragged_by(egui::PointerButton::Middle) || bg_resp.dragged_by(egui::PointerButton::Secondary) {
        ui_st.pan += bg_resp.drag_delta();
    }

    let node_size = Vec2::new(148.0, 54.0);
    let active_st = app.document.instance.state_machine_rt.active_state;
    let last_tr = app.document.instance.state_machine_rt.last_transition;
    let tr_flash = app.document.instance.state_machine_rt.transition_flash;
    let play_on = app.panels.state_machine_playtest;

    let Some(sm) = app.document.skeleton.state_machine.as_ref() else {
        return;
    };
    let node_rect = |pos: CoreVec2| -> Rect {
        Rect::from_min_size(rect.min + ui_st.pan + Vec2::new(pos.x, pos.y), node_size)
    };

    // 1. 绘制有向过渡连线与条件标签
    let mut clicked_tr: Option<usize> = None;
    let ptr_pos = ui.ctx().input(|i| i.pointer.interact_pos());
    let bg_clicked = bg_resp.clicked();
    for (ti, tr) in sm.transitions.iter().enumerate() {
        let (Some(a), Some(b)) = (sm.states.get(tr.from_state), sm.states.get(tr.to_state)) else {
            continue;
        };
        let ra = node_rect(a.pos);
        let rb = node_rect(b.pos);
        let dir = (rb.center() - ra.center()).normalized();
        let perp = Vec2::new(-dir.y, dir.x) * 8.0;
        let p0 = ra.center() + dir * (node_size.x * 0.42) + perp;
        let p1 = rb.center() - dir * (node_size.x * 0.42) + perp;
        let mid = Pos2::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5) + perp * 1.1;

        let is_sel = ui_st.selected_transition == Some(ti);
        let is_flashing = last_tr == Some(ti) && tr_flash > 0.05;
        let col = if is_flashing {
            Color32::from_rgb(86, 232, 168)
        } else if is_sel {
            pal.accent_warm
        } else {
            Color32::from_rgba_unmultiplied(pal.text_muted.r(), pal.text_muted.g(), pal.text_muted.b(), 180)
        };
        let stroke = Stroke::new(if is_sel || is_flashing { 2.4_f32 } else { 1.5_f32 }, col);
        painter.add(Shape::line(vec![p0, mid, p1], stroke));

        // 箭头尖
        let arr_dir = (p1 - mid).normalized();
        let arr_perp = Vec2::new(-arr_dir.y, arr_dir.x);
        let tip_l = p1 - arr_dir * 8.0 + arr_perp * 4.5;
        let tip_r = p1 - arr_dir * 8.0 - arr_perp * 4.5;
        painter.add(Shape::convex_polygon(vec![p1, tip_l, tip_r], col, Stroke::NONE));

        // 点击检测
        if bg_clicked && let Some(pp) = ptr_pos && pp.distance(mid) < 18.0 {
            clicked_tr = Some(ti);
        }

        // 条件简标
        let cond_txt = if let Some(c) = tr.conditions.first() {
            match c {
                TransitionCondition::Float { param, op, threshold } => format!("{param}{}{threshold:.1}", op.symbol()),
                TransitionCondition::Bool { param, expected } => format!("{param}={expected}"),
                TransitionCondition::Trigger { param } => param.clone(),
            }
        } else if tr.has_exit_time {
            format!("Exit {:.0}%", tr.exit_time * 100.0)
        } else {
            format!("{:.2}s", tr.mix_duration)
        };
        let badge_r = Rect::from_center_size(mid, Vec2::new((cond_txt.len() as f32 * 6.4 + 14.0).clamp(40.0, 118.0), 16.0));
        painter.rect_filled(badge_r, CornerRadius::same(4), pal.bg_panel);
        painter.rect_stroke(badge_r, CornerRadius::same(4), Stroke::new(0.8_f32, col), StrokeKind::Inside);
        painter.text(badge_r.center(), egui::Align2::CENTER_CENTER, cond_txt, egui::FontId::proportional(9.5), col);
    }

    // 正在拉新连线时的预览虚线
    if let Some(from_i) = ui_st.linking_from
        && let Some(from_st) = sm.states.get(from_i)
        && let Some(pp) = ui.ctx().input(|i| i.pointer.hover_pos())
    {
        let p0 = node_rect(from_st.pos).center();
        painter.line_segment([p0, pp], Stroke::new(1.8_f32, pal.accent_warm));
    }

    // 2. 绘制并交互各个状态节点卡片
    let state_count = sm.states.len();
    let default_st = sm.default_state;
    let node_metas: Vec<(String, usize, CoreVec2, bool, bool)> = sm
        .states
        .iter()
        .map(|s| (s.name.clone(), s.anim_index, s.pos, s.looping, s.blend_1d.is_some()))
        .collect();
    let cur_t0_frac = app
        .document
        .instance
        .tracks
        .get(&0)
        .and_then(|e| {
            app.document
                .skeleton
                .animations
                .get(e.anim_index)
                .map(|a| (e.time / a.duration.max(0.05)).clamp(0.0, 1.0))
        })
        .unwrap_or(0.0);

    let mut dragged_node: Option<(usize, Vec2)> = None;
    let mut clicked_node: Option<usize> = None;

    for (si, (sname, anim_idx, pos, looping, has_1d)) in node_metas.iter().enumerate() {
        let nr = node_rect(*pos);
        if si == default_st {
            app.tutorial.record_menu_item_target("sm_entry", nr.intersect(rect).intersect(ui.clip_rect()));
        }
        let resp = ui.interact(nr, ui.id().with(("sm_node", si)), Sense::click_and_drag());
        if resp.clicked() {
            clicked_node = Some(si);
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            dragged_node = Some((si, resp.drag_delta()));
        }

        let is_active = play_on && active_st == si;
        let is_sel = ui_st.selected_state == Some(si);
        let border_col = if is_active {
            Color32::from_rgb(76, 224, 152)
        } else if is_sel {
            pal.accent_warm
        } else if si == default_st {
            pal.accent_primary
        } else {
            pal.border_subtle
        };

        painter.rect_filled(nr, CornerRadius::same(7), pal.bg_subpanel);
        let hdr_r = Rect::from_min_max(nr.min, Pos2::new(nr.right(), nr.top() + 20.0));
        let hdr_fill = if is_active {
            Color32::from_rgba_unmultiplied(44, 178, 122, 64)
        } else if si == default_st {
            Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), 44)
        } else {
            pal.bg_header
        };
        painter.rect_filled(hdr_r, CornerRadius::same(6), hdr_fill);
        painter.rect_stroke(nr, CornerRadius::same(7), Stroke::new(if is_active || is_sel { 1.8_f32 } else { 1.0_f32 }, border_col), StrokeKind::Inside);

        let title = if si == default_st {
            format!("★ {sname}")
        } else {
            sname.clone()
        };
        painter.text(
            Pos2::new(nr.left() + 8.0, hdr_r.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(11.0),
            pal.text_primary,
        );

        let anim_lbl = app
            .document
            .skeleton
            .animations
            .get(*anim_idx)
            .map(|a| a.name.as_str())
            .unwrap_or("—");
        let sub = if *has_1d {
            lang.text("1D 混合树", "1D Blend Tree").to_string()
        } else if *looping {
            format!("{anim_lbl} · {}", lang.text("循环", "Loop"))
        } else {
            format!("{anim_lbl} · {}", lang.text("单次", "Once"))
        };
        painter.text(
            Pos2::new(nr.left() + 8.0, nr.top() + 33.0),
            egui::Align2::LEFT_CENTER,
            sub,
            egui::FontId::proportional(10.0),
            pal.text_muted,
        );

        // 当前运行节点的实时播放进度条
        let bar_bg = Rect::from_min_max(Pos2::new(nr.left() + 8.0, nr.bottom() - 9.0), Pos2::new(nr.right() - 8.0, nr.bottom() - 4.0));
        painter.rect_filled(bar_bg, CornerRadius::same(2), pal.bg_input);
        if is_active {
            let fill_r = Rect::from_min_max(bar_bg.min, Pos2::new(bar_bg.left() + bar_bg.width() * cur_t0_frac, bar_bg.bottom()));
            painter.rect_filled(fill_r, CornerRadius::same(2), Color32::from_rgb(76, 224, 152));
        }
    }

    // 处理点击连线、节点选中与节点连线创建
    if let Some((si, delta)) = dragged_node
        && let Some(ref mut sm) = app.document.skeleton.state_machine
        && let Some(st) = sm.states.get_mut(si)
    {
        st.pos.x += delta.x;
        st.pos.y += delta.y;
        app.tutorial.push_event("sm_inspected");
    }
    if let Some(si) = clicked_node {
        app.tutorial.push_event("sm_inspected");
        if let Some(from_i) = ui_st.linking_from.take() {
            if from_i != si && from_i < state_count {
                app.push_history_snapshot();
                if let Some(ref mut sm) = app.document.skeleton.state_machine {
                    sm.transitions.push(StateTransition {
                        from_state: from_i,
                        to_state: si,
                        mix_duration: 0.16,
                        has_exit_time: false,
                        exit_time: 0.9,
                        conditions: Vec::new(),
                    });
                    ui_st.selected_transition = Some(sm.transitions.len() - 1);
                    ui_st.selected_state = None;
                }
            }
        } else {
            ui_st.selected_state = Some(si);
            ui_st.selected_transition = None;
            if si == default_st {
                app.tutorial.push_event("sm_entry_inspected");
            }
        }
    } else if let Some(ti) = clicked_tr {
        app.tutorial.push_event("sm_inspected");
        ui_st.selected_transition = Some(ti);
        ui_st.selected_state = None;
        ui_st.linking_from = None;
    } else if bg_clicked {
        ui_st.linking_from = None;
    }

    // 左下角操作提示
    let hint = if ui_st.linking_from.is_some() {
        lang.text("请点击目标状态节点完成连线（点空白取消）", "Click target state to link (click empty to cancel)")
    } else {
        lang.text("拖节点排布 · 点连线改条件 · 右键/中键拖画布", "Drag nodes · Click arrows to edit · Right/Mid-drag pan")
    };
    painter.text(
        Pos2::new(rect.left() + 8.0, rect.bottom() - 6.0),
        egui::Align2::LEFT_BOTTOM,
        hint,
        egui::FontId::proportional(10.0),
        if ui_st.linking_from.is_some() { pal.accent_warm } else { pal.text_muted },
    );
}

// 右上卡片：参数滑条/触发器与键盘试玩按键栏
fn show_sm_params_and_playtest(app: &mut SericApp, ui: &mut egui::Ui, ui_st: &mut SmUiState) {
    let lang = app.config.language;
    let pal = theme::palette();

    theme::sub_panel(ui, lang.text("参数与实时试玩控制", "Parameters & Playtest"), true, |ui| {
        let mut fire_trig: Option<String> = None;
        let mut del_param: Option<usize> = None;

        if let Some(ref mut sm) = app.document.skeleton.state_machine {
            for (pi, p) in sm.parameters.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    match &mut p.kind {
                        StateParamKind::Float { value, min, max, .. } => {
                            let avail = (ui.available_width() - 24.0).max(100.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(avail, theme::form_row_height()),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    if app.panels.state_machine_playtest {
                                        let rt = &mut app.document.instance.state_machine_rt;
                                        let mut v = rt.float_overrides.iter().find(|(k, _)| k == &p.name).map_or(*value, |(_, v)| *v);
                                        if theme::parameter_slider(ui, &mut v, *min..=*max, &p.name).changed() {
                                            rt.set_float(&p.name, v);
                                        }
                                    } else {
                                        theme::parameter_slider(ui, value, *min..=*max, &p.name);
                                    }
                                },
                            );
                        }
                        StateParamKind::Bool { value, .. } => {
                            if app.panels.state_machine_playtest {
                                let rt = &mut app.document.instance.state_machine_rt;
                                let mut v = rt.bool_overrides.iter().find(|(k, _)| k == &p.name).map_or(*value, |(_, v)| *v);
                                if ui.checkbox(&mut v, &p.name).changed() { rt.set_bool(&p.name, v); }
                            } else {
                                ui.checkbox(value, &p.name);
                            }
                        }
                        StateParamKind::Trigger => {
                            let btn_w = (ui.available_width() - 28.0).max(80.0);
                            let trigger = theme::tidy_button(ui, &format!("▶ {} ({})", lang.text("触发", "Fire"), p.name), btn_w);
                            if p.name == "attack" {
                                app.tutorial.record_menu_item_target("sm_fire_trigger", trigger.rect.intersect(ui.clip_rect()));
                            }
                            if trigger.clicked() {
                                fire_trig = Some(p.name.clone());
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if svg_icons::svg_icon_btn(ui, SvgIcon::Trash, 11.0, pal.text_muted, lang.text("删除参数", "Delete")).clicked() {
                            del_param = Some(pi);
                        }
                    });
                });
            }

            if let Some(pi) = del_param {
                sm.parameters.remove(pi);
            }

            // 试玩键盘热键 Chips（既可按键盘，也可鼠标直接点按测试）
            if !sm.key_bindings.is_empty() {
                ui.separator();
                ui.label(egui::RichText::new(lang.text("试玩热键（开启试玩后可用键盘直操）", "Playtest Hotkeys")).size(10.5).color(pal.text_muted));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for rule in &sm.key_bindings {
                        let lbl = format!("[{}] {}", rule.key_name, rule.label);
                        if ui.small_button(lbl).clicked()
                            && let PlaytestKeyAction::FireTrigger { param } = &rule.action
                        {
                            fire_trig = Some(param.clone());
                        }
                    }
                });
            }

            // 新增参数行
            ui.separator();
            theme::form_row_with_label_w(ui, lang.text("新参数", "Param"), 44.0, |ui, w| {
                ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut ui_st.new_param_name).hint_text("speed / hit"));
            });
            ui.add_space(3.0);
            let name_clean = ui_st.new_param_name.trim().to_string();
            let fallback_n = format!("param_{}", sm.parameters.len() + 1);
            let next_name = if name_clean.is_empty() { fallback_n } else { name_clean };
            theme::equal_columns_row(ui, 3, 4.0, |ui, ci, w| match ci {
                0 => {
                    if theme::tidy_button(ui, "+ Float", w).clicked() {
                        sm.parameters.push(StateParam {
                            name: next_name.clone(),
                            kind: StateParamKind::Float { value: 0.0, default_value: 0.0, min: 0.0, max: 1.0 },
                        });
                        ui_st.new_param_name.clear();
                    }
                }
                1 => {
                    if theme::tidy_button(ui, "+ Bool", w).clicked() {
                        sm.parameters.push(StateParam {
                            name: next_name.clone(),
                            kind: StateParamKind::Bool { value: false, default_value: false },
                        });
                        ui_st.new_param_name.clear();
                    }
                }
                _ => {
                    if theme::tidy_button(ui, "+ Trigger", w).clicked() {
                        sm.parameters.push(StateParam {
                            name: next_name.clone(),
                            kind: StateParamKind::Trigger,
                        });
                        ui_st.new_param_name.clear();
                    }
                }
            });
        }

        if let Some(trig) = fire_trig {
            if !app.panels.state_machine_playtest {
                start_state_machine_playtest(app);
            }
            app.document.instance.state_machine_rt.fire_trigger(&trig);
        }
    });
}

// 右下卡片：选中状态节点或选中过渡连线的参数编辑
fn show_sm_selection_inspector(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    ui_st: &mut SmUiState,
    anim_names: &[String],
) {
    let lang = app.config.language;
    let pal = theme::palette();

    if let Some(si) = ui_st.selected_state {
        let valid = app
            .document
            .skeleton
            .state_machine
            .as_ref()
            .is_some_and(|sm| si < sm.states.len());
        if !valid {
            ui_st.selected_state = None;
            return;
        }
        theme::sub_panel(ui, lang.text("选中状态属性", "Selected State"), true, |ui| {
            let mut do_link = false;
            let mut do_default = false;
            let mut do_delete = false;

            if let Some(ref mut sm) = app.document.skeleton.state_machine {
                let float_params: Vec<String> = sm
                    .parameters
                    .iter()
                    .filter(|p| matches!(p.kind, StateParamKind::Float { .. }))
                    .map(|p| p.name.clone())
                    .collect();
                let st = &mut sm.states[si];
                theme::form_row(ui, lang.text("状态名", "Name"), |ui, w| {
                    ui.add_sized([w, theme::form_row_height()], egui::TextEdit::singleline(&mut st.name));
                });
                let cur_anim = anim_names.get(st.anim_index).cloned().unwrap_or_default();
                theme::form_combo(ui, "sm_state_anim", lang.text("动画", "Anim"), cur_anim, |ui| {
                    for (ai, an) in anim_names.iter().enumerate() {
                        ui.selectable_value(&mut st.anim_index, ai, an);
                    }
                });
                theme::form_pair_row(
                    ui,
                    lang.text("倍速", "Speed"),
                    |ui, w| ui.add_sized([w, theme::form_row_height()], egui::DragValue::new(&mut st.speed).range(0.05..=4.0).speed(0.05).suffix("x")),
                    lang.text("循环", "Loop"),
                    |ui, _| { ui.checkbox(&mut st.looping, ""); },
                );

                // 可选 1D 混合树开关与停靠点编辑
                let mut use_1d = st.blend_1d.is_some();
                if ui.checkbox(&mut use_1d, lang.text("启用 1D 混合树 (如 待机↔奔跑)", "Enable 1D Blend Tree")).changed() {
                    if use_1d {
                        let p = float_params.first().cloned().unwrap_or_else(|| "speed".to_string());
                        let second = (st.anim_index + 1).min(anim_names.len().saturating_sub(1));
                        st.blend_1d = Some(BlendTree1D {
                            param: p,
                            stops: vec![
                                Blend1DStop { threshold: 0.0, anim_index: st.anim_index },
                                Blend1DStop { threshold: 1.0, anim_index: second },
                            ],
                        });
                    } else {
                        st.blend_1d = None;
                    }
                }
                if let Some(ref mut bt) = st.blend_1d {
                    let cur_p = bt.param.clone();
                    theme::form_combo(ui, "sm_1d_param", lang.text("驱动参数", "Param"), &cur_p, |ui| {
                        for fp in &float_params {
                            ui.selectable_value(&mut bt.param, fp.clone(), fp);
                        }
                    });
                    for (k, stop) in bt.stops.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_sized([52.0, 20.0], egui::DragValue::new(&mut stop.threshold).speed(0.05));
                            let an = anim_names.get(stop.anim_index).cloned().unwrap_or_default();
                            egui::ComboBox::from_id_salt(("sm_1d_stop", si, k))
                                .width((ui.available_width() - 6.0).max(80.0))
                                .selected_text(an)
                                .show_ui(ui, |ui| {
                                    for (ai, name) in anim_names.iter().enumerate() {
                                        ui.selectable_value(&mut stop.anim_index, ai, name);
                                    }
                                });
                        });
                    }
                }

                ui.add_space(4.0);
                theme::equal_columns_row(ui, 3, 5.0, |ui, ci, w| match ci {
                    0 => {
                        if theme::tidy_button(ui, lang.text("+ 拉连线", "+ Link"), w).clicked() {
                            do_link = true;
                        }
                    }
                    1 => {
                        if theme::tidy_button(ui, lang.text("设为入口", "Set Entry"), w).clicked() {
                            do_default = true;
                        }
                    }
                    _ => {
                        if theme::tidy_button(ui, lang.text("删除状态", "Delete"), w).clicked() {
                            do_delete = true;
                        }
                    }
                });
            }

            if do_link {
                ui_st.linking_from = Some(si);
            } else if do_default {
                if let Some(ref mut sm) = app.document.skeleton.state_machine {
                    sm.default_state = si;
                }
            } else if do_delete {
                app.push_history_snapshot();
                if let Some(ref mut sm) = app.document.skeleton.state_machine
                    && sm.states.len() > 1
                {
                    sm.states.remove(si);
                    sm.transitions.retain(|t| t.from_state != si && t.to_state != si);
                    for t in &mut sm.transitions {
                        if t.from_state > si { t.from_state -= 1; }
                        if t.to_state > si { t.to_state -= 1; }
                    }
                    if sm.default_state >= sm.states.len() {
                        sm.default_state = 0;
                    }
                    ui_st.selected_state = Some(0);
                }
            }
        });
    } else if let Some(ti) = ui_st.selected_transition {
        let valid = app
            .document
            .skeleton
            .state_machine
            .as_ref()
            .is_some_and(|sm| ti < sm.transitions.len());
        if !valid {
            ui_st.selected_transition = None;
            return;
        }
        theme::sub_panel(ui, lang.text("选中过渡连线属性", "Selected Transition"), true, |ui| {
            let mut del_tr = false;
            if let Some(ref mut sm) = app.document.skeleton.state_machine {
                let param_defs: Vec<(String, u8)> = sm
                    .parameters
                    .iter()
                    .map(|p| {
                        let kind = match p.kind {
                            StateParamKind::Float { .. } => 0,
                            StateParamKind::Bool { .. } => 1,
                            StateParamKind::Trigger => 2,
                        };
                        (p.name.clone(), kind)
                    })
                    .collect();
                let from_name = sm.states.get(sm.transitions[ti].from_state).map(|s| s.name.clone()).unwrap_or_default();
                let to_name = sm.states.get(sm.transitions[ti].to_state).map(|s| s.name.clone()).unwrap_or_default();
                ui.label(egui::RichText::new(format!("{from_name} → {to_name}")).size(11.5).strong().color(pal.accent_warm));
                ui.add_space(3.0);

                let tr = &mut sm.transitions[ti];
                theme::form_pair_row(
                    ui,
                    lang.text("过渡时长", "Mix"),
                    |ui, w| ui.add_sized([w, theme::form_row_height()], egui::DragValue::new(&mut tr.mix_duration).range(0.0..=2.0).speed(0.02).suffix("s")),
                    lang.text("自动退出", "Exit"),
                    |ui, _| { ui.checkbox(&mut tr.has_exit_time, ""); },
                );
                if tr.has_exit_time {
                    theme::parameter_slider(ui, &mut tr.exit_time, 0.1..=1.0, lang.text("退出进度", "Exit At"));
                }

                ui.add_space(4.0);
                let mut del_cond: Option<usize> = None;
                for (ci, c) in tr.conditions.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        match c {
                            TransitionCondition::Float { param, op, threshold } => {
                                ui.label(egui::RichText::new(param.as_str()).size(11.0));
                                egui::ComboBox::from_id_salt(("tr_op", ti, ci))
                                    .width(42.0)
                                    .selected_text(op.symbol())
                                    .show_ui(ui, |ui| {
                                        for o in CompareOp::ALL {
                                            ui.selectable_value(op, o, o.symbol());
                                        }
                                    });
                                ui.add_sized([54.0, 20.0], egui::DragValue::new(threshold).speed(0.05));
                            }
                            TransitionCondition::Bool { param, expected } => {
                                ui.checkbox(expected, param.as_str());
                            }
                            TransitionCondition::Trigger { param } => {
                                ui.label(egui::RichText::new(format!("Trigger: {param}")).size(11.0).color(pal.accent_primary));
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if svg_icons::svg_icon_btn(ui, SvgIcon::Trash, 11.0, pal.text_muted, lang.text("删条件", "Remove")).clicked() {
                                del_cond = Some(ci);
                            }
                        });
                    });
                }
                if let Some(ci) = del_cond {
                    tr.conditions.remove(ci);
                }

                ui.add_space(4.0);
                theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
                    0 => {
                        ui.menu_button(lang.text("+ 添加条件", "+ Condition"), |ui| {
                            for (pn, kind) in &param_defs {
                                if ui.button(pn).clicked() {
                                    let cond = match kind {
                                        0 => TransitionCondition::Float { param: pn.clone(), op: CompareOp::Greater, threshold: 0.1 },
                                        1 => TransitionCondition::Bool { param: pn.clone(), expected: true },
                                        _ => TransitionCondition::Trigger { param: pn.clone() },
                                    };
                                    tr.conditions.push(cond);
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                    _ => {
                        if theme::tidy_button(ui, lang.text("删除此连线", "Delete Link"), w).clicked() {
                            del_tr = true;
                        }
                    }
                });
            }
            if del_tr {
                app.push_history_snapshot();
                if let Some(ref mut sm) = app.document.skeleton.state_machine {
                    sm.transitions.remove(ti);
                }
                ui_st.selected_transition = None;
            }
        });
    } else {
        theme::sub_panel(ui, lang.text("使用提示", "Tips"), true, |ui| {
            ui.label(
                egui::RichText::new(lang.text(
                    "点击左侧任意状态节点或过渡箭头以编辑动画、混合时长与触发条件；开启上方「键盘试玩」即可直接在画布试玩角色！",
                    "Select any state node or transition arrow to edit clips, blend trees & conditions. Click Start Playtest to test live!",
                ))
                .size(11.0)
                .color(pal.text_muted),
            );
        });
    }
}
