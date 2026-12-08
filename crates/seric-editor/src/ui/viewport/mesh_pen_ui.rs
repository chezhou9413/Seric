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
use std::collections::{HashSet, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};

const PEN_CLOSE_SNAP_PX: f32 = 10.0;
const PEN_MIN_POINT_STEP_PX: f32 = 2.5;
const PEN_CUT_DBLCLICK_PX: f32 = 6.0;

// 钢笔描边实时预览三角网格缓存（按轮廓/内点/密度哈希复用，静态帧零开销）
#[derive(Clone)]
struct PenTracePreviewCache {
    hash: u64,
    vertices: Vec<CoreVec2>,
    indices: Vec<u32>,
}

// 处理钢笔描边自动构网交互（左键逐点描边 / 点击金色首点或 Enter 闭合并构网 / Shift+点击添内点）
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

    // 仅由明确点击首点闭合、按 Enter 或点击 HUD 按钮提交，禁止因快速连续落点触发双击提前成网
    if response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let shift = ui.input(|i| i.modifiers.shift);
        // 已有至少 3 个轮廓点且明确点击到起点磁吸环内时，闭合轮廓并生成网格
        if !shift && app.mesh.pen_trace_contour.len() >= 3 {
            let first_w = bone_world.transform_point(app.mesh.pen_trace_contour[0]);
            let first_s = world_to_screen(rect, app.view.pan, app.view.zoom, first_w.x, first_w.y);
            if first_s.distance(pos) <= PEN_CLOSE_SNAP_PX {
                app.commit_pen_contour_mesh(slot_idx);
                return;
            }
        }
        let world_p = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        let local_p = inv.transform_point(world_p);
        if shift && app.mesh.pen_trace_contour.len() >= 3 {
            let duplicate = app.mesh.pen_trace_interior.last().is_some_and(|&prev| {
                let pw = bone_world.transform_point(prev);
                world_to_screen(rect, app.view.pan, app.view.zoom, pw.x, pw.y).distance(pos)
                    <= PEN_MIN_POINT_STEP_PX
            });
            if !duplicate {
                app.mesh.pen_trace_interior.push(local_p);
                app.status_message = format!(
                    "已添加内部顶点（共 {} 个轮廓点 / {} 个内点，点击金色起点或按 Enter 生成网格）",
                    app.mesh.pen_trace_contour.len(),
                    app.mesh.pen_trace_interior.len()
                );
            }
        } else {
            // 忽略与上一个轮廓点几乎重合的误抖点击，避免退化零长边
            let duplicate = app.mesh.pen_trace_contour.last().is_some_and(|&prev| {
                let pw = bone_world.transform_point(prev);
                world_to_screen(rect, app.view.pan, app.view.zoom, pw.x, pw.y).distance(pos)
                    <= PEN_MIN_POINT_STEP_PX
            });
            if !duplicate {
                app.mesh.pen_trace_contour.push(local_p);
                let n = app.mesh.pen_trace_contour.len();
                app.status_message = if n < 3 {
                    format!("钢笔描边：已点选 {n} 个轮廓点（至少 3 点闭合构网，Backspace 撤销上一点）")
                } else {
                    format!("钢笔描边：已点选 {n} 点（点击首个金色圆环或按 Enter 生成网格，Shift+左键加内点）")
                };
            }
        }
    }
}

// 检测两条线段是否在内部严格相交（忽略共享端点）
fn segments_strictly_intersect(a: CoreVec2, b: CoreVec2, c: CoreVec2, d: CoreVec2) -> bool {
    let rx = b.x - a.x;
    let ry = b.y - a.y;
    let sx = d.x - c.x;
    let sy = d.y - c.y;
    let denom = rx * sy - ry * sx;
    if denom.abs() < 1e-6 {
        return false;
    }
    let qpx = c.x - a.x;
    let qpy = c.y - a.y;
    let t = (qpx * sy - qpy * sx) / denom;
    let u = (qpx * ry - qpy * rx) / denom;
    t > 1e-3 && t < 1.0 - 1e-3 && u > 1e-3 && u < 1.0 - 1e-3
}

