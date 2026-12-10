// 五大骨骼约束数学求解器：IK（单/双骨解析）、Transform、Path、Physics 弹簧物理、Slider 滑块

mod path;
pub(crate) use path::PathScratch;

use crate::curve::sample_curve;
use crate::math::{Affine2D, Vec2, shortest_angle_diff};
use crate::model::{
    Constraint, DriverSource, IkConstraint, InheritMode, PhysicsConstraint,
    PropertyTargetKind, SkeletonData, SliderConstraint,
    TransformConstraint,
};
use crate::runtime::{
    PhysicsOverride, SkeletonInstance, apply_single_anim, update_bone_descendants_world,
    update_bone_subtree_world,
};

pub(crate) const MIN_PHYSICS_DT: f32 = 1e-5;

//物理约束运行时状态，记录滞后位移、旋转、伸缩与速度。
#[derive(Debug, Clone, Copy, Default)]
pub struct PhysicsState {
    pub initialized: bool,
    pub prev_x: f32,
    pub prev_y: f32,
    pub prev_rot_deg: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub rot_offset: f32,
    pub rot_vel: f32,
    pub scale_offset: f32,
    pub scale_vel: f32,
    pub wind_phase: f32,
    remainder: f32,
    pending_motion: [f32; 3],
    // 最近一次实际施加到骨骼的偏移量（供编辑器视口可视化）
    pub last_applied_rot: f32,
    pub last_applied_dx: f32,
    pub last_applied_dy: f32,
}

// 预解算阶段：应用 Slider 滑块与通用属性驱动约束（跳过未启用皮肤的专属约束）
pub fn apply_slider_constraints(data: &SkeletonData, instance: &mut SkeletonInstance) {
    for (c_idx, constraint) in data.constraints.iter().enumerate() {
        let Constraint::Slider(slider) = constraint else {
            continue;
        };
        if !instance.is_constraint_active(data, c_idx) {
            continue;
        }
        let mix = instance.controls.constraints.get(&c_idx).copied().unwrap_or(slider.mix);
        let value_override = instance.controls.ext.slider_values.get(&c_idx).copied();
        apply_slider(data, instance, slider, mix, value_override);
    }
}

// 后解算阶段：按顺序求解 IK / Transform / Path / Physics 约束并刷新受影响子骨骼世界矩阵
pub fn apply_world_constraints(data: &SkeletonData, instance: &mut SkeletonInstance, dt: f32) {
    let mut phys_idx = 0usize;
    for (c_idx, constraint) in data.constraints.iter().enumerate() {
        let active = instance.is_constraint_active(data, c_idx);
        match constraint {
            Constraint::Slider(_) => {}
            Constraint::Ik(ik) if active => apply_ik(data, instance, ik, c_idx),
            Constraint::Transform(tc) if active => apply_transform(data, instance, tc, c_idx),
            Constraint::Path(pc) if active => {
                let mut scratch = std::mem::take(&mut instance.path_scratch);
                path::apply_path(data, instance, pc, c_idx, &mut scratch);
                instance.path_scratch = scratch;
            }
            Constraint::Physics(phy) => {
                if phys_idx >= instance.physics_states.len() {
                    instance.physics_states.resize(phys_idx + 1, PhysicsState::default());
                }
                if active {
                    apply_physics(data, instance, phy, c_idx, phys_idx, dt);
                }
                phys_idx += 1;
            }
            _ => {}
        }
    }
}

