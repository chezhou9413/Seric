// 中央 2D 视口主调度、HUD 信息胶囊、右上叠加层快切栏与左侧悬浮工具条

mod auto_mesh_ui;
mod bone_extrude_ui;
mod bone_subdivide_ui;
mod control_bone_draw;
mod draw_util;
pub mod gl_batch;
mod onion;
use onion::draw_onion_skin_pass;
mod interaction;
mod mesh_lattice_ui;
mod mesh_pen_ui;
mod mesh_pins_ui;
mod mesh_subdivide_ui;
mod mesh_tools;
pub(crate) mod modal_transform;
mod mode_hud;
mod path_draw_ui;
pub mod reference_ui;
mod render;
mod rulers;
mod special_points_ui;

use crate::app::{
    AxisConstraint, EditorMode, MeshEditTool, SelectMode, SericApp, TransformTool, WeightPaintTool,
    WorkMode,
};
use crate::config::keymap::ShortcutAction;
use crate::config::settings::OnionSkinLayer;
use crate::ui::icons::{self, Icon};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use seric_core::Vec2 as CoreVec2;
use draw_util::draw_tag_pill;
use interaction::{handle_camera_input, handle_transform_interaction, pick_bone, pick_slot};
use render::{
    draw_active_gizmo, draw_armature_bones, draw_box_select_overlay, draw_constraints_overlay,
    draw_core_batches, draw_selected_slots_overlay, draw_special_overlays,
    draw_viewport_grid,
};

// 渲染中央 2D 视口画布与悬浮工具条
pub fn show_viewport(app: &mut SericApp, ui: &mut egui::Ui) {
    let available = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
    crate::ui::blend_pad_panel::update_blend_pad_cursor_tracking(app, ui.ctx(), rect);
    if matches!(app.tutorial.current_step().map(|s| &s.goal), Some(seric_plugin_api::TutorialGoal::ActionEvent { event }) if event == "blend_pad_gaze_previewed")
        && response.hovered()
        && ui.input(|i| i.pointer.delta().length_sq() > 0.0 && i.pointer.hover_pos().is_some_and(|p| p.x > rect.center().x))
        && app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad).is_some_and(|pad| pad.enabled && pad.follow_cursor)
    {
        app.tutorial.push_event("blend_pad_gaze_previewed");
    }
    let painter = ui.painter_at(rect);

    let bg_g = app.config.viewport_bg_gray;
    painter.rect_filled(rect, 0.0, Color32::from_rgb(bg_g, bg_g, bg_g));
    let page = app.active_page().clone();
    if page.show_grid {
        draw_viewport_grid(&painter, rect, app.view.pan, app.view.zoom, bg_g);
    }
    let show_onion = page.show_onion_skin && app.view.mode == EditorMode::Animate;
    if show_onion {
        match app.config.onion_layer {
            OnionSkinLayer::Behind => draw_onion_skin_pass(&painter, rect, app, true, true),
            OnionSkinLayer::Split => draw_onion_skin_pass(&painter, rect, app, true, false),
            OnionSkinLayer::InFront => {}
        }
    }
    reference_ui::paint_reference_image(&painter, rect, app, false);
    draw_core_batches(&painter, rect, app);
    reference_ui::paint_reference_image(&painter, rect, app, true);
    if show_onion {
        match app.config.onion_layer {
            OnionSkinLayer::InFront => draw_onion_skin_pass(&painter, rect, app, true, true),
            OnionSkinLayer::Split => draw_onion_skin_pass(&painter, rect, app, false, true),
            OnionSkinLayer::Behind => {}
        }
    }

    let modal_active = app.view.modal_transform.is_some();
    let mesh_vp = app.is_mesh_viewport_active();
    let hovered_gizmo_axis = (!modal_active && !mesh_vp && response.hovered())
        .then(|| response.hover_pos().and_then(|pos| render::hit_test_active_gizmo(app, rect, pos)))
        .flatten();
    let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
    let allow_bone_hover_in_weight = app.work_mode() == WorkMode::WeightPaint
        && (matches!(app.mesh.weight_tool, WeightPaintTool::Select | WeightPaintTool::HardBind)
            || ctrl_held);
    let hovered_bone = if !modal_active
        && hovered_gizmo_axis.is_none()
        && response.hovered()
        && page.show_bones
        && ((!mesh_vp && app.selection.select_mode != SelectMode::ImagesOnly)
            || allow_bone_hover_in_weight)
    {
        response.hover_pos().and_then(|pos| {
            if app.work_mode() == WorkMode::WeightPaint
                && !ctrl_held
                && mesh_tools::has_hovered_weight_vertex(app, rect, pos)
            {
                None
            } else {
                pick_bone(app, rect, pos)
            }
        })
    } else {
        None
    };
    let hovered_slot = if !modal_active
        && hovered_gizmo_axis.is_none()
        && response.hovered()
        && !mesh_vp
        && hovered_bone.is_none()
        && app.selection.select_mode != SelectMode::BonesOnly
    {
        response.hover_pos().and_then(|pos| pick_slot(app, rect, pos))
    } else {
        None
    };

    draw_selected_slots_overlay(&painter, rect, app, hovered_slot);
    if page.show_bones {
        draw_armature_bones(&painter, rect, app, hovered_bone);
        draw_constraints_overlay(&painter, rect, app);
    }
    if !mesh_vp {
        draw_active_gizmo(
            &painter,
            rect,
            app,
            app.view.active_gizmo_axis.or(hovered_gizmo_axis),
        );
    }
    draw_box_select_overlay(&painter, rect, app, ui);
    if mesh_vp {
        mesh_tools::draw_mesh_and_weight_overlay(&painter, rect, app, response.hover_pos());
    }
    draw_special_overlays(&painter, rect, app, response.hover_pos());
    path_draw_ui::draw_path_draw_overlay(&painter, rect, app, response.hover_pos());
    bone_extrude_ui::draw_bone_extrude_overlay(&painter, rect, app, response.hover_pos(), ui);
    bone_subdivide_ui::draw_bone_subdivide_overlay(&painter, rect, app);
    mesh_subdivide_ui::draw_mesh_subdivide_overlay(&painter, rect, app);
    auto_mesh_ui::draw_auto_mesh_overlay(&painter, rect, app);

    let ruler_consumed = rulers::show_rulers_and_guides(app, ui, rect);
    let crop_consumed = rulers::show_export_crop_box(app, ui, rect);

    let path_drawing = app.view.path_draw.is_some();
    let bone_extruding = app.view.bone_extrude.is_some();
    let bone_subdividing = app.view.bone_subdivide.is_some();
    let mesh_subdividing = app.view.mesh_subdivide.is_some();
    if ruler_consumed || crop_consumed {
        // 标尺拖出参考线或导出裁剪框角点拖拽时暂停画布骨骼交互
    } else if modal_active {
        modal_transform::handle_modal_transform_input(app, rect, ui);
        modal_transform::draw_modal_transform_overlay(
            &painter,
            rect,
            app,
            ui.input(|i| i.pointer.latest_pos()),
        );
    } else if bone_subdividing {
        // 细分骨骼预览期间滚轮专用于调整段数，不触发画布缩放
        bone_subdivide_ui::handle_bone_subdivide_interaction(app, rect, &response, ui);
    } else if mesh_subdividing {
        // 细分网格预览期间滚轮专用于调整行列密度，不触发画布缩放
        mesh_subdivide_ui::handle_mesh_subdivide_interaction(app, rect, &response, ui);
    } else if bone_extruding {
        // 挤出骨骼期间滚轮专用于微调骨长，不触发画布缩放
        bone_extrude_ui::handle_bone_extrude_interaction(app, rect, &response, ui);
    } else {
        handle_camera_input(app, rect, &response, ui);
        if path_draw_ui::handle_path_draw_interaction(app, rect, &response, ui) {
            // 画布路径点画模式已接管交互
        } else if mesh_vp {
            mesh_tools::handle_mesh_and_weight_interaction(app, rect, &response, ui);
            if response.secondary_clicked()
                && let Some(si) = app.selection.selected_slot
                && app.work_mode() == WorkMode::MeshEdit
            {
                app.view.viewport_context_menu =
                    Some(crate::app::session::ViewportContextTarget::Slot(si));
            }
        } else if !special_points_ui::handle_special_attachment_points(app, rect, &response, ui) {
            handle_transform_interaction(app, rect, &response, ui);
            if response.secondary_clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                open_viewport_context_menu_at(app, rect, pos, page.show_bones);
            }
        }
    }

    // 根据交互状态提供直观鼠标指针反馈（模态变换、路径点画、挤出与细分期间保持专属指针）
    if !modal_active && !path_drawing && !bone_extruding && !bone_subdividing && !mesh_subdividing {
        if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if let Some(axis) = app.view.active_gizmo_axis.or(hovered_gizmo_axis) {
            ui.ctx().set_cursor_icon(match (app.view.tool, axis) {
                (_, AxisConstraint::X) => egui::CursorIcon::ResizeHorizontal,
                (_, AxisConstraint::Y) => egui::CursorIcon::ResizeVertical,
                (TransformTool::Move, AxisConstraint::None) => egui::CursorIcon::Move,
                (TransformTool::Rotate, AxisConstraint::None) => egui::CursorIcon::Grabbing,
                _ => egui::CursorIcon::ResizeNwSe,
            });
        } else if hovered_bone.is_some() || hovered_slot.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    // 网格/权重模式下在视口边缘绘制专属模式色细框，切换模式时播放流光脉冲提示
    let wm = app.work_mode();
    match wm {
        WorkMode::MeshEdit => {
            painter.rect_stroke(
                rect.shrink(1.0),
                0.0,
                Stroke::new(2.0_f32, theme::MODE_MESH_EDIT),
                egui::StrokeKind::Inside,
            );
        }
        WorkMode::WeightPaint => {
            painter.rect_stroke(
                rect.shrink(1.0),
                0.0,
                Stroke::new(2.0_f32, theme::MODE_WEIGHT_PAINT),
                egui::StrokeKind::Inside,
            );
        }
        WorkMode::Animate if app.is_animate_deform_active() => {
            painter.rect_stroke(
                rect.shrink(1.0),
                0.0,
                Stroke::new(2.0_f32, Color32::from_rgb(76, 178, 255)),
                egui::StrokeKind::Inside,
            );
        }
        WorkMode::Setup | WorkMode::Animate => {}
    }
    if app.config.enable_animations && app.view.mode_switch_pulse > 0.01 {
        draw_mode_transition_pulse(&painter, rect, app);
    }

    draw_viewport_overlay_text(&painter, rect, app);
    draw_hovered_bone_tag(&painter, rect, app, hovered_bone);
    draw_hovered_slot_tag(&painter, rect, app, hovered_slot, response.hover_pos());
    draw_event_toast(&painter, rect, app);
    if page.show_toolbar {
        show_floating_toolbar(app, ui, rect);
    }
    show_viewport_overlays_bar(app, ui, rect);
    if app.view.show_fade_popover {
        show_fade_popover(app, ui, rect);
    }
    if app.view.show_onion_popover {
        show_onion_skin_popover(app, ui, rect);
    }
    reference_ui::show_reference_popover(app, ui, rect);
    if app.view.path_draw.is_some() {
        path_draw_ui::show_path_draw_hud(app, ui, rect);
    } else if app.view.bone_subdivide.is_some() {
        bone_subdivide_ui::show_bone_subdivide_hud(app, ui, rect);
    } else if app.view.mesh_subdivide.is_some() {
        mesh_subdivide_ui::show_mesh_subdivide_hud(app, ui, rect);
    } else if app.view.auto_mesh.is_some() {
        auto_mesh_ui::show_auto_mesh_panel(app, ui, rect);
    } else if app.view.bone_extrude.is_some() {
        bone_extrude_ui::show_bone_extrude_hud(app, ui, rect);
    } else {
        mode_hud::show_mode_context_hud(app, ui, rect);
    }
    if !modal_active && !path_drawing && !bone_extruding && !bone_subdividing && !mesh_subdividing {
        if let Some(target) = app.view.viewport_context_menu {
            let mut menu_open = false;
            response.context_menu(|ui| {
                menu_open = true;
                crate::ui::context_menus::show_viewport_context_menu_contents(app, ui, target);
            });
            if !menu_open {
                app.view.viewport_context_menu = None;
            }
        } else if response.context_menu_opened() {
            response.context_menu(|ui| ui.close_menu());
        }
    }
    crate::plugins::ui_runtime::show_plugin_viewport_hud(app, ui, rect);
    app.record_tutorial_target("viewport_canvas", rect.shrink(6.0));
}

