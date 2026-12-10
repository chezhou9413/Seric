// 属性栏物理模拟控制、360° 风向罗盘、烘焙面板与单条物理约束参数卡片

use crate::app::SericApp;
use crate::config::i18n::Language;
use crate::ui::shared_widgets::UndoCapture;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use seric_core::{Constraint, PhysicsConstraint, PhysicsOverride};

// 物理卡片交互返回动作（由 rig_tab 统一应用状态变更、批量同步与历史记录）
#[derive(Default)]
pub(super) struct PhysicsCardAction {
    pub setup_changed: bool,
    pub select_bone: Option<usize>,
    pub key_params: Option<PhysicsOverride>,
    pub delete_key: bool,
    pub reset_sim: bool,
    pub sync_dynamics_to_all: bool,
    pub goal_rect: Option<egui::Rect>,
}

// 渲染全局物理实时预览、360° 测试风场与烘焙关键帧控制卡片
pub(super) fn show_physics_sim_panel(app: &mut SericApp, ui: &mut egui::Ui, always_show: bool) {
    let phy_count = app
        .document.skeleton
        .constraints
        .iter()
        .filter(|c| matches!(c, Constraint::Physics(_)))
        .count();
    if phy_count == 0 && !always_show {
        return;
    }
    let lang = app.config.language;

    theme::sub_panel(
        ui,
        lang.text("全局物理测试风场与烘焙", "Global Wind Field & Bake"),
        phy_count == 0,
        |ui| {
            if phy_count == 0 {
                ui.label(
                    egui::RichText::new(lang.text(
                        "选中丝带、头发或披风骨骼后，在大纲底部点「+ 新建... → 物理约束/物理链」，再调回弹强度和阻尼。",
                        "No physics constraints yet. Select a hair/cape bone and use '+ New... → Physics' at the bottom of Outliner.",
                    ))
                    .size(11.0)
                    .color(theme::palette().text_muted),
                );
                return;
            }
            let mut do_refresh = false;
            let mut do_reset_phy = false;
            theme::equal_columns_row(ui, 2, 6.0, |ui, ci, _| match ci {
                0 => {
                    if ui
                        .checkbox(&mut app.document.instance.physics_enabled, lang.text("启用物理", "Enable"))
                        .changed()
                    {
                        do_refresh = true;
                    }
                }
                _ => {
                    ui.checkbox(&mut app.physics.live_physics_preview, lang.text("暂停时模拟", "Live Preview"))
                        .on_hover_text(lang.text(
                            "暂停动画时继续实时解算物理，拖动骨骼或旋转风向罗盘即可即时看到飘动",
                            "Keep simulating physics while paused so dragging bones or wind reacts live",
                        ));
                }
            });
            ui.add_space(3.0);
            let rw = ui.available_width();
            if theme::tidy_button(ui, lang.text("重置物理模拟状态", "Reset Physics State"), rw).clicked() {
                do_reset_phy = true;
            }
            if do_reset_phy {
                app.document.instance.reset_physics();
                app.refresh_pose();
            } else if do_refresh {
                app.refresh_pose();
            }

            ui.add_space(2.0);
            theme::parameter_slider(ui, &mut app.document.instance.physics_wind_offset, -5.0..=5.0, lang.text("测试风力", "Test Wind"));
            show_wind_direction_row(
                ui,
                lang,
                lang.text("测试风向", "Test Wind Direction"),
                &mut app.document.instance.physics_wind_angle_deg,
                Color32::from_rgb(86, 214, 240),
                None,
            );
            theme::parameter_slider(ui, &mut app.document.instance.physics_gravity_scale, 0.0..=2.5, lang.text("重力倍率", "Grav Scale"));
            if (app.document.instance.physics_wind_offset.abs() > 1e-3
                || app.document.instance.physics_wind_angle_deg.abs() > 1e-2
                || (app.document.instance.physics_gravity_scale - 1.0).abs() > 1e-3)
                && ui.small_button(lang.text("恢复默认测试场", "Reset Test Field")).clicked() {
                    app.document.instance.physics_wind_offset = 0.0;
                    app.document.instance.physics_wind_angle_deg = 0.0;
                    app.document.instance.physics_gravity_scale = 1.0;
                }

            egui::CollapsingHeader::new(
                egui::RichText::new(lang.text("物理烘焙为骨骼关键帧", "Bake Physics to Keyframes"))
                    .size(11.5)
                    .color(theme::palette().text_muted),
            )
            .id_salt("phy_bake_section")
            .default_open(false)
            .show(ui, |ui| {
                let row_h = theme::form_row_height();
                theme::form_pair_row(
                    ui,
                    "FPS",
                    |ui, w| {
                        ui.add_sized([w, row_h], egui::DragValue::new(&mut app.physics.physics_bake_fps).range(12..=60).speed(1));
                    },
                    lang.text("预热圈", "Warmup"),
                    |ui, w| {
                        ui.add_sized([w, row_h], egui::DragValue::new(&mut app.physics.physics_bake_warmup).range(0..=4).speed(1));
                    },
                );
                ui.checkbox(
                    &mut app.physics.physics_bake_disable_after,
                    lang.text("烘焙后关闭原物理（避免双重叠加）", "Disable physics after bake"),
                );
                if ui
                    .add_enabled(
                        app.document.instance.current_animation.is_some(),
                        egui::Button::new(lang.text("立即烘焙到当前动画", "Bake Now")),
                    )
                    .clicked()
                {
                    app.bake_physics_to_current_anim();
                }
            });
        },
    );
}

