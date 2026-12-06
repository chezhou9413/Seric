// 任意简单多边形（含凹多边形）耳切三角化 + Sutherland-Hodgman 二维三角形裁剪算法

use crate::math::{Vec2, cross2};
use crate::mesh_pen::triangulate_polygon_indices;
use crate::render::RenderVertex;

// 将任意顺/逆时针简单多边形（支持凹多边形）耳切分解为逆时针凸三角形列表
pub fn triangulate_clip_polygon(poly: &[Vec2]) -> Vec<[Vec2; 3]> {
    triangulate_polygon_indices(poly)
        .into_iter()
        .map(|[i0, i1, i2]| [poly[i0], poly[i1], poly[i2]])
        .collect()
}

// 使用预三角化的逆时针裁剪三角形列表与可复用暂存缓冲裁切单个渲染三角形（零堆分配）
pub fn clip_triangle_with_tris_scratch(
    tri: [RenderVertex; 3],
    clip_tris: &[[Vec2; 3]],
    out_verts: &mut Vec<RenderVertex>,
    out_indices: &mut Vec<u32>,
    poly: &mut Vec<RenderVertex>,
    next: &mut Vec<RenderVertex>,
) -> u32 {
    if clip_tris.is_empty() {
        return 0;
    }
    let tri_min_x = tri[0].x.min(tri[1].x).min(tri[2].x);
    let tri_max_x = tri[0].x.max(tri[1].x).max(tri[2].x);
    let tri_min_y = tri[0].y.min(tri[1].y).min(tri[2].y);
    let tri_max_y = tri[0].y.max(tri[1].y).max(tri[2].y);

    let mut total_indices = 0u32;

    for clip_tri in clip_tris {
        let c_min_x = clip_tri[0].x.min(clip_tri[1].x).min(clip_tri[2].x);
        let c_max_x = clip_tri[0].x.max(clip_tri[1].x).max(clip_tri[2].x);
        let c_min_y = clip_tri[0].y.min(clip_tri[1].y).min(clip_tri[2].y);
        let c_max_y = clip_tri[0].y.max(clip_tri[1].y).max(clip_tri[2].y);
        if tri_max_x < c_min_x || tri_min_x > c_max_x || tri_max_y < c_min_y || tri_min_y > c_max_y {
            continue;
        }

        poly.clear();
        poly.extend_from_slice(&tri);

        for i in 0..3 {
            let edge_a = clip_tri[i];
            let edge_b = clip_tri[(i + 1) % 3];
            next.clear();
            if poly.is_empty() {
                break;
            }
            let mut prev = *poly.last().unwrap();
            let mut prev_in = is_inside_ccw(prev, edge_a, edge_b);
            for &curr in poly.iter() {
                let curr_in = is_inside_ccw(curr, edge_a, edge_b);
                if curr_in {
                    if !prev_in {
                        next.push(intersect_edge(prev, curr, edge_a, edge_b));
                    }
                    next.push(curr);
                } else if prev_in {
                    next.push(intersect_edge(prev, curr, edge_a, edge_b));
                }
                prev = curr;
                prev_in = curr_in;
            }
            std::mem::swap(poly, next);
        }

        if poly.len() < 3 {
            continue;
        }

        let base = out_verts.len() as u32;
        out_verts.extend_from_slice(poly);
        let tri_count = (poly.len() - 2) as u32;
        for i in 1..(poly.len() as u32 - 1) {
            out_indices.push(base);
            out_indices.push(base + i);
            out_indices.push(base + i + 1);
        }
        total_indices += tri_count * 3;
    }

    total_indices
}

// 使用预三角化的逆时针裁剪三角形列表裁切单个渲染三角形
#[cfg(test)]
pub fn clip_triangle_with_tris(
    tri: [RenderVertex; 3],
    clip_tris: &[[Vec2; 3]],
    out_verts: &mut Vec<RenderVertex>,
    out_indices: &mut Vec<u32>,
) -> u32 {
    let mut poly = Vec::with_capacity(8);
    let mut next = Vec::with_capacity(8);
    clip_triangle_with_tris_scratch(tri, clip_tris, out_verts, out_indices, &mut poly, &mut next)
}