// 干净右键点击视口时按命中对象（骨骼优先、图像其次）设置上下文菜单目标；点中空白则关闭
fn open_viewport_context_menu_at(
    app: &mut SericApp,
    rect: Rect,
    pos: Pos2,
    show_bones: bool,
) {
    let allow_bones = show_bones && app.selection.select_mode != SelectMode::ImagesOnly;
    let allow_images = app.selection.select_mode != SelectMode::BonesOnly;
    if allow_bones && let Some(bi) = pick_bone(app, rect, pos) {
        if !app.is_bone_selected(bi) {
            app.select_single_bone(bi);
        }
        app.panels.prop_tab = crate::app::PropertyTab::Bone;
        app.view.viewport_context_menu =
            Some(crate::app::session::ViewportContextTarget::Bone(bi));
        return;
    }
    if allow_images && let Some(si) = pick_slot(app, rect, pos) {
        if !app.selection.selected_slots.contains(&si) {
            app.select_single_slot(si, false);
        }
        app.view.viewport_context_menu =
            Some(crate::app::session::ViewportContextTarget::Slot(si));
        return;
    }
    app.view.viewport_context_menu = None;
}

pub(super) fn world_to_screen(rect: Rect, pan: Vec2, zoom: f32, x: f32, y: f32) -> Pos2 {
    let center = rect.center() + pan;
    Pos2::new(center.x + x * zoom, center.y - y * zoom)
}

// 骨骼点选命中度量（区分关节点、骨身内部与容错外环，消除长骨压制短骨或父骨抢占子骨关节）
pub(super) struct BoneHitMetrics {
    pub head_dist: f32,
    pub perp_dist: f32,
    pub edge_dist: f32,
    pub screen_len: f32,
    pub on_head: bool,
    pub inside_body: bool,
    pub has_length: bool,
}

// 绘制、点选和框选共用的 Spine 风格纤细骨骼几何（屏幕空间微幅随缩放变化，避免放大时臃肿）
pub(super) struct BoneGlyph {
    pub head: Pos2,
    pub tip: Pos2,
    pub wing: f32,
    pub head_r: f32,
    pub screen_len: f32,
    pub has_length: bool,
}

impl BoneGlyph {
    pub(super) const SHOULDER_T: f32 = 0.14;

    pub(super) fn new(app: &SericApp, rect: Rect, world: seric_core::Affine2D, length: f32) -> Self {
        let zoom = app.view.zoom;
        let head = world_to_screen(rect, app.view.pan, zoom, world.tx, world.ty);
        let endpoint = world.transform_point(CoreVec2::new(length.max(0.0), 0.0));
        let tip = world_to_screen(rect, app.view.pan, zoom, endpoint.x, endpoint.y);
        let screen_len = head.distance(tip);
        let has_length = length > 0.5 && screen_len > 4.0;
        let zoom_gentle = zoom.clamp(0.25, 4.0).powf(0.22);
        let width_scale = app.config.bone_width_scale;
        let joint_scale = app.config.bone_joint_scale;
        let max_wing = 4.8 * zoom_gentle * width_scale;
        let wing = if has_length {
            (screen_len * 0.068).min(max_wing).max(1.8 * width_scale.min(1.0))
        } else {
            0.0
        };
        let short_factor = if length > 0.5 {
            (screen_len / 22.0).clamp(0.58, 1.0)
        } else {
            1.0
        };
        let head_r = (2.7 * zoom_gentle * joint_scale * short_factor).clamp(1.8, 5.4);
        Self {
            head,
            tip,
            wing,
            head_r,
            screen_len,
            has_length,
        }
    }

    // 计算光标相对关节点、中心轴与骨身轮廓的距离，供分层优先级拾取使用
    pub(super) fn hit_metrics(&self, point: Pos2) -> BoneHitMetrics {
        let head_dist = self.head.distance(point);
        let head_hit_r = (self.head_r + 3.8).clamp(6.2, 10.5);
        let on_head = head_dist <= head_hit_r;
        if !self.has_length {
            return BoneHitMetrics {
                head_dist,
                perp_dist: head_dist,
                edge_dist: (head_dist - self.head_r).max(0.0),
                screen_len: self.screen_len,
                on_head,
                inside_body: false,
                has_length: false,
            };
        }
        let axis = self.tip - self.head;
        let len = self.screen_len;
        let t = (point - self.head).dot(axis) / (len * len);
        let closest = self.head + axis * t.clamp(0.0, 1.0);
        let perp_dist = closest.distance(point);
        let half = if (0.0..=1.0).contains(&t) {
            self.wing
                * if t < Self::SHOULDER_T {
                    t / Self::SHOULDER_T
                } else {
                    (1.0 - t) / (1.0 - Self::SHOULDER_T)
                }
        } else {
            0.0
        };
        // 末端最后 6% 让位给子骨关节点，避免骨骼链中父骨尖端抢占子骨圆点点击
        let inside_body = (0.0..=0.94).contains(&t) && perp_dist <= half + 1.5;
        let edge_dist = (perp_dist - half).max(0.0);
        BoneHitMetrics {
            head_dist,
            perp_dist,
            edge_dist,
            screen_len: len,
            on_head,
            inside_body,
            has_length: true,
        }
    }
}