// 检查新线段与既有轮廓边（跳过共享端点）是否存在自交
fn segment_crosses_contour(
    contour: &[CoreVec2],
    a: CoreVec2,
    b: CoreVec2,
    skip_edge_idx_a: Option<usize>,
    skip_edge_idx_b: Option<usize>,
) -> bool {
    if contour.len() < 2 {
        return false;
    }
    for i in 0..(contour.len() - 1) {
        if Some(i) == skip_edge_idx_a || Some(i) == skip_edge_idx_b {
            continue;
        }
        if segments_strictly_intersect(a, b, contour[i], contour[i + 1]) {
            return true;
        }
    }
    false
}

// 计算预览网格缓存哈希（仅在轮廓、内点、密度或目标附件变化时重建三角网）
fn hash_pen_preview_key(
    app: &SericApp,
    slot_idx: usize,
    contour: &[CoreVec2],
    interior: &[CoreVec2],
) -> u64 {
    let mut h = DefaultHasher::new();
    slot_idx.hash(&mut h);
    app.mesh.pen_trace_density.to_bits().hash(&mut h);
    match app.document.attachment(slot_idx) {
        Some(Attachment::Region(r)) => {
            1u8.hash(&mut h);
            r.width.to_bits().hash(&mut h);
            r.height.to_bits().hash(&mut h);
        }
        Some(Attachment::Mesh(m)) => {
            2u8.hash(&mut h);
            m.vertices.len().hash(&mut h);
            m.indices.len().hash(&mut h);
        }
        _ => 0u8.hash(&mut h),
    }
    contour.len().hash(&mut h);
    for p in contour {
        (p.x * 4.0).round().to_bits().hash(&mut h);
        (p.y * 4.0).round().to_bits().hash(&mut h);
    }
    interior.len().hash(&mut h);
    for p in interior {
        (p.x * 4.0).round().to_bits().hash(&mut h);
        (p.y * 4.0).round().to_bits().hash(&mut h);
    }
    h.finish()
}

// 获取或更新当前钢笔草稿对应的实时三角网格预览
fn resolve_pen_preview_mesh(
    ctx: &egui::Context,
    app: &SericApp,
    slot_idx: usize,
    contour: &[CoreVec2],
    interior: &[CoreVec2],
    fallback_to_committed: bool,
) -> Option<(Vec<CoreVec2>, Vec<u32>)> {
    if contour.len() < 3 {
        return None;
    }
    let cache_id = egui::Id::new("seric_pen_trace_preview_cache");
    let key = hash_pen_preview_key(app, slot_idx, contour, interior);
    if let Some(cached) = ctx.data(|d| d.get_temp::<PenTracePreviewCache>(cache_id))
        && cached.hash == key
    {
        return (!cached.indices.is_empty()).then_some((cached.vertices, cached.indices));
    }

    let built = app
        .preview_pen_contour_mesh(slot_idx, contour, interior)
        .ok()
        .or_else(|| {
            if fallback_to_committed && app.mesh.pen_trace_contour.len() >= 3 {
                app.preview_pen_contour_mesh(
                    slot_idx,
                    &app.mesh.pen_trace_contour,
                    &app.mesh.pen_trace_interior,
                )
                .ok()
            } else {
                None
            }
        });

    let (vertices, indices) = built
        .map(|m| (m.vertices, m.indices))
        .unwrap_or_default();
    ctx.data_mut(|d| {
        d.insert_temp(
            cache_id,
            PenTracePreviewCache {
                hash: key,
                vertices: vertices.clone(),
                indices: indices.clone(),
            },
        );
    });
    (!indices.is_empty()).then_some((vertices, indices))
}

