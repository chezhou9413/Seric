// 渲染顶点构建器：零克隆借用附件、复用暂存缓冲、凹多边形裁剪与自动合批

use crate::clipper::{
    clip_triangle_inverted_with_tris, clip_triangle_with_tris_scratch, triangulate_clip_polygon,
};
use crate::math::{Affine2D, Color, Vec2};
use crate::model::{Attachment, SequenceConfig, SkeletonData};
use crate::runtime::{SkeletonInstance, resolve_attachment_parts};

#[derive(Debug, Clone, Copy, Default)]
#[repr(C)]
pub struct RenderVertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct RenderCommand {
    pub texture_id: u32,
    pub blend_mode: u32,
    pub index_offset: u32,
    pub index_count: u32,
}

impl SkeletonInstance {
    //返回最近一次绘制中的插槽区间，以骨架原始插槽编号索引。
    pub fn slot_ranges(&self) -> &[[u32; 2]] { &self.render_slot_ranges }
}

//回调仍持有上一帧时替换缓冲区，重建几何不需要复制旧顶点。
fn writable_buffer<T>(buffer: &mut std::sync::Arc<Vec<T>>) -> &mut Vec<T> {
    if std::sync::Arc::get_mut(buffer).is_none() {
        *buffer = std::sync::Arc::new(Vec::with_capacity(buffer.capacity()));
    }
    std::sync::Arc::get_mut(buffer).expect("渲染写入独占缓冲区")
}

// 生成当前帧全部顶点、索引与合批绘制命令（拆分字段借用，热循环零附件克隆与零堆分配）
pub fn build_render_data(data: &SkeletonData, instance: &mut SkeletonInstance) {
    let mut ranges = std::mem::take(&mut instance.render_slot_ranges);
    ranges.resize(data.slots.len(), [0, 0]);
    emit_render(data, instance, &mut ranges);
    instance.render_slot_ranges = ranges;
}

//编辑器按插槽记录裁剪后的索引区间，游戏绘制沿用原有的合批命令。
pub fn build_render_with_slot_ranges(data: &SkeletonData, instance: &mut SkeletonInstance, ranges: &mut [[u32; 2]]) {
    build_render_data(data, instance);
    let src = instance.slot_ranges();
    let len = ranges.len().min(src.len());
    ranges[..len].copy_from_slice(&src[..len]);
    ranges[len..].fill([0, 0]);
}

