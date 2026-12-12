// 骨骼轨道 X/Y 分离合并与动画冗余关键帧清理工具

use crate::curve::sample_curve;
use crate::math::Color;
use crate::model::{Animation, BoneTrack, Curve, KeyframeF32, KeyframeVec2};

impl BoneTrack {
    // 判断整条骨骼轨道是否不含任何有效关键帧
    pub fn is_empty(&self) -> bool {
        self.translate.is_empty()
            && self.translate_x.is_empty()
            && self.translate_y.is_empty()
            && self.rotate.is_empty()
            && self.scale.is_empty()
            && self.scale_x.is_empty()
            && self.scale_y.is_empty()
            && self.shear.is_empty()
            && self.shear_x.is_empty()
            && self.shear_y.is_empty()
    }

    pub fn has_separate_translate(&self) -> bool {
        !self.translate_x.is_empty() || !self.translate_y.is_empty()
    }

    pub fn has_separate_scale(&self) -> bool {
        !self.scale_x.is_empty() || !self.scale_y.is_empty()
    }

    pub fn has_separate_shear(&self) -> bool {
        !self.shear_x.is_empty() || !self.shear_y.is_empty()
    }

    // 将耦合位移轨道拆分为独立 X / Y 轨道，保留各自曲线与时间点
    pub fn separate_translate(&mut self) {
        if self.has_separate_translate() {
            self.translate.clear();
            return;
        }
        for k in self.translate.drain(..) {
            self.translate_x.push(KeyframeF32 { time: k.time, value: k.x, curve: k.curve });
            self.translate_y.push(KeyframeF32 { time: k.time, value: k.y, curve: k.curve });
        }
    }

    // 将独立 X / Y 位移轨道合并回耦合 Vec2 轨道，保留全部联合时间点精确采样值
    pub fn combine_translate(&mut self) {
        if !self.has_separate_translate() {
            return;
        }
        self.translate = merge_axis_tracks(&self.translate_x, &self.translate_y, 0.0, 0.0);
        self.translate_x.clear();
        self.translate_y.clear();
    }

    // 将耦合缩放轨道拆分为独立 X / Y 轨道
    pub fn separate_scale(&mut self) {
        if self.has_separate_scale() {
            self.scale.clear();
            return;
        }
        for k in self.scale.drain(..) {
            self.scale_x.push(KeyframeF32 { time: k.time, value: k.x, curve: k.curve });
            self.scale_y.push(KeyframeF32 { time: k.time, value: k.y, curve: k.curve });
        }
    }

    // 将独立 X / Y 缩放轨道合并回耦合 Vec2 轨道
    pub fn combine_scale(&mut self) {
        if !self.has_separate_scale() {
            return;
        }
        self.scale = merge_axis_tracks(&self.scale_x, &self.scale_y, 1.0, 1.0);
        self.scale_x.clear();
        self.scale_y.clear();
    }

    // 将耦合斜切轨道拆分为独立 X / Y 轨道
    pub fn separate_shear(&mut self) {
        if self.has_separate_shear() {
            self.shear.clear();
            return;
        }
        for k in self.shear.drain(..) {
            self.shear_x.push(KeyframeF32 { time: k.time, value: k.x, curve: k.curve });
            self.shear_y.push(KeyframeF32 { time: k.time, value: k.y, curve: k.curve });
        }
    }

    // 将独立 X / Y 斜切轨道合并回耦合 Vec2 轨道
    pub fn combine_shear(&mut self) {
        if !self.has_separate_shear() {
            return;
        }
        self.shear = merge_axis_tracks(&self.shear_x, &self.shear_y, 0.0, 0.0);
        self.shear_x.clear();
        self.shear_y.clear();
    }
}

fn sample_f32_with_default(keys: &[KeyframeF32], time: f32, default: f32) -> f32 {
    if keys.is_empty() {
        return default;
    }
    if time <= keys[0].time {
        return keys[0].value;
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        return keys[last].value;
    }
    let idx = keys.partition_point(|k| k.time <= time).saturating_sub(1);
    let a = keys[idx];
    let b = keys[idx + 1];
    let dt = (b.time - a.time).max(1e-6);
    let alpha = sample_curve(a.curve, ((time - a.time) / dt).clamp(0.0, 1.0));
    a.value + (b.value - a.value) * alpha
}

fn merge_axis_tracks(
    kx: &[KeyframeF32],
    ky: &[KeyframeF32],
    default_x: f32,
    default_y: f32,
) -> Vec<KeyframeVec2> {
    if kx.is_empty() && ky.is_empty() {
        return Vec::new();
    }
    if kx.len() == ky.len()
        && kx
            .iter()
            .zip(ky.iter())
            .all(|(a, b)| (a.time - b.time).abs() < 1e-4 && a.curve == b.curve)
    {
        return kx
            .iter()
            .zip(ky.iter())
            .map(|(a, b)| KeyframeVec2 {
                time: a.time,
                x: a.value,
                y: b.value,
                curve: a.curve,
            })
            .collect();
    }
    let mut times: Vec<f32> = kx.iter().map(|k| k.time).chain(ky.iter().map(|k| k.time)).collect();
    times.sort_by(|a, b| a.total_cmp(b));
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    times
        .into_iter()
        .map(|time| KeyframeVec2 {
            time,
            x: sample_f32_with_default(kx, time, default_x),
            y: sample_f32_with_default(ky, time, default_y),
            curve: Curve::Linear,
        })
        .collect()
}