pub(super) fn screen_to_world(rect: Rect, pan: Vec2, zoom: f32, pos: Pos2) -> CoreVec2 {
    let center = rect.center() + pan;
    CoreVec2::new((pos.x - center.x) / zoom, (center.y - pos.y) / zoom)
}

// 视口左上模式与对象信息胶囊

fn draw_viewport_overlay_text(painter: &egui::Painter, rect: Rect, app: &SericApp) {
    let lang = app.config.language;
    let wm = app.work_mode();
    let (mode_text, mode_col, mode_svg) = match wm {
        WorkMode::Setup => (lang.text("物体", "Object"), theme::palette().accent_warm, SvgIcon::Setup),
        WorkMode::Animate if app.is_animate_deform_active() => (
            lang.text("动画 · 变形帧", "Animate · FFD"),
            Color32::from_rgb(76, 178, 255),
            SvgIcon::MeshVertex,
        ),
        WorkMode::Animate => (lang.text("动画", "Animate"), theme::palette().accent_primary, SvgIcon::Animate),
        WorkMode::MeshEdit => (lang.text("编辑", "Edit"), theme::MODE_MESH_EDIT, SvgIcon::MeshGrid),
        WorkMode::WeightPaint => (lang.text("权重", "Weight"), theme::MODE_WEIGHT_PAINT, SvgIcon::WeightPaint),
    };
    let anim_name = app
        .document.instance
        .current_animation
        .and_then(|i| app.document.skeleton.animations.get(i))
        .map(|a| a.name.as_str())
        .unwrap_or("-");
    let bone_name = app
        .document.skeleton
        .bones
        .get(app.selection.selected_bone)
        .map(|b| b.name.as_str())
        .unwrap_or(lang.text("无", "None"));
    let role_tag = if app.selection.selected_bones.len() > 1 {
        format!(" [{} {}]", lang.text("多选", "Multi"), app.selection.selected_bones.len())
    } else if app.is_ik_target_bone(app.selection.selected_bone) {
        format!(" [{}]", lang.text("IK目标", "IK Target"))
    } else if let Some((_, tgt)) = app.find_active_ik_for_bone(app.selection.selected_bone)
        && let Some(tb) = app.document.skeleton.bones.get(tgt)
    {
        format!(" [IK→{}]", tb.name)
    } else if app.has_physics_on_bone(app.selection.selected_bone) {
        format!(" [{}]", lang.text("物理", "Physics"))
    } else {
        String::new()
    };
    let auto_tag = if app.view.mode == EditorMode::Animate && app.document.auto_key {
        if app.document.auto_key_bake_ik {
            "   ● AUTO-KEY(IK+链)"
        } else {
            "   ● AUTO-KEY"
        }
    } else {
        ""
    };
    let slot_tag = if (wm == WorkMode::MeshEdit || app.is_animate_deform_active())
        && let Some(si) = app.selection.selected_slot
        && let Some(slot) = app.document.skeleton.slots.get(si)
    {
        let sub = app
            .image_subdiv_summary(si)
            .map(|s| format!(" · {}", s.label()))
            .unwrap_or_default();
        format!("   {}: {}{sub}", lang.text("图像", "Image"), slot.name)
    } else if app.selection.selected_slots.len() > 1 {
        format!("   {}: {}项", lang.text("图像", "Images"), app.selection.selected_slots.len())
    } else if let Some(&si) = app.selection.selected_slots.first()
        && let Some(slot) = app.document.skeleton.slots.get(si)
    {
        format!("   {}: {}", lang.text("图像", "Image"), slot.name)
    } else {
        String::new()
    };
    let compact = rect.width() < 780.0;
    let info = if compact {
        format!("{mode_text}  ·  {bone_name}  {:.0}%{auto_tag}", app.view.zoom * 100.0)
    } else {
        format!(
            "{mode_text}   {anim_name}   {}: {bone_name}{role_tag}{slot_tag}   {:.0}%{auto_tag}",
            lang.text("骨骼", "Bone"),
            app.view.zoom * 100.0
        )
    };
    let pal = theme::palette();
    let left_offset = if app.active_page().show_toolbar {
        (8.0 + 32.0 * pal.button_scale + 18.0).round()
    } else {
        12.0
    };
    let galley = painter.layout_no_wrap(info, egui::FontId::proportional(11.5), pal.text_primary);
    let max_pill_w = (rect.width() - left_offset - 340.0).max(140.0);
    let pill = Rect::from_min_size(
        Pos2::new(rect.left() + left_offset, rect.top() + 8.0),
        Vec2::new((galley.size().x + 28.0).min(max_pill_w), 24.0),
    );
    let pill_border = if wm == WorkMode::MeshEdit || wm == WorkMode::WeightPaint || app.is_animate_deform_active() {
        mode_col
    } else if app.view.mode == EditorMode::Animate && app.document.auto_key {
        theme::AUTO_KEY_RED
    } else {
        pal.border_subtle
    };
    let pill_bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(pal.bg_subpanel.r(), pal.bg_subpanel.g(), pal.bg_subpanel.b(), 238)
    } else {
        Color32::from_rgba_unmultiplied(pal.bg_header.r(), pal.bg_header.g(), pal.bg_header.b(), 228)
    };
    painter.rect_filled(pill, CornerRadius::same(5), pill_bg);
    painter.rect_stroke(
        pill,
        CornerRadius::same(5),
        Stroke::new(1.1_f32, pill_border),
        egui::StrokeKind::Inside,
    );
    svg_icons::paint_svg(
        painter,
        Rect::from_center_size(Pos2::new(pill.left() + 12.0, pill.center().y), Vec2::splat(13.0)),
        mode_svg,
        if app.view.mode == EditorMode::Animate && app.document.auto_key && wm == WorkMode::Animate {
            theme::AUTO_KEY_RED
        } else {
            mode_col
        },
    );
    painter.galley(
        Pos2::new(pill.left() + 23.0, pill.center().y - galley.size().y * 0.5),
        galley,
        pal.text_primary,
    );

    // 紧贴顶部 HUD 下方展示实时自动插帧反馈 / IK 重定向 / 未 K 帧脏修改提醒
    let sub_banner: Option<(String, Color32)> = if let Some((src_b, tgt_b, _)) = app.view.active_ik_redirect {
        let src_n = app.document.skeleton.bones.get(src_b).map(|b| b.name.as_str()).unwrap_or("-");
        let tgt_n = app.document.skeleton.bones.get(tgt_b).map(|b| b.name.as_str()).unwrap_or("-");
        Some((
            format!("IK 重定向：拖拽 {src_n} → 驱动目标骨 {tgt_n}"),
            Color32::from_rgb(76, 224, 198),
        ))
    } else if let Some((msg, _)) = &app.document.auto_key_feedback {
        Some((msg.clone(), theme::AUTO_KEY_RED))
    } else if app.view.mode == EditorMode::Animate && !app.document.dirty_bones.is_empty() {
        Some((
            format!("有 {} 根骨骼改动尚未写入关键帧（按 I 写入）", app.document.dirty_bones.len()),
            theme::palette().accent_warm,
        ))
    } else {
        None
    };

    if let Some((text, accent)) = sub_banner {
        let g = painter.layout_no_wrap(text, egui::FontId::proportional(11.0), Color32::WHITE);
        let sub_rect = Rect::from_min_size(
            Pos2::new(pill.left(), pill.bottom() + 4.0),
            Vec2::new(g.size().x + 18.0, 21.0),
        );
        painter.rect_filled(
            sub_rect,
            CornerRadius::same(4),
            theme::palette().bg_elevated,
        );
        painter.rect_stroke(
            sub_rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, accent),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            Pos2::new(sub_rect.left() + 9.0, sub_rect.center().y - g.size().y * 0.5),
            g,
            Color32::WHITE,
        );
    }
}

// 鼠标悬停到视口内骨骼时在骨骼头部附近展示轻量骨骼名称标签
fn draw_hovered_bone_tag(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hovered_bone: Option<usize>,
) {
    let Some(idx) = hovered_bone else {
        return;
    };
    let (Some(bone), Some(&world)) = (
        app.document.skeleton.bones.get(idx),
        app.document.instance.world_transforms.get(idx),
    ) else {
        return;
    };
    let head = world_to_screen(rect, app.view.pan, app.view.zoom, world.tx, world.ty);
    draw_tag_pill(painter, rect, head, &bone.name, Color32::from_rgb(104, 168, 240));
}

