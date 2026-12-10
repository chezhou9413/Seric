// 曲线轨道读写、De Casteljau 贝塞尔细分加点、切线手柄联动与直接拖拽曲线形变算法

use super::state::{CurveChannel, CurveTarget, TangentMode};
use seric_core::curve::{sample_curve, sample_f32, sample_vec2};
use seric_core::{BoneTrack, Constraint, Curve, KeyframeF32, KeyframeVec2, PathTrack, SkeletonData};

// 统一抽象后的单通道关键帧视图
#[derive(Debug, Clone, Copy)]
pub struct ChannelKey {
    pub time: f32,
    pub value: f32,
    pub curve: Curve,
}

// 读取指定目标（骨骼或路径约束）与通道的全部关键帧
pub fn read_channel_keys(
    skeleton: &SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
) -> Vec<ChannelKey> {
    let Some(anim) = skeleton.animations.get(anim_idx) else {
        return Vec::new();
    };
    match target {
        CurveTarget::Bone(bone_idx) => {
            let Some(tr) = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx) else {
                return Vec::new();
            };
            read_keys_from_track(tr, ch)
        }
        CurveTarget::PathConstraint(ci) => {
            let Some(tr) = anim.path_tracks.iter().find(|t| t.constraint_index == ci) else {
                return Vec::new();
            };
            read_keys_from_path_track(tr, ch)
        }
    }
}

pub fn read_keys_from_track(tr: &BoneTrack, ch: CurveChannel) -> Vec<ChannelKey> {
    match ch {
        CurveChannel::PosX => {
            if tr.has_separate_translate() {
                tr.translate_x.iter().map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve }).collect()
            } else {
                tr.translate.iter().map(|k| ChannelKey { time: k.time, value: k.x, curve: k.curve }).collect()
            }
        }
        CurveChannel::PosY => {
            if tr.has_separate_translate() {
                tr.translate_y.iter().map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve }).collect()
            } else {
                tr.translate.iter().map(|k| ChannelKey { time: k.time, value: k.y, curve: k.curve }).collect()
            }
        }
        CurveChannel::Rotate => tr
            .rotate
            .iter()
            .map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve })
            .collect(),
        CurveChannel::ScaleX => {
            if tr.has_separate_scale() {
                tr.scale_x.iter().map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve }).collect()
            } else {
                tr.scale.iter().map(|k| ChannelKey { time: k.time, value: k.x, curve: k.curve }).collect()
            }
        }
        CurveChannel::ScaleY => {
            if tr.has_separate_scale() {
                tr.scale_y.iter().map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve }).collect()
            } else {
                tr.scale.iter().map(|k| ChannelKey { time: k.time, value: k.y, curve: k.curve }).collect()
            }
        }
        CurveChannel::ShearX => {
            if tr.has_separate_shear() {
                tr.shear_x.iter().map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve }).collect()
            } else {
                tr.shear.iter().map(|k| ChannelKey { time: k.time, value: k.x, curve: k.curve }).collect()
            }
        }
        CurveChannel::ShearY => {
            if tr.has_separate_shear() {
                tr.shear_y.iter().map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve }).collect()
            } else {
                tr.shear.iter().map(|k| ChannelKey { time: k.time, value: k.y, curve: k.curve }).collect()
            }
        }
        _ => Vec::new(),
    }
}

fn read_keys_from_path_track(tr: &PathTrack, ch: CurveChannel) -> Vec<ChannelKey> {
    match ch {
        CurveChannel::PathPosition => tr
            .position
            .iter()
            .map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve })
            .collect(),
        CurveChannel::PathSpacing => tr
            .spacing
            .iter()
            .map(|k| ChannelKey { time: k.time, value: k.value, curve: k.curve })
            .collect(),
        CurveChannel::PathMixRotate => tr
            .mix
            .iter()
            .map(|k| ChannelKey { time: k.time, value: k.x, curve: k.curve })
            .collect(),
        CurveChannel::PathMixPosition => tr
            .mix
            .iter()
            .map(|k| ChannelKey { time: k.time, value: k.y, curve: k.curve })
            .collect(),
        _ => Vec::new(),
    }
}

