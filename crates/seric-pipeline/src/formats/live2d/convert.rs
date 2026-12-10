// Live2D 求值结果转换为 Seric 骨架数据（旋转变形器骨骼层级、ArtMesh 网格、裁剪遮罩、滑块驱动与 FFD 动效）

use super::eval::{EvaluatedModel, MocEvalContext};
use super::moc3::{DeformerKind, Moc3Model};
use super::model3::Model3Bundle;
use super::motion3::{CurveTarget, Motion3Clip, parse_motion3_file};
use seric_core::{
    Affine2D, Animation, Attachment, BlendMode, BoneData, BonePose, BoneTrack, ClippingAttachment,
    Color, Constraint, Curve, DeformTrack, DriverSource, InheritMode, KeyframeColor, KeyframeDeform,
    KeyframeF32, KeyframeVec2, MeshAttachment, PropertyDriverTarget, PropertyTargetKind,
    SkeletonData, Skin, SkinEntry, SliderConstraint, SlotData, SlotTrack, TextureAsset, Vec2,
    compile_skeleton, decompose_affine_to_pose, shortest_angle_diff,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

// 导入统计报告
pub struct Live2DImportReport {
    pub skeleton: SkeletonData,
    pub moc_version: u8,
    pub model_name: String,
    pub bone_count: usize,
    pub artmesh_count: usize,
    pub slot_count: usize,
    pub clipping_count: usize,
    pub skin_count: usize,
    pub slider_count: usize,
    pub anim_count: usize,
    pub texture_count: usize,
}

struct MaskSourceRef {
    slot_index: usize,
    bone_index: usize,
    // 轮廓多边形对应的 (mask_artmesh_idx, vert_idx) 源索引，用于同步 FFD 变形
    poly_sources: Vec<(usize, usize)>,
    rest_local_poly: Vec<Vec2>,
}

struct ArtMeshSlotRef {
    artmesh_idx: usize,
    slot_index: usize,
    bone_index: usize,
    rest_local_verts: Vec<Vec2>,
    rest_color: Color,
}

struct SkeletonMap {
    world_scale: Affine2D,
    // 消除 Y 轴翻转造成的骨骼负缩放（F * M * F 保持所有骨骼为正缩放右手系）
    local_flip: Affine2D,
    // 拓扑排序后的 (rot_idx, bone_index, parent_bone_index)
    rot_order: Vec<(usize, usize, usize)>,
    artmesh_slots: Vec<ArtMeshSlotRef>,
    mask_slots: Vec<MaskSourceRef>,
}

// 将已解析的 .moc3 与资源清单转换为 Seric SkeletonData 及待复制贴图列表
pub fn convert_moc3_to_skeleton(
    model: &Moc3Model,
    bundle: &Model3Bundle,
) -> Result<(Live2DImportReport, Vec<(String, PathBuf)>), String> {
    let ctx = MocEvalContext::new(model);
    let default_params = ctx.default_params();
    let rest_eval = ctx.evaluate(&default_params, None);

    // 1. 构建坐标缩放矩阵（高画布按 1024px 高归一化，保证网格、骨骼与物理尺度协调）
    let raw_h = if model.canvas.height > 1e-3 {
        model.canvas.height
    } else {
        model.canvas.pixels_per_unit
    };
    let unit_scale = if raw_h > 1200.0 {
        model.canvas.pixels_per_unit * (1024.0 / raw_h)
    } else {
        model.canvas.pixels_per_unit
    };
    // Live2D 默认 reverse_y=false 时 Y 轴向下，转换到 Seric Y 轴向上需翻转 Y 轴
    let flip_y = !model.canvas.reverse_y;
    let scale_y = if flip_y { -unit_scale } else { unit_scale };
    let world_scale = Affine2D::from_trs(0.0, 0.0, 0.0, unit_scale, scale_y);
    let local_flip = if flip_y {
        Affine2D::from_trs(0.0, 0.0, 0.0, 1.0, -1.0)
    } else {
        Affine2D::IDENTITY
    };

    // 2. 贴图资源登记（1-based texture_id 与 ArtMesh.texture_no + 1 对应）
    let mut textures = Vec::with_capacity(bundle.texture_paths.len());
    let mut copy_files = Vec::with_capacity(bundle.texture_paths.len());
    for (i, tex_path) in bundle.texture_paths.iter().enumerate() {
        let (w, h) = image::image_dimensions(tex_path)
            .map_err(|e| format!("读取贴图 {} 尺寸失败: {e}", tex_path.display()))?;
        let file_name = format!("texture_{i:02}.png");
        textures.push(TextureAsset {
            pick_alpha_edges: None,
            id: (i + 1) as u32,
            name: file_name.clone(),
            path: format!("assets/{file_name}"),
            width: w,
            height: h,
        });
        copy_files.push((file_name, tex_path.clone()));
    }

    // 3. 旋转变形器层级 -> Seric 骨骼树（保留父子继承关系）
    let (mut bones, rot_to_bone, rot_order, bone_worlds_rest) =
        build_rotation_bones(&ctx, &rest_eval, world_scale, local_flip);

    // 4. 按 Live2D DrawOrderGroups 规则与默认 draw_order 从后到前排序全部可渲染 ArtMesh
    let sorted_meshes = compute_sorted_artmeshes(model, &rest_eval);

    // 5. 生成插槽、ArtMesh 网格附件与连续裁剪遮罩（ClippingAttachment）
    let mut slots: Vec<SlotData> = Vec::with_capacity(sorted_meshes.len() + 16);
    let mut artmesh_slots: Vec<ArtMeshSlotRef> = Vec::with_capacity(sorted_meshes.len());
    let mut mask_slots: Vec<MaskSourceRef> = Vec::new();
    let mut used_slot_names: HashSet<String> = HashSet::new();
    let mut clipping_count = 0usize;

    let mut idx = 0usize;
    while idx < sorted_meshes.len() {
        let mi = sorted_meshes[idx];
        let mask_key = artmesh_mask_key(model, mi);

        if let Some((ref mask_ids, inverted)) = mask_key {
            // 将相邻且共用同一组遮罩的 ArtMesh 合并为一个裁剪区间
            let mut run_end = idx;
            while run_end + 1 < sorted_meshes.len() {
                if artmesh_mask_key(model, sorted_meshes[run_end + 1]).as_ref()
                    == Some(&(mask_ids.clone(), inverted))
                {
                    run_end += 1;
                } else {
                    break;
                }
            }

            let clip_slot_idx = slots.len();
            let clip_slot_opt = build_clipping_slot(
                model,
                &rest_eval,
                world_scale,
                &rot_to_bone,
                &bone_worlds_rest,
                mask_ids,
                inverted,
                clip_slot_idx,
                &mut used_slot_names,
            );
            let has_clip = clip_slot_opt.is_some();
            if let Some((clip_slot, mask_ref)) = clip_slot_opt {
                slots.push(clip_slot);
                mask_slots.push(mask_ref);
                clipping_count += 1;
            }

            let mut last_mesh_slot = clip_slot_idx;
            for &run_mi in &sorted_meshes[idx..=run_end] {
                let s_idx = slots.len();
                let (slot, slot_ref) = build_artmesh_slot(
                    model,
                    &rest_eval,
                    world_scale,
                    &rot_to_bone,
                    &bone_worlds_rest,
                    run_mi,
                    s_idx,
                    textures.len(),
                    &mut used_slot_names,
                );
                slots.push(slot);
                artmesh_slots.push(slot_ref);
                last_mesh_slot = s_idx;
            }

            if has_clip
                && let Some(Attachment::Clipping(ref mut clip)) = slots[clip_slot_idx].attachment
            {
                clip.end_slot = Some(last_mesh_slot);
            }
            idx = run_end + 1;
        } else {
            let s_idx = slots.len();
            let (slot, slot_ref) = build_artmesh_slot(
                model,
                &rest_eval,
                world_scale,
                &rot_to_bone,
                &bone_worlds_rest,
                mi,
                s_idx,
                textures.len(),
                &mut used_slot_names,
            );
            slots.push(slot);
            artmesh_slots.push(slot_ref);
            idx += 1;
        }
    }

    // 按子骨骼与挂接网格的包围盒自动估算美观骨长
    estimate_bone_lengths(&mut bones, &bone_worlds_rest, &artmesh_slots);

    let skel_map = SkeletonMap {
        world_scale,
        local_flip,
        rot_order,
        artmesh_slots,
        mask_slots,
    };

    // 6. 预解析 .motion3.json，识别被动作动态驱动的参数
    let mut parsed_motions: Vec<(String, Motion3Clip)> = Vec::new();
    let mut motion_varying_params: HashSet<usize> = HashSet::new();
    for (clip_name, motion_path) in &bundle.motion_entries {
        let clip = parse_motion3_file(motion_path)?;
        for c in &clip.curves {
            if c.target == CurveTarget::Parameter
                && c.is_varying()
                && let Some(&pi) = ctx.param_index_by_id.get(&c.id)
            {
                motion_varying_params.insert(pi);
            }
        }
        parsed_motions.push((clip_name.clone(), clip));
    }

    // 7. 提取纯服装/配件/表情叠加开关 -> 原生 Seric Skin（支持多皮肤叠加且不污染动画列表）
    let mut skins: Vec<Skin> = Vec::new();
    let mut skin_slot_indices: HashSet<usize> = HashSet::new();
    let mut consumed_params: HashSet<usize> = HashSet::new();
    extract_outfit_skins(
        &ctx,
        bundle,
        &bones,
        &mut slots,
        &skel_map,
        &motion_varying_params,
        &mut skins,
        &mut skin_slot_indices,
        &mut consumed_params,
    );

    // 8. 转换 .motion3.json 动画曲线 -> BoneTrack + FFD DeformTrack + SlotTrack
    let mut animations: Vec<Animation> = Vec::new();
    let mut used_anim_names: HashSet<String> = HashSet::new();
    for (clip_name, clip) in &parsed_motions {
        let unique = make_unique_name(clip_name, &mut used_anim_names);
        let anim = convert_motion3_clip(&ctx, &bones, &skel_map, &skin_slot_indices, &unique, clip);
        animations.push(anim);
    }

    // 9. 转换剩余可见活跃参数 -> 纯属性滑块（SlotAlpha / 骨骼）或 FFD 姿态滑块
    let mut constraints: Vec<Constraint> = Vec::new();
    let mut slider_count = 0usize;
    build_parameter_sliders(
        &ctx,
        bundle,
        &bones,
        &skel_map,
        &skin_slot_indices,
        &consumed_params,
        &mut animations,
        &mut constraints,
        &mut used_anim_names,
        &mut slider_count,
    );

    let skin_count = skins.len();
    let mut skeleton = SkeletonData {
        name: bundle.model_name.clone(),
        bones,
        slots,
        textures,
        animations,
        constraints,
        skins,
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        blend_pads: Vec::new(),
        state_machine: None,
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    compile_skeleton(&mut skeleton)?;

    let report = Live2DImportReport {
        moc_version: model.version,
        model_name: bundle.model_name.clone(),
        bone_count: skeleton.bones.len(),
        artmesh_count: skel_map.artmesh_slots.len(),
        slot_count: skeleton.slots.len(),
        clipping_count,
        skin_count,
        slider_count,
        anim_count: skeleton.animations.len(),
        texture_count: skeleton.textures.len(),
        skeleton,
    };
    Ok((report, copy_files))
}

fn build_rotation_bones(
    ctx: &MocEvalContext<'_>,
    rest: &EvaluatedModel,
    world_scale: Affine2D,
    local_flip: Affine2D,
) -> (Vec<BoneData>, Vec<usize>, Vec<(usize, usize, usize)>, Vec<Affine2D>) {
    let m = ctx.model;
    let mut bones = vec![BoneData {
        name: "root".to_string(),
        parent: None,
        length: 64.0,
        inherit: InheritMode::Normal,
        setup: BonePose::default(),
        control: None,
    }];
    let mut bone_worlds = vec![Affine2D::IDENTITY];
    let mut rot_to_bone = vec![0usize; m.rotation_deformers.len()];
    let mut rot_order = Vec::with_capacity(m.rotation_deformers.len());
    let mut used_names: HashSet<String> = HashSet::from(["root".to_string()]);

    for &d_idx in &ctx.topo_deformers {
        let def = &m.deformers[d_idx];
        if def.kind != DeformerKind::Rotation || def.specific_idx < 0 {
            continue;
        }
        let ri = def.specific_idx as usize;
        if ri >= m.rotation_deformers.len() {
            continue;
        }
        let parent_bone = nearest_rot_bone(m, def.parent_deformer_idx, &rot_to_bone);
        let target_world = world_scale.mul(rest.rot_deformers[ri].world).mul(local_flip);
        let local_affine = bone_worlds[parent_bone]
            .inverse()
            .map(|inv| inv.mul(target_world))
            .unwrap_or(target_world);
        let setup = decompose_affine_to_pose(local_affine);
        let actual_world = bone_worlds[parent_bone].mul(Affine2D::from_trs_shear(
            setup.x,
            setup.y,
            setup.rotation,
            setup.scale_x,
            setup.scale_y,
            setup.shear_x,
            setup.shear_y,
        ));

        let raw_name = if def.id.trim().is_empty() {
            format!("Rot_{ri}")
        } else {
            def.id.clone()
        };
        let bone_name = make_unique_name(&raw_name, &mut used_names);
        let bone_idx = bones.len();
        bones.push(BoneData {
            name: bone_name,
            parent: Some(parent_bone),
            length: 48.0,
            inherit: InheritMode::Normal,
            setup,
            control: None,
        });
        bone_worlds.push(actual_world);
        rot_to_bone[ri] = bone_idx;
        rot_order.push((ri, bone_idx, parent_bone));
    }

    (bones, rot_to_bone, rot_order, bone_worlds)
}

// 按 Live2D DrawOrderGroups 规则展开并依绘制顺序从小到大（从后到前）排序
fn compute_sorted_artmeshes(m: &Moc3Model, rest: &EvaluatedModel) -> Vec<usize> {
    let mut dgo_rank = vec![usize::MAX; m.art_meshes.len()];
    if !m.draw_order_groups.is_empty() {
        let mut cursor = 0usize;
        let mut visited_groups = vec![false; m.draw_order_groups.len()];
        fn expand(
            g_idx: usize,
            m: &Moc3Model,
            visited: &mut [bool],
            rank: &mut [usize],
            cursor: &mut usize,
        ) {
            if g_idx >= m.draw_order_groups.len() || visited[g_idx] {
                return;
            }
            visited[g_idx] = true;
            let g = m.draw_order_groups[g_idx];
            if g.obj_begin < 0 || g.obj_count <= 0 {
                return;
            }
            let b0 = g.obj_begin as usize;
            let b1 = b0
                .saturating_add(g.obj_count as usize)
                .min(m.draw_order_group_objects.len());
            for obj in &m.draw_order_group_objects[b0..b1] {
                if obj.is_part {
                    if obj.self_index >= 0 {
                        expand(obj.self_index as usize, m, visited, rank, cursor);
                    }
                } else if obj.index >= 0 && (obj.index as usize) < rank.len() {
                    let mi = obj.index as usize;
                    if rank[mi] == usize::MAX {
                        rank[mi] = *cursor;
                        *cursor += 1;
                    }
                }
            }
        }
        expand(0, m, &mut visited_groups, &mut dgo_rank, &mut cursor);
    }

    let mut list: Vec<usize> = (0..m.art_meshes.len())
        .filter(|&i| {
            let am = &m.art_meshes[i];
            am.vertex_count >= 3 && am.index_count >= 3
        })
        .collect();
    list.sort_by(|&a, &b| {
        let do_a = rest.art_meshes[a].draw_order.round() as i32;
        let do_b = rest.art_meshes[b].draw_order.round() as i32;
        do_a.cmp(&do_b)
            .then_with(|| dgo_rank[a].cmp(&dgo_rank[b]))
            .then_with(|| b.cmp(&a))
    });
    list
}

fn nearest_rot_bone(m: &Moc3Model, mut def_idx: i32, rot_to_bone: &[usize]) -> usize {
    let mut guard = 0usize;
    while def_idx >= 0 && (def_idx as usize) < m.deformers.len() && guard < 64 {
        guard += 1;
        let def = &m.deformers[def_idx as usize];
        if def.kind == DeformerKind::Rotation
            && def.specific_idx >= 0
            && let Some(&b) = rot_to_bone.get(def.specific_idx as usize)
        {
            return b;
        }
        def_idx = def.parent_deformer_idx;
    }
    0
}

fn artmesh_mask_key(m: &Moc3Model, mi: usize) -> Option<(Vec<usize>, bool)> {
    let am = &m.art_meshes[mi];
    if am.mask_begin < 0 || am.mask_count <= 0 {
        return None;
    }
    let b0 = am.mask_begin as usize;
    let b1 = b0.saturating_add(am.mask_count as usize).min(m.drawable_masks.len());
    let mut ids: Vec<usize> = m.drawable_masks[b0..b1]
        .iter()
        .filter_map(|&v| (v >= 0 && (v as usize) < m.art_meshes.len()).then_some(v as usize))
        .collect();
    if ids.is_empty() {
        return None;
    }
    ids.sort_unstable();
    ids.dedup();
    Some((ids, am.is_inverted_mask))
}

#[allow(clippy::too_many_arguments)]
fn build_artmesh_slot(
    m: &Moc3Model,
    rest: &EvaluatedModel,
    world_scale: Affine2D,
    rot_to_bone: &[usize],
    bone_worlds: &[Affine2D],
    mi: usize,
    slot_index: usize,
    tex_count: usize,
    used_slot_names: &mut HashSet<String>,
) -> (SlotData, ArtMeshSlotRef) {
    let am = &m.art_meshes[mi];
    let ev = &rest.art_meshes[mi];
    let bone_index = nearest_rot_bone(m, am.parent_deformer_idx, rot_to_bone);
    let inv_bone = bone_worlds[bone_index].inverse().unwrap_or(Affine2D::IDENTITY);

    let vcnt = ev.world_vertices.len();
    let mut local_verts = Vec::with_capacity(vcnt);
    for &p in &ev.world_vertices {
        let wp = world_scale.transform_point(p);
        local_verts.push(inv_bone.transform_point(wp));
    }

    // Live2D .moc3 UV 与 Seric 均为顶部向下（V=0 贴图顶部，V=1 贴图底部）
    let mut uvs = Vec::with_capacity(vcnt);
    let uv_base = am.uv_begin.max(0) as usize;
    for i in 0..vcnt {
        let off = uv_base + i * 2;
        if off + 1 < m.uvs.len() {
            uvs.push(Vec2::new(m.uvs[off], m.uvs[off + 1]));
        } else {
            uvs.push(Vec2::ZERO);
        }
    }

    let idx_base = am.index_begin.max(0) as usize;
    let idx_end = idx_base
        .saturating_add(am.index_count.max(0) as usize)
        .min(m.position_indices.len());
    let mut indices = Vec::with_capacity(idx_end.saturating_sub(idx_base));
    for &raw_idx in &m.position_indices[idx_base..idx_end] {
        let ui = raw_idx as u32;
        if (ui as usize) < vcnt {
            indices.push(ui);
        }
    }

    let blend_mode = match am.blend_mode {
        1 => BlendMode::Additive,
        2 => BlendMode::Multiply,
        _ => BlendMode::Normal,
    };
    let rest_color = Color::new(
        ev.mul_color[0].clamp(0.0, 1.0),
        ev.mul_color[1].clamp(0.0, 1.0),
        ev.mul_color[2].clamp(0.0, 1.0),
        ev.opacity.clamp(0.0, 1.0),
    );
    let raw_name = if am.id.trim().is_empty() {
        format!("ArtMesh_{mi}")
    } else {
        am.id.clone()
    };
    let slot_name = make_unique_name(&raw_name, used_slot_names);
    let texture_id = if tex_count == 0 {
        1
    } else {
        (am.texture_no as usize).min(tex_count - 1) as u32 + 1
    };

    let mesh = MeshAttachment {
        name: slot_name.clone(),
        vertices: local_verts.clone(),
        uvs,
        indices,
        weights: Vec::new(),
        color: Color::WHITE,
        texture_id,
        parent_mesh: None,
    };
    let slot = SlotData {
        name: slot_name,
        bone_index,
        color: rest_color,
        dark_color: Color::BLACK_ZERO,
        blend_mode,
        visible: am.is_visible,
        attachment: Some(Attachment::Mesh(mesh)),
        extra_attachments: Vec::new(),
    };
    let slot_ref = ArtMeshSlotRef {
        artmesh_idx: mi,
        slot_index,
        bone_index,
        rest_local_verts: local_verts,
        rest_color,
    };
    (slot, slot_ref)
}

#[allow(clippy::too_many_arguments)]
fn build_clipping_slot(
    m: &Moc3Model,
    rest: &EvaluatedModel,
    world_scale: Affine2D,
    rot_to_bone: &[usize],
    bone_worlds: &[Affine2D],
    mask_ids: &[usize],
    inverted: bool,
    slot_index: usize,
    used_slot_names: &mut HashSet<String>,
) -> Option<(SlotData, MaskSourceRef)> {
    let primary_mi = mask_ids[0];
    let bone_index = nearest_rot_bone(m, m.art_meshes[primary_mi].parent_deformer_idx, rot_to_bone);
    let inv_bone = bone_worlds[bone_index].inverse().unwrap_or(Affine2D::IDENTITY);

    let poly_sources = if mask_ids.len() == 1 {
        extract_single_mask_boundary(m, rest, world_scale, primary_mi)
    } else {
        extract_multi_mask_hull(rest, world_scale, mask_ids)
    };
    if poly_sources.len() < 3 {
        return None;
    }

    let rest_local_poly: Vec<Vec2> = poly_sources
        .iter()
        .map(|&(mi, vi)| {
            let wp = world_scale.transform_point(rest.art_meshes[mi].world_vertices[vi]);
            inv_bone.transform_point(wp)
        })
        .collect();

    let raw_name = format!(
        "Clip_{}{}",
        m.art_meshes[primary_mi].id,
        if inverted { "_Inv" } else { "" }
    );
    let slot_name = make_unique_name(&raw_name, used_slot_names);
    let slot = SlotData {
        name: slot_name.clone(),
        bone_index,
        color: Color::WHITE,
        dark_color: Color::BLACK_ZERO,
        blend_mode: BlendMode::Normal,
        visible: true,
        attachment: Some(Attachment::Clipping(ClippingAttachment {
            name: slot_name,
            polygon: rest_local_poly.clone(),
            end_slot: None,
            weights: Vec::new(),
            inverted,
        })),
        extra_attachments: Vec::new(),
    };
    let mask_ref = MaskSourceRef {
        slot_index,
        bone_index,
        poly_sources,
        rest_local_poly,
    };
    Some((slot, mask_ref))
}

// 追踪单个遮罩 ArtMesh 的外轮廓边界环，异常退化网格回退到凸包
fn extract_single_mask_boundary(
    m: &Moc3Model,
    rest: &EvaluatedModel,
    world_scale: Affine2D,
    mi: usize,
) -> Vec<(usize, usize)> {
    let am = &m.art_meshes[mi];
    let raw_verts = &rest.art_meshes[mi].world_vertices;
    if raw_verts.len() < 3 {
        return Vec::new();
    }
    let pts: Vec<Vec2> = raw_verts.iter().map(|&p| world_scale.transform_point(p)).collect();

    let idx_base = am.index_begin.max(0) as usize;
    let idx_end = idx_base
        .saturating_add(am.index_count.max(0) as usize)
        .min(m.position_indices.len());
    let indices = &m.position_indices[idx_base..idx_end];

    let mut edge_counts: HashMap<(usize, usize), usize> = HashMap::new();
    for tri in indices.chunks_exact(3) {
        let (a, mut b, mut c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a >= pts.len() || b >= pts.len() || c >= pts.len() || a == b || b == c || c == a {
            continue;
        }
        let cross = (pts[b].x - pts[a].x) * (pts[c].y - pts[a].y)
            - (pts[b].y - pts[a].y) * (pts[c].x - pts[a].x);
        if cross.abs() < 1e-6 {
            continue;
        }
        if cross < 0.0 {
            std::mem::swap(&mut b, &mut c);
        }
        *edge_counts.entry((a, b)).or_insert(0) += 1;
        *edge_counts.entry((b, c)).or_insert(0) += 1;
        *edge_counts.entry((c, a)).or_insert(0) += 1;
    }

    let mut next_adj: HashMap<usize, Vec<usize>> = HashMap::new();
    for (&(a, b), &cnt) in &edge_counts {
        if cnt > 0 && edge_counts.get(&(b, a)).copied().unwrap_or(0) == 0 {
            next_adj.entry(a).or_default().push(b);
        }
    }

    let mut used_edges: HashSet<(usize, usize)> = HashSet::new();
    let mut best_loop: Vec<usize> = Vec::new();
    let mut best_area = 0.0f32;

    for (&start, neighbors) in &next_adj {
        for &first_next in neighbors {
            if used_edges.contains(&(start, first_next)) {
                continue;
            }
            let mut ring = vec![start];
            let mut cur = start;
            let mut nxt = first_next;
            let mut closed = false;
            for _ in 0..=pts.len() {
                used_edges.insert((cur, nxt));
                if nxt == start {
                    closed = true;
                    break;
                }
                ring.push(nxt);
                cur = nxt;
                let Some(cand) = next_adj
                    .get(&cur)
                    .and_then(|list| list.iter().copied().find(|&v| !used_edges.contains(&(cur, v))))
                else {
                    break;
                };
                nxt = cand;
            }
            if closed && ring.len() >= 3 {
                let area = polygon_area(&ring, &pts).abs();
                if area > best_area {
                    best_area = area;
                    best_loop = ring;
                }
            }
        }
    }

    if best_loop.len() >= 3 {
        return best_loop.into_iter().map(|vi| (mi, vi)).collect();
    }

    let all_pts: Vec<((usize, usize), Vec2)> =
        pts.into_iter().enumerate().map(|(vi, p)| ((mi, vi), p)).collect();
    convex_hull_sources(&all_pts)
}

fn extract_multi_mask_hull(
    rest: &EvaluatedModel,
    world_scale: Affine2D,
    mask_ids: &[usize],
) -> Vec<(usize, usize)> {
    let mut all_pts = Vec::new();
    for &mi in mask_ids {
        for (vi, &p) in rest.art_meshes[mi].world_vertices.iter().enumerate() {
            all_pts.push(((mi, vi), world_scale.transform_point(p)));
        }
    }
    convex_hull_sources(&all_pts)
}

fn convex_hull_sources(points: &[((usize, usize), Vec2)]) -> Vec<(usize, usize)> {
    if points.len() < 3 {
        return Vec::new();
    }
    let mut sorted: Vec<((usize, usize), Vec2)> = points.to_vec();
    sorted.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then_with(|| a.1.y.total_cmp(&b.1.y)));

    let cross = |o: Vec2, a: Vec2, b: Vec2| -> f32 {
        (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
    };
    let mut lower: Vec<((usize, usize), Vec2)> = Vec::new();
    for &item in &sorted {
        while lower.len() >= 2 && cross(lower[lower.len() - 2].1, lower[lower.len() - 1].1, item.1) <= 0.0 {
            lower.pop();
        }
        lower.push(item);
    }
    let mut upper: Vec<((usize, usize), Vec2)> = Vec::new();
    for &item in sorted.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2].1, upper[upper.len() - 1].1, item.1) <= 0.0 {
            upper.pop();
        }
        upper.push(item);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower.into_iter().map(|(src, _)| src).collect()
}

fn polygon_area(ring: &[usize], pts: &[Vec2]) -> f32 {
    let n = ring.len();
    let mut sum = 0.0f32;
    for i in 0..n {
        let a = pts[ring[i]];
        let b = pts[ring[(i + 1) % n]];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

fn estimate_bone_lengths(
    bones: &mut [BoneData],
    bone_worlds: &[Affine2D],
    artmesh_slots: &[ArtMeshSlotRef],
) {
    let n = bones.len();
    let mut child_dists: Vec<Vec<f32>> = vec![Vec::new(); n];
    for (i, b) in bones.iter().enumerate().skip(1) {
        if let Some(p) = b.parent
            && p < n
        {
            let pw = bone_worlds[p];
            let cw = bone_worlds[i];
            let dist = Vec2::new(cw.tx - pw.tx, cw.ty - pw.ty).length();
            if dist > 4.0 {
                child_dists[p].push(dist);
            }
        }
    }
    for s in artmesh_slots {
        if s.bone_index < n {
            let max_r = s
                .rest_local_verts
                .iter()
                .map(|v| v.length())
                .fold(0.0f32, f32::max);
            if max_r > 4.0 && child_dists[s.bone_index].is_empty() {
                child_dists[s.bone_index].push(max_r * 0.45);
            }
        }
    }
    for (i, b) in bones.iter_mut().enumerate() {
        if !child_dists[i].is_empty() {
            let avg = child_dists[i].iter().sum::<f32>() / child_dists[i].len() as f32;
            b.length = avg.clamp(18.0, 180.0);
        }
    }
}

// 采样帧状态转换为骨骼、FFD 变形与插槽颜色轨道
struct SampledTracks {
    bone_tracks: Vec<BoneTrack>,
    deform_tracks: Vec<DeformTrack>,
    slot_tracks: Vec<SlotTrack>,
}

fn build_tracks_from_samples(
    bones: &[BoneData],
    skel_map: &SkeletonMap,
    samples: &[(f32, EvaluatedModel)],
    deform_eps: f32,
    skip_color_slots: Option<&HashSet<usize>>,
) -> SampledTracks {
    let n_bones = bones.len();
    let n_samples = samples.len();

    let mut bone_trans: Vec<Vec<(f32, Vec2)>> = vec![Vec::with_capacity(n_samples); n_bones];
    let mut bone_rot: Vec<Vec<(f32, f32)>> = vec![Vec::with_capacity(n_samples); n_bones];
    let mut bone_scale: Vec<Vec<(f32, Vec2)>> = vec![Vec::with_capacity(n_samples); n_bones];
    let mut bone_shear: Vec<Vec<(f32, Vec2)>> = vec![Vec::with_capacity(n_samples); n_bones];
    let mut prev_bone_rot: Vec<Option<f32>> = vec![None; n_bones];

    let mut mesh_deforms: Vec<Vec<(f32, Vec<Vec2>)>> =
        vec![Vec::with_capacity(n_samples); skel_map.artmesh_slots.len()];
    let mut mesh_max_delta = vec![0.0f32; skel_map.artmesh_slots.len()];

    let mut mask_deforms: Vec<Vec<(f32, Vec<Vec2>)>> =
        vec![Vec::with_capacity(n_samples); skel_map.mask_slots.len()];
    let mut mask_max_delta = vec![0.0f32; skel_map.mask_slots.len()];

    let mut slot_colors: Vec<Vec<(f32, Color)>> =
        vec![Vec::with_capacity(n_samples); skel_map.artmesh_slots.len()];
    let mut slot_color_changed = vec![false; skel_map.artmesh_slots.len()];

    let mut frame_worlds = vec![Affine2D::IDENTITY; n_bones];
    let mut frame_invs = vec![Affine2D::IDENTITY; n_bones];

    for (t, ev) in samples {
        frame_worlds[0] = Affine2D::IDENTITY;
        frame_invs[0] = Affine2D::IDENTITY;

        for &(ri, b_idx, par_idx) in &skel_map.rot_order {
            let target_world = skel_map
                .world_scale
                .mul(ev.rot_deformers[ri].world)
                .mul(skel_map.local_flip);
            let local_affine = frame_invs[par_idx].mul(target_world);
            let pose = decompose_affine_to_pose(local_affine);
            let setup = bones[b_idx].setup;

            bone_trans[b_idx].push((*t, Vec2::new(pose.x - setup.x, pose.y - setup.y)));
            // 连续展开骨骼旋转角度，防止跨越 ±180° 出现反向甩骨
            let raw_delta = shortest_angle_diff(setup.rotation, pose.rotation);
            let rot_delta = match prev_bone_rot[b_idx] {
                Some(prev) => prev + shortest_angle_diff(prev, raw_delta),
                None => raw_delta,
            };
            prev_bone_rot[b_idx] = Some(rot_delta);
            bone_rot[b_idx].push((*t, rot_delta));
            let sx_mul = if setup.scale_x.abs() > 1e-5 { pose.scale_x / setup.scale_x } else { 1.0 };
            let sy_mul = if setup.scale_y.abs() > 1e-5 { pose.scale_y / setup.scale_y } else { 1.0 };
            bone_scale[b_idx].push((*t, Vec2::new(sx_mul, sy_mul)));
            bone_shear[b_idx].push((
                *t,
                Vec2::new(pose.shear_x - setup.shear_x, pose.shear_y - setup.shear_y),
            ));

            let actual_world = frame_worlds[par_idx].mul(Affine2D::from_trs_shear(
                pose.x,
                pose.y,
                pose.rotation,
                pose.scale_x,
                pose.scale_y,
                pose.shear_x,
                pose.shear_y,
            ));
            frame_worlds[b_idx] = actual_world;
            frame_invs[b_idx] = actual_world.inverse().unwrap_or(Affine2D::IDENTITY);
        }

        // 计算 ArtMesh 相对骨骼的局部 FFD 位移与染色/透明度变化（误差按世界像素衡量，免受骨骼缩放影响）
        for (idx, sref) in skel_map.artmesh_slots.iter().enumerate() {
            let bw = frame_worlds[sref.bone_index];
            let inv_b = frame_invs[sref.bone_index];
            let am_ev = &ev.art_meshes[sref.artmesh_idx];
            let mut offsets = Vec::with_capacity(sref.rest_local_verts.len());
            let mut frame_max = 0.0f32;
            for (vi, &rest_v) in sref.rest_local_verts.iter().enumerate() {
                let cur_world = skel_map.world_scale.transform_point(am_ev.world_vertices[vi]);
                let rigid_world = bw.transform_point(rest_v);
                let world_err = (cur_world.x - rigid_world.x)
                    .abs()
                    .max((cur_world.y - rigid_world.y).abs());
                if world_err > frame_max {
                    frame_max = world_err;
                }
                let cur_local = inv_b.transform_point(cur_world);
                offsets.push(Vec2::new(cur_local.x - rest_v.x, cur_local.y - rest_v.y));
            }
            if frame_max > mesh_max_delta[idx] {
                mesh_max_delta[idx] = frame_max;
            }
            mesh_deforms[idx].push((*t, offsets));

            let col = Color::new(
                am_ev.mul_color[0].clamp(0.0, 1.0),
                am_ev.mul_color[1].clamp(0.0, 1.0),
                am_ev.mul_color[2].clamp(0.0, 1.0),
                am_ev.opacity.clamp(0.0, 1.0),
            );
            if color_diff(col, sref.rest_color) > 1e-3 {
                slot_color_changed[idx] = true;
            }
            slot_colors[idx].push((*t, col));
        }

        // 同步裁剪遮罩多边形的 FFD 变形（误差同样按世界像素衡量）
        for (idx, mref) in skel_map.mask_slots.iter().enumerate() {
            let bw = frame_worlds[mref.bone_index];
            let inv_b = frame_invs[mref.bone_index];
            let mut offsets = Vec::with_capacity(mref.rest_local_poly.len());
            let mut frame_max = 0.0f32;
            for (pi, &(mi, vi)) in mref.poly_sources.iter().enumerate() {
                let cur_world =
                    skel_map.world_scale.transform_point(ev.art_meshes[mi].world_vertices[vi]);
                let rest_v = mref.rest_local_poly[pi];
                let rigid_world = bw.transform_point(rest_v);
                let world_err = (cur_world.x - rigid_world.x)
                    .abs()
                    .max((cur_world.y - rigid_world.y).abs());
                if world_err > frame_max {
                    frame_max = world_err;
                }
                let cur_local = inv_b.transform_point(cur_world);
                offsets.push(Vec2::new(cur_local.x - rest_v.x, cur_local.y - rest_v.y));
            }
            if frame_max > mask_max_delta[idx] {
                mask_max_delta[idx] = frame_max;
            }
            mask_deforms[idx].push((*t, offsets));
        }
    }

    // 稀疏裁剪并写入 BoneTrack（位移阈值按父骨骼世界缩放折算）
    let mut bone_tracks = Vec::new();
    for b_idx in 1..n_bones {
        let par_scale = bones[b_idx]
            .parent
            .and_then(|p| frame_worlds.get(p))
            .map(|w| affine_max_scale(*w))
            .unwrap_or(1.0)
            .max(1e-5);
        let trans_eps = 0.05 / par_scale;
        let has_t = bone_trans[b_idx]
            .iter()
            .any(|(_, v)| v.x.abs() > trans_eps || v.y.abs() > trans_eps);
        let has_r = bone_rot[b_idx].iter().any(|(_, v)| v.abs() > 0.02);
        let has_s = bone_scale[b_idx]
            .iter()
            .any(|(_, v)| (v.x - 1.0).abs() > 1e-3 || (v.y - 1.0).abs() > 1e-3);
        let has_sh = bone_shear[b_idx].iter().any(|(_, v)| v.x.abs() > 0.02 || v.y.abs() > 0.02);
        if !has_t && !has_r && !has_s && !has_sh {
            continue;
        }
        bone_tracks.push(BoneTrack {
            bone_index: b_idx,
            translate: if has_t { compact_vec2_keys(&bone_trans[b_idx], trans_eps * 0.4) } else { Vec::new() },
            rotate: if has_r { compact_f32_keys(&bone_rot[b_idx], 0.01) } else { Vec::new() },
            scale: if has_s { compact_vec2_keys(&bone_scale[b_idx], 5e-4) } else { Vec::new() },
            shear: if has_sh { compact_vec2_keys(&bone_shear[b_idx], 0.01) } else { Vec::new() },
            ..Default::default()
        });
    }

    // 稀疏裁剪并写入 DeformTrack（ArtMesh + ClippingAttachment）
    let mut deform_tracks = Vec::new();
    for (idx, sref) in skel_map.artmesh_slots.iter().enumerate() {
        if mesh_max_delta[idx] <= deform_eps {
            continue;
        }
        let b_scale = affine_max_scale(frame_worlds[sref.bone_index]).max(1e-5);
        deform_tracks.push(DeformTrack {
            slot_index: sref.slot_index,
            attachment_name: None,
            skin_name: None,
            keys: compact_deform_keys(&mesh_deforms[idx], (deform_eps * 0.5) / b_scale),
        });
    }
    for (idx, mref) in skel_map.mask_slots.iter().enumerate() {
        if mask_max_delta[idx] <= deform_eps {
            continue;
        }
        let b_scale = affine_max_scale(frame_worlds[mref.bone_index]).max(1e-5);
        deform_tracks.push(DeformTrack {
            slot_index: mref.slot_index,
            attachment_name: None,
            skin_name: None,
            keys: compact_deform_keys(&mask_deforms[idx], (deform_eps * 0.5) / b_scale),
        });
    }

    // 稀疏裁剪并写入 SlotTrack（颜色/透明度变化；已转入皮肤换装的插槽跳过透明度覆写）
    let mut slot_tracks = Vec::new();
    for (idx, sref) in skel_map.artmesh_slots.iter().enumerate() {
        if !slot_color_changed[idx]
            || skip_color_slots.is_some_and(|set| set.contains(&sref.slot_index))
        {
            continue;
        }
        slot_tracks.push(SlotTrack {
            slot_index: sref.slot_index,
            color: compact_color_keys(&slot_colors[idx], 1e-3),
            dark_color: Vec::new(),
            visible: Vec::new(),
            attachment: Vec::new(),
        });
    }

    SampledTracks {
        bone_tracks,
        deform_tracks,
        slot_tracks,
    }
}

// 提取服装、配件、表情等纯叠加差分开关 -> 原生 Seric 多皮肤（Skin）
#[allow(clippy::too_many_arguments)]
fn extract_outfit_skins(
    ctx: &MocEvalContext<'_>,
    bundle: &Model3Bundle,
    bones: &[BoneData],
    slots: &mut [SlotData],
    skel_map: &SkeletonMap,
    motion_varying_params: &HashSet<usize>,
    skins: &mut Vec<Skin>,
    skin_slot_indices: &mut HashSet<usize>,
    consumed_params: &mut HashSet<usize>,
) {
    let default_params = ctx.default_params();
    let mut params = default_params.clone();
    let mut used_skin_names: HashSet<String> = HashSet::new();

    for (p_idx, p) in ctx.model.parameters.iter().enumerate() {
        if !ctx.param_active[p_idx]
            || p.id.starts_with("__")
            || motion_varying_params.contains(&p_idx)
            || bundle.pure_physics_outputs.contains(&p.id)
            || (p.max - p.min).abs() < 1e-5
        {
            continue;
        }
        let key_vals = ctx.collect_param_keys(p_idx);
        if key_vals.len() != 2 {
            continue;
        }

        // 计算“开启态”参数值（若默认在 min，则开启态为 max，反之亦然）
        let alt_val = if (p.default - key_vals[0]).abs() <= (p.default - key_vals[1]).abs() {
            key_vals[1]
        } else {
            key_vals[0]
        };

        params.copy_from_slice(&default_params);
        let ev_rest = ctx.evaluate(&params, None);
        params[p_idx] = alt_val;
        let ev_alt = ctx.evaluate(&params, None);

        let samples = vec![(0.0, ev_rest), (1.0, ev_alt)];
        let tracks = build_tracks_from_samples(bones, skel_map, &samples, 0.25, None);

        if !tracks.bone_tracks.is_empty() || tracks.slot_tracks.is_empty() {
            continue;
        }

        // 不把同时影响可见主体网格变形的参数误判为纯皮肤
        let has_visible_deform = tracks.deform_tracks.iter().any(|dt| {
            skel_map
                .artmesh_slots
                .iter()
                .find(|s| s.slot_index == dt.slot_index)
                .is_some_and(|s| s.rest_color.a > 0.05)
        });
        if has_visible_deform {
            continue;
        }

        // 仅提取纯叠加显隐开关（开启态出现一批原本 alpha=0 的部件，且不隐藏已有可见部件）
        let mut added_slots = Vec::new();
        let mut hides_existing = false;
        for st in &tracks.slot_tracks {
            if st.color.len() < 2 {
                continue;
            }
            let a0 = st.color[0].color.a;
            let a1 = st.color.last().unwrap().color.a;
            if a0 < 0.05 && a1 >= 0.5 {
                added_slots.push((st.slot_index, st.color.last().unwrap().color));
            } else if a0 >= 0.5 && a1 < 0.05 {
                hides_existing = true;
            }
        }
        if hides_existing || added_slots.is_empty() {
            continue;
        }
        if added_slots.iter().any(|(si, _)| skin_slot_indices.contains(si)) {
            continue;
        }

        let mut entries = Vec::with_capacity(added_slots.len());
        for (slot_idx, alt_col) in added_slots {
            if let Some(att) = slots[slot_idx].attachment.take() {
                slots[slot_idx].color = Color::new(alt_col.r, alt_col.g, alt_col.b, 1.0);
                entries.push(SkinEntry {
                    slot_index: slot_idx,
                    attachment: att,
                });
                skin_slot_indices.insert(slot_idx);
            }
        }
        if entries.is_empty() {
            continue;
        }

        let raw_name = bundle
            .param_display_names
            .get(&p.id)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| p.id.clone());
        let skin_name = make_unique_name(&raw_name, &mut used_skin_names);
        skins.push(Skin {
            name: skin_name,
            entries,
            bones: Vec::new(),
            constraints: Vec::new(),
        });
        consumed_params.insert(p_idx);
    }

    // 部件最多的主服装皮肤排在首位，打开工程默认穿戴且支持多皮肤叠加开关
    skins.sort_by_key(|s| std::cmp::Reverse(s.entries.len()));
}

fn convert_motion3_clip(
    ctx: &MocEvalContext<'_>,
    bones: &[BoneData],
    skel_map: &SkeletonMap,
    skin_slot_indices: &HashSet<usize>,
    name: &str,
    clip: &Motion3Clip,
) -> Animation {
    let duration = clip.duration.max(0.05);
    let sample_times = build_motion_sample_times(ctx, clip, duration);

    let default_params = ctx.default_params();
    let mut params = default_params.clone();
    let has_part_opacity = clip.curves.iter().any(|c| c.target == CurveTarget::PartOpacity);
    let mut part_ops = vec![1.0f32; ctx.model.parts.len()];

    // 预解析曲线目标索引，避免热循环字符串查找
    let resolved_curves: Vec<(CurveTarget, usize, usize)> = clip
        .curves
        .iter()
        .enumerate()
        .filter_map(|(ci, c)| match c.target {
            CurveTarget::Parameter => ctx.param_index_by_id.get(&c.id).map(|&pi| (c.target, pi, ci)),
            CurveTarget::PartOpacity => ctx.part_index_by_id.get(&c.id).map(|&pi| (c.target, pi, ci)),
            CurveTarget::Other => None,
        })
        .collect();

    let mut samples = Vec::with_capacity(sample_times.len());
    for &t in &sample_times {
        params.copy_from_slice(&default_params);
        if has_part_opacity {
            part_ops.fill(1.0);
        }
        for &(target, idx, ci) in &resolved_curves {
            let v = clip.curves[ci].evaluate(t);
            match target {
                CurveTarget::Parameter => params[idx] = v,
                CurveTarget::PartOpacity => part_ops[idx] = v,
                CurveTarget::Other => {}
            }
        }
        let ev = ctx.evaluate(&params, has_part_opacity.then_some(part_ops.as_slice()));
        samples.push((t, ev));
    }

    let tracks =
        build_tracks_from_samples(bones, skel_map, &samples, 0.25, Some(skin_slot_indices));
    Animation {
        name: name.to_string(),
        duration,
        bone_tracks: tracks.bone_tracks,
        slot_tracks: tracks.slot_tracks,
        deform_tracks: tracks.deform_tracks,
        ik_tracks: Vec::new(),
        transform_tracks: Vec::new(),
        path_tracks: Vec::new(),
        physics_tracks: Vec::new(),
        particle_tracks: Vec::new(),
        trail_tracks: Vec::new(),
        blend_pad_tracks: Vec::new(),
        draw_order: Vec::new(),
        events: Vec::new(),
    }
}

fn build_motion_sample_times(
    ctx: &MocEvalContext<'_>,
    clip: &Motion3Clip,
    duration: f32,
) -> Vec<f32> {
    let mut times = vec![0.0f32, duration];
    let has_bezier = clip.curves.iter().any(|c| {
        c.is_varying()
            && c.segments
                .iter()
                .any(|s| matches!(s, super::motion3::MotionSegment::Bezier { .. }))
    });

    // 始终保留所有阶跃与极短瞬时复位节点（避免 1/60s 跳变被拉长拖影）
    for c in &clip.curves {
        if !c.is_varying() {
            continue;
        }
        let span = ctx
            .param_index_by_id
            .get(&c.id)
            .map(|&pi| (ctx.model.parameters[pi].max - ctx.model.parameters[pi].min).abs())
            .unwrap_or(1.0);
        c.push_discontinuity_times(span, &mut times);
        if !has_bezier {
            c.push_key_times(&mut times);
        }
    }

    if has_bezier || times.len() > 240 {
        let target_fps = clip.fps.clamp(15.0, 30.0);
        let steps = ((duration * target_fps).ceil() as usize).clamp(2, 240);
        for i in 1..steps {
            times.push(duration * (i as f32 / steps as f32));
        }
    }

    times.retain(|t| t.is_finite() && *t >= 0.0 && *t <= duration + 1e-4);
    times.sort_by(|a, b| a.total_cmp(b));
    let mut dedup: Vec<f32> = Vec::with_capacity(times.len());
    for t in times {
        let clamped = t.clamp(0.0, duration);
        if dedup.last().is_none_or(|&prev| (clamped - prev).abs() > 1e-3) {
            dedup.push(clamped);
        }
    }
    if dedup.len() < 2 {
        return vec![0.0, duration];
    }
    dedup
}

#[allow(clippy::too_many_arguments)]
fn build_parameter_sliders(
    ctx: &MocEvalContext<'_>,
    bundle: &Model3Bundle,
    bones: &[BoneData],
    skel_map: &SkeletonMap,
    skin_slot_indices: &HashSet<usize>,
    consumed_params: &HashSet<usize>,
    animations: &mut Vec<Animation>,
    constraints: &mut Vec<Constraint>,
    used_anim_names: &mut HashSet<String>,
    slider_count: &mut usize,
) {
    let default_params = ctx.default_params();
    let mut params = default_params.clone();
    let mut used_slider_names: HashSet<String> = HashSet::new();

    // 预统计每根骨骼及其后代下是否存在可见插槽（过滤只动隐藏部件的子参数）
    let mut bone_has_visible = vec![false; bones.len()];
    for sref in &skel_map.artmesh_slots {
        if sref.rest_color.a > 0.01 || skin_slot_indices.contains(&sref.slot_index) {
            let mut cur = Some(sref.bone_index);
            while let Some(bi) = cur {
                if bi < bone_has_visible.len() {
                    bone_has_visible[bi] = true;
                    cur = bones[bi].parent;
                } else {
                    break;
                }
            }
        }
    }

    for (p_idx, p) in ctx.model.parameters.iter().enumerate() {
        if !ctx.param_active[p_idx]
            || consumed_params.contains(&p_idx)
            || bundle.pure_physics_outputs.contains(&p.id)
            || p.id.starts_with("__")
            || (p.max - p.min).abs() < 1e-5
        {
            continue;
        }
        let span = p.max - p.min;
        let default_norm = ((p.default - p.min) / span).clamp(0.0, 1.0);
        let key_vals = thin_param_keys(ctx.collect_param_keys(p_idx), p.default, 5);
        if key_vals.len() < 2 {
            continue;
        }

        let mut samples = Vec::with_capacity(key_vals.len());
        for &val in &key_vals {
            params.copy_from_slice(&default_params);
            params[p_idx] = val;
            let norm_t = ((val - p.min) / span).clamp(0.0, 1.0);
            samples.push((norm_t, ctx.evaluate(&params, None)));
        }

        let tracks = build_tracks_from_samples(bones, skel_map, &samples, 0.2, None);
        if tracks.bone_tracks.is_empty()
            && tracks.deform_tracks.is_empty()
            && tracks.slot_tracks.is_empty()
        {
            continue;
        }

        let raw_label = bundle
            .param_display_names
            .get(&p.id)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| p.id.clone());
        let slider_name = make_unique_name(&raw_label, &mut used_slider_names);

        // 1. 纯透明度/差分切换参数 -> SlotAlpha 属性直驱滑块（不生成假动画）
        if let Some(targets) = try_slot_alpha_targets(&tracks) {
            constraints.push(Constraint::Slider(SliderConstraint {
                name: slider_name,
                animation_index: 0,
                value: default_norm,
                mix: 0.0,
                driver_bone: None,
                driver_min_x: 0.0,
                driver_max_x: 100.0,
                driver_source: DriverSource::Manual,
                drive_properties_only: true,
                targets,
            }));
            *slider_count += 1;
            continue;
        }

        // 过滤仅影响默认完全隐藏部件、且自身不显隐它们的内部子参数（避免空跑假动画）
        let has_visible_impact = !tracks.slot_tracks.is_empty()
            || tracks.deform_tracks.iter().any(|dt| {
                skin_slot_indices.contains(&dt.slot_index)
                    || skel_map
                        .artmesh_slots
                        .iter()
                        .find(|s| s.slot_index == dt.slot_index)
                        .is_some_and(|s| s.rest_color.a > 0.01)
            })
            || tracks
                .bone_tracks
                .iter()
                .any(|bt| bone_has_visible.get(bt.bone_index).copied().unwrap_or(false));
        if !has_visible_impact {
            continue;
        }

        // 2. 纯骨骼平移/旋转线性参数 -> 属性直驱滑块（不生成假动画）
        if let Some(targets) = try_linear_property_targets(&tracks, default_norm) {
            constraints.push(Constraint::Slider(SliderConstraint {
                name: slider_name,
                animation_index: 0,
                value: default_norm,
                mix: 1.0,
                driver_bone: None,
                driver_min_x: 0.0,
                driver_max_x: 100.0,
                driver_source: DriverSource::Manual,
                drive_properties_only: true,
                targets,
            }));
            *slider_count += 1;
            continue;
        }

        // 3. 含可见网格 FFD 变形的主控参数 -> FFD 姿态动画 + 滑块驱动
        let anim_name = make_unique_name(&format!("Param/{raw_label}"), used_anim_names);
        let anim_index = animations.len();
        animations.push(Animation {
            name: anim_name,
            duration: 1.0,
            bone_tracks: tracks.bone_tracks,
            slot_tracks: tracks.slot_tracks,
            deform_tracks: tracks.deform_tracks,
            ik_tracks: Vec::new(),
            transform_tracks: Vec::new(),
            path_tracks: Vec::new(),
            physics_tracks: Vec::new(),
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
            draw_order: Vec::new(),
            events: Vec::new(),
        });
        constraints.push(Constraint::Slider(SliderConstraint {
            name: slider_name,
            animation_index: anim_index,
            value: default_norm,
            // 默认混合权重为 0，避免静止参数滑块覆盖 .motion3.json 播放，启用后即可拖动驱动 FFD
            mix: 0.0,
            driver_bone: None,
            driver_min_x: 0.0,
            driver_max_x: 100.0,
            driver_source: DriverSource::Manual,
            drive_properties_only: false,
            targets: Vec::new(),
        }));
        *slider_count += 1;
    }
}

fn try_slot_alpha_targets(tracks: &SampledTracks) -> Option<Vec<PropertyDriverTarget>> {
    if !tracks.bone_tracks.is_empty() || !tracks.deform_tracks.is_empty() || tracks.slot_tracks.is_empty() {
        return None;
    }
    let mut targets = Vec::new();
    for st in &tracks.slot_tracks {
        if st.color.len() < 2 {
            continue;
        }
        let a0 = st.color[0].color.a;
        let a1 = st.color.last().unwrap().color.a;
        if (a1 - a0).abs() > 1e-3 {
            targets.push(PropertyDriverTarget {
                kind: PropertyTargetKind::SlotAlpha,
                target_index: st.slot_index,
                min_value: a0,
                max_value: a1,
                additive: false,
                curve: Curve::Linear,
            });
        }
    }
    (!targets.is_empty()).then_some(targets)
}

fn try_linear_property_targets(
    tracks: &SampledTracks,
    default_norm: f32,
) -> Option<Vec<PropertyDriverTarget>> {
    if !tracks.deform_tracks.is_empty() || !tracks.slot_tracks.is_empty() {
        return None;
    }
    let mut targets = Vec::new();
    for bt in &tracks.bone_tracks {
        if !bt.scale.is_empty() || !bt.shear.is_empty() {
            return None;
        }
        if !bt.translate.is_empty() {
            let (min_x, max_x) = linear_range_f32(
                &bt.translate.iter().map(|k| (k.time, k.x)).collect::<Vec<_>>(),
                default_norm,
            )?;
            let (min_y, max_y) = linear_range_f32(
                &bt.translate.iter().map(|k| (k.time, k.y)).collect::<Vec<_>>(),
                default_norm,
            )?;
            if min_x.abs().max(max_x.abs()) > 0.05 {
                targets.push(PropertyDriverTarget {
                    kind: PropertyTargetKind::BoneTranslateX,
                    target_index: bt.bone_index,
                    min_value: min_x,
                    max_value: max_x,
                    additive: true,
                    curve: Curve::Linear,
                });
            }
            if min_y.abs().max(max_y.abs()) > 0.05 {
                targets.push(PropertyDriverTarget {
                    kind: PropertyTargetKind::BoneTranslateY,
                    target_index: bt.bone_index,
                    min_value: min_y,
                    max_value: max_y,
                    additive: true,
                    curve: Curve::Linear,
                });
            }
        }
        if !bt.rotate.is_empty() {
            let (min_r, max_r) = linear_range_f32(
                &bt.rotate.iter().map(|k| (k.time, k.value)).collect::<Vec<_>>(),
                default_norm,
            )?;
            if min_r.abs().max(max_r.abs()) > 0.02 {
                targets.push(PropertyDriverTarget {
                    kind: PropertyTargetKind::BoneRotation,
                    target_index: bt.bone_index,
                    min_value: min_r,
                    max_value: max_r,
                    additive: true,
                    curve: Curve::Linear,
                });
            }
        }
    }
    (!targets.is_empty()).then_some(targets)
}

fn linear_range_f32(pts: &[(f32, f32)], default_norm: f32) -> Option<(f32, f32)> {
    if pts.len() < 2 {
        return None;
    }
    let (t0, v0) = pts[0];
    let (t1, v1) = *pts.last().unwrap();
    if (t0).abs() > 1e-3 || (t1 - 1.0).abs() > 1e-3 {
        return None;
    }
    for &(t, v) in pts {
        let expected = v0 + (v1 - v0) * t;
        if (v - expected).abs() > 0.25 {
            return None;
        }
    }
    let at_default = v0 + (v1 - v0) * default_norm;
    if at_default.abs() > 0.15 {
        return None;
    }
    Some((v0, v1))
}

fn thin_param_keys(keys: Vec<f32>, default_val: f32, max_count: usize) -> Vec<f32> {
    if keys.len() <= max_count {
        return keys;
    }
    let mut out = vec![keys[0], default_val, *keys.last().unwrap()];
    for &k in &keys {
        if out.len() >= max_count {
            break;
        }
        if out.iter().all(|&e| (e - k).abs() > 1e-3) {
            out.push(k);
        }
    }
    out.sort_by(|a, b| a.total_cmp(b));
    out
}

fn affine_max_scale(m: Affine2D) -> f32 {
    let sx = (m.a * m.a + m.c * m.c).sqrt();
    let sy = (m.b * m.b + m.d * m.d).sqrt();
    sx.max(sy)
}

fn color_diff(a: Color, b: Color) -> f32 {
    (a.r - b.r)
        .abs()
        .max((a.g - b.g).abs())
        .max((a.b - b.b).abs())
        .max((a.a - b.a).abs())
}

fn make_unique_name(base: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{base}_{n}");
        if used.insert(cand.clone()) {
            return cand;
        }
        n += 1;
    }
}