// 鼠标悬停到视口图像插槽时展示轻量图像名称标签
fn draw_hovered_slot_tag(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hovered_slot: Option<usize>,
    hover_pos: Option<Pos2>,
) {
    let (Some(idx), Some(cursor)) = (hovered_slot, hover_pos) else {
        return;
    };
    let Some(slot) = app.document.skeleton.slots.get(idx) else {
        return;
    };
    let label = format!("{} · {}", app.config.language.text("图像", "Img"), slot.name);
    draw_tag_pill(painter, rect, cursor, label, Color32::from_rgb(76, 224, 198));
}

// 视口右上角悬浮叠加层快切胶囊条（全 SVG 齐高按钮，视觉规整统一）
fn show_viewport_overlays_bar(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect) {
    let pal = theme::palette();
    let right_top = Pos2::new(viewport_rect.right() - 10.0, viewport_rect.top() + 8.0);
    let bar_bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(pal.bg_subpanel.r(), pal.bg_subpanel.g(), pal.bg_subpanel.b(), 238)
    } else {
        theme::palette().bg_elevated
    };
    let bar_resp = egui::Area::new(egui::Id::new("viewport_overlays_bar"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(right_top)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(bar_bg)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(5, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let lang = app.config.language;
                        let mut cfg_dirty = false;
                        let btn_sz = Vec2::new(26.0, 24.0);

                        // 选择目标过滤（纯 SVG 三态快切：混合选骨+图 / 仅选骨骼 / 仅选图像）
                        let modes = [
                            (
                                SelectMode::Both,
                                SvgIcon::Layers,
                                lang.text("选择过滤：骨骼 + 图像 (X 循环切换)", "Pick Both Bones & Images (X)"),
                                theme::palette().accent_primary,
                            ),
                            (
                                SelectMode::BonesOnly,
                                SvgIcon::Bone,
                                lang.text("选择过滤：仅选骨骼", "Pick Bones Only"),
                                theme::palette().accent_warm,
                            ),
                            (
                                SelectMode::ImagesOnly,
                                SvgIcon::ImageAdd,
                                lang.text("选择过滤：仅选图像插槽（自动切框选）", "Pick Images Only"),
                                Color32::from_rgb(46, 152, 138),
                            ),
                        ];
                        for (mode, icon, tip, active_fill) in modes {
                            let active = app.selection.select_mode == mode;
                            if svg_icons::svg_toggle_btn(
                                ui,
                                icon,
                                btn_sz,
                                14.0,
                                active,
                                active_fill,
                                theme::palette().text_muted,
                                tip,
                            )
                            .clicked()
                            {
                                app.selection.select_mode = mode;
                            }
                        }

                        // 存在隐藏的骨骼或图像时展示醒目的一键显影按钮
                        if app.has_any_hidden() {
                            let reveal_tip = app.config.keymap.tooltip(
                                lang.text("全部显影（恢复所有隐藏的骨骼与图像）", "Reveal All Hidden"),
                                ShortcutAction::UnhideAll,
                            );
                            if svg_icons::svg_chip_btn(
                                ui,
                                SvgIcon::Eye,
                                Color32::from_rgb(255, 232, 192),
                                &format!("{}", app.hidden_item_count()),
                                true,
                                Color32::from_rgb(132, 82, 30),
                                &reveal_tip,
                            )
                            .clicked()
                            {
                                app.unhide_all();
                            }
                        }

                        ui.separator();

                        let bones_on = app.active_page().show_bones;
                        let bones_tip = app.config.keymap.tooltip(
                            lang.text(
                                "显示 / 隐藏骨骼与操纵杆（右键可调骨骼粗细/透明度/暗边）",
                                "Toggle Bones & Gizmos (RMB for bone style & opacity)",
                            ),
                            ShortcutAction::ToggleBones,
                        );
                        let bones_resp = svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::Bone,
                            btn_sz,
                            14.5,
                            bones_on,
                            theme::palette().accent_primary,
                            theme::palette().text_muted,
                            &bones_tip,
                        );
                        if bones_resp.clicked() {
                            app.active_page_mut().show_bones = !bones_on;
                            cfg_dirty = true;
                        }
                        if bones_resp.secondary_clicked() {
                            toggle_fade_popover(app);
                        }

                        // Blender 风格骨骼虚化与图像虚化 (X-Ray) 快捷组
                        let bone_fade_resp = svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::BoneFade,
                            btn_sz,
                            14.5,
                            app.view.bone_fade,
                            Color32::from_rgb(76, 152, 224),
                            theme::palette().text_muted,
                            lang.text(
                                "骨骼虚化（左键开关半透明骨骼 / 右键调虚化透明度）",
                                "Bone X-Ray Fade (LMB toggle / RMB opacity settings)",
                            ),
                        );
                        if bone_fade_resp.clicked() {
                            app.view.bone_fade = !app.view.bone_fade;
                        }
                        if bone_fade_resp.secondary_clicked() {
                            toggle_fade_popover(app);
                        }

                        let img_fade_resp = svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::XRay,
                            btn_sz,
                            14.5,
                            app.view.image_fade,
                            Color32::from_rgb(56, 176, 162),
                            theme::palette().text_muted,
                            lang.text(
                                "图像虚化 / 透视 X-Ray (Alt+Z)（左键开关 / 右键调透明度）",
                                "Image X-Ray Fade (Alt+Z) (LMB toggle / RMB opacity settings)",
                            ),
                        );
                        if img_fade_resp.clicked() {
                            app.view.image_fade = !app.view.image_fade;
                            app.rebuild_render_data();
                        }
                        if img_fade_resp.secondary_clicked() {
                            toggle_fade_popover(app);
                        }

                        if svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::ChevronDown,
                            Vec2::new(18.0, 24.0),
                            10.0,
                            app.view.show_fade_popover,
                            Color32::from_rgb(56, 176, 162),
                            theme::palette().text_muted,
                            lang.text(
                                "调整骨骼粗细、关节大小、暗边与虚化不透明度",
                                "Configure Bone Appearance & X-Ray Opacity",
                            ),
                        )
                        .clicked()
                        {
                            toggle_fade_popover(app);
                        }

                        if app.work_mode() == WorkMode::Setup {
                            let comp_img = app.view.compensate_images;
                            let comp_img_tip = app.config.keymap.tooltip(
                                if comp_img {
                                    lang.text(
                                        "调骨不带图（已开启）：物体模式移动/旋转/缩放骨骼时，图像保持原地不动",
                                        "Image Compensation ON: bones move independently of images",
                                    )
                                } else {
                                    lang.text(
                                        "调骨不带图（已关闭）：当前移动/旋转骨骼会带动图像一起移动",
                                        "Image Compensation OFF: images move with bones",
                                    )
                                },
                                ShortcutAction::ToggleImageCompensation,
                            );
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::LockImage,
                                btn_sz,
                                14.5,
                                comp_img,
                                Color32::from_rgb(235, 164, 52),
                                theme::palette().text_muted,
                                &comp_img_tip,
                            )
                            .clicked()
                            {
                                app.view.compensate_images = !comp_img;
                                app.status_message = if app.view.compensate_images {
                                    lang.text(
                                        "已开启「调骨不带图」：物体模式调整骨骼时图像原地不动",
                                        "Image Compensation ON: bones move independently of images",
                                    )
                                    .to_string()
                                } else {
                                    lang.text(
                                        "已关闭「调骨不带图」：物体模式调整骨骼时图像随骨移动",
                                        "Image Compensation OFF: images move with bones",
                                    )
                                    .to_string()
                                };
                            }

                            let comp_bone = app.view.compensate_bones;
                            let comp_bone_tip = app.config.keymap.tooltip(
                                if comp_bone {
                                    lang.text(
                                        "骨骼补偿（已开启）：物体模式移动/旋转父骨时，子骨骼保持世界位置不动",
                                        "Bone Compensation ON: child bones stay fixed when moving parent",
                                    )
                                } else {
                                    lang.text(
                                        "骨骼补偿（已关闭）：点击开启后，移动/旋转父骨不会带跑子骨骼",
                                        "Bone Compensation OFF: click to keep child bones fixed",
                                    )
                                },
                                ShortcutAction::ToggleBoneCompensation,
                            );
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Link,
                                btn_sz,
                                14.5,
                                comp_bone,
                                Color32::from_rgb(76, 214, 210),
                                theme::palette().text_muted,
                                &comp_bone_tip,
                            )
                            .clicked()
                            {
                                app.view.compensate_bones = !comp_bone;
                                app.status_message = if app.view.compensate_bones {
                                    lang.text(
                                        "已开启「骨骼补偿」：移动/旋转父骨时子骨骼原地不动",
                                        "Bone Compensation ON: child bones stay fixed in world space",
                                    )
                                    .to_string()
                                } else {
                                    lang.text(
                                        "已关闭「骨骼补偿」：子骨骼随父骨联动",
                                        "Bone Compensation OFF: child bones follow parent",
                                    )
                                    .to_string()
                                };
                            }
                        }

                        ui.separator();

                        let grid_on = app.active_page().show_grid;
                        let grid_tip = app.config.keymap.tooltip(
                            lang.text("显示 / 隐藏背景网格", "Toggle Grid"),
                            ShortcutAction::ToggleGrid,
                        );
                        let grid_resp = svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::Grid,
                            btn_sz,
                            14.5,
                            grid_on,
                            theme::palette().accent_primary,
                            theme::palette().text_muted,
                            &grid_tip,
                        );
                        app.record_tutorial_target("btn_grid", grid_resp.rect);
                        if grid_resp.clicked() {
                            app.active_page_mut().show_grid = !grid_on;
                            cfg_dirty = true;
                        }

                        if app.is_mesh_viewport_active() {
                            let wire_on = app.mesh.show_mesh_wireframe;
                            let wire_tip = app.config.keymap.tooltip(
                                lang.text("显示 / 隐藏网格线框与顶点（查看纯净画面）", "Toggle Mesh Wireframe Overlay"),
                                ShortcutAction::ToggleMeshWireframe,
                            );
                            let wire_resp = svg_icons::svg_toggle_btn(
                                ui,
                                if wire_on { SvgIcon::Eye } else { SvgIcon::EyeOff },
                                btn_sz,
                                14.5,
                                wire_on,
                                Color32::from_rgb(36, 156, 138),
                                theme::palette().text_muted,
                                &wire_tip,
                            );
                            app.record_tutorial_target("btn_wireframe", wire_resp.rect);
                            if wire_resp.clicked() {
                                app.mesh.show_mesh_wireframe = !wire_on;
                            }
                        }

                        let onion_on = app.active_page().show_onion_skin;
                        let onion_tip = app.config.keymap.tooltip(
                            lang.text(
                                "左键开关洋葱皮残影 / 右键打开洋葱皮参数设置",
                                "LMB: Toggle Onion Skin / RMB: Onion Skin Settings",
                            ),
                            ShortcutAction::ToggleOnionSkin,
                        );
                        let onion_resp = svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::Onion,
                            btn_sz,
                            14.5,
                            onion_on,
                            theme::palette().accent_primary,
                            theme::palette().text_muted,
                            &onion_tip,
                        );
                        app.record_tutorial_target("btn_onion_skin", onion_resp.rect);
                        if onion_resp.clicked() {
                            app.active_page_mut().show_onion_skin = !onion_on;
                            cfg_dirty = true;
                        }
                        if onion_resp.secondary_clicked() {
                            toggle_onion_popover(app);
                        }
                        if svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::ChevronDown,
                            Vec2::new(18.0, 24.0),
                            10.0,
                            app.view.show_onion_popover,
                            theme::palette().accent_primary,
                            theme::palette().text_muted,
                            lang.text(
                                "调整洋葱皮显示层级、透明度、前后层数与配色",
                                "Configure Onion Skin Layer, Opacity, Frames & Colors",
                            ),
                        )
                        .clicked()
                        {
                            toggle_onion_popover(app);
                        }

                        let has_any_physics = app
                            .document.skeleton
                            .constraints
                            .iter()
                            .any(|c| matches!(c, seric_core::Constraint::Physics(_)));
                        if has_any_physics {
                            let phy_on = app.document.instance.physics_enabled && app.physics.live_physics_preview;
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Physics,
                                btn_sz,
                                14.5,
                                phy_on,
                                Color32::from_rgb(56, 120, 196),
                                theme::palette().text_muted,
                                lang.text("开关实时物理预览（暂停时拖动骨骼也会实时飘动）", "Toggle Live Physics Preview"),
                            )
                            .clicked()
                            {
                                let next = !phy_on;
                                app.document.instance.physics_enabled = next;
                                app.physics.live_physics_preview = next;
                                app.refresh_pose();
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Reset,
                                btn_sz,
                                13.5,
                                false,
                                theme::palette().accent_primary,
                                theme::palette().text_primary,
                                lang.text("重置物理速度与滞后状态", "Reset Physics State"),
                            )
                            .clicked()
                            {
                                app.document.instance.reset_physics();
                                app.refresh_pose();
                            }
                        }

                        let fit_tip = app.config.keymap.tooltip(
                            lang.text("居中适配画布视角", "Fit Camera to Skeleton"),
                            ShortcutAction::ResetCamera,
                        );
                        if svg_icons::svg_toggle_btn(
                            ui,
                            SvgIcon::FitView,
                            btn_sz,
                            14.0,
                            false,
                            theme::palette().accent_primary,
                            theme::palette().text_primary,
                            &fit_tip,
                        )
                        .clicked()
                        {
                            app.fit_camera_to_skeleton();
                        }

                        if cfg_dirty {
                            app.save_config();
                        }
                    });
                });
        });
    app.record_tutorial_target("viewport_overlays", bar_resp.response.rect);
}