//同一次顶点生成同时确定每个图块落在哪些最终三角形上。
fn emit_render(data: &SkeletonData, instance: &mut SkeletonInstance, ranges: &mut [[u32; 2]]) {
    ranges.fill([0, 0]);
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    instance.render_revision = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let SkeletonInstance {
        world_transforms,
        slot_states,
        slot_deforms,
        draw_order,
        active_skin,
        active_skins,
        active_bones_mask,
        skin_overrides,
        attachment_index,
        wardrobe,
        controls,
        slot_material_ids,
        vertices,
        indices,
        commands,
        command_dark_colors,
        command_material_ids,
        command_part_indices,
        current_animation,
        particle_sims,
        slot_particle_counts,
        particle_preview_time_offset,
        trail_sims,
        slot_trail_counts,
        time,
        scratch_world_verts,
        scratch_clip_poly,
        scratch_clip_a,
        scratch_clip_b,
        scratch_particle_indices,
        ..
    } = instance;

    let vertices = writable_buffer(vertices);
    let indices = writable_buffer(indices);
    let commands = writable_buffer(commands);
    let command_dark_colors = writable_buffer(command_dark_colors);
    let command_material_ids = writable_buffer(command_material_ids);
    let command_part_indices = writable_buffer(command_part_indices);
    vertices.clear();
    indices.clear();
    commands.clear();
    command_dark_colors.clear();
    command_material_ids.clear();
    command_part_indices.clear();
    if !slot_particle_counts.is_empty() {
        slot_particle_counts.fill(0);
    }
    if !slot_trail_counts.is_empty() {
        slot_trail_counts.fill(0);
    }

    let fallback_skin = active_skin.as_slice();
    let eff_skins: &[usize] = if active_skins.is_empty() {
        fallback_skin
    } else {
        active_skins.as_slice()
    };

    let mut active_clip: Option<(Vec<[Vec2; 3]>, Option<usize>, bool)> = None;
    let skeleton_color = controls.ext.skeleton_color;
    let pma = controls.ext.premultiplied_alpha;
    let mut part_index = 0u32;

    for &slot_idx in draw_order.iter() {
        if controls.ext.render_separators.contains(&slot_idx) {
            part_index += 1;
        }
        let start = indices.len() as u32;
        let vertex_start = vertices.len();
        let Some(slot) = data.slots.get(slot_idx) else {
            continue;
        };
        let (slot_color, slot_dark_color, slot_visible) = slot_states
            .get(slot_idx)
            .map(|s| (s.color, s.dark_color, s.visible))
            .unwrap_or((slot.color, slot.dark_color, slot.visible));
        //实例整骨架乘色、单插槽乘色与暗部色覆写在最终绘制时应用，混合快照始终保留动画原色。
        let slot_color = controls
            .colors
            .get(&slot_idx)
            .map_or(slot_color, |t| slot_color.mul(*t))
            .mul(skeleton_color);
        let slot_dark_color = controls.ext.dark_colors.get(&slot_idx).copied().unwrap_or(slot_dark_color);
        let Some(&base_bone_world) = world_transforms.get(slot.bone_index) else {
            continue;
        };
        let bone_world = controls
            .proportions
            .slot_transform(slot_idx)
            .map_or(base_bone_world, |t| base_bone_world.mul(t.to_affine()));

        let slot_material_id = if slot_material_ids.is_empty() {
            0
        } else {
            slot_material_ids.get(&slot_idx).copied().unwrap_or(0)
        };
        if slot_visible
            && active_bones_mask.get(slot.bone_index).copied().unwrap_or(true)
            && !controls.ext.is_bone_hidden(slot.bone_index)
            && let Some(att) =
                resolve_attachment_parts(data, attachment_index, eff_skins, skin_overrides, slot_states, slot_idx)
        {
            let remap = wardrobe.region(slot_idx, att.name());
            match att {
                Attachment::Clipping(clip) => {
                    let deforms = slot_deforms.get(slot_idx).map(Vec::as_slice).unwrap_or_default();
                    scratch_clip_poly.clear();
                    scratch_clip_poly.extend(crate::deform::world_vertices(&clip.polygon, &clip.weights, deforms, world_transforms, bone_world));
                    if scratch_clip_poly.len() >= 3 {
                        let clip_tris = triangulate_clip_polygon(scratch_clip_poly);
                        active_clip = Some((clip_tris, clip.end_slot, clip.inverted));
                    }
                }
                Attachment::Path(_) | Attachment::BoundingBox(_) | Attachment::Point(_) => {}
                Attachment::Particle(ptl) => {
                    if slot_color.a > 1e-4 {
                        let anim_opt = current_animation.and_then(|ai| data.animations.get(ai));
                        let anim_dur = anim_opt.map_or(0.0, |a| a.duration);
                        let ptl_track = anim_opt
                            .and_then(|a| a.particle_tracks.iter().find(|t| t.slot_index == slot_idx));
                        let rate_scale = slot_states
                            .get(slot_idx)
                            .map_or(1.0, |s| s.particle_rate_scale);
                        let world_sim = particle_sims.get(slot_idx);
                        let ptl_time = *time + *particle_preview_time_offset;
                        let index_offset = indices.len() as u32;
                        let (added, emitted_n) = if let Some((ctris, _, inverted)) = &active_clip {
                            scratch_world_verts.clear();
                            scratch_particle_indices.clear();
                            let n_live = crate::particles::emit_particle_geometry(
                                ptl,
                                bone_world,
                                slot_color,
                                ptl_time,
                                anim_dur,
                                rate_scale,
                                ptl_track.map(|t| t.rate_scale.as_slice()),
                                ptl_track.map(|t| t.burst.as_slice()),
                                world_sim,
                                scratch_world_verts,
                                scratch_particle_indices,
                            );
                            let mut count = 0u32;
                            let vlen = scratch_world_verts.len();
                            for chunk in scratch_particle_indices.chunks_exact(3) {
                                let (i0, i1, i2) =
                                    (chunk[0] as usize, chunk[1] as usize, chunk[2] as usize);
                                if i0 < vlen && i1 < vlen && i2 < vlen {
                                    let tri = [
                                        scratch_world_verts[i0],
                                        scratch_world_verts[i1],
                                        scratch_world_verts[i2],
                                    ];
                                    count += if *inverted {
                                        clip_triangle_inverted_with_tris(tri, ctris, vertices, indices)
                                    } else {
                                        clip_triangle_with_tris_scratch(
                                            tri,
                                            ctris,
                                            vertices,
                                            indices,
                                            scratch_clip_a,
                                            scratch_clip_b,
                                        )
                                    };
                                }
                            }
                            (count, n_live)
                        } else {
                            let before_i = indices.len();
                            let n_live = crate::particles::emit_particle_geometry(
                                ptl,
                                bone_world,
                                slot_color,
                                ptl_time,
                                anim_dur,
                                rate_scale,
                                ptl_track.map(|t| t.rate_scale.as_slice()),
                                ptl_track.map(|t| t.burst.as_slice()),
                                world_sim,
                                vertices,
                                indices,
                            );
                            ((indices.len() - before_i) as u32, n_live)
                        };
                        if slot_particle_counts.len() < data.slots.len() {
                            slot_particle_counts.resize(data.slots.len(), 0);
                        }
                        if let Some(slot_cnt) = slot_particle_counts.get_mut(slot_idx) {
                            *slot_cnt = emitted_n as u32;
                        }
                        if added > 0 {
                            push_command(
                                commands,
                                command_dark_colors,
                                command_material_ids,
                                command_part_indices,
                                remap.map_or(ptl.texture_id, |r| r.page),
                                slot.blend_mode as u32,
                                slot_dark_color,
                                slot_material_id,
                                part_index,
                                index_offset,
                                added,
                            );
                        }
                    }
                }
                Attachment::Trail(trail) => {
                    if slot_color.a > 1e-4 {
                        let sim = trail_sims.get(slot_idx);
                        let index_offset = indices.len() as u32;
                        let (added, pts_n) = if let Some((ctris, _, inverted)) = &active_clip {
                            scratch_world_verts.clear();
                            scratch_particle_indices.clear();
                            let n_pts = crate::trails::emit_trail_geometry(
                                trail,
                                bone_world,
                                slot_color,
                                sim,
                                scratch_world_verts,
                                scratch_particle_indices,
                            );
                            let mut count = 0u32;
                            let vlen = scratch_world_verts.len();
                            for chunk in scratch_particle_indices.chunks_exact(3) {
                                let (i0, i1, i2) =
                                    (chunk[0] as usize, chunk[1] as usize, chunk[2] as usize);
                                if i0 < vlen && i1 < vlen && i2 < vlen {
                                    let tri = [
                                        scratch_world_verts[i0],
                                        scratch_world_verts[i1],
                                        scratch_world_verts[i2],
                                    ];
                                    count += if *inverted {
                                        clip_triangle_inverted_with_tris(tri, ctris, vertices, indices)
                                    } else {
                                        clip_triangle_with_tris_scratch(
                                            tri,
                                            ctris,
                                            vertices,
                                            indices,
                                            scratch_clip_a,
                                            scratch_clip_b,
                                        )
                                    };
                                }
                            }
                            (count, n_pts)
                        } else {
                            let before_i = indices.len();
                            let n_pts = crate::trails::emit_trail_geometry(
                                trail,
                                bone_world,
                                slot_color,
                                sim,
                                vertices,
                                indices,
                            );
                            ((indices.len() - before_i) as u32, n_pts)
                        };
                        if slot_trail_counts.len() < data.slots.len() {
                            slot_trail_counts.resize(data.slots.len(), 0);
                        }
                        if let Some(slot_cnt) = slot_trail_counts.get_mut(slot_idx) {
                            *slot_cnt = pts_n as u32;
                        }
                        if added > 0 {
                            push_command(
                                commands,
                                command_dark_colors,
                                command_material_ids,
                                command_part_indices,
                                remap.map_or(trail.texture_id, |r| r.page),
                                slot.blend_mode as u32,
                                slot_dark_color,
                                slot_material_id,
                                part_index,
                                index_offset,
                                added,
                            );
                        }
                    }
                }
                Attachment::Region(region) => {
                    let tint = slot_color.mul(region.color);
                    if tint.a > 1e-4 {
                        let att_local = Affine2D::from_trs(region.x, region.y, region.rotation, 1.0, 1.0);
                        let world = bone_world.mul(att_local);
                        let hw = region.width * 0.5;
                        let hh = region.height * 0.5;
                        let seq_override = controls.ext.slot_sequence_frames.get(&slot_idx).copied();
                        let [u0, v0, u1, v1] =
                            resolve_sequence_uv(region.uv, region.sequence, *time, seq_override);

                        let q = [
                            make_vert(world.transform_point(Vec2::new(-hw, -hh)), u0, v1, tint),
                            make_vert(world.transform_point(Vec2::new(hw, -hh)), u1, v1, tint),
                            make_vert(world.transform_point(Vec2::new(hw, hh)), u1, v0, tint),
                            make_vert(world.transform_point(Vec2::new(-hw, hh)), u0, v0, tint),
                        ];
                        let clip_ref = active_clip.as_ref().map(|(p, _, inv)| (p.as_slice(), *inv));
                        let index_offset = indices.len() as u32;
                        let added = emit_tri_slice(
                            &[[q[0], q[1], q[2]], [q[0], q[2], q[3]]],
                            clip_ref,
                            vertices,
                            indices,
                            scratch_clip_a,
                            scratch_clip_b,
                        );
                        push_command(
                            commands,
                            command_dark_colors,
                            command_material_ids,
                            command_part_indices,
                            remap.map_or(region.texture_id, |r| r.page),
                            slot.blend_mode as u32,
                            slot_dark_color,
                            slot_material_id,
                            part_index,
                            index_offset,
                            added,
                        );
                    }
                }
                Attachment::Mesh(mesh) => {
                    let tint = slot_color.mul(mesh.color);
                    // 链接网格优先借用源网格的实时顶点/索引/权重，并按 inherit_deform 共享源插槽变形
                    let parent_opt = mesh
                        .parent_mesh
                        .as_ref()
                        .and_then(|link| data.find_mesh_by_ref(link).map(|pm| (link, pm)));
                    let (src_verts, src_weights, src_indices, deform_slot) = match parent_opt {
                        Some((link, pm)) if pm.vertices.len() == mesh.uvs.len() => {
                            let own_has_deform = slot_deforms
                                .get(slot_idx)
                                .is_some_and(|d| !d.is_empty());
                            let dslot = if !own_has_deform && link.inherit_deform {
                                link.slot_index
                            } else {
                                slot_idx
                            };
                            (&pm.vertices, &pm.weights, &pm.indices, dslot)
                        }
                        _ => (&mesh.vertices, &mesh.weights, &mesh.indices, slot_idx),
                    };
                    if tint.a > 1e-4 && src_verts.len() == mesh.uvs.len() {
                        let deforms = slot_deforms.get(deform_slot).map(Vec::as_slice).unwrap_or_default();
                        scratch_world_verts.clear();
                        let positions = crate::deform::world_vertices(src_verts, src_weights, deforms, world_transforms, bone_world);
                        scratch_world_verts.extend(positions.zip(&mesh.uvs).map(|(p, uv)| make_vert(p, uv.x, uv.y, tint)));

                        let index_offset = indices.len() as u32;
                        let mut added = 0u32;
                        if let Some((ctris, _, inverted)) = &active_clip {
                            let vlen = scratch_world_verts.len();
                            for chunk in src_indices.chunks_exact(3) {
                                let (i0, i1, i2) = (chunk[0] as usize, chunk[1] as usize, chunk[2] as usize);
                                if i0 < vlen && i1 < vlen && i2 < vlen {
                                    let tri = [
                                        scratch_world_verts[i0],
                                        scratch_world_verts[i1],
                                        scratch_world_verts[i2],
                                    ];
                                    added += if *inverted {
                                        clip_triangle_inverted_with_tris(tri, ctris, vertices, indices)
                                    } else {
                                        clip_triangle_with_tris_scratch(
                                            tri,
                                            ctris,
                                            vertices,
                                            indices,
                                            scratch_clip_a,
                                            scratch_clip_b,
                                        )
                                    };
                                }
                            }
                        } else {
                            // 无裁剪快速路径：整批追加共享网格顶点并偏移索引，顶点数减少约 3 倍
                            let base = vertices.len() as u32;
                            let vlen = scratch_world_verts.len() as u32;
                            vertices.extend_from_slice(scratch_world_verts);
                            for chunk in src_indices.chunks_exact(3) {
                                if chunk[0] < vlen && chunk[1] < vlen && chunk[2] < vlen {
                                    indices.push(base + chunk[0]);
                                    indices.push(base + chunk[1]);
                                    indices.push(base + chunk[2]);
                                    added += 3;
                                }
                            }
                        }

                        push_command(
                            commands,
                            command_dark_colors,
                            command_material_ids,
                            command_part_indices,
                            remap.map_or(mesh.texture_id, |r| r.page),
                            slot.blend_mode as u32,
                            slot_dark_color,
                            slot_material_id,
                            part_index,
                            index_offset,
                            added,
                        );
                    }
                }
            }
            if let Some(map) = remap {
                for v in &mut vertices[vertex_start..] { (v.u, v.v) = map.uv(v.u, v.v); }
            }
            if pma {
                for v in &mut vertices[vertex_start..] {
                    v.r *= v.a;
                    v.g *= v.a;
                    v.b *= v.a;
                }
            }
        }

        if let Some(range) = ranges.get_mut(slot_idx) {
            *range = [start, indices.len() as u32 - start];
        }
        if instance.highlighted_slot.is_some_and(|selected| selected != slot_idx) {
            for v in &mut vertices[vertex_start..] {
                v.a *= 0.18;
            }
        }
        if let Some((_, Some(end_slot), _)) = &active_clip
            && *end_slot == slot_idx
        {
            active_clip = None;
        }
    }
}

