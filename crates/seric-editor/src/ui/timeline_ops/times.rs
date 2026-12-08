//时间线绘制、命中和框选共用有序关键帧的区间查询。
use super::{BoneChannelKind, DopeKeyTarget, quantize_ms};
use seric_core::Animation;
use std::ops::RangeInclusive;

//单通道保留原有顺序，汇总行在合并多条通道后按毫秒去重。
pub(crate) fn collect_target_times(
    anim: &Animation,
    target: DopeKeyTarget,
    range: RangeInclusive<f32>,
) -> Vec<f32> {
    let mut times = Vec::new();
    macro_rules! add {
        ($($track:expr),+) => {{
            $({
                let keys = &$track;
                let start = keys.partition_point(|k| k.time < *range.start());
                let keys = &keys[start..];
                let end = keys.partition_point(|k| k.time <= *range.end());
                times.extend(keys[..end].iter().map(|k| k.time));
            })+
        }};
    }
    match target {
        DopeKeyTarget::Summary => {
            for t in &anim.bone_tracks {
                add!(t.translate, t.rotate, t.scale, t.shear);
            }
            for t in &anim.slot_tracks {
                add!(t.color, t.dark_color, t.visible, t.attachment);
            }
            for t in &anim.ik_tracks {
                add!(t.keys);
            }
            for t in &anim.transform_tracks {
                add!(t.keys);
            }
            for t in &anim.path_tracks {
                add!(t.position, t.spacing, t.mix);
            }
            for t in &anim.physics_tracks {
                add!(t.keys);
            }
            for t in &anim.deform_tracks {
                add!(t.keys);
            }
            add!(anim.draw_order, anim.events);
        }
        DopeKeyTarget::BoneHeader { bone_idx } => {
            if let Some(t) = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx) {
                add!(t.translate, t.rotate, t.scale, t.shear);
            }
        }
        DopeKeyTarget::BoneChannel { bone_idx, channel } => {
            if let Some(t) = anim.bone_tracks.iter().find(|t| t.bone_index == bone_idx) {
                match channel {
                    BoneChannelKind::Translate => add!(t.translate),
                    BoneChannelKind::Rotate => add!(t.rotate),
                    BoneChannelKind::Scale => add!(t.scale),
                    BoneChannelKind::Shear => add!(t.shear),
                }
            }
        }
        DopeKeyTarget::IkTrack { constraint_idx } => {
            if let Some(t) = anim
                .ik_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
            {
                add!(t.keys);
            }
        }
        DopeKeyTarget::TransformTrack { constraint_idx } => {
            if let Some(t) = anim
                .transform_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
            {
                add!(t.keys);
            }
        }
        DopeKeyTarget::PathTrack { constraint_idx } => {
            if let Some(t) = anim
                .path_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
            {
                add!(t.position, t.spacing, t.mix);
            }
        }
        DopeKeyTarget::PhysicsTrack { constraint_idx } => {
            if let Some(t) = anim
                .physics_tracks
                .iter()
                .find(|t| t.constraint_index == constraint_idx)
            {
                add!(t.keys);
            }
        }
        DopeKeyTarget::SlotColor { slot_idx }
        | DopeKeyTarget::SlotVisible { slot_idx }
        | DopeKeyTarget::SlotAttachment { slot_idx } => {
            if let Some(t) = anim.slot_tracks.iter().find(|t| t.slot_index == slot_idx) {
                if matches!(target, DopeKeyTarget::SlotColor { .. }) {
                    add!(t.color, t.dark_color);
                } else if matches!(target, DopeKeyTarget::SlotVisible { .. }) {
                    add!(t.visible);
                } else {
                    add!(t.attachment);
                }
            }
        }
        DopeKeyTarget::DeformTrack { slot_idx } => {
            for t in anim
                .deform_tracks
                .iter()
                .filter(|t| t.slot_index == slot_idx)
            {
                add!(t.keys);
            }
        }
        DopeKeyTarget::DrawOrder => add!(anim.draw_order),
    }
    if matches!(
        target,
        DopeKeyTarget::Summary
            | DopeKeyTarget::BoneHeader { .. }
            | DopeKeyTarget::PathTrack { .. }
            | DopeKeyTarget::SlotColor { .. }
            | DopeKeyTarget::DeformTrack { .. }
    ) {
        times.sort_by(f32::total_cmp);
        times.dedup_by_key(|t| quantize_ms(*t));
    }
    times
}
