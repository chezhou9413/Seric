// 视口四大隔离模式专属上下文 HUD（仅展示当前模式与激活工具的实时参数及数值输入）

use crate::app::{EditorMode, KeyChannels, MeshEditTool, SericApp, TransformTool, WeightPaintTool, WorkMode};
use crate::config::keymap::ShortcutAction;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};
use seric_core::{
    Attachment, BonePose, BrushFalloff, Vec2 as CoreVec2, fit_mesh_uv_affine,
    sync_vertex_weights_after_move,
};

// 根据当前工作模式绘制专属隔离底部上下文工具条（带平滑上滑淡入动效）
pub(super) fn show_mode_context_hud(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect) {
    let pal = theme::palette();
    let dur = if pal.animations { 0.16 } else { 0.0 };
    let wm = app.work_mode();
    let anim_deform = app.is_animate_deform_active();
    let mesh_t = ui.ctx().animate_bool_with_time(egui::Id::new("anim_hud_mesh"), wm == WorkMode::MeshEdit, dur);
    let anim_deform_t = ui.ctx().animate_bool_with_time(egui::Id::new("anim_hud_deform"), anim_deform, dur);
    let weight_t = ui.ctx().animate_bool_with_time(egui::Id::new("anim_hud_weight"), wm == WorkMode::WeightPaint, dur);
    let obj_img_slot = (wm == WorkMode::Setup).then(|| app.selected_editable_image_slot()).flatten();
    let obj_img_t = ui.ctx().animate_bool_with_time(egui::Id::new("anim_hud_obj_img"), obj_img_slot.is_some(), dur);
    let anim_img_slot = (wm == WorkMode::Animate && !anim_deform)
        .then(|| app.selected_editable_image_slot())
        .flatten();
    let anim_img_t = ui.ctx().animate_bool_with_time(egui::Id::new("anim_hud_anim_img"), anim_img_slot.is_some(), dur);
    let special_slot = (wm == WorkMode::Setup || (wm == WorkMode::Animate && !anim_deform))
        .then(|| {
            app.selection.selected_slot.filter(|&si| {
                matches!(
                    app.document.attachment(si),
                    Some(
                        Attachment::Path(_)
                            | Attachment::Clipping(_)
                            | Attachment::BoundingBox(_)
                            | Attachment::Point(_)
                            | Attachment::Particle(_)
                            | Attachment::Trail(_)
                    )
                )
            })
        })
        .flatten();
    let special_t = ui.ctx().animate_bool_with_time(egui::Id::new("anim_hud_special"), special_slot.is_some(), dur);
    let show_prec = (wm == WorkMode::Setup || (wm == WorkMode::Animate && !anim_deform))
        && obj_img_slot.is_none()
        && anim_img_slot.is_none()
        && special_slot.is_none()
        && matches!(
            app.view.tool,
            TransformTool::Move
                | TransformTool::Rotate
                | TransformTool::Scale
                | TransformTool::Shear
                | TransformTool::Pose
        )
        && app.selection.selected_bone < app.document.skeleton.bones.len();
    let prec_t = ui.ctx().animate_bool_with_time(egui::Id::new("anim_hud_prec"), show_prec, dur);

    match wm {
        WorkMode::MeshEdit if mesh_t > 0.02 => show_mesh_edit_hud(app, ui, viewport_rect, mesh_t),
        WorkMode::Animate if anim_deform && anim_deform_t > 0.02 => {
            show_animate_deform_hud(app, ui, viewport_rect, anim_deform_t);
        }
        WorkMode::WeightPaint if weight_t > 0.02 => show_weight_paint_hud(app, ui, viewport_rect, weight_t),
        WorkMode::Setup | WorkMode::Animate if special_t > 0.02 && let Some(si) = special_slot => {
            show_special_points_hud(app, ui, viewport_rect, si, special_t);
        }
        WorkMode::Setup if obj_img_t > 0.02 && let Some(si) = obj_img_slot => {
            show_object_image_hud(app, ui, viewport_rect, si, obj_img_t);
        }
        WorkMode::Animate if anim_img_t > 0.02 && let Some(si) = anim_img_slot => {
            show_animate_image_ffd_hud(app, ui, viewport_rect, si, anim_img_t);
        }
        WorkMode::Setup | WorkMode::Animate if prec_t > 0.02 => show_precision_transform_hud(app, ui, viewport_rect, prec_t),
        _ => {}
    }
}

// 路径/裁剪/碰撞框/挂点控制点底部快捷条（视口直接拖拽控制点，Alt+左键插点，动画模式录 FFD）
//底部工具条保留模式色提示，避免在画布上绘制大面积亮色轮廓。
fn show_bottom_hud_card(
    parent_ui: &egui::Ui,
    viewport_rect: Rect,
    id: &'static str,
    accent: Color32,
    anim_t: f32,
    pad_y: i8,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let slide = 14.0 * (1.0 - anim_t);
    let anchor = Pos2::new(viewport_rect.center().x, viewport_rect.bottom() - 10.0 + slide);
    egui::Area::new(egui::Id::new(id))
        .order(parent_ui.layer_id().order)
        .constrain_to(viewport_rect)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(anchor)
        .show(parent_ui.ctx(), |ui| {
            ui.set_max_width((viewport_rect.width() - 16.0).max(1.0));
            if anim_t < 0.99 {
                ui.multiply_opacity(anim_t);
            }
            egui::Frame::new()
                .fill(theme::palette().bg_header)
                .stroke(Stroke::new(1.0_f32, theme::palette().border_subtle.lerp_to_gamma(accent, 0.2)))
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::symmetric(10, pad_y))
                .show(ui, add_contents);
        });
}