// 视口右上角悬浮洋葱皮实时参数设置弹窗（直接修改显示层级、透明度、前后层数、帧间隔与配色）
fn show_onion_skin_popover(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect) {
    let lang = app.config.language;
    let pos = Pos2::new(viewport_rect.right() - 10.0, viewport_rect.top() + 42.0);
    let mut cfg_dirty = false;
    let mut close = false;

    egui::Area::new(egui::Id::new("viewport_onion_popover"))
        .order(egui::Order::Foreground)
        .constrain_to(viewport_rect)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::palette().bg_elevated)
                .stroke(Stroke::new(1.0_f32, theme::palette().accent_primary))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(254.0);
                    ui.horizontal(|ui| {
                        svg_icons::svg_inline(ui, SvgIcon::Onion, 14.0, theme::palette().accent_primary);
                        ui.strong(egui::RichText::new(lang.text("洋葱皮设置", "Onion Skin Settings")).size(12.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if svg_icons::svg_icon_btn(ui, SvgIcon::Close, 12.0, theme::palette().text_muted, lang.text("关闭", "Close")).clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.separator();

                    let mut enabled = app.active_page().show_onion_skin;
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut enabled, lang.text("启用洋葱皮残影", "Enable Onion Skin")).changed() {
                            app.active_page_mut().show_onion_skin = enabled;
                            cfg_dirty = true;
                        }
                        if app.view.mode != EditorMode::Animate
                            && ui.small_button(lang.text("切动画态", "Switch to Animate")).clicked()
                        {
                            app.switch_editor_mode(EditorMode::Animate);
                        }
                    });

                    ui.add_space(4.0);
                    cfg_dirty |= crate::ui::shared_widgets::onion_skin_settings_ui(ui, &mut app.config);
                });
        });

    if close {
        app.view.show_onion_popover = false;
    }
    if cfg_dirty {
        app.save_config();
    }
}

