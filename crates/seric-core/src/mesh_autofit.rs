// 贴图 Alpha 描边、圆形扩补与约束 Delaunay 自动构网（替代锯齿方块网格）

use crate::math::{Affine2D, Vec2, cross2};
use crate::mesh_ops::region_to_mesh;
use crate::mesh_pen::{ContourUvSource, build_mesh_from_contour_with_margins};
use crate::model::{MeshAttachment, RegionAttachment};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

const MAX_TRACE_GRID: usize = 192;

// 自动轮廓构网详细参数（支持独立控制内部点密度、外边缘扩补距离、内边缘安全距离、轮廓点距与透明阈值）
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoMeshSettings {
    // 内部点密度（0.0 = 仅外轮廓无内部布点，0.1..=3.0 越大内部三角越密）
    pub interior_density: f32,
    // 外边缘扩补距离（像素：沿 Alpha 轮廓向外扩张的安全边距，0 表示紧贴不透明像素）
    pub outer_margin_px: f32,
    // 内边缘安全距离（像素：内部布点距外轮廓边缘保留的最小距离）
    pub inner_margin_px: f32,
    // 外轮廓点距（像素：控制轮廓简化精度与边缘细分最大步长）
    pub contour_spacing_px: f32,
    // Alpha 不透明判定阈值（1..=250）
    pub alpha_threshold: u8,
}

impl Default for AutoMeshSettings {
    fn default() -> Self {
        Self::standard()
    }
}

impl AutoMeshSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn low_poly() -> Self {
        Self {
            interior_density: 0.35,
            outer_margin_px: 4.0,
            inner_margin_px: 14.0,
            contour_spacing_px: 34.0,
            alpha_threshold: 12,
        }
    }

    pub fn standard() -> Self {
        Self {
            interior_density: 1.0,
            outer_margin_px: 4.0,
            inner_margin_px: 8.0,
            contour_spacing_px: 20.0,
            alpha_threshold: 8,
        }
    }

    pub fn detailed() -> Self {
        Self {
            interior_density: 1.8,
            outer_margin_px: 3.0,
            inner_margin_px: 5.0,
            contour_spacing_px: 11.0,
            alpha_threshold: 8,
        }
    }

    // 兼容旧列×行入口：由行列规模映射出等价自动构网参数
    pub fn from_grid_dims(cols: usize, rows: usize, alpha_threshold: u8) -> Self {
        let density_n = ((cols.clamp(2, 24) + rows.clamp(2, 24)) as f32 * 0.5).clamp(2.0, 24.0);
        let interior_density = ((density_n - 1.5) / 4.2).clamp(0.35, 3.0);
        let contour_spacing_px = (110.0 / density_n).clamp(8.0, 48.0);
        Self {
            interior_density,
            outer_margin_px: 4.0,
            inner_margin_px: (contour_spacing_px * 0.42).clamp(4.0, 18.0),
            contour_spacing_px,
            alpha_threshold: alpha_threshold.max(1),
        }
    }
}

// 依据贴图 Alpha 通道执行轮廓描边、圆形扩补、多边形简化与内部 Delaunay 三角化（旧行列入口）
#[allow(clippy::too_many_arguments)]
pub(crate) fn trace_region_to_mesh(
    region: &RegionAttachment,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    cols: usize,
    rows: usize,
    alpha_threshold: u8,
) -> MeshAttachment {
    trace_region_to_mesh_with_settings(
        region,
        img_w,
        img_h,
        rgba,
        AutoMeshSettings::from_grid_dims(cols, rows, alpha_threshold),
    )
}

