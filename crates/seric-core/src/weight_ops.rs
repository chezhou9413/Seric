// 高级蒙皮权重运算：修剪碎权重、对称镜像权重与相邻网格接缝缝合

use crate::math::{Affine2D, Vec2};
use crate::mesh_ops::ensure_mesh_weights_initialized;
use crate::model::{BoneData, BoneWeight, MeshAttachment};
use crate::runtime::compute_setup_worlds;
use std::collections::{HashMap, HashSet};

// 清理小于阈值的微小影响骨并限制每顶点最大影响骨数，随后重新归一化
pub fn prune_mesh_weights(
    mesh: &mut MeshAttachment,
    min_weight: f32,
    max_influences: usize,
) -> usize {
    let limit = max_influences.max(1);
    let mut pruned = 0usize;
    for vw in &mut mesh.weights {
        if vw.is_empty() {
            continue;
        }
        let before = vw.len();
        vw.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        // 至少保留权重最大的 1 根骨骼，避免顶点失去全部绑定
        let top = vw[0];
        vw.retain(|w| w.weight >= min_weight);
        if vw.is_empty() {
            vw.push(top);
        }
        if vw.len() > limit {
            vw.truncate(limit);
        }
        let sum: f32 = vw.iter().map(|w| w.weight).sum();
        if sum > 1e-6 {
            for w in vw.iter_mut() {
                w.weight /= sum;
            }
        }
        pruned += before.saturating_sub(vw.len());
    }
    pruned
}

// 将网格权重按 X 轴（默认 X = 0）从源侧对称镜像映射到目标侧，自动配对左右骨骼
pub fn mirror_mesh_weights(
    mesh: &mut MeshAttachment,
    slot_bone: usize,
    bones: &[BoneData],
    axis_x: f32,
    source_left_to_right: bool,
) -> usize {
    if mesh.vertices.is_empty() || bones.is_empty() {
        return 0;
    }
    let setup_worlds = compute_setup_worlds(bones);
    if mesh.weights.len() != mesh.vertices.len() {
        ensure_mesh_weights_initialized(mesh, slot_bone, &setup_worlds);
    }
    let bone_map = build_symmetric_bone_map(bones, &setup_worlds, axis_x);
    let slot_world = setup_worlds.get(slot_bone).copied().unwrap_or_default();

    // 计算所有顶点在装配世界空间下的位置，方便跨越不同局部坐标精准配对
    let world_pts: Vec<Vec2> = mesh
        .vertices
        .iter()
        .map(|v| slot_world.transform_point(*v))
        .collect();

    let mut mirrored_count = 0usize;
    let orig_weights = mesh.weights.clone();
    for (vi, &pt) in world_pts.iter().enumerate() {
        let is_target = if source_left_to_right {
            pt.x > axis_x + 1e-2
        } else {
            pt.x < axis_x - 1e-2
        };
        if !is_target {
            continue;
        }
        let mirror_pt = Vec2::new(axis_x * 2.0 - pt.x, pt.y);
        let Some((src_vi, _)) = world_pts
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != vi)
            .map(|(j, p)| (j, (p.x - mirror_pt.x).hypot(p.y - mirror_pt.y)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            continue;
        };
        let src = &orig_weights[src_vi];
        if src.is_empty() {
            continue;
        }
        mesh.weights[vi] = remap_mirrored_weights(src, pt, &bone_map, &setup_worlds);
        mirrored_count += 1;
    }
    mirrored_count
}