// 视口右上角悬浮骨骼外观与虚化 (X-Ray) 参数弹窗：支持粗细、关节、透明度、暗边与透视调节
fn show_fade_popover(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect) {
    let lang = app.config.language;
    let pos = Pos2::new(viewport_rect.right() - 10.0, viewport_rect.top() + 42.0);
    let mut close = false;
    let mut image_render_dirty = false;
    let mut cfg_dirty = false;

    egui::Area::new(egui::Id::new("viewport_fade_popover"))
        .order(egui::Order::Foreground)
        .constrain_to(viewport_rect)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::palette().bg_elevated)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 176, 162)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(268.0);
                    ui.horizontal(|ui| {
                        svg_icons::svg_inline(ui, SvgIcon::Bone, 14.0, Color32::from_rgb(76, 212, 192));
                        ui.strong(egui::RichText::new(lang.text("骨骼外观与视口虚化", "Bone Display & X-Ray")).size(12.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if svg_icons::svg_icon_btn(ui, SvgIcon::Close, 12.0, theme::palette().text_muted, lang.text("关闭", "Close")).clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.separator();

                    // 骨骼外观参数（实时生效并自动持久化）
                    cfg_dirty |= crate::ui::bone_style_ui::bone_style_controls(ui, &mut app.config);

                    ui.separator();
                    // 骨骼虚化
                    ui.checkbox(&mut app.view.bone_fade, lang.text("骨骼虚化（半透明骨骼）", "Fade Bones"));
                    let mut bone_pct = (app.view.bone_opacity * 100.0).round();
                    if ui
                        .add(
                            egui::Slider::new(&mut bone_pct, 8.0..=100.0)
                                .suffix("%")
                                .text(lang.text("虚化不透明度", "Fade Alpha")),
                        )
                        .changed()
                    {
                        app.view.bone_opacity = (bone_pct / 100.0).clamp(0.08, 1.0);
                        app.view.bone_fade = true;
                    }

                    ui.add_space(4.0);
                    // 图像虚化（透视观察下方骨骼与网格，非破坏性不改导出数据）
                    if ui
                        .checkbox(&mut app.view.image_fade, lang.text("图像虚化 / 透视 (Alt+Z)", "Fade Images (Alt+Z)"))
                        .changed()
                    {
                        image_render_dirty = true;
                    }
                    let mut img_pct = (app.view.image_opacity * 100.0).round();
                    if ui
                        .add(
                            egui::Slider::new(&mut img_pct, 5.0..=100.0)
                                .suffix("%")
                                .text(lang.text("图像不透明度", "Image Alpha")),
                        )
                        .changed()
                    {
                        app.view.image_opacity = (img_pct / 100.0).clamp(0.05, 1.0);
                        app.view.image_fade = true;
                        image_render_dirty = true;
                    }

                    ui.separator();
                    // 编辑/权重模式自动虚化非活动图像与骨骼
                    if ui
                        .checkbox(
                            &mut app.view.fade_inactive,
                            lang.text("编辑/权重模式自动虚化非活动项", "Auto-Fade Inactive in Edit/Weight"),
                        )
                        .changed()
                    {
                        image_render_dirty = true;
                    }
                    let mut inactive_pct = (app.view.inactive_opacity * 100.0).round();
                    if ui
                        .add(
                            egui::Slider::new(&mut inactive_pct, 5.0..=80.0)
                                .suffix("%")
                                .text(lang.text("非活动不透明度", "Inactive Alpha")),
                        )
                        .changed()
                    {
                        app.view.inactive_opacity = (inactive_pct / 100.0).clamp(0.05, 0.80);
                        app.view.fade_inactive = true;
                        image_render_dirty = true;
                    }

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(lang.text("仅影响编辑器显示，不改动导出数据", "Display only; does not affect export"))
                                .size(10.0)
                                .color(theme::palette().text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(lang.text("重置", "Reset")).clicked() {
                                app.config.reset_bone_style();
                                app.view.bone_fade = false;
                                app.view.bone_opacity = 0.28;
                                app.view.image_fade = false;
                                app.view.image_opacity = 0.35;
                                app.view.fade_inactive = true;
                                app.view.inactive_opacity = 0.24;
                                cfg_dirty = true;
                                image_render_dirty = true;
                            }
                        });
                    });
                });
        });

    if close {
        app.view.show_fade_popover = false;
    }
    if cfg_dirty {
        app.save_config();
    }
    if image_render_dirty {
        app.rebuild_render_data();
    }
}

