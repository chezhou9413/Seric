// 网格高级算法：贴图 Alpha 轮廓自动适应、拓扑安全反细分/单点删减、笔刷衰减曲线与锐化/渐变权重

use crate::math::{Affine2D, Vec2, cross2};
use crate::mesh_ops::{
    WeightBrushOp, ensure_mesh_weights_initialized, paint_vertex_weight,
};
use crate::model::{BoneWeight, MeshAttachment, RegionAttachment};
use std::collections::{HashMap, HashSet};

// 权重笔刷径向衰减模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrushFalloff {
    #[default]
    Smooth,
    Linear,
    Hard,
}

impl BrushFalloff {
    // 计算归一化半径 d in [0..1] 对应的笔刷强度系数
    pub fn eval(self, norm_dist: f32) -> f32 {
        let d = norm_dist.clamp(0.0, 1.0);
        match self {
            Self::Smooth => {
                let u = 1.0 - d;
                u * u * (3.0 - 2.0 * u)
            }
            Self::Linear => 1.0 - d,
            Self::Hard => 1.0,
        }
    }
}

// 锐化单个顶点的蒙皮权重对比度（增强主骨占比、清除微小杂散残余权重）
pub fn sharpen_vertex_weight(
    mesh: &mut MeshAttachment,
    vertex_idx: usize,
    factor: f32,
    slot_bone: usize,
    setup_worlds: &[Affine2D],
) {
    ensure_mesh_weights_initialized(mesh, slot_bone, setup_worlds);
    let Some(list) = mesh.weights.get_mut(vertex_idx) else {
        return;
    };
    if list.len() <= 1 {
        return;
    }
    let power = 1.0 + factor.clamp(0.0, 1.0) * 1.6;
    for bw in list.iter_mut() {
        bw.weight = bw.weight.max(0.0).powf(power);
    }
    list.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    list.retain(|bw| bw.weight >= 0.012);
    let sum: f32 = list.iter().map(|bw| bw.weight).sum();
    if sum > 1e-6 {
        for bw in list.iter_mut() {
            bw.weight /= sum;
        }
    }
}

// 沿视口拖拽的起止线段向当前骨骼施加平滑线性渐变权重（起点=1.0，终点=0.0）
#[allow(clippy::too_many_arguments)]
pub fn apply_weight_gradient(
    mesh: &mut MeshAttachment,
    vertex_screen_pts: &[Vec2],
    start: Vec2,
    end: Vec2,
    target_bone: usize,
    strength: f32,
    slot_bone: usize,
    setup_worlds: &[Affine2D],
) -> bool {
    let dir = Vec2::new(end.x - start.x, end.y - start.y);
    let len_sq = dir.x * dir.x + dir.y * dir.y;
    if len_sq < 16.0 || vertex_screen_pts.len() != mesh.vertices.len() {
        return false;
    }
    ensure_mesh_weights_initialized(mesh, slot_bone, setup_worlds);
    let s = strength.clamp(0.05, 1.0);
    for (vi, &pt) in vertex_screen_pts.iter().enumerate() {
        let t = (((pt.x - start.x) * dir.x + (pt.y - start.y) * dir.y) / len_sq).clamp(0.0, 1.0);
        let desired = 1.0 - t;
        let cur = mesh
            .weights
            .get(vi)
            .and_then(|l| l.iter().find(|bw| bw.bone_index == target_bone))
            .map(|bw| bw.weight)
            .unwrap_or(0.0);
        let blended = cur + (desired - cur) * s;
        paint_vertex_weight(
            mesh,
            vi,
            slot_bone,
            target_bone,
            WeightBrushOp::Replace,
            blended,
            setup_worlds,
        );
    }
    true
}