// 跨对称网格镜像权重：将源网格（如 arm_L）的蒙皮权重按 X 轴镜像映射到目标对称网格（如 arm_R）
pub fn mirror_weights_between_meshes(
    src_mesh: &MeshAttachment,
    src_slot_bone: usize,
    dst_mesh: &mut MeshAttachment,
    dst_slot_bone: usize,
    bones: &[BoneData],
    axis_x: f32,
) -> usize {
    if src_mesh.vertices.is_empty() || dst_mesh.vertices.is_empty() || bones.is_empty() {
        return 0;
    }
    let setup_worlds = compute_setup_worlds(bones);
    let bone_map = build_symmetric_bone_map(bones, &setup_worlds, axis_x);
    let src_world = setup_worlds.get(src_slot_bone).copied().unwrap_or_default();
    let dst_world = setup_worlds.get(dst_slot_bone).copied().unwrap_or_default();

    let src_pts: Vec<Vec2> = src_mesh
        .vertices
        .iter()
        .map(|v| src_world.transform_point(*v))
        .collect();
    if dst_mesh.weights.len() != dst_mesh.vertices.len() {
        dst_mesh.weights.resize_with(dst_mesh.vertices.len(), Vec::new);
    }

    let mut mirrored = 0usize;
    for (vi, &v) in dst_mesh.vertices.iter().enumerate() {
        let pt = dst_world.transform_point(v);
        let mirror_pt = Vec2::new(axis_x * 2.0 - pt.x, pt.y);
        let Some((src_vi, _)) = src_pts
            .iter()
            .enumerate()
            .map(|(j, p)| (j, (p.x - mirror_pt.x).hypot(p.y - mirror_pt.y)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            continue;
        };
        let fallback_rigid = [BoneWeight {
            bone_index: src_slot_bone,
            weight: 1.0,
            local_pos: src_mesh.vertices[src_vi],
        }];
        let src_weights: &[BoneWeight] = src_mesh
            .weights
            .get(src_vi)
            .filter(|w| !w.is_empty())
            .map(Vec::as_slice)
            .unwrap_or(&fallback_rigid);
        dst_mesh.weights[vi] = remap_mirrored_weights(src_weights, pt, &bone_map, &setup_worlds);
        mirrored += 1;
    }
    mirrored
}

fn remap_mirrored_weights(
    src: &[BoneWeight],
    target_world_pt: Vec2,
    bone_map: &HashMap<usize, usize>,
    setup_worlds: &[Affine2D],
) -> Vec<BoneWeight> {
    let mut dedup: Vec<BoneWeight> = Vec::with_capacity(src.len());
    for w in src {
        let mapped_bone = bone_map.get(&w.bone_index).copied().unwrap_or(w.bone_index);
        if let Some(existing) = dedup.iter_mut().find(|d| d.bone_index == mapped_bone) {
            existing.weight += w.weight;
        } else {
            let target_bone_world = setup_worlds.get(mapped_bone).copied().unwrap_or_default();
            let local = target_bone_world
                .inverse()
                .unwrap_or_default()
                .transform_point(target_world_pt);
            dedup.push(BoneWeight {
                bone_index: mapped_bone,
                weight: w.weight,
                local_pos: local,
            });
        }
    }
    let sum: f32 = dedup.iter().map(|w| w.weight).sum();
    if sum > 1e-6 {
        for w in &mut dedup {
            w.weight /= sum;
        }
    }
    dedup
}

// 缝合相邻网格接缝处的边界顶点权重（将在世界空间距离小于 tolerance 的边界点同步为源网格权重）
pub fn weld_seam_weights(
    target_mesh: &mut MeshAttachment,
    target_slot_bone: usize,
    source_meshes: &[(usize, &MeshAttachment)],
    bones: &[BoneData],
    tolerance: f32,
) -> usize {
    if target_mesh.vertices.is_empty() || source_meshes.is_empty() || bones.is_empty() {
        return 0;
    }
    let setup_worlds = compute_setup_worlds(bones);
    let target_world = setup_worlds.get(target_slot_bone).copied().unwrap_or_default();
    if target_mesh.weights.len() != target_mesh.vertices.len() {
        target_mesh.weights.resize_with(target_mesh.vertices.len(), Vec::new);
    }

    // 收集源网格全部世界空间已绑权重的顶点
    let mut source_samples: Vec<(Vec2, &[BoneWeight])> = Vec::new();
    for &(src_bone, src_mesh) in source_meshes {
        let sw = setup_worlds.get(src_bone).copied().unwrap_or_default();
        for (vi, &v) in src_mesh.vertices.iter().enumerate() {
            if let Some(ws) = src_mesh.weights.get(vi)
                && !ws.is_empty()
            {
                source_samples.push((sw.transform_point(v), ws.as_slice()));
            }
        }
    }
    if source_samples.is_empty() {
        return 0;
    }

    let boundary = boundary_vertex_set(&target_mesh.indices);
    let tol = tolerance.max(0.5);
    let mut welded = 0usize;
    for (vi, &v) in target_mesh.vertices.iter().enumerate() {
        if !boundary.is_empty() && !boundary.contains(&vi) {
            continue;
        }
        let wp = target_world.transform_point(v);
        let best = source_samples
            .iter()
            .map(|(sp, ws)| ((sp.x - wp.x).hypot(sp.y - wp.y), *ws))
            .filter(|(d, _)| *d <= tol)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, src_ws)) = best else {
            continue;
        };
        let mut rebuilt = Vec::with_capacity(src_ws.len());
        for w in src_ws {
            let bw = setup_worlds.get(w.bone_index).copied().unwrap_or_default();
            let local = bw.inverse().unwrap_or_default().transform_point(wp);
            rebuilt.push(BoneWeight {
                bone_index: w.bone_index,
                weight: w.weight,
                local_pos: local,
            });
        }
        target_mesh.weights[vi] = rebuilt;
        welded += 1;
    }
    welded
}