// 按详细自动网格参数生成贴合贴图 Alpha 轮廓的约束 Delaunay 网格
pub(crate) fn trace_region_to_mesh_with_settings(
    region: &RegionAttachment,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    settings: AutoMeshSettings,
) -> MeshAttachment {
    let fallback_n = (2.0 + settings.interior_density.clamp(0.0, 3.0) * 3.0).round() as usize;
    if img_w == 0 || img_h == 0 || rgba.len() < (img_w as usize * img_h as usize * 4) {
        return region_to_mesh(region, fallback_n, fallback_n);
    }
    let alpha_threshold = settings.alpha_threshold.max(1);
    let Some(mask) = build_alpha_mask(region.uv, img_w, img_h, rgba, alpha_threshold) else {
        return region_to_mesh(region, fallback_n, fallback_n);
    };

    // 将外边缘像素距离换算为掩码格数，执行圆形扩补（0 像素则紧贴原轮廓不扩补）
    let cell_px = (region.width / mask.gw as f32)
        .max(region.height / mask.gh as f32)
        .max(0.25);
    let outer_px = settings.outer_margin_px.clamp(0.0, 32.0);
    let pad_cells = if outer_px <= 0.1 {
        0
    } else {
        (outer_px / cell_px).round().clamp(1.0, 22.0) as i32
    };
    let margin = (pad_cells + 2) as usize;
    let fw = mask.gw + 2 * margin;
    let fh = mask.gh + 2 * margin;

    let dilated = dilate_chamfer_disk(&mask.raw, mask.gw, mask.gh, margin, pad_cells);
    let filled = fill_interior_holes(&dilated, fw, fh);
    let loops = extract_marching_squares_loops(&filled, fw, fh);
    if loops.is_empty() {
        return region_to_mesh(region, fallback_n, fallback_n);
    }

    let att_mat = Affine2D::from_trs(region.x, region.y, region.rotation, 1.0, 1.0);
    let half_w = region.width * 0.5;
    let half_h = region.height * 0.5;
    let total_span_w = ((mask.max_gx - mask.min_gx + 1) as f32 / mask.gw as f32) * region.width;
    let total_span_h = ((mask.max_gy - mask.min_gy + 1) as f32 / mask.gh as f32) * region.height;
    let total_span = total_span_w.max(total_span_h).max(4.0);
    let base_density = settings.interior_density.clamp(0.0, 3.0);
    let spacing_px = settings.contour_spacing_px.clamp(4.0, 96.0);
    let inner_margin = settings.inner_margin_px.clamp(0.0, 64.0);

    let mut merged = MeshAttachment {
        name: region.name.clone(),
        vertices: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        weights: Vec::new(),
        color: region.color,
        texture_id: region.texture_id,
        parent_mesh: None,
    };

    for raw_loop in loops {
        if raw_loop.len() < 4 {
            continue;
        }
        // 将双倍格点坐标映射回图元局部矩形并钳制在区域内，防止图集采样越界
        let local_raw: Vec<Vec2> = raw_loop
            .iter()
            .map(|&(hx, hy)| {
                let gx = hx as f32 * 0.5 - margin as f32 + 0.5;
                let gy = hy as f32 * 0.5 - margin as f32 + 0.5;
                let fx = (gx / mask.gw as f32).clamp(0.0, 1.0);
                let fy = (gy / mask.gh as f32).clamp(0.0, 1.0);
                Vec2::new((fx - 0.5) * region.width, (0.5 - fy) * region.height)
            })
            .collect();

        let area2 = signed_area2(&local_raw);
        if area2.abs() < 1.0 {
            continue;
        }
        let mut ccw = local_raw;
        if area2 < 0.0 {
            ccw.reverse();
        }

        let (min_x, min_y, max_x, max_y) = bounds_of(&ccw);
        let loop_span = (max_x - min_x).max(max_y - min_y).max(2.0);
        let eps = (spacing_px * 0.13).clamp(0.75, (loop_span * 0.08).max(1.2));
        let simplified = simplify_closed_rdp(&ccw, eps);
        let simplified = cleanup_ring(&simplified, (spacing_px * 0.22).max(0.8));
        if simplified.len() < 3 {
            continue;
        }

        // 外扩距离大于 0 时再补偿折线弦高，避免弧形边缘被裁切；外扩为 0 时保持紧贴
        let chord_outset = if outer_px > 0.1 {
            (eps * 0.65).min(outer_px * 0.5 + 1.5)
        } else {
            0.0
        };
        let outset = if chord_outset > 0.05 {
            outset_ring_safe(&simplified, chord_outset, half_w, half_h)
        } else {
            simplified
        };
        let contour_world: Vec<Vec2> = outset.iter().map(|&p| att_mat.transform_point(p)).collect();
        let rel_scale = (loop_span / total_span).clamp(0.15, 1.0);
        let island_density = if base_density <= 0.01 || loop_span < total_span * 0.12 {
            0.0
        } else {
            base_density * rel_scale
        };

        let built = build_mesh_from_contour_with_margins(
            &contour_world,
            &[],
            island_density,
            Some(inner_margin),
            Some(spacing_px),
            ContourUvSource::Region(region),
            region.name.clone(),
            region.color,
            region.texture_id,
        )
        .or_else(|_| {
            // 极端窄缝退化时退回该连通块的凸包轮廓，保证绝不丢像素且无方块锯齿
            let hull = convex_hull_ccw(&ccw);
            let hull_world: Vec<Vec2> = hull.iter().map(|&p| att_mat.transform_point(p)).collect();
            build_mesh_from_contour_with_margins(
                &hull_world,
                &[],
                island_density * 0.5,
                Some(inner_margin),
                Some(spacing_px),
                ContourUvSource::Region(region),
                region.name.clone(),
                region.color,
                region.texture_id,
            )
        });

        if let Ok(part) = built {
            let base = merged.vertices.len() as u32;
            merged.vertices.extend(part.vertices);
            merged.uvs.extend(part.uvs);
            merged.indices.extend(part.indices.into_iter().map(|i| i + base));
        }
    }

    if merged.indices.len() < 3 {
        return region_to_mesh(region, fallback_n, fallback_n);
    }
    merged
}