// 依据贴图真实 Alpha 轮廓自动描边、圆形扩补并生成约束 Delaunay 紧凑三角网格
#[allow(clippy::too_many_arguments)]
pub fn autofit_region_to_mesh(
    region: &RegionAttachment,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    cols: usize,
    rows: usize,
    alpha_threshold: u8,
) -> MeshAttachment {
    crate::mesh_autofit::trace_region_to_mesh(
        region,
        img_w,
        img_h,
        rgba,
        cols,
        rows,
        alpha_threshold,
    )
}

// 按详细自动网格参数（内部密度/外边缘/内边缘/轮廓点距/透明阈值）将区域附件生成贴合轮廓网格
pub fn autofit_region_to_mesh_with_settings(
    region: &RegionAttachment,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    settings: crate::mesh_autofit::AutoMeshSettings,
) -> MeshAttachment {
    crate::mesh_autofit::trace_region_to_mesh_with_settings(region, img_w, img_h, rgba, settings)
}

// 对已有网格按贴图 Alpha 轮廓重新自动适配（保持外包矩形方位与材质，若无有效贴图则返回 false）
pub fn autofit_existing_mesh(
    mesh: &mut MeshAttachment,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    cols: usize,
    rows: usize,
    alpha_threshold: u8,
) -> bool {
    autofit_existing_mesh_with_settings(
        mesh,
        img_w,
        img_h,
        rgba,
        crate::mesh_autofit::AutoMeshSettings::from_grid_dims(cols, rows, alpha_threshold),
    )
}

// 按详细自动网格参数重新适配已有网格（并自动传递既有蒙皮权重）
pub fn autofit_existing_mesh_with_settings(
    mesh: &mut MeshAttachment,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    settings: crate::mesh_autofit::AutoMeshSettings,
) -> bool {
    let Some(mut fitted) = refit_mesh_geometry(mesh, img_w, img_h, rgba, settings) else {
        return false;
    };
    if !mesh.weights.is_empty() {
        let transfer = crate::mesh_transfer::MeshTransfer::new(mesh, &fitted);
        transfer.weights(mesh, &mut fitted);
    }
    *mesh = fitted;
    true
}

//从现有网格的局部边界和 UV 生成轮廓，预览时只需要几何数据。
pub fn refit_mesh_geometry(
    mesh: &MeshAttachment,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
    settings: crate::mesh_autofit::AutoMeshSettings,
) -> Option<MeshAttachment> {
    if mesh.vertices.len() < 3 || mesh.uvs.len() != mesh.vertices.len() {
        return None;
    }
    let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_u, mut max_u) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_v, mut max_v) = (f32::INFINITY, f32::NEG_INFINITY);
    for (v, uv) in mesh.vertices.iter().zip(mesh.uvs.iter()) {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
        min_u = min_u.min(uv.x);
        max_u = max_u.max(uv.x);
        min_v = min_v.min(uv.y);
        max_v = max_v.max(uv.y);
    }
    if (max_x - min_x) < 2.0 || (max_y - min_y) < 2.0 {
        return None;
    }
    let synthetic = RegionAttachment {
        name: mesh.name.clone(),
        x: (min_x + max_x) * 0.5,
        y: (min_y + max_y) * 0.5,
        rotation: 0.0,
        width: max_x - min_x,
        height: max_y - min_y,
        color: mesh.color,
        texture_id: mesh.texture_id,
        uv: [min_u, min_v, max_u, max_v],
        sequence: None,
    };
    Some(autofit_region_to_mesh_with_settings(&synthetic, img_w, img_h, rgba, settings))
}