fn boundary_vertex_set(indices: &[u32]) -> HashSet<usize> {
    let mut edge_counts: HashMap<(u32, u32), usize> = HashMap::new();
    for tri in indices.chunks_exact(3) {
        for &(a, b) in &[(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let key = if a < b { (a, b) } else { (b, a) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }
    let mut out = HashSet::new();
    for ((a, b), count) in edge_counts {
        if count == 1 {
            out.insert(a as usize);
            out.insert(b as usize);
        }
    }
    out
}

// O(B) 零哈希表查询单根骨骼的对称配对骨（优先匹配左右命名，其次按装配世界坐标对称回退）
pub fn find_symmetric_bone(
    bones: &[BoneData],
    setup_worlds: Option<&[Affine2D]>,
    bone_idx: usize,
    axis_x: f32,
) -> usize {
    let Some(bone) = bones.get(bone_idx) else {
        return bone_idx;
    };
    if let Some(flipped) = flip_lr_name(&bone.name) {
        let flipped_lc = flipped.to_lowercase();
        if let Some((j, _)) = bones
            .iter()
            .enumerate()
            .find(|&(j, b)| j != bone_idx && b.name.to_lowercase() == flipped_lc)
        {
            return j;
        }
    }
    let Some(worlds) = setup_worlds else {
        return bone_idx;
    };
    let pos = worlds.get(bone_idx).map(|w| Vec2::new(w.tx, w.ty)).unwrap_or_default();
    if (pos.x - axis_x).abs() <= 2.0 {
        return bone_idx;
    }
    let target = Vec2::new(axis_x * 2.0 - pos.x, pos.y);
    worlds
        .iter()
        .enumerate()
        .filter(|&(j, _)| j != bone_idx)
        .map(|(j, w)| (j, (w.tx - target.x).hypot(w.ty - target.y)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|&(_, dist)| dist <= 24.0)
        .map(|(j, _)| j)
        .unwrap_or(bone_idx)
}

// 按名称左右后缀与空间对称位置构建每根骨骼的对称配对表
pub fn build_symmetric_bone_map(
    bones: &[BoneData],
    setup_worlds: &[Affine2D],
    axis_x: f32,
) -> HashMap<usize, usize> {
    let name_to_idx: HashMap<String, usize> = bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.to_lowercase(), i))
        .collect();
    let mut map = HashMap::new();
    for (i, b) in bones.iter().enumerate() {
        if let Some(flipped) = flip_lr_name(&b.name)
            && let Some(&j) = name_to_idx.get(&flipped.to_lowercase())
        {
            map.insert(i, j);
            continue;
        }
        let pos = setup_worlds.get(i).map(|w| Vec2::new(w.tx, w.ty)).unwrap_or_default();
        if (pos.x - axis_x).abs() <= 2.0 {
            map.insert(i, i);
            continue;
        }
        let target = Vec2::new(axis_x * 2.0 - pos.x, pos.y);
        if let Some((best_j, dist)) = setup_worlds
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .map(|(j, w)| (j, (w.tx - target.x).hypot(w.ty - target.y)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            && dist <= 24.0
        {
            map.insert(i, best_j);
        } else {
            map.insert(i, i);
        }
    }
    map
}

// 翻转常见左右命名标识（_L/_R、.L/.R、Left/Right、左/右）
pub fn flip_lr_name(name: &str) -> Option<String> {
    const PAIRS: [(&str, &str); 10] = [
        ("_L", "_R"),
        ("_R", "_L"),
        ("_l", "_r"),
        ("_r", "_l"),
        (".L", ".R"),
        (".R", ".L"),
        ("Left", "Right"),
        ("Right", "Left"),
        ("left", "right"),
        ("right", "left"),
    ];
    for (a, b) in PAIRS {
        if name.contains(a) {
            return Some(name.replacen(a, b, 1));
        }
    }
    if name.contains('左') {
        return Some(name.replacen('左', "右", 1));
    }
    if name.contains('右') {
        return Some(name.replacen('右', "左", 1));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Color;
    use crate::model::BonePose;

    fn make_bone(name: &str, x: f32, y: f32) -> BoneData {
        BoneData {
            name: name.into(),
            parent: None,
            length: 30.0,
            inherit: Default::default(),
            setup: BonePose { x, y, ..BonePose::default() },
            control: None,
        }
    }

    #[test]
    fn prune_and_mirror_and_weld_mesh_weights_work() {
        let bones = vec![
            make_bone("root", 0.0, 0.0),
            make_bone("arm_L", -40.0, 0.0),
            make_bone("arm_R", 40.0, 0.0),
        ];
        let mut mesh = MeshAttachment {
            name: "body".into(),
            vertices: vec![Vec2::new(-40.0, 0.0), Vec2::new(40.0, 0.0), Vec2::new(0.0, 40.0)],
            uvs: vec![Vec2::ZERO; 3],
            indices: vec![0, 1, 2],
            weights: vec![
                vec![
                    BoneWeight { bone_index: 1, weight: 0.96, local_pos: Vec2::new(0.0, 0.0) },
                    BoneWeight { bone_index: 0, weight: 0.03, local_pos: Vec2::new(-40.0, 0.0) },
                    BoneWeight { bone_index: 2, weight: 0.01, local_pos: Vec2::new(-80.0, 0.0) },
                ],
                Vec::new(),
                vec![BoneWeight { bone_index: 0, weight: 1.0, local_pos: Vec2::new(0.0, 40.0) }],
            ],
            color: Color::WHITE,
            texture_id: 0,
            parent_mesh: None,
        };
        let pruned = prune_mesh_weights(&mut mesh, 0.05, 2);
        assert_eq!(pruned, 2);
        assert_eq!(mesh.weights[0].len(), 1);
        assert!((mesh.weights[0][0].weight - 1.0).abs() < 1e-5);

        let mirrored = mirror_mesh_weights(&mut mesh, 0, &bones, 0.0, true);
        assert_eq!(mirrored, 1);
        assert_eq!(mesh.weights[1][0].bone_index, 2);
        assert!((mesh.weights[1][0].weight - 1.0).abs() < 1e-5);

        let mut sleeve = MeshAttachment {
            name: "sleeve".into(),
            vertices: vec![Vec2::new(40.5, 0.0), Vec2::new(80.0, 0.0), Vec2::new(60.0, 20.0)],
            uvs: vec![Vec2::ZERO; 3],
            indices: vec![0, 1, 2],
            weights: vec![Vec::new(); 3],
            color: Color::WHITE,
            texture_id: 0,
            parent_mesh: None,
        };
        let welded = weld_seam_weights(&mut sleeve, 0, &[(0, &mesh)], &bones, 2.0);
        assert_eq!(welded, 1);
        assert_eq!(sleeve.weights[0][0].bone_index, 2);

        // 跨对称网格镜像：左臂刚性权重镜像到右臂网格自动映射到 arm_R
        let arm_l = MeshAttachment {
            name: "arm_L".into(),
            vertices: vec![Vec2::new(0.0, 0.0), Vec2::new(-10.0, 10.0)],
            uvs: vec![Vec2::ZERO; 2],
            indices: vec![],
            weights: Vec::new(),
            color: Color::WHITE,
            texture_id: 0,
            parent_mesh: None,
        };
        let mut arm_r = MeshAttachment {
            name: "arm_R".into(),
            vertices: vec![Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0)],
            uvs: vec![Vec2::ZERO; 2],
            indices: vec![],
            weights: Vec::new(),
            color: Color::WHITE,
            texture_id: 0,
            parent_mesh: None,
        };
        let cross = mirror_weights_between_meshes(&arm_l, 1, &mut arm_r, 2, &bones, 0.0);
        assert_eq!(cross, 2);
        assert_eq!(arm_r.weights[0][0].bone_index, 2);
        assert!((arm_r.weights[0][0].weight - 1.0).abs() < 1e-5);
    }
}
