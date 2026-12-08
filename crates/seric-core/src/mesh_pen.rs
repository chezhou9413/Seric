// 钢笔描边自动构网（耳切 + 内部布点 + 约束 Delaunay 翻边）、钢笔折线细分与控制点晶格变形

use crate::math::{Affine2D, Color, Vec2, barycentric_2d, cross2};
use crate::mesh_ops::{insert_point_in_triangle, split_mesh_edge};
use crate::model::{MeshAttachment, RegionAttachment};
use std::collections::{HashMap, HashSet};

// 轮廓构网时的 UV 映射来源（原始矩形附件或既有网格）
pub enum ContourUvSource<'a> {
    Region(&'a RegionAttachment),
    Mesh(&'a MeshAttachment),
}

// 控制点晶格变形笼（支持 2×2 / 3×3 / 4×4 等控制点网格双线性插值拉伸与弯曲）
#[derive(Debug, Clone)]
pub struct LatticeCage {
    pub slot_idx: usize,
    // 单元格列数与行数（控制点数为 (cols + 1) * (rows + 1)）
    pub cols: usize,
    pub rows: usize,
    // 行优先排列的世界坐标控制点：idx = r * (cols + 1) + c
    pub points: Vec<Vec2>,
    // 绑定顶点及其在晶格内的归一化坐标 (vert_idx, u, v)
    pub bindings: Vec<(usize, f32, f32)>,
}

impl LatticeCage {
    // 根据目标顶点的当前世界坐标包围盒构建正交晶格控制笼
    pub fn from_world_points(
        slot_idx: usize,
        cols: usize,
        rows: usize,
        vert_indices: &[usize],
        world_pts: &[Vec2],
    ) -> Option<Self> {
        let cols = cols.clamp(1, 6);
        let rows = rows.clamp(1, 6);
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut valid_verts = Vec::with_capacity(vert_indices.len());
        for &vi in vert_indices {
            if let Some(&p) = world_pts.get(vi) {
                min_x = min_x.min(p.x);
                max_x = max_x.max(p.x);
                min_y = min_y.min(p.y);
                max_y = max_y.max(p.y);
                valid_verts.push(vi);
            }
        }
        if valid_verts.is_empty() || !min_x.is_finite() {
            return None;
        }
        let raw_w = (max_x - min_x).max(2.0);
        let raw_h = (max_y - min_y).max(2.0);
        let pad_x = (raw_w * 0.04).max(3.0);
        let pad_y = (raw_h * 0.04).max(3.0);
        min_x -= pad_x;
        max_x += pad_x;
        min_y -= pad_y;
        max_y += pad_y;
        let w = (max_x - min_x).max(1.0);
        let h = (max_y - min_y).max(1.0);

        let mut points = Vec::with_capacity((cols + 1) * (rows + 1));
        for r in 0..=rows {
            let fy = r as f32 / rows as f32;
            let y = min_y + h * fy;
            for c in 0..=cols {
                let fx = c as f32 / cols as f32;
                let x = min_x + w * fx;
                points.push(Vec2::new(x, y));
            }
        }
        let bindings = valid_verts
            .into_iter()
            .map(|vi| {
                let p = world_pts[vi];
                let u = ((p.x - min_x) / w).clamp(0.0, 1.0);
                let v = ((p.y - min_y) / h).clamp(0.0, 1.0);
                (vi, u, v)
            })
            .collect();

        Some(Self {
            slot_idx,
            cols,
            rows,
            points,
            bindings,
        })
    }

    // 计算归一化坐标 (u, v) 经当前晶格控制点变形后的世界位置
    pub fn eval_uv(&self, u: f32, v: f32) -> Vec2 {
        let stride = self.cols + 1;
        let gx = (u.clamp(0.0, 1.0) * self.cols as f32).min(self.cols as f32);
        let gy = (v.clamp(0.0, 1.0) * self.rows as f32).min(self.rows as f32);
        let c0 = (gx.floor() as usize).min(self.cols - 1);
        let r0 = (gy.floor() as usize).min(self.rows - 1);
        let tx = (gx - c0 as f32).clamp(0.0, 1.0);
        let ty = (gy - r0 as f32).clamp(0.0, 1.0);

        let p00 = self.points[r0 * stride + c0];
        let p10 = self.points[r0 * stride + c0 + 1];
        let p01 = self.points[(r0 + 1) * stride + c0];
        let p11 = self.points[(r0 + 1) * stride + c0 + 1];
        let bot = p00.lerp(p10, tx);
        let top = p01.lerp(p11, tx);
        bot.lerp(top, ty)
    }

    // 批量求值全部绑定顶点的目标世界位置
    #[cfg(test)]
    pub fn evaluate_all(&self) -> Vec<(usize, Vec2)> {
        self.bindings
            .iter()
            .map(|&(vi, u, v)| (vi, self.eval_uv(u, v)))
            .collect()
    }
}

// 自由控制点 / 操控钉平滑变形求解（多点归一化反距离权重：未拖动点自然锚定原地，拖动点平滑拉伸弯曲）
pub fn evaluate_control_pins_deformation(
    mesh_world: &[Vec2],
    pin_world: &[Vec2],
    pin_deltas: &[Vec2],
    pin_radii: &[f32],
) -> Vec<(usize, Vec2)> {
    let m = pin_world.len().min(pin_deltas.len()).min(pin_radii.len());
    if mesh_world.is_empty() || m == 0 {
        return Vec::new();
    }
    let (min_x, min_y, max_x, max_y) = polygon_bounds(mesh_world);
    let span = (max_x - min_x).max(max_y - min_y).max(8.0);
    let eps = (span * 0.03).max(1.5);
    let eps_sq = eps * eps;
    let mut out = Vec::with_capacity(mesh_world.len());

    if m == 1 {
        let p0 = pin_world[0];
        let d0 = pin_deltas[0];
        if d0.x.abs() + d0.y.abs() < 1e-6 {
            return out;
        }
        let r = if pin_radii[0] > 1.0 { pin_radii[0] } else { span * 0.9 };
        let r_sq = r * r;
        for (vi, &v) in mesh_world.iter().enumerate() {
            let d2 = dist_sq(v, p0);
            if d2 < r_sq {
                let t = (d2.sqrt() / r).clamp(0.0, 1.0);
                let k = 1.0 - t * t;
                let w = k * k;
                if w > 1e-4 {
                    out.push((vi, Vec2::new(d0.x * w, d0.y * w)));
                }
            }
        }
        return out;
    }

    for (vi, &v) in mesh_world.iter().enumerate() {
        let mut sum_w = 0.0_f32;
        let mut dx = 0.0_f32;
        let mut dy = 0.0_f32;
        for k in 0..m {
            let d2 = dist_sq(v, pin_world[k]);
            let mut phi = 1.0 / (d2 + eps_sq).powf(1.5);
            let rk = pin_radii[k];
            if rk > 1.0 {
                let d = d2.sqrt();
                if d >= rk {
                    phi = 0.0;
                } else {
                    let t = d / rk;
                    let c = 1.0 - t * t;
                    phi *= c * c;
                }
            }
            if phi > 1e-9 {
                sum_w += phi;
                dx += phi * pin_deltas[k].x;
                dy += phi * pin_deltas[k].y;
            }
        }
        if sum_w > 1e-9 {
            let fx = dx / sum_w;
            let fy = dy / sum_w;
            if fx.abs() + fy.abs() > 1e-5 {
                out.push((vi, Vec2::new(fx, fy)));
            }
        }
    }
    out
}

// 由钢笔闭合轮廓与可选内部点自动生成约束 Delaunay 三角网格
pub fn build_mesh_from_contour(
    contour: &[Vec2],
    interior_pts: &[Vec2],
    interior_density: f32,
    uv_source: ContourUvSource<'_>,
    name: String,
    color: Color,
    texture_id: u32,
) -> Result<MeshAttachment, String> {
    build_mesh_from_contour_with_margins(
        contour,
        interior_pts,
        interior_density,
        None,
        None,
        uv_source,
        name,
        color,
        texture_id,
    )
}

// 扩展轮廓构网接口：支持显式指定内边缘最小安全距离与轮廓边细分最大步长
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_mesh_from_contour_with_margins(
    contour: &[Vec2],
    interior_pts: &[Vec2],
    interior_density: f32,
    inner_margin: Option<f32>,
    boundary_max_len: Option<f32>,
    uv_source: ContourUvSource<'_>,
    name: String,
    color: Color,
    texture_id: u32,
) -> Result<MeshAttachment, String> {
    let mut ring = clean_polygon_ring(contour);
    if ring.len() < 3 {
        return Err("轮廓顶点数不足 3 个，无法生成网格".to_string());
    }
    let area2 = signed_polygon_area2(&ring);
    if area2.abs() < 1e-2 {
        return Err("轮廓面积过小或共线，请围成有效封闭区域".to_string());
    }
    if area2 < 0.0 {
        ring.reverse();
    }

    let density = interior_density.clamp(0.0, 3.0);
    let (min_x, min_y, max_x, max_y) = polygon_bounds(&ring);
    let span = (max_x - min_x).max(max_y - min_y).max(1.0);
    let grid_step = if density > 0.01 {
        Some((span / (2.8 + density * 4.2)).max(6.0))
    } else {
        None
    };

    // 按显式外轮廓点距或内部步长细分过长轮廓边，避免边缘出现细长退化三角形
    if let Some(max_edge) = boundary_max_len.filter(|&v| v >= 3.0) {
        ring = subdivide_long_boundary_edges(&ring, max_edge);
    } else if let Some(step) = grid_step {
        ring = subdivide_long_boundary_edges(&ring, step * 1.35);
    }

    let boundary_count = ring.len();
    let indices: Vec<u32> = triangulate_polygon_indices(&ring)
        .into_iter()
        .flatten()
        .map(|i| i as u32)
        .collect();
    if indices.len() < 3 {
        return Err("轮廓自交或过于退化，三角化失败".to_string());
    }

    let uv_mapper = UvMapper::new(uv_source);
    let uvs: Vec<Vec2> = ring.iter().map(|&p| uv_mapper.map(p)).collect();

    let mut constrained_edges: HashSet<(u32, u32)> = HashSet::with_capacity(boundary_count);
    for i in 0..boundary_count {
        let a = i as u32;
        let b = ((i + 1) % boundary_count) as u32;
        constrained_edges.insert(edge_key(a, b));
    }

    let mut mesh = MeshAttachment {
        name,
        vertices: ring.clone(),
        uvs,
        indices,
        weights: Vec::new(),
        color,
        texture_id,
        parent_mesh: None,
    };

    // 收集手动内部点与自动交错格点，按内边缘距离避开轮廓边界过近区域
    let mut steiner: Vec<Vec2> = Vec::new();
    let min_manual_dist = (span * 0.015).max(2.0);
    for &p in interior_pts {
        if point_in_polygon(p, &ring)
            && min_dist_to_ring_edges(p, &ring) >= min_manual_dist
            && steiner.iter().all(|&q| dist_sq(p, q) >= min_manual_dist * min_manual_dist)
        {
            steiner.push(p);
        }
    }

    if let Some(step) = grid_step {
        let edge_margin = inner_margin.map(|m| m.max(1.5)).unwrap_or(step * 0.36);
        let pt_margin_sq = (step * 0.48) * (step * 0.48);
        let row_step = step * 0.866;
        let mut row_idx = 0usize;
        let mut y = min_y + row_step * 0.5;
        while y < max_y && steiner.len() < 360 {
            let x_off = if row_idx % 2 == 1 { step * 0.5 } else { 0.0 };
            let mut x = min_x + step * 0.5 + x_off;
            while x < max_x && steiner.len() < 360 {
                let p = Vec2::new(x, y);
                if point_in_polygon(p, &ring)
                    && min_dist_to_ring_edges(p, &ring) >= edge_margin
                    && steiner.iter().all(|&q| dist_sq(p, q) >= pt_margin_sq)
                {
                    steiner.push(p);
                }
                x += step;
            }
            y += row_step;
            row_idx += 1;
        }
    }

    for p in steiner {
        insert_steiner_point(&mut mesh, p, &constrained_edges, &uv_mapper);
    }

    // 约束 Lawson Delaunay 翻边优化所有内部边，保持外轮廓边绝对锁定
    refine_delaunay_flips(&mut mesh, &constrained_edges);

    for (vi, &p) in mesh.vertices.iter().enumerate() {
        mesh.uvs[vi] = uv_mapper.map(p);
    }
    Ok(mesh)
}

// 预览钢笔折线与网格边的所有交点（显示坐标系，不修改网格）
pub fn preview_polyline_intersections(
    display_pts: &[Vec2],
    indices: &[u32],
    polyline: &[Vec2],
) -> Vec<Vec2> {
    if polyline.len() < 2 || indices.len() < 3 {
        return Vec::new();
    }
    let edges = collect_unique_edges(indices, display_pts.len());
    let mut hits = Vec::new();
    for seg in polyline.windows(2) {
        let (p, q) = (seg[0], seg[1]);
        if dist_sq(p, q) < 1e-4 {
            continue;
        }
        for &(a, b) in &edges {
            let pa = display_pts[a as usize];
            let pb = display_pts[b as usize];
            if let Some((_, t_edge)) = segment_intersection(p, q, pa, pb)
                && t_edge > 0.03
                && t_edge < 0.97
            {
                hits.push(pa.lerp(pb, t_edge));
            }
        }
    }
    hits
}

// 沿钢笔折线直接切分网格：拆分所有穿过边、插入折线内点并翻转对角边连成连续折痕
pub fn slice_mesh_along_polyline(
    mesh: &mut MeshAttachment,
    display_pts: &[Vec2],
    polyline: &[Vec2],
) -> (Vec<usize>, usize) {
    if polyline.len() < 2 || mesh.indices.len() < 3 || display_pts.len() != mesh.vertices.len() {
        return (Vec::new(), 0);
    }
    let mut pts = display_pts.to_vec();
    let mut added_verts = Vec::new();
    let mut split_ops = 0usize;
    let snap_eps = compute_snap_eps(&pts);
    let snap_eps_sq = snap_eps * snap_eps;

    for seg in polyline.windows(2) {
        let (p, q) = (seg[0], seg[1]);
        if dist_sq(p, q) < 1e-4 {
            continue;
        }

        let mut chain: Vec<usize> = Vec::new();

        // 若起点位于三角形内部且未吸附已有顶点/边，直接插点
        if let Some(sv) = find_near_vertex(&pts, p, snap_eps_sq) {
            chain.push(sv);
        } else if let Some((ti, bary)) = find_containing_tri(&pts, &mesh.indices, p)
            && bary.iter().all(|&w| w > 0.04)
            && let Some(new_vi) = insert_point_in_triangle(mesh, ti, bary)
        {
            pts.push(p);
            added_verts.push(new_vi);
            chain.push(new_vi);
            split_ops += 1;
        }

        // 收集当前线段穿过的所有网格边，按线段进度排序后依次拆边
        let edges = collect_unique_edges(&mesh.indices, pts.len());
        let mut crossings: Vec<(f32, u32, u32, f32)> = Vec::new();
        for (a, b) in edges {
            let pa = pts[a as usize];
            let pb = pts[b as usize];
            if let Some((t_seg, t_edge)) = segment_intersection(p, q, pa, pb)
                && t_edge > 0.03
                && t_edge < 0.97
            {
                crossings.push((t_seg, a, b, t_edge));
            }
        }
        crossings.sort_by(|x, y| x.0.total_cmp(&y.0));

        for (_, a, b, t_edge) in crossings {
            if !mesh_has_edge(&mesh.indices, a, b) {
                continue;
            }
            let hit_disp = pts[a as usize].lerp(pts[b as usize], t_edge);
            if let Some(new_vi) = split_mesh_edge(mesh, a, b, t_edge) {
                pts.push(hit_disp);
                added_verts.push(new_vi);
                chain.push(new_vi);
                split_ops += 1;
            }
        }

        // 终点若落在三角形内部则同步插点，便于钢笔直接止于网格内部
        if let Some(ev) = find_near_vertex(&pts, q, snap_eps_sq) {
            if chain.last().copied() != Some(ev) {
                chain.push(ev);
            }
        } else if let Some((ti, bary)) = find_containing_tri(&pts, &mesh.indices, q)
            && bary.iter().all(|&w| w > 0.04)
            && let Some(new_vi) = insert_point_in_triangle(mesh, ti, bary)
        {
            pts.push(q);
            added_verts.push(new_vi);
            chain.push(new_vi);
            split_ops += 1;
        }

        // 尝试翻转阻挡连续路径的对角边，使切线在网格上形成贯通边链
        for pair in chain.windows(2) {
            let (u, v) = (pair[0] as u32, pair[1] as u32);
            if u != v && !mesh_has_edge(&mesh.indices, u, v) {
                try_connect_by_quad_flip(mesh, &pts, u, v);
            }
        }
    }

    (added_verts, split_ops)
}

// 统一 UV 映射器：矩形走精确逆仿射，既有网格优先重心插值并回退最小二乘仿射拟合
struct UvMapper<'a> {
    mode: UvMapperMode<'a>,
}

