// 轻量零依赖 SVG 矢量解析器（解析 <path>/<line>/<circle>/<rect>/<polyline>/<polygon> 为归一化 GPU 图元）

use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

// 归一化至 [0..1] 视口坐标的单个 SVG 矢量图元
#[derive(Debug, Clone)]
pub(super) enum SvgPrimitive {
    Polyline {
        pts: Vec<(f32, f32)>,
        closed: bool,
        filled: bool,
        stroked: bool,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        filled: bool,
        stroked: bool,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rx: f32,
        filled: bool,
        stroked: bool,
    },
}

// 解析缓存后的完整 SVG 图标几何数据
#[derive(Debug, Clone)]
pub(super) struct ParsedSvg {
    pub(super) primitives: Vec<SvgPrimitive>,
}

impl ParsedSvg {
    // 从标准 SVG XML 文本解析所有基础矢量元素（默认 viewBox 0 0 24 24）
    pub(super) fn parse(xml: &str) -> Self {
        let (vb_w, vb_h) = parse_viewbox(xml).unwrap_or((24.0, 24.0));
        let mut primitives = Vec::new();
        let bytes = xml.as_bytes();
        let mut i = 0;

        while i < bytes.len() {
            if bytes[i] != b'<' {
                i += 1;
                continue;
            }
            let Some(end_rel) = xml[i..].find('>') else {
                break;
            };
            let tag = &xml[i + 1..i + end_rel];
            i += end_rel + 1;
            if tag.starts_with('/') || tag.starts_with('?') || tag.starts_with('!') {
                continue;
            }
            let name = tag.split_whitespace().next().unwrap_or("");
            let (filled, stroked) = parse_paint_flags(tag);

            match name {
                "path" => {
                    if let Some(d) = attr_str(tag, "d") {
                        parse_path_d(d, vb_w, vb_h, filled, stroked, &mut primitives);
                    }
                }
                "line" => {
                    let x1 = attr_f32(tag, "x1", 0.0) / vb_w;
                    let y1 = attr_f32(tag, "y1", 0.0) / vb_h;
                    let x2 = attr_f32(tag, "x2", 0.0) / vb_w;
                    let y2 = attr_f32(tag, "y2", 0.0) / vb_h;
                    primitives.push(SvgPrimitive::Polyline {
                        pts: vec![(x1, y1), (x2, y2)],
                        closed: false,
                        filled: false,
                        stroked,
                    });
                }
                "circle" => {
                    let cx = attr_f32(tag, "cx", 0.0) / vb_w;
                    let cy = attr_f32(tag, "cy", 0.0) / vb_h;
                    let r = attr_f32(tag, "r", 0.0) / vb_w.max(vb_h);
                    primitives.push(SvgPrimitive::Circle { cx, cy, r, filled, stroked });
                }
                "rect" => {
                    let x = attr_f32(tag, "x", 0.0) / vb_w;
                    let y = attr_f32(tag, "y", 0.0) / vb_h;
                    let w = attr_f32(tag, "width", 0.0) / vb_w;
                    let h = attr_f32(tag, "height", 0.0) / vb_h;
                    let rx = attr_f32(tag, "rx", 0.0) / vb_w;
                    primitives.push(SvgPrimitive::Rect { x, y, w, h, rx, filled, stroked });
                }
                "polyline" | "polygon" => {
                    if let Some(pts_str) = attr_str(tag, "points") {
                        let nums = parse_numbers(pts_str);
                        let mut pts = Vec::with_capacity(nums.len() / 2);
                        for pair in nums.chunks_exact(2) {
                            pts.push((pair[0] / vb_w, pair[1] / vb_h));
                        }
                        if pts.len() >= 2 {
                            primitives.push(SvgPrimitive::Polyline {
                                pts,
                                closed: name == "polygon",
                                filled,
                                stroked,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        Self { primitives }
    }

    // 在指定矩形内以抗锯齿矢量方式直接绘制 SVG 图标（支持任意缩放与实时着色）
    pub(super) fn paint(&self, painter: &Painter, rect: Rect, color: Color32) {
        let w = (rect.width() * 0.088).clamp(1.15, 2.2);
        let stroke = Stroke::new(w, color);
        let to_pos = |u: f32, v: f32| {
            Pos2::new(rect.left() + u * rect.width(), rect.top() + v * rect.height())
        };

        for prim in &self.primitives {
            match prim {
                SvgPrimitive::Polyline { pts, closed, filled, stroked } => {
                    if pts.len() < 2 {
                        continue;
                    }
                    let screen_pts: Vec<Pos2> = pts.iter().map(|&(u, v)| to_pos(u, v)).collect();
                    if *filled && screen_pts.len() >= 3 {
                        painter.add(Shape::convex_polygon(
                            screen_pts,
                            color,
                            if *stroked { stroke } else { Stroke::NONE },
                        ));
                    } else if *stroked {
                        if *closed {
                            painter.add(Shape::closed_line(screen_pts, stroke));
                        } else {
                            painter.add(Shape::line(screen_pts, stroke));
                        }
                    }
                }
                SvgPrimitive::Circle { cx, cy, r, filled, stroked } => {
                    let center = to_pos(*cx, *cy);
                    let radius = (r * rect.width().min(rect.height())).max(0.9);
                    if *filled {
                        painter.circle_filled(center, radius, color);
                    }
                    if *stroked {
                        painter.circle_stroke(center, radius, stroke);
                    }
                }
                SvgPrimitive::Rect { x, y, w: rw, h: rh, rx, filled, stroked } => {
                    let r = Rect::from_min_max(to_pos(*x, *y), to_pos(*x + *rw, *y + *rh));
                    let cr = CornerRadius::same((rx * rect.width()).round().clamp(0.0, 12.0) as u8);
                    if *filled {
                        painter.rect_filled(r, cr, color);
                    }
                    if *stroked {
                        painter.rect_stroke(r, cr, stroke, StrokeKind::Middle);
                    }
                }
            }
        }
    }
}

fn parse_viewbox(xml: &str) -> Option<(f32, f32)> {
    let vb = attr_str(xml, "viewBox")?;
    let nums = parse_numbers(vb);
    if nums.len() >= 4 && nums[2] > 0.0 && nums[3] > 0.0 {
        Some((nums[2], nums[3]))
    } else {
        None
    }
}

fn parse_paint_flags(tag: &str) -> (bool, bool) {
    let filled = matches!(attr_str(tag, "fill"), Some(v) if v != "none");
    let stroked = !matches!(attr_str(tag, "stroke"), Some("none"));
    (filled, stroked)
}

fn attr_str<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')?;
    Some(&tag[start..start + end])
}

fn attr_f32(tag: &str, key: &str, default: f32) -> f32 {
    attr_str(tag, key)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(default)
}

fn parse_numbers(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b',') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let start = i;
        if b[i] == b'-' || b[i] == b'+' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < b.len() {
            if b[i].is_ascii_digit() {
                i += 1;
            } else if b[i] == b'.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else {
                break;
            }
        }
        if i > start
            && let Ok(v) = s[start..i].parse::<f32>()
        {
            out.push(v);
        } else {
            i += 1;
        }
    }
    out
}

// 解析标准 SVG path 的 d 指令（支持 M/L/H/V/C/S/Q/A/Z 大小写绝对与相对坐标）
fn parse_path_d(
    d: &str,
    vb_w: f32,
    vb_h: f32,
    filled: bool,
    stroked: bool,
    out: &mut Vec<SvgPrimitive>,
) {
    let b = d.as_bytes();
    let mut i = 0;
    let mut cmd = b'M';
    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    let mut sx = 0.0_f32;
    let mut sy = 0.0_f32;
    let mut last_ctrl: Option<(f32, f32)> = None;
    let mut cur: Vec<(f32, f32)> = Vec::new();

    let flush = |pts: &mut Vec<(f32, f32)>, closed: bool, out: &mut Vec<SvgPrimitive>| {
        if pts.len() >= 2 {
            out.push(SvgPrimitive::Polyline {
                pts: std::mem::take(pts),
                closed,
                filled,
                stroked,
            });
        } else {
            pts.clear();
        }
    };

    let skip_sep = |idx: &mut usize| {
        while *idx < b.len() && (b[*idx].is_ascii_whitespace() || b[*idx] == b',') {
            *idx += 1;
        }
    };

    let read_num = |idx: &mut usize| -> Option<f32> {
        skip_sep(idx);
        if *idx >= b.len() {
            return None;
        }
        let start = *idx;
        if b[*idx] == b'-' || b[*idx] == b'+' {
            *idx += 1;
        }
        let mut dot = false;
        let mut digits = false;
        while *idx < b.len() {
            if b[*idx].is_ascii_digit() {
                digits = true;
                *idx += 1;
            } else if b[*idx] == b'.' && !dot {
                dot = true;
                *idx += 1;
            } else {
                break;
            }
        }
        if !digits {
            *idx = start;
            return None;
        }
        d[start..*idx].parse::<f32>().ok()
    };

    let read_flag = |idx: &mut usize| -> Option<bool> {
        skip_sep(idx);
        if *idx < b.len() && (b[*idx] == b'0' || b[*idx] == b'1') {
            let v = b[*idx] == b'1';
            *idx += 1;
            Some(v)
        } else {
            None
        }
    };

    while i < b.len() {
        skip_sep(&mut i);
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
        }
        let rel = cmd.is_ascii_lowercase();
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (Some(x), Some(y)) = (read_num(&mut i), read_num(&mut i)) else {
                    break;
                };
                flush(&mut cur, false, out);
                cx = if rel { cx + x } else { x };
                cy = if rel { cy + y } else { y };
                sx = cx;
                sy = cy;
                cur.push((cx / vb_w, cy / vb_h));
                last_ctrl = None;
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                let (Some(x), Some(y)) = (read_num(&mut i), read_num(&mut i)) else {
                    break;
                };
                cx = if rel { cx + x } else { x };
                cy = if rel { cy + y } else { y };
                cur.push((cx / vb_w, cy / vb_h));
                last_ctrl = None;
            }
            b'H' => {
                let Some(x) = read_num(&mut i) else { break };
                cx = if rel { cx + x } else { x };
                cur.push((cx / vb_w, cy / vb_h));
                last_ctrl = None;
            }
            b'V' => {
                let Some(y) = read_num(&mut i) else { break };
                cy = if rel { cy + y } else { y };
                cur.push((cx / vb_w, cy / vb_h));
                last_ctrl = None;
            }
            b'C' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                let (p1x, p1y) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                let (p2x, p2y) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                sample_cubic((cx, cy), (p1x, p1y), (p2x, p2y), (ex, ey), vb_w, vb_h, &mut cur);
                cx = ex;
                cy = ey;
                last_ctrl = Some((p2x, p2y));
            }
            b'S' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                let (p1x, p1y) = match last_ctrl {
                    Some((lx, ly)) => (2.0 * cx - lx, 2.0 * cy - ly),
                    None => (cx, cy),
                };
                let (p2x, p2y) = if rel { (cx + x2, cy + y2) } else { (x2, y2) };
                let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                sample_cubic((cx, cy), (p1x, p1y), (p2x, p2y), (ex, ey), vb_w, vb_h, &mut cur);
                cx = ex;
                cy = ey;
                last_ctrl = Some((p2x, p2y));
            }
            b'Q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                let (qx, qy) = if rel { (cx + x1, cy + y1) } else { (x1, y1) };
                let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                for s in 1..=8 {
                    let t = s as f32 / 8.0;
                    let u = 1.0 - t;
                    let px = u * u * cx + 2.0 * u * t * qx + t * t * ex;
                    let py = u * u * cy + 2.0 * u * t * qy + t * t * ey;
                    cur.push((px / vb_w, py / vb_h));
                }
                cx = ex;
                cy = ey;
                last_ctrl = Some((qx, qy));
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(x), Some(y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_flag(&mut i),
                    read_flag(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                let (ex, ey) = if rel { (cx + x, cy + y) } else { (x, y) };
                sample_arc((cx, cy), (ex, ey), rx, ry, rot, large, sweep, vb_w, vb_h, &mut cur);
                cx = ex;
                cy = ey;
                last_ctrl = None;
            }
            b'Z' => {
                cx = sx;
                cy = sy;
                flush(&mut cur, true, out);
                last_ctrl = None;
            }
            _ => break,
        }
    }
    flush(&mut cur, false, out);
}