struct AlphaMask {
    gw: usize,
    gh: usize,
    raw: Vec<bool>,
    min_gx: usize,
    max_gx: usize,
    min_gy: usize,
    max_gy: usize,
}

// 将区域 UV 内的不透明像素保守降采样到工作掩码（任意覆盖像素不透明即标为前景）
fn build_alpha_mask(
    uv: [f32; 4],
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    threshold: u8,
) -> Option<AlphaMask> {
    let [u0, v0, u1, v1] = uv;
    let du = u1 - u0;
    let dv = v1 - v0;
    if du.abs() < 1e-6 || dv.abs() < 1e-6 {
        return None;
    }

    let sub_w_f = (du.abs() * img_w as f32).max(1.0);
    let sub_h_f = (dv.abs() * img_h as f32).max(1.0);
    let scale = (sub_w_f.max(sub_h_f) / MAX_TRACE_GRID as f32).max(1.0);
    let gw = (sub_w_f / scale).ceil().clamp(4.0, MAX_TRACE_GRID as f32) as usize;
    let gh = (sub_h_f / scale).ceil().clamp(4.0, MAX_TRACE_GRID as f32) as usize;

    let x0 = ((u0.min(u1) * img_w as f32).floor() as i32).clamp(0, img_w as i32 - 1) as u32;
    let x1 = ((u0.max(u1) * img_w as f32).ceil() as i32).clamp(1, img_w as i32) as u32;
    let y0 = ((v0.min(v1) * img_h as f32).floor() as i32).clamp(0, img_h as i32 - 1) as u32;
    let y1 = ((v0.max(v1) * img_h as f32).ceil() as i32).clamp(1, img_h as i32) as u32;

    let mut raw = vec![false; gw * gh];
    let (mut min_gx, mut max_gx) = (gw, 0usize);
    let (mut min_gy, mut max_gy) = (gh, 0usize);
    let mut found = false;

    for py in y0..y1 {
        let row = py as usize * img_w as usize * 4;
        let fy = ((py as f32 + 0.5) / img_h as f32 - v0) / dv;
        let gy = ((fy * gh as f32).floor() as isize).clamp(0, gh as isize - 1) as usize;
        for px in x0..x1 {
            if rgba[row + px as usize * 4 + 3] > threshold {
                let fx = ((px as f32 + 0.5) / img_w as f32 - u0) / du;
                let gx = ((fx * gw as f32).floor() as isize).clamp(0, gw as isize - 1) as usize;
                raw[gy * gw + gx] = true;
                found = true;
                min_gx = min_gx.min(gx);
                max_gx = max_gx.max(gx);
                min_gy = min_gy.min(gy);
                max_gy = max_gy.max(gy);
            }
        }
    }

    found.then_some(AlphaMask {
        gw,
        gh,
        raw,
        min_gx,
        max_gx,
        min_gy,
        max_gy,
    })
}