fn compact_f32_keys(src: &[(f32, f32)], eps: f32) -> Vec<KeyframeF32> {
    let mut out = Vec::with_capacity(src.len());
    for i in 0..src.len() {
        let (t, v) = src[i];
        let keep = i == 0
            || i + 1 == src.len()
            || (v - src[i - 1].1).abs() > eps
            || (v - src[i + 1].1).abs() > eps;
        if keep {
            let step = i + 1 < src.len()
                && (src[i + 1].0 - t) <= 0.022
                && (src[i + 1].1 - v).abs() > eps * 10.0;
            out.push(KeyframeF32 {
                time: t,
                value: v,
                curve: if step { Curve::Step } else { Curve::Linear },
            });
        }
    }
    out
}

fn compact_vec2_keys(src: &[(f32, Vec2)], eps: f32) -> Vec<KeyframeVec2> {
    let mut out = Vec::with_capacity(src.len());
    for i in 0..src.len() {
        let (t, v) = src[i];
        let diff_prev = i > 0
            && ((v.x - src[i - 1].1.x).abs() > eps || (v.y - src[i - 1].1.y).abs() > eps);
        let diff_next = i + 1 < src.len()
            && ((v.x - src[i + 1].1.x).abs() > eps || (v.y - src[i + 1].1.y).abs() > eps);
        if i == 0 || i + 1 == src.len() || diff_prev || diff_next {
            let step = i + 1 < src.len()
                && (src[i + 1].0 - t) <= 0.022
                && ((src[i + 1].1.x - v.x).abs().max((src[i + 1].1.y - v.y).abs()) > eps * 10.0);
            out.push(KeyframeVec2 {
                time: t,
                x: v.x,
                y: v.y,
                curve: if step { Curve::Step } else { Curve::Linear },
            });
        }
    }
    out
}