fn apply_slider(
    data: &SkeletonData,
    instance: &mut SkeletonInstance,
    slider: &SliderConstraint,
    mix: f32,
    value_override: Option<f32>,
) {
    let mix = mix.clamp(0.0, 1.0);
    if mix <= 1e-4 {
        return;
    }

    // 计算归一化输入参数 0..=1（运行时显式覆盖优先，其次驱动骨骼，否则取默认滑块值）
    let param = if let Some(v) = value_override {
        v.clamp(0.0, 1.0)
    } else if slider.driver_source != DriverSource::Manual && let Some(drv) = slider.driver_bone
        && let Some(pose) = instance.local_poses.get(drv)
    {
        let raw = match slider.driver_source {
            DriverSource::Manual | DriverSource::BoneX => pose.x,
            DriverSource::BoneY => pose.y,
            DriverSource::BoneRotation => pose.rotation,
            DriverSource::BoneScaleX => pose.scale_x,
            DriverSource::BoneScaleY => pose.scale_y,
        };
        let span = slider.driver_max_x - slider.driver_min_x;
        if span.abs() > 1e-4 {
            ((raw - slider.driver_min_x) / span).clamp(0.0, 1.0)
        } else {
            slider.value.clamp(0.0, 1.0)
        }
    } else {
        slider.value.clamp(0.0, 1.0)
    };

    // 1. 动画采样驱动（未勾选“仅驱动属性”时保留原有动画滑块能力）
    if !slider.drive_properties_only
        && let Some(anim) = data.animations.get(slider.animation_index)
    {
        let sample_t = param * anim.duration;
        let eff_skins = if instance.active_skins.is_empty() {
            instance.active_skin.as_slice()
        } else {
            instance.active_skins.as_slice()
        };
        apply_single_anim(
            data,
            anim,
            sample_t,
            mix,
            eff_skins,
            None,
            &mut instance.local_poses,
            &mut instance.slot_states,
            &mut instance.slot_deforms,
            &mut instance.ik_overrides,
            &mut instance.transform_overrides,
            &mut instance.path_overrides,
            &mut instance.physics_overrides,
            &mut instance.draw_order,
        );
    }

    // 2. 通用多目标属性驱动（驱动任意骨骼通道、插槽透明度、IK/物理/路径/变换约束参数）
    for target in &slider.targets {
        let curved = sample_curve(target.curve, param);
        let mapped = target.min_value + (target.max_value - target.min_value) * curved;
        match target.kind {
            PropertyTargetKind::BoneTranslateX => {
                if let Some(p) = instance.local_poses.get_mut(target.target_index) {
                    p.x = if target.additive {
                        p.x + mapped * mix
                    } else {
                        p.x + (mapped - p.x) * mix
                    };
                }
            }
            PropertyTargetKind::BoneTranslateY => {
                if let Some(p) = instance.local_poses.get_mut(target.target_index) {
                    p.y = if target.additive {
                        p.y + mapped * mix
                    } else {
                        p.y + (mapped - p.y) * mix
                    };
                }
            }
            PropertyTargetKind::BoneRotation => {
                if let Some(p) = instance.local_poses.get_mut(target.target_index) {
                    p.rotation = if target.additive {
                        p.rotation + mapped * mix
                    } else {
                        p.rotation + (mapped - p.rotation) * mix
                    };
                }
            }
            PropertyTargetKind::BoneScaleX => {
                if let Some(p) = instance.local_poses.get_mut(target.target_index) {
                    p.scale_x = if target.additive {
                        p.scale_x * (1.0 + mapped * mix)
                    } else {
                        p.scale_x + (mapped - p.scale_x) * mix
                    };
                }
            }
            PropertyTargetKind::BoneScaleY => {
                if let Some(p) = instance.local_poses.get_mut(target.target_index) {
                    p.scale_y = if target.additive {
                        p.scale_y * (1.0 + mapped * mix)
                    } else {
                        p.scale_y + (mapped - p.scale_y) * mix
                    };
                }
            }
            PropertyTargetKind::BoneShearX => {
                if let Some(p) = instance.local_poses.get_mut(target.target_index) {
                    p.shear_x = if target.additive {
                        p.shear_x + mapped * mix
                    } else {
                        p.shear_x + (mapped - p.shear_x) * mix
                    };
                }
            }
            PropertyTargetKind::SlotAlpha => {
                if let Some(st) = instance.slot_states.get_mut(target.target_index) {
                    let v = mapped.clamp(0.0, 1.0);
                    st.color.a = (st.color.a + (v - st.color.a) * mix).clamp(0.0, 1.0);
                }
            }
            PropertyTargetKind::IkMix => {
                if let Some(Constraint::Ik(c)) = data.constraints.get(target.target_index)
                    && let Some(ov) = instance.ik_overrides.get_mut(target.target_index)
                {
                    let mut cur = ov.unwrap_or((c.mix, c.softness, c.bend_positive, c.compress, c.stretch));
                    cur.0 = (cur.0 + (mapped.clamp(0.0, 1.0) - cur.0) * mix).clamp(0.0, 1.0);
                    *ov = Some(cur);
                }
            }
            PropertyTargetKind::PhysicsWind
            | PropertyTargetKind::PhysicsStrength
            | PropertyTargetKind::PhysicsMix => {
                if let Some(Constraint::Physics(c)) = data.constraints.get(target.target_index)
                    && let Some(ov) = instance.physics_overrides.get_mut(target.target_index)
                {
                    let mut cur = ov.unwrap_or_else(|| PhysicsOverride::from_constraint(c));
                    match target.kind {
                        PropertyTargetKind::PhysicsWind => {
                            cur.wind = if target.additive {
                                cur.wind + mapped * mix
                            } else {
                                cur.wind + (mapped - cur.wind) * mix
                            };
                        }
                        PropertyTargetKind::PhysicsStrength => {
                            cur.strength = (cur.strength + (mapped - cur.strength) * mix).max(0.5);
                        }
                        PropertyTargetKind::PhysicsMix => {
                            cur.mix = (cur.mix + (mapped.clamp(0.0, 1.0) - cur.mix) * mix).clamp(0.0, 1.0);
                        }
                        _ => {}
                    }
                    *ov = Some(cur);
                }
            }
            PropertyTargetKind::PathPosition => {
                if let Some(Constraint::Path(c)) = data.constraints.get(target.target_index)
                    && let Some(ov) = instance.path_overrides.get_mut(target.target_index)
                {
                    let mut cur = ov.unwrap_or_default();
                    let base = cur.position.unwrap_or(c.position);
                    cur.position = Some(base + (mapped - base) * mix);
                    *ov = Some(cur);
                }
            }
            PropertyTargetKind::TransformMix => {
                if let Some(Constraint::Transform(c)) = data.constraints.get(target.target_index)
                    && let Some(ov) = instance.transform_overrides.get_mut(target.target_index)
                {
                    let mut cur = ov.unwrap_or((c.rotate_mix, c.translate_mix, c.scale_mix, c.shear_mix));
                    let v = mapped.clamp(0.0, 1.0);
                    cur.0 += (v - cur.0) * mix;
                    cur.1 += (v - cur.1) * mix;
                    cur.2 += (v - cur.2) * mix;
                    cur.3 += (v - cur.3) * mix;
                    *ov = Some(cur);
                }
            }
        }
    }
}