enum UvMapperMode<'a> {
    Region {
        inv: Affine2D,
        width: f32,
        height: f32,
        uv: [f32; 4],
    },
    Mesh {
        mesh: &'a MeshAttachment,
        affine_u: [f32; 3],
        affine_v: [f32; 3],
    },
}

impl<'a> UvMapper<'a> {
    fn new(src: ContourUvSource<'a>) -> Self {
        match src {
            ContourUvSource::Region(r) => {
                let mat = Affine2D::from_trs(r.x, r.y, r.rotation, 1.0, 1.0);
                let inv = mat.inverse().unwrap_or(Affine2D::IDENTITY);
                Self {
                    mode: UvMapperMode::Region {
                        inv,
                        width: r.width.max(1e-4),
                        height: r.height.max(1e-4),
                        uv: r.uv,
                    },
                }
            }
            ContourUvSource::Mesh(mesh) => {
                let (affine_u, affine_v) = fit_mesh_uv_affine(mesh).unwrap_or(([0.0, 0.0, 0.5], [0.0, 0.0, 0.5]));
                Self {
                    mode: UvMapperMode::Mesh {
                        mesh,
                        affine_u,
                        affine_v,
                    },
                }
            }
        }
    }

    fn map(&self, p: Vec2) -> Vec2 {
        match &self.mode {
            UvMapperMode::Region { inv, width, height, uv } => {
                let local = inv.transform_point(p);
                let fx = (local.x / *width + 0.5).clamp(0.0, 1.0);
                let fy = (0.5 - local.y / *height).clamp(0.0, 1.0);
                Vec2::new(uv[0] + (uv[2] - uv[0]) * fx, uv[1] + (uv[3] - uv[1]) * fy)
            }
            UvMapperMode::Mesh { mesh, affine_u, affine_v } => {
                if let Some((ti, bary)) = find_containing_tri(&mesh.vertices, &mesh.indices, p) {
                    let base = ti * 3;
                    let u0 = mesh.uvs[mesh.indices[base] as usize];
                    let u1 = mesh.uvs[mesh.indices[base + 1] as usize];
                    let u2 = mesh.uvs[mesh.indices[base + 2] as usize];
                    return Vec2::new(
                        u0.x * bary[0] + u1.x * bary[1] + u2.x * bary[2],
                        u0.y * bary[0] + u1.y * bary[1] + u2.y * bary[2],
                    );
                }
                // 外扩轮廓沿既有网格平面直接线性外延 UV，不向边缘钳制以防贴图拉伸
                let u = affine_u[0] * p.x + affine_u[1] * p.y + affine_u[2];
                let v = affine_v[0] * p.x + affine_v[1] * p.y + affine_v[2];
                Vec2::new(u, v)
            }
        }
    }
}

