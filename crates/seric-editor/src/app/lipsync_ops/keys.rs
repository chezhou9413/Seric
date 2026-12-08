use super::{LipSyncBoneChannel, LipSyncPanelState};
use seric_core::curve::sample_vec2;
use seric_core::{
    Animation, BoneTrack, Curve, KeyframeAttachment, KeyframeF32, KeyframeVec2, SlotData,
    SlotTrack, Vec2,
};
use seric_pipeline::{LipSyncAnalysis, LipSyncViseme};
use std::ops::RangeInclusive;

//先生成音频覆盖区间内的关键帧，确认有结果后才修改动画。
pub(super) enum GeneratedKeys {
    Attachments(Vec<KeyframeAttachment>),
    Bone(Vec<(f32, f32)>),
}

impl GeneratedKeys {
    //合并相邻相同口型，完整播到音频结尾时落回闭口附件。
    pub(super) fn attachments(
        state: &LipSyncPanelState,
        slot: &SlotData,
        analysis: &LipSyncAnalysis,
        offset: f32,
        clip_end: f32,
    ) -> Self {
        let resolve = |viseme: LipSyncViseme| {
            viseme
                .fallback_order()
                .iter()
                .find_map(|v| state.viseme_attachments[v.index()].as_deref())
                .or_else(|| slot.attachment.as_ref().map(|a| a.name()))
        };
        let mut keys: Vec<KeyframeAttachment> = Vec::new();
        for segment in &analysis.segments {
            if offset + segment.end_time <= 0.0 {
                continue;
            }
            if offset + segment.start_time >= clip_end {
                break;
            }
            let name = resolve(segment.viseme);
            if keys.last().is_some_and(|k| k.name.as_deref() == name) {
                continue;
            }
            let time = round_time((offset + segment.start_time).max(0.0)).min(clip_end);
            if let Some(last) = keys.last_mut().filter(|k| k.time == time) {
                last.name = name.map(str::to_owned);
            } else {
                keys.push(KeyframeAttachment {
                    time,
                    name: name.map(str::to_owned),
                });
            }
        }
        let rest = resolve(LipSyncViseme::Rest);
        let end = round_time(clip_end).min(clip_end);
        if offset + analysis.duration_sec <= clip_end
            && keys
                .last()
                .is_some_and(|k| k.name.as_deref() != rest && end > k.time)
        {
            keys.push(KeyframeAttachment {
                time: end,
                name: rest.map(str::to_owned),
            });
        }
        Self::Attachments(keys)
    }

    //保留裁剪边界处的插值，使越过动画起止点的音频仍能正确驱动控制骨。
    pub(super) fn bone(
        state: &LipSyncPanelState,
        analysis: &LipSyncAnalysis,
        offset: f32,
        clip_end: f32,
    ) -> Self {
        let keys = &analysis.envelope_keys;
        let mut samples: Vec<(f32, f32)> = Vec::new();
        let mut add = |time: f32, open: f32| {
            let t = round_time(time).clamp(0.0, clip_end);
            let value = state.bone_closed_value
                + (state.bone_open_value - state.bone_closed_value) * open.clamp(0.0, 1.0);
            if let Some(last) = samples.last_mut().filter(|k| k.0 == t) {
                last.1 = value;
            } else {
                samples.push((t, value));
            }
        };
        if offset < 0.0
            && let Some(open) = sample_envelope(keys, -offset)
        {
            add(0.0, open);
        }
        let first = keys.partition_point(|&(t, _)| offset + t < 0.0);
        for &(t, open) in &keys[first..] {
            if offset + t > clip_end {
                break;
            }
            add(offset + t, open);
        }
        if offset + analysis.duration_sec > clip_end
            && let Some(open) = sample_envelope(keys, clip_end - offset)
        {
            add(clip_end, open);
        }
        Self::Bone(samples)
    }

