// 网格细分生成、交互式边/面细分、蒙皮权重自动绑定、笔刷涂抹与拉普拉斯平滑算法

use crate::math::{Affine2D, Vec2};
use crate::model::{BoneWeight, MeshAttachment, RegionAttachment};
use std::collections::HashMap;

// 权重笔刷绘制操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightBrushOp {
    Add,
    Subtract,
    Replace,
}

// 将矩形附件细分为 cols x rows 格子的可变形三角形网格
pub fn region_to_mesh(region: &RegionAttachment, cols: usize, rows: usize) -> MeshAttachment {
    let cols = cols.clamp(1, 32);
    let rows = rows.clamp(1, 32);
    let att_mat = Affine2D::from_trs(region.x, region.y, region.rotation, 1.0, 1.0);
    let [u0, v0, u1, v1] = region.uv;

    let mut vertices = Vec::with_capacity((cols + 1) * (rows + 1));
    let mut uvs = Vec::with_capacity((cols + 1) * (rows + 1));
    for r in 0..=rows {
        let fy = r as f32 / rows as f32;
        let ly = (0.5 - fy) * region.height;
        let v = v0 + (v1 - v0) * fy;
        for c in 0..=cols {
            let fx = c as f32 / cols as f32;
            let lx = (fx - 0.5) * region.width;
            let u = u0 + (u1 - u0) * fx;
            vertices.push(att_mat.transform_point(Vec2::new(lx, ly)));
            uvs.push(Vec2::new(u, v));
        }
    }

    let mut indices = Vec::with_capacity(cols * rows * 6);
    let stride = (cols + 1) as u32;
    for r in 0..rows as u32 {
        for c in 0..cols as u32 {
            let tl = r * stride + c;
            let tr = tl + 1;
            let bl = (r + 1) * stride + c;
            let br = bl + 1;
            indices.extend_from_slice(&[tl, bl, br, tl, br, tr]);
        }
    }

    MeshAttachment {
        name: region.name.clone(),
        vertices,
        uvs,
        indices,
        weights: Vec::new(),
        color: region.color,
        texture_id: region.texture_id,
        parent_mesh: None,
    }
}

// 整体 1 分 4 均匀网格细分（共享边复用中点，同步线性插值 UV 与蒙皮权重，杜绝 T 型裂缝）
pub fn subdivide_mesh_uniform(mesh: &mut MeshAttachment) -> bool {
    if mesh.indices.len() < 3 || mesh.vertices.len() > 4096 {
        return false;
    }
    let has_weights = !mesh.weights.is_empty() && mesh.weights.len() == mesh.vertices.len();
    let old_indices = mesh.indices.clone();
    let mut edge_mid: HashMap<(u32, u32), u32> = HashMap::with_capacity(old_indices.len());
    let mut new_indices = Vec::with_capacity(old_indices.len() * 4);

    let mut get_mid = |mesh: &mut MeshAttachment, a: u32, b: u32| -> u32 {
        let key = if a < b { (a, b) } else { (b, a) };
        if let Some(&idx) = edge_mid.get(&key) {
            return idx;
        }
        let (ia, ib) = (a as usize, b as usize);
        let pos = mesh.vertices[ia].lerp(mesh.vertices[ib], 0.5);
        let uv = mesh.uvs[ia].lerp(mesh.uvs[ib], 0.5);
        let idx = mesh.vertices.len() as u32;
        mesh.vertices.push(pos);
        mesh.uvs.push(uv);
        if has_weights {
            let blended = blend_bone_weights(&[(&mesh.weights[ia], 0.5), (&mesh.weights[ib], 0.5)]);
            mesh.weights.push(blended);
        }
        edge_mid.insert(key, idx);
        idx
    };

    for tri in old_indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0], tri[1], tri[2]);
        let vlen = mesh.vertices.len() as u32;
        if i0 >= vlen || i1 >= vlen || i2 >= vlen {
            continue;
        }
        let m01 = get_mid(mesh, i0, i1);
        let m12 = get_mid(mesh, i1, i2);
        let m20 = get_mid(mesh, i2, i0);
        new_indices.extend_from_slice(&[
            i0, m01, m20,
            m01, i1, m12,
            m20, m12, i2,
            m01, m12, m20,
        ]);
    }
    mesh.indices = new_indices;
    true
}