// 最小二乘求解已有网格的平面坐标到 UV 的仿射映射（支持外延采样与无变形拓扑扩补）
pub fn fit_mesh_uv_affine(mesh: &MeshAttachment) -> Option<([f32; 3], [f32; 3])> {
    let n = mesh.vertices.len().min(mesh.uvs.len());
    if n < 3 {
        return None;
    }
    let mut m = [[0.0_f64; 3]; 3];
    let mut bu = [0.0_f64; 3];
    let mut bv = [0.0_f64; 3];
    for i in 0..n {
        let p = mesh.vertices[i];
        let uv = mesh.uvs[i];
        let row = [p.x as f64, p.y as f64, 1.0];
        for r in 0..3 {
            bu[r] += row[r] * uv.x as f64;
            bv[r] += row[r] * uv.y as f64;
            for c in 0..3 {
                m[r][c] += row[r] * row[c];
            }
        }
    }
    let au = solve_3x3(m, bu)?;
    let av = solve_3x3(m, bv)?;
    Some((
        [au[0] as f32, au[1] as f32, au[2] as f32],
        [av[0] as f32, av[1] as f32, av[2] as f32],
    ))
}

fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut piv = col;
        for r in (col + 1)..3 {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        b.swap(col, piv);
        let d = a[col][col];
        for r in (col + 1)..3 {
            let f = a[r][col] / d;
            for c in col..3 {
                a[r][c] -= f * a[col][c];
            }
            b[r] -= f * b[col];
        }
    }
    let mut x = [0.0_f64; 3];
    for r in (0..3).rev() {
        let mut s = b[r];
        for c in (r + 1)..3 {
            s -= a[r][c] * x[c];
        }
        x[r] = s / a[r][r];
    }
    Some(x)
}