fn show_special_points_hud(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    viewport_rect: Rect,
    slot_idx: usize,
    anim_t: f32,
) {
    let lang = app.config.language;
    let pal = theme::palette();
    let slot_name = app.document.skeleton.slots[slot_idx].name.clone();
    let is_particle = matches!(app.document.attachment(slot_idx), Some(Attachment::Particle(_)));
    let is_trail = matches!(app.document.attachment(slot_idx), Some(Attachment::Trail(_)));
    let (kind_lbl, accent, pt_count, is_point) = match app.document.attachment(slot_idx) {
        Some(Attachment::Path(p)) => (lang.text("路径控制点", "Path Points"), Color32::from_rgb(80, 225, 175), p.points.len(), false),
        Some(Attachment::Clipping(c)) => (lang.text("裁剪遮罩控制点", "Clipping Points"), Color32::from_rgb(205, 110, 255), c.polygon.len(), false),
        Some(Attachment::BoundingBox(b)) => (lang.text("碰撞框控制点", "BBox Points"), Color32::from_rgb(78, 216, 122), b.polygon.len(), false),
        Some(Attachment::Point(_)) => (lang.text("挂点控制点", "Point Handle"), Color32::from_rgb(246, 200, 72), 1, true),
        Some(Attachment::Particle(_)) => (lang.text("粒子发射器", "Particle Emitter"), Color32::from_rgb(255, 156, 68), 1, true),
        Some(Attachment::Trail(_)) => (lang.text("刀光与丝带拖尾", "Ribbon & Trail"), Color32::from_rgb(86, 206, 255), 2, true),
        _ => return,
    };

    show_bottom_hud_card(ui, viewport_rect, "viewport_special_points_hud", accent, anim_t, 5, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        svg_icons::svg_inline(
                            ui,
                            if is_particle {
                                SvgIcon::Particle
                            } else if is_trail {
                                SvgIcon::Trail
                            } else {
                                SvgIcon::Crosshair
                            },
                            13.5,
                            accent,
                        );
                        ui.label(egui::RichText::new(format!("{kind_lbl} · {slot_name}")).size(11.5).strong().color(accent));
                        if !is_point {
                            ui.label(egui::RichText::new(format!("{pt_count}点")).size(10.5).color(pal.text_muted));
                            ui.separator();
                            if ui
                                .small_button(lang.text("+ 加控制点", "+ Add Point"))
                                .on_hover_text(lang.text("也可在视口按住 Alt+左键 直接在边上插点", "Or Alt+Click on any edge"))
                                .clicked()
                                && let Some(wpts) = app.special_attachment_world_points(slot_idx)
                                && !wpts.is_empty()
                            {
                                let a = *wpts.last().unwrap();
                                let b = wpts[0];
                                let mid = CoreVec2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                                app.insert_special_control_point(slot_idx, wpts.len(), mid);
                            }
                            if let Some((si, pi)) = app.mesh.special_selected_point
                                && si == slot_idx
                                && ui.small_button(format!("× 删 P{pi}")).clicked()
                            {
                                app.remove_special_control_point(slot_idx, pi);
                            }
                            if app.view.mode == EditorMode::Animate {
                                ui.separator();
                                if svg_icons::svg_chip_btn(
                                    ui,
                                    SvgIcon::KeyAdd,
                                    pal.accent_warm,
                                    lang.text("插入变形帧", "Insert Deform Key"),
                                    false,
                                    pal.accent_warm,
                                    lang.text("在当前播放时间写入控制点 FFD 关键帧", "Key control points FFD at current time"),
                                )
                                .clicked()
                                {
                                    app.key_special_attachment_deform(slot_idx, false);
                                }
                                if ui.small_button(lang.text("重置变形", "Reset")).clicked() {
                                    app.key_special_attachment_deform(slot_idx, true);
                                }
                            }
                            ui.label(
                                egui::RichText::new(lang.text("直接拖拽手柄 · Alt+左键插点", "Drag handles · Alt+Click add"))
                                    .size(10.0)
                                    .color(pal.text_muted),
                            );
                        } else if is_particle {
                            let (live_n, max_n) = match app.document.attachment(slot_idx) {
                                Some(Attachment::Particle(p)) => (
                                    app.document.instance.active_particle_count(slot_idx),
                                    p.max_particles.clamp(1, seric_core::MAX_PARTICLES_LIMIT),
                                ),
                                _ => (0, 160),
                            };
                            let count_col = if live_n >= max_n.saturating_sub(max_n / 10).max(1) {
                                Color32::from_rgb(255, 168, 72)
                            } else {
                                pal.text_muted
                            };
                            ui.label(
                                egui::RichText::new(format!("{live_n}/{max_n}"))
                                    .size(10.5)
                                    .strong()
                                    .color(count_col),
                            )
                            .on_hover_text(lang.text("当前活跃粒子数 / 最大上限", "Live particles / max cap"));

                            if !app.document.playing {
                                let solo_on = app.view.particle_solo_preview;
                                let solo_btn = svg_icons::svg_chip_btn(
                                    ui,
                                    if solo_on { SvgIcon::Pause } else { SvgIcon::Play },
                                    Color32::from_rgb(255, 168, 76),
                                    if solo_on {
                                        lang.text("暂停试播", "Pause")
                                    } else {
                                        lang.text("试播", "Preview")
                                    },
                                    solo_on,
                                    Color32::from_rgb(218, 120, 42),
                                    lang.text(
                                        "原地独立试播粒子（不推进时间轴与骨骼动画）",
                                        "Preview particles in place without advancing timeline",
                                    ),
                                );
                                if solo_btn.clicked() {
                                    app.view.particle_solo_preview = !solo_on;
                                }
                            }

                            let key_shortcut = app.config.keymap.label(ShortcutAction::InsertKeyframe);
                            let burst_shortcut = app.config.keymap.label(ShortcutAction::KeyAllChannels);
                            ui.separator();
                            ui.label(
                                egui::RichText::new(lang.text("时间轴关键帧", "Keyframes"))
                                    .size(10.5)
                                    .color(pal.text_muted),
                            )
                            .on_hover_text(format!(
                                "{} ({key_shortcut} / {burst_shortcut})",
                                lang.text(
                                    "在当前播放头写入粒子关键帧：快捷切换启停 / 插入瞬时爆发",
                                    "Insert particle keyframes at playhead: toggle emit / burst",
                                )
                            ));

                            let on_tip = format!(
                                "{} ({key_shortcut})",
                                lang.text(
                                    "在当前时间点插入关键帧：粒子发射倍率设为 100%（持续发射）",
                                    "Insert keyframe at playhead: set emit rate to 100%",
                                )
                            );
                            let r_on = svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::KeyAdd,
                                Color32::from_rgb(76, 206, 146),
                                lang.text("开启发射", "Emit 100%"),
                                false,
                                Color32::from_rgb(44, 152, 108),
                                &on_tip,
                            );
                            if r_on.clicked() {
                                app.key_particle_rate_at_playhead(slot_idx, 1.0);
                            }
                            let off_tip = format!(
                                "{} ({key_shortcut})",
                                lang.text(
                                    "在当前时间点插入关键帧：粒子发射倍率设为 0%（已有粒子自然消散）",
                                    "Insert keyframe at playhead: set emit rate to 0% (existing particles fade naturally)",
                                )
                            );
                            let r_off = svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::KeyAdd,
                                Color32::from_rgb(236, 118, 96),
                                lang.text("停止发射", "Stop 0%"),
                                false,
                                Color32::from_rgb(186, 74, 62),
                                &off_tip,
                            );
                            if r_off.clicked() {
                                app.key_particle_rate_at_playhead(slot_idx, 0.0);
                            }
                            let burst_cap = max_n.max(1);
                            app.view.particle_quick_burst = app.view.particle_quick_burst.clamp(1, burst_cap);
                            let burst_tip = format!(
                                "{} ({burst_shortcut})",
                                lang.text(
                                    "在当前时间点插入爆发关键帧：立即喷出右侧指定颗数的粒子",
                                    "Insert burst keyframe at playhead with the particle count on the right",
                                )
                            );
                            let r_burst = svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::KeyAdd,
                                Color32::from_rgb(255, 178, 72),
                                lang.text("瞬时爆发", "Burst Key"),
                                false,
                                Color32::from_rgb(218, 120, 42),
                                &burst_tip,
                            );
                            if r_burst.clicked() {
                                app.key_particle_burst_at_playhead(slot_idx, app.view.particle_quick_burst);
                            }
                            ui.add_sized(
                                [54.0, 20.0],
                                egui::DragValue::new(&mut app.view.particle_quick_burst)
                                    .range(1..=burst_cap)
                                    .speed(1.0)
                                    .suffix(lang.text("颗", "")),
                            )
                            .on_hover_text(lang.text("设置「瞬时爆发」关键帧一次喷出的粒子颗数", "Particle count for Burst Key"));
                            app.record_tutorial_target("hud_particle_stop", r_off.rect.intersect(ui.clip_rect()));
                            app.record_tutorial_target("hud_particle_burst", r_burst.rect.intersect(ui.clip_rect()));
                            app.record_tutorial_target(
                                "btn_hud_particle_key",
                                r_on.rect.union(r_off.rect).union(r_burst.rect),
                            );
                            ui.separator();
                            if svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::Reset,
                                pal.text_muted,
                                lang.text("重置模拟", "Reset Sim"),
                                false,
                                pal.accent_primary,
                                lang.text("清空场上残留粒子并从头重新模拟", "Clear active particles and restart simulation"),
                            )
                            .clicked()
                            {
                                app.reset_particle_sim(slot_idx);
                            }
                        } else if is_trail {
                            let pts = app.document.instance.active_trail_points(slot_idx);
                            ui.label(
                                egui::RichText::new(format!("{pts}{}", lang.text("段", " segs")))
                                    .size(10.5)
                                    .strong()
                                    .color(if pts > 0 { accent } else { pal.text_muted }),
                            );
                            let key_shortcut = app.config.keymap.label(ShortcutAction::InsertKeyframe);
                            ui.separator();
                            ui.label(
                                egui::RichText::new(lang.text("时间轴关键帧", "Keyframes"))
                                    .size(10.5)
                                    .color(pal.text_muted),
                            );
                            let on_tip = format!(
                                "{} ({key_shortcut})",
                                lang.text("在当前播放头插入关键帧：开始绘制拖尾", "Insert keyframe: start emitting trail")
                            );
                            let r_on = svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::KeyAdd,
                                Color32::from_rgb(76, 206, 146),
                                lang.text("开启拖尾", "Start Trail"),
                                false,
                                Color32::from_rgb(44, 152, 108),
                                &on_tip,
                            );
                            if r_on.clicked() {
                                app.key_trail_active_at_playhead(slot_idx, true);
                            }
                            let off_tip = format!(
                                "{} ({key_shortcut})",
                                lang.text("在当前播放头插入关键帧：断开拖尾并自然淡出", "Insert keyframe: stop and break trail")
                            );
                            let r_off = svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::KeyAdd,
                                Color32::from_rgb(236, 118, 96),
                                lang.text("断开拖尾", "Cut Trail"),
                                false,
                                Color32::from_rgb(186, 74, 62),
                                &off_tip,
                            );
                            if r_off.clicked() {
                                app.key_trail_active_at_playhead(slot_idx, false);
                            }
                            app.record_tutorial_target("hud_trail_start", r_on.rect.intersect(ui.clip_rect()));
                            app.record_tutorial_target("hud_trail_cut", r_off.rect.intersect(ui.clip_rect()));
                            app.record_tutorial_target("btn_hud_trail_key", r_on.rect.union(r_off.rect));
                            ui.separator();
                            if svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::Reset,
                                pal.text_muted,
                                lang.text("清空残影", "Clear Trail"),
                                false,
                                pal.accent_primary,
                                lang.text("立即清空场上拖尾残影", "Clear trail history immediately"),
                            )
                            .clicked()
                            {
                                app.reset_trail_sim(slot_idx);
                            }
                        } else {
                            ui.label(
                                egui::RichText::new(lang.text("拖中心移位置 · 拖箭头尖改朝向", "Drag center to move · tip to rotate"))
                                    .size(10.5)
                                    .color(pal.text_muted),
                            );
                        }
                    });
    });
}

// 动画模式选中图像/网格时的底部快捷入口：一键切入顶点或晶格控制点 FFD 动画变形
fn show_animate_image_ffd_hud(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    viewport_rect: Rect,
    slot_idx: usize,
    anim_t: f32,
) {
    let lang = app.config.language;
    let pal = theme::palette();
    let accent = pal.accent_primary;
    let slot_name = app.document.skeleton.slots[slot_idx].name.clone();
    let is_mesh = matches!(app.document.attachment(slot_idx), Some(Attachment::Mesh(_)));

    show_bottom_hud_card(ui, viewport_rect, "viewport_anim_image_ffd_hud", accent, anim_t, 5, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        svg_icons::svg_inline(ui, SvgIcon::MeshGrid, 13.5, accent);
                        ui.label(egui::RichText::new(&slot_name).size(11.5).strong().color(pal.text_primary));
                        ui.separator();
                        let lat_resp = svg_icons::svg_chip_btn(
                            ui,
                            SvgIcon::Layout,
                            Color32::from_rgb(132, 198, 255),
                            lang.text("晶格拉伸做动画 (FFD)", "Lattice FFD Animate"),
                            true,
                            Color32::from_rgb(56, 122, 206),
                            lang.text("进入控制点晶格拉伸变形，直接为当前时间轴录制 FFD 关键帧", "Stretch/warp with lattice cage and record FFD keyframes"),
                        );
                        app.record_tutorial_target("btn_hud_ffd_lattice", lat_resp.rect);
                        if lat_resp.clicked() {
                            app.enter_animate_deform(MeshEditTool::LatticeDeform);
                        }
                        let pins_resp = svg_icons::svg_chip_btn(
                            ui,
                            SvgIcon::Crosshair,
                            Color32::from_rgb(248, 136, 178),
                            lang.text("控制点变形 (FFD)", "Control Pins FFD"),
                            false,
                            Color32::from_rgb(186, 66, 116),
                            lang.text("在网格上放置自由操控钉，锚定局部并拖拽弯曲拉伸录制 FFD 动画", "Place freeform puppet pins and record FFD animation"),
                        );
                        app.record_tutorial_target("btn_hud_ffd_pins", pins_resp.rect);
                        if pins_resp.clicked() {
                            app.enter_animate_deform(MeshEditTool::ControlPoints);
                        }
                        let vtx_resp = svg_icons::svg_chip_btn(
                            ui,
                            SvgIcon::MeshVertex,
                            Color32::from_rgb(92, 232, 206),
                            lang.text("顶点变形 (FFD)", "Vertex FFD"),
                            false,
                            Color32::from_rgb(36, 156, 138),
                            lang.text("进入顶点拖拽与软选拉伸，直接录制 FFD 关键帧", "Edit/soft-stretch vertices as FFD keyframes"),
                        );
                        app.record_tutorial_target("btn_hud_ffd_vertex", vtx_resp.rect);
                        if vtx_resp.clicked() {
                            app.enter_animate_deform(MeshEditTool::MoveVertex);
                        }
                        if is_mesh {
                            let kd_tip = app.config.keymap.tooltip(
                                lang.text("在当前播放时间写入网格 FFD 变形关键帧", "Record FFD deform keyframe at playhead"),
                                ShortcutAction::InsertKeyframe,
                            );
                            let kd_resp = svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::KeyAdd,
                                pal.accent_warm,
                                lang.text("插入变形帧", "Insert Deform Key"),
                                false,
                                pal.accent_warm,
                                &kd_tip,
                            );
                            app.record_tutorial_target("btn_hud_key_deform", kd_resp.rect);
                            if kd_resp.clicked() {
                                app.key_current_mesh_deform(slot_idx);
                            }
                        }
                    });
    });
}