// 在给定时间采样单通道数值（用于曲线绘制与加点采样）
pub fn sample_channel_value(
    skeleton: &SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    time: f32,
) -> Option<f32> {
    let anim = skeleton.animations.get(anim_idx)?;
    match target {
        CurveTarget::Bone(bone_idx) => {
            let tr = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx)?;
            match ch {
                CurveChannel::PosX => {
                    if tr.has_separate_translate() { sample_f32(&tr.translate_x, time) } else { sample_vec2(&tr.translate, time).map(|v| v.x) }
                }
                CurveChannel::PosY => {
                    if tr.has_separate_translate() { sample_f32(&tr.translate_y, time) } else { sample_vec2(&tr.translate, time).map(|v| v.y) }
                }
                CurveChannel::Rotate => sample_f32(&tr.rotate, time),
                CurveChannel::ScaleX => {
                    if tr.has_separate_scale() { sample_f32(&tr.scale_x, time) } else { sample_vec2(&tr.scale, time).map(|v| v.x) }
                }
                CurveChannel::ScaleY => {
                    if tr.has_separate_scale() { sample_f32(&tr.scale_y, time) } else { sample_vec2(&tr.scale, time).map(|v| v.y) }
                }
                CurveChannel::ShearX => {
                    if tr.has_separate_shear() { sample_f32(&tr.shear_x, time) } else { sample_vec2(&tr.shear, time).map(|v| v.x) }
                }
                CurveChannel::ShearY => {
                    if tr.has_separate_shear() { sample_f32(&tr.shear_y, time) } else { sample_vec2(&tr.shear, time).map(|v| v.y) }
                }
                _ => None,
            }
        }
        CurveTarget::PathConstraint(ci) => {
            let tr = anim.path_tracks.iter().find(|t| t.constraint_index == ci)?;
            match ch {
                CurveChannel::PathPosition => sample_f32(&tr.position, time),
                CurveChannel::PathSpacing => sample_f32(&tr.spacing, time),
                CurveChannel::PathMixRotate => sample_vec2(&tr.mix, time).map(|v| v.x),
                CurveChannel::PathMixPosition => sample_vec2(&tr.mix, time).map(|v| v.y),
                _ => None,
            }
        }
    }
}

fn ensure_bone_track<'a>(
    skeleton: &'a mut SkeletonData,
    anim_idx: usize,
    bone_idx: usize,
) -> Option<&'a mut BoneTrack> {
    let anim = skeleton.animations.get_mut(anim_idx)?;
    if let Some(pos) = anim.bone_tracks.iter().position(|t| t.bone_index == bone_idx) {
        return Some(&mut anim.bone_tracks[pos]);
    }
    anim.bone_tracks.push(BoneTrack {
        bone_index: bone_idx,
        ..Default::default()
    });
    anim.bone_tracks.last_mut()
}

fn ensure_path_track<'a>(
    skeleton: &'a mut SkeletonData,
    anim_idx: usize,
    constraint_idx: usize,
) -> Option<&'a mut PathTrack> {
    let anim = skeleton.animations.get_mut(anim_idx)?;
    if let Some(pos) = anim.path_tracks.iter().position(|t| t.constraint_index == constraint_idx) {
        return Some(&mut anim.path_tracks[pos]);
    }
    anim.path_tracks.push(PathTrack {
        constraint_index: constraint_idx,
        ..Default::default()
    });
    anim.path_tracks.last_mut()
}

// 写入单个控制点的时间与数值，并保持按时间有序，返回排序后的最新索引
pub fn update_key_time_value(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    key_idx: usize,
    new_time: f32,
    new_val: f32,
) -> usize {
    let new_time = new_time.max(0.0);
    match target {
        CurveTarget::Bone(bone_idx) => {
            let Some(tr) = ensure_bone_track(skeleton, anim_idx, bone_idx) else {
                return key_idx;
            };
            match ch {
                CurveChannel::Rotate => {
                    if key_idx >= tr.rotate.len() { return key_idx; }
                    tr.rotate[key_idx].time = new_time;
                    tr.rotate[key_idx].value = new_val;
                    reorder_by_time(&mut tr.rotate, key_idx, |k| k.time)
                }
                CurveChannel::PosX | CurveChannel::PosY => {
                    if tr.has_separate_translate() {
                        let vec = if ch == CurveChannel::PosX { &mut tr.translate_x } else { &mut tr.translate_y };
                        if key_idx >= vec.len() { return key_idx; }
                        vec[key_idx].time = new_time;
                        vec[key_idx].value = new_val;
                        reorder_by_time(vec, key_idx, |k| k.time)
                    } else {
                        if key_idx >= tr.translate.len() { return key_idx; }
                        tr.translate[key_idx].time = new_time;
                        if ch == CurveChannel::PosX { tr.translate[key_idx].x = new_val; } else { tr.translate[key_idx].y = new_val; }
                        reorder_by_time(&mut tr.translate, key_idx, |k| k.time)
                    }
                }
                CurveChannel::ScaleX | CurveChannel::ScaleY => {
                    if tr.has_separate_scale() {
                        let vec = if ch == CurveChannel::ScaleX { &mut tr.scale_x } else { &mut tr.scale_y };
                        if key_idx >= vec.len() { return key_idx; }
                        vec[key_idx].time = new_time;
                        vec[key_idx].value = new_val;
                        reorder_by_time(vec, key_idx, |k| k.time)
                    } else {
                        if key_idx >= tr.scale.len() { return key_idx; }
                        tr.scale[key_idx].time = new_time;
                        if ch == CurveChannel::ScaleX { tr.scale[key_idx].x = new_val; } else { tr.scale[key_idx].y = new_val; }
                        reorder_by_time(&mut tr.scale, key_idx, |k| k.time)
                    }
                }
                CurveChannel::ShearX | CurveChannel::ShearY => {
                    if tr.has_separate_shear() {
                        let vec = if ch == CurveChannel::ShearX { &mut tr.shear_x } else { &mut tr.shear_y };
                        if key_idx >= vec.len() { return key_idx; }
                        vec[key_idx].time = new_time;
                        vec[key_idx].value = new_val;
                        reorder_by_time(vec, key_idx, |k| k.time)
                    } else {
                        if key_idx >= tr.shear.len() { return key_idx; }
                        tr.shear[key_idx].time = new_time;
                        if ch == CurveChannel::ShearX { tr.shear[key_idx].x = new_val; } else { tr.shear[key_idx].y = new_val; }
                        reorder_by_time(&mut tr.shear, key_idx, |k| k.time)
                    }
                }
                _ => key_idx,
            }
        }
        CurveTarget::PathConstraint(ci) => {
            let Some(tr) = ensure_path_track(skeleton, anim_idx, ci) else {
                return key_idx;
            };
            match ch {
                CurveChannel::PathPosition => {
                    if key_idx >= tr.position.len() { return key_idx; }
                    tr.position[key_idx].time = new_time;
                    tr.position[key_idx].value = new_val;
                    reorder_by_time(&mut tr.position, key_idx, |k| k.time)
                }
                CurveChannel::PathSpacing => {
                    if key_idx >= tr.spacing.len() { return key_idx; }
                    tr.spacing[key_idx].time = new_time;
                    tr.spacing[key_idx].value = new_val;
                    reorder_by_time(&mut tr.spacing, key_idx, |k| k.time)
                }
                CurveChannel::PathMixRotate | CurveChannel::PathMixPosition => {
                    if key_idx >= tr.mix.len() { return key_idx; }
                    tr.mix[key_idx].time = new_time;
                    let clamped = new_val.clamp(0.0, 1.0);
                    if ch == CurveChannel::PathMixRotate { tr.mix[key_idx].x = clamped; } else { tr.mix[key_idx].y = clamped; }
                    reorder_by_time(&mut tr.mix, key_idx, |k| k.time)
                }
                _ => key_idx,
            }
        }
    }
}