fn emit_tri_slice(
    tris: &[[RenderVertex; 3]],
    clip_state: Option<(&[[Vec2; 3]], bool)>,
    vertices: &mut Vec<RenderVertex>,
    indices: &mut Vec<u32>,
    poly_buf: &mut Vec<RenderVertex>,
    next_buf: &mut Vec<RenderVertex>,
) -> u32 {
    let mut added = 0u32;
    if let Some((ctris, inverted)) = clip_state {
        for &tri in tris {
            added += if inverted {
                clip_triangle_inverted_with_tris(tri, ctris, vertices, indices)
            } else {
                clip_triangle_with_tris_scratch(tri, ctris, vertices, indices, poly_buf, next_buf)
            };
        }
    } else {
        for &tri in tris {
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&tri);
            indices.extend_from_slice(&[base, base + 1, base + 2]);
            added += 3;
        }
    }
    added
}

#[allow(clippy::too_many_arguments)]
fn push_command(
    commands: &mut Vec<RenderCommand>,
    command_dark_colors: &mut Vec<Color>,
    command_material_ids: &mut Vec<u32>,
    command_part_indices: &mut Vec<u32>,
    texture_id: u32,
    blend_mode: u32,
    dark_color: Color,
    material_id: u32,
    part_index: u32,
    index_offset: u32,
    added_indices: u32,
) {
    if added_indices == 0 {
        return;
    }
    let same_dark = command_dark_colors.last().is_some_and(|d| {
        (d.r - dark_color.r).abs() < 1e-3
            && (d.g - dark_color.g).abs() < 1e-3
            && (d.b - dark_color.b).abs() < 1e-3
    });
    let same_material = command_material_ids.last().copied() == Some(material_id);
    let same_part = command_part_indices.last().copied() == Some(part_index);
    if let Some(last) = commands.last_mut()
        && last.texture_id == texture_id
        && last.blend_mode == blend_mode
        && same_dark
        && same_material
        && same_part
    {
        last.index_count += added_indices;
    } else {
        commands.push(RenderCommand {
            texture_id,
            blend_mode,
            index_offset,
            index_count: added_indices,
        });
        command_dark_colors.push(dark_color);
        command_material_ids.push(material_id);
        command_part_indices.push(part_index);
    }
}

