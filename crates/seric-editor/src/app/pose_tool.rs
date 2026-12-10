// 临时姿势链求解（Pose 工具免建 IK 直接拖骨链）、坐标系投影与多骨共同枢轴变换

use super::{AxisConstraint, PivotMode, SericApp, TransformSpace};
use seric_core::{Affine2D, BonePose, Vec2, shortest_angle_diff};

// 使用阻尼 2D CCD 临时求解从选中骨骼向上最多 chain_len 节的链条旋转，直接落回当前姿态
pub fn solve_pose_chain_drag(
    app: &SericApp,
    effector_bone: usize,
    target_world: Vec2,
    chain_len: usize,
) -> Vec<(usize, BonePose)> {
    let bones = &app.document.skeleton.bones;
    if effector_bone >= bones.len() {
        return Vec::new();
    }
    let max_n = chain_len.clamp(1, 8);
    // 沿父链回溯收集待参与摆姿势的骨骼（从末端向根收集再反转）
    let mut chain = Vec::with_capacity(max_n);
    let mut cur = Some(effector_bone);
    while let Some(b) = cur {
        chain.push(b);
        if chain.len() >= max_n {
            break;
        }
        let next = bones[b].parent;
        // 避免无意中拖转整个根骨（除非单选根骨本身）
        if next == Some(0) && bones.len() > 1 {
            break;
        }
        cur = next;
    }
    chain.reverse();

    let mut poses: Vec<BonePose> = (0..bones.len()).map(|i| app.editable_pose(i)).collect();
    let tip_local = Vec2::new(bones[effector_bone].length.max(14.0), 0.0);

    // 运行 8 轮 2D CCD，按关节顺序从末端向根平滑逼近光标
    for _ in 0..8 {
        for &bi in chain.iter().rev() {
            let worlds = compute_worlds_for_poses(bones, &poses);
            let bw = worlds[bi];
            let eff_tip = worlds[effector_bone].transform_point(tip_local);
            let joint = Vec2::new(bw.tx, bw.ty);
            let to_tip = Vec2::new(eff_tip.x - joint.x, eff_tip.y - joint.y);
            let to_tgt = Vec2::new(target_world.x - joint.x, target_world.y - joint.y);
            if to_tip.x * to_tip.x + to_tip.y * to_tip.y < 1.0
                || to_tgt.x * to_tgt.x + to_tgt.y * to_tgt.y < 1.0
            {
                continue;
            }
            let cur_a = to_tip.y.atan2(to_tip.x).to_degrees();
            let tgt_a = to_tgt.y.atan2(to_tgt.x).to_degrees();
            let mut diff = shortest_angle_diff(cur_a, tgt_a);
            diff = diff.clamp(-32.0, 32.0);
            poses[bi].rotation += diff;
        }
    }

    chain.into_iter().map(|bi| (bi, poses[bi])).collect()
}

// 按指定坐标系将屏幕拖拽偏移投影为世界空间位移（支持 World / Parent / Local 锁轴）
pub fn drag_world_delta_in_space(
    screen_delta: eframe::egui::Vec2,
    zoom: f32,
    axis: Option<AxisConstraint>,
    space: TransformSpace,
    bone_world: Affine2D,
    parent_world: Option<Affine2D>,
) -> Vec2 {
    let raw = Vec2::new(screen_delta.x / zoom, -screen_delta.y / zoom);
    let Some(ax) = axis.filter(|a| *a != AxisConstraint::None) else {
        return raw;
    };
    let basis = match space {
        TransformSpace::World => Affine2D::default(),
        TransformSpace::Parent => parent_world.unwrap_or_default(),
        TransformSpace::Local => bone_world,
    };
    let axis_vec = match ax {
        AxisConstraint::X => Vec2::new(basis.a, basis.c),
        AxisConstraint::Y => Vec2::new(basis.b, basis.d),
        AxisConstraint::None => return raw,
    };
    let len = axis_vec.x.hypot(axis_vec.y);
    if len < 1e-5 {
        return raw;
    }
    let ux = axis_vec.x / len;
    let uy = axis_vec.y / len;
    let proj = raw.x * ux + raw.y * uy;
    Vec2::new(ux * proj, uy * proj)
}