fn reorder_by_time<T>(slice: &mut [T], mut idx: usize, get_t: impl Fn(&T) -> f32) -> usize {
    while idx > 0 && get_t(&slice[idx]) < get_t(&slice[idx - 1]) {
        slice.swap(idx, idx - 1);
        idx -= 1;
    }
    while idx + 1 < slice.len() && get_t(&slice[idx]) > get_t(&slice[idx + 1]) {
        slice.swap(idx, idx + 1);
        idx += 1;
    }
    idx
}

// 写入指定控制点发出的曲线段类型
pub fn set_key_curve(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    key_idx: usize,
    curve: Curve,
) {
    let Some(anim) = skeleton.animations.get_mut(anim_idx) else {
        return;
    };
    match target {
        CurveTarget::Bone(bone_idx) => {
            let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) else {
                return;
            };
            match ch {
                CurveChannel::Rotate => { if let Some(k) = tr.rotate.get_mut(key_idx) { k.curve = curve; } }
                CurveChannel::PosX | CurveChannel::PosY => {
                    if tr.has_separate_translate() {
                        let vec = if ch == CurveChannel::PosX { &mut tr.translate_x } else { &mut tr.translate_y };
                        if let Some(k) = vec.get_mut(key_idx) { k.curve = curve; }
                    } else if let Some(k) = tr.translate.get_mut(key_idx) { k.curve = curve; }
                }
                CurveChannel::ScaleX | CurveChannel::ScaleY => {
                    if tr.has_separate_scale() {
                        let vec = if ch == CurveChannel::ScaleX { &mut tr.scale_x } else { &mut tr.scale_y };
                        if let Some(k) = vec.get_mut(key_idx) { k.curve = curve; }
                    } else if let Some(k) = tr.scale.get_mut(key_idx) { k.curve = curve; }
                }
                CurveChannel::ShearX | CurveChannel::ShearY => {
                    if tr.has_separate_shear() {
                        let vec = if ch == CurveChannel::ShearX { &mut tr.shear_x } else { &mut tr.shear_y };
                        if let Some(k) = vec.get_mut(key_idx) { k.curve = curve; }
                    } else if let Some(k) = tr.shear.get_mut(key_idx) { k.curve = curve; }
                }
                _ => {}
            }
        }
        CurveTarget::PathConstraint(ci) => {
            let Some(tr) = anim.path_tracks.iter_mut().find(|t| t.constraint_index == ci) else {
                return;
            };
            match ch {
                CurveChannel::PathPosition => { if let Some(k) = tr.position.get_mut(key_idx) { k.curve = curve; } }
                CurveChannel::PathSpacing => { if let Some(k) = tr.spacing.get_mut(key_idx) { k.curve = curve; } }
                CurveChannel::PathMixRotate | CurveChannel::PathMixPosition => { if let Some(k) = tr.mix.get_mut(key_idx) { k.curve = curve; } }
                _ => {}
            }
        }
    }
}