// 去除轮廓相邻重复点与首尾重合点
fn clean_polygon_ring(poly: &[Vec2]) -> Vec<Vec2> {
    let mut pts: Vec<Vec2> = Vec::with_capacity(poly.len());
    for &p in poly {
        if pts.last().is_none_or(|&prev| dist_sq(p, prev) > 1e-3) {
            pts.push(p);
        }
    }
    if pts.len() >= 2 && dist_sq(pts[0], *pts.last().unwrap()) <= 1e-3 {
        pts.pop();
    }
    pts
}

fn subdivide_long_boundary_edges(ring: &[Vec2], max_len: f32) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(ring.len() * 2);
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        out.push(a);
        let len = dist_sq(a, b).sqrt();
        if len > max_len {
            let segs = (len / (max_len * 0.85)).ceil() as usize;
            for k in 1..segs {
                let t = k as f32 / segs as f32;
                out.push(a.lerp(b, t));
            }
        }
    }
    out
}

// 将任意顺/逆时针简单多边形（含凹多边形）耳切分解为逆时针凸三角形索引列表
pub(crate) fn triangulate_polygon_indices(poly: &[Vec2]) -> Vec<[usize; 3]> {
    if poly.len() < 3 {
        return Vec::new();
    }

    // 去除相邻极近重复点与首尾重合点避免退化边干扰耳切判定
    let mut ring: Vec<usize> = Vec::with_capacity(poly.len());
    for (idx, &p) in poly.iter().enumerate() {
        if ring.last().is_none_or(|&prev_i| dist_sq(p, poly[prev_i]) > 1e-6) {
            ring.push(idx);
        }
    }
    if ring.len() >= 2 && dist_sq(poly[ring[0]], poly[*ring.last().unwrap()]) <= 1e-6 {
        ring.pop();
    }
    if ring.len() < 3 {
        return Vec::new();
    }

    // 统一调整为逆时针（CCW）绕向
    let mut area2 = 0.0_f32;
    for i in 0..ring.len() {
        let a = poly[ring[i]];
        let b = poly[ring[(i + 1) % ring.len()]];
        area2 += a.x * b.y - b.x * a.y;
    }
    if area2.abs() < 1e-5 {
        return Vec::new();
    }
    if area2 < 0.0 {
        ring.reverse();
    }
    if ring.len() == 3 {
        return vec![[ring[0], ring[1], ring[2]]];
    }

    let mut tris = Vec::with_capacity(ring.len() - 2);

    while ring.len() > 3 {
        let m = ring.len();
        let mut ear_pos: Option<usize> = None;
        for i in 0..m {
            let ia = ring[(i + m - 1) % m];
            let ib = ring[i];
            let ic = ring[(i + 1) % m];
            let (a, b, c) = (poly[ia], poly[ib], poly[ic]);
            if cross2(a, b, c) <= 1e-5 {
                continue;
            }
            let mut blocked = false;
            for &other in &ring {
                if other == ia || other == ib || other == ic {
                    continue;
                }
                if point_in_ccw_tri(poly[other], a, b, c) {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                ear_pos = Some(i);
                break;
            }
        }

        // 若因数值退化或自贴合未找到严格耳朵，回退选取最大正面积凸角保证收敛
        let pick = ear_pos.unwrap_or_else(|| {
            let mut best_i = 0usize;
            let mut best_area = f32::NEG_INFINITY;
            for i in 0..m {
                let a = poly[ring[(i + m - 1) % m]];
                let b = poly[ring[i]];
                let c = poly[ring[(i + 1) % m]];
                let cr = cross2(a, b, c);
                if cr > best_area {
                    best_area = cr;
                    best_i = i;
                }
            }
            best_i
        });

        let ia = ring[(pick + m - 1) % m];
        let ib = ring[pick];
        let ic = ring[(pick + 1) % m];
        if cross2(poly[ia], poly[ib], poly[ic]) > 1e-5 {
            tris.push([ia, ib, ic]);
        }
        ring.remove(pick);
    }

    if ring.len() == 3
        && cross2(poly[ring[0]], poly[ring[1]], poly[ring[2]]) > 1e-5
    {
        tris.push([ring[0], ring[1], ring[2]]);
    }
    tris
}

// 将内部点插入网格（贴近非边界内部边则拆边，否则三角形 1 分 3）
fn insert_steiner_point(
    mesh: &mut MeshAttachment,
    p: Vec2,
    constrained_edges: &HashSet<(u32, u32)>,
    uv_mapper: &UvMapper<'_>,
) {
    let Some((ti, bary)) = find_containing_tri(&mesh.vertices, &mesh.indices, p) else {
        return;
    };
    let base = ti * 3;
    let tri = [mesh.indices[base], mesh.indices[base + 1], mesh.indices[base + 2]];
    let edge_candidates = [
        (bary[2], tri[0], tri[1]),
        (bary[0], tri[1], tri[2]),
        (bary[1], tri[2], tri[0]),
    ];
    for (opp_w, va, vb) in edge_candidates {
        if opp_w < 0.035 && !constrained_edges.contains(&edge_key(va, vb)) {
            let pa = mesh.vertices[va as usize];
            let pb = mesh.vertices[vb as usize];
            let ab = Vec2::new(pb.x - pa.x, pb.y - pa.y);
            let len_sq = ab.x * ab.x + ab.y * ab.y;
            if len_sq > 1e-4 {
                let t = (((p.x - pa.x) * ab.x + (p.y - pa.y) * ab.y) / len_sq).clamp(0.08, 0.92);
                if let Some(new_vi) = split_mesh_edge(mesh, va, vb, t) {
                    mesh.uvs[new_vi] = uv_mapper.map(mesh.vertices[new_vi]);
                }
            }
            return;
        }
    }
    if let Some(new_vi) = insert_point_in_triangle(mesh, ti, bary) {
        mesh.vertices[new_vi] = p;
        mesh.uvs[new_vi] = uv_mapper.map(p);
    }
}

// 约束 Lawson Delaunay 翻边：最大化所有内部三角形最小角，锁定外轮廓边不翻转
fn refine_delaunay_flips(mesh: &mut MeshAttachment, constrained_edges: &HashSet<(u32, u32)>) {
    let tri_count = mesh.indices.len() / 3;
    if tri_count < 2 {
        return;
    }
    let max_passes = (tri_count * 4).clamp(16, 400);
    for _ in 0..max_passes {
        let mut edge_tris: HashMap<(u32, u32), Vec<(usize, u32)>> = HashMap::with_capacity(tri_count * 2);
        for ti in 0..tri_count {
            let b = ti * 3;
            let t = [mesh.indices[b], mesh.indices[b + 1], mesh.indices[b + 2]];
            for (va, vb, opp) in [(t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])] {
                let key = edge_key(va, vb);
                if !constrained_edges.contains(&key) {
                    edge_tris.entry(key).or_default().push((ti, opp));
                }
            }
        }

        let mut flipped = false;
        let mut touched: HashSet<usize> = HashSet::new();
        for ((ea, eb), adj) in edge_tris {
            if adj.len() != 2 {
                continue;
            }
            let (t1, c) = adj[0];
            let (t2, d) = adj[1];
            if c == d || touched.contains(&t1) || touched.contains(&t2) {
                continue;
            }
            // 按 t1 绕向定向共享边，使 t1=(a,b,c) 且 t2=(b,a,d)
            let (a, b) = orient_shared_edge(&mesh.indices[t1 * 3..t1 * 3 + 3], ea, eb);
            let (pa, pb, pc, pd) = (
                mesh.vertices[a as usize],
                mesh.vertices[b as usize],
                mesh.vertices[c as usize],
                mesh.vertices[d as usize],
            );
            // 翻转后的两个新三角形为 (c, a, d) 与 (d, b, c)，需严格保持凸四边形与正面积
            if cross2(pc, pa, pd) <= 1e-4 || cross2(pd, pb, pc) <= 1e-4 {
                continue;
            }
            let min_before = min_tri_angle_cos(pa, pb, pc).max(min_tri_angle_cos(pb, pa, pd));
            let min_after = min_tri_angle_cos(pc, pa, pd).max(min_tri_angle_cos(pd, pb, pc));
            // 余弦值越小代表最小角越大（更接近等边三角形）
            if min_after + 1e-4 < min_before {
                mesh.indices[t1 * 3] = c;
                mesh.indices[t1 * 3 + 1] = a;
                mesh.indices[t1 * 3 + 2] = d;
                mesh.indices[t2 * 3] = d;
                mesh.indices[t2 * 3 + 1] = b;
                mesh.indices[t2 * 3 + 2] = c;
                touched.insert(t1);
                touched.insert(t2);
                flipped = true;
            }
        }
        if !flipped {
            break;
        }
    }
}