// 拓扑安全反细分（迭代边坍缩降面：优先合并内部短边与共线边界点，不翻面、不毁外轮廓，同步混合 UV 与权重）
pub fn unsubdivide_mesh(mesh: &mut MeshAttachment, target_ratio: f32) -> usize {
    let orig_verts = mesh.vertices.len();
    if orig_verts <= 4 || mesh.indices.len() <= 6 {
        return 0;
    }
    let target_verts = ((orig_verts as f32 * target_ratio.clamp(0.25, 0.9)).round() as usize).max(4);
    if target_verts >= orig_verts {
        return 0;
    }

    let mut removed = 0usize;
    let max_steps = orig_verts.saturating_sub(target_verts);
    for _ in 0..max_steps {
        if active_vertex_count(&mesh.indices) <= target_verts {
            break;
        }
        let Some((keep, drop, new_pos, new_uv, t_blend)) = pick_best_collapse_edge(mesh) else {
            break;
        };
        apply_edge_collapse(mesh, keep, drop, new_pos, new_uv, t_blend);
        removed += 1;
    }
    if removed > 0 {
        compact_unused_vertices(mesh);
    }
    removed
}

// 删除网格中指定的单个顶点并安全重连相邻三角形（不允许删成少于 4 个顶点或导致翻面）
pub fn remove_mesh_vertex(mesh: &mut MeshAttachment, vertex_idx: usize) -> bool {
    if vertex_idx >= mesh.vertices.len() || active_vertex_count(&mesh.indices) <= 4 {
        return false;
    }
    let mut neighbors: Vec<u32> = Vec::new();
    let v_u32 = vertex_idx as u32;
    for tri in mesh.indices.chunks_exact(3) {
        if tri.contains(&v_u32) {
            for &id in tri {
                if id != v_u32 && !neighbors.contains(&id) {
                    neighbors.push(id);
                }
            }
        }
    }
    if neighbors.is_empty() {
        return false;
    }
    let vp = mesh.vertices[vertex_idx];
    neighbors.sort_by(|&a, &b| {
        let da = dist_sq(vp, mesh.vertices[a as usize]);
        let db = dist_sq(vp, mesh.vertices[b as usize]);
        da.total_cmp(&db)
    });
    for nb in neighbors {
        let nb_idx = nb as usize;
        let new_pos = mesh.vertices[nb_idx];
        let new_uv = mesh.uvs[nb_idx];
        if collapse_preserves_winding(mesh, nb, v_u32, new_pos) {
            apply_edge_collapse(mesh, nb, v_u32, new_pos, new_uv, 0.0);
            compact_unused_vertices(mesh);
            return true;
        }
    }
    false
}