// 渲染单条物理约束的完整参数编辑卡片
#[allow(clippy::too_many_arguments)]
pub(super) fn show_physics_constraint_card(
    ui: &mut egui::Ui,
    lang: Language,
    idx: usize,
    total_physics: usize,
    p: &mut PhysicsConstraint,
    bone_names: &[String],
    is_animate: bool,
    auto_key: bool,
    has_track: bool,
    has_key_now: bool,
    effective: PhysicsOverride,
    goal_field: Option<&str>,
    undo: &mut UndoCapture,
) -> PhysicsCardAction {
    let mut act = PhysicsCardAction::default();
    let key_mode = is_animate && (auto_key || has_track);

    // 启用开关 + 约束名称编辑 + 作用骨骼选择
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut p.enabled, lang.text("启用", "On")).changed() {
            undo.observe_discrete(true);
            act.setup_changed = true;
        }
        let name_resp = ui.add(
            egui::TextEdit::singleline(&mut p.name)
                .desired_width(ui.available_width().max(72.0)),
        );
        undo.observe_text(&name_resp);
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(lang.text("受影响骨骼", "Affected bone"))
                .size(11.0)
                .color(theme::palette().text_muted),
        );
        if !bone_names.is_empty() {
            let cur = bone_names.get(p.bone_index).map(String::as_str).unwrap_or("-");
            egui::ComboBox::from_id_salt(("phy_bone", idx))
                .width((ui.available_width() - 48.0).clamp(58.0, 122.0))
                .selected_text(cur)
                .show_ui(ui, |ui| {
                    for (bi, bn) in bone_names.iter().enumerate() {
                        if ui.selectable_value(&mut p.bone_index, bi, bn).changed() {
                            undo.observe_discrete(true);
                            act.setup_changed = true;
                            act.reset_sim = true;
                        }
                    }
                });
        }
        if svg_icons::svg_icon_btn(ui, SvgIcon::Crosshair, 12.5, theme::palette().accent_primary, lang.text("在视口选中该骨骼", "Select Bone")).clicked() {
            act.select_bone = Some(p.bone_index);
        }
        if total_physics >= 2
            && svg_icons::svg_icon_btn(
                ui,
                SvgIcon::Sync,
                12.5,
                theme::palette().accent_primary,
                lang.text(
                    "同步全链：将本节点的混合、惯性、力度、阻尼、质量、风力、风向与重力同步到所有物理约束",
                    "Sync All: copy dynamics, wind, and gravity to all physics constraints",
                ),
            )
            .clicked()
        {
            act.sync_dynamics_to_all = true;
        }
    });

    // 一键材质预设
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(lang.text("预设:", "Preset:"))
                .size(10.5)
                .color(theme::palette().text_muted),
        );
        for (lbl, preset) in [
            (lang.text("丝带", "Ribbon"), 0),
            (lang.text("长发", "Hair"), 1),
            (lang.text("Q弹", "Bounce"), 2),
            (lang.text("重挂件", "Heavy"), 3),
            (lang.text("旗帜", "Flag"), 4),
        ] {
            if ui.small_button(lbl).clicked() {
                apply_physics_preset(p, preset);
                undo.observe_discrete(true);
                act.setup_changed = true;
                act.reset_sim = true;
            }
        }
    });

    ui.separator();

    // 动力学核心参数区（混合 / 惯性 / 力度 / 阻尼 / 质量 / 风力 / 风向 / 重力，全项支持 K 帧）
    let mut cur = if is_animate {
        effective
    } else {
        PhysicsOverride::from_constraint(p)
    };
    if is_animate {
        ui.horizontal_wrapped(|ui| {
            let badge_col = if has_key_now {
                theme::KEY_YELLOW
            } else if has_track {
                theme::palette().accent_primary
            } else {
                theme::palette().text_muted
            };
            let badge_txt = if has_key_now {
                lang.text("◆ 当前有物理帧", "◆ Keyed")
            } else if has_track {
                lang.text("◇ 已挂载物理轨", "◇ Tracked")
            } else {
                lang.text("无关键帧（修改写入基准）", "Unkeyed")
            };
            ui.colored_label(badge_col, egui::RichText::new(badge_txt).size(10.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if has_key_now
                    && svg_icons::svg_icon_btn(ui, SvgIcon::KeyDel, 12.5, theme::AUTO_KEY_RED, lang.text("删除当前物理帧", "Delete Physics Key")).clicked()
                {
                    act.delete_key = true;
                }
                if svg_icons::svg_icon_btn(ui, SvgIcon::KeyAdd, 12.5, theme::KEY_YELLOW, lang.text("写入物理关键帧", "Insert Physics Keyframe")).clicked() {
                    act.key_params = Some(cur);
                }
            });
        });
    }

    let mut dyn_changed = false;
    let r_mix = theme::parameter_slider(ui, &mut cur.mix, 0.0..=1.0, lang.text("混合权重", "Mix"))
        .on_hover_text(lang.text("物理约束总混合权重（0=关闭物理，1=完全生效）", "Overall physics blend weight"));
    let r_inr = theme::parameter_slider(ui, &mut cur.inertia, 0.0..=2.5, lang.text("惯性", "Inertia"))
        .on_hover_text(lang.text("受父骨骼运动拖尾的惯性敏感度（越大甩动滞后越明显）", "How strongly bone movement excites physics"));
    let r_str = theme::parameter_slider(ui, &mut cur.strength, 0.5..=240.0, lang.text("回弹强度", "Spring Strength"))
        .on_hover_text(lang.text("弹簧恢复刚度/回弹力度（越小越飘逸缓慢，越大回弹越快）", "Spring restoring force / stiffness"));
    let r_dmp = theme::parameter_slider(ui, &mut cur.damping, 0.02..=1.5, lang.text("阻尼", "Damping"))
        .on_hover_text(lang.text("能量衰减阻力（越小越容易反复回弹，≥1.0 基本无过冲）", "Oscillation damping (lower bounces longer)"));
    let r_mas = theme::parameter_slider(ui, &mut cur.mass, 0.1..=10.0, lang.text("质量", "Mass"))
        .on_hover_text(lang.text("物理质量（越大越沉稳厚重，风力与加速度影响变慢）", "Physical mass of the bone"));
    let r_wnd = theme::parameter_slider(ui, &mut cur.wind, -5.0..=5.0, lang.text("风力", "Wind"))
        .on_hover_text(lang.text("沿风向施加的风力大小（负值表示沿相反方向吹）", "Wind force magnitude along wind direction"));
    dyn_changed |= show_wind_direction_row(
        ui,
        lang,
        lang.text("风向", "Wind Dir"),
        &mut cur.wind_angle,
        Color32::from_rgb(104, 212, 255),
        (!key_mode).then_some(undo),
    );
    let r_grv = theme::parameter_slider(ui, &mut cur.gravity, -3.0..=4.0, lang.text("重力", "Gravity"))
        .on_hover_text(lang.text("沿重力方向施加的重力大小（0=失重，负值上浮）", "Gravity force magnitude"));
    act.goal_rect = match goal_field {
        Some("mix") => Some(&r_mix),
        Some("inertia") => Some(&r_inr),
        Some("strength") => Some(&r_str),
        Some("damping") => Some(&r_dmp),
        Some("mass") => Some(&r_mas),
        Some("wind") => Some(&r_wnd),
        Some("gravity") => Some(&r_grv),
        _ => None,
    }.map(|r| r.rect.intersect(ui.clip_rect()));
    for resp in [&r_mix, &r_inr, &r_str, &r_dmp, &r_mas, &r_wnd, &r_grv] {
        if !key_mode {
            dyn_changed |= undo.observe_drag(resp);
        } else {
            dyn_changed |= resp.changed();
        }
    }

    if dyn_changed {
        if key_mode {
            act.key_params = Some(cur);
        } else {
            p.mix = cur.mix;
            p.inertia = cur.inertia;
            p.strength = cur.strength;
            p.damping = cur.damping;
            p.mass = cur.mass;
            p.wind = cur.wind;
            p.wind_angle = cur.wind_angle;
            p.gravity = cur.gravity;
            act.setup_changed = true;
        }
    }

    // 影响属性权重（X / Y / Rotate / Scale X / Shear X，默认展开方便随时调整）
    egui::CollapsingHeader::new(
        egui::RichText::new(lang.text("影响通道", "Affected Transforms"))
            .size(11.0)
            .color(theme::palette().text_primary),
    )
    .id_salt(("phy_ch_mix", idx))
    .default_open(true)
    .show(ui, |ui| {
        let r_rot = theme::parameter_slider(ui, &mut p.rotate_mix, 0.0..=2.0, lang.text("旋转", "Rotate"));
        let r_tx = theme::parameter_slider(ui, &mut p.translate_mix, 0.0..=2.0, lang.text("位移 X", "Translate X"));
        act.setup_changed |= undo.observe_drag(&r_rot) | undo.observe_drag(&r_tx);
        let mut y_mix = p.effective_y_mix();
        ui.horizontal_wrapped(|ui| {
            let r_ty = theme::parameter_slider(ui, &mut y_mix, 0.0..=2.0, lang.text("位移 Y", "Translate Y"));
            if undo.observe_drag(&r_ty) {
                p.translate_y_mix = Some(y_mix);
                act.setup_changed = true;
            }
            if p.translate_y_mix.is_some()
                && svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Link,
                    12.0,
                    theme::palette().accent_primary,
                    lang.text("恢复联动跟随位移 X 权重", "Link back to Translate X"),
                )
                .clicked()
            {
                p.translate_y_mix = None;
                undo.observe_discrete(true);
                act.setup_changed = true;
            }
        });
        let r_sx = theme::parameter_slider(ui, &mut p.scale_x_mix, 0.0..=2.0, lang.text("缩放 X", "Scale X"));
        let r_shx = theme::parameter_slider(ui, &mut p.shear_x_mix, 0.0..=2.0, lang.text("斜切 X", "Shear X"));
        act.setup_changed |= undo.observe_drag(&r_sx) | undo.observe_drag(&r_shx);
    });

    // 环境与高级求解参数（阵风湍流 / 重力方向 / 解算 FPS / 最大摆角 / 瞬移限幅）
    egui::CollapsingHeader::new(
        egui::RichText::new(lang.text("环境与解算", "Environment & Solver"))
            .size(11.0)
            .color(theme::palette().text_muted),
    )
    .id_salt(("phy_adv_solver", idx))
    .default_open(false)
    .show(ui, |ui| {
        let r_turb = theme::parameter_slider(ui, &mut p.wind_turbulence, 0.0..=1.0, lang.text("阵风扰动", "Turbulence"))
            .on_hover_text(lang.text(
                "0 = 纯恒定稳风；增大可产生自然的阵风波浪起伏",
                "0 = steady wind; higher values add organic gust modulation",
            ));
        act.setup_changed |= undo.observe_drag(&r_turb);
        act.setup_changed |= show_wind_direction_row(
            ui,
            lang,
            lang.text("重力方向", "Grav Dir"),
            &mut p.gravity_angle,
            theme::palette().accent_warm,
            Some(undo),
        );
        // 解算频率 FPS（映射到底层固定子步 step = 1/fps）
        let mut fps = (1.0 / p.step.clamp(1.0 / 240.0, 1.0 / 20.0)).round().clamp(20.0, 240.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(lang.text("解算 FPS", "Solver FPS"))
                    .size(11.0)
                    .color(theme::palette().text_muted),
            );
            let r_fps = ui.add(egui::DragValue::new(&mut fps).range(20.0..=240.0).speed(1.0).suffix(" Hz"));
            if undo.observe_drag(&r_fps) {
                p.step = 1.0 / fps;
                act.setup_changed = true;
            }
            for preset_fps in [30.0_f32, 60.0, 120.0] {
                if ui.selectable_label((fps - preset_fps).abs() < 1.0, format!("{preset_fps:.0}")).clicked() {
                    p.step = 1.0 / preset_fps;
                    undo.observe_discrete(true);
                    act.setup_changed = true;
                }
            }
        });
        let r_max = theme::axis_drag_value(ui, lang.text("最大摆角", "Max°"), theme::palette().accent_warm, &mut p.max_angle, 1.0, "°");
        if undo.observe_drag(&r_max) {
            p.max_angle = p.max_angle.clamp(5.0, 180.0);
            act.setup_changed = true;
        }
        let r_lim = theme::axis_drag_value(ui, lang.text("瞬移限幅", "Limit"), theme::palette().text_muted, &mut p.limit, 10.0, "px");
        if undo.observe_drag(&r_lim) {
            p.limit = p.limit.clamp(20.0, 5000.0);
            act.setup_changed = true;
        }
    });

    act
}

