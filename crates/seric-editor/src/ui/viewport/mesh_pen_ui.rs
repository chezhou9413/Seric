// 视口钢笔描边自动构网与钢笔折线细分切刀交互与叠加绘制

use super::draw_util::{draw_dashed_line, draw_tag_pill};
use super::mesh_tools::{compute_mesh_screen_pts, find_hit_triangle, find_nearest_mesh_edge};
use super::{screen_to_world, world_to_screen};
use crate::app::SericApp;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke};
use seric_core::{
    Attachment, Vec2 as CoreVec2, insert_point_in_triangle, preview_polyline_intersections,
    split_mesh_edge,
};

// 处理钢笔描边自动构网交互（左键添轮廓点 / 点击首点或 Enter 闭合并构网 / Shift+点击添内点）
pub(super) fn handle_pen_trace(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    slot_idx: usize,
) {
    if app.mesh.pen_trace_slot != Some(slot_idx) {
        app.mesh.pen_trace_contour.clear();
        app.mesh.pen_trace_interior.clear();
        app.mesh.pen_trace_slot = Some(slot_idx);
    }
    let bone_idx = app.document.skeleton.slots[slot_idx].bone_index;
    let Some(&bone_world) = app.document.instance.world_transforms.get(bone_idx) else {
        return;
    };
    let Some(inv) = bone_world.inverse() else {
        return;
    };

    if response.double_clicked_by(egui::PointerButton::Primary)
        && app.mesh.pen_trace_contour.len() >= 3
    {
        // 移除双击首击在同一屏幕坐标处追加的重复末端点
        if app.mesh.pen_trace_contour.len() >= 4 {
            let n = app.mesh.pen_trace_contour.len();
            let a_w = bone_world.transform_point(app.mesh.pen_trace_contour[n - 2]);
            let b_w = bone_world.transform_point(app.mesh.pen_trace_contour[n - 1]);
            let a_s = world_to_screen(rect, app.view.pan, app.view.zoom, a_w.x, a_w.y);
            let b_s = world_to_screen(rect, app.view.pan, app.view.zoom, b_w.x, b_w.y);
            if a_s.distance(b_s) <= 4.0 {
                app.mesh.pen_trace_contour.pop();
            }
        }
        app.commit_pen_contour_mesh(slot_idx);
        return;
    }

    if response.clicked_by(egui::PointerButton::Primary)
        && !response.double_clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let shift = ui.input(|i| i.modifiers.shift);
        // 已有至少 3 个轮廓点且点击靠近起点时，直接闭合轮廓并自动生成网格
        if !shift && app.mesh.pen_trace_contour.len() >= 3 {
            let first_w = bone_world.transform_point(app.mesh.pen_trace_contour[0]);
            let first_s = world_to_screen(rect, app.view.pan, app.view.zoom, first_w.x, first_w.y);
            if first_s.distance(pos) <= 14.0 {
                app.commit_pen_contour_mesh(slot_idx);
                return;
            }
        }
        let world_p = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        let local_p = inv.transform_point(world_p);
        if shift && app.mesh.pen_trace_contour.len() >= 3 {
            app.mesh.pen_trace_interior.push(local_p);
            app.status_message = format!(
                "已添加内部顶点（共 {} 个轮廓点 / {} 个内点，按 Enter 或点击起点生成网格）",
                app.mesh.pen_trace_contour.len(),
                app.mesh.pen_trace_interior.len()
            );
        } else {
            app.mesh.pen_trace_contour.push(local_p);
            let n = app.mesh.pen_trace_contour.len();
            app.status_message = if n < 3 {
                format!("钢笔描边：已点选 {n} 个轮廓点（至少 3 点闭合构网，Backspace 撤销上一点）")
            } else {
                format!("钢笔描边：已点选 {n} 点（点击首个黄金圆环或按 Enter 生成网格，Shift+左键加内点）")
            };
        }
    }
}

