// 视口网格自由控制点（操控钉）交互与叠加绘制：点击插点、拖拽拉伸弯曲、多点锚定与框选

use super::draw_util::{BOX_SELECT_MIN_PX, draw_select_box, draw_tag_pill};
use super::{screen_to_world, world_to_screen};
use crate::app::{EditorMode, SericApp};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use seric_core::{Attachment, Vec2 as CoreVec2};

// 处理自由控制点工具交互：点中手柄拖拽拉伸、点击网格空白插新控制点、空白拖框多选
pub(super) fn handle_control_pins(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    slot_idx: usize,
) {
    let shift = ui.input(|i| i.modifiers.shift);
    let pin_indices = app.slot_control_pin_indices(slot_idx);

    // 1. 点击或开始拖拽：命中已有控制点则选/拖；未命中时单击直接插点，拖拽启动框选
    if (response.clicked_by(egui::PointerButton::Primary)
        || response.drag_started_by(egui::PointerButton::Primary))
        && let Some(pos) = response.interact_pointer_pos()
    {
        if let Some(hit_pi) = pick_control_pin(app, rect, &pin_indices, pos, 15.0) {
            app.mesh.pin_box_start = None;
            if shift {
                if let Some(p) = app.mesh.selected_control_pins.iter().position(|&x| x == hit_pi) {
                    app.mesh.selected_control_pins.remove(p);
                } else {
                    app.mesh.selected_control_pins.push(hit_pi);
                }
            } else if !app.mesh.selected_control_pins.contains(&hit_pi) {
                app.mesh.selected_control_pins = vec![hit_pi];
            }

            if response.drag_started_by(egui::PointerButton::Primary) {
                let movable: Vec<usize> = app
                    .mesh
                    .selected_control_pins
                    .iter()
                    .copied()
                    .filter(|&pi| {
                        app.document
                            .skeleton
                            .control_pins
                            .get(pi)
                            .is_some_and(|p| p.slot_index == slot_idx && !p.locked)
                    })
                    .collect();
                if movable.is_empty() {
                    app.status_message = "所选控制点已锁定为固定锚点（点击下方「解锁」后可拖动）".to_string();
                    return;
                }
                if app.view.mode == EditorMode::Animate {
                    app.ensure_active_animation_for_deform();
                }
                if let (Some(mesh_w), Some((base_local, base_deform)), Some(base_world)) = (
                    app.mesh_world_vertices(slot_idx),
                    app.capture_mesh_deform_baseline(slot_idx),
                    pin_indices
                        .iter()
                        .map(|&pi| app.control_pin_world_pos(pi))
                        .collect::<Option<Vec<CoreVec2>>>(),
                ) {
                    let base_rest: Vec<CoreVec2> = pin_indices
                        .iter()
                        .map(|&pi| app.document.skeleton.control_pins[pi].rest_pos)
                        .collect();
                    app.document.history.begin_drag(&app.document.skeleton);
                    app.mesh.pin_drag_all_indices = pin_indices.clone();
                    app.mesh.pin_drag_base_world = base_world;
                    app.mesh.pin_drag_base_rest = base_rest;
                    app.mesh.pin_drag_mesh_world = mesh_w.into();
                    app.mesh.pin_drag_base_local = base_local.into();
                    app.mesh.pin_drag_base_deform = base_deform.into();
                    app.mesh.pin_drag_start_world =
                        Some(screen_to_world(rect, app.view.pan, app.view.zoom, pos));
                    app.view.viewport_drag_dirty = false;
                }
            }
        } else if response.drag_started_by(egui::PointerButton::Primary) {
            app.mesh.pin_box_start = Some(pos);
            app.mesh.pin_drag_start_world = None;
        } else if response.clicked_by(egui::PointerButton::Primary) {
            // 矩形图首次插点时自动转为 4×4 网格，确保可直接控制点变形
            if matches!(app.document.attachment(slot_idx), Some(Attachment::Region(_))) {
                let before = app.document.skeleton.clone();
                app.ensure_slot_mesh_for_edit(slot_idx, 4, 4);
                app.finish_mesh_edit(slot_idx, before);
            }
            if matches!(app.document.attachment(slot_idx), Some(Attachment::Mesh(_))) {
                let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
                app.add_control_pin_at_world(slot_idx, wp);
            }
        }
    }

    // 2. 持续拖动控制点：按起始基线计算平滑控制点形变，实时刷新画面与 FFD 帧
    if response.dragged_by(egui::PointerButton::Primary)
        && app.mesh.pin_box_start.is_none()
        && let Some(start_w) = app.mesh.pin_drag_start_world
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
    {
        app.document.playing = false;
        let cur_w = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        let dx = cur_w.x - start_w.x;
        let dy = cur_w.y - start_w.y;
        let all_idx = app.mesh.pin_drag_all_indices.clone();
        let deltas: Vec<CoreVec2> = all_idx
            .iter()
            .map(|&pi| {
                let selected = app.mesh.selected_control_pins.contains(&pi);
                let locked = app
                    .document
                    .skeleton
                    .control_pins
                    .get(pi)
                    .is_some_and(|p| p.locked);
                if selected && !locked {
                    CoreVec2::new(dx, dy)
                } else {
                    CoreVec2::ZERO
                }
            })
            .collect();
        let base_w = app.mesh.pin_drag_base_world.clone();
        let base_r = app.mesh.pin_drag_base_rest.clone();
        let mesh_w = app.mesh.pin_drag_mesh_world.clone();
        let base_l = app.mesh.pin_drag_base_local.clone();
        let base_d = app.mesh.pin_drag_base_deform.clone();
        app.apply_control_pin_world_deltas(
            slot_idx,
            &all_idx,
            &base_w,
            &base_r,
            &deltas,
            &mesh_w,
            &base_l,
            &base_d,
        );
        app.view.viewport_drag_dirty = true;
    }

    // 3. 结束框选或提交拖拽历史
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        if let Some(start) = app.mesh.pin_box_start.take()
            && let Some(end) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
        {
            let sel_rect = Rect::from_two_pos(start, end);
            if sel_rect.width() > BOX_SELECT_MIN_PX || sel_rect.height() > BOX_SELECT_MIN_PX {
                if !shift {
                    app.mesh.selected_control_pins.clear();
                }
                for &pi in &pin_indices {
                    if let Some(wp) = app.control_pin_world_pos(pi) {
                        let sp = world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y);
                        if sel_rect.contains(sp) && !app.mesh.selected_control_pins.contains(&pi) {
                            app.mesh.selected_control_pins.push(pi);
                        }
                    }
                }
                app.status_message = format!("已框选 {} 个控制点（拖动手柄或按 G/R/S 变形）", app.mesh.selected_control_pins.len());
            }
        } else {
            if app.view.viewport_drag_dirty {
                app.document.skeleton.sync_linked_meshes();
                app.invalidate_mesh_lattice();
                app.refresh_pose();
            }
            app.document.history.end_drag(app.view.viewport_drag_dirty);
            app.view.viewport_drag_dirty = false;
            app.mesh.pin_drag_start_world = None;
            app.mesh.pin_drag_all_indices.clear();
            app.mesh.pin_drag_base_world.clear();
            app.mesh.pin_drag_base_rest.clear();
            app.mesh.pin_drag_mesh_world = Default::default();
            app.mesh.pin_drag_base_local = Default::default();
            app.mesh.pin_drag_base_deform = Default::default();
            app.mesh.drag_base_uv_affine = None;
        }
    }
}

