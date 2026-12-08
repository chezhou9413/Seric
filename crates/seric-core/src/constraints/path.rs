use crate::curve::eval_cubic_scalar;
use crate::math::{Vec2, shortest_angle_diff};
use crate::model::{Attachment, PathConstraint, PathSpacingMode, SkeletonData};
use crate::runtime::{SkeletonInstance, update_bone_subtree_world};

//同一播放实例的路径约束共用采样缓冲，容量随最大路径增长。
#[derive(Debug, Clone, Default)]
pub(crate) struct PathScratch {
    control_points: Vec<Vec2>,
    polyline: Vec<Vec2>,
    distances: Vec<f32>,
}

//沿当前路径按累计弧长定位骨骼，再将世界姿态写回局部坐标。
pub(super) fn apply_path(
    data: &SkeletonData,
    instance: &mut SkeletonInstance,
    pc: &PathConstraint,
    constraint_idx: usize,
    scratch: &mut PathScratch,
) {
    let Some(slot) = data.slots.get(pc.path_slot) else {
        return;
    };
    let Some(Attachment::Path(path)) = instance.resolve_attachment(data, pc.path_slot) else {
        return;
    };
    if path.points.len() < 2 || slot.bone_index >= instance.world_transforms.len() {
        return;
    }

    let ov = instance
        .path_overrides
        .get(constraint_idx)
        .and_then(|o| *o)
        .unwrap_or_default();
    let eff_position = ov.position.unwrap_or(pc.position);
    let eff_spacing = ov.spacing.unwrap_or(pc.spacing);
    let mix_p = ov.mix_position.unwrap_or(pc.mix_position).clamp(0.0, 1.0);
    let mix_r = ov.mix_rotate.unwrap_or(pc.mix_rotate).clamp(0.0, 1.0);

    let slot_world = instance.world_transforms[slot.bone_index];
    let slot_scale = (slot_world.a * slot_world.a + slot_world.c * slot_world.c)
        .sqrt()
        .max(1e-4);
    let deforms = instance
        .slot_deforms
        .get(pc.path_slot)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let closed = path.closed;
    let raw_world = &mut scratch.control_points;
    raw_world.clear();
    raw_world.extend(crate::deform::world_vertices(
        &path.points,
        &path.weights,
        deforms,
        &instance.world_transforms,
        slot_world,
    ));

    // 三次贝塞尔路径（每 3 点为 [入柄, 锚点, 出柄]）细分为平滑折线采样
    let world_pts: &[Vec2] =
        if path.is_bezier && raw_world.len() >= 6 && raw_world.len().is_multiple_of(3) {
            let knots = raw_world.len() / 3;
            let seg_count = if closed { knots } else { knots - 1 };
            let steps = 8usize;
            let poly = &mut scratch.polyline;
            poly.clear();
            poly.reserve(seg_count * steps + 1);
            for k in 0..seg_count {
                let next_k = (k + 1) % knots;
                let p0 = raw_world[k * 3 + 1];
                let p1 = raw_world[k * 3 + 2];
                let p2 = raw_world[next_k * 3];
                let p3 = raw_world[next_k * 3 + 1];
                for s in 0..steps {
                    let t = s as f32 / steps as f32;
                    poly.push(eval_cubic_bezier(p0, p1, p2, p3, t));
                }
            }
            let end_anchor = if closed {
                raw_world[1]
            } else {
                raw_world[(knots - 1) * 3 + 1]
            };
            poly.push(end_anchor);
            poly
        } else {
            if closed {
                raw_world.push(raw_world[0]);
            }
            raw_world
        };

    let cum_len = &mut scratch.distances;
    cum_len.resize(world_pts.len(), 0.0);
    for i in 1..world_pts.len() {
        let seg = Vec2::new(
            world_pts[i].x - world_pts[i - 1].x,
            world_pts[i].y - world_pts[i - 1].y,
        )
        .length();
        cum_len[i] = cum_len[i - 1] + seg;
    }
    let total_len = *cum_len.last().unwrap_or(&0.0);
    if total_len < 1e-4 {
        return;
    }

    let mut cur_d = if pc.position_percent {
        eff_position * total_len
    } else {
        eff_position * slot_scale
    };

    let mut previous_bone: Option<usize> = None;
    for &bone_idx in &pc.bones {
        if bone_idx >= data.bones.len() {
            continue;
        }
        if let Some(prev_b) = previous_bone {
            cur_d += match pc.spacing_mode {
                PathSpacingMode::Percent => eff_spacing * total_len,
                PathSpacingMode::Fixed => eff_spacing * slot_scale,
                PathSpacingMode::Length => {
                    let prev_w = instance.world_transforms[prev_b];
                    let prev_s = (prev_w.a * prev_w.a + prev_w.c * prev_w.c).sqrt().max(1e-4);
                    data.bones[prev_b].length * prev_s + eff_spacing * slot_scale
                }
            };
        }
        previous_bone = Some(bone_idx);
        let d = if closed {
            cur_d.rem_euclid(total_len)
        } else {
            cur_d.clamp(0.0, total_len)
        };
        let (pos, tangent_deg) = sample_polyline(world_pts, cum_len, d);
        let cur_w = instance.world_transforms[bone_idx];
        let nx = cur_w.tx + (pos.x - cur_w.tx) * mix_p;
        let ny = cur_w.ty + (pos.y - cur_w.ty) * mix_p;
        let cur_rot = cur_w.world_rotation_deg();
        let nrot = cur_rot + shortest_angle_diff(cur_rot, tangent_deg + pc.offset_rotation) * mix_r;

        // 写回局部姿态并刷新子树世界矩阵，严格保留父骨骼缩放与子骨联动
        if let Some(par) = data.bones[bone_idx].parent {
            let par_w = instance.world_transforms[par];
            if let Some(inv) = par_w.inverse() {
                let loc = inv.transform_point(Vec2::new(nx, ny));
                instance.local_poses[bone_idx].x = loc.x;
                instance.local_poses[bone_idx].y = loc.y;
                instance.local_poses[bone_idx].rotation = nrot - par_w.world_rotation_deg();
                update_bone_subtree_world(data, instance, bone_idx);
            }
        } else {
            instance.local_poses[bone_idx].x = nx;
            instance.local_poses[bone_idx].y = ny;
            instance.local_poses[bone_idx].rotation = nrot;
            update_bone_subtree_world(data, instance, bone_idx);
        }
    }
}

//采样一段三次贝塞尔曲线。
#[inline]
fn eval_cubic_bezier(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    Vec2::new(
        eval_cubic_scalar(p0.x, p1.x, p2.x, p3.x, t),
        eval_cubic_scalar(p0.y, p1.y, p2.y, p3.y, t),
    )
}

//按弧长找到路径片段并返回插值位置和切线方向。
fn sample_polyline(pts: &[Vec2], cum: &[f32], dist: f32) -> (Vec2, f32) {
    let idx = cum.partition_point(|&c| c <= dist).clamp(1, pts.len() - 1);
    let a = pts[idx - 1];
    let b = pts[idx];
    let span = (cum[idx] - cum[idx - 1]).max(1e-5);
    let t = ((dist - cum[idx - 1]) / span).clamp(0.0, 1.0);
    let pos = a.lerp(b, t);
    let deg = (b.y - a.y).atan2(b.x - a.x).to_degrees();
    (pos, deg)
}