// 绘制钢笔描边实时轮廓预览、闭合磁吸环与手动内部点
pub(super) fn draw_pen_trace_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    slot_idx: usize,
    hover_pos: Option<Pos2>,
) {
    let Some(slot) = app.document.skeleton.slots.get(slot_idx) else {
        return;
    };
    let Some(&bone_world) = app.document.instance.world_transforms.get(slot.bone_index) else {
        return;
    };
    let to_screen = |lp: CoreVec2| -> Pos2 {
        let wp = bone_world.transform_point(lp);
        world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y)
    };

    let contour_s: Vec<Pos2> = app.mesh.pen_trace_contour.iter().map(|&p| to_screen(p)).collect();
    let interior_s: Vec<Pos2> = app.mesh.pen_trace_interior.iter().map(|&p| to_screen(p)).collect();

    let cyan = Color32::from_rgb(76, 232, 206);
    let gold = Color32::from_rgb(255, 214, 86);
    let snap_close = contour_s.len() >= 3
        && hover_pos.is_some_and(|h| contour_s[0].distance(h) <= 14.0);

    // 绘制轮廓连线与闭合提示虚线
    if contour_s.len() >= 2 {
        for seg in contour_s.windows(2) {
            painter.line_segment([seg[0], seg[1]], Stroke::new(2.0_f32, cyan));
        }
    }
    if contour_s.len() >= 3 {
        draw_dashed_line(
            painter,
            *contour_s.last().unwrap(),
            contour_s[0],
            Stroke::new(1.5_f32, if snap_close { gold } else { Color32::from_rgba_unmultiplied(255, 214, 86, 170) }),
            5.0,
            4.0,
        );
    }

    // 橡皮筋预览线（从最后一点连向鼠标）
    if let Some(cursor) = hover_pos.filter(|p| rect.contains(*p)) {
        if let Some(&last) = contour_s.last() {
            let target = if snap_close { contour_s[0] } else { cursor };
            painter.line_segment(
                [last, target],
                Stroke::new(1.4_f32, if snap_close { gold } else { Color32::from_rgba_unmultiplied(120, 240, 224, 190) }),
            );
        } else {
            draw_tag_pill(painter, rect, cursor, "钢笔描边：左键点击逐点描出轮廓", gold);
        }
    }

    // 轮廓节点圆点与首点闭合磁吸环
    for (i, &sp) in contour_s.iter().enumerate() {
        let is_first = i == 0;
        let r = if is_first && snap_close {
            7.5
        } else if is_first {
            5.5
        } else {
            4.2
        };
        let fill = if is_first { gold } else { cyan };
        painter.circle_filled(sp, r, fill);
        painter.circle_stroke(sp, r, Stroke::new(1.2_f32, Color32::from_rgb(16, 20, 28)));
        if is_first && contour_s.len() >= 3 {
            painter.circle_stroke(
                sp,
                r + if snap_close { 4.5 } else { 3.0 },
                Stroke::new(1.5_f32, gold),
            );
        }
    }

    // 手动内点标记（琥珀色菱形）
    for &sp in &interior_s {
        let d = 5.0;
        let pts = vec![
            Pos2::new(sp.x, sp.y - d),
            Pos2::new(sp.x + d, sp.y),
            Pos2::new(sp.x, sp.y + d),
            Pos2::new(sp.x - d, sp.y),
        ];
        painter.add(Shape::convex_polygon(
            pts,
            Color32::from_rgb(255, 176, 68),
            Stroke::new(1.1_f32, Color32::from_rgb(18, 22, 28)),
        ));
    }

    if snap_close && let Some(first) = contour_s.first().copied() {
        draw_tag_pill(painter, rect, first, "点击闭合轮廓并自动生成网格", gold);
    }
}