// 拆分指定网格边 (v_a, v_b) 并插入新顶点，相邻 1~2 个三角面同步一分为二且保持拓扑闭合
pub fn split_mesh_edge(mesh: &mut MeshAttachment, v_a: u32, v_b: u32, t: f32) -> Option<usize> {
    let (ia, ib) = (v_a as usize, v_b as usize);
    if ia >= mesh.vertices.len() || ib >= mesh.vertices.len() || ia == ib {
        return None;
    }
    let t = t.clamp(0.1, 0.9);
    let has_weights = !mesh.weights.is_empty() && mesh.weights.len() == mesh.vertices.len();

    let new_idx = mesh.vertices.len();
    let new_u32 = new_idx as u32;
    let pos = mesh.vertices[ia].lerp(mesh.vertices[ib], t);
    let uv = mesh.uvs[ia].lerp(mesh.uvs[ib], t);
    mesh.vertices.push(pos);
    mesh.uvs.push(uv);
    if has_weights {
        let blended = blend_bone_weights(&[(&mesh.weights[ia], 1.0 - t), (&mesh.weights[ib], t)]);
        mesh.weights.push(blended);
    }

    let old_indices = std::mem::take(&mut mesh.indices);
    let mut out = Vec::with_capacity(old_indices.len() + 6);
    let mut split_any = false;

    for tri in old_indices.chunks_exact(3) {
        let [i0, i1, i2] = [tri[0], tri[1], tri[2]];
        if (i0 == v_a && i1 == v_b) || (i0 == v_b && i1 == v_a) {
            out.extend_from_slice(&[i0, new_u32, i2, new_u32, i1, i2]);
            split_any = true;
        } else if (i1 == v_a && i2 == v_b) || (i1 == v_b && i2 == v_a) {
            out.extend_from_slice(&[i0, i1, new_u32, i0, new_u32, i2]);
            split_any = true;
        } else if (i2 == v_a && i0 == v_b) || (i2 == v_b && i0 == v_a) {
            out.extend_from_slice(&[i0, i1, new_u32, new_u32, i1, i2]);
            split_any = true;
        } else {
            out.extend_from_slice(&[i0, i1, i2]);
        }
    }

    mesh.indices = out;
    if !split_any {
        mesh.vertices.pop();
        mesh.uvs.pop();
        if has_weights {
            mesh.weights.pop();
        }
        return None;
    }
    Some(new_idx)
}

// 在指定三角面内部按重心坐标 (w0, w1, w2) 插入新顶点并将该三角面一分为三
pub fn insert_point_in_triangle(
    mesh: &mut MeshAttachment,
    tri_idx: usize,
    bary: [f32; 3],
) -> Option<usize> {
    let base = tri_idx * 3;
    if base + 2 >= mesh.indices.len() {
        return None;
    }
    let (i0, i1, i2) = (
        mesh.indices[base] as usize,
        mesh.indices[base + 1] as usize,
        mesh.indices[base + 2] as usize,
    );
    if i0 >= mesh.vertices.len() || i1 >= mesh.vertices.len() || i2 >= mesh.vertices.len() {
        return None;
    }
    let sum = (bary[0] + bary[1] + bary[2]).max(1e-6);
    let (w0, w1, w2) = (bary[0] / sum, bary[1] / sum, bary[2] / sum);
    let has_weights = !mesh.weights.is_empty() && mesh.weights.len() == mesh.vertices.len();

    let new_idx = mesh.vertices.len();
    let new_u32 = new_idx as u32;
    let pos = Vec2::new(
        mesh.vertices[i0].x * w0 + mesh.vertices[i1].x * w1 + mesh.vertices[i2].x * w2,
        mesh.vertices[i0].y * w0 + mesh.vertices[i1].y * w1 + mesh.vertices[i2].y * w2,
    );
    let uv = Vec2::new(
        mesh.uvs[i0].x * w0 + mesh.uvs[i1].x * w1 + mesh.uvs[i2].x * w2,
        mesh.uvs[i0].y * w0 + mesh.uvs[i1].y * w1 + mesh.uvs[i2].y * w2,
    );
    mesh.vertices.push(pos);
    mesh.uvs.push(uv);
    if has_weights {
        let blended = blend_bone_weights(&[
            (&mesh.weights[i0], w0),
            (&mesh.weights[i1], w1),
            (&mesh.weights[i2], w2),
        ]);
        mesh.weights.push(blended);
    }

    let (u0, u1, u2) = (i0 as u32, i1 as u32, i2 as u32);
    mesh.indices[base] = u0;
    mesh.indices[base + 1] = u1;
    mesh.indices[base + 2] = new_u32;
    mesh.indices.extend_from_slice(&[u1, u2, new_u32, u2, u0, new_u32]);
    Some(new_idx)
}