fn sample_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    vb_w: f32,
    vb_h: f32,
    out: &mut Vec<(f32, f32)>,
) {
    for s in 1..=10 {
        let t = s as f32 / 10.0;
        let u = 1.0 - t;
        let x = u * u * u * p0.0
            + 3.0 * u * u * t * p1.0
            + 3.0 * u * t * t * p2.0
            + t * t * t * p3.0;
        let y = u * u * u * p0.1
            + 3.0 * u * u * t * p1.1
            + 3.0 * u * t * t * p2.1
            + t * t * t * p3.1;
        out.push((x / vb_w, y / vb_h));
    }
}

// 按 W3C SVG F.6.5 规范将端点圆弧转换为中心参数化并平滑采样
#[allow(clippy::too_many_arguments)]
fn sample_arc(
    p1: (f32, f32),
    p2: (f32, f32),
    rx_in: f32,
    ry_in: f32,
    rot_deg: f32,
    large_arc: bool,
    sweep: bool,
    vb_w: f32,
    vb_h: f32,
    out: &mut Vec<(f32, f32)>,
) {
    let (mut rx, mut ry) = (rx_in.abs(), ry_in.abs());
    if rx < 1e-4 || ry < 1e-4 || ((p1.0 - p2.0).abs() < 1e-4 && (p1.1 - p2.1).abs() < 1e-4) {
        out.push((p2.0 / vb_w, p2.1 / vb_h));
        return;
    }
    let phi = rot_deg.to_radians();
    let (sin_p, cos_p) = phi.sin_cos();
    let dx2 = (p1.0 - p2.0) * 0.5;
    let dy2 = (p1.1 - p2.1) * 0.5;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-6);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    let cx = cos_p * cxp - sin_p * cyp + (p1.0 + p2.0) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (p1.1 + p2.1) * 0.5;

    let vec_angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-6);
        let a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = vec_angle(1.0, 0.0, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f32::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f32::consts::TAU;
    }

    let steps = ((dtheta.abs() / (std::f32::consts::PI / 10.0)).ceil() as usize).clamp(4, 24);
    for s in 1..=steps {
        let t = theta1 + dtheta * (s as f32 / steps as f32);
        let (st, ct) = t.sin_cos();
        let x = cos_p * rx * ct - sin_p * ry * st + cx;
        let y = sin_p * rx * ct + cos_p * ry * st + cy;
        out.push((x / vb_w, y / vb_h));
    }
}