// 若 (u, v) 恰为某凸共享边四边形的对向顶点，则翻转该共享边将 u 与 v 直接相连
fn try_connect_by_quad_flip(mesh: &mut MeshAttachment, pts: &[Vec2], u: u32, v: u32) -> bool {
    let tri_count = mesh.indices.len() / 3;
    let mut edge_tris: HashMap<(u32, u32), Vec<(usize, u32)>> = HashMap::new();
    for ti in 0..tri_count {
        let b = ti * 3;
        let t = [mesh.indices[b], mesh.indices[b + 1], mesh.indices[b + 2]];
        if t.contains(&u) || t.contains(&v) {
            for (va, vb, opp) in [(t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])] {
                if opp == u || opp == v {
                    edge_tris.entry(edge_key(va, vb)).or_default().push((ti, opp));
                }
            }
        }
    }
    for ((ea, eb), adj) in edge_tris {
        if adj.len() != 2 {
            continue;
        }
        let (t1, o1) = adj[0];
        let (t2, o2) = adj[1];
        if (o1 == u && o2 == v) || (o1 == v && o2 == u) {
            let (a, b) = orient_shared_edge(&mesh.indices[t1 * 3..t1 * 3 + 3], ea, eb);
            let (pa, pb, po1, po2) = (pts[a as usize], pts[b as usize], pts[o1 as usize], pts[o2 as usize]);
            if cross2(po1, pa, po2) > 1e-4 && cross2(po2, pb, po1) > 1e-4 {
                mesh.indices[t1 * 3] = o1;
                mesh.indices[t1 * 3 + 1] = a;
                mesh.indices[t1 * 3 + 2] = o2;
                mesh.indices[t2 * 3] = o2;
                mesh.indices[t2 * 3 + 1] = b;
                mesh.indices[t2 * 3 + 2] = o1;
                return true;
            }
        }
    }
    false
}