// 在指定通道插入新控制点；若位于贝塞尔曲线段上则执行精确 De Casteljau 细分保持曲线不变形
#[allow(clippy::too_many_arguments)]
pub fn insert_key_on_channel(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    time: f32,
    value: f32,
    default_curve: Curve,
    split_bezier: bool,
) -> Option<usize> {
    let time = time.max(0.0);
    let existing = read_channel_keys(skeleton, anim_idx, target, ch);

    if let Some(near_i) = existing.iter().position(|k| (k.time - time).abs() < 0.005) {
        let idx = update_key_time_value(skeleton, anim_idx, target, ch, near_i, existing[near_i].time, value);
        return Some(idx);
    }

    let mut split_curves: Option<(usize, Curve, Curve)> = None;
    let mut new_curve = default_curve;
    if split_bezier && existing.len() >= 2 {
        let pos = existing.partition_point(|k| k.time < time);
        if pos > 0 && pos < existing.len() {
            let a = existing[pos - 1];
            let b = existing[pos];
            let dt = b.time - a.time;
            if dt > 1e-5 {
                let target_x = ((time - a.time) / dt).clamp(0.01, 0.99);
                match a.curve {
                    Curve::Bezier { cx1, cy1, cx2, cy2 } => {
                        let (left_c, right_c) = split_bezier_at_x(cx1, cy1, cx2, cy2, target_x);
                        split_curves = Some((pos - 1, left_c, right_c));
                        new_curve = right_c;
                    }
                    other => { new_curve = other; }
                }
            }
        }
    }

    match target {
        CurveTarget::Bone(bone_idx) => {
            let setup = skeleton.bones.get(bone_idx)?.setup;
            let tr = ensure_bone_track(skeleton, anim_idx, bone_idx)?;
            let inserted_idx = match ch {
                CurveChannel::Rotate => {
                    let pos = tr.rotate.partition_point(|k| k.time < time);
                    tr.rotate.insert(pos, KeyframeF32 { time, value, curve: new_curve });
                    apply_split_f32(&mut tr.rotate, pos, split_curves);
                    pos
                }
                CurveChannel::PosX | CurveChannel::PosY => {
                    if tr.has_separate_translate() {
                        let vec = if ch == CurveChannel::PosX { &mut tr.translate_x } else { &mut tr.translate_y };
                        let pos = vec.partition_point(|k| k.time < time);
                        vec.insert(pos, KeyframeF32 { time, value, curve: new_curve });
                        apply_split_f32(vec, pos, split_curves);
                        pos
                    } else {
                        let sampled = sample_vec2(&tr.translate, time);
                        let x = if ch == CurveChannel::PosX { value } else { sampled.map(|v| v.x).unwrap_or(setup.x) };
                        let y = if ch == CurveChannel::PosY { value } else { sampled.map(|v| v.y).unwrap_or(setup.y) };
                        let pos = tr.translate.partition_point(|k| k.time < time);
                        tr.translate.insert(pos, KeyframeVec2 { time, x, y, curve: new_curve });
                        apply_split_vec2(&mut tr.translate, pos, split_curves);
                        pos
                    }
                }
                CurveChannel::ScaleX | CurveChannel::ScaleY => {
                    if tr.has_separate_scale() {
                        let vec = if ch == CurveChannel::ScaleX { &mut tr.scale_x } else { &mut tr.scale_y };
                        let pos = vec.partition_point(|k| k.time < time);
                        vec.insert(pos, KeyframeF32 { time, value, curve: new_curve });
                        apply_split_f32(vec, pos, split_curves);
                        pos
                    } else {
                        let sampled = sample_vec2(&tr.scale, time);
                        let x = if ch == CurveChannel::ScaleX { value } else { sampled.map(|v| v.x).unwrap_or(setup.scale_x) };
                        let y = if ch == CurveChannel::ScaleY { value } else { sampled.map(|v| v.y).unwrap_or(setup.scale_y) };
                        let pos = tr.scale.partition_point(|k| k.time < time);
                        tr.scale.insert(pos, KeyframeVec2 { time, x, y, curve: new_curve });
                        apply_split_vec2(&mut tr.scale, pos, split_curves);
                        pos
                    }
                }
                CurveChannel::ShearX | CurveChannel::ShearY => {
                    if tr.has_separate_shear() {
                        let vec = if ch == CurveChannel::ShearX { &mut tr.shear_x } else { &mut tr.shear_y };
                        let pos = vec.partition_point(|k| k.time < time);
                        vec.insert(pos, KeyframeF32 { time, value, curve: new_curve });
                        apply_split_f32(vec, pos, split_curves);
                        pos
                    } else {
                        let sampled = sample_vec2(&tr.shear, time);
                        let x = if ch == CurveChannel::ShearX { value } else { sampled.map(|v| v.x).unwrap_or(setup.shear_x) };
                        let y = if ch == CurveChannel::ShearY { value } else { sampled.map(|v| v.y).unwrap_or(setup.shear_y) };
                        let pos = tr.shear.partition_point(|k| k.time < time);
                        tr.shear.insert(pos, KeyframeVec2 { time, x, y, curve: new_curve });
                        apply_split_vec2(&mut tr.shear, pos, split_curves);
                        pos
                    }
                }
                _ => return None,
            };
            Some(inserted_idx)
        }
        CurveTarget::PathConstraint(ci) => {
            let (def_mr, def_mp) = match skeleton.constraints.get(ci) {
                Some(Constraint::Path(pc)) => (pc.mix_rotate, pc.mix_position),
                _ => return None,
            };
            let tr = ensure_path_track(skeleton, anim_idx, ci)?;
            let inserted_idx = match ch {
                CurveChannel::PathPosition => {
                    let pos = tr.position.partition_point(|k| k.time < time);
                    tr.position.insert(pos, KeyframeF32 { time, value, curve: new_curve });
                    apply_split_f32(&mut tr.position, pos, split_curves);
                    pos
                }
                CurveChannel::PathSpacing => {
                    let pos = tr.spacing.partition_point(|k| k.time < time);
                    tr.spacing.insert(pos, KeyframeF32 { time, value, curve: new_curve });
                    apply_split_f32(&mut tr.spacing, pos, split_curves);
                    pos
                }
                CurveChannel::PathMixRotate | CurveChannel::PathMixPosition => {
                    let sampled = sample_vec2(&tr.mix, time);
                    let clamped = value.clamp(0.0, 1.0);
                    let x = if ch == CurveChannel::PathMixRotate { clamped } else { sampled.map(|v| v.x).unwrap_or(def_mr) };
                    let y = if ch == CurveChannel::PathMixPosition { clamped } else { sampled.map(|v| v.y).unwrap_or(def_mp) };
                    let pos = tr.mix.partition_point(|k| k.time < time);
                    tr.mix.insert(pos, KeyframeVec2 { time, x, y, curve: new_curve });
                    apply_split_vec2(&mut tr.mix, pos, split_curves);
                    pos
                }
                _ => return None,
            };
            Some(inserted_idx)
        }
    }
}