impl Animation {
    // 清理与相邻插值完全一致的冗余关键帧，瘦身动画体积并保持播放表现完全一致
    pub fn clean_up_redundant_keys(&mut self, eps: f32) -> usize {
        let tol = eps.max(1e-5);
        let mut removed = 0usize;

        for bt in &mut self.bone_tracks {
            removed += prune_vec2_keys(&mut bt.translate, tol);
            removed += prune_f32_keys(&mut bt.translate_x, tol);
            removed += prune_f32_keys(&mut bt.translate_y, tol);
            removed += prune_f32_keys(&mut bt.rotate, tol);
            removed += prune_vec2_keys(&mut bt.scale, tol);
            removed += prune_f32_keys(&mut bt.scale_x, tol);
            removed += prune_f32_keys(&mut bt.scale_y, tol);
            removed += prune_vec2_keys(&mut bt.shear, tol);
            removed += prune_f32_keys(&mut bt.shear_x, tol);
            removed += prune_f32_keys(&mut bt.shear_y, tol);
        }
        self.bone_tracks.retain(|bt| !bt.is_empty());

        for st in &mut self.slot_tracks {
            removed += prune_color_keys(&mut st.color, tol);
            removed += prune_color_keys(&mut st.dark_color, tol);
            removed += prune_adjacent_same(&mut st.visible, |a, b| a.visible == b.visible);
            removed += prune_adjacent_same(&mut st.attachment, |a, b| a.name == b.name);
        }
        for pt in &mut self.path_tracks {
            removed += prune_f32_keys(&mut pt.position, tol);
            removed += prune_f32_keys(&mut pt.spacing, tol);
            removed += prune_vec2_keys(&mut pt.mix, tol);
        }
        for dt in &mut self.deform_tracks {
            removed += prune_plateau(&mut dt.keys, |a, b| {
                a.curve == b.curve
                    && a.offsets.len() == b.offsets.len()
                    && a.offsets
                        .iter()
                        .zip(b.offsets.iter())
                        .all(|(u, v)| (u.x - v.x).abs() <= tol && (u.y - v.y).abs() <= tol)
            });
        }
        removed
    }
}

fn prune_f32_keys(keys: &mut Vec<KeyframeF32>, eps: f32) -> usize {
    if keys.len() <= 1 {
        return 0;
    }
    let before = keys.len();
    let mut keep = Vec::with_capacity(keys.len());
    keep.push(keys[0]);
    for i in 1..keys.len() {
        let prev = *keep.last().unwrap();
        let cur = keys[i];
        if let Some(next) = keys.get(i + 1)
            && prev.curve == Curve::Linear
            && cur.curve == Curve::Linear
        {
            let span = (next.time - prev.time).max(1e-6);
            let t = ((cur.time - prev.time) / span).clamp(0.0, 1.0);
            let expected = prev.value + (next.value - prev.value) * t;
            if (cur.value - expected).abs() <= eps {
                continue;
            }
        }
        keep.push(cur);
    }
    if keep.len() >= 2 && keep.iter().all(|k| (k.value - keep[0].value).abs() <= eps) {
        keep.truncate(1);
    }
    *keys = keep;
    before - keys.len()
}

fn prune_vec2_keys(keys: &mut Vec<KeyframeVec2>, eps: f32) -> usize {
    if keys.len() <= 1 {
        return 0;
    }
    let before = keys.len();
    let mut keep = Vec::with_capacity(keys.len());
    keep.push(keys[0]);
    for i in 1..keys.len() {
        let prev = *keep.last().unwrap();
        let cur = keys[i];
        if let Some(next) = keys.get(i + 1)
            && prev.curve == Curve::Linear
            && cur.curve == Curve::Linear
        {
            let span = (next.time - prev.time).max(1e-6);
            let t = ((cur.time - prev.time) / span).clamp(0.0, 1.0);
            let ex = prev.x + (next.x - prev.x) * t;
            let ey = prev.y + (next.y - prev.y) * t;
            if (cur.x - ex).abs() <= eps && (cur.y - ey).abs() <= eps {
                continue;
            }
        }
        keep.push(cur);
    }
    if keep.len() >= 2
        && keep
            .iter()
            .all(|k| (k.x - keep[0].x).abs() <= eps && (k.y - keep[0].y).abs() <= eps)
    {
        keep.truncate(1);
    }
    *keys = keep;
    before - keys.len()
}