// 绘制钢笔描边实时三角网格预览、轮廓线、闭合磁吸环与手动内部点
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
    let inv_world = bone_world.inverse();
    let to_screen = |lp: CoreVec2| -> Pos2 {
        let wp = bone_world.transform_point(lp);
        world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y)
    };

    let contour_s: Vec<Pos2> = app.mesh.pen_trace_contour.iter().map(|&p| to_screen(p)).collect();
    let interior_s: Vec<Pos2> = app.mesh.pen_trace_interior.iter().map(|&p| to_screen(p)).collect();
    let hover_in_rect = hover_pos.filter(|p| rect.contains(*p));
    let shift = painter.ctx().input(|i| i.modifiers.shift);

    let cyan = Color32::from_rgb(76, 232, 206);
    let gold = Color32::from_rgb(255, 214, 86);
    let warn_red = Color32::from_rgb(255, 108, 108);
    let snap_close = !shift
        && contour_s.len() >= 3
        && hover_in_rect.is_some_and(|h| contour_s[0].distance(h) <= PEN_CLOSE_SNAP_PX);

    let cursor_local = hover_in_rect.and_then(|cursor| {
        inv_world.map(|inv| inv.transform_point(screen_to_world(rect, app.view.pan, app.view.zoom, cursor)))
    });

    // 判断当前橡皮筋延长边与闭合虚线是否与已有轮廓边自交
    let mut rubberband_crosses = false;
    let mut can_preview_cursor_vertex = false;
    if !shift
        && !snap_close
        && let (Some(cursor_s), Some(cl)) = (hover_in_rect, cursor_local)
        && app.mesh.pen_trace_contour.len() >= 2
    {
        let far_from_ends = contour_s.last().is_none_or(|&p| p.distance(cursor_s) > 4.0)
            && contour_s.first().is_none_or(|&p| p.distance(cursor_s) > 4.0);
        if far_from_ends {
            let n = app.mesh.pen_trace_contour.len();
            let last_l = app.mesh.pen_trace_contour[n - 1];
            let first_l = app.mesh.pen_trace_contour[0];
            rubberband_crosses =
                segment_crosses_contour(&app.mesh.pen_trace_contour, last_l, cl, Some(n - 2), None);
            let closing_crosses =
                segment_crosses_contour(&app.mesh.pen_trace_contour, cl, first_l, Some(0), None);
            can_preview_cursor_vertex = !rubberband_crosses && !closing_crosses;
        }
    }

    // 边描边边预览实时三角网格（2点+光标即可实时成面，Shift 悬停可预览新增内点后的重剖分）
    let mut preview_contour = app.mesh.pen_trace_contour.clone();
    let mut preview_interior = app.mesh.pen_trace_interior.clone();
    let mut preview_has_cursor = false;
    if shift
        && app.mesh.pen_trace_contour.len() >= 3
        && let Some(cl) = cursor_local
    {
        preview_interior.push(cl);
        preview_has_cursor = true;
    } else if can_preview_cursor_vertex
        && let Some(cl) = cursor_local
    {
        preview_contour.push(cl);
        preview_has_cursor = true;
    }

    let preview_mesh = resolve_pen_preview_mesh(
        painter.ctx(),
        app,
        slot_idx,
        &preview_contour,
        &preview_interior,
        preview_has_cursor,
    );

    if let Some((ref verts, ref indices)) = preview_mesh {
        let mesh_s: Vec<Pos2> = verts.iter().map(|&p| to_screen(p)).collect();
        let tri_fill = Color32::from_rgba_unmultiplied(64, 224, 208, 28);
        let wire_stroke = Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(92, 232, 248, 178));
        let mut drawn_edges: HashSet<(u32, u32)> = HashSet::with_capacity(indices.len());
        for tri in indices.chunks_exact(3) {
            let (ia, ib, ic) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if ia < mesh_s.len() && ib < mesh_s.len() && ic < mesh_s.len() {
                painter.add(Shape::convex_polygon(
                    vec![mesh_s[ia], mesh_s[ib], mesh_s[ic]],
                    tri_fill,
                    Stroke::NONE,
                ));
                for (u, v) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                    let key = if u < v { (u, v) } else { (v, u) };
                    if drawn_edges.insert(key) {
                        painter.line_segment([mesh_s[u as usize], mesh_s[v as usize]], wire_stroke);
                    }
                }
            }
        }
        // 标出预览生成的内点与轮廓细分子顶点，便于直观确认最终拓扑密度
        let v_fill = Color32::from_rgba_unmultiplied(128, 242, 255, 225);
        let v_rim = Stroke::new(0.9_f32, Color32::from_rgb(16, 22, 30));
        for &sp in &mesh_s {
            painter.circle_filled(sp, 2.5, v_fill);
            painter.circle_stroke(sp, 2.5, v_rim);
        }
    }

    // 绘制已确定轮廓连线与闭合提示虚线
    if contour_s.len() >= 2 {
        for seg in contour_s.windows(2) {
            painter.line_segment([seg[0], seg[1]], Stroke::new(2.2_f32, cyan));
        }
    }
    if contour_s.len() >= 3 {
        let close_start = if can_preview_cursor_vertex {
            hover_in_rect.unwrap_or(*contour_s.last().unwrap())
        } else {
            *contour_s.last().unwrap()
        };
        draw_dashed_line(
            painter,
            close_start,
            contour_s[0],
            Stroke::new(
                1.5_f32,
                if snap_close {
                    gold
                } else {
                    Color32::from_rgba_unmultiplied(255, 214, 86, 175)
                },
            ),
            5.0,
            4.0,
        );
    } else if contour_s.len() == 2
        && can_preview_cursor_vertex
        && let Some(cursor) = hover_in_rect
    {
        draw_dashed_line(
            painter,
            cursor,
            contour_s[0],
            Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(255, 214, 86, 165)),
            5.0,
            4.0,
        );
    }

    // 橡皮筋预览线（从最后一点连向鼠标，Shift 添内点模式下改显示琥珀色内点幽灵菱形）
    if let Some(cursor) = hover_in_rect {
        if shift && contour_s.len() >= 3 {
            let d = 5.5;
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(cursor.x, cursor.y - d),
                    Pos2::new(cursor.x + d, cursor.y),
                    Pos2::new(cursor.x, cursor.y + d),
                    Pos2::new(cursor.x - d, cursor.y),
                ],
                Color32::from_rgba_unmultiplied(255, 176, 68, 175),
                Stroke::new(1.2_f32, Color32::from_rgb(255, 224, 132)),
            ));
        } else if let Some(&last) = contour_s.last() {
            let target = if snap_close { contour_s[0] } else { cursor };
            let line_col = if rubberband_crosses {
                warn_red
            } else if snap_close {
                gold
            } else {
                Color32::from_rgba_unmultiplied(120, 240, 224, 210)
            };
            painter.line_segment([last, target], Stroke::new(1.6_f32, line_col));
        } else {
            draw_tag_pill(
                painter,
                rect,
                cursor,
                "钢笔描边：左键逐点勾勒轮廓（边勾边预览网格）",
                gold,
            );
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

    // 实时预览统计与状态提示胶囊
    let preview_stats = preview_mesh
        .as_ref()
        .map(|(v, idx)| (v.len(), idx.len() / 3));
    if rubberband_crosses && let Some(cursor) = hover_in_rect {
        draw_tag_pill(painter, rect, cursor, "边线自交，请避开交叉边", warn_red);
    } else if snap_close && let Some(first) = contour_s.first().copied() {
        let label = match preview_stats {
            Some((vc, tc)) => format!("点击闭合生成网格 ({vc} 点 / {tc} 面)"),
            None => "点击闭合轮廓并生成网格".to_string(),
        };
        draw_tag_pill(painter, rect, first, label, gold);
    } else if let (Some(cursor), Some((vc, tc))) = (hover_in_rect, preview_stats) {
        let label = if shift {
            format!("Shift+左键加内点 · 预览 {vc} 点 / {tc} 面")
        } else {
            format!("预览 {vc} 点 / {tc} 面")
        };
        draw_tag_pill(
            painter,
            rect,
            cursor,
            label,
            if shift { Color32::from_rgb(255, 196, 92) } else { cyan },
        );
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

    // 1. Shift+左键：连续绘制多段钢笔切分折线（按 Enter、HUD 按钮或在末点原地双击提交）
    if !shift
        && response.double_clicked_by(egui::PointerButton::Primary)
        && app.mesh.pen_cut_points.len() >= 2
        && let Some(pos) = response.interact_pointer_pos()
    {
        let last_w = *app.mesh.pen_cut_points.last().unwrap();
        let last_s = world_to_screen(rect, app.view.pan, app.view.zoom, last_w.x, last_w.y);
        if last_s.distance(pos) <= PEN_CUT_DBLCLICK_PX {
            app.commit_pen_cut_polyline(slot_idx);
            return;
        }
    }
    if shift
        && response.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let wp = screen_to_world(rect, app.view.pan, app.view.zoom, pos);
        let duplicate = app.mesh.pen_cut_points.last().is_some_and(|&prev| {
            world_to_screen(rect, app.view.pan, app.view.zoom, prev.x, prev.y).distance(pos)
                <= PEN_MIN_POINT_STEP_PX
        });
        if !duplicate {
            app.mesh.pen_cut_points.push(wp);
            app.mesh.pen_cut_dragging = false;
            let n = app.mesh.pen_cut_points.len();
            app.status_message = format!("钢笔细分折线：已落点 {n} 个（按 Enter 或点上方按钮应用切分，Esc 取消）");
        }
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