// 计算单个世界坐标顶点对候选骨骼的距离反比权重（按 max_bones 与衰减指数归一化）
fn compute_vertex_distance_weights(
    world_v: Vec2,
    valid_bones: &[usize],
    bone_lengths: &[f32],
    setup_worlds: &[Affine2D],
    max_bones: usize,
    power: f32,
) -> Vec<BoneWeight> {
    let mut scored: Vec<(usize, f32)> = valid_bones
        .iter()
        .map(|&b| {
            let w = setup_worlds[b];
            let a = Vec2::new(w.tx, w.ty);
            let len = bone_lengths.get(b).copied().unwrap_or(30.0).max(8.0);
            let b_tip = w.transform_point(Vec2::new(len, 0.0));
            let dist = point_to_segment_dist(world_v, a, b_tip).max(1.0);
            (b, 1.0 / dist.powf(power))
        })
        .collect();
    scored.sort_by(|x, y| y.1.total_cmp(&x.1));
    scored.truncate(max_bones);

    let sum: f32 = scored.iter().map(|(_, s)| *s).sum();
    let mut v_weights = Vec::with_capacity(scored.len());
    for (b, score) in scored {
        let weight = if sum > 1e-6 { score / sum } else { 1.0 };
        if weight < 0.005 && !v_weights.is_empty() {
            continue;
        }
        let local_pos = setup_worlds[b]
            .inverse()
            .map(|inv| inv.transform_point(world_v))
            .unwrap_or(Vec2::ZERO);
        v_weights.push(BoneWeight {
            bone_index: b,
            weight,
            local_pos,
        });
    }
    normalize_bone_weights(&mut v_weights);
    v_weights
}

pub fn auto_bind_mesh_weights_opts(
    mesh: &mut MeshAttachment,
    slot_bone: usize,
    candidate_bones: &[usize],
    bone_lengths: &[f32],
    setup_worlds: &[Affine2D],
    max_bones: usize,
    falloff_power: f32,
) {
    let Some(&slot_world) = setup_worlds.get(slot_bone) else {
        return;
    };
    let valid_bones: Vec<usize> = candidate_bones
        .iter()
        .copied()
        .filter(|&b| b < setup_worlds.len())
        .collect();
    if valid_bones.is_empty() {
        return;
    }
    let max_bones = max_bones.clamp(1, 4);
    let power = falloff_power.clamp(1.0, 6.0);

    let mut all_weights = Vec::with_capacity(mesh.vertices.len());
    for &local_v in &mesh.vertices {
        let world_v = slot_world.transform_point(local_v);
        all_weights.push(compute_vertex_distance_weights(
            world_v,
            &valid_bones,
            bone_lengths,
            setup_worlds,
            max_bones,
            power,
        ));
    }
    mesh.weights = all_weights;
}

// 仅对指定顶点子集按候选多骨骼距离自动分配权重，其余未选中顶点的权重保持不变
#[allow(clippy::too_many_arguments)]
pub fn auto_bind_vertices_weights(
    mesh: &mut MeshAttachment,
    slot_bone: usize,
    vertex_indices: &[usize],
    candidate_bones: &[usize],
    bone_lengths: &[f32],
    setup_worlds: &[Affine2D],
    max_bones: usize,
    falloff_power: f32,
) {
    if vertex_indices.is_empty() {
        return;
    }
    let valid_bones: Vec<usize> = candidate_bones
        .iter()
        .copied()
        .filter(|&b| b < setup_worlds.len())
        .collect();
    if valid_bones.is_empty() {
        return;
    }
    ensure_mesh_weights_initialized(mesh, slot_bone, setup_worlds);
    let max_bones = max_bones.clamp(1, 4);
    let power = falloff_power.clamp(1.0, 6.0);
    for &vi in vertex_indices {
        if vi >= mesh.vertices.len() || vi >= mesh.weights.len() {
            continue;
        }
        let world_v = vertex_setup_world(mesh, vi, slot_bone, setup_worlds);
        mesh.weights[vi] = compute_vertex_distance_weights(
            world_v,
            &valid_bones,
            bone_lengths,
            setup_worlds,
            max_bones,
            power,
        );
    }
}

// 确保刚性网格已初始化为绑定到所属插槽骨骼的 100% 权重（无视觉跳变）
pub fn ensure_mesh_weights_initialized(
    mesh: &mut MeshAttachment,
    slot_bone: usize,
    setup_worlds: &[Affine2D],
) {
    if mesh.weights.len() == mesh.vertices.len() && !mesh.weights.is_empty() {
        return;
    }
    let Some(&slot_world) = setup_worlds.get(slot_bone) else {
        return;
    };
    let slot_inv = slot_world.inverse();
    mesh.weights = mesh
        .vertices
        .iter()
        .map(|&v| {
            let world_v = slot_world.transform_point(v);
            let local_pos = slot_inv.map(|inv| inv.transform_point(world_v)).unwrap_or(v);
            vec![BoneWeight {
                bone_index: slot_bone,
                weight: 1.0,
                local_pos,
            }]
        })
        .collect();
}

