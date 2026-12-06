// 视口公共几何计算与叠加图元绘制辅助函数

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

// 框选生效的最小屏幕拖动像素阈值（防止微抖单击误清选区）
pub(super) const BOX_SELECT_MIN_PX: f32 = 4.0;
// 旋转拖拽绕枢轴的最小死区屏幕半径（像素）
pub(super) const ROTATE_DEADZONE_PX: f32 = 5.0;
// 控制点与网格顶点的标准屏幕拾取半径（像素）
pub(super) const HANDLE_PICK_PX: f32 = 14.0;

// 绘制屏幕空间虚线段
pub(super) fn draw_dashed_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let diff = b - a;
    let total = diff.length();
    if total < 1.0 {
        return;
    }
    let dir = diff / total;
    let mut dist = 0.0;
    while dist < total {
        let end = (dist + dash).min(total);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += dash + gap;
    }
}

// 计算角度从 from_deg 到 to_deg 的最短有向差值（-180°..=180°）
pub(super) fn shortest_angle_diff(from_deg: f32, to_deg: f32) -> f32 {
    let mut d = (to_deg - from_deg) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d
}

// 计算屏幕点 p 在三角形 (a, b, c) 内的重心坐标，落在外部时返回 None
pub(super) fn tri_barycentric(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> Option<[f32; 3]> {
    let v0 = b - a;
    let v1 = c - a;
    let v2 = p - a;
    let denom = v0.x * v1.y - v1.x * v0.y;
    if denom.abs() < 1e-4 {
        return None;
    }
    let inv = 1.0 / denom;
    let w1 = (v2.x * v1.y - v1.x * v2.y) * inv;
    let w2 = (v0.x * v2.y - v2.x * v0.y) * inv;
    let w0 = 1.0 - w1 - w2;
    if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
        Some([w0.clamp(0.0, 1.0), w1.clamp(0.0, 1.0), w2.clamp(0.0, 1.0)])
    } else {
        None
    }
}

// 在给定屏幕点集中查找距离 pos 不超过 max_dist 的最近下标
pub(super) fn nearest_within(pts: &[Pos2], pos: Pos2, max_dist: f32) -> Option<usize> {
    pts.iter()
        .enumerate()
        .filter_map(|(i, &p)| {
            let d = p.distance(pos);
            (d <= max_dist).then_some((i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

// 绘制跟随锚点且自动限制在视口内的半透明提示胶囊
pub(super) fn draw_tag_pill(
    painter: &egui::Painter,
    rect: Rect,
    anchor: Pos2,
    text: impl Into<String>,
    border_col: Color32,
) {
    let g = painter.layout_no_wrap(text.into(), egui::FontId::proportional(11.0), Color32::WHITE);
    let pos = Pos2::new(
        (anchor.x + 13.0).min(rect.right() - g.size().x - 16.0),
        (anchor.y - 24.0).max(rect.top() + 36.0),
    );
    let pill = Rect::from_min_size(pos, Vec2::new(g.size().x + 12.0, 20.0));
    painter.rect_filled(pill, CornerRadius::same(4), Color32::from_rgba_unmultiplied(18, 22, 30, 232));
    painter.rect_stroke(pill, CornerRadius::same(4), Stroke::new(1.0_f32, border_col), egui::StrokeKind::Inside);
    painter.galley(Pos2::new(pill.left() + 6.0, pill.center().y - g.size().y * 0.5), g, Color32::WHITE);
}

// 绘制统一的半透明框选矩形框
pub(super) fn draw_select_box(painter: &egui::Painter, r: Rect, fill: Color32, border: Color32) {
    painter.rect_filled(r, 2.0, fill);
    painter.rect_stroke(r, 2.0, Stroke::new(1.25_f32, border), egui::StrokeKind::Inside);
}
