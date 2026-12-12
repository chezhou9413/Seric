//分件的关节与关键帧，旋转、位移均相对装配姿势。
use super::bone;
use seric_core::{
    BoneData, BoneTrack, Curve, InheritMode, KeyframeAttachment, KeyframeF32, KeyframeVec2, SlotTrack,
};

//脚踝随小腿末端平移，脚底角度由落地和蹬地的节奏控制。
pub(super) fn foot(name: &str, shin: usize, offset: f32) -> BoneData {
    let mut ankle = bone(name, Some(shin), 16.0, offset, 0.0, 0.0);
    ankle.inherit = InheritMode::OnlyTranslation;
    ankle
}

//在动作的转折处缓入缓出。
pub(super) fn turn(bone_index: usize, keys: &[(f32, f32)]) -> BoneTrack {
    BoneTrack {
        bone_index,
        rotate: keys.iter().map(|&(time, value)| KeyframeF32 {
            time, value, curve: Curve::EASE_IN_OUT,
        }).collect(),
        ..Default::default()
    }
}

//同一条轨迹的横纵坐标共用关键帧。
pub(super) fn travel(bone_index: usize, keys: &[(f32, f32, f32)]) -> BoneTrack {
    BoneTrack {
        bone_index,
        translate: keys.iter().map(|&(time, x, y)| KeyframeVec2 {
            time, x, y, curve: Curve::EASE_IN_OUT,
        }).collect(),
        ..Default::default()
    }
}

//用同一插槽切换睁眼和闭眼，循环起点恢复睁眼。
pub(super) fn blink(slot_index: usize, open: &str, closed: &str, at: f32) -> SlotTrack {
    SlotTrack {
        slot_index,
        attachment: vec![
            KeyframeAttachment { time: 0.0, name: Some(open.to_owned()) },
            KeyframeAttachment { time: at, name: Some(closed.to_owned()) },
            KeyframeAttachment { time: at + 0.10, name: Some(open.to_owned()) },
        ],
        ..Default::default()
    }
}

//支撑段匀速向后蹬，离地后收膝再伸脚。另一条腿错开半个跑步周期。
pub(super) fn run_stride(target: usize, ankle: usize, reach: f32, centers: [f32; 2]) -> [BoneTrack; 4] {
    let forward = Curve::Bezier { cx1: 0.28, cy1: 0.0, cx2: 0.63, cy2: 0.78 };
    let glide = Curve::Bezier { cx1: 0.34, cy1: 0.4, cx2: 0.66, cy2: 1.0 };
    let steps = [
        (0.0, reach, 0.0, Curve::Linear, 6.0),
        (0.07, reach * 0.35, 0.0, Curve::Linear, 0.0),
        (0.18, -reach * 0.68, 1.0, Curve::Linear, -5.0),
        (0.27, -reach * 1.1, 14.0, Curve::EASE_OUT, -29.0),
        (0.36, -reach, 29.0, forward, -48.0),
        (0.45, -reach * 0.58, 35.0, Curve::Linear, -37.0),
        (0.54, reach * 0.2, 26.0, glide, -12.0),
        (0.65, reach * 1.1, 9.0, Curve::Linear, 9.0),
    ];
    let mut tracks = [BoneTrack::default(), BoneTrack::default(), BoneTrack::default(), BoneTrack::default()];
    for side in 0..2 {
        let (feet, soles) = tracks.split_at_mut(2);
        feet[side].bone_index = target + side;
        soles[side].bone_index = ankle + side;
        for i in 0..=steps.len() {
            let j = i + side * 4;
            let (t, x, y, curve, value) = steps[j % steps.len()];
            let time = if i == steps.len() { 0.72 } else { t + (j / steps.len()) as f32 * 0.72 - side as f32 * 0.36 };
            //抵消装配站姿的脚间距，让落脚点沿各自的行进线移动。
            feet[side].translate.push(KeyframeVec2 { time, x: x + centers[side], y, curve });
            soles[side].rotate.push(KeyframeF32 { time, value, curve: Curve::EASE_IN_OUT });
        }
    }
    tracks
}