// 绘制 360° 交互式风向/重力方向罗盘 + 精确角度数值框 + 四向快捷按钮
fn show_wind_direction_row(
    ui: &mut egui::Ui,
    lang: Language,
    label: &str,
    angle_deg: &mut f32,
    col: Color32,
    mut undo: Option<&mut UndoCapture>,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        // 交互式 360° 圆形方向罗盘（鼠标点击或拖拽圆盘即可实时旋转方向箭头）
        let dial_size = Vec2::splat(30.0);
        let (rect, resp) = ui.allocate_exact_size(dial_size, Sense::click_and_drag());
        if let Some(u) = undo.as_deref_mut() {
            u.drag_started |= resp.drag_started();
            u.drag_stopped |= resp.drag_stopped();
            if resp.clicked() && !resp.dragged() {
                u.direct_edit = true;
            }
        }
        if (resp.clicked() || resp.dragged())
            && let Some(ptr) = resp.interact_pointer_pos()
        {
            let d = ptr - rect.center();
            if d.length_sq() > 4.0 {
                // 屏幕 Y 向下，世界坐标 Y 向上，因此对 dy 取反得到世界角度
                let deg = (-d.y).atan2(d.x).to_degrees();
                *angle_deg = deg.round();
                changed = true;
            }
        }
        let painter = ui.painter();
        let c = rect.center();
        let r = rect.width() * 0.46;
        painter.circle_filled(c, r, theme::palette().bg_input_active);
        painter.circle_stroke(
            c,
            r,
            Stroke::new(1.1_f32, if resp.hovered() || resp.dragged() { col } else { theme::palette().border_subtle }),
        );
        // 十字基准线
        let cross = Stroke::new(0.8_f32, Color32::from_rgb(56, 62, 74));
        painter.line_segment([Pos2::new(c.x - r + 2.0, c.y), Pos2::new(c.x + r - 2.0, c.y)], cross);
        painter.line_segment([Pos2::new(c.x, c.y - r + 2.0), Pos2::new(c.x, c.y + r - 2.0)], cross);
        // 当前方向箭头
        let rad = angle_deg.to_radians();
        let dir = Vec2::new(rad.cos(), -rad.sin());
        let tip = c + dir * (r - 2.5);
        let tail = c - dir * (r * 0.42);
        painter.line_segment([tail, tip], Stroke::new(1.8_f32, col));
        let perp = Vec2::new(-dir.y, dir.x);
        let head_l = tip - dir * 5.0 + perp * 3.0;
        let head_r = tip - dir * 5.0 - perp * 3.0;
        painter.line_segment([tip, head_l], Stroke::new(1.5_f32, col));
        painter.line_segment([tip, head_r], Stroke::new(1.5_f32, col));
        resp.on_hover_text(lang.text(
            "拖动罗盘设置 360° 方向（0°右 / 90°上 / 180°左 / -90°下）",
            "Drag dial for 360° direction (0°R / 90°U / 180°L / -90°D)",
        ));

        ui.label(egui::RichText::new(label).size(11.0).color(theme::palette().text_muted));
        let drag_resp = ui.add(
            egui::DragValue::new(angle_deg)
                .range(-180.0..=180.0)
                .speed(1.5)
                .suffix("°")
                .max_decimals(0),
        );
        if let Some(u) = undo.as_deref_mut() {
            changed |= u.observe_drag(&drag_resp);
        } else if drag_resp.changed() {
            changed = true;
        }
        for (icon, deg, tip) in [
            (SvgIcon::ArrowRight, 0.0_f32, lang.text("向右 (0°)", "Right (0°)")),
            (SvgIcon::ArrowLeft, 180.0, lang.text("向左 (180°)", "Left (180°)")),
            (SvgIcon::ArrowUp, 90.0, lang.text("向上 (90°)", "Up (90°)")),
            (SvgIcon::ArrowDown, -90.0, lang.text("向下 (-90°)", "Down (-90°)")),
        ] {
            let active = ((*angle_deg - deg).rem_euclid(360.0)).min((deg - *angle_deg).rem_euclid(360.0)) < 1.0;
            if svg_icons::svg_toggle_btn(ui, icon, Vec2::splat(20.0), 11.5, active, col, theme::palette().text_muted, tip).clicked() {
                *angle_deg = deg;
                if let Some(u) = undo.as_deref_mut() {
                    u.observe_discrete(true);
                }
                changed = true;
            }
        }
    });
    changed
}