// 两遍 3-4 Chamfer 距离变换实现圆形均匀外扩（无直角方块角点）
fn dilate_chamfer_disk(
    raw: &[bool],
    gw: usize,
    gh: usize,
    margin: usize,
    pad_cells: i32,
) -> Vec<bool> {
    let fw = gw + 2 * margin;
    let fh = gh + 2 * margin;
    let inf = (fw + fh) as i32 * 4 + 16;
    let mut dist = vec![inf; fw * fh];
    for gy in 0..gh {
        for gx in 0..gw {
            if raw[gy * gw + gx] {
                dist[(gy + margin) * fw + (gx + margin)] = 0;
            }
        }
    }
    for y in 0..fh {
        for x in 0..fw {
            let idx = y * fw + x;
            let mut d = dist[idx];
            if x > 0 {
                d = d.min(dist[idx - 1] + 3);
            }
            if y > 0 {
                let up = idx - fw;
                d = d.min(dist[up] + 3);
                if x > 0 {
                    d = d.min(dist[up - 1] + 4);
                }
                if x + 1 < fw {
                    d = d.min(dist[up + 1] + 4);
                }
            }
            dist[idx] = d;
        }
    }
    for y in (0..fh).rev() {
        for x in (0..fw).rev() {
            let idx = y * fw + x;
            let mut d = dist[idx];
            if x + 1 < fw {
                d = d.min(dist[idx + 1] + 3);
            }
            if y + 1 < fh {
                let dn = idx + fw;
                d = d.min(dist[dn] + 3);
                if x > 0 {
                    d = d.min(dist[dn - 1] + 4);
                }
                if x + 1 < fw {
                    d = d.min(dist[dn + 1] + 4);
                }
            }
            dist[idx] = d;
        }
    }
    let limit = pad_cells * 3;
    dist.into_iter().map(|d| d <= limit).collect()
}