// 计算选中骨骼群的共同旋转/缩放质心（世界坐标）
pub fn common_pivot_world(app: &SericApp, bones: &[usize]) -> Option<Vec2> {
    if bones.is_empty() {
        return None;
    }
    let mut sum = Vec2::ZERO;
    let mut count = 0usize;
    for &b in bones {
        if let Some(w) = app.document.instance.world_transforms.get(b) {
            sum.x += w.tx;
            sum.y += w.ty;
            count += 1;
        }
    }
    (count > 0).then(|| Vec2::new(sum.x / count as f32, sum.y / count as f32))
}

// 按枢轴模式（各自枢轴 / 共同质心）计算多骨旋转后的新局部姿态集合
pub fn build_rotated_bone_edits(
    app: &SericApp,
    targets: &[usize],
    delta_deg: f32,
    pivot_mode: PivotMode,
) -> (Vec<(usize, BonePose)>, bool) {
    let use_common = pivot_mode == PivotMode::Common && targets.len() > 1;
    let pivot = if use_common {
        common_pivot_world(app, targets).unwrap_or_default()
    } else {
        Vec2::ZERO
    };
    let rad = delta_deg.to_radians();
    let (s, c) = rad.sin_cos();

    let mut edits = Vec::with_capacity(targets.len());
    for &idx in targets {
        let mut pose = app.editable_pose(idx);
        pose.rotation += delta_deg;
        if use_common && let Some(&bw) = app.document.instance.world_transforms.get(idx) {
            let rx = bw.tx - pivot.x;
            let ry = bw.ty - pivot.y;
            let new_wx = pivot.x + rx * c - ry * s;
            let new_wy = pivot.y + rx * s + ry * c;
            let world_delta = Vec2::new(new_wx - bw.tx, new_wy - bw.ty);
            let local_delta = app.document.skeleton.bones[idx]
                .parent
                .and_then(|p| app.document.instance.world_transforms[p].inverse())
                .map_or(world_delta, |inv| inv.transform_vector(world_delta));
            pose.x += local_delta.x;
            pose.y += local_delta.y;
        }
        edits.push((idx, pose));
    }
    (edits, use_common)
}

fn compute_worlds_for_poses(bones: &[seric_core::BoneData], poses: &[BonePose]) -> Vec<Affine2D> {
    let mut worlds = vec![Affine2D::default(); bones.len()];
    for i in 0..bones.len() {
        let p = poses[i];
        let local = Affine2D::from_trs_shear(p.x, p.y, p.rotation, p.scale_x, p.scale_y, p.shear_x, p.shear_y);
        worlds[i] = match bones[i].parent {
            Some(pi) if pi < i => worlds[pi].mul(local),
            Some(pi) if pi < bones.len() => worlds[pi].mul(local),
            _ => local,
        };
    }
    worlds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::settings::EditorConfig;
    use crate::{plugins::PluginHost, tutorial::TutorialSystem};

    // 临时姿势链 CCD 求解应能平滑弯曲多节骨骼逼近目标点
    #[test]
    fn pose_chain_ccd_bends_arm_toward_target() {
        let app = SericApp::from_catalogs(
            EditorConfig::default(),
            PluginHost::default(),
            TutorialSystem::default(),
        );
        let target_bone = app.document.skeleton.bones.len().saturating_sub(1);
        let cur_w = app.document.instance.world_transforms[target_bone];
        let target_pt = Vec2::new(cur_w.tx + 45.0, cur_w.ty + 30.0);
        let edits = solve_pose_chain_drag(&app, target_bone, target_pt, 3);
        assert!(!edits.is_empty());
        assert!(edits.iter().any(|&(i, p)| (p.rotation - app.editable_pose(i).rotation).abs() > 0.1));
    }
}