// 物体模式选中图像时的底部快捷条：原地绑定骨骼与位置角度微调
fn show_object_image_hud(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    viewport_rect: Rect,
    slot_idx: usize,
    anim_t: f32,
) {
    let lang = app.config.language;
    let pal = theme::palette();
    let accent = Color32::from_rgb(76, 212, 192);
    let slot_name = app.document.skeleton.slots[slot_idx].name.clone();
    let cur_bone = app.document.skeleton.slots[slot_idx].bone_index;
    let bone_name = app
        .document
        .skeleton
        .bones
        .get(cur_bone)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "-".to_string());
    let subdiv_lbl = app
        .image_subdiv_summary(slot_idx)
        .map(|s| s.label())
        .unwrap_or_default();

    show_bottom_hud_card(ui, viewport_rect, "viewport_object_image_hud", accent, anim_t, 5, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        svg_icons::svg_inline(ui, SvgIcon::ImageAdd, 13.5, accent);
                        ui.label(egui::RichText::new(&slot_name).size(11.5).strong().color(pal.text_primary));
                        if !subdiv_lbl.is_empty() {
                            ui.label(egui::RichText::new(&subdiv_lbl).size(10.5).color(accent));
                        }
                        ui.separator();
                        ui.label(egui::RichText::new(lang.text("绑定骨骼", "Bind Bone")).size(10.5).color(pal.text_muted));
                        let mut rebind_to: Option<usize> = None;
                        egui::ComboBox::from_id_salt("hud_obj_img_bone")
                            .width(96.0)
                            .selected_text(bone_name)
                            .show_ui(ui, |ui| {
                                for (bi, b) in app.document.skeleton.bones.iter().enumerate() {
                                    if ui.selectable_label(cur_bone == bi, &b.name).clicked() {
                                        rebind_to = Some(bi);
                                    }
                                }
                            });
                        if let Some(bi) = rebind_to {
                            app.rebind_slot_to_bone(slot_idx, bi);
                        }

                        // 矩形图支持在底部直接微调位置与角度
                        if let Some(Attachment::Region(reg)) = app.document.attachment(slot_idx) {
                            let (mut rx, mut ry, mut rrot) = (reg.x, reg.y, reg.rotation);
                            ui.separator();
                            let dx = ui.add(egui::DragValue::new(&mut rx).speed(0.5).prefix("X ").max_decimals(1));
                            let dy = ui.add(egui::DragValue::new(&mut ry).speed(0.5).prefix("Y ").max_decimals(1));
                            let dr = ui.add(egui::DragValue::new(&mut rrot).speed(0.5).suffix("°").max_decimals(1));
                            let started = dx.drag_started() || dy.drag_started() || dr.drag_started();
                            let stopped = dx.drag_stopped() || dy.drag_stopped() || dr.drag_stopped();
                            let dragged = dx.dragged() || dy.dragged() || dr.dragged();
                            if started {
                                app.document.history.begin_drag(&app.document.skeleton);
                            }
                            if dx.changed() || dy.changed() || dr.changed() {
                                if !dragged && !started && !stopped {
                                    app.push_history_snapshot();
                                }
                                if let Some(Attachment::Region(r)) = app.document.attachment_mut(slot_idx) {
                                    r.x = rx;
                                    r.y = ry;
                                    r.rotation = rrot;
                                }
                                app.refresh_pose();
                            }
                            if stopped {
                                app.document.history.end_drag(true);
                            }
                        }
                    });
    });
}

// 动画模式内部独立的变形帧 (FFD) 上下文 HUD：一键与骨骼姿态互切、切换图层、调工具并 K 变形帧
fn show_animate_deform_hud(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect, anim_t: f32) {
    let lang = app.config.language;
    let accent = Color32::from_rgb(76, 178, 255);
    let slot_idx = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len());
    let (slot_is_mesh, slot_is_region) = match slot_idx.and_then(|i| app.document.attachment(i)) {
        Some(Attachment::Mesh(_)) => (true, false),
        Some(Attachment::Region(_)) => (false, true),
        _ => (false, false),
    };

    show_bottom_hud_card(ui, viewport_rect, "viewport_anim_deform_hud", accent, anim_t, 6, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if svg_icons::svg_chip_btn(
                    ui,
                    SvgIcon::Bone,
                    theme::palette().text_primary,
                    lang.text("骨骼姿态", "Bone Pose"),
                    false,
                    theme::palette().accent_primary,
                    lang.text("切回骨骼姿态模式 (Esc)", "Switch to Bone Pose (Esc)"),
                )
                .clicked()
                {
                    app.exit_animate_deform_mode();
                }
                let _ = svg_icons::svg_chip_btn(
                    ui,
                    SvgIcon::MeshVertex,
                    Color32::WHITE,
                    lang.text("变形帧 FFD", "Deform FFD"),
                    true,
                    Color32::from_rgb(46, 134, 212),
                    lang.text("变形帧动画模式 (FFD)", "Deform Keyframe Mode (FFD)"),
                );

                if slot_is_mesh && let Some(si) = slot_idx {
                    let kd_tip = app.config.keymap.tooltip(
                        lang.text(
                            "在当前播放时间写入网格 FFD 关键帧（可用于打零变形起止锚帧）",
                            "Insert FFD deform keyframe at current time",
                        ),
                        ShortcutAction::InsertKeyframe,
                    );
                    let kd_resp = svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::KeyAdd,
                        theme::palette().accent_warm,
                        lang.text("插入变形帧", "Insert FFD Key"),
                        false,
                        theme::palette().accent_warm,
                        &kd_tip,
                    );
                    app.record_tutorial_target("btn_hud_key_deform", kd_resp.rect);
                    if kd_resp.clicked() {
                        app.key_current_mesh_deform(si);
                    }
                    if svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::Reset,
                        theme::palette().text_muted,
                        lang.text("重置变形", "Reset FFD"),
                        false,
                        theme::palette().accent_primary,
                        lang.text("将当前时间点的 FFD 网格偏移清零复位", "Reset FFD deform offsets to zero at current time"),
                    )
                    .clicked()
                    {
                        app.reset_mesh_deform_at_now(si);
                    }
                }

                ui.separator();
                show_mesh_slot_picker(app, ui, slot_idx, "hud_anim_deform_slot", true);

                ui.separator();
                match app.mesh.mesh_tool {
                    MeshEditTool::LatticeDeform => {
                        show_lattice_hud_controls(app, ui, slot_idx, slot_is_region);
                    }
                    MeshEditTool::ControlPoints => {
                        show_control_pins_hud_controls(app, ui, slot_idx);
                    }
                    _ => {
                        show_soft_select_hud_controls(app, ui);
                    }
                }
            });

            show_selected_vertex_xy_row(app, ui, slot_idx, slot_is_mesh);
        });
    });
}