fn prune_color_keys(keys: &mut Vec<crate::model::KeyframeColor>, eps: f32) -> usize {
    if keys.len() <= 1 {
        return 0;
    }
    let color_close = |a: Color, b: Color| {
        (a.r - b.r).abs() <= eps
            && (a.g - b.g).abs() <= eps
            && (a.b - b.b).abs() <= eps
            && (a.a - b.a).abs() <= eps
    };
    prune_plateau(keys, |a, b| a.curve == Curve::Linear && color_close(a.color, b.color))
}

//连续轨道只移除平台内部的点，保留起点和结束时刻。
fn prune_plateau<T>(keys: &mut Vec<T>, same: impl Fn(&T, &T) -> bool) -> usize {
    if keys.len() < 3 { return 0; }
    let before = keys.len();
    let mut write = 1;
    for i in 1..before - 1 {
        if same(&keys[write - 1], &keys[i]) && same(&keys[i], &keys[i + 1]) { continue; }
        keys.swap(write, i);
        write += 1;
    }
    keys.swap(write, before - 1);
    keys.truncate(write + 1);
    before - keys.len()
}

//阶梯轨道相同值无需保留重复键。
fn prune_adjacent_same<T>(keys: &mut Vec<T>, same: impl Fn(&T, &T) -> bool) -> usize {
    if keys.len() <= 1 {
        return 0;
    }
    let before = keys.len();
    let mut i = 1;
    while i < keys.len() {
        if same(&keys[i - 1], &keys[i]) {
            keys.remove(i);
        } else {
            i += 1;
        }
    }
    before - keys.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BoneData, BonePose, SkeletonData};
    use crate::runtime::SkeletonInstance;
    use crate::srb::{decode_srb, encode_srb};

    // 独立 X/Y 分离轨道应允许不同时间点与不同缓动曲线，并无损往返 SRB
    #[test]
    fn separate_xy_tracks_evaluate_independently_and_roundtrip_srb() {
        let mut bt = BoneTrack {
            bone_index: 0,
            translate_x: vec![
                KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Linear },
                KeyframeF32 { time: 1.0, value: 100.0, curve: Curve::Linear },
            ],
            translate_y: vec![
                KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step },
                KeyframeF32 { time: 0.5, value: 80.0, curve: Curve::Linear },
                KeyframeF32 { time: 1.0, value: 0.0, curve: Curve::Linear },
            ],
            ..Default::default()
        };
        let mut skel = SkeletonData {
            name: "xy_test".into(),
            bones: vec![BoneData {
                name: "root".into(),
                parent: None,
                length: 40.0,
                inherit: Default::default(),
                setup: BonePose::default(),
                control: None,
            }],
            slots: Vec::new(),
            animations: vec![Animation {
                name: "jump".into(),
                duration: 1.0,
                bone_tracks: vec![bt.clone()],
                ..Default::default()
            }],
            skins: Vec::new(),
            constraints: Vec::new(),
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
        let _ = crate::compile_skeleton(&mut skel);
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_animation(&skel, Some(0), false);
        inst.evaluate_at(&skel, 0.25);
        assert!((inst.local_poses[0].x - 25.0).abs() < 1e-3);
        assert!(inst.local_poses[0].y.abs() < 1e-3);

        inst.evaluate_at(&skel, 0.75);
        assert!((inst.local_poses[0].x - 75.0).abs() < 1e-3);
        assert!((inst.local_poses[0].y - 40.0).abs() < 1e-3);

        // SRB 往返应保持分离轴完整
        let bytes = encode_srb(&skel).expect("encode srb");
        let decoded = decode_srb(&bytes).expect("decode srb");
        assert_eq!(decoded.animations[0].bone_tracks[0].translate_x.len(), 2);
        assert_eq!(decoded.animations[0].bone_tracks[0].translate_y.len(), 3);

        // 合并再拆分不丢失关键时间点
        bt.combine_translate();
        assert!(!bt.has_separate_translate());
        assert_eq!(bt.translate.len(), 3);
        bt.separate_translate();
        assert!(bt.has_separate_translate());
        assert_eq!(bt.translate_x.len(), 3);
    }

    // 冗余关键帧清理应移除共线中间帧但保留拐点
    #[test]
    fn clean_up_removes_redundant_collinear_keys_and_preserves_corners() {
        let mut anim = Animation {
            name: "clean".into(),
            duration: 1.0,
            bone_tracks: vec![BoneTrack {
                bone_index: 0,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.25, value: 25.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.5, value: 50.0, curve: Curve::Linear },
                    KeyframeF32 { time: 1.0, value: 100.0, curve: Curve::Linear },
                ],
                translate_x: vec![
                    KeyframeF32 { time: 0.0, value: 10.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.5, value: 10.0, curve: Curve::Linear },
                    KeyframeF32 { time: 1.0, value: 10.0, curve: Curve::Linear },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let removed = anim.clean_up_redundant_keys(1e-3);
        assert_eq!(removed, 4);
        assert_eq!(anim.bone_tracks[0].rotate.len(), 2);
        assert_eq!(anim.bone_tracks[0].translate_x.len(), 1);
    }
}
