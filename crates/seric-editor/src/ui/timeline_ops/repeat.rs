//在原轨道上重复选中的关键帧，已有关键帧优先。
use super::{
    BoneChannelKind, DopeKeyId, DopeKeyTarget, SelectedTimes, index_selected_times, quantize_ms,
    track_selection,
};
use seric_core::Animation;

//首两列的间隔用于衔接相邻循环，周期使用原始时间以免分数帧逐轮漂移。
fn repeat_period(selection: &[DopeKeyId]) -> Option<f64> {
    let mut times: Vec<_> = selection.iter().map(|key| key.time_sec()).collect();
    times.sort_by(f32::total_cmp);
    times.dedup_by_key(|t| quantize_ms(*t));
    let first = f64::from(*times.first()?);
    let second = f64::from(*times.get(1)?);
    let last = f64::from(*times.last()?);
    Some((last - first) + (second - first))
}

//以原轨道作为只读模板，整轮和末尾能容纳的部分一并生成，最后只排序一次。
fn repeat_track<T: Clone>(
    track: &mut Vec<T>,
    target: DopeKeyTarget,
    selection: &SelectedTimes,
    period: f64,
    end: f32,
    time: impl Fn(&T) -> f32,
    set_time: impl Fn(&mut T, f32),
) -> usize {
    let mut extra = Vec::new();
    let selected = track_selection(selection, target);
    let latest = f64::from(end) + 0.0005;
    for key in track.iter().filter(|key| selected(time(key))) {
        let source = f64::from(time(key));
        for cycle in 1u64.. {
            let candidate = source + cycle as f64 * period;
            if candidate > latest {
                break;
            }
            let t = candidate as f32;
            if t > end && quantize_ms(t) != quantize_ms(end) {
                break;
            }
            let t = t.min(end);
            let stamp = quantize_ms(t);
            let pos = track.partition_point(|existing| quantize_ms(time(existing)) < stamp);
            if track
                .get(pos)
                .is_some_and(|existing| quantize_ms(time(existing)) == stamp)
            {
                continue;
            }
            let mut copy = key.clone();
            set_time(&mut copy, t);
            extra.push(copy);
        }
    }
    let count = extra.len();
    if count > 0 {
        track.append(&mut extra);
        track.sort_by(|a, b| time(a).total_cmp(&time(b)));
    }
    count
}

//按同一周期重复整列、骨骼或独立通道上的选区，返回实际写入的帧数。
pub(crate) fn repeat_selected_to_end(
    anim: &mut Animation,
    selection: &[DopeKeyId],
) -> Option<usize> {
    let period = repeat_period(selection)?;
    let end = anim.duration;
    if !end.is_finite() || !period.is_finite() || period <= 0.0 {
        return None;
    }
    let selected = index_selected_times(selection);
    let mut count = 0;
    macro_rules! repeat {
        ($track:expr, $target:expr) => {
            count += repeat_track(
                &mut $track,
                $target,
                &selected,
                period,
                end,
                |key| key.time,
                |key, t| key.time = t,
            )
        };
    }
    for tr in &mut anim.bone_tracks {
        let channel = |channel| DopeKeyTarget::BoneChannel {
            bone_idx: tr.bone_index,
            channel,
        };
        repeat!(tr.translate, channel(BoneChannelKind::Translate));
        repeat!(tr.translate_x, channel(BoneChannelKind::Translate));
        repeat!(tr.translate_y, channel(BoneChannelKind::Translate));
        repeat!(tr.rotate, channel(BoneChannelKind::Rotate));
        repeat!(tr.scale, channel(BoneChannelKind::Scale));
        repeat!(tr.scale_x, channel(BoneChannelKind::Scale));
        repeat!(tr.scale_y, channel(BoneChannelKind::Scale));
        repeat!(tr.shear, channel(BoneChannelKind::Shear));
        repeat!(tr.shear_x, channel(BoneChannelKind::Shear));
        repeat!(tr.shear_y, channel(BoneChannelKind::Shear));
    }
    for tr in &mut anim.ik_tracks {
        repeat!(
            tr.keys,
            DopeKeyTarget::IkTrack {
                constraint_idx: tr.constraint_index
            }
        );
    }
    for tr in &mut anim.transform_tracks {
        repeat!(
            tr.keys,
            DopeKeyTarget::TransformTrack {
                constraint_idx: tr.constraint_index
            }
        );
    }
    for tr in &mut anim.path_tracks {
        let target = DopeKeyTarget::PathTrack {
            constraint_idx: tr.constraint_index,
        };
        repeat!(tr.position, target);
        repeat!(tr.spacing, target);
        repeat!(tr.mix, target);
    }
    for tr in &mut anim.physics_tracks {
        repeat!(
            tr.keys,
            DopeKeyTarget::PhysicsTrack {
                constraint_idx: tr.constraint_index
            }
        );
    }
    for tr in &mut anim.slot_tracks {
        let slot_idx = tr.slot_index;
        repeat!(tr.color, DopeKeyTarget::SlotColor { slot_idx });
        repeat!(tr.dark_color, DopeKeyTarget::SlotColor { slot_idx });
        repeat!(tr.visible, DopeKeyTarget::SlotVisible { slot_idx });
        repeat!(tr.attachment, DopeKeyTarget::SlotAttachment { slot_idx });
    }
    for tr in &mut anim.deform_tracks {
        repeat!(
            tr.keys,
            DopeKeyTarget::DeformTrack {
                slot_idx: tr.slot_index
            }
        );
    }
    repeat!(anim.draw_order, DopeKeyTarget::DrawOrder);
    repeat!(anim.events, DopeKeyTarget::Summary);
    Some(count)
}