fn pick_best_collapse_edge(mesh: &MeshAttachment) -> Option<(u32, u32, Vec2, Vec2, f32)> {
    let mut edge_counts: HashMap<(u32, u32), u32> = HashMap::new();
    for tri in mesh.indices.chunks_exact(3) {
        for &(a, b) in &[(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let key = if a < b { (a, b) } else { (b, a) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }
    let mut boundary_verts: HashSet<u32> = HashSet::new();
    let mut boundary_adj: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&(a, b), &cnt) in &edge_counts {
        if cnt == 1 {
            boundary_verts.insert(a);
            boundary_verts.insert(b);
            boundary_adj.entry(a).or_default().push(b);
            boundary_adj.entry(b).or_default().push(a);
        }
    }

    let is_flat_boundary = |v: u32| -> bool {
        let Some(adj) = boundary_adj.get(&v) else { return false };
        if adj.len() != 2 {
            return false;
        }
        let p = mesh.vertices[v as usize];
        let a = mesh.vertices[adj[0] as usize];
        let b = mesh.vertices[adj[1] as usize];
        let d1 = Vec2::new(a.x - p.x, a.y - p.y);
        let d2 = Vec2::new(b.x - p.x, b.y - p.y);
        let l1 = d1.length();
        let l2 = d2.length();
        if l1 < 1e-4 || l2 < 1e-4 {
            return true;
        }
        // 共线边界点夹角接近 180°（点积接近 -1），可安全合并而不改变外轮廓拐角
        ((d1.x * d2.x + d1.y * d2.y) / (l1 * l2)) < -0.96
    };

    let mut best: Option<(f32, u32, u32, Vec2, Vec2, f32)> = None;
    for &(a, b) in edge_counts.keys() {
        let (ai, bi) = (a as usize, b as usize);
        if ai >= mesh.vertices.len() || bi >= mesh.vertices.len() {
            continue;
        }
        let ba = boundary_verts.contains(&a);
        let bb = boundary_verts.contains(&b);
        let len = dist_sq(mesh.vertices[ai], mesh.vertices[bi]).sqrt();

        let cand = match (ba, bb) {
            (false, false) => Some((
                len,
                a,
                b,
                mesh.vertices[ai].lerp(mesh.vertices[bi], 0.5),
                mesh.uvs[ai].lerp(mesh.uvs[bi], 0.5),
                0.5,
            )),
            (true, false) => Some((len * 1.15, a, b, mesh.vertices[ai], mesh.uvs[ai], 0.0)),
            (false, true) => Some((len * 1.15, b, a, mesh.vertices[bi], mesh.uvs[bi], 0.0)),
            (true, true) => {
                // 仅允许坍缩共线直线上的细分边界点，保护所有真实拐角
                if edge_counts.get(&(a, b)).copied().unwrap_or(0) != 1 {
                    None
                } else if is_flat_boundary(b) {
                    Some((len * 1.35, a, b, mesh.vertices[ai], mesh.uvs[ai], 0.0))
                } else if is_flat_boundary(a) {
                    Some((len * 1.35, b, a, mesh.vertices[bi], mesh.uvs[bi], 0.0))
                } else {
                    None
                }
            }
        };

        if let Some((cost, keep, drop, pos, uv, t_blend)) = cand {
            if best.is_some_and(|b_cur| cost >= b_cur.0) {
                continue;
            }
            if collapse_preserves_winding(mesh, keep, drop, pos) {
                best = Some((cost, keep, drop, pos, uv, t_blend));
            }
        }
    }
    best.map(|(_, keep, drop, pos, uv, t)| (keep, drop, pos, uv, t))
}

fn collapse_preserves_winding(mesh: &MeshAttachment, keep: u32, drop: u32, new_pos: Vec2) -> bool {
    let mut survived = 0usize;
    for tri in mesh.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0], tri[1], tri[2]);
        let has_k = i0 == keep || i1 == keep || i2 == keep;
        let has_d = i0 == drop || i1 == drop || i2 == drop;
        if has_k && has_d {
            continue;
        }
        survived += 1;
        if !has_k && !has_d {
            continue;
        }
        let old_area = cross2(
            mesh.vertices[i0 as usize],
            mesh.vertices[i1 as usize],
            mesh.vertices[i2 as usize],
        );
        let p = |id: u32| if id == keep || id == drop { new_pos } else { mesh.vertices[id as usize] };
        let new_area = cross2(p(i0), p(i1), p(i2));
        if old_area.abs() > 1e-4 && (new_area * old_area <= 0.0 || new_area.abs() < 1e-3) {
            return false;
        }
    }
    survived >= 2
}

fn apply_edge_collapse(
    mesh: &mut MeshAttachment,
    keep: u32,
    drop: u32,
    new_pos: Vec2,
    new_uv: Vec2,
    t_blend: f32,
) {
    let ki = keep as usize;
    let di = drop as usize;
    mesh.vertices[ki] = new_pos;
    mesh.uvs[ki] = new_uv;
    if t_blend > 1e-4 && mesh.weights.len() == mesh.vertices.len() {
        let mut map: HashMap<usize, (f32, Vec2)> = HashMap::new();
        for &(list, f) in &[(&mesh.weights[ki], 1.0 - t_blend), (&mesh.weights[di], t_blend)] {
            for bw in list {
                let c = bw.weight * f;
                let e = map.entry(bw.bone_index).or_insert((0.0, Vec2::ZERO));
                e.0 += c;
                e.1.x += bw.local_pos.x * c;
                e.1.y += bw.local_pos.y * c;
            }
        }
        let mut blended: Vec<BoneWeight> = map
            .into_iter()
            .filter(|&(_, (w, _))| w >= 0.004)
            .map(|(bone_index, (w, ps))| BoneWeight {
                bone_index,
                weight: w,
                local_pos: Vec2::new(ps.x / w, ps.y / w),
            })
            .collect();
        blended.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        blended.truncate(4);
        let sum: f32 = blended.iter().map(|b| b.weight).sum();
        if sum > 1e-6 {
            for b in &mut blended {
                b.weight /= sum;
            }
        }
        if !blended.is_empty() {
            mesh.weights[ki] = blended;
        }
    }

    let mut next_indices = Vec::with_capacity(mesh.indices.len());
    for tri in mesh.indices.chunks_exact(3) {
        let a = if tri[0] == drop { keep } else { tri[0] };
        let b = if tri[1] == drop { keep } else { tri[1] };
        let c = if tri[2] == drop { keep } else { tri[2] };
        if a != b && b != c && c != a {
            next_indices.extend_from_slice(&[a, b, c]);
        }
    }
    mesh.indices = next_indices;
}