fn apply_split_f32(keys: &mut [KeyframeF32], pos: usize, split_curves: Option<(usize, Curve, Curve)>) {
    if let Some((prev_i, left_c, right_c)) = split_curves {
        if let Some(prev) = keys.get_mut(prev_i) { prev.curve = left_c; }
        if let Some(cur) = keys.get_mut(pos) { cur.curve = right_c; }
    }
}

fn apply_split_vec2(keys: &mut [KeyframeVec2], pos: usize, split_curves: Option<(usize, Curve, Curve)>) {
    if let Some((prev_i, left_c, right_c)) = split_curves {
        if let Some(prev) = keys.get_mut(prev_i) { prev.curve = left_c; }
        if let Some(cur) = keys.get_mut(pos) { cur.curve = right_c; }
    }
}

// 删除指定通道中的一批控制点索引（按降序安全移除）
pub fn delete_channel_keys(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    mut indices: Vec<usize>,
) -> usize {
    let Some(anim) = skeleton.animations.get_mut(anim_idx) else {
        return 0;
    };
    indices.sort_unstable();
    indices.dedup();
    indices.reverse();
    let mut removed = 0usize;
    match target {
        CurveTarget::Bone(bone_idx) => {
            let Some(tr) = anim.bone_tracks.iter_mut().find(|t| t.bone_index == bone_idx) else {
                return 0;
            };
            for idx in indices {
                match ch {
                    CurveChannel::Rotate if idx < tr.rotate.len() => { tr.rotate.remove(idx); removed += 1; }
                    CurveChannel::PosX | CurveChannel::PosY => {
                        if tr.has_separate_translate() {
                            let vec = if ch == CurveChannel::PosX { &mut tr.translate_x } else { &mut tr.translate_y };
                            if idx < vec.len() { vec.remove(idx); removed += 1; }
                        } else if idx < tr.translate.len() { tr.translate.remove(idx); removed += 1; }
                    }
                    CurveChannel::ScaleX | CurveChannel::ScaleY => {
                        if tr.has_separate_scale() {
                            let vec = if ch == CurveChannel::ScaleX { &mut tr.scale_x } else { &mut tr.scale_y };
                            if idx < vec.len() { vec.remove(idx); removed += 1; }
                        } else if idx < tr.scale.len() { tr.scale.remove(idx); removed += 1; }
                    }
                    CurveChannel::ShearX | CurveChannel::ShearY => {
                        if tr.has_separate_shear() {
                            let vec = if ch == CurveChannel::ShearX { &mut tr.shear_x } else { &mut tr.shear_y };
                            if idx < vec.len() { vec.remove(idx); removed += 1; }
                        } else if idx < tr.shear.len() { tr.shear.remove(idx); removed += 1; }
                    }
                    _ => {}
                }
            }
        }
        CurveTarget::PathConstraint(ci) => {
            let Some(tr) = anim.path_tracks.iter_mut().find(|t| t.constraint_index == ci) else {
                return 0;
            };
            for idx in indices {
                match ch {
                    CurveChannel::PathPosition if idx < tr.position.len() => { tr.position.remove(idx); removed += 1; }
                    CurveChannel::PathSpacing if idx < tr.spacing.len() => { tr.spacing.remove(idx); removed += 1; }
                    CurveChannel::PathMixRotate | CurveChannel::PathMixPosition if idx < tr.mix.len() => { tr.mix.remove(idx); removed += 1; }
                    _ => {}
                }
            }
        }
    }
    removed
}