// 视口左侧悬浮 T-Panel 工具条（按四大隔离模式完全切换专属 SVG 工具集，杜绝跨模式混淆）
fn show_floating_toolbar(app: &mut SericApp, ui: &mut egui::Ui, viewport_rect: Rect) {
    let wm = app.work_mode();
    let border_col = match wm {
        WorkMode::Setup => theme::palette().accent_warm,
        WorkMode::Animate => theme::palette().accent_primary,
        WorkMode::MeshEdit => Color32::from_rgb(36, 156, 138),
        WorkMode::WeightPaint => Color32::from_rgb(196, 78, 132),
    };
    let pal = theme::palette();
    let tb_bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(pal.bg_subpanel.r(), pal.bg_subpanel.g(), pal.bg_subpanel.b(), 238)
    } else {
        Color32::from_rgba_unmultiplied(pal.bg_header.r(), pal.bg_header.g(), pal.bg_header.b(), 232)
    };
    let bar_pos = Pos2::new(viewport_rect.left() + 8.0, viewport_rect.top() + 8.0);
    let tb_resp = egui::Area::new(egui::Id::new("seric_viewport_toolbar"))
        .fixed_pos(bar_pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(tb_bg)
                .stroke(Stroke::new(1.1_f32, border_col))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    let lang = app.config.language;
                    ui.vertical(|ui| match wm {
                        WorkMode::Animate if app.is_animate_deform_active() => {
                            let cyan = Color32::from_rgb(76, 178, 255);
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Bone,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                false,
                                theme::palette().accent_primary,
                                theme::palette().text_primary,
                                lang.text("切回骨骼姿态模式 (Esc)", "Switch to Bone Pose (Esc)"),
                            )
                            .clicked()
                            {
                                app.exit_animate_deform_mode();
                            }
                            let _ = svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshVertex,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                true,
                                cyan,
                                Color32::WHITE,
                                lang.text("变形帧动画模式 (FFD)", "Deform Keyframe Mode (FFD)"),
                            );
                            ui.separator();
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshVertex,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.mesh.mesh_tool == MeshEditTool::MoveVertex,
                                Color32::from_rgb(36, 156, 138),
                                theme::palette().text_primary,
                                lang.text(
                                    "V 顶点变形：点选/框选/拖拽顶点，支持 O 软选衰减与 G/R/S 拉伸",
                                    "V Move / Soft-Select / Stretch Vertices (G/R/S, O)",
                                ),
                            )
                            .clicked()
                            {
                                app.mesh.mesh_tool = MeshEditTool::MoveVertex;
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Layout,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.mesh.mesh_tool == MeshEditTool::LatticeDeform,
                                Color32::from_rgb(56, 122, 206),
                                Color32::from_rgb(138, 198, 255),
                                lang.text(
                                    "L 晶格控制点变形：2×2/3×3/4×4 操作点拉伸弯曲网格，动画模式下直接录 FFD 关键帧",
                                    "L Lattice Warp Cage: Stretch & bend mesh with control points (records FFD in Animate)",
                                ),
                            )
                            .clicked()
                            {
                                app.activate_lattice_tool();
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Crosshair,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.mesh.mesh_tool == MeshEditTool::ControlPoints,
                                Color32::from_rgb(218, 86, 138),
                                Color32::from_rgb(248, 136, 178),
                                lang.text(
                                    "C 自由控制点（操控钉）：任意位置插点锚定、拖拽或 G/R/S 弯曲拉伸并录制 FFD 动画",
                                    "C Control Pins (Puppet Warp): Place anchor/deform pins & animate FFD",
                                ),
                            )
                            .clicked()
                            {
                                app.mesh.mesh_tool = MeshEditTool::ControlPoints;
                            }
                            ui.separator();
                            if let Some(si) = app.selection.selected_slot {
                                if svg_icons::svg_toggle_btn(
                                    ui,
                                    SvgIcon::KeyAdd,
                                    Vec2::new(32.0, 30.0),
                                    16.5,
                                    false,
                                    theme::palette().accent_warm,
                                    theme::palette().accent_warm,
                                    lang.text(
                                        "在当前播放时间写入网格 FFD 关键帧（可用于打零变形起止锚帧）",
                                        "Insert FFD deform keyframe at current time",
                                    ),
                                )
                                .clicked()
                                {
                                    app.key_current_mesh_deform(si);
                                }
                                if svg_icons::svg_toggle_btn(
                                    ui,
                                    SvgIcon::Reset,
                                    Vec2::new(32.0, 30.0),
                                    16.5,
                                    false,
                                    theme::palette().accent_primary,
                                    theme::palette().text_muted,
                                    lang.text(
                                        "将当前时间点的 FFD 网格偏移清零复位",
                                        "Reset FFD deform offsets to zero at current time",
                                    ),
                                )
                                .clicked()
                                {
                                    app.reset_mesh_deform_at_now(si);
                                }
                            }
                        }
                        WorkMode::Setup | WorkMode::Animate => {
                            if wm == WorkMode::Animate {
                                let _ = svg_icons::svg_toggle_btn(
                                    ui,
                                    SvgIcon::Bone,
                                    Vec2::new(32.0, 30.0),
                                    17.0,
                                    true,
                                    theme::palette().accent_primary,
                                    Color32::WHITE,
                                    lang.text("骨骼姿态模式", "Bone Pose Mode"),
                                );
                                let ffd_resp = svg_icons::svg_toggle_btn(
                                    ui,
                                    SvgIcon::MeshVertex,
                                    Vec2::new(32.0, 30.0),
                                    17.0,
                                    false,
                                    Color32::from_rgb(76, 178, 255),
                                    Color32::from_rgb(108, 212, 255),
                                    lang.text(
                                        "切换至变形帧动画模式（顶点/晶格/控制点 FFD 独立记录关键帧）",
                                        "Switch to Deform Keyframe Mode (FFD)",
                                    ),
                                );
                                app.record_tutorial_target("btn_tpanel_ffd", ffd_resp.rect);
                                if ffd_resp.clicked() {
                                    app.enter_animate_deform(app.mesh.mesh_tool);
                                }
                                ui.separator();
                            }
                            let tools = [
                                (TransformTool::Select, "tool_select", SvgIcon::Select, lang.text("选择 / 框选骨骼或图像", "Select / Box Select"), ShortcutAction::ToolSelect),
                                (TransformTool::Move, "tool_move", SvgIcon::MoveTool, lang.text("移动骨骼（底部自动弹出精确坐标输入）", "Move Bone (Precision HUD)"), ShortcutAction::ToolMove),
                                (TransformTool::Rotate, "tool_rotate", SvgIcon::RotateTool, lang.text("旋转骨骼（底部自动弹出精确角度输入）", "Rotate Bone (Precision HUD)"), ShortcutAction::ToolRotate),
                                (TransformTool::Scale, "tool_scale", SvgIcon::ScaleTool, lang.text("缩放骨骼（底部自动弹出等比缩放输入）", "Scale Bone (Precision HUD)"), ShortcutAction::ToolScale),
                            ];
                            for (tool, target_id, icon, title, action) in tools {
                                let active = app.view.tool == tool;
                                let tip = app.config.keymap.tooltip(title, action);
                                let resp = svg_icons::svg_toggle_btn(
                                    ui,
                                    icon,
                                    Vec2::new(32.0, 30.0),
                                    17.0,
                                    active,
                                    border_col,
                                    theme::palette().text_primary,
                                    &tip,
                                );
                                app.record_tutorial_target(target_id, resp.rect);
                                if resp.clicked() {
                                    app.view.tool = tool;
                                }
                            }
                            let shear_resp = svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Curve,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.view.tool == TransformTool::Shear,
                                border_col,
                                theme::palette().text_primary,
                                lang.text("斜切工具 (Shear)：拖拽直接调整骨骼 X/Y 斜切角", "Shear Tool: drag in viewport to skew bone X/Y shear"),
                            );
                            if shear_resp.clicked() {
                                app.view.tool = TransformTool::Shear;
                            }
                            let pose_resp = svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Ik,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.view.tool == TransformTool::Pose,
                                border_col,
                                theme::palette().text_primary,
                                lang.text("临时姿势链工具 (Pose)：免建 IK 直接拖拽弯曲整条骨骼链", "Pose Chain Tool: bend ancestor bone chain directly without creating permanent IK"),
                            );
                            if pose_resp.clicked() {
                                app.view.tool = TransformTool::Pose;
                            }
                        }
                        WorkMode::MeshEdit => {
                            let teal = Color32::from_rgb(36, 156, 138);
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshVertex,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.mesh.mesh_tool == MeshEditTool::MoveVertex,
                                teal,
                                theme::palette().text_primary,
                                lang.text(
                                    "V 调整顶点：点选/框选/拖拽顶点修剪或扩补轮廓（自动同步 UV，不变形原图）",
                                    "V Edit Vertices: Adjust mesh contour with synced UVs (no image distortion)",
                                ),
                            )
                            .clicked()
                            {
                                app.mesh.mesh_tool = MeshEditTool::MoveVertex;
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Curve,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.mesh.mesh_tool == MeshEditTool::PenTrace,
                                Color32::from_rgb(56, 186, 224),
                                Color32::from_rgb(106, 224, 248),
                                lang.text(
                                    "P 钢笔描边构网：逐点勾勒轮廓，闭合自动生成三角网格（Shift+点击加内点）",
                                    "P Pen Trace Mesh: Click silhouette points, close to auto-triangulate",
                                ),
                            )
                            .clicked()
                            {
                                app.mesh.mesh_tool = MeshEditTool::PenTrace;
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshKnife,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.mesh.mesh_tool == MeshEditTool::Subdivide,
                                theme::palette().accent_warm,
                                theme::palette().text_primary,
                                lang.text(
                                    "K 钢笔细分切刀：单击拆边/插面点，左键拖线直切多边，Shift+点选多段折线切分",
                                    "K Pen Knife Subdivide: Click edge/face, drag cut line, or Shift+click polyline",
                                ),
                            )
                            .clicked()
                            {
                                app.mesh.mesh_tool = MeshEditTool::Subdivide;
                            }
                            ui.separator();
                            let auto_mesh_tip = app.config.keymap.tooltip(
                                lang.text(
                                    "打开自动网格设置面板（快捷键直接按上次参数生成）",
                                    "Open Auto Mesh Settings (Shortcut applies last settings directly)",
                                ),
                                ShortcutAction::AutoFitMesh,
                            );
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshAutoFit,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                app.view.auto_mesh.is_some(),
                                teal,
                                Color32::from_rgb(108, 232, 186),
                                &auto_mesh_tip,
                            )
                            .clicked()
                            {
                                app.open_auto_mesh_dialog();
                            }
                            let sub_tip = app.config.keymap.tooltip(
                                lang.text("整体 1 分 4 均匀细分", "Uniform 1->4 Subdivide"),
                                ShortcutAction::SubdivideMesh,
                            );
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshGrid,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                false,
                                theme::palette().accent_warm,
                                theme::palette().accent_warm,
                                &sub_tip,
                            )
                            .clicked()
                            {
                                app.subdivide_selected_mesh();
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshUnsubdiv,
                                Vec2::new(32.0, 30.0),
                                17.0,
                                false,
                                theme::palette().accent_primary,
                                Color32::from_rgb(138, 196, 255),
                                lang.text("反细分 / 降面简化（保护外轮廓与权重）", "Unsubdivide / Simplify Mesh"),
                            )
                            .clicked()
                            {
                                app.unsubdivide_selected_mesh();
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Trash,
                                Vec2::new(32.0, 30.0),
                                16.0,
                                false,
                                theme::AUTO_KEY_RED,
                                theme::AUTO_KEY_RED,
                                lang.text("删除选中顶点 (Delete)", "Delete Selected Vertex (Delete)"),
                            )
                            .clicked()
                            {
                                app.remove_selected_mesh_vertex();
                            }
                        }
                        WorkMode::WeightPaint => {
                            let teal = Color32::from_rgb(36, 156, 138);
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Select,
                                Vec2::new(32.0, 28.0),
                                16.0,
                                app.mesh.weight_tool == WeightPaintTool::Select,
                                Color32::from_rgb(235, 188, 56),
                                theme::palette().text_primary,
                                lang.text(
                                    "V 选点：点选 / 框选顶点调精确权重（点骨骼切骨）",
                                    "V Select / Box-Select Vertex Weights (Click bone to switch)",
                                ),
                            )
                            .clicked()
                            {
                                app.mesh.weight_tool = WeightPaintTool::Select;
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::WeightBind,
                                Vec2::new(32.0, 28.0),
                                16.5,
                                app.mesh.weight_tool == WeightPaintTool::HardBind,
                                Color32::from_rgb(245, 136, 46),
                                Color32::from_rgb(255, 182, 86),
                                lang.text(
                                    "D 点绑硬权重：点/扫顶点直接绑定 100% 硬权重，拖框批量硬绑，Shift 解绑，点骨骼切骨",
                                    "D Hard Bind Vertex: Click/sweep/box vertices for instant 100% weight (Shift unbinds)",
                                ),
                            )
                            .clicked()
                            {
                                app.mesh.weight_tool = WeightPaintTool::HardBind;
                            }
                            ui.separator();
                            let brushes = [
                                (WeightPaintTool::Add, SvgIcon::BrushAdd, Color32::from_rgb(235, 114, 56), lang.text("1 涂增笔刷 (Add)", "1 Add Brush")),
                                (WeightPaintTool::Subtract, SvgIcon::BrushSub, Color32::from_rgb(66, 144, 232), lang.text("2 擦减笔刷 (Sub)", "2 Subtract Brush")),
                                (WeightPaintTool::Erase, SvgIcon::BrushErase, Color32::from_rgb(225, 76, 94), lang.text("E 橡皮擦：擦除清零当前骨权重", "E Eraser")),
                                (WeightPaintTool::Decay, SvgIcon::BrushDecay, Color32::from_rgb(76, 168, 236), lang.text("7 衰减工具：柔化淡出权重边缘", "7 Decay Falloff")),
                                (WeightPaintTool::Replace, SvgIcon::BrushSet, Color32::from_rgb(206, 168, 42), lang.text("3 定值笔刷 (Set)", "3 Replace Brush")),
                                (WeightPaintTool::Smooth, SvgIcon::BrushSmooth, Color32::from_rgb(42, 162, 142), lang.text("4 平滑笔刷 (Smooth)", "4 Smooth Brush")),
                                (WeightPaintTool::Sharpen, SvgIcon::BrushSharpen, Color32::from_rgb(156, 86, 224), lang.text("5 锐化笔刷 (Sharpen)", "5 Sharpen Brush")),
                                (WeightPaintTool::Gradient, SvgIcon::BrushGradient, border_col, lang.text("6 线性渐变刷 (Gradient)", "6 Gradient Brush")),
                            ];
                            for (bt, icon, bg, tip) in brushes {
                                if svg_icons::svg_toggle_btn(
                                    ui,
                                    icon,
                                    Vec2::new(32.0, 28.0),
                                    16.5,
                                    app.mesh.weight_tool == bt,
                                    bg,
                                    theme::palette().text_primary,
                                    tip,
                                )
                                .clicked()
                                {
                                    app.mesh.weight_tool = bt;
                                }
                            }
                            ui.separator();
                            // 蒙皮内直接调整线框细分与反细分
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshKnife,
                                Vec2::new(32.0, 28.0),
                                16.0,
                                app.mesh.weight_tool == WeightPaintTool::Knife,
                                teal,
                                Color32::from_rgb(92, 236, 206),
                                lang.text("K 细分切刀：点击边拆边 / 点击面 1 分 3 插点（自动插值权重）", "K Knife Subdivide (Preserves Weights)"),
                            )
                            .clicked()
                            {
                                app.mesh.weight_tool = WeightPaintTool::Knife;
                            }
                            let sub_tip = app.config.keymap.tooltip(
                                lang.text("整体 1 分 4 细分线框（保留权重）", "Uniform 1->4 Subdivide (Preserves Weights)"),
                                ShortcutAction::SubdivideMesh,
                            );
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshGrid,
                                Vec2::new(32.0, 28.0),
                                16.0,
                                false,
                                theme::palette().accent_warm,
                                theme::palette().accent_warm,
                                &sub_tip,
                            )
                            .clicked()
                            {
                                app.subdivide_selected_mesh();
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshUnsubdiv,
                                Vec2::new(32.0, 28.0),
                                16.0,
                                false,
                                theme::palette().accent_primary,
                                Color32::from_rgb(138, 196, 255),
                                lang.text("反细分线框 / 拓扑安全降面（保留外轮廓与权重）", "Unsubdivide / Simplify Wireframe"),
                            )
                            .clicked()
                            {
                                app.unsubdivide_selected_mesh();
                            }
                            let auto_mesh_tip = app.config.keymap.tooltip(
                                lang.text(
                                    "打开自动网格设置面板（快捷键直接按上次参数生成）",
                                    "Open Auto Mesh Settings (Shortcut applies last settings directly)",
                                ),
                                ShortcutAction::AutoFitMesh,
                            );
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::MeshAutoFit,
                                Vec2::new(32.0, 28.0),
                                16.0,
                                app.view.auto_mesh.is_some(),
                                teal,
                                Color32::from_rgb(108, 232, 186),
                                &auto_mesh_tip,
                            )
                            .clicked()
                            {
                                app.open_auto_mesh_dialog();
                            }
                            ui.separator();
                            let multi_bones = app.selection.selected_bones.len();
                            let auto_bind_tip = if multi_bones >= 2 {
                                format!(
                                    "{} ({multi_bones}{})",
                                    lang.text("按已选多骨自动绑定整网权重", "Auto-Bind Mesh to Selected Bones"),
                                    lang.text("根骨骼 · Ctrl+Shift+点骨可增减", " bones · Ctrl+Shift+click to toggle")
                                )
                            } else {
                                lang.text(
                                    "自动绑定整网蒙皮权重（Ctrl+Shift+点骨多选可限定仅在已选骨骼间分配）",
                                    "Auto-Bind Weights (Ctrl+Shift+click bones to limit to selected group)",
                                )
                                .to_string()
                            };
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::Sync,
                                Vec2::new(32.0, 28.0),
                                15.5,
                                multi_bones >= 2,
                                theme::palette().accent_primary,
                                theme::palette().accent_primary,
                                &auto_bind_tip,
                            )
                            .clicked()
                            {
                                app.auto_bind_selected_mesh_weights();
                            }
                            if svg_icons::svg_toggle_btn(
                                ui,
                                SvgIcon::BrushSmooth,
                                Vec2::new(32.0, 28.0),
                                15.5,
                                false,
                                Color32::from_rgb(42, 162, 142),
                                Color32::from_rgb(104, 224, 198),
                                lang.text("全体平滑：对整张网格所有顶点执行拉普拉斯平滑", "Smooth All Weights"),
                            )
                            .clicked()
                            {
                                app.smooth_selected_mesh_weights();
                            }
                        }
                    });
                });
        });
    app.record_tutorial_target("viewport_t_panel", tb_resp.response.rect);
}