// 一键应用常见材质物理预设
fn apply_physics_preset(p: &mut PhysicsConstraint, preset: u8) {
    match preset {
        0 => {
            // 丝带
            p.inertia = 0.85;
            p.strength = 28.0;
            p.damping = 0.78;
            p.mass = 0.8;
            p.gravity = 0.35;
            p.wind = 0.45;
            p.wind_turbulence = 0.4;
            p.rotate_mix = 1.0;
            p.translate_mix = 0.15;
            p.translate_y_mix = None;
            p.scale_x_mix = 0.0;
            p.shear_x_mix = 0.08;
            p.max_angle = 75.0;
            p.limit = 1200.0;
        }
        1 => {
            // 长发
            p.inertia = 0.72;
            p.strength = 36.0;
            p.damping = 0.84;
            p.mass = 1.0;
            p.gravity = 0.65;
            p.wind = 0.25;
            p.wind_turbulence = 0.3;
            p.rotate_mix = 0.92;
            p.translate_mix = 0.12;
            p.translate_y_mix = None;
            p.scale_x_mix = 0.0;
            p.shear_x_mix = 0.0;
            p.max_angle = 55.0;
            p.limit = 1200.0;
        }
        2 => {
            // Q 弹柔体
            p.inertia = 0.95;
            p.strength = 62.0;
            p.damping = 0.48;
            p.mass = 0.9;
            p.gravity = 0.25;
            p.wind = 0.0;
            p.wind_turbulence = 0.15;
            p.rotate_mix = 0.35;
            p.translate_mix = 0.55;
            p.translate_y_mix = Some(0.75);
            p.scale_x_mix = 0.35;
            p.shear_x_mix = 0.2;
            p.max_angle = 35.0;
            p.limit = 1200.0;
        }
        3 => {
            // 重挂件
            p.inertia = 0.6;
            p.strength = 22.0;
            p.damping = 0.9;
            p.mass = 2.2;
            p.gravity = 1.15;
            p.wind = 0.05;
            p.wind_turbulence = 0.1;
            p.rotate_mix = 0.85;
            p.translate_mix = 0.05;
            p.translate_y_mix = None;
            p.scale_x_mix = 0.0;
            p.shear_x_mix = 0.0;
            p.max_angle = 45.0;
            p.limit = 1200.0;
        }
        _ => {
            // 强风旗帜 / 披风
            p.inertia = 0.92;
            p.strength = 24.0;
            p.damping = 0.65;
            p.mass = 0.65;
            p.gravity = 0.2;
            p.wind = 1.65;
            p.wind_turbulence = 0.65;
            p.rotate_mix = 1.0;
            p.translate_mix = 0.22;
            p.translate_y_mix = None;
            p.scale_x_mix = 0.06;
            p.shear_x_mix = 0.12;
            p.max_angle = 95.0;
            p.limit = 1500.0;
        }
    }
}