fn compact_unused_vertices(mesh: &mut MeshAttachment) {
    let has_weights = mesh.weights.len() == mesh.vertices.len() && !mesh.weights.is_empty();
    let mut remap: HashMap<u32, u32> = HashMap::new();
    let mut new_v = Vec::new();
    let mut new_uv = Vec::new();
    let mut new_w = Vec::new();
    let mut new_i = Vec::with_capacity(mesh.indices.len());

    for &old in &mesh.indices {
        let mapped = *remap.entry(old).or_insert_with(|| {
            let idx = new_v.len() as u32;
            let oi = old as usize;
            new_v.push(mesh.vertices[oi]);
            new_uv.push(mesh.uvs[oi]);
            if has_weights {
                new_w.push(mesh.weights[oi].clone());
            }
            idx
        });
        new_i.push(mapped);
    }
    mesh.vertices = new_v;
    mesh.uvs = new_uv;
    if has_weights {
        mesh.weights = new_w;
    }
    mesh.indices = new_i;
}

fn active_vertex_count(indices: &[u32]) -> usize {
    let set: HashSet<u32> = indices.iter().copied().collect();
    set.len()
}

#[inline]
fn dist_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Color;
    use crate::mesh_ops::{region_to_mesh, subdivide_mesh_uniform};

    #[test]
    fn subdivide_and_unsubdivide_preserves_mesh_validity() {
        let reg = RegionAttachment {
            name: "test".to_string(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 100.0,
            height: 100.0,
            color: Color::WHITE,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        };
        let mut mesh = region_to_mesh(&reg, 2, 2);
        assert_eq!(mesh.vertices.len(), 9);
        assert!(subdivide_mesh_uniform(&mut mesh));
        assert_eq!(mesh.vertices.len(), 25);

        let removed = unsubdivide_mesh(&mut mesh, 0.5);
        assert!(removed >= 8);
        assert!(mesh.vertices.len() <= 14);
        assert_eq!(mesh.vertices.len(), mesh.uvs.len());
        assert!(mesh.indices.len() >= 6);
        assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
    }

    #[test]
    fn autofit_culls_transparent_corners() {
        let reg = RegionAttachment {
            name: "disc".to_string(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 64.0,
            height: 64.0,
            color: Color::WHITE,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        };
        let mut rgba = vec![0u8; 64 * 64 * 4];
        for y in 16..48 {
            for x in 16..48 {
                let dx = x as f32 - 32.0;
                let dy = y as f32 - 32.0;
                if dx * dx + dy * dy <= 14.0 * 14.0 {
                    let p = (y * 64 + x) * 4;
                    rgba[p + 3] = 255;
                }
            }
        }
        let mesh = autofit_region_to_mesh(&reg, 64, 64, &rgba, 6, 6, 8);
        assert!(mesh.indices.len() < 6 * 6 * 6);
        assert!(mesh.vertices.len() >= 4);
    }
}