// 对单个顶点涂抹或直接设定指定骨骼的蒙皮权重，并按比例归一化其余骨骼权重
#[allow(clippy::too_many_arguments)]
pub fn paint_vertex_weight(
    mesh: &mut MeshAttachment,
    vertex_idx: usize,
    slot_bone: usize,
    target_bone: usize,
    op: WeightBrushOp,
    strength: f32,
    setup_worlds: &[Affine2D],
) {
    if vertex_idx >= mesh.vertices.len() || target_bone >= setup_worlds.len() {
        return;
    }
    ensure_mesh_weights_initialized(mesh, slot_bone, setup_worlds);
    let world_v = vertex_setup_world(mesh, vertex_idx, slot_bone, setup_worlds);
    let target_local = setup_worlds[target_bone]
        .inverse()
        .map(|inv| inv.transform_point(world_v))
        .unwrap_or(Vec2::ZERO);

    let list = &mut mesh.weights[vertex_idx];
    let cur_w = list
        .iter()
        .find(|bw| bw.bone_index == target_bone)
        .map(|bw| bw.weight)
        .unwrap_or(0.0);

    let desired = match op {
        WeightBrushOp::Add => (cur_w + strength).clamp(0.0, 1.0),
        WeightBrushOp::Subtract => (cur_w - strength).clamp(0.0, 1.0),
        WeightBrushOp::Replace => strength.clamp(0.0, 1.0),
    };

    // 若唯一骨骼试图减到 0，保留至少一根归属骨骼防止顶点飞回原点
    let other_count = list.iter().filter(|bw| bw.bone_index != target_bone).count();
    let new_w = if other_count == 0 && desired < 0.01 {
        if target_bone != slot_bone && slot_bone < setup_worlds.len() {
            let slot_local = setup_worlds[slot_bone]
                .inverse()
                .map(|inv| inv.transform_point(world_v))
                .unwrap_or(mesh.vertices[vertex_idx]);
            list.push(BoneWeight {
                bone_index: slot_bone,
                weight: 1.0,
                local_pos: slot_local,
            });
            0.0
        } else {
            1.0
        }
    } else {
        desired
    };

    let other_sum: f32 = list
        .iter()
        .filter(|bw| bw.bone_index != target_bone)
        .map(|bw| bw.weight)
        .sum();
    let rem = (1.0 - new_w).max(0.0);
    if other_sum > 1e-6 {
        let scale = rem / other_sum;
        for bw in list.iter_mut() {
            if bw.bone_index != target_bone {
                bw.weight *= scale;
            }
        }
    }

    if let Some(existing) = list.iter_mut().find(|bw| bw.bone_index == target_bone) {
        existing.weight = new_w;
        existing.local_pos = target_local;
    } else if new_w > 0.004 {
        list.push(BoneWeight {
            bone_index: target_bone,
            weight: new_w,
            local_pos: target_local,
        });
    }

    list.retain(|bw| bw.weight >= 0.004);
    list.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    list.truncate(4);
    normalize_bone_weights(list);
}

// 沿网格邻接边平滑顶点权重（可作用于全网格或笔刷覆盖的局部顶点集）
pub fn smooth_mesh_weights(
    mesh: &mut MeshAttachment,
    slot_bone: usize,
    vertex_factors: Option<&[(usize, f32)]>,
    global_factor: f32,
    setup_worlds: &[Affine2D],
) {
    if mesh.vertices.is_empty() || mesh.weights.len() != mesh.vertices.len() {
        return;
    }
    let vlen = mesh.vertices.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); vlen];
    for tri in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        if a < vlen && b < vlen && c < vlen {
            push_unique(&mut adj[a], b);
            push_unique(&mut adj[a], c);
            push_unique(&mut adj[b], a);
            push_unique(&mut adj[b], c);
            push_unique(&mut adj[c], a);
            push_unique(&mut adj[c], b);
        }
    }

    let snapshot = mesh.weights.clone();
    let targets: Vec<(usize, f32)> = match vertex_factors {
        Some(list) => list.to_vec(),
        None => (0..vlen).map(|i| (i, global_factor)).collect(),
    };

    for (vi, raw_f) in targets {
        if vi >= vlen || adj[vi].is_empty() {
            continue;
        }
        let f = raw_f.clamp(0.0, 1.0);
        if f <= 1e-4 {
            continue;
        }
        let world_v = vertex_setup_world(mesh, vi, slot_bone, setup_worlds);
        let mut accum: HashMap<usize, f32> = HashMap::new();
        for bw in &snapshot[vi] {
            *accum.entry(bw.bone_index).or_insert(0.0) += bw.weight * (1.0 - f);
        }
        let nbr_share = f / adj[vi].len() as f32;
        for &nb in &adj[vi] {
            for bw in &snapshot[nb] {
                *accum.entry(bw.bone_index).or_insert(0.0) += bw.weight * nbr_share;
            }
        }

        let mut next: Vec<BoneWeight> = accum
            .into_iter()
            .filter(|&(b, w)| w >= 0.004 && b < setup_worlds.len())
            .map(|(b, w)| {
                let local_pos = setup_worlds[b]
                    .inverse()
                    .map(|inv| inv.transform_point(world_v))
                    .unwrap_or(Vec2::ZERO);
                BoneWeight {
                    bone_index: b,
                    weight: w,
                    local_pos,
                }
            })
            .collect();
        next.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        next.truncate(4);
        normalize_bone_weights(&mut next);
        if !next.is_empty() {
            mesh.weights[vi] = next;
        }
    }
}