// 从透明外框泛洪填充外部背景，封闭内部碎孔并保留所有外部凹槽轮廓
fn fill_interior_holes(mask: &[bool], fw: usize, fh: usize) -> Vec<bool> {
    let mut outside = vec![false; fw * fh];
    let mut queue = VecDeque::new();
    if !mask[0] {
        outside[0] = true;
        queue.push_back((0usize, 0usize));
    }
    while let Some((x, y)) = queue.pop_front() {
        let neighbors = [
            (x > 0).then(|| (x - 1, y)),
            (x + 1 < fw).then(|| (x + 1, y)),
            (y > 0).then(|| (x, y - 1)),
            (y + 1 < fh).then(|| (x, y + 1)),
        ];
        for (nx, ny) in neighbors.into_iter().flatten() {
            let ni = ny * fw + nx;
            if !outside[ni] && !mask[ni] {
                outside[ni] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    outside.into_iter().map(|is_out| !is_out).collect()
}

// 对无孔二值掩码运行 Marching Squares 提取所有互不自交的闭合外轮廓环
fn extract_marching_squares_loops(filled: &[bool], fw: usize, fh: usize) -> Vec<Vec<(i32, i32)>> {
    let mut next_edge: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
    for y in 0..fh.saturating_sub(1) {
        let r0 = y * fw;
        let r1 = (y + 1) * fw;
        for x in 0..fw.saturating_sub(1) {
            let code = (filled[r0 + x] as u8)
                | ((filled[r0 + x + 1] as u8) << 1)
                | ((filled[r1 + x + 1] as u8) << 2)
                | ((filled[r1 + x] as u8) << 3);
            if code == 0 || code == 15 {
                continue;
            }
            let xi = x as i32;
            let yi = y as i32;
            let top = (2 * xi + 1, 2 * yi);
            let right = (2 * xi + 2, 2 * yi + 1);
            let bottom = (2 * xi + 1, 2 * yi + 2);
            let left = (2 * xi, 2 * yi + 1);
            match code {
                1 => { next_edge.insert(top, left); }
                2 => { next_edge.insert(right, top); }
                3 => { next_edge.insert(right, left); }
                4 => { next_edge.insert(bottom, right); }
                5 => {
                    next_edge.insert(top, left);
                    next_edge.insert(bottom, right);
                }
                6 => { next_edge.insert(bottom, top); }
                7 => { next_edge.insert(bottom, left); }
                8 => { next_edge.insert(left, bottom); }
                9 => { next_edge.insert(top, bottom); }
                10 => {
                    next_edge.insert(right, top);
                    next_edge.insert(left, bottom);
                }
                11 => { next_edge.insert(right, bottom); }
                12 => { next_edge.insert(left, right); }
                13 => { next_edge.insert(top, right); }
                14 => { next_edge.insert(left, top); }
                _ => {}
            }
        }
    }

    let mut loops = Vec::new();
    while let Some(&start) = next_edge.keys().next() {
        let mut ring = Vec::new();
        let mut cur = start;
        while let Some(nxt) = next_edge.remove(&cur) {
            ring.push(cur);
            cur = nxt;
            if cur == start {
                break;
            }
        }
        if ring.len() >= 4 {
            loops.push(ring);
        }
    }
    loops
}

// 闭合环 Douglas-Peucker 简化（按环上最远点对切分为两段独立保形简化）
fn simplify_closed_rdp(ring: &[Vec2], eps: f32) -> Vec<Vec2> {
    let n = ring.len();
    if n <= 4 {
        return ring.to_vec();
    }
    let mut a = 0usize;
    let mut best_d = -1.0_f32;
    for (i, &p) in ring.iter().enumerate() {
        let d = dist_sq(ring[0], p);
        if d > best_d {
            best_d = d;
            a = i;
        }
    }
    let mut b = a;
    best_d = -1.0;
    for (i, &p) in ring.iter().enumerate() {
        let d = dist_sq(ring[a], p);
        if d > best_d {
            best_d = d;
            b = i;
        }
    }
    if a == b {
        return ring.to_vec();
    }
    let mut arc1 = Vec::new();
    let mut i = a;
    loop {
        arc1.push(ring[i]);
        if i == b {
            break;
        }
        i = (i + 1) % n;
    }
    let mut arc2 = Vec::new();
    i = b;
    loop {
        arc2.push(ring[i]);
        if i == a {
            break;
        }
        i = (i + 1) % n;
    }
    let s1 = rdp_open(&arc1, eps * eps);
    let s2 = rdp_open(&arc2, eps * eps);
    let mut out = Vec::with_capacity(s1.len() + s2.len());
    out.extend_from_slice(&s1[..s1.len().saturating_sub(1)]);
    out.extend_from_slice(&s2[..s2.len().saturating_sub(1)]);
    out
}

fn rdp_open(pts: &[Vec2], eps_sq: f32) -> Vec<Vec2> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((lo, hi)) = stack.pop() {
        if hi <= lo + 1 {
            continue;
        }
        let a = pts[lo];
        let b = pts[hi];
        let mut far_idx = None;
        let mut max_d2 = eps_sq;
        for (i, &p) in pts.iter().enumerate().take(hi).skip(lo + 1) {
            let d2 = point_segment_dist_sq(p, a, b);
            if d2 > max_d2 {
                max_d2 = d2;
                far_idx = Some(i);
            }
        }
        if let Some(mid) = far_idx {
            keep[mid] = true;
            stack.push((lo, mid));
            stack.push((mid, hi));
        }
    }
    pts.iter()
        .zip(keep)
        .filter_map(|(&p, k)| k.then_some(p))
        .collect()
}

// 去除过短邻边与近似共线冗余点
fn cleanup_ring(ring: &[Vec2], min_edge: f32) -> Vec<Vec2> {
    let min_sq = min_edge * min_edge;
    let mut pts: Vec<Vec2> = Vec::with_capacity(ring.len());
    for &p in ring {
        if pts.last().is_none_or(|&q| dist_sq(p, q) >= min_sq) {
            pts.push(p);
        }
    }
    while pts.len() > 3 && dist_sq(pts[0], *pts.last().unwrap()) < min_sq {
        pts.pop();
    }
    let mut changed = true;
    while changed && pts.len() > 3 {
        changed = false;
        let mut next = Vec::with_capacity(pts.len());
        let n = pts.len();
        for i in 0..n {
            let prev = pts[(i + n - 1) % n];
            let cur = pts[i];
            let nxt = pts[(i + 1) % n];
            let l1 = dist_sq(prev, cur).sqrt();
            let l2 = dist_sq(cur, nxt).sqrt();
            let area = cross2(prev, cur, nxt).abs();
            if l1 * l2 > 1e-4 && area / (l1 * l2) < 0.03 {
                changed = true;
            } else {
                next.push(cur);
            }
        }
        if next.len() >= 3 {
            pts = next;
        } else {
            break;
        }
    }
    pts
}

// 沿 CCW 轮廓外法线做安全外扩（限制斜接尖角长度并检测自交回退，同时钳制在图元 UV 边界内）
fn outset_ring_safe(ring: &[Vec2], amount: f32, half_w: f32, half_h: f32) -> Vec<Vec2> {
    let n = ring.len();
    if n < 3 || amount <= 1e-3 {
        return ring.to_vec();
    }
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        let ex = b.x - a.x;
        let ey = b.y - a.y;
        let len = (ex * ex + ey * ey).sqrt().max(1e-5);
        normals.push(Vec2::new(ey / len, -ex / len));
    }
    for factor in [1.0_f32, 0.5, 0.25] {
        let d = amount * factor;
        let mut candidate = Vec::with_capacity(n);
        for i in 0..n {
            let n_prev = normals[(i + n - 1) % n];
            let n_next = normals[i];
            let bx = n_prev.x + n_next.x;
            let by = n_prev.y + n_next.y;
            let blen = (bx * bx + by * by).sqrt();
            let offset = if blen > 1e-4 {
                let ux = bx / blen;
                let uy = by / blen;
                let cos_half = (ux * n_prev.x + uy * n_prev.y).max(0.55);
                let miter = (d / cos_half).min(d * 1.6);
                Vec2::new(ux * miter, uy * miter)
            } else {
                Vec2::new(n_next.x * d, n_next.y * d)
            };
            let px = (ring[i].x + offset.x).clamp(-half_w, half_w);
            let py = (ring[i].y + offset.y).clamp(-half_h, half_h);
            candidate.push(Vec2::new(px, py));
        }
        if signed_area2(&candidate) > 1.0 && !ring_self_intersects(&candidate) {
            return candidate;
        }
    }
    ring.to_vec()
}

fn ring_self_intersects(ring: &[Vec2]) -> bool {
    let n = ring.len();
    if n < 4 {
        return false;
    }
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let c = ring[j];
            let d = ring[(j + 1) % n];
            if segments_intersect_strict(a, b, c, d) {
                return true;
            }
        }
    }
    false
}