// 计算相邻关键帧之间在 (time, value) 世界坐标系下的出/入手柄坐标
pub fn segment_handles_world(a: ChannelKey, b: ChannelKey) -> Option<((f32, f32), (f32, f32))> {
    let dt = b.time - a.time;
    if dt <= 1e-5 {
        return None;
    }
    let dv = b.value - a.value;
    match a.curve {
        Curve::Step => None,
        Curve::Linear => Some((
            (a.time + dt * (1.0 / 3.0), a.value + dv * (1.0 / 3.0)),
            (a.time + dt * (2.0 / 3.0), a.value + dv * (2.0 / 3.0)),
        )),
        Curve::Bezier { cx1, cy1, cx2, cy2 } => Some((
            (a.time + cx1 * dt, a.value + cy1 * dv),
            (a.time + cx2 * dt, a.value + cy2 * dv),
        )),
    }
}

// 拖拽指定控制点的左（入）或右（出）手柄，并在平滑对齐模式下同步镜像对侧切线斜率
#[allow(clippy::too_many_arguments)]
pub fn apply_handle_drag(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    key_idx: usize,
    is_out: bool,
    target_t: f32,
    target_v: f32,
    mode: TangentMode,
    break_alignment: bool,
) {
    let keys = read_channel_keys(skeleton, anim_idx, target, ch);
    if key_idx >= keys.len() {
        return;
    }

    let aligned = !break_alignment && matches!(mode, TangentMode::Aligned | TangentMode::Auto);

    if is_out {
        if key_idx + 1 >= keys.len() {
            return;
        }
        let a = keys[key_idx];
        let b = keys[key_idx + 1];
        let dt = (b.time - a.time).max(1e-5);
        let dv = b.value - a.value;
        let (_cx1_old, cy1_old, cx2, cy2) = curve_to_bezier(a.curve);
        let cx1 = ((target_t - a.time) / dt).clamp(0.02, 0.98);
        let cy1 = if dv.abs() > 1e-3 {
            ((target_v - a.value) / dv).clamp(-6.0, 7.0)
        } else {
            cy1_old
        };
        set_key_curve(skeleton, anim_idx, target, ch, key_idx, Curve::Bezier { cx1, cy1, cx2, cy2 });
        let h_dt = (cx1 * dt).max(1e-4);
        let slope = (cy1 * dv) / h_dt;

        if aligned && key_idx > 0 {
            let prev = keys[key_idx - 1];
            let p_dt = (a.time - prev.time).max(1e-5);
            let p_dv = a.value - prev.value;
            if p_dv.abs() > 1e-3 {
                let (pcx1, pcy1, pcx2, _) = curve_to_bezier(prev.curve);
                let arm_t = ((1.0 - pcx2) * p_dt).max(1e-4);
                let in_v = a.value - slope * arm_t;
                let pcy2 = ((in_v - prev.value) / p_dv).clamp(-6.0, 7.0);
                set_key_curve(skeleton, anim_idx, target, ch, key_idx - 1, Curve::Bezier { cx1: pcx1, cy1: pcy1, cx2: pcx2, cy2: pcy2 });
            }
        }
    } else {
        if key_idx == 0 {
            return;
        }
        let a = keys[key_idx - 1];
        let b = keys[key_idx];
        let dt = (b.time - a.time).max(1e-5);
        let dv = b.value - a.value;
        let (cx1, cy1, _cx2_old, cy2_old) = curve_to_bezier(a.curve);
        let cx2 = ((target_t - a.time) / dt).clamp(0.02, 0.98);
        let cy2 = if dv.abs() > 1e-3 {
            ((target_v - a.value) / dv).clamp(-6.0, 7.0)
        } else {
            cy2_old
        };
        set_key_curve(skeleton, anim_idx, target, ch, key_idx - 1, Curve::Bezier { cx1, cy1, cx2, cy2 });
        let arm_t = ((1.0 - cx2) * dt).max(1e-4);
        let in_v = a.value + cy2 * dv;
        let slope = (b.value - in_v) / arm_t;

        if aligned && key_idx + 1 < keys.len() {
            let next = keys[key_idx + 1];
            let n_dt = (next.time - b.time).max(1e-5);
            let n_dv = next.value - b.value;
            if n_dv.abs() > 1e-3 {
                let (ncx1, _, ncx2, ncy2) = curve_to_bezier(b.curve);
                let arm_t = (ncx1 * n_dt).max(1e-4);
                let out_v = b.value + slope * arm_t;
                let ncy1 = ((out_v - b.value) / n_dv).clamp(-6.0, 7.0);
                set_key_curve(skeleton, anim_idx, target, ch, key_idx, Curve::Bezier { cx1: ncx1, cy1: ncy1, cx2: ncx2, cy2: ncy2 });
            }
        }
    }
}