fn show_mesh_edit_hud(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect, anim_t: f32) {
    let lang = app.config.language;
    let accent = theme::MODE_MESH_EDIT;

    let slot_idx = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len());
    let subdiv_summary = slot_idx.and_then(|i| app.image_subdiv_summary(i));
    let (slot_is_mesh, slot_is_region) = match slot_idx.and_then(|i| app.document.attachment(i)) {
        Some(Attachment::Mesh(_)) => (true, false),
        Some(Attachment::Region(_)) => (false, true),
        _ => (false, false),
    };

    show_bottom_hud_card(ui, viewport_rect, "viewport_mesh_mode_hud", accent, anim_t, 6, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;

                        // 第一行：动画变形快捷入口 + 图像切换 + 细分胶囊 + 拓扑/轮廓工具参数
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::Animate,
                                Color32::from_rgb(108, 212, 255),
                                lang.text("动画变形 (FFD)", "Animate Deform"),
                                false,
                                theme::palette().accent_primary,
                                lang.text(
                                    "编辑模式仅调整网格轮廓与拓扑，不会拉伸原图；点此切至动画模式制作顶点/晶格/控制点变形动画",
                                    "Edit mode adjusts mesh topology/contour without distorting the image; switch to Animate mode for FFD deformation",
                                ),
                            )
                            .clicked()
                            {
                                app.enter_animate_deform(MeshEditTool::MoveVertex);
                            }

                            ui.separator();

                            // 可编辑图像快切下拉框（仅列图像/网格）
                            show_mesh_slot_picker(app, ui, slot_idx, "hud_mesh_slot", false);

                            // 醒目细分数量胶囊（未细分 1×1 或 细分 C×R · 顶点数 · 面数）
                            if let Some(summary) = subdiv_summary {
                                let badge_col = if summary.is_mesh {
                                    Color32::from_rgb(108, 232, 198)
                                } else {
                                    theme::palette().accent_warm
                                };
                                egui::Frame::new()
                                    .fill(theme::palette().bg_input)
                                    .stroke(Stroke::new(1.0_f32, badge_col))
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(6, 1))
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(summary.label())
                                                .size(10.5)
                                                .strong()
                                                .color(badge_col),
                                        );
                                    });
                            }

                            // 按当前激活网格子工具展示对应参数与确认动作
                            ui.separator();
                            match app.mesh.mesh_tool {
                                MeshEditTool::PenTrace => {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} {}点",
                                            lang.text("钢笔描边", "Pen Trace"),
                                            app.mesh.pen_trace_contour.len()
                                        ))
                                        .size(10.5)
                                        .color(theme::ink_color(Color32::from_rgb(106, 224, 248))),
                                    );
                                    ui.label(egui::RichText::new(lang.text("内点", "Inner")).size(10.5).color(theme::palette().text_muted));
                                    for (d, lbl) in [
                                        (0.0_f32, lang.text("无", "None")),
                                        (0.5_f32, lang.text("稀", "Low")),
                                        (1.0_f32, lang.text("中", "Med")),
                                        (1.7_f32, lang.text("密", "High")),
                                    ] {
                                        let active = (app.mesh.pen_trace_density - d).abs() < 0.15;
                                        if ui.selectable_label(active, egui::RichText::new(lbl).size(10.5)).clicked() {
                                            app.mesh.pen_trace_density = d;
                                        }
                                    }
                                    ui.add(
                                        egui::DragValue::new(&mut app.mesh.pen_trace_density)
                                            .range(0.0..=3.0)
                                            .speed(0.05)
                                            .fixed_decimals(1),
                                    )
                                    .on_hover_text(lang.text(
                                        "拖动或输入内点密度，实时预览生成的三角网",
                                        "Adjust interior point density with live mesh preview",
                                    ));
                                    if let Some(si) = slot_idx
                                        && app.mesh.pen_trace_contour.len() >= 3
                                        && svg_icons::svg_chip_btn(
                                            ui,
                                            SvgIcon::Check,
                                            Color32::WHITE,
                                            lang.text("生成网格 (Enter)", "Build Mesh"),
                                            true,
                                            Color32::from_rgb(36, 156, 138),
                                            lang.text("闭合轮廓并自动生成三角网格（保留原网格权重与 FFD）", "Triangulate contour into mesh"),
                                        )
                                        .clicked()
                                    {
                                        app.commit_pen_contour_mesh(si);
                                    }
                                    if (!app.mesh.pen_trace_contour.is_empty() || !app.mesh.pen_trace_interior.is_empty())
                                        && ui.small_button(lang.text("清空", "Clear")).clicked()
                                    {
                                        app.mesh.pen_trace_contour.clear();
                                        app.mesh.pen_trace_interior.clear();
                                    }
                                }
                                MeshEditTool::Subdivide => {
                                    ui.label(
                                        egui::RichText::new(lang.text(
                                            "钢笔切刀：点边面 / 拖线直切 / Shift+多段",
                                            "Pen Knife: Click / Drag / Shift+Polyline",
                                        ))
                                        .size(10.5)
                                        .color(theme::palette().accent_warm),
                                    );
                                    if let Some(si) = slot_idx
                                        && app.mesh.pen_cut_points.len() >= 2
                                    {
                                        if svg_icons::svg_chip_btn(
                                            ui,
                                            SvgIcon::Check,
                                            Color32::WHITE,
                                            lang.text("应用切分 (Enter)", "Apply Cut"),
                                            true,
                                            Color32::from_rgb(186, 128, 32),
                                            lang.text("沿钢笔折线切分全部穿过边并连成折痕", "Slice crossed edges along polyline"),
                                        )
                                        .clicked()
                                        {
                                            app.commit_pen_cut_polyline(si);
                                        }
                                        if ui.small_button(lang.text("取消", "Cancel")).clicked() {
                                            app.mesh.pen_cut_points.clear();
                                            app.mesh.pen_cut_dragging = false;
                                        }
                                    }
                                }
                                _ => {
                                    show_soft_select_hud_controls(app, ui);
                                    if slot_is_mesh || slot_is_region {
                                        ui.separator();
                                        ui.label(egui::RichText::new(lang.text("行列", "Grid")).size(10.5).color(theme::palette().text_muted));
                                        ui.add(egui::DragValue::new(&mut app.mesh.mesh_subdiv_cols).range(2..=24).speed(0.2));
                                        ui.label(egui::RichText::new("×").size(10.5).color(theme::palette().text_muted));
                                        ui.add(egui::DragValue::new(&mut app.mesh.mesh_subdiv_rows).range(2..=24).speed(0.2));
                                        if svg_icons::svg_chip_btn(
                                            ui,
                                            SvgIcon::MeshGrid,
                                            theme::palette().accent_warm,
                                            lang.text("重建网格", "Rebuild"),
                                            false,
                                            theme::palette().accent_warm,
                                            lang.text("按当前列×行生成或重建均匀细分网格（保留已有权重与变形）", "Build or rebuild uniform cols×rows grid"),
                                        )
                                        .clicked()
                                        {
                                            app.resubdivide_selected_mesh_grid(
                                                app.mesh.mesh_subdiv_cols,
                                                app.mesh.mesh_subdiv_rows,
                                            );
                                            app.invalidate_mesh_lattice();
                                        }
                                    }
                                }
                            }
                        });

                        show_selected_vertex_xy_row(app, ui, slot_idx, slot_is_mesh);
                    });
    });
}

// 图像编辑与动画变形帧共用的可编辑图像插槽下拉框
fn show_mesh_slot_picker(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    slot_idx: Option<usize>,
    id_salt: &'static str,
    auto_trace_region: bool,
) {
    if app.document.skeleton.slots.is_empty() {
        return;
    }
    let cur_name = slot_idx
        .and_then(|i| app.document.skeleton.slots.get(i))
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "-".to_string());
    let mut pick: Option<usize> = None;
    egui::ComboBox::from_id_salt(id_salt)
        .width(96.0)
        .selected_text(cur_name)
        .show_ui(ui, |ui| {
            for (si, s) in app.document.skeleton.slots.iter().enumerate() {
                let prefix = match app.document.attachment(si) {
                    Some(Attachment::Mesh(_)) => "◇ ",
                    Some(Attachment::Region(_)) => "□ ",
                    _ => continue,
                };
                if ui
                    .selectable_label(slot_idx == Some(si), format!("{prefix}{}", s.name))
                    .clicked()
                {
                    pick = Some(si);
                }
            }
        });
    if let Some(si) = pick {
        app.select_skinning_slot(si);
        if auto_trace_region && matches!(app.document.attachment(si), Some(Attachment::Region(_))) {
            let tool = app.mesh.mesh_tool;
            app.enter_animate_deform(tool);
        } else {
            app.clear_mesh_interactive_drafts();
        }
    }
}

// 图像编辑与动画变形帧共用的软选衰减参数条
fn show_soft_select_hud_controls(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    if svg_icons::svg_chip_btn(
        ui,
        SvgIcon::FalloffSmooth,
        Color32::from_rgb(110, 212, 255),
        lang.text("软选衰减 (O)", "Soft Select (O)"),
        app.mesh.soft_select,
        Color32::from_rgb(46, 114, 178),
        lang.text("开启后拖拽或 G/R/S 拉伸顶点会平滑带动周边顶点，[ / ] 调半径", "Proportional falloff on drag & G/R/S ([ / ] radius)"),
    )
    .clicked()
    {
        app.mesh.soft_select = !app.mesh.soft_select;
    }
    if app.mesh.soft_select {
        ui.add(
            egui::DragValue::new(&mut app.mesh.soft_select_radius)
                .range(16.0..=260.0)
                .speed(1.5)
                .suffix("px"),
        );
    }
}

// 图像编辑与动画变形帧共用的晶格控制笼参数条
fn show_lattice_hud_controls(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    slot_idx: Option<usize>,
    slot_is_region: bool,
) {
    let lang = app.config.language;
    ui.label(
        egui::RichText::new(lang.text("晶格控制点", "Lattice"))
            .size(10.5)
            .color(theme::ink_color(Color32::from_rgb(138, 198, 255))),
    );
    for (cells, lbl) in [(1usize, "2×2"), (2, "3×3"), (3, "4×4")] {
        let active = app.mesh.lattice_cols == cells && app.mesh.lattice_rows == cells;
        if ui.selectable_label(active, egui::RichText::new(lbl).size(10.5)).clicked() {
            app.mesh.lattice_cols = cells;
            app.mesh.lattice_rows = cells;
            if let Some(si) = slot_idx {
                app.rebuild_lattice_for_slot(si, false);
            }
        }
    }
    if let Some(si) = slot_idx {
        if slot_is_region {
            if svg_icons::svg_chip_btn(
                ui,
                SvgIcon::MeshGrid,
                Color32::WHITE,
                lang.text("转 4×4 网格并启用晶格", "Convert to 4×4 & Enable Lattice"),
                true,
                Color32::from_rgb(56, 122, 206),
                lang.text("先将矩形图细分为网格，再启用晶格控制点拉伸变形", "Subdivide region to mesh and fit lattice"),
            )
            .clicked()
            {
                let before = app.document.skeleton.clone();
                if let Some(Attachment::Region(reg)) = app.document.attachment(si).cloned() {
                    let mesh = app.build_traced_or_grid_mesh(&reg, 4, 4);
                    if let Some(att) = app.document.attachment_mut(si) {
                        *att = Attachment::Mesh(mesh);
                    }
                    app.finish_mesh_edit(si, before);
                }
                app.rebuild_lattice_for_slot(si, false);
            }
        } else if ui
            .small_button(lang.text("贴合重建", "Refit Cage"))
            .on_hover_text(lang.text("按当前网格最新形状重新包裹正交控制晶格（选中≥3顶点可局部包裹）", "Refit orthogonal cage to current mesh"))
            .clicked()
        {
            let use_sel = app.mesh.mesh_selected_vertices.len() >= 3;
            app.rebuild_lattice_for_slot(si, use_sel);
        }
    }
    ui.label(
        egui::RichText::new(lang.text("拖点或 G/R/S+X/Y 拉伸", "Drag or G/R/S + X/Y"))
            .size(10.0)
            .color(theme::palette().text_muted),
    );
}