// 反向裁剪：从渲染三角形中精确挖去任意凸/凹多边形区域，输出不重叠的外部三角面片
pub fn clip_triangle_inverted_with_tris(
    tri: [RenderVertex; 3],
    clip_tris: &[[Vec2; 3]],
    out_verts: &mut Vec<RenderVertex>,
    out_indices: &mut Vec<u32>,
) -> u32 {
    if clip_tris.is_empty() {
        return push_raw_tri(tri, out_verts, out_indices);
    }

    let mut active_polys: Vec<Vec<RenderVertex>> = vec![tri.to_vec()];
    let mut next_polys: Vec<Vec<RenderVertex>> = Vec::new();
    let mut cur = Vec::with_capacity(8);
    let mut inside = Vec::with_capacity(8);
    let mut outside = Vec::with_capacity(8);

    for clip_tri in clip_tris {
        let c_min_x = clip_tri[0].x.min(clip_tri[1].x).min(clip_tri[2].x);
        let c_max_x = clip_tri[0].x.max(clip_tri[1].x).max(clip_tri[2].x);
        let c_min_y = clip_tri[0].y.min(clip_tri[1].y).min(clip_tri[2].y);
        let c_max_y = clip_tri[0].y.max(clip_tri[1].y).max(clip_tri[2].y);

        next_polys.clear();
        for poly in active_polys.drain(..) {
            if poly.len() < 3 {
                continue;
            }
            let (mut p_min_x, mut p_max_x) = (f32::INFINITY, f32::NEG_INFINITY);
            let (mut p_min_y, mut p_max_y) = (f32::INFINITY, f32::NEG_INFINITY);
            for v in &poly {
                p_min_x = p_min_x.min(v.x);
                p_max_x = p_max_x.max(v.x);
                p_min_y = p_min_y.min(v.y);
                p_max_y = p_max_y.max(v.y);
            }
            if p_max_x < c_min_x || p_min_x > c_max_x || p_max_y < c_min_y || p_min_y > c_max_y {
                next_polys.push(poly);
                continue;
            }

            // 沿凸裁剪三角形的 3 条逆时针边依次剖分：外侧部分保证与裁剪三角形不相交，直接保留
            cur.clear();
            cur.extend_from_slice(&poly);
            for i in 0..3 {
                if cur.len() < 3 {
                    break;
                }
                let edge_a = clip_tri[i];
                let edge_b = clip_tri[(i + 1) % 3];
                inside.clear();
                outside.clear();
                split_convex_by_edge(&cur, edge_a, edge_b, &mut inside, &mut outside);
                if outside.len() >= 3 && polygon_area_abs(&outside) > 1e-4 {
                    next_polys.push(outside.clone());
                }
                std::mem::swap(&mut cur, &mut inside);
            }
            // 三条边全部留在内侧的剩余多边形即完全位于遮罩内部，予以丢弃
        }
        std::mem::swap(&mut active_polys, &mut next_polys);
        if active_polys.is_empty() {
            return 0;
        }
    }

    let mut total_indices = 0u32;
    for poly in &active_polys {
        if poly.len() < 3 {
            continue;
        }
        let base = out_verts.len() as u32;
        out_verts.extend_from_slice(poly);
        let tri_count = (poly.len() - 2) as u32;
        for i in 1..(poly.len() as u32 - 1) {
            out_indices.push(base);
            out_indices.push(base + i);
            out_indices.push(base + i + 1);
        }
        total_indices += tri_count * 3;
    }
    total_indices
}