#[inline]
fn make_vert(pos: Vec2, u: f32, v: f32, tint: crate::math::Color) -> RenderVertex {
    RenderVertex {
        x: pos.x,
        y: pos.y,
        u,
        v,
        r: tint.r,
        g: tint.g,
        b: tint.b,
        a: tint.a,
    }
}

// 计算序列帧附件当前帧对应的子 UV 区域（支持运行时手动定帧覆盖）
fn resolve_sequence_uv(
    uv: [f32; 4],
    seq: Option<SequenceConfig>,
    time: f32,
    frame_override: Option<u32>,
) -> [f32; 4] {
    let Some(s) = seq else {
        return uv;
    };
    if s.cols == 0 || s.rows == 0 || s.frame_count == 0 || (frame_override.is_none() && s.fps <= 0.0) {
        return uv;
    }
    let frame = match frame_override {
        Some(f) => f % s.frame_count,
        None => ((time.max(0.0) * s.fps).floor() as u32) % s.frame_count,
    };
    let col = frame % s.cols;
    let row = (frame / s.cols).min(s.rows - 1);
    let du = (uv[2] - uv[0]) / s.cols as f32;
    let dv = (uv[3] - uv[1]) / s.rows as f32;
    [
        uv[0] + col as f32 * du,
        uv[1] + row as f32 * dv,
        uv[0] + (col + 1) as f32 * du,
        uv[1] + (row + 1) as f32 * dv,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    //回调持有旧帧时保留其几何，回调释放后复用独占缓冲区。
    #[test]
    fn submitted_geometry_survives_rebuilds() {
        let data = crate::demo::create_demo_skeleton();
        let mut instance = SkeletonInstance::new(&data);
        build_render_data(&data, &mut instance);
        let submitted = instance.vertices.clone();
        assert!(!submitted.is_empty());
        let first = submitted[0].x;
        let revision = instance.render_revision;
        build_render_data(&data, &mut instance);
        assert_ne!(revision, instance.render_revision);
        assert!(!Arc::ptr_eq(&submitted, &instance.vertices));
        assert_eq!(submitted[0].x, first);
        let unique = instance.vertices.as_ptr();
        build_render_data(&data, &mut instance);
        assert_eq!(unique, instance.vertices.as_ptr());
    }

    // 自定义材质覆盖按材质 ID 自动拆批，相邻同材质自动合批，清除后恢复单批合并。
    #[test]
    fn slot_material_override_splits_and_remerges_batches() {
        use crate::model::{BlendMode, RegionAttachment, SlotData};

        let make_slot = |name: &str| SlotData {
            name: name.into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Region(RegionAttachment {
                name: name.into(),
                texture_id: 1,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                width: 32.0,
                height: 32.0,
                uv: [0.0, 0.0, 1.0, 1.0],
                color: Color::WHITE,
                sequence: None,
            })),
            extra_attachments: Vec::new(),
        };

        let mut data = crate::demo::create_demo_skeleton();
        data.slots.clear();
        data.skins.clear();
        data.animations.clear();
        data.slots.push(make_slot("back"));
        data.slots.push(make_slot("flame"));
        data.slots.push(make_slot("front"));

        let mut instance = SkeletonInstance::new(&data);
        build_render_data(&data, &mut instance);
        assert_eq!(instance.commands.len(), 1);
        assert_eq!(instance.commands[0].index_count, 18);
        assert_eq!(instance.command_material(0), 0);

        // 中间插槽替换为自定义材质 7：拆成 3 个批次 [0, 7, 0]
        assert!(instance.set_slot_material_by_name(&data, "flame", 7));
        assert!(!instance.set_slot_material_by_name(&data, "missing", 7));
        assert!(!instance.set_slot_material(99, 7));
        build_render_data(&data, &mut instance);
        assert_eq!(instance.commands.len(), 3);
        assert_eq!(instance.command_material_ids.as_slice(), &[0, 7, 0]);
        assert_eq!(
            instance.commands.iter().map(|c| c.index_count).collect::<Vec<_>>(),
            vec![6, 6, 6]
        );

        // 相邻两个插槽绑定同一个自定义材质 ID：自动合并为 1 个自定义批次 [7, 0]
        assert!(instance.set_slot_material(0, 7));
        build_render_data(&data, &mut instance);
        assert_eq!(instance.commands.len(), 2);
        assert_eq!(instance.command_material_ids.as_slice(), &[7, 0]);
        assert_eq!(
            instance.commands.iter().map(|c| c.index_count).collect::<Vec<_>>(),
            vec![12, 6]
        );

        // 将首插槽恢复默认（ID = 0），回到 3 批 [0, 7, 0]
        assert!(instance.set_slot_material(0, 0));
        build_render_data(&data, &mut instance);
        assert_eq!(instance.command_material_ids.as_slice(), &[0, 7, 0]);

        // 清除全部覆盖：恢复为单批合并 [0]
        instance.clear_slot_materials();
        build_render_data(&data, &mut instance);
        assert_eq!(instance.commands.len(), 1);
        assert_eq!(instance.commands[0].index_count, 18);
        assert_eq!(instance.command_material_ids.as_slice(), &[0]);
    }
}