fn apply_ik(data: &SkeletonData, instance: &mut SkeletonInstance, ik: &IkConstraint, constraint_idx: usize) {
    if !ik.enabled {
        return;
    }
    let (eff_mix, eff_softness, eff_bend_pos, eff_compress, eff_stretch) = instance
        .ik_overrides
        .get(constraint_idx)
        .and_then(|o| *o)
        .unwrap_or((ik.mix, ik.softness, ik.bend_positive, ik.compress, ik.stretch));
    if eff_mix <= 1e-4 || ik.target_bone >= instance.world_transforms.len() {
        return;
    }
    let target_w = instance.world_transforms[ik.target_bone];
    let target = Vec2::new(target_w.tx, target_w.ty);
    let mix = eff_mix.clamp(0.0, 1.0);

    match *ik.bones.as_slice() {
        // 单骨瞄准 IK（支持压缩与拉伸缩放，以及父骨骼镜像翻转）
        [b0] if b0 < data.bones.len() => {
            let w0 = instance.world_transforms[b0];
            let dx = target.x - w0.tx;
            let dy = target.y - w0.ty;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq < 1e-5 {
                return;
            }
            let parent_w = data.bones[b0]
                .parent
                .map(|p| instance.world_transforms[p])
                .unwrap_or(Affine2D::IDENTITY);
            let dir_local = parent_w
                .inverse()
                .map(|inv| inv.transform_vector(Vec2::new(dx, dy)))
                .unwrap_or(Vec2::new(dx, dy));
            let mut desired = dir_local.y.atan2(dir_local.x).to_degrees();
            if instance.local_poses[b0].scale_x < 0.0 {
                desired += 180.0;
            }
            let cur = instance.local_poses[b0].rotation;
            instance.local_poses[b0].rotation = cur + shortest_angle_diff(cur, desired) * mix;

            if eff_compress || eff_stretch {
                let s0 = (w0.a * w0.a + w0.c * w0.c).sqrt().max(1e-4);
                let bone_len_w = instance.effective_bone_length(data, b0).max(1.0) * s0;
                let raw_dist = dist_sq.sqrt();
                if (eff_compress && raw_dist < bone_len_w) || (eff_stretch && raw_dist > bone_len_w) {
                    let ratio = (raw_dist / bone_len_w).clamp(0.1, 4.0);
                    let factor = 1.0 + (ratio - 1.0) * mix;
                    instance.local_poses[b0].scale_x *= factor;
                    if ik.uniform {
                        instance.local_poses[b0].scale_y *= factor;
                    }
                }
            }
            update_bone_subtree_world(data, instance, b0);
        }
        // 双骨解析 IK（按实际世界缩放修正骨长与软度，通过父/子逆矩阵精确支持水平/垂直镜像与非均匀缩放）
        [b0, b1] if b0 < data.bones.len() && b1 < data.bones.len() => {
            let w0 = instance.world_transforms[b0];
            let w1 = instance.world_transforms[b1];
            let s0 = (w0.a * w0.a + w0.c * w0.c).sqrt().max(1e-4);
            let s1 = (w1.a * w1.a + w1.c * w1.c).sqrt().max(1e-4);
            let l1 = instance.effective_bone_length(data, b0).max(1.0) * s0;
            let l2 = instance.effective_bone_length(data, b1).max(1.0) * s1;
            let eff_soft_world = eff_softness * s0;
            let dx = target.x - w0.tx;
            let dy = target.y - w0.ty;
            let raw_dist = (dx * dx + dy * dy).sqrt().max(1e-4);

            // 软度过渡：接近伸直极限时平滑衰减距离避免膝肘突跳
            let max_reach = (l1 + l2 - 0.01).max(0.1);
            let min_reach = (l1 - l2).abs() + 0.01;
            let dist = if eff_soft_world > 1e-4 && raw_dist > max_reach - eff_soft_world {
                let over = raw_dist - (max_reach - eff_soft_world);
                (max_reach - eff_soft_world) + eff_soft_world * (1.0 - (-over / eff_soft_world).exp())
            } else {
                raw_dist
            }
            .clamp(min_reach, max_reach);

            let cos_a = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-1.0, 1.0);
            let cos_b = ((l1 * l1 + l2 * l2 - dist * dist) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
            let angle_a = cos_a.acos().to_degrees();
            let angle_b = cos_b.acos().to_degrees();

            let base_angle = dy.atan2(dx).to_degrees();
            let parent_w = data.bones[b0]
                .parent
                .map(|p| instance.world_transforms[p])
                .unwrap_or(Affine2D::IDENTITY);
            let parent_det = parent_w.a * parent_w.d - parent_w.b * parent_w.c;
            let parent_flip = if parent_det < 0.0 { -1.0 } else { 1.0 };
            // 镜像翻转时世界空间的膝肘弯曲方向同步镜像，确保左走与右走关节都朝前弯曲
            let world_bend_sign = (if eff_bend_pos { 1.0 } else { -1.0 }) * parent_flip;
            let world_rot0 = base_angle - world_bend_sign * angle_a;
            let world_rot1 = world_rot0 + world_bend_sign * (180.0 - angle_b);

            let (sin0, cos0) = world_rot0.to_radians().sin_cos();
            let dir0_local = parent_w
                .inverse()
                .map(|inv| inv.transform_vector(Vec2::new(cos0, sin0)))
                .unwrap_or(Vec2::new(cos0, sin0));
            let mut desired0 = dir0_local.y.atan2(dir0_local.x).to_degrees();
            let p0 = instance.local_poses[b0];
            if p0.scale_x < 0.0 {
                desired0 += 180.0;
            }

            // 基于 b0 求解后的目标世界矩阵反推 b1 的精确局部弯曲角，兼容镜像、斜切与半权重混合
            let w0_target = parent_w.mul(Affine2D::from_trs_shear(
                p0.x, p0.y, desired0, p0.scale_x, p0.scale_y, p0.shear_x, p0.shear_y,
            ));
            let (sin1, cos1) = world_rot1.to_radians().sin_cos();
            let mut desired1 = if let Some(inv0) = w0_target.inverse() {
                let d1 = inv0.transform_vector(Vec2::new(cos1, sin1));
                d1.y.atan2(d1.x).to_degrees()
            } else {
                let b0_flip = if parent_det * p0.scale_x * p0.scale_y < 0.0 { -1.0 } else { 1.0 };
                b0_flip * world_bend_sign * (180.0 - angle_b)
            };
            if instance.local_poses[b1].scale_x < 0.0 {
                desired1 += 180.0;
            }

            let cur0 = instance.local_poses[b0].rotation;
            let cur1 = instance.local_poses[b1].rotation;
            instance.local_poses[b0].rotation = cur0 + shortest_angle_diff(cur0, desired0) * mix;
            instance.local_poses[b1].rotation = cur1 + shortest_angle_diff(cur1, desired1) * mix;

            if (eff_stretch && raw_dist > l1 + l2)
                || (eff_compress && min_reach > 1.0 && raw_dist < min_reach)
            {
                let ref_len = if raw_dist > l1 + l2 { l1 + l2 } else { min_reach };
                let ratio = (raw_dist / ref_len).clamp(0.15, 4.0);
                let factor = 1.0 + (ratio - 1.0) * mix;
                instance.local_poses[b0].scale_x *= factor;
                if ik.uniform {
                    instance.local_poses[b0].scale_y *= factor;
                }
                if matches!(
                    data.bones[b1].inherit,
                    InheritMode::NoScale | InheritMode::NoScaleOrReflection
                ) {
                    instance.local_poses[b1].scale_x *= factor;
                    if ik.uniform {
                        instance.local_poses[b1].scale_y *= factor;
                    }
                }
            }
            update_bone_subtree_world(data, instance, b0);
        }
        _ => {}
    }
}