fn split_convex_by_edge(
    poly: &[RenderVertex],
    edge_a: Vec2,
    edge_b: Vec2,
    out_inside: &mut Vec<RenderVertex>,
    out_outside: &mut Vec<RenderVertex>,
) {
    let Some(&last) = poly.last() else {
        return;
    };
    let mut prev = last;
    let mut prev_in = is_inside_ccw(prev, edge_a, edge_b);
    for &curr in poly {
        let curr_in = is_inside_ccw(curr, edge_a, edge_b);
        if curr_in {
            if !prev_in {
                let mid = intersect_edge(prev, curr, edge_a, edge_b);
                out_inside.push(mid);
                out_outside.push(mid);
            }
            out_inside.push(curr);
        } else {
            if prev_in {
                let mid = intersect_edge(prev, curr, edge_a, edge_b);
                out_inside.push(mid);
                out_outside.push(mid);
            }
            out_outside.push(curr);
        }
        prev = curr;
        prev_in = curr_in;
    }
}

fn polygon_area_abs(poly: &[RenderVertex]) -> f32 {
    let mut area2 = 0.0_f32;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        area2 += a.x * b.y - b.x * a.y;
    }
    area2.abs() * 0.5
}

fn push_raw_tri(
    tri: [RenderVertex; 3],
    out_verts: &mut Vec<RenderVertex>,
    out_indices: &mut Vec<u32>,
) -> u32 {
    let base = out_verts.len() as u32;
    out_verts.extend_from_slice(&tri);
    out_indices.extend_from_slice(&[base, base + 1, base + 2]);
    3
}

#[inline]
fn is_inside_ccw(v: RenderVertex, a: Vec2, b: Vec2) -> bool {
    cross2(a, b, Vec2::new(v.x, v.y)) >= -1e-5
}

fn intersect_edge(s: RenderVertex, e: RenderVertex, a: Vec2, b: Vec2) -> RenderVertex {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let ds = dx * (s.y - a.y) - dy * (s.x - a.x);
    let de = dx * (e.y - a.y) - dy * (e.x - a.x);
    let denom = ds - de;
    let t = if denom.abs() < 1e-6 {
        0.5
    } else {
        (ds / denom).clamp(0.0, 1.0)
    };
    RenderVertex {
        x: s.x + (e.x - s.x) * t,
        y: s.y + (e.y - s.y) * t,
        u: s.u + (e.u - s.u) * t,
        v: s.v + (e.v - s.v) * t,
        r: s.r + (e.r - s.r) * t,
        g: s.g + (e.g - s.g) * t,
        b: s.b + (e.b - s.b) * t,
        a: s.a + (e.a - s.a) * t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rv(x: f32, y: f32) -> RenderVertex {
        RenderVertex { x, y, u: x / 100.0, v: y / 100.0, r: 1.0, g: 1.0, b: 1.0, a: 1.0 }
    }

    fn total_area(verts: &[RenderVertex], indices: &[u32]) -> f32 {
        indices
            .chunks_exact(3)
            .map(|t| {
                let (a, b, c) = (verts[t[0] as usize], verts[t[1] as usize], verts[t[2] as usize]);
                ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() * 0.5
            })
            .sum()
    }

    // 反向裁剪应从矩形中精确挖去遮罩面积，内外面积之和等于原面积
    #[test]
    fn inverted_clipping_subtracts_exact_hole_area() {
        let quad = [
            [rv(0.0, 0.0), rv(100.0, 0.0), rv(100.0, 100.0)],
            [rv(0.0, 0.0), rv(100.0, 100.0), rv(0.0, 100.0)],
        ];
        let hole = [
            Vec2::new(25.0, 25.0),
            Vec2::new(75.0, 25.0),
            Vec2::new(75.0, 75.0),
            Vec2::new(25.0, 75.0),
        ];
        let clip_tris = triangulate_clip_polygon(&hole);
        let (mut iv, mut ii) = (Vec::new(), Vec::new());
        let (mut ov, mut oi) = (Vec::new(), Vec::new());
        for tri in quad {
            clip_triangle_with_tris(tri, &clip_tris, &mut iv, &mut ii);
            clip_triangle_inverted_with_tris(tri, &clip_tris, &mut ov, &mut oi);
        }
        let area_in = total_area(&iv, &ii);
        let area_out = total_area(&ov, &oi);
        assert!((area_in - 2500.0).abs() < 1.0, "内裁剪面积偏差: {area_in}");
        assert!((area_out - 7500.0).abs() < 1.0, "反向裁剪面积偏差: {area_out}");
    }
}