// 在 Setup 态移动已蒙皮顶点后，同步刷新该顶点在所有绑定骨骼下的局部坐标
pub fn sync_vertex_weights_after_move(
    mesh: &mut MeshAttachment,
    vertex_idx: usize,
    slot_bone: usize,
    setup_worlds: &[Affine2D],
) {
    let (Some(&local_v), Some(&slot_world)) =
        (mesh.vertices.get(vertex_idx), setup_worlds.get(slot_bone))
    else {
        return;
    };
    let Some(list) = mesh.weights.get_mut(vertex_idx) else {
        return;
    };
    let world_v = slot_world.transform_point(local_v);
    for bw in list.iter_mut() {
        if let Some(inv) = setup_worlds.get(bw.bone_index).and_then(|w| w.inverse()) {
            bw.local_pos = inv.transform_point(world_v);
        }
    }
}

fn vertex_setup_world(
    mesh: &MeshAttachment,
    vi: usize,
    slot_bone: usize,
    setup_worlds: &[Affine2D],
) -> Vec2 {
    if let Some(list) = mesh.weights.get(vi)
        && !list.is_empty()
    {
        let mut acc = Vec2::ZERO;
        for bw in list {
            if let Some(&w) = setup_worlds.get(bw.bone_index) {
                let p = w.transform_point(bw.local_pos);
                acc.x += p.x * bw.weight;
                acc.y += p.y * bw.weight;
            }
        }
        return acc;
    }
    setup_worlds
        .get(slot_bone)
        .map(|w| w.transform_point(mesh.vertices[vi]))
        .unwrap_or(mesh.vertices[vi])
}

pub(crate) fn blend_bone_weights(inputs: &[(&[BoneWeight], f32)]) -> Vec<BoneWeight> {
    let mut map: HashMap<usize, (f32, Vec2)> = HashMap::new();
    for &(list, factor) in inputs {
        if factor <= 1e-6 {
            continue;
        }
        for bw in list {
            let contrib = bw.weight * factor;
            let entry = map.entry(bw.bone_index).or_insert((0.0, Vec2::ZERO));
            entry.0 += contrib;
            entry.1.x += bw.local_pos.x * contrib;
            entry.1.y += bw.local_pos.y * contrib;
        }
    }
    let mut out: Vec<BoneWeight> = map
        .into_iter()
        .filter(|&(_, (w, _))| w >= 0.004)
        .map(|(bone_index, (w, pos_sum))| BoneWeight {
            bone_index,
            weight: w,
            local_pos: Vec2::new(pos_sum.x / w, pos_sum.y / w),
        })
        .collect();
    out.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    out.truncate(4);
    normalize_bone_weights(&mut out);
    out
}

fn normalize_bone_weights(list: &mut [BoneWeight]) {
    let sum: f32 = list.iter().map(|bw| bw.weight).sum();
    if sum > 1e-6 {
        for bw in list.iter_mut() {
            bw.weight /= sum;
        }
    }
}

fn push_unique(vec: &mut Vec<usize>, val: usize) {
    if !vec.contains(&val) {
        vec.push(val);
    }
}

fn point_to_segment_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-6 {
        return Vec2::new(p.x - a.x, p.y - a.y).length();
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.x + dx * t;
    let proj_y = a.y + dy * t;
    Vec2::new(p.x - proj_x, p.y - proj_y).length()
}