// 直接拖拽曲线本体形变（最小二乘分配位移到两端控制柄，曲线贴合光标弯曲）
#[allow(clippy::too_many_arguments)]
pub fn apply_curve_body_drag(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    seg_idx: usize,
    u_param: f32,
    delta_t: f32,
    delta_v: f32,
) -> bool {
    let keys = read_channel_keys(skeleton, anim_idx, target, ch);
    if seg_idx + 1 >= keys.len() {
        return false;
    }
    let a = keys[seg_idx];
    let b = keys[seg_idx + 1];
    let dt = (b.time - a.time).max(1e-5);
    let dv = b.value - a.value;
    if dv.abs() <= 1e-3 {
        return false;
    }

    let (mut cx1, mut cy1, mut cx2, mut cy2) = curve_to_bezier(a.curve);
    let u = u_param.clamp(0.15, 0.85);
    let inv = 1.0 - u;
    let w1 = 3.0 * inv * inv * u;
    let w2 = 3.0 * inv * u * u;
    let denom = (w1 * w1 + w2 * w2).max(0.08);
    let du = delta_t / dt;
    let dy = delta_v / dv;

    cx1 = (cx1 + du * w1 / denom).clamp(0.02, 0.98);
    cy1 = (cy1 + dy * w1 / denom).clamp(-6.0, 7.0);
    cx2 = (cx2 + du * w2 / denom).clamp(0.02, 0.98);
    cy2 = (cy2 + dy * w2 / denom).clamp(-6.0, 7.0);

    set_key_curve(skeleton, anim_idx, target, ch, seg_idx, Curve::Bezier { cx1, cy1, cx2, cy2 });
    true
}

// 按无过冲自动切线规则为控制点计算平滑且不越界震荡的双侧切线
pub fn apply_auto_smooth_key(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    key_idx: usize,
) {
    let keys = read_channel_keys(skeleton, anim_idx, target, ch);
    if key_idx >= keys.len() {
        return;
    }
    let cur = keys[key_idx];
    let slope = if key_idx == 0 || key_idx + 1 == keys.len() {
        0.0
    } else {
        let prev = keys[key_idx - 1];
        let next = keys[key_idx + 1];
        let d_left = cur.value - prev.value;
        let d_right = next.value - cur.value;
        if d_left * d_right <= 0.0 {
            0.0
        } else {
            let span = (next.time - prev.time).max(1e-5);
            (next.value - prev.value) / span
        }
    };

    if key_idx > 0 {
        let prev = keys[key_idx - 1];
        let dt = (cur.time - prev.time).max(1e-5);
        let dv = cur.value - prev.value;
        let (cx1, cy1, _, _) = curve_to_bezier(prev.curve);
        let cx2 = 2.0 / 3.0;
        let cy2 = if dv.abs() > 1e-3 {
            ((cur.value - slope * dt / 3.0 - prev.value) / dv).clamp(-4.0, 5.0)
        } else {
            1.0
        };
        set_key_curve(skeleton, anim_idx, target, ch, key_idx - 1, Curve::Bezier { cx1, cy1, cx2, cy2 });
    }
    if key_idx + 1 < keys.len() {
        let next = keys[key_idx + 1];
        let dt = (next.time - cur.time).max(1e-5);
        let dv = next.value - cur.value;
        let (_, _, cx2, cy2) = curve_to_bezier(cur.curve);
        let cx1 = 1.0 / 3.0;
        let cy1 = if dv.abs() > 1e-3 {
            ((slope * dt / 3.0) / dv).clamp(-4.0, 5.0)
        } else {
            0.0
        };
        set_key_curve(skeleton, anim_idx, target, ch, key_idx, Curve::Bezier { cx1, cy1, cx2, cy2 });
    }
}

// 将指定控制点两侧切线拉成水平扁平（Flat）
pub fn apply_flat_tangents(
    skeleton: &mut SkeletonData,
    anim_idx: usize,
    target: CurveTarget,
    ch: CurveChannel,
    key_idx: usize,
) {
    let keys = read_channel_keys(skeleton, anim_idx, target, ch);
    if key_idx >= keys.len() {
        return;
    }
    if key_idx > 0 {
        let (cx1, cy1, _, _) = curve_to_bezier(keys[key_idx - 1].curve);
        set_key_curve(skeleton, anim_idx, target, ch, key_idx - 1, Curve::Bezier { cx1, cy1, cx2: 2.0 / 3.0, cy2: 1.0 });
    }
    if key_idx + 1 < keys.len() {
        let (_, _, cx2, cy2) = curve_to_bezier(keys[key_idx].curve);
        set_key_curve(skeleton, anim_idx, target, ch, key_idx, Curve::Bezier { cx1: 1.0 / 3.0, cy1: 0.0, cx2, cy2 });
    }
}

pub fn curve_to_bezier(curve: Curve) -> (f32, f32, f32, f32) {
    match curve {
        Curve::Bezier { cx1, cy1, cx2, cy2 } => (cx1, cy1, cx2, cy2),
        Curve::Linear | Curve::Step => (1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0),
    }
}