// 处理钢笔直接细分交互：单击拆边/插面点、左键拖线直切多边、Shift+左键连续多段切线
pub(super) fn handle_pen_subdivide(
    app: &mut SericApp,
    rect: Rect,
    response: &egui::Response,
    ui: &egui::Ui,
    slot_idx: usize,
) {
    let shift = ui.input(|i| i.modifiers.shift);

    // 1. Shift+左键：连续绘制多段钢笔切分折线（双击或 Enter 提交）
    if response.double_clicked_by(egui::PointerButton::Primary) && app.mesh.pen_cut_points.len() >= 2 {
        app.commit_pen_cut_polyline(slot_idx);
        return;
    }
    if shift
        && response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        app.mesh.pen_cut_points.push(wp);
        app.mesh.pen_cut_dragging = false;
        let n = app.mesh.pen_cut_points.len();
        app.status_message = format!("钢笔细分折线：已落点 {n} 个（按 Enter 或双击应用切分，Esc 取消）");
        return;
    }

    // 2. 左键拖拽：画一条直线刀口直接切开沿线全部网格边
    if !shift && response.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        app.mesh.pen_cut_points = vec![wp, wp];
        app.mesh.pen_cut_dragging = true;
        return;
    }
    if app.mesh.pen_cut_dragging && response.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
        && app.mesh.pen_cut_points.len() >= 2
    {
        let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        *app.mesh.pen_cut_points.last_mut().unwrap() = wp;
        return;
    }
    if app.mesh.pen_cut_dragging && response.drag_stopped_by(egui::PointerButton::Primary) {
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(response.interact_pointer_pos())
            && app.mesh.pen_cut_points.len() >= 2
        {
            *app.mesh.pen_cut_points.last_mut().unwrap() =
                screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        }
        let len_ok = app.mesh.pen_cut_points.len() >= 2 && {
            let a = app.mesh.pen_cut_points[0];
            let b = *app.mesh.pen_cut_points.last().unwrap();
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            (dx * dx + dy * dy).sqrt() * app.view.zoom > 6.0
        };
        if len_ok {
            app.commit_pen_cut_polyline(slot_idx);
        } else {
            app.mesh.pen_cut_points.clear();
            app.mesh.pen_cut_dragging = false;
        }
        return;
    }

    // 3. 普通单击（且当前无多段折线草稿）：瞬时拆边或三角形内 1 分 3 插点（矩形自动转 1×1 网格）
    if !shift
        && app.mesh.pen_cut_points.is_empty()
        && response.clicked_by(egui::PointerButton::Primary)
        && !response.double_clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let before = app.document.skeleton.clone();
        if matches!(app.document.attachment(slot_idx), Some(Attachment::Region(_))) {
            app.ensure_slot_mesh_for_edit(slot_idx, 1, 1);
        }
        let Some(screen_pts) = compute_mesh_screen_pts(app, rect, slot_idx) else {
            return;
        };
        let Some(Attachment::Mesh(mesh_ref)) = app.document.attachment(slot_idx) else {
            return;
        };
        let hit_edge = find_nearest_mesh_edge(&screen_pts, &mesh_ref.indices, pos, 10.5);
        let hit_tri = if hit_edge.is_none() {
            find_hit_triangle(&screen_pts, &mesh_ref.indices, pos)
        } else {
            None
        };
        if let Some((va, vb, t)) = hit_edge {
            if let Some(Attachment::Mesh(mesh)) = app.document.attachment_mut(slot_idx)
                && let Some(new_vi) = split_mesh_edge(mesh, va, vb, t)
            {
                app.mesh.selected_mesh_vertex = Some(new_vi);
                app.mesh.mesh_selected_vertices = vec![new_vi];
                let (vc, tc) = (mesh.vertices.len(), mesh.indices.len() / 3);
                app.finish_mesh_edit(slot_idx, before);
                app.invalidate_mesh_lattice();
                app.refresh_pose();
                app.status_message = format!("已在边上插入细分顶点 #{new_vi}（当前 {vc} 点 / {tc} 面）");
            }
        } else if let Some((tri_idx, bary)) = hit_tri {
            if let Some(Attachment::Mesh(mesh)) = app.document.attachment_mut(slot_idx)
                && let Some(new_vi) = insert_point_in_triangle(mesh, tri_idx, bary)
            {
                app.mesh.selected_mesh_vertex = Some(new_vi);
                app.mesh.mesh_selected_vertices = vec![new_vi];
                let (vc, tc) = (mesh.vertices.len(), mesh.indices.len() / 3);
                app.finish_mesh_edit(slot_idx, before);
                app.invalidate_mesh_lattice();
                app.refresh_pose();
                app.status_message = format!("已在三角形内 1 分 3 插入顶点 #{new_vi}（当前 {vc} 点 / {tc} 面）");
            }
        } else {
            app.document.skeleton = before;
            app.refresh_pose();
        }
    }
}

// 绘制钢笔切分折线与所有将被切开的网格边实时交点
pub(super) fn draw_pen_cut_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    slot_idx: usize,
    hover_pos: Option<Pos2>,
) {
    if app.mesh.pen_cut_points.is_empty() {
        return;
    }
    let mut preview_world = app.mesh.pen_cut_points.clone();
    if !app.mesh.pen_cut_dragging
        && let Some(cursor) = hover_pos.filter(|p| rect.contains(*p))
    {
        preview_world.push(screen_to_world(rect, app.view.pan, app.view.zoom, cursor));
    }

    let pts_s: Vec<Pos2> = preview_world
        .iter()
        .map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y))
        .collect();
    let gold = Color32::from_rgb(255, 214, 86);
    let orange = Color32::from_rgb(255, 146, 66);

    for seg in pts_s.windows(2) {
        painter.line_segment([seg[0], seg[1]], Stroke::new(2.0_f32, gold));
    }
    for &sp in &app.mesh.pen_cut_points {
        let p = world_to_screen(rect, app.view.pan, app.view.zoom, sp.x, sp.y);
        painter.circle_filled(p, 4.2, orange);
        painter.circle_stroke(p, 4.2, Stroke::new(1.1_f32, Color32::from_rgb(16, 20, 28)));
    }

    // 实时标出切线穿过的每一条网格边交点
    if let Some(world_pts) = app.mesh_world_vertices(slot_idx)
        && let Some(Attachment::Mesh(mesh)) = app.document.instance.resolve_attachment(&app.document.skeleton, slot_idx)
    {
        let hits = preview_polyline_intersections(&world_pts, &mesh.indices, &preview_world);
        for h in &hits {
            let sp = world_to_screen(rect, app.view.pan, app.view.zoom, h.x, h.y);
            painter.circle_filled(sp, 4.8, gold);
            painter.circle_stroke(sp, 4.8, Stroke::new(1.3_f32, Color32::from_rgb(20, 24, 32)));
        }
        if !hits.is_empty() && let Some(&last_s) = pts_s.last() {
            draw_tag_pill(painter, rect, last_s, format!("将切分 {} 条边", hits.len()), gold);
        }
    }
}