// 图像编辑与动画变形帧共用的自由控制点参数条
fn show_control_pins_hud_controls(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    slot_idx: Option<usize>,
) {
    let lang = app.config.language;
    let pin_list = slot_idx
        .map(|si| app.slot_control_pin_indices(si))
        .unwrap_or_default();
    ui.label(
        egui::RichText::new(format!(
            "{} {}个",
            lang.text("自由控制点", "Control Pins"),
            pin_list.len()
        ))
        .size(10.5)
        .color(theme::ink_color(Color32::from_rgb(248, 136, 178))),
    );
    let sel_pin = app
        .mesh
        .selected_control_pins
        .last()
        .copied()
        .filter(|pi| pin_list.contains(pi));
    if let Some(pi) = sel_pin {
        let is_locked = app.document.skeleton.control_pins[pi].locked;
        if ui
            .selectable_label(
                is_locked,
                egui::RichText::new(if is_locked {
                    lang.text("🔒 已锁定锚点", "🔒 Locked")
                } else {
                    lang.text("锁为锚点", "Lock Anchor")
                })
                .size(10.5),
            )
            .clicked()
        {
            app.toggle_selected_control_pins_lock();
        }
        ui.label(egui::RichText::new(lang.text("半径", "Radius")).size(10.5).color(theme::palette().text_muted));
        let mut rad = app.document.skeleton.control_pins[pi].radius;
        let r_rad = ui.add(
            egui::DragValue::new(&mut rad)
                .range(0.0..=600.0)
                .speed(2.0)
                .custom_formatter(|v, _| {
                    if v < 1.0 { "全局".to_string() } else { format!("{v:.0}") }
                }),
        );
        if r_rad.drag_started() {
            app.document.history.begin_drag(&app.document.skeleton);
        }
        if r_rad.changed() {
            if !r_rad.dragged() && !r_rad.drag_started() && !r_rad.drag_stopped() {
                app.push_history_snapshot();
            }
            app.document.skeleton.control_pins[pi].radius = rad;
            app.refresh_pose();
        }
        if r_rad.drag_stopped() {
            app.document.history.end_drag(true);
        }
        if ui.small_button(lang.text("删控制点", "Del Pin")).clicked() {
            app.delete_selected_control_pins();
        }
    }
    ui.label(
        egui::RichText::new(lang.text("点空白插点 · 拖点/G/R/S 拉伸", "Click add · Drag/G/R/S deform"))
            .size(10.0)
            .color(theme::palette().text_muted),
    );
}

// 图像编辑与动画变形帧共用的选中顶点精确 X/Y 坐标输入行
fn show_selected_vertex_xy_row(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    slot_idx: Option<usize>,
    slot_is_mesh: bool,
) {
    if !slot_is_mesh {
        return;
    }
    let Some(si) = slot_idx else {
        return;
    };
    let Some(vi) = app.mesh.selected_mesh_vertex else {
        return;
    };
    let base_v = match app.document.attachment(si) {
        Some(Attachment::Mesh(m)) => match m.vertices.get(vi).copied() {
            Some(v) => v,
            None => return,
        },
        _ => return,
    };
    let lang = app.config.language;
    let cur_off = app
        .document.instance
        .slot_deforms
        .get(si)
        .and_then(|d| d.get(vi))
        .copied()
        .unwrap_or(CoreVec2::ZERO);
    let mut px = if app.view.mode == EditorMode::Setup { base_v.x } else { base_v.x + cur_off.x };
    let mut py = if app.view.mode == EditorMode::Setup { base_v.y } else { base_v.y + cur_off.y };

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new(format!(
                "{} #{vi}{}",
                lang.text("顶点", "Vert"),
                if app.mesh.mesh_selected_vertices.len() > 1 {
                    format!(" (+{})", app.mesh.mesh_selected_vertices.len() - 1)
                } else {
                    String::new()
                }
            ))
            .size(11.0)
            .color(theme::ink_color(Color32::from_rgb(255, 220, 96))),
        );
        let rx = ui.add(egui::DragValue::new(&mut px).speed(0.5).prefix("X ").max_decimals(1));
        let ry = ui.add(egui::DragValue::new(&mut py).speed(0.5).prefix("Y ").max_decimals(1));
        let started = rx.drag_started() || ry.drag_started();
        let stopped = rx.drag_stopped() || ry.drag_stopped();
        let dragged = rx.dragged() || ry.dragged();
        if started {
            app.document.history.begin_drag(&app.document.skeleton);
            app.mesh.drag_base_uv_affine = None;
        }
        if rx.changed() || ry.changed() {
            if !dragged && !started && !stopped {
                app.push_history_snapshot();
                app.mesh.drag_base_uv_affine = None;
            }
            if app.view.mode == EditorMode::Setup {
                let bone_idx = app.document.skeleton.slots[si].bone_index;
                let setup_worlds = app.compute_setup_worlds();
                if app.mesh.drag_base_uv_affine.is_none()
                    && let Some(Attachment::Mesh(m)) = app.document.attachment(si)
                {
                    app.mesh.drag_base_uv_affine = fit_mesh_uv_affine(m);
                }
                let uv_affine = app.mesh.drag_base_uv_affine;
                if let Some(Attachment::Mesh(m)) = app.document.attachment_mut(si)
                    && vi < m.vertices.len()
                {
                    let new_pos = CoreVec2::new(px, py);
                    m.vertices[vi] = new_pos;
                    if let Some((au, av)) = uv_affine
                        && vi < m.uvs.len()
                    {
                        m.uvs[vi] = CoreVec2::new(
                            au[0] * new_pos.x + au[1] * new_pos.y + au[2],
                            av[0] * new_pos.x + av[1] * new_pos.y + av[2],
                        );
                    }
                    if !m.weights.is_empty() {
                        sync_vertex_weights_after_move(m, vi, bone_idx, &setup_worlds);
                    }
                }
                if !dragged && !started && !stopped {
                    app.mesh.drag_base_uv_affine = None;
                }
                app.refresh_pose();
            } else {
                app.upsert_mesh_deform_vertex(
                    si,
                    vi,
                    CoreVec2::new(px - base_v.x, py - base_v.y),
                );
            }
        }
        if stopped {
            app.mesh.drag_base_uv_affine = None;
            app.document.history.end_drag(true);
        }
    });
}