fn orient_shared_edge(tri: &[u32], ea: u32, eb: u32) -> (u32, u32) {
    if (tri[0] == ea && tri[1] == eb)
        || (tri[1] == ea && tri[2] == eb)
        || (tri[2] == ea && tri[0] == eb)
    {
        (ea, eb)
    } else {
        (eb, ea)
    }
}

// 返回三角形最大角余弦（对应最小角的度量：值越大表示最尖角越扁）
fn min_tri_angle_cos(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    let cos_at = |p: Vec2, q: Vec2, r: Vec2| -> f32 {
        let u = Vec2::new(q.x - p.x, q.y - p.y);
        let v = Vec2::new(r.x - p.x, r.y - p.y);
        let lu = (u.x * u.x + u.y * u.y).sqrt();
        let lv = (v.x * v.x + v.y * v.y).sqrt();
        if lu < 1e-6 || lv < 1e-6 {
            return 1.0;
        }
        ((u.x * v.x + u.y * v.y) / (lu * lv)).clamp(-1.0, 1.0)
    };
    cos_at(a, b, c).max(cos_at(b, c, a)).max(cos_at(c, a, b))
}

fn edge_key(a: u32, b: u32) -> (u32, u32) {
    if a < b { (a, b) } else { (b, a) }
}

fn collect_unique_edges(indices: &[u32], vlen: usize) -> Vec<(u32, u32)> {
    let mut set = HashSet::with_capacity(indices.len());
    let mut out = Vec::with_capacity(indices.len());
    let lim = vlen as u32;
    for tri in indices.chunks_exact(3) {
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            if a < lim && b < lim {
                let k = edge_key(a, b);
                if set.insert(k) {
                    out.push(k);
                }
            }
        }
    }
    out
}