    //返回实际要写入的关键帧数。
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Attachments(keys) => keys.len(),
            Self::Bone(keys) => keys.len(),
        }
    }

    //只修改被驱动的通道，从原轨道采样另一轴后再一次性合并。
    pub(super) fn apply(
        self,
        anim: &mut Animation,
        state: &LipSyncPanelState,
        span: RangeInclusive<f32>,
    ) {
        let replace = state.replace_existing_range;
        match self {
            Self::Attachments(keys) => {
                let track = match anim
                    .slot_tracks
                    .iter_mut()
                    .find(|t| t.slot_index == state.slot_idx)
                {
                    Some(track) => track,
                    None => {
                        anim.slot_tracks.push(SlotTrack {
                            slot_index: state.slot_idx,
                            ..Default::default()
                        });
                        anim.slot_tracks.last_mut().unwrap()
                    }
                };
                merge_keys(&mut track.attachment, keys, span, replace, |k| k.time);
            }
            Self::Bone(samples) => {
                let track = match anim
                    .bone_tracks
                    .iter_mut()
                    .find(|t| t.bone_index == state.bone_idx)
                {
                    Some(track) => track,
                    None => {
                        anim.bone_tracks.push(BoneTrack {
                            bone_index: state.bone_idx,
                            translate: Vec::new(),
                            rotate: Vec::new(),
                            scale: Vec::new(),
                            shear: Vec::new(),
                        });
                        anim.bone_tracks.last_mut().unwrap()
                    }
                };
                let (axis, default, scale) = match state.bone_channel {
                    LipSyncBoneChannel::Rotate => {
                        let keys = samples
                            .into_iter()
                            .map(|(time, value)| KeyframeF32 {
                                time,
                                value,
                                curve: Curve::Linear,
                            })
                            .collect();
                        merge_keys(&mut track.rotate, keys, span, replace, |k| k.time);
                        return;
                    }
                    LipSyncBoneChannel::TranslateX | LipSyncBoneChannel::TranslateY => {
                        (&mut track.translate, Vec2::ZERO, false)
                    }
                    LipSyncBoneChannel::ScaleX | LipSyncBoneChannel::ScaleY => {
                        (&mut track.scale, Vec2::new(1.0, 1.0), true)
                    }
                };
                let drive_x = matches!(
                    state.bone_channel,
                    LipSyncBoneChannel::TranslateX | LipSyncBoneChannel::ScaleX
                );
                let keys = samples
                    .into_iter()
                    .map(|(time, value)| {
                        let value = if scale { value.max(0.05) } else { value };
                        let other = sample_vec2(axis, time).unwrap_or(default);
                        let (x, y) = if drive_x {
                            (value, other.y)
                        } else {
                            (other.x, value)
                        };
                        KeyframeVec2 {
                            time,
                            x,
                            y,
                            curve: Curve::Linear,
                        }
                    })
                    .collect();
                merge_keys(axis, keys, span, replace, |k| k.time);
            }
        }
    }
}

//按毫秒定位，保留已有关键帧时也只在同一时刻保存一个值。
fn merge_keys<T>(
    track: &mut Vec<T>,
    generated: Vec<T>,
    span: RangeInclusive<f32>,
    replace: bool,
    time: impl Fn(&T) -> f32,
) {
    let span = round_time(*span.start())..=round_time(*span.end());
    track.retain(|k| {
        let t = round_time(time(k));
        if replace {
            !span.contains(&t)
        } else {
            generated
                .binary_search_by(|key| round_time(time(key)).total_cmp(&t))
                .is_err()
        }
    });
    track.extend(generated);
    track.sort_by(|a, b| time(a).total_cmp(&time(b)));
}

//在简化后的包络上按时间线性插值。
fn sample_envelope(keys: &[(f32, f32)], time: f32) -> Option<f32> {
    let i = keys.partition_point(|&(t, _)| t <= time);
    if i == 0 {
        return keys.first().map(|k| k.1);
    }
    let (t0, a) = keys[i - 1];
    let Some(&(t1, b)) = keys.get(i) else {
        return Some(a);
    };
    Some(a + (b - a) * ((time - t0) / (t1 - t0)))
}

//与编辑器关键帧的毫秒精度对齐。
fn round_time(time: f32) -> f32 {
    (time * 1000.0).round() / 1000.0
}