fn show_weight_paint_hud(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect, anim_t: f32) {
    let lang = app.config.language;
    let accent = theme::MODE_WEIGHT_PAINT;
    let slot_idx = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len());
    let (slot_is_mesh, mesh_stats) = match slot_idx.and_then(|i| app.document.attachment(i)) {
        Some(Attachment::Mesh(m)) => (true, Some((m.vertices.len(), m.indices.len() / 3))),
        _ => (false, None),
    };
    let target_mesh_count = app.target_mesh_slots().len();

    show_bottom_hud_card(ui, viewport_rect, "viewport_weight_mode_hud", accent, anim_t, 6, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;

                        // 第一行：权重模式 + 网格/目标骨快选 + 当前工具参数（工具按钮统一在左侧 T-Panel）
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            svg_icons::svg_inline(ui, SvgIcon::WeightPaint, 14.0, accent);
                            ui.label(
                                egui::RichText::new(lang.text("权重模式", "Weight Mode"))
                                    .size(11.5)
                                    .strong()
                                    .color(accent),
                            );

                            // 网格插槽快速切换（切换网格不破坏目标骨）
                            if !app.document.skeleton.slots.is_empty() {
                                let cur_slot_lbl = slot_idx
                                    .and_then(|i| app.document.skeleton.slots.get(i))
                                    .map(|s| {
                                        if target_mesh_count > 1 {
                                            format!("{} (+{})", s.name, target_mesh_count - 1)
                                        } else {
                                            s.name.clone()
                                        }
                                    })
                                    .unwrap_or_else(|| "-".to_string());
                                let mut pick_slot: Option<usize> = None;
                                egui::ComboBox::from_id_salt("hud_weight_slot")
                                    .width(96.0)
                                    .selected_text(cur_slot_lbl)
                                    .show_ui(ui, |ui| {
                                        for (si, s) in app.document.skeleton.slots.iter().enumerate() {
                                            let prefix = match app.document.attachment(si) {
                                                Some(Attachment::Mesh(_)) => "◇ ",
                                                Some(Attachment::Region(_)) => "□ ",
                                                _ => "· ",
                                            };
                                            if ui
                                                .selectable_label(slot_idx == Some(si), format!("{prefix}{}", s.name))
                                                .clicked()
                                            {
                                                pick_slot = Some(si);
                                            }
                                        }
                                    });
                                if let Some(si) = pick_slot {
                                    app.select_skinning_slot(si);
                                }
                            }

                            let pb = app.mesh.weight_paint_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
                            let bname = app.document.skeleton.bones.get(pb).map(|b| b.name.clone()).unwrap_or_else(|| "-".to_string());
                            ui.colored_label(theme::bone_weight_color(pb), "●");
                            let mut pick_bone: Option<usize> = None;
                            let bone_cb = egui::ComboBox::from_id_salt("hud_weight_bone")
                                .width(92.0)
                                .selected_text(bname)
                                .show_ui(ui, |ui| {
                                    for (bi, b) in app.document.skeleton.bones.iter().enumerate() {
                                        if ui.selectable_label(pb == bi, &b.name).clicked() {
                                            pick_bone = Some(bi);
                                        }
                                    }
                                });
                            app.record_tutorial_target("hud_weight_bone", bone_cb.response.rect);
                            if let Some(bi) = pick_bone {
                                if app.selection.selected_bones.len() >= 2
                                    && app.selection.selected_bones.contains(&bi)
                                {
                                    app.focus_weight_bone_in_group(bi);
                                } else {
                                    app.select_weight_bone(bi);
                                }
                            }

                            // 多选骨骼组标签（左键切换主骨不清空多选 / 右键移出多选 / × 仅留主骨）
                            if app.selection.selected_bones.len() >= 2 {
                                let group = app.selection.selected_bones.clone();
                                let mut focus_b: Option<usize> = None;
                                let mut remove_b: Option<usize> = None;
                                let mut keep_only_primary = false;
                                ui.label(
                                    egui::RichText::new(format!("{}×{}", lang.text("多骨", "Multi"), group.len()))
                                        .size(10.0)
                                        .strong()
                                        .color(theme::ink_color(Color32::from_rgb(245, 206, 98))),
                                );
                                for &bi in group.iter().take(4) {
                                    let bn = app
                                        .document
                                        .skeleton
                                        .bones
                                        .get(bi)
                                        .map(|b| b.name.as_str())
                                        .unwrap_or("?");
                                    let resp = ui
                                        .selectable_label(
                                            bi == pb,
                                            egui::RichText::new(format!("● {bn}"))
                                                .size(10.0)
                                                .color(theme::ink_color(theme::bone_weight_color(bi))),
                                        )
                                        .on_hover_text(lang.text(
                                            "左键切为主骨（保留多选）· 右键移出多选组",
                                            "LMB: make active bone (keep multi) · RMB: remove from group",
                                        ));
                                    if resp.clicked() {
                                        focus_b = Some(bi);
                                    }
                                    if resp.secondary_clicked() {
                                        remove_b = Some(bi);
                                    }
                                }
                                if group.len() > 4 {
                                    ui.label(
                                        egui::RichText::new(format!("+{}", group.len() - 4))
                                            .size(10.0)
                                            .color(theme::palette().text_muted),
                                    );
                                }
                                if svg_icons::svg_icon_btn(
                                    ui,
                                    SvgIcon::Close,
                                    10.5,
                                    theme::palette().text_muted,
                                    lang.text("退出多骨选择，仅保留当前主骨", "Keep Active Bone Only"),
                                )
                                .clicked()
                                {
                                    keep_only_primary = true;
                                }
                                if let Some(bi) = focus_b {
                                    app.focus_weight_bone_in_group(bi);
                                } else if let Some(bi) = remove_b {
                                    app.toggle_bone_selection(bi);
                                } else if keep_only_primary {
                                    app.select_weight_bone(pb);
                                }
                            }

                            ui.separator();
                            if !slot_is_mesh {
                                ui.colored_label(
                                    theme::palette().accent_warm,
                                    lang.text("未细分网格", "Not a Mesh"),
                                );
                                ui.add(egui::DragValue::new(&mut app.mesh.mesh_subdiv_cols).range(2..=24).speed(0.2));
                                ui.label(egui::RichText::new("×").size(10.5).color(theme::palette().text_muted));
                                ui.add(egui::DragValue::new(&mut app.mesh.mesh_subdiv_rows).range(2..=24).speed(0.2));
                                if svg_icons::svg_chip_btn(
                                    ui,
                                    SvgIcon::MeshAutoFit,
                                    theme::palette().accent_warm,
                                    lang.text("自动网格...", "Auto Mesh..."),
                                    app.view.auto_mesh.is_some(),
                                    theme::palette().accent_warm,
                                    lang.text("打开自动网格设置面板（实时预览并记住工程参数）", "Open Auto Mesh settings panel"),
                                )
                                .clicked()
                                {
                                    app.open_auto_mesh_dialog();
                                }
                                return;
                            }

                            // 只读展示当前在左侧 T-Panel 选中的权重工具名称与网格统计
                            let (tool_name, tool_col) = match app.mesh.weight_tool {
                                WeightPaintTool::Select => (lang.text("选点 (V)", "Select (V)"), theme::ink_color(Color32::from_rgb(235, 188, 56))),
                                WeightPaintTool::HardBind => (lang.text("点绑硬权重 (D)", "Hard Bind (D)"), theme::ink_color(Color32::from_rgb(255, 152, 52))),
                                WeightPaintTool::Add => (lang.text("涂增", "Add"), theme::ink_color(Color32::from_rgb(235, 114, 56))),
                                WeightPaintTool::Subtract => (lang.text("擦减", "Sub"), theme::ink_color(Color32::from_rgb(66, 144, 232))),
                                WeightPaintTool::Erase => (lang.text("橡皮擦", "Erase"), theme::ink_color(Color32::from_rgb(225, 76, 94))),
                                WeightPaintTool::Decay => (lang.text("衰减", "Decay"), theme::ink_color(Color32::from_rgb(76, 168, 236))),
                                WeightPaintTool::Replace => (lang.text("定值", "Set"), theme::ink_color(Color32::from_rgb(206, 168, 42))),
                                WeightPaintTool::Smooth => (lang.text("平滑", "Smooth"), theme::ink_color(Color32::from_rgb(42, 162, 142))),
                                WeightPaintTool::Sharpen => (lang.text("锐化", "Sharpen"), theme::ink_color(Color32::from_rgb(156, 86, 224))),
                                WeightPaintTool::Gradient => (lang.text("渐变", "Gradient"), theme::ink_color(accent)),
                                WeightPaintTool::Knife => (lang.text("切刀", "Knife"), theme::ink_color(Color32::from_rgb(36, 156, 138))),
                            };
                            ui.label(egui::RichText::new(tool_name).size(11.0).strong().color(tool_col));
                            if let Some((vc, tc)) = mesh_stats {
                                ui.label(
                                    egui::RichText::new(format!("{vc}点·{tc}面"))
                                        .size(10.0)
                                        .color(theme::palette().text_muted),
                                );
                            }

                            ui.separator();
                            if app.mesh.weight_tool == WeightPaintTool::HardBind {
                                ui.label(
                                    egui::RichText::new(lang.text(
                                        "点/扫顶点绑 100% · 拖框批量硬绑 · Shift 解绑 · Shift+点骨多选",
                                        "Click/sweep/box verts 100% · Shift unbinds · Shift+click bone multi-select",
                                    ))
                                    .size(10.5)
                                    .color(theme::palette().text_muted),
                                );
                            } else if app.mesh.weight_tool == WeightPaintTool::Select {
                                ui.label(
                                    egui::RichText::new(lang.text(
                                        "点选/拖框选顶点调权重 · 点骨切骨 · Shift+点骨多选",
                                        "Click/box-select verts · click bone / Shift+click multi-bone",
                                    ))
                                    .size(10.5)
                                    .color(theme::palette().text_muted),
                                );
                            } else if app.mesh.weight_tool == WeightPaintTool::Knife {
                                ui.label(
                                    egui::RichText::new(lang.text(
                                        "点边拆边 / 点面 1 分 3 插点（自动插值权重）",
                                        "Click edge to split / face to insert",
                                    ))
                                    .size(10.5)
                                    .color(theme::palette().text_muted),
                                );
                            } else {
                                // 笔刷衰减曲线 + 半径 / 强度 / 定值目标
                                for (fo, icon, tip) in [
                                    (BrushFalloff::Smooth, SvgIcon::FalloffSmooth, lang.text("柔和衰减", "Smooth Falloff")),
                                    (BrushFalloff::Linear, SvgIcon::FalloffLinear, lang.text("线性衰减", "Linear Falloff")),
                                    (BrushFalloff::Hard, SvgIcon::FalloffHard, lang.text("硬边恒定", "Hard Brush")),
                                ] {
                                    if svg_icons::svg_toggle_btn(
                                        ui,
                                        icon,
                                        Vec2::new(20.0, 20.0),
                                        12.0,
                                        app.mesh.weight_brush_falloff == fo,
                                        theme::palette().accent_primary,
                                        theme::palette().text_muted,
                                        tip,
                                    )
                                    .clicked()
                                    {
                                        app.mesh.weight_brush_falloff = fo;
                                    }
                                }
                                if app.mesh.weight_tool == WeightPaintTool::Replace {
                                    ui.label(egui::RichText::new(lang.text("目标", "Target")).size(10.5).color(theme::palette().text_muted));
                                    ui.add(
                                        egui::DragValue::new(&mut app.mesh.weight_target_value)
                                            .range(0.0..=1.0)
                                            .speed(0.02)
                                            .max_decimals(2),
                                    );
                                }
                                if app.mesh.weight_tool != WeightPaintTool::Gradient {
                                    ui.label(egui::RichText::new(lang.text("半径", "R")).size(10.5).color(theme::palette().text_muted));
                                    ui.add(
                                        egui::DragValue::new(&mut app.mesh.weight_brush_radius)
                                            .range(10.0..=180.0)
                                            .speed(1.0)
                                            .suffix("px"),
                                    );
                                }
                                ui.label(
                                    egui::RichText::new(if app.mesh.weight_tool == WeightPaintTool::Decay {
                                        lang.text("衰减", "Decay")
                                    } else {
                                        lang.text("强度", "S")
                                    })
                                    .size(10.5)
                                    .color(theme::palette().text_muted),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut app.mesh.weight_brush_strength)
                                        .range(0.05..=1.0)
                                        .speed(0.02)
                                        .max_decimals(2),
                                );
                            }

                            // 始终可见的实时 X 镜像笔刷开关与镜像/高级权重菜单（无需先选顶点即可操作）
                            if slot_is_mesh
                                && let Some(si) = slot_idx
                            {
                                ui.separator();
                                let mirror_active = app.mesh.weight_mirror_x;
                                let mirror_col = Color32::from_rgb(44, 168, 192);
                                if svg_icons::svg_chip_btn(
                                    ui,
                                    SvgIcon::Sync,
                                    if mirror_active { Color32::WHITE } else { theme::ink_color(mirror_col) },
                                    lang.text("镜像笔刷 X", "Mirror X"),
                                    mirror_active,
                                    mirror_col,
                                    lang.text(
                                        "开启实时 X = 0 对称权重笔刷：刷一侧时同步刷对称侧顶点并自动配对左右骨骼",
                                        "Live X = 0 mirror weight brush: paints both sides and auto-pairs L/R bones",
                                    ),
                                )
                                .clicked()
                                {
                                    app.mesh.weight_mirror_x = !app.mesh.weight_mirror_x;
                                }

                                let partner_slot = app.find_symmetric_mesh_slot(si).map(|pi| {
                                    (pi, app.document.skeleton.slots[pi].name.clone())
                                });
                                ui.menu_button(
                                    egui::RichText::new(lang.text("镜像权重", "Mirror Weights")).size(10.5),
                                    |ui| {
                                        ui.set_min_width(210.0);
                                        if ui.button(lang.text("对称镜像权重 (左 → 右)", "Mirror Weights (L -> R)")).clicked() {
                                            app.mirror_selected_mesh_weights(si, true);
                                            ui.close_menu();
                                        }
                                        if ui.button(lang.text("对称镜像权重 (右 → 左)", "Mirror Weights (R -> L)")).clicked() {
                                            app.mirror_selected_mesh_weights(si, false);
                                            ui.close_menu();
                                        }
                                        if let Some((_, pname)) = &partner_slot {
                                            let lbl = format!("{} → {pname}", lang.text("镜像到对称网格", "Mirror to Partner"));
                                            if ui.button(lbl).clicked() {
                                                app.mirror_selected_mesh_weights_to_partner(si);
                                                ui.close_menu();
                                            }
                                        }
                                        ui.separator();
                                        ui.horizontal(|ui| {
                                            ui.label(lang.text("阈值:", "Min:"));
                                            let mut pct = app.mesh.weight_prune_threshold * 100.0;
                                            if ui.add(egui::DragValue::new(&mut pct).range(0.5..=20.0).speed(0.5).suffix("%")).changed() {
                                                app.mesh.weight_prune_threshold = pct / 100.0;
                                            }
                                            ui.label(lang.text("上限:", "Max:"));
                                            ui.add(egui::DragValue::new(&mut app.mesh.weight_prune_max_bones).range(1..=8));
                                        });
                                        if ui.button(lang.text("修剪碎权重 (Prune)", "Prune Small Weights")).clicked() {
                                            app.prune_selected_mesh_weights(si);
                                            ui.close_menu();
                                        }
                                        if ui.button(lang.text("缝合相邻网格接缝权重 (Weld)", "Weld Seam Weights")).clicked() {
                                            app.weld_selected_mesh_seam_weights(si);
                                            ui.close_menu();
                                        }
                                    },
                                );
                            }
                        });

                        // 第二行：选中 1 个或多个顶点时自动展开精准权重编辑条
                        if slot_is_mesh
                            && let Some(si) = slot_idx
                        {
                            let verts = app.selected_mesh_vertex_list(si);
                            if !verts.is_empty() {
                                let pb = app.mesh.weight_paint_bone.min(app.document.skeleton.bones.len().saturating_sub(1));
                                let slot_bone = app.document.skeleton.slots[si].bone_index;
                                let (avg_w, single_influences) = match app.document.attachment(si) {
                                    Some(Attachment::Mesh(m)) => {
                                        let sum: f32 = verts
                                            .iter()
                                            .map(|&vi| {
                                                if m.weights.is_empty() {
                                                    if pb == slot_bone { 1.0 } else { 0.0 }
                                                } else {
                                                    m.weights
                                                        .get(vi)
                                                        .and_then(|l| l.iter().find(|bw| bw.bone_index == pb))
                                                        .map(|bw| bw.weight)
                                                        .unwrap_or(0.0)
                                                }
                                            })
                                            .sum();
                                        let single = if verts.len() == 1 {
                                            m.weights
                                                .get(verts[0])
                                                .map(|l| l.iter().map(|bw| (bw.bone_index, bw.weight)).collect::<Vec<_>>())
                                                .unwrap_or_default()
                                        } else {
                                            Vec::new()
                                        };
                                        (sum / verts.len() as f32, single)
                                    }
                                    _ => (0.0, Vec::new()),
                                };

                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    let sel_lbl = if verts.len() == 1 {
                                        format!("{} #{}", lang.text("顶点", "Vert"), verts[0])
                                    } else {
                                        format!("{} {}", lang.text("已选顶点", "Verts"), verts.len())
                                    };
                                    ui.label(
                                        egui::RichText::new(sel_lbl)
                                            .size(10.5)
                                            .strong()
                                            .color(theme::ink_color(Color32::from_rgb(255, 224, 92))),
                                    );
                                    ui.colored_label(theme::bone_weight_color(pb), "●");
                                    let mut pct = (avg_w * 100.0).round();
                                    let dr = ui.add(
                                        egui::DragValue::new(&mut pct)
                                            .range(0.0..=100.0)
                                            .speed(1.0)
                                            .suffix("%"),
                                    );
                                    if dr.drag_started() {
                                        app.document.history.begin_drag(&app.document.skeleton);
                                    }
                                    if dr.changed() {
                                        let need_snap = !dr.dragged() && !dr.drag_started();
                                        app.set_vertices_bone_weight(si, &verts, pb, pct / 100.0, need_snap);
                                    }
                                    if dr.drag_stopped() {
                                        app.document.history.end_drag(true);
                                    }
                                    for preset in [0u32, 25, 50, 75, 100] {
                                        let lbl = if preset == 100 {
                                            lang.text("硬绑100%", "Hard 100%").to_string()
                                        } else {
                                            format!("{preset}%")
                                        };
                                        if ui.small_button(lbl).clicked() {
                                            app.set_vertices_bone_weight(si, &verts, pb, preset as f32 / 100.0, true);
                                        }
                                    }
                                    if ui
                                        .small_button(lang.text("平滑选点", "Smooth Sel"))
                                        .clicked()
                                    {
                                        app.smooth_selected_vertices_weights(si);
                                    }
                                    let multi_n = app.selection.selected_bones.len();
                                    let bind_sel_lbl = if multi_n >= 2 {
                                        format!("{} ({multi_n}骨)", lang.text("按已选骨分配", "Assign Multi-Bone"))
                                    } else {
                                        lang.text("自动分配选点", "Auto Assign Sel").to_string()
                                    };
                                    let bind_sel_tip = if multi_n >= 2 {
                                        lang.text(
                                            "仅对当前选中顶点按已选多根骨骼自动分配权重，未选顶点保持不变",
                                            "Assign automatic weights from selected bones to selected vertices only",
                                        )
                                    } else {
                                        lang.text(
                                            "仅对当前选中顶点按距离自动分配权重；Shift+点骨多选后可限定分配范围",
                                            "Auto-assign selected vertices; multi-select bones with Shift+click to scope",
                                        )
                                    };
                                    if ui
                                        .small_button(bind_sel_lbl)
                                        .on_hover_text(bind_sel_tip)
                                        .clicked()
                                    {
                                        app.auto_bind_selected_vertices_weights(si);
                                    }
                                    if ui
                                        .small_button(lang.text("复制权重", "Copy W"))
                                        .on_hover_text(lang.text("复制当前主选顶点的完整骨骼权重", "Copy active vertex weights"))
                                        .clicked()
                                    {
                                        app.copy_selected_vertex_weights(si);
                                    }
                                    if ui
                                        .add_enabled(
                                            !app.mesh.copied_vertex_weights.is_empty(),
                                            egui::Button::new(lang.text("粘贴权重", "Paste W")).small(),
                                        )
                                        .on_hover_text(lang.text("粘贴剪贴板权重到当前选中顶点", "Paste copied weights to selected vertices"))
                                        .clicked()
                                    {
                                        app.paste_vertex_weights_to_selected(si);
                                    }
                                    if !single_influences.is_empty() {
                                        ui.separator();
                                        let mut switch_bone: Option<usize> = None;
                                        for (bi, w) in single_influences.iter().take(4) {
                                            let bn = app
                                                .document
                                                .skeleton
                                                .bones
                                                .get(*bi)
                                                .map(|b| b.name.as_str())
                                                .unwrap_or("?");
                                            let txt = egui::RichText::new(format!("● {bn} {:.0}%", w * 100.0))
                                                .size(10.0)
                                                .color(theme::ink_color(theme::bone_weight_color(*bi)));
                                            if ui
                                                .selectable_label(*bi == pb, txt)
                                                .on_hover_text(lang.text("点击切换该骨骼为当前编辑目标骨", "Click to edit this bone's weight"))
                                                .clicked()
                                            {
                                                switch_bone = Some(*bi);
                                            }
                                        }
                                        if let Some(bi) = switch_bone {
                                            if app.selection.selected_bones.len() >= 2
                                                && app.selection.selected_bones.contains(&bi)
                                            {
                                                app.focus_weight_bone_in_group(bi);
                                            } else {
                                                app.select_weight_bone(bi);
                                            }
                                        }
                                    }
                                    if svg_icons::svg_icon_btn(
                                        ui,
                                        SvgIcon::Close,
                                        11.0,
                                        theme::palette().text_muted,
                                        lang.text("取消选中顶点", "Clear Vertex Selection"),
                                    )
                                    .clicked()
                                    {
                                        app.mesh.selected_mesh_vertex = None;
                                        app.mesh.mesh_selected_vertices.clear();
                                    }
                                });
                            }
                        }
                    });
    });
}