fn mesh_has_edge(indices: &[u32], a: u32, b: u32) -> bool {
    let k = edge_key(a, b);
    indices.chunks_exact(3).any(|tri| {
        edge_key(tri[0], tri[1]) == k
            || edge_key(tri[1], tri[2]) == k
            || edge_key(tri[2], tri[0]) == k
    })
}

fn segment_intersection(p1: Vec2, p2: Vec2, q1: Vec2, q2: Vec2) -> Option<(f32, f32)> {
    let r = Vec2::new(p2.x - p1.x, p2.y - p1.y);
    let s = Vec2::new(q2.x - q1.x, q2.y - q1.y);
    let denom = r.x * s.y - r.y * s.x;
    if denom.abs() < 1e-6 {
        return None;
    }
    let qp = Vec2::new(q1.x - p1.x, q1.y - p1.y);
    let t = (qp.x * s.y - qp.y * s.x) / denom;
    let u = (qp.x * r.y - qp.y * r.x) / denom;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Some((t, u))
    } else {
        None
    }
}

fn compute_snap_eps(pts: &[Vec2]) -> f32 {
    let (min_x, min_y, max_x, max_y) = polygon_bounds(pts);
    let span = (max_x - min_x).max(max_y - min_y).max(1.0);
    (span * 0.012).clamp(0.5, 4.0)
}