// 在给定归一化 x 处按 De Casteljau 算法精准拆分三次贝塞尔，保持拆分前后曲线完全重合
fn split_bezier_at_x(cx1: f32, cy1: f32, cx2: f32, cy2: f32, target_x: f32) -> (Curve, Curve) {
    let u = solve_bezier_u_for_x(cx1, cx2, target_x);
    let lerp2 = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);

    let p0 = (0.0, 0.0);
    let p1 = (cx1, cy1);
    let p2 = (cx2, cy2);
    let p3 = (1.0, 1.0);

    let q0 = lerp2(p0, p1, u);
    let q1 = lerp2(p1, p2, u);
    let q2 = lerp2(p2, p3, u);
    let r0 = lerp2(q0, q1, u);
    let r1 = lerp2(q1, q2, u);
    let s = lerp2(r0, r1, u);

    let left = if s.0 > 1e-4 && s.1.abs() > 1e-4 {
        Curve::Bezier {
            cx1: (q0.0 / s.0).clamp(0.0, 1.0),
            cy1: (q0.1 / s.1).clamp(-6.0, 7.0),
            cx2: (r0.0 / s.0).clamp(0.0, 1.0),
            cy2: (r0.1 / s.1).clamp(-6.0, 7.0),
        }
    } else {
        Curve::Linear
    };
    let rx = 1.0 - s.0;
    let ry = 1.0 - s.1;
    let right = if rx > 1e-4 && ry.abs() > 1e-4 {
        Curve::Bezier {
            cx1: ((r1.0 - s.0) / rx).clamp(0.0, 1.0),
            cy1: ((r1.1 - s.1) / ry).clamp(-6.0, 7.0),
            cx2: ((q2.0 - s.0) / rx).clamp(0.0, 1.0),
            cy2: ((q2.1 - s.1) / ry).clamp(-6.0, 7.0),
        }
    } else {
        Curve::Linear
    };
    (left, right)
}

fn solve_bezier_u_for_x(cx1: f32, cx2: f32, target_x: f32) -> f32 {
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        let inv = 1.0 - mid;
        let x = 3.0 * inv * inv * mid * cx1 + 3.0 * inv * mid * mid * cx2 + mid * mid * mid;
        if x < target_x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

// 采样单段曲线在给定归一化进度 [0, 1] 上的值
pub fn sample_segment_value(a: ChannelKey, b: ChannelKey, frac: f32) -> f32 {
    let alpha = sample_curve(a.curve, frac);
    a.value + (b.value - a.value) * alpha
}

// 按 1-2-5 数列计算清爽的坐标轴网格步进
pub fn nice_grid_step(span: f32, target_lines: f32) -> f32 {
    let raw = (span.abs() / target_lines.max(2.0)).max(1e-4);
    let exp = raw.log10().floor();
    let mag = 10.0_f32.powf(exp);
    let norm = raw / mag;
    let nice = if norm < 1.5 {
        1.0
    } else if norm < 3.5 {
        2.0
    } else if norm < 7.5 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::SericApp;
    use seric_core::{Constraint, PathConstraint, PathSpacingMode};

    #[test]
    fn path_constraint_curve_channels_crud_and_bezier_easing() {
        let mut app = SericApp::new();
        let ai = app.document.instance.current_animation.unwrap();
        let ci = app.document.skeleton.constraints.len();
        app.document.skeleton.constraints.push(Constraint::Path(PathConstraint {
            name: "path_c".to_string(),
            path_slot: 0,
            bones: vec![0],
            position: 0.2,
            spacing: 25.0,
            mix_position: 0.9,
            mix_rotate: 0.8,
            position_percent: true,
            spacing_mode: PathSpacingMode::Length,
            rotate_mode: seric_core::PathRotateMode::Tangent,
            offset_rotation: 0.0,
        }));
        let skel = &mut app.document.skeleton;
        let target = CurveTarget::PathConstraint(ci);

        // 插入位置关键帧并修改缓动曲线
        let k0 = insert_key_on_channel(skel, ai, target, CurveChannel::PathPosition, 0.0, 0.0, Curve::Linear, false).unwrap();
        let k1 = insert_key_on_channel(skel, ai, target, CurveChannel::PathPosition, 1.0, 1.0, Curve::Linear, false).unwrap();
        assert_eq!((k0, k1), (0, 1));
        set_key_curve(skel, ai, target, CurveChannel::PathPosition, 0, Curve::EASE_IN_OUT);
        let keys = read_channel_keys(skel, ai, target, CurveChannel::PathPosition);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].curve, Curve::EASE_IN_OUT);

        // 在中点采样并保形细分插入
        let mid_v = sample_channel_value(skel, ai, target, CurveChannel::PathPosition, 0.5).unwrap();
        assert!((mid_v - 0.5).abs() < 1e-2);
        let km = insert_key_on_channel(skel, ai, target, CurveChannel::PathPosition, 0.5, mid_v, Curve::Linear, true).unwrap();
        assert_eq!(km, 1);
        assert_eq!(read_channel_keys(skel, ai, target, CurveChannel::PathPosition).len(), 3);

        // 旋转混合与位移混合共用 Vec2 轨时修改单分量不覆盖另一分量
        insert_key_on_channel(skel, ai, target, CurveChannel::PathMixRotate, 0.25, 0.4, Curve::Linear, false).unwrap();
        update_key_time_value(skel, ai, target, CurveChannel::PathMixPosition, 0, 0.25, 0.7);
        let rot_keys = read_channel_keys(skel, ai, target, CurveChannel::PathMixRotate);
        let pos_keys = read_channel_keys(skel, ai, target, CurveChannel::PathMixPosition);
        assert!((rot_keys[0].value - 0.4).abs() < 1e-5);
        assert!((pos_keys[0].value - 0.7).abs() < 1e-5);

        // 删除指定位置关键帧
        let removed = delete_channel_keys(skel, ai, target, CurveChannel::PathPosition, vec![1]);
        assert_eq!(removed, 1);
        assert_eq!(read_channel_keys(skel, ai, target, CurveChannel::PathPosition).len(), 2);
    }
}