// 装配/动画模式下使用移动(G)/旋转(R)/缩放(S)工具时的视口底部精确数值输入胶囊
fn show_precision_transform_hud(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    viewport_rect: Rect,
    anim_t: f32,
) {
    let idx = app.selection.selected_bone;
    if idx >= app.document.skeleton.bones.len() {
        return;
    }
    let lang = app.config.language;
    let pal = theme::palette();

    let (accent, title) = match app.view.tool {
        TransformTool::Move => (theme::AXIS_X, lang.text("精确移动", "Move")),
        TransformTool::Rotate => (theme::AXIS_ROT, lang.text("精确旋转", "Precision Rotate")),
        TransformTool::Scale => (theme::AXIS_Y, lang.text("精确缩放", "Precision Scale")),
        TransformTool::Shear => (theme::KEY_YELLOW, lang.text("斜切变形", "Shear")),
        TransformTool::Pose => (theme::palette().accent_warm, lang.text("临时姿势链 (Pose)", "Pose Chain")),
        TransformTool::Select => return,
    };

    let targets: Vec<usize> = if app.selection.selected_bones.is_empty() {
        vec![idx]
    } else {
        app.selection.selected_bones
            .iter()
            .copied()
            .filter(|&b| b < app.document.skeleton.bones.len())
            .collect()
    };
    let base_pose = app.editable_pose(idx);
    let bone_label = if targets.len() > 1 {
        format!("{} (+{})", app.document.skeleton.bones[idx].name, targets.len() - 1)
    } else {
        app.document.skeleton.bones[idx].name.clone()
    };

    show_bottom_hud_card(ui, viewport_rect, "viewport_precision_transform_hud", accent, anim_t, 5, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(egui::RichText::new(title).size(11.5).strong().color(accent));
                        ui.label(egui::RichText::new(&bone_label).size(11.0).color(pal.text_muted));
                        ui.separator();

                        match app.view.tool {
                            TransformTool::Move => {
                                let mut nx = base_pose.x;
                                let mut ny = base_pose.y;
                                ui.label(egui::RichText::new("X").size(11.0).strong().color(theme::AXIS_X));
                                let rx = ui.add(egui::DragValue::new(&mut nx).speed(0.5).max_decimals(2).suffix("px"));
                                ui.label(egui::RichText::new("Y").size(11.0).strong().color(theme::AXIS_Y));
                                let ry = ui.add(egui::DragValue::new(&mut ny).speed(0.5).max_decimals(2).suffix("px"));
                                let started = rx.drag_started() || ry.drag_started();
                                let stopped = rx.drag_stopped() || ry.drag_stopped();
                                let dragged = rx.dragged() || ry.dragged();
                                if started {
                                    app.document.history.begin_drag(&app.document.skeleton);
                                }
                                if rx.changed() || ry.changed() {
                                    if !dragged && !started && !stopped {
                                        app.push_history_snapshot();
                                    }
                                    let dx = nx - base_pose.x;
                                    let dy = ny - base_pose.y;
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.x += dx;
                                            p.y += dy;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::TRANSLATE, None);
                                }
                                if stopped {
                                    app.document.history.end_drag(true);
                                }

                                ui.separator();
                                ui.label(egui::RichText::new("Δ").size(11.0).color(pal.text_muted));
                                let rdx = ui.add(egui::DragValue::new(&mut app.view.transform_delta_x).speed(0.5).prefix("X ").max_decimals(1));
                                let rdy = ui.add(egui::DragValue::new(&mut app.view.transform_delta_y).speed(0.5).prefix("Y ").max_decimals(1));
                                let enter_apply = (rdx.lost_focus() || rdy.lost_focus())
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                if (enter_apply
                                    || svg_icons::svg_icon_btn(
                                        ui,
                                        SvgIcon::Check,
                                        13.0,
                                        Color32::from_rgb(104, 224, 152),
                                        lang.text("按增量 (ΔX, ΔY) 精确偏移所有选中骨骼", "Apply Relative Offset (ΔX, ΔY)"),
                                    )
                                    .clicked())
                                    && (app.view.transform_delta_x.abs() > 1e-5 || app.view.transform_delta_y.abs() > 1e-5)
                                {
                                    app.push_history_snapshot();
                                    let dx = app.view.transform_delta_x;
                                    let dy = app.view.transform_delta_y;
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.x += dx;
                                            p.y += dy;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::TRANSLATE, None);
                                }

                                if svg_icons::svg_icon_btn(
                                    ui,
                                    SvgIcon::Reset,
                                    13.0,
                                    pal.text_muted,
                                    lang.text("位移归零 (0, 0)", "Reset Translation to (0, 0)"),
                                )
                                .clicked()
                                {
                                    app.push_history_snapshot();
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.x = 0.0;
                                            p.y = 0.0;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::TRANSLATE, None);
                                }
                            }
                            TransformTool::Rotate => {
                                let mut deg = base_pose.rotation;
                                ui.label(egui::RichText::new(lang.text("角度", "Angle")).size(11.0).color(theme::AXIS_ROT));
                                let rr = ui.add(egui::DragValue::new(&mut deg).speed(0.5).max_decimals(2).suffix("°"));
                                if rr.drag_started() {
                                    app.document.history.begin_drag(&app.document.skeleton);
                                }
                                if rr.changed() {
                                    if !rr.dragged() && !rr.drag_started() && !rr.drag_stopped() {
                                        app.push_history_snapshot();
                                    }
                                    let delta = deg - base_pose.rotation;
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.rotation += delta;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::ROTATE, None);
                                }
                                if rr.drag_stopped() {
                                    app.document.history.end_drag(true);
                                }

                                ui.separator();
                                for step in [-90.0_f32, -15.0_f32, 15.0_f32, 90.0_f32] {
                                    let lbl = if step > 0.0 {
                                        format!("+{:.0}°", step)
                                    } else {
                                        format!("{:.0}°", step)
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(lbl).size(10.5).color(pal.text_primary),
                                            )
                                            .fill(pal.bg_input)
                                            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                            .corner_radius(CornerRadius::same(4))
                                            .small(),
                                        )
                                        .clicked()
                                    {
                                        app.push_history_snapshot();
                                        let edits: Vec<(usize, BonePose)> = targets
                                            .iter()
                                            .map(|&bi| {
                                                let mut p = app.editable_pose(bi);
                                                p.rotation += step;
                                                (bi, p)
                                            })
                                            .collect();
                                        app.document.playing = false;
                                        app.apply_edited_poses(&edits, KeyChannels::ROTATE, None);
                                    }
                                }

                                if svg_icons::svg_icon_btn(
                                    ui,
                                    SvgIcon::Reset,
                                    13.0,
                                    pal.text_muted,
                                    lang.text("旋转角度归零 (0°)", "Reset Rotation to 0°"),
                                )
                                .clicked()
                                {
                                    app.push_history_snapshot();
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.rotation = 0.0;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::ROTATE, None);
                                }
                            }
                            TransformTool::Scale => {
                                let mut sx = base_pose.scale_x;
                                let mut sy = base_pose.scale_y;
                                ui.label(egui::RichText::new("SX").size(11.0).strong().color(theme::AXIS_X));
                                let rx = ui.add(egui::DragValue::new(&mut sx).speed(0.01).max_decimals(3));
                                ui.label(egui::RichText::new("SY").size(11.0).strong().color(theme::AXIS_Y));
                                let ry = ui.add(egui::DragValue::new(&mut sy).speed(0.01).max_decimals(3));

                                if svg_icons::svg_toggle_btn(
                                    ui,
                                    SvgIcon::Link,
                                    Vec2::new(22.0, 22.0),
                                    13.0,
                                    app.view.transform_scale_lock,
                                    theme::palette().accent_primary,
                                    pal.text_muted,
                                    lang.text("锁定 X/Y 等比缩放", "Lock Uniform X/Y Scale"),
                                )
                                .clicked()
                                {
                                    app.view.transform_scale_lock = !app.view.transform_scale_lock;
                                }

                                let started = rx.drag_started() || ry.drag_started();
                                let stopped = rx.drag_stopped() || ry.drag_stopped();
                                let dragged = rx.dragged() || ry.dragged();
                                if started {
                                    app.document.history.begin_drag(&app.document.skeleton);
                                }
                                if rx.changed() || ry.changed() {
                                    if !dragged && !started && !stopped {
                                        app.push_history_snapshot();
                                    }
                                    if app.view.transform_scale_lock {
                                        if rx.changed() && base_pose.scale_x.abs() > 1e-4 {
                                            sy = base_pose.scale_y * (sx / base_pose.scale_x);
                                        } else if ry.changed() && base_pose.scale_y.abs() > 1e-4 {
                                            sx = base_pose.scale_x * (sy / base_pose.scale_y);
                                        }
                                    }
                                    let dsx = sx - base_pose.scale_x;
                                    let dsy = sy - base_pose.scale_y;
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            if app.view.transform_scale_lock && base_pose.scale_x.abs() > 1e-4 && base_pose.scale_y.abs() > 1e-4 {
                                                p.scale_x *= sx / base_pose.scale_x;
                                                p.scale_y *= sy / base_pose.scale_y;
                                            } else {
                                                p.scale_x += dsx;
                                                p.scale_y += dsy;
                                            }
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::SCALE, None);
                                }
                                if stopped {
                                    app.document.history.end_drag(true);
                                }

                                if svg_icons::svg_icon_btn(
                                    ui,
                                    SvgIcon::Reset,
                                    13.0,
                                    pal.text_muted,
                                    lang.text("缩放重置为 (1.0, 1.0)", "Reset Scale to (1.0, 1.0)"),
                                )
                                .clicked()
                                {
                                    app.push_history_snapshot();
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.scale_x = 1.0;
                                            p.scale_y = 1.0;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::SCALE, None);
                                }
                            }
                            TransformTool::Shear => {
                                let mut sx = base_pose.shear_x;
                                let mut sy = base_pose.shear_y;
                                ui.label(egui::RichText::new("ShearX").size(11.0).strong().color(theme::AXIS_X));
                                let rx = ui.add(egui::DragValue::new(&mut sx).speed(0.5).range(-85.0..=85.0).suffix("°"));
                                ui.label(egui::RichText::new("ShearY").size(11.0).strong().color(theme::AXIS_Y));
                                let ry = ui.add(egui::DragValue::new(&mut sy).speed(0.5).range(-85.0..=85.0).suffix("°"));
                                if rx.drag_started() || ry.drag_started() {
                                    app.document.history.begin_drag(&app.document.skeleton);
                                }
                                if rx.changed() || ry.changed() {
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.shear_x = sx;
                                            p.shear_y = sy;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::SHEAR, None);
                                }
                                if rx.drag_stopped() || ry.drag_stopped() {
                                    app.document.history.end_drag(true);
                                }
                                if ui.small_button(lang.text("归零", "Reset")).clicked() {
                                    app.push_history_snapshot();
                                    let edits: Vec<(usize, BonePose)> = targets
                                        .iter()
                                        .map(|&bi| {
                                            let mut p = app.editable_pose(bi);
                                            p.shear_x = 0.0;
                                            p.shear_y = 0.0;
                                            (bi, p)
                                        })
                                        .collect();
                                    app.document.playing = false;
                                    app.apply_edited_poses(&edits, KeyChannels::SHEAR, None);
                                }
                            }
                            TransformTool::Pose => {
                                ui.label(egui::RichText::new(lang.text("联动节数:", "Chain:")).size(11.0).color(pal.text_muted));
                                ui.add(egui::DragValue::new(&mut app.view.pose_chain_len).range(1..=8));
                                ui.label(
                                    egui::RichText::new(lang.text("直接拖拽视口弯曲整条骨骼链（无需建立永久 IK）", "Drag in viewport to bend bone chain without permanent IK"))
                                        .size(11.0)
                                        .color(pal.text_muted),
                                );
                            }
                            _ => {}
                        }
                        if matches!(app.view.tool, TransformTool::Move | TransformTool::Rotate | TransformTool::Scale) {
                            ui.separator();
                            let sp_lbl = match app.view.transform_space {
                                crate::app::TransformSpace::Local => lang.text("局部轴", "Local"),
                                crate::app::TransformSpace::Parent => lang.text("父级轴", "Parent"),
                                crate::app::TransformSpace::World => lang.text("世界轴", "World"),
                            };
                            if ui
                                .small_button(sp_lbl)
                                .on_hover_text(lang.text("点击切换移动/锁轴坐标系：局部 → 父级 → 世界", "Cycle transform space: Local / Parent / World"))
                                .clicked()
                            {
                                app.view.transform_space = match app.view.transform_space {
                                    crate::app::TransformSpace::Local => crate::app::TransformSpace::Parent,
                                    crate::app::TransformSpace::Parent => crate::app::TransformSpace::World,
                                    crate::app::TransformSpace::World => crate::app::TransformSpace::Local,
                                };
                            }
                            if targets.len() > 1 && matches!(app.view.tool, TransformTool::Rotate | TransformTool::Scale) {
                                let pv_lbl = match app.view.pivot_mode {
                                    crate::app::PivotMode::Individual => lang.text("各自枢轴", "Individual"),
                                    crate::app::PivotMode::Common => lang.text("共同枢轴", "Common"),
                                };
                                if ui
                                    .small_button(pv_lbl)
                                    .on_hover_text(lang.text("切换多骨旋转/缩放枢轴：各自原点 ↔ 共同质心", "Toggle multi-bone pivot: Individual / Common centroid"))
                                    .clicked()
                                {
                                    app.view.pivot_mode = match app.view.pivot_mode {
                                        crate::app::PivotMode::Individual => crate::app::PivotMode::Common,
                                        crate::app::PivotMode::Common => crate::app::PivotMode::Individual,
                                    };
                                }
                            }
                        }
                    });
    });
}