fn find_near_vertex(pts: &[Vec2], p: Vec2, max_sq: f32) -> Option<usize> {
    pts.iter()
        .enumerate()
        .filter_map(|(i, &q)| {
            let d = dist_sq(p, q);
            (d <= max_sq).then_some((i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

fn find_containing_tri(pts: &[Vec2], indices: &[u32], p: Vec2) -> Option<(usize, [f32; 3])> {
    let vlen = pts.len();
    for (ti, tri) in indices.chunks_exact(3).enumerate() {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= vlen || i1 >= vlen || i2 >= vlen {
            continue;
        }
        if let Some(bary) = barycentric_2d(p, pts[i0], pts[i1], pts[i2]) {
            return Some((ti, bary));
        }
    }
    None
}

fn signed_polygon_area2(pts: &[Vec2]) -> f32 {
    let mut area2 = 0.0_f32;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        area2 += a.x * b.y - b.x * a.y;
    }
    area2
}

fn polygon_bounds(pts: &[Vec2]) -> (f32, f32, f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &p in pts {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    (min_x, min_y, max_x, max_y)
}

pub fn point_in_polygon(p: Vec2, ring: &[Vec2]) -> bool {
    let mut inside = false;
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let pi = ring[i];
        let pj = ring[j];
        let intersects = ((pi.y > p.y) != (pj.y > p.y))
            && (p.x < (pj.x - pi.x) * (p.y - pi.y) / ((pj.y - pi.y) + 1e-9) + pi.x);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn min_dist_to_ring_edges(p: Vec2, ring: &[Vec2]) -> f32 {
    let mut best = f32::INFINITY;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        let ab = Vec2::new(b.x - a.x, b.y - a.y);
        let len_sq = ab.x * ab.x + ab.y * ab.y;
        let d = if len_sq < 1e-6 {
            dist_sq(p, a).sqrt()
        } else {
            let t = (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / len_sq).clamp(0.0, 1.0);
            dist_sq(p, a.lerp(b, t)).sqrt()
        };
        best = best.min(d);
    }
    best
}

#[inline]
fn dist_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

#[inline]
fn point_in_ccw_tri(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    cross2(a, b, p) >= -1e-5 && cross2(b, c, p) >= -1e-5 && cross2(c, a, p) >= -1e-5
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh_ops::region_to_mesh;

    fn sample_region() -> RegionAttachment {
        RegionAttachment {
            name: "test".to_string(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 100.0,
            height: 100.0,
            color: Color::WHITE,
            texture_id: 1,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        }
    }

    #[test]
    fn pen_contour_concave_generates_valid_mesh_with_exact_uvs() {
        let region = sample_region();
        // L 形凹多边形轮廓
        let contour = vec![
            Vec2::new(-40.0, -40.0),
            Vec2::new(40.0, -40.0),
            Vec2::new(40.0, -10.0),
            Vec2::new(0.0, -10.0),
            Vec2::new(0.0, 40.0),
            Vec2::new(-40.0, 40.0),
        ];
        let mesh = build_mesh_from_contour(
            &contour,
            &[Vec2::new(-20.0, 10.0)],
            1.0,
            ContourUvSource::Region(&region),
            "l_shape".to_string(),
            Color::WHITE,
            1,
        )
        .expect("凹多边形应成功构网");

        assert!(mesh.vertices.len() > contour.len());
        assert_eq!(mesh.vertices.len(), mesh.uvs.len());
        assert!(mesh.indices.len() >= 12 && mesh.indices.len().is_multiple_of(3));
        // 核对每个三角形均为合法 CCW 正面积且 UV 落在 [0, 1]
        for tri in mesh.indices.chunks_exact(3) {
            let a = mesh.vertices[tri[0] as usize];
            let b = mesh.vertices[tri[1] as usize];
            let c = mesh.vertices[tri[2] as usize];
            assert!(cross2(a, b, c) > 0.0, "三角形应保持逆时针正面积");
        }
        for uv in &mesh.uvs {
            assert!((0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y));
        }
    }

    #[test]
    fn pen_polyline_slices_multiple_edges_watertight() {
        let region = sample_region();
        let mut mesh = region_to_mesh(&region, 3, 3);
        let init_verts = mesh.vertices.len();
        let init_tris = mesh.indices.len() / 3;
        let display = mesh.vertices.clone();
        // 斜向穿过整个 3×3 网格的多段钢笔切线
        let stroke = vec![Vec2::new(-60.0, -22.0), Vec2::new(0.0, 5.0), Vec2::new(60.0, 28.0)];
        let (added, splits) = slice_mesh_along_polyline(&mut mesh, &display, &stroke);

        assert!(splits >= 4, "应至少切分多条网格边，实际 splits={splits}");
        assert_eq!(added.len(), splits);
        assert_eq!(mesh.vertices.len(), init_verts + splits);
        assert!(mesh.indices.len() / 3 > init_tris);
        assert_eq!(mesh.vertices.len(), mesh.uvs.len());
    }

    #[test]
    fn lattice_cage_stretches_and_preserves_identity() {
        let pts = vec![
            Vec2::new(-50.0, -50.0),
            Vec2::new(50.0, -50.0),
            Vec2::new(50.0, 50.0),
            Vec2::new(-50.0, 50.0),
            Vec2::new(0.0, 0.0),
        ];
        let mut cage = LatticeCage::from_world_points(0, 2, 2, &[0, 1, 2, 3, 4], &pts).unwrap();
        // 未移动控制点时求值应与原坐标一致
        for (vi, p) in cage.evaluate_all() {
            assert!(dist_sq(p, pts[vi]) < 1e-4);
        }
        // 将顶行控制点整体向上拉伸 20，顶角点应平滑上拉，中心行在 3×3 晶格下保持局部控制不动
        let stride = cage.cols + 1;
        for c in 0..=cage.cols {
            cage.points[cage.rows * stride + c].y += 20.0;
        }
        let deformed = cage.evaluate_all();
        let center_y = deformed.iter().find(|&&(vi, _)| vi == 4).unwrap().1.y;
        assert!(center_y.abs() < 1e-3);
        let top_y = deformed.iter().find(|&&(vi, _)| vi == 2).unwrap().1.y;
        assert!(top_y > 60.0);

        // 2×2 四角晶格拉伸顶边 20 时，中心点应精确跟随上移 10
        let mut cage2 = LatticeCage::from_world_points(0, 1, 1, &[0, 1, 2, 3, 4], &pts).unwrap();
        cage2.points[2].y += 20.0;
        cage2.points[3].y += 20.0;
        let center_y2 = cage2.evaluate_all().iter().find(|&&(vi, _)| vi == 4).unwrap().1.y;
        assert!((center_y2 - 10.0).abs() < 1e-3);
    }

    #[test]
    fn control_pins_anchor_stationary_end_and_stretch_moved_end() {
        let verts = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(50.0, 0.0),
            Vec2::new(100.0, 0.0),
        ];
        let pins = vec![Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0)];
        let deltas = vec![Vec2::ZERO, Vec2::new(0.0, 40.0)];
        let radii = vec![0.0, 0.0];
        let res = evaluate_control_pins_deformation(&verts, &pins, &deltas, &radii);
        let d_start = res.iter().find(|&&(i, _)| i == 0).map(|&(_, d)| d).unwrap_or(Vec2::ZERO);
        let d_mid = res.iter().find(|&&(i, _)| i == 1).map(|&(_, d)| d).unwrap_or(Vec2::ZERO);
        let d_end = res.iter().find(|&&(i, _)| i == 2).map(|&(_, d)| d).unwrap_or(Vec2::ZERO);
        assert!(d_start.y.abs() < 1.0, "锚定端应基本不动，实际 {}", d_start.y);
        assert!((d_mid.y - 20.0).abs() < 1.0, "中点应平滑移动约一半，实际 {}", d_mid.y);
        assert!((d_end.y - 40.0).abs() < 1.0, "拖动端应贴合控制点位移，实际 {}", d_end.y);
    }
}