fn segments_intersect_strict(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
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
    t > 1e-4 && t < 1.0 - 1e-4 && u > 1e-4 && u < 1.0 - 1e-4
}

fn convex_hull_ccw(pts: &[Vec2]) -> Vec<Vec2> {
    let mut sorted = pts.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    sorted.dedup_by(|a, b| dist_sq(*a, *b) < 1e-4);
    if sorted.len() <= 3 {
        return sorted;
    }
    let mut lower: Vec<Vec2> = Vec::new();
    for &p in &sorted {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Vec2> = Vec::new();
    for &p in sorted.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn signed_area2(ring: &[Vec2]) -> f32 {
    let n = ring.len();
    let mut sum = 0.0_f32;
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        sum += a.x * b.y - b.x * a.y;
    }
    sum
}

fn bounds_of(pts: &[Vec2]) -> (f32, f32, f32, f32) {
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for &p in pts {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    (min_x, min_y, max_x, max_y)
}

#[inline]
fn dist_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

fn point_segment_dist_sq(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len_sq = abx * abx + aby * aby;
    if len_sq < 1e-8 {
        return dist_sq(p, a);
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len_sq).clamp(0.0, 1.0);
    let proj = Vec2::new(a.x + abx * t, a.y + aby * t);
    dist_sq(p, proj)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Color, barycentric_2d};

    fn point_covered_by_mesh(mesh: &MeshAttachment, p: Vec2) -> bool {
        for tri in mesh.indices.chunks_exact(3) {
            let a = mesh.vertices[tri[0] as usize];
            let b = mesh.vertices[tri[1] as usize];
            let c = mesh.vertices[tri[2] as usize];
            if let Some(w) = barycentric_2d(p, a, b, c)
                && w[0] >= -1e-3
                && w[1] >= -1e-3
                && w[2] >= -1e-3
            {
                return true;
            }
        }
        false
    }

    #[test]
    fn trace_outset_covers_concave_l_shape_without_filling_bay() {
        let reg = RegionAttachment {
            name: "l_shape".to_string(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 128.0,
            height: 128.0,
            color: Color::WHITE,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        };
        let mut rgba = vec![0u8; 128 * 128 * 4];
        for y in 16..112 {
            for x in 16..112 {
                // 左侧竖条 + 底部横条形成凹 L 形，右上角 (56..112, 16..72) 为透明凹槽
                if x < 48 || y >= 80 {
                    rgba[(y * 128 + x) * 4 + 3] = 255;
                }
            }
        }
        let mesh = trace_region_to_mesh(&reg, 128, 128, &rgba, 4, 4, 8);
        assert!(mesh.indices.len() >= 12);
        // 所有有效不透明内部采样点必须被扩补后的轮廓完整包住
        for &(px, py) in &[(20.0, 20.0), (44.0, 20.0), (20.0, 108.0), (108.0, 108.0), (108.0, 84.0)] {
            let pt = Vec2::new(px - 64.0, 64.0 - py);
            assert!(point_covered_by_mesh(&mesh, pt), "不透明点 ({px},{py}) 未被覆盖");
        }
        // 右上大面积透明凹槽不应被填成矩形
        let empty_bay = Vec2::new(96.0 - 64.0, 64.0 - 32.0);
        assert!(!point_covered_by_mesh(&mesh, empty_bay));
        // UV 必须严格落在 [0, 1] 边界内
        assert!(mesh.uvs.iter().all(|uv| uv.x >= -1e-4 && uv.x <= 1.0001 && uv.y >= -1e-4 && uv.y <= 1.0001));
    }

    #[test]
    fn trace_two_disconnected_islands_covers_both_and_keeps_gap() {
        let reg = RegionAttachment {
            name: "islands".to_string(),
            x: 10.0,
            y: -5.0,
            rotation: 15.0,
            width: 128.0,
            height: 128.0,
            color: Color::WHITE,
            texture_id: 0,
            uv: [0.1, 0.2, 0.9, 0.8],
            sequence: None,
        };
        let mut rgba = vec![0u8; 128 * 128 * 4];
        // 在 UV 子区域内的左右两侧各画一个圆岛
        for y in 40..88 {
            for x in 24..104 {
                let d1 = (x as f32 - 36.0).hypot(y as f32 - 64.0);
                let d2 = (x as f32 - 92.0).hypot(y as f32 - 64.0);
                if d1 <= 10.0 || d2 <= 10.0 {
                    rgba[(y * 128 + x) * 4 + 3] = 255;
                }
            }
        }
        let mesh = trace_region_to_mesh(&reg, 128, 128, &rgba, 4, 4, 8);
        let att_mat = Affine2D::from_trs(reg.x, reg.y, reg.rotation, 1.0, 1.0);
        let to_world = |px: f32, py: f32| {
            let fx = ((px / 128.0) - 0.1) / 0.8;
            let fy = ((py / 128.0) - 0.2) / 0.6;
            att_mat.transform_point(Vec2::new((fx - 0.5) * reg.width, (0.5 - fy) * reg.height))
        };
        assert!(point_covered_by_mesh(&mesh, to_world(36.0, 64.0)));
        assert!(point_covered_by_mesh(&mesh, to_world(92.0, 64.0)));
        assert!(!point_covered_by_mesh(&mesh, to_world(64.0, 64.0)));
        assert!(mesh.uvs.iter().all(|uv| uv.x >= 0.0999 && uv.x <= 0.9001 && uv.y >= 0.1999 && uv.y <= 0.8001));
    }

    #[test]
    fn auto_mesh_settings_control_density_outer_inner_and_contour_spacing() {
        let reg = RegionAttachment {
            name: "disc".to_string(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 160.0,
            height: 160.0,
            color: Color::WHITE,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        };
        let mut rgba = vec![0u8; 160 * 160 * 4];
        for y in 0..160 {
            for x in 0..160 {
                let d = (x as f32 - 80.0).hypot(y as f32 - 80.0);
                if d <= 52.0 {
                    rgba[(y * 160 + x) * 4 + 3] = 255;
                }
            }
        }

        let no_inner = trace_region_to_mesh_with_settings(
            &reg,
            160,
            160,
            &rgba,
            AutoMeshSettings {
                interior_density: 0.0,
                outer_margin_px: 2.0,
                inner_margin_px: 8.0,
                contour_spacing_px: 22.0,
                alpha_threshold: 8,
            },
        );
        let dense_inner = trace_region_to_mesh_with_settings(
            &reg,
            160,
            160,
            &rgba,
            AutoMeshSettings {
                interior_density: 1.6,
                outer_margin_px: 2.0,
                inner_margin_px: 8.0,
                contour_spacing_px: 22.0,
                alpha_threshold: 8,
            },
        );
        assert!(dense_inner.vertices.len() > no_inner.vertices.len());

        let tight_outer = trace_region_to_mesh_with_settings(
            &reg,
            160,
            160,
            &rgba,
            AutoMeshSettings {
                interior_density: 0.0,
                outer_margin_px: 0.0,
                inner_margin_px: 8.0,
                contour_spacing_px: 18.0,
                alpha_threshold: 8,
            },
        );
        let wide_outer = trace_region_to_mesh_with_settings(
            &reg,
            160,
            160,
            &rgba,
            AutoMeshSettings {
                interior_density: 0.0,
                outer_margin_px: 12.0,
                inner_margin_px: 8.0,
                contour_spacing_px: 18.0,
                alpha_threshold: 8,
            },
        );
        let max_r = |m: &MeshAttachment| {
            m.vertices
                .iter()
                .map(|v| v.x.hypot(v.y))
                .fold(0.0_f32, f32::max)
        };
        assert!(max_r(&wide_outer) > max_r(&tight_outer) + 6.0);

        let large_inner_margin = trace_region_to_mesh_with_settings(
            &reg,
            160,
            160,
            &rgba,
            AutoMeshSettings {
                interior_density: 1.4,
                outer_margin_px: 2.0,
                inner_margin_px: 28.0,
                contour_spacing_px: 18.0,
                alpha_threshold: 8,
            },
        );
        let small_inner_margin = trace_region_to_mesh_with_settings(
            &reg,
            160,
            160,
            &rgba,
            AutoMeshSettings {
                interior_density: 1.4,
                outer_margin_px: 2.0,
                inner_margin_px: 4.0,
                contour_spacing_px: 18.0,
                alpha_threshold: 8,
            },
        );
        assert!(small_inner_margin.vertices.len() > large_inner_margin.vertices.len());
    }
}
