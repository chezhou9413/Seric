//在工程进入运行时前校验骨骼与顶点引用，并给出资源名称。

use crate::{Attachment, Constraint, SkeletonData, Vec2};

//保证网格读写、蒙皮与约束轨道可以安全按索引访问。
pub(crate) fn validate_geometry(data: &SkeletonData) -> Result<(), String> {
    let bones = data.bones.len();
    let slots = data.slots.len();
    if bones == 0 {
        return Err("工程至少需要一根骨骼".into());
    }
    for sample in data.blend_pads.iter().flat_map(|pad| &pad.samples) {
        if sample.bone_deltas.iter().any(|d| d.bone_index >= bones) {
            return Err("混合盘姿态引用了无效骨骼".into());
        }
        if let Some(order) = &sample.draw_order {
            let mut seen = vec![false; slots];
            if order.len() != slots || order.iter().any(|&i| i >= slots || std::mem::replace(&mut seen[i], true)) {
                return Err("混合盘姿态的绘制顺序必须包含每个插槽且仅出现一次".into());
            }
        }
        for delta in &sample.slot_deforms {
            let Some(slot) = data.slots.get(delta.slot_index) else { return Err("混合盘变形引用了无效插槽".into()); };
            let valid = slot.attachment.iter().chain(&slot.extra_attachments)
                .chain(data.skins.iter().flat_map(|s| &s.entries).filter(|e| e.slot_index == delta.slot_index).map(|e| &e.attachment))
                .any(|a| matches!(a, Attachment::Mesh(m) if m.vertices.len() == delta.offsets.len()));
            if !valid {
                return Err(format!("混合盘变形与插槽「{}」的网格顶点数量不匹配", slot.name));
            }
        }
    }
    for page in &data.textures {
        if let Some(edges) = &page.pick_alpha_edges {
            let size = page.width.checked_mul(page.height).unwrap_or(0);
            if size == 0 || edges.last().is_some_and(|&end| end >= size)
                || edges.windows(2).any(|pair| pair[0] >= pair[1]) {
                return Err(format!("图集 '{}' 的透明度索引无效", page.name));
            }
        }
    }
    for bone in &data.bones {
        let p = bone.setup;
        if ![
            p.x,
            p.y,
            p.rotation,
            p.scale_x,
            p.scale_y,
            p.shear_x,
            p.shear_y,
            bone.length,
        ]
        .iter()
        .all(|v| v.is_finite())
        {
            return Err(format!("骨骼 '{}' 含有无效数值", bone.name));
        }
    }
    for skin in &data.skins {
        for entry in &skin.entries {
            if entry.slot_index >= slots {
                return Err(format!(
                    "皮肤附件 '{}' 引用了不存在的插槽",
                    entry.attachment.name()
                ));
            }
        }
        if skin.bones.iter().any(|&b| b >= bones) {
            return Err(format!("皮肤 '{}' 引用了不存在的骨骼", skin.name));
        }
        if skin.constraints.iter().any(|&c| c >= data.constraints.len()) {
            return Err(format!("皮肤 '{}' 引用了不存在的约束", skin.name));
        }
    }
    let finite = |v: &Vec2| v.x.is_finite() && v.y.is_finite();
    for att in data.attachments() {
        let (points, weights) = match att {
            Attachment::Mesh(m) => {
                if m.vertices.len() != m.uvs.len()
                    || !m.indices.len().is_multiple_of(3)
                    || m.indices.iter().any(|&i| i as usize >= m.vertices.len())
                    || !m.uvs.iter().all(finite)
                {
                    return Err(format!("网格 '{}' 的顶点、UV 或三角形索引不匹配", m.name));
                }
                (&m.vertices, &m.weights)
            }
            Attachment::Path(p) => (&p.points, &p.weights),
            Attachment::Clipping(c) => {
                if c.end_slot.is_some_and(|i| i >= slots) {
                    return Err(format!("遮罩 '{}' 的结束插槽越界", c.name));
                }
                (&c.polygon, &c.weights)
            }
            Attachment::BoundingBox(b) => (&b.polygon, &b.weights),
            Attachment::Point(pt) => {
                if ![pt.x, pt.y, pt.rotation].iter().all(|v| v.is_finite()) {
                    return Err(format!("挂点 '{}' 含有无效坐标", pt.name));
                }
                continue;
            }
            Attachment::Particle(ptl) => {
                let shape_ok = match ptl.shape {
                    crate::particles::ParticleEmitterShape::Point => true,
                    crate::particles::ParticleEmitterShape::Circle { radius }
                    | crate::particles::ParticleEmitterShape::Ring { radius } => {
                        radius.is_finite() && radius >= 0.0
                    }
                    crate::particles::ParticleEmitterShape::Line { half_length } => {
                        half_length.is_finite() && half_length >= 0.0
                    }
                    crate::particles::ParticleEmitterShape::Box { half_width, half_height } => {
                        half_width.is_finite()
                            && half_height.is_finite()
                            && half_width >= 0.0
                            && half_height >= 0.0
                    }
                };
                let color_ok = |c: crate::math::Color| {
                    [c.r, c.g, c.b, c.a].iter().all(|v| v.is_finite())
                };
                let seq_ok = ptl.sequence.is_none_or(|s| s.fps.is_finite());
                if !shape_ok
                    || !seq_ok
                    || !color_ok(ptl.color_start)
                    || !color_ok(ptl.color_mid)
                    || !color_ok(ptl.color_end)
                    || ![
                        ptl.x, ptl.y, ptl.rotation, ptl.emit_rate, ptl.emit_over_distance,
                        ptl.lifetime, ptl.lifetime_var, ptl.speed, ptl.speed_var, ptl.angle_deg,
                        ptl.spread_deg, ptl.gravity_x, ptl.gravity_y, ptl.drag,
                        ptl.noise_strength, ptl.noise_frequency, ptl.size_start, ptl.size_end,
                        ptl.size_var, ptl.spin_deg, ptl.spin_var, ptl.fade_in, ptl.fade_out,
                    ]
                    .iter()
                    .chain(&ptl.uv)
                    .all(|v| v.is_finite())
                    || ptl.emit_over_distance < 0.0
                    || ptl.noise_strength < 0.0
                    || ptl.noise_frequency < 0.0
                {
                    return Err(format!("粒子发射器 '{}' 含有无效数值", ptl.name));
                }
                continue;
            }
            Attachment::Trail(tr) => {
                let color_ok = |c: crate::math::Color| {
                    [c.r, c.g, c.b, c.a].iter().all(|v| v.is_finite())
                };
                if !color_ok(tr.color_start)
                    || !color_ok(tr.color_mid)
                    || !color_ok(tr.color_end)
                    || ![
                        tr.tip_a.x, tr.tip_a.y, tr.tip_b.x, tr.tip_b.y, tr.width_start,
                        tr.width_end, tr.lifetime, tr.min_step, tr.fade_in, tr.fade_out,
                        tr.uv_tile,
                    ]
                    .iter()
                    .all(|v| v.is_finite())
                    || tr.lifetime <= 0.0
                    || tr.min_step < 0.0
                    || tr.uv_tile <= 0.0
                {
                    return Err(format!("刀光拖尾 '{}' 含有无效数值", tr.name));
                }
                continue;
            }
            Attachment::Region(r) => {
                if ![r.x, r.y, r.rotation, r.width, r.height]
                    .iter()
                    .chain(&r.uv)
                    .all(|v| v.is_finite())
                {
                    return Err(format!("图像 '{}' 含有无效坐标", r.name));
                }
                continue;
            }
        };
        if !points.iter().all(finite)
            || (!weights.is_empty() && weights.len() != points.len())
            || weights.iter().flatten().any(|w| {
                w.bone_index >= bones
                    || !w.weight.is_finite()
                    || w.weight < 0.0
                    || !finite(&w.local_pos)
            })
        {
            return Err(format!("附件 '{}' 的坐标或蒙皮权重无效", att.name()));
        }
    }
    for c in &data.constraints {
        let valid = match c {
            Constraint::Ik(x) => x.target_bone < bones && x.bones.iter().all(|&i| i < bones),
            Constraint::Transform(x) => {
                x.source_bone < bones && x.target_bones.iter().all(|&i| i < bones)
            }
            Constraint::Path(x) => x.path_slot < slots && x.bones.iter().all(|&i| i < bones),
            Constraint::Physics(x) => x.bone_index < bones,
            Constraint::Slider(x) => {
                let anim_ok = x.drive_properties_only || x.animation_index < data.animations.len();
                let targets_ok = x.targets.iter().all(|t| {
                    t.min_value.is_finite()
                        && t.max_value.is_finite()
                        && match t.kind {
                            crate::PropertyTargetKind::BoneTranslateX
                            | crate::PropertyTargetKind::BoneTranslateY
                            | crate::PropertyTargetKind::BoneRotation
                            | crate::PropertyTargetKind::BoneScaleX
                            | crate::PropertyTargetKind::BoneScaleY
                            | crate::PropertyTargetKind::BoneShearX => t.target_index < bones,
                            crate::PropertyTargetKind::SlotAlpha => t.target_index < slots,
                            crate::PropertyTargetKind::IkMix
                            | crate::PropertyTargetKind::PhysicsWind
                            | crate::PropertyTargetKind::PhysicsStrength
                            | crate::PropertyTargetKind::PhysicsMix
                            | crate::PropertyTargetKind::PathPosition
                            | crate::PropertyTargetKind::TransformMix => {
                                t.target_index < data.constraints.len()
                            }
                        }
                });
                anim_ok && x.driver_bone.is_none_or(|i| i < bones) && targets_ok
            }
        };
        if !valid {
            return Err(format!("约束 '{}' 引用了不存在的资源", c.name()));
        }
    }
    for a in &data.animations {
        if a.ik_tracks.iter().any(|t| {
            !matches!(
                data.constraints.get(t.constraint_index),
                Some(Constraint::Ik(_))
            )
        }) || a.transform_tracks.iter().any(|t| {
            !matches!(
                data.constraints.get(t.constraint_index),
                Some(Constraint::Transform(_))
            )
        }) || a.path_tracks.iter().any(|t| {
            !matches!(
                data.constraints.get(t.constraint_index),
                Some(Constraint::Path(_))
            )
        }) || a.physics_tracks.iter().any(|t| {
            !matches!(
                data.constraints.get(t.constraint_index),
                Some(Constraint::Physics(_))
            )
        }) {
            return Err(format!("动画 '{}' 的轨道与目标约束类型不匹配", a.name));
        }
        if a.particle_tracks.iter().any(|pt| {
            pt.slot_index >= slots
                || pt.rate_scale.iter().any(|k| !k.time.is_finite() || !k.value.is_finite())
                || pt.burst.iter().any(|k| !k.time.is_finite() || !k.value.is_finite())
        }) {
            return Err(format!("动画 '{}' 的粒子轨道引用越界或含有无效数值", a.name));
        }
        if a.trail_tracks.iter().any(|tt| {
            tt.slot_index >= slots
                || tt.active.iter().any(|k| !k.time.is_finite() || !k.value.is_finite())
        }) {
            return Err(format!("动画 '{}' 的刀光拖尾轨道引用越界或含有无效数值", a.name));
        }
        if a.blend_pad_tracks.iter().any(|bt| {
            bt.pad_index >= data.blend_pads.len()
                || bt.xy.iter().any(|k| !k.time.is_finite() || !k.x.is_finite() || !k.y.is_finite())
        }) {
            return Err(format!("动画 '{}' 的 2.5D 混合盘轨道引用越界或含有无效数值", a.name));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    //损坏的 UV 数组必须在细分或绘制前得到明确错误。
    #[test]
    fn rejects_short_uv_array() {
        let mut data = crate::demo::create_demo_skeleton();
        let region = crate::RegionAttachment {
            name: "测试".into(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 8.0,
            height: 8.0,
            color: crate::Color::WHITE,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        };
        let mut mesh = crate::region_to_mesh(&region, 1, 1);
        mesh.uvs.pop();
        data.slots[0].attachment = Some(Attachment::Mesh(mesh));
        assert!(
            crate::compile_skeleton(&mut data)
                .unwrap_err()
                .contains("UV")
        );
    }
}