fn compact_color_keys(src: &[(f32, Color)], eps: f32) -> Vec<KeyframeColor> {
    let mut out = Vec::with_capacity(src.len());
    for i in 0..src.len() {
        let (t, c) = src[i];
        let keep = i == 0
            || i + 1 == src.len()
            || color_diff(c, src[i - 1].1) > eps
            || color_diff(c, src[i + 1].1) > eps;
        if keep {
            let step = i + 1 < src.len()
                && (src[i + 1].0 - t) <= 0.022
                && color_diff(c, src[i + 1].1) > 0.25;
            out.push(KeyframeColor {
                time: t,
                color: c,
                curve: if step { Curve::Step } else { Curve::Linear },
            });
        }
    }
    out
}

fn compact_deform_keys(src: &[(f32, Vec<Vec2>)], eps: f32) -> Vec<KeyframeDeform> {
    let same = |a: &[Vec2], b: &[Vec2]| -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b.iter())
                .all(|(p, q)| (p.x - q.x).abs() <= eps && (p.y - q.y).abs() <= eps)
    };
    let max_diff = |a: &[Vec2], b: &[Vec2]| -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(p, q)| (p.x - q.x).abs().max((p.y - q.y).abs()))
            .fold(0.0f32, f32::max)
    };
    let mut out = Vec::with_capacity(src.len());
    for i in 0..src.len() {
        let keep = i == 0
            || i + 1 == src.len()
            || !same(&src[i].1, &src[i - 1].1)
            || !same(&src[i].1, &src[i + 1].1);
        if keep {
            let step = i + 1 < src.len()
                && (src[i + 1].0 - src[i].0) <= 0.022
                && max_diff(&src[i].1, &src[i + 1].1) > eps * 12.0;
            out.push(KeyframeDeform {
                time: src[i].0,
                offsets: src[i].1.clone(),
                curve: if step { Curve::Step } else { Curve::Linear },
            });
        }
    }
    out
}