fn apply_transform(
    data: &SkeletonData,
    instance: &mut SkeletonInstance,
    tc: &TransformConstraint,
    constraint_idx: usize,
) {
    if tc.source_bone >= data.bones.len() {
        return;
    }
    let (rot_mix, tr_mix, sc_mix, sh_mix) = instance
        .transform_overrides
        .get(constraint_idx)
        .and_then(|o| *o)
        .unwrap_or((tc.rotate_mix, tc.translate_mix, tc.scale_mix, tc.shear_mix));

    let has_any = rot_mix.abs() > 1e-4
        || tr_mix.abs() > 1e-4
        || sc_mix.abs() > 1e-4
        || sh_mix.abs() > 1e-4
        || tc.translate_x_to_rotate.abs() > 1e-5;
    if !has_any {
        return;
    }

    if tc.local {
        let src_pose = instance.local_poses[tc.source_bone];
        let src_setup = data.bones[tc.source_bone].setup;
        let dx_setup = src_pose.x - src_setup.x;
        for &target_idx in &tc.target_bones {
            if target_idx >= data.bones.len() {
                continue;
            }
            let pose = &mut instance.local_poses[target_idx];
            if tc.relative {
                let dx = src_pose.x - src_setup.x;
                let dy = src_pose.y - src_setup.y;
                let drot = src_pose.rotation - src_setup.rotation;
                let dsx = src_pose.scale_x - src_setup.scale_x;
                let dsy = src_pose.scale_y - src_setup.scale_y;
                let dshx = src_pose.shear_x - src_setup.shear_x;
                let dshy = src_pose.shear_y - src_setup.shear_y;
                if tr_mix.abs() > 1e-4 {
                    pose.x += (dx + tc.offset_x) * tr_mix;
                    pose.y += (dy + tc.offset_y) * tr_mix;
                }
                if rot_mix.abs() > 1e-4 {
                    pose.rotation += (drot + tc.offset_rotation) * rot_mix;
                }
                if sc_mix.abs() > 1e-4 {
                    pose.scale_x += (dsx + tc.offset_scale_x) * sc_mix;
                    pose.scale_y += (dsy + tc.offset_scale_y) * sc_mix;
                }
                if sh_mix.abs() > 1e-4 {
                    pose.shear_x += dshx * sh_mix;
                    pose.shear_y += (dshy + tc.offset_shear_y) * sh_mix;
                }
            } else {
                if rot_mix.abs() > 1e-4 {
                    let diff = shortest_angle_diff(pose.rotation, src_pose.rotation + tc.offset_rotation);
                    pose.rotation += diff * rot_mix;
                }
                if tr_mix.abs() > 1e-4 {
                    pose.x += (src_pose.x - pose.x + tc.offset_x) * tr_mix;
                    pose.y += (src_pose.y - pose.y + tc.offset_y) * tr_mix;
                }
                if sc_mix.abs() > 1e-4 {
                    pose.scale_x += (src_pose.scale_x - pose.scale_x + tc.offset_scale_x) * sc_mix;
                    pose.scale_y += (src_pose.scale_y - pose.scale_y + tc.offset_scale_y) * sc_mix;
                }
                if sh_mix.abs() > 1e-4 {
                    pose.shear_y += (src_pose.shear_y - pose.shear_y + tc.offset_shear_y) * sh_mix;
                }
            }
            if tc.translate_x_to_rotate.abs() > 1e-5 {
                pose.rotation += dx_setup * tc.translate_x_to_rotate;
            }
            update_bone_subtree_world(data, instance, target_idx);
        }
        return;
    }

    // 世界空间绝对与相对变换约束求解
    let t = instance.world_transforms[tc.source_bone];
    let reflect_sign = if t.a * t.d - t.b * t.c >= 0.0 { 1.0 } else { -1.0 };
    let off_rot = tc.offset_rotation.to_radians() * reflect_sign;
    let off_shy = tc.offset_shear_y.to_radians() * reflect_sign;
    let src_dx = instance.local_poses[tc.source_bone].x - data.bones[tc.source_bone].setup.x;

    for &target_idx in &tc.target_bones {
        if target_idx >= data.bones.len() {
            continue;
        }
        let mut bm = instance.world_transforms[target_idx];

        if tc.relative {
            if rot_mix.abs() > 1e-4 {
                let r = wrap_rad(t.c.atan2(t.a) + off_rot) * rot_mix;
                let (sin, cos) = r.sin_cos();
                let (a, b, c, d) = (bm.a, bm.b, bm.c, bm.d);
                bm.a = cos * a - sin * c;
                bm.b = cos * b - sin * d;
                bm.c = sin * a + cos * c;
                bm.d = sin * b + cos * d;
            }
            if tr_mix.abs() > 1e-4 {
                let x = t.a * tc.offset_x + t.b * tc.offset_y + t.tx;
                let y = t.c * tc.offset_x + t.d * tc.offset_y + t.ty;
                bm.tx += x * tr_mix;
                bm.ty += y * tr_mix;
            }
            if sc_mix.abs() > 1e-4 {
                let sx = ((t.a * t.a + t.c * t.c).sqrt() - 1.0 + tc.offset_scale_x) * sc_mix + 1.0;
                bm.a *= sx;
                bm.c *= sx;
                let sy = ((t.b * t.b + t.d * t.d).sqrt() - 1.0 + tc.offset_scale_y) * sc_mix + 1.0;
                bm.b *= sy;
                bm.d *= sy;
            }
            if sh_mix.abs() > 1e-4 {
                let r = wrap_rad(t.d.atan2(t.b) - t.c.atan2(t.a) + off_shy) * sh_mix;
                let (sin, cos) = r.sin_cos();
                let (b, d) = (bm.b, bm.d);
                bm.b = cos * b - sin * d;
                bm.d = sin * b + cos * d;
            }
        } else {
            if rot_mix.abs() > 1e-4 {
                let r = wrap_rad(t.c.atan2(t.a) - bm.c.atan2(bm.a) + off_rot) * rot_mix;
                let (sin, cos) = r.sin_cos();
                let (a, b, c, d) = (bm.a, bm.b, bm.c, bm.d);
                bm.a = cos * a - sin * c;
                bm.b = cos * b - sin * d;
                bm.c = sin * a + cos * c;
                bm.d = sin * b + cos * d;
            }
            if tr_mix.abs() > 1e-4 {
                let x = t.a * tc.offset_x + t.b * tc.offset_y + t.tx;
                let y = t.c * tc.offset_x + t.d * tc.offset_y + t.ty;
                bm.tx += (x - bm.tx) * tr_mix;
                bm.ty += (y - bm.ty) * tr_mix;
            }
            if sc_mix.abs() > 1e-4 {
                let cur_sx = (bm.a * bm.a + bm.c * bm.c).sqrt();
                if cur_sx > 1e-5 {
                    let tgt_sx = (t.a * t.a + t.c * t.c).sqrt();
                    let factor = (cur_sx + (tgt_sx - cur_sx + tc.offset_scale_x) * sc_mix) / cur_sx;
                    bm.a *= factor;
                    bm.c *= factor;
                }
                let cur_sy = (bm.b * bm.b + bm.d * bm.d).sqrt();
                if cur_sy > 1e-5 {
                    let tgt_sy = (t.b * t.b + t.d * t.d).sqrt();
                    let factor = (cur_sy + (tgt_sy - cur_sy + tc.offset_scale_y) * sc_mix) / cur_sy;
                    bm.b *= factor;
                    bm.d *= factor;
                }
            }
            if sh_mix.abs() > 1e-4 {
                let by = bm.d.atan2(bm.b);
                let r = wrap_rad(t.d.atan2(t.b) - t.c.atan2(t.a) - (by - bm.c.atan2(bm.a)) + off_shy);
                let ang = by + r * sh_mix;
                let len = (bm.b * bm.b + bm.d * bm.d).sqrt();
                bm.b = ang.cos() * len;
                bm.d = ang.sin() * len;
            }
        }

        if tc.translate_x_to_rotate.abs() > 1e-5 {
            let r = (src_dx * tc.translate_x_to_rotate).to_radians();
            let (sin, cos) = r.sin_cos();
            let (a, b, c, d) = (bm.a, bm.b, bm.c, bm.d);
            bm.a = cos * a - sin * c;
            bm.b = cos * b - sin * d;
            bm.c = sin * a + cos * c;
            bm.d = sin * b + cos * d;
        }

        instance.world_transforms[target_idx] = bm;
        update_bone_descendants_world(data, instance, target_idx);
    }
}