fn toggle_fade_popover(app: &mut SericApp) {
    app.view.show_fade_popover = !app.view.show_fade_popover;
    if app.view.show_fade_popover {
        app.view.show_onion_popover = false;
    }
}

fn toggle_onion_popover(app: &mut SericApp) {
    app.view.show_onion_popover = !app.view.show_onion_popover;
    if app.view.show_onion_popover {
        app.view.show_fade_popover = false;
    }
}

// 播放期间触发时间轴事件时在视口右上叠加栏下方短暂高亮提示
fn draw_event_toast(painter: &egui::Painter, rect: Rect, app: &SericApp) {
    let Some((name, _)) = &app.document.event_toast else {
        return;
    };
    let box_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 160.0, rect.top() + 44.0),
        Vec2::new(148.0, 24.0),
    );
    painter.rect_filled(box_rect, CornerRadius::same(4), theme::palette().bg_elevated);
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, theme::palette().accent_primary),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(box_rect.left() + 6.0, box_rect.top() + 4.0),
        Vec2::splat(16.0),
    );
    icons::paint_icon(painter, icon_rect, Icon::EventFlag, theme::palette().accent_warm);
    painter.text(
        Pos2::new(box_rect.left() + 26.0, box_rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("Event: {name}"),
        egui::FontId::proportional(11.5),
        Color32::WHITE,
    );
}

// 切换四大隔离工作模式时在视口边界与顶部居中呈现柔和流光脉冲与模式名横幅
fn draw_mode_transition_pulse(painter: &egui::Painter, rect: Rect, app: &SericApp) {
    let lang = app.config.language;
    let p = app.view.mode_switch_pulse.clamp(0.0, 1.0);
    let ease = p * p;
    let (icon, title, col) = match app.work_mode() {
        WorkMode::Setup => (
            SvgIcon::Setup,
            lang.text("物体模式 · Object Mode", "Object Mode"),
            theme::palette().accent_warm,
        ),
        WorkMode::Animate => (
            SvgIcon::Animate,
            lang.text("动画模式 · Animate Mode", "Animate Mode"),
            theme::palette().accent_primary,
        ),
        WorkMode::MeshEdit => (
            SvgIcon::MeshGrid,
            lang.text("编辑模式 · Edit Mode", "Edit Mode"),
            theme::MODE_MESH_EDIT,
        ),
        WorkMode::WeightPaint => (
            SvgIcon::WeightPaint,
            lang.text("权重模式 · Weight Mode", "Weight Mode"),
            theme::MODE_WEIGHT_PAINT,
        ),
    };

    // 视口四边丝滑光晕脉冲
    let border_alpha = (185.0 * ease) as u8;
    painter.rect_stroke(
        rect.shrink(1.5),
        0.0,
        Stroke::new(
            2.0_f32 + 3.5_f32 * ease,
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), border_alpha),
        ),
        egui::StrokeKind::Inside,
    );

    // 顶部居中半透明艺术模式提示胶囊（淡入滑出）
    let galley = painter.layout_no_wrap(
        title.to_string(),
        egui::FontId::proportional(12.5),
        Color32::from_rgba_unmultiplied(248, 250, 255, (255.0 * ease) as u8),
    );
    let pill_w = galley.size().x + 36.0;
    let y_off = 44.0 - 8.0 * (1.0 - ease);
    let pill = Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + y_off), Vec2::new(pill_w, 26.0));
    painter.rect_filled(
        pill,
        CornerRadius::same(13),
        Color32::from_rgba_unmultiplied(18, 21, 28, (226.0 * ease) as u8),
    );
    painter.rect_stroke(
        pill,
        CornerRadius::same(13),
        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (220.0 * ease) as u8)),
        egui::StrokeKind::Inside,
    );
    svg_icons::paint_svg(
        painter,
        Rect::from_center_size(Pos2::new(pill.left() + 15.0, pill.center().y), Vec2::splat(13.5)),
        icon,
        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (255.0 * ease) as u8),
    );
    painter.galley(
        Pos2::new(pill.left() + 26.0, pill.center().y - galley.size().y * 0.5),
        galley,
        Color32::WHITE,
    );
}