// 绘制自由控制点手柄、锁定锚点标示、半径影响圈与框选矩形
pub(super) fn draw_control_pins_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    slot_idx: usize,
    hover_pos: Option<Pos2>,
) {
    let pin_indices = app.slot_control_pin_indices(slot_idx);
    let hovered = hover_pos.and_then(|pos| pick_control_pin(app, rect, &pin_indices, pos, 15.0));

    if pin_indices.is_empty()
        && let Some(cursor) = hover_pos.filter(|p| rect.contains(*p))
    {
        draw_tag_pill(
            painter,
            rect,
            cursor,
            "控制点模式：左键点击网格放置操控钉（多点锚定拉伸）",
            Color32::from_rgb(248, 126, 168),
        );
    }

    for (order_i, &pi) in pin_indices.iter().enumerate() {
        let Some(pin) = app.document.skeleton.control_pins.get(pi) else {
            continue;
        };
        let Some(wp) = app.control_pin_world_pos(pi) else {
            continue;
        };
        let sp = world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y);
        let is_sel = app.mesh.selected_control_pins.contains(&pi);
        let is_hov = hovered == Some(pi);

        // 若该控制点设置了局部影响半径，选中或悬停时显示范围圈
        if pin.radius > 1.0 && (is_sel || is_hov) {
            let sr = pin.radius * app.view.zoom;
            painter.circle_stroke(
                sp,
                sr,
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(248, 146, 186, 165)),
            );
        }

        let main_col = if pin.locked {
            Color32::from_rgb(245, 174, 72)
        } else if is_sel {
            Color32::from_rgb(255, 224, 92)
        } else if is_hov {
            Color32::WHITE
        } else {
            Color32::from_rgb(248, 114, 166)
        };
        let r = if is_sel { 8.0 } else if is_hov { 7.2 } else { 6.2 };

        // 外靶环 + 十字准星 + 内实心点
        painter.circle_filled(sp, r, Color32::from_rgba_unmultiplied(18, 22, 30, 220));
        painter.circle_stroke(sp, r, Stroke::new(if is_sel { 2.2_f32 } else { 1.6_f32 }, main_col));
        painter.circle_filled(sp, r * 0.42, main_col);
        let arm = r + 3.5;
        let cst = Stroke::new(1.1_f32, main_col);
        painter.line_segment([Pos2::new(sp.x - arm, sp.y), Pos2::new(sp.x - r + 1.0, sp.y)], cst);
        painter.line_segment([Pos2::new(sp.x + r - 1.0, sp.y), Pos2::new(sp.x + arm, sp.y)], cst);
        painter.line_segment([Pos2::new(sp.x, sp.y - arm), Pos2::new(sp.x, sp.y - r + 1.0)], cst);
        painter.line_segment([Pos2::new(sp.x, sp.y + r - 1.0), Pos2::new(sp.x, sp.y + arm)], cst);

        // 编号/名称小标牌
        let tag = if pin.locked {
            format!("🔒 P{}", order_i + 1)
        } else {
            format!("P{}", order_i + 1)
        };
        painter.text(
            Pos2::new(sp.x + r + 4.0, sp.y - r - 2.0),
            egui::Align2::LEFT_BOTTOM,
            tag,
            egui::FontId::proportional(10.5),
            main_col,
        );
    }

    if let Some(start) = app.mesh.pin_box_start
        && let Some(cur) = hover_pos
    {
        draw_select_box(
            painter,
            Rect::from_two_pos(start, cur),
            Color32::from_rgba_unmultiplied(248, 114, 166, 38),
            Color32::from_rgb(248, 126, 174),
        );
    }
}

fn pick_control_pin(
    app: &SericApp,
    rect: Rect,
    pin_indices: &[usize],
    pos: Pos2,
    max_dist: f32,
) -> Option<usize> {
    pin_indices
        .iter()
        .filter_map(|&pi| {
            let wp = app.control_pin_world_pos(pi)?;
            let sp = world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y);
            let d = sp.distance(pos);
            (d <= max_dist).then_some((pi, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(pi, _)| pi)
}