#[inline]
fn wrap_rad(rad: f32) -> f32 {
    let mut r = rad % std::f32::consts::TAU;
    if r > std::f32::consts::PI {
        r -= std::f32::consts::TAU;
    } else if r < -std::f32::consts::PI {
        r += std::f32::consts::TAU;
    }
    r
}

fn apply_physics(
    data: &SkeletonData,
    instance: &mut SkeletonInstance,
    phy: &PhysicsConstraint,
    constraint_idx: usize,
    state_idx: usize,
    dt: f32,
) {
    let b = phy.bone_index;
    if b >= data.bones.len() {
        return;
    }

    let eff = instance
        .physics_overrides
        .get(constraint_idx)
        .and_then(|o| *o)
        .unwrap_or_else(|| PhysicsOverride::from_constraint(phy));
    let eff_mix = eff.mix.clamp(0.0, 1.0);
    let w = instance.world_transforms[b];
    let world_rot = w.world_rotation_deg();

    if !instance.physics_enabled || !phy.enabled || eff_mix <= 1e-4 {
        let st = &mut instance.physics_states[state_idx];
        st.prev_x = w.tx;
        st.prev_y = w.ty;
        st.prev_rot_deg = world_rot;
        st.initialized = true;
        st.last_applied_rot = 0.0;
        st.last_applied_dx = 0.0;
        st.last_applied_dy = 0.0;
        return;
    }

    let host_motion = instance.pending_physics_translation;
    let host_rot = instance.pending_physics_rotation;
    let bone_len = instance.effective_bone_length(data, b).max(16.0);
    let st = &mut instance.physics_states[state_idx];
    if !st.initialized {
        st.prev_x = w.tx;
        st.prev_y = w.ty;
        st.prev_rot_deg = world_rot;
        st.initialized = true;
        if host_motion == Vec2::ZERO && host_rot.is_none() { return; }
    }

    if dt > MIN_PHYSICS_DT {
        let clamped_dt = dt.min(0.1);
        let max_step_disp = phy.limit.max(20.0);
        // 旋转惯性注入：由绕指定原点的旋转计算本骨切向线位移与附加角位移
        let (rot_dx, rot_dy, rot_ddeg) = if let Some((origin, deg)) = host_rot {
            let (s, c) = deg.to_radians().sin_cos();
            let rx = w.tx - origin.x;
            let ry = w.ty - origin.y;
            ((rx * c - ry * s) - rx, (rx * s + ry * c) - ry, deg)
        } else {
            (0.0, 0.0, 0.0)
        };
        let raw_dx = (w.tx - st.prev_x) + host_motion.x + rot_dx;
        let raw_dy = (w.ty - st.prev_y) + host_motion.y + rot_dy;
        let move_dist = raw_dx.hypot(raw_dy);
        let (move_dx, move_dy) = if move_dist > max_step_disp {
            let s = max_step_disp / move_dist;
            (raw_dx * s, raw_dy * s)
        } else {
            (raw_dx, raw_dy)
        };
        let move_drot = (shortest_angle_diff(st.prev_rot_deg, world_rot) + rot_ddeg).clamp(-45.0, 45.0);
        st.prev_x = w.tx;
        st.prev_y = w.ty;
        st.prev_rot_deg = world_rot;

        let target_step = phy.step.clamp(1.0 / 240.0, 1.0 / 20.0);
        st.remainder += clamped_dt;
        let substeps = ((st.remainder + 1e-7) / target_step).floor() as usize;
        st.pending_motion[0] += move_dx;
        st.pending_motion[1] += move_dy;
        st.pending_motion[2] += move_drot;
        let used = target_step * substeps as f32;
        let fraction = (used / st.remainder).min(1.0);
        let motion = st.pending_motion.map(|v| v * fraction);
        for v in &mut st.pending_motion { *v *= 1.0 - fraction; }
        st.remainder = (st.remainder - used).max(0.0);

        let mass = eff.mass.max(0.05);
        let inertia = eff.inertia.clamp(0.0, 3.0);
        let omega = (eff.strength.clamp(0.5, 400.0) / mass).sqrt() * 2.2;
        //高刚度、低质量时进一步细分积分，避免长子步令弹簧在两端限幅之间跳动。
        let divisions = (omega * target_step).ceil().max(1.0) as usize;
        let substeps = substeps * divisions;
        let sub_dt = target_step / divisions as f32;
        let [step_dx, step_dy, step_drot] = motion.map(|v| v / substeps.max(1) as f32);
        let zeta = eff.damping.clamp(0.02, 2.0);
        let damp = (-2.0 * zeta * omega * sub_dt).exp();
        let max_disp = (bone_len * 1.6).clamp(36.0, 140.0);
        let max_ang = phy.max_angle.clamp(5.0, 180.0);
        let turb = phy.wind_turbulence.clamp(0.0, 1.5);
        let w_rad = eff.wind_angle.to_radians();
        let gw_rad = instance.physics_wind_angle_deg.to_radians();
        let g_rad = phy.gravity_angle.to_radians();
        let wind_x = eff.wind * w_rad.cos() + instance.physics_wind_offset * gw_rad.cos();
        let wind_y = eff.wind * w_rad.sin() + instance.physics_wind_offset * gw_rad.sin();
        let grav_total = eff.gravity * instance.physics_gravity_scale;
        let grav_x = grav_total * g_rad.cos();
        let grav_y = grav_total * g_rad.sin();

        for _ in 0..substeps {
            st.wind_phase += sub_dt * 3.8;
            let gust_mul = 1.0
                + turb
                    * (0.65 * st.wind_phase.sin()
                        + 0.35 * (st.wind_phase * 2.3 + b as f32 * 0.7).cos());
            let ext_fx = (wind_x * gust_mul + grav_x) * 900.0 / mass;
            let ext_fy = (wind_y * gust_mul + grav_y) * 900.0 / mass;

            // 使用含当前物理摆角的世界朝向计算切向力矩，确保重力/风力在任意朝向下指向自然平衡点
            let cur_rad = (world_rot + st.rot_offset * phy.rotate_mix * eff_mix).to_radians();
            let dir_x = cur_rad.cos();
            let dir_y = cur_rad.sin();
            let perp_x = -dir_y;
            let perp_y = dir_x;

            // 1. 2D 世界平动弹簧（惯性滞后 + 恢复力 + 任意风向/重力 + 指数阻尼）
            st.offset_x = (st.offset_x - step_dx * inertia).clamp(-max_disp, max_disp);
            st.offset_y = (st.offset_y - step_dy * inertia).clamp(-max_disp, max_disp);
            let ax = -omega * omega * st.offset_x + ext_fx * 0.25;
            let ay = -omega * omega * st.offset_y + ext_fy * 0.25;
            st.vel_x = (st.vel_x + ax * sub_dt) * damp;
            st.vel_y = (st.vel_y + ay * sub_dt) * damp;
            st.offset_x = (st.offset_x + st.vel_x * sub_dt).clamp(-max_disp, max_disp);
            st.offset_y = (st.offset_y + st.vel_y * sub_dt).clamp(-max_disp, max_disp);

            // 2. 旋转摆锤弹簧（切向位移惯性 + 旋转惯性 + 世界外力切向力矩）
            let tangential_disp = step_dx * perp_x + step_dy * perp_y;
            let tangential_force = ext_fx * perp_x + ext_fy * perp_y;
            st.rot_offset = (st.rot_offset
                - (tangential_disp / bone_len).to_degrees() * inertia
                - step_drot * inertia * 0.85)
                .clamp(-max_ang, max_ang);
            let rot_acc = (tangential_force / bone_len).to_degrees() * 0.55 - omega * omega * st.rot_offset;
            st.rot_vel = (st.rot_vel + rot_acc * sub_dt) * damp;
            st.rot_offset = (st.rot_offset + st.rot_vel * sub_dt).clamp(-max_ang, max_ang);

            // 3. 轴向弹性伸缩（用于软体、Q 弹或布料拉伸）
            let axial_disp = step_dx * dir_x + step_dy * dir_y;
            let axial_force = ext_fx * dir_x + ext_fy * dir_y;
            st.scale_offset = (st.scale_offset - (axial_disp / bone_len) * inertia * 0.45).clamp(-0.45, 0.45);
            let scale_acc = (axial_force / bone_len) * 0.008 - omega * omega * st.scale_offset;
            st.scale_vel = (st.scale_vel + scale_acc * sub_dt) * damp;
            st.scale_offset = (st.scale_offset + st.scale_vel * sub_dt).clamp(-0.45, 0.45);
        }
    }

    let world_dx = st.offset_x * phy.translate_mix * eff_mix;
    let world_dy = st.offset_y * phy.effective_y_mix() * eff_mix;
    let drot = st.rot_offset * phy.rotate_mix * eff_mix;
    let dscale = st.scale_offset * phy.scale_x_mix * eff_mix;
    let dshear = st.rot_offset * 0.6 * phy.shear_x_mix * eff_mix;
    st.last_applied_rot = drot;
    st.last_applied_dx = world_dx;
    st.last_applied_dy = world_dy;

    // 将世界平动偏移逆变换到父骨骼局部坐标系，并在镜像父骨下翻转旋转增量符号
    let world_delta = Vec2::new(world_dx, world_dy);
    let parent_w = data.bones[b]
        .parent
        .map(|parent_idx| instance.world_transforms[parent_idx])
        .unwrap_or(Affine2D::IDENTITY);
    let local_delta = parent_w
        .inverse()
        .map_or(world_delta, |inv| inv.transform_vector(world_delta));
    let parent_flip = if parent_w.a * parent_w.d - parent_w.b * parent_w.c < 0.0 { -1.0 } else { 1.0 };

    instance.local_poses[b].x += local_delta.x;
    instance.local_poses[b].y += local_delta.y;
    instance.local_poses[b].rotation += drot * parent_flip;
    if dscale.abs() > 1e-5 {
        instance.local_poses[b].scale_x = (instance.local_poses[b].scale_x * (1.0 + dscale)).clamp(0.15, 4.0);
    }
    if dshear.abs() > 1e-5 {
        instance.local_poses[b].shear_x += dshear;
    }
    update_bone_subtree_world(data, instance, b);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BoneData, BonePose, SkeletonData, compile_skeleton};

    // 验证角色水平翻转朝左（root.scale_x = -1）时，2-Bone IK 膝盖正确镜像朝左前弯且脚尖严密命中目标
    #[test]
    fn two_bone_ik_mirrors_knee_direction_and_hits_target_when_flipped_x() {
        let mk_bone = |name: &str, parent: Option<usize>, len: f32, x: f32, y: f32, rot: f32| BoneData {
            name: name.to_string(),
            parent,
            length: len,
            inherit: InheritMode::Normal,
            setup: BonePose { x, y, rotation: rot, scale_x: 1.0, scale_y: 1.0, shear_x: 0.0, shear_y: 0.0 },
            control: None,
        };
        let mut skel = SkeletonData {
            name: "ik_mirror_test".to_string(),
            bones: vec![
                mk_bone("root", None, 30.0, 0.0, 0.0, 0.0),
                mk_bone("hip", Some(0), 20.0, 0.0, 88.0, 90.0),
                mk_bone("thigh", Some(1), 45.0, -3.0, 10.0, -172.0),
                mk_bone("shin", Some(2), 45.0, 45.0, 0.0, -10.0),
                mk_bone("ik_foot", Some(0), 20.0, -10.0, 0.0, 0.0),
            ],
            slots: Vec::new(),
            skins: Vec::new(),
            constraints: vec![Constraint::Ik(IkConstraint {
                name: "ik_leg".to_string(),
                bones: vec![2, 3],
                target_bone: 4,
                mix: 1.0,
                bend_positive: false,
                softness: 0.0,
                compress: false,
                stretch: false,
                uniform: false,
                enabled: true,
            })],
            animations: Vec::new(),
            textures: Vec::new(),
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
        compile_skeleton(&mut skel).unwrap();

        let eval_knee_and_foot = |facing: f32| -> (Vec2, Vec2, Vec2) {
            let mut inst = SkeletonInstance::new(&skel);
            inst.local_poses[0].scale_x = facing;
            inst.update_world_transforms(&skel);
            let hip = Vec2::new(inst.world_transforms[2].tx, inst.world_transforms[2].ty);
            let knee = Vec2::new(inst.world_transforms[3].tx, inst.world_transforms[3].ty);
            let foot = inst.world_transforms[3].transform_point(Vec2::new(45.0, 0.0));
            let target = Vec2::new(inst.world_transforms[4].tx, inst.world_transforms[4].ty);
            let err = (foot.x - target.x).hypot(foot.y - target.y);
            assert!(err < 0.05, "facing={facing} 脚尖未命中 IK 目标: foot={foot:?}, target={target:?}, err={err}");
            (hip, knee, foot)
        };

        let (hip_r, knee_r, _) = eval_knee_and_foot(1.0);
        assert!(knee_r.x > hip_r.x + 5.0, "朝右时膝盖应朝右前弯: hip={hip_r:?}, knee={knee_r:?}");

        let (hip_l, knee_l, _) = eval_knee_and_foot(-1.0);
        assert!(knee_l.x < hip_l.x - 5.0, "朝左时膝盖应镜像朝左前弯: hip={hip_l:?}, knee={knee_l:?}");
        assert!((knee_l.x + knee_r.x).abs() < 0.05 && (knee_l.y - knee_r.y).abs() < 0.05);
    }
}
