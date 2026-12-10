// 跨骨架动作重定向引擎：支持中英语义角色自动映射、身高比例位移补偿与缓动曲线完整保留

use crate::math::Vec2;
use crate::model::{
    Animation, BoneTrack, Constraint, KeyframeF32, KeyframeVec2, SkeletonData,
};
use crate::runtime::compute_setup_worlds;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// 人形与常见角色骨骼语义角色分类
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoneRole {
    Root,
    Hips,
    Spine,
    Chest,
    Neck,
    Head,
    ShoulderL,
    UpperArmL,
    ForearmL,
    HandL,
    ShoulderR,
    UpperArmR,
    ForearmR,
    HandR,
    ThighL,
    CalfL,
    FootL,
    ThighR,
    CalfR,
    FootR,
    WeaponL,
    WeaponR,
    Tail,
}

impl BoneRole {
    pub fn label(self, zh: bool) -> &'static str {
        if zh {
            match self {
                Self::Root => "根骨",
                Self::Hips => "骨盆/躯干",
                Self::Spine => "脊柱/腰",
                Self::Chest => "胸腔",
                Self::Neck => "脖颈",
                Self::Head => "头部",
                Self::ShoulderL => "左肩",
                Self::UpperArmL => "左大臂",
                Self::ForearmL => "左小臂",
                Self::HandL => "左手",
                Self::ShoulderR => "右肩",
                Self::UpperArmR => "右大臂",
                Self::ForearmR => "右小臂",
                Self::HandR => "右手",
                Self::ThighL => "左大腿",
                Self::CalfL => "左小腿",
                Self::FootL => "左脚",
                Self::ThighR => "右大腿",
                Self::CalfR => "右小腿",
                Self::FootR => "右脚",
                Self::WeaponL => "左武器",
                Self::WeaponR => "右武器",
                Self::Tail => "尾/飘带",
            }
        } else {
            match self {
                Self::Root => "Root",
                Self::Hips => "Hips",
                Self::Spine => "Spine",
                Self::Chest => "Chest",
                Self::Neck => "Neck",
                Self::Head => "Head",
                Self::ShoulderL => "Shoulder L",
                Self::UpperArmL => "UpperArm L",
                Self::ForearmL => "Forearm L",
                Self::HandL => "Hand L",
                Self::ShoulderR => "Shoulder R",
                Self::UpperArmR => "UpperArm R",
                Self::ForearmR => "Forearm R",
                Self::HandR => "Hand R",
                Self::ThighL => "Thigh L",
                Self::CalfL => "Calf L",
                Self::FootL => "Foot L",
                Self::ThighR => "Thigh R",
                Self::CalfR => "Calf R",
                Self::FootR => "Foot R",
                Self::WeaponL => "Weapon L",
                Self::WeaponR => "Weapon R",
                Self::Tail => "Tail/Cape",
            }
        }
    }
}

// 一对源骨骼到目标骨骼的重定向映射条目
#[derive(Debug, Clone)]
pub struct RetargetBonePair {
    pub src_bone: usize,
    pub dst_bone: usize,
    pub role: Option<BoneRole>,
    pub flip_rotation: bool,
}

// 动作重定向参数选项
#[derive(Debug, Clone)]
pub struct RetargetOptions {
    // 按目标/源身高比例缩放根骨与骨盆位移动画，防止脚底漂浮或穿地
    pub scale_root_translation: bool,
    // 手动覆盖位移缩放倍率（None 则自动估算身高比例）
    pub custom_scale: Option<f32>,
    // 迁移缩放与斜切通道
    pub transfer_scale_shear: bool,
    // 同步拷贝时间轴事件帧
    pub copy_events: bool,
    // 重定向后新动画名称后缀（留空则沿用原名）
    pub name_suffix: String,
}

impl Default for RetargetOptions {
    fn default() -> Self {
        Self {
            scale_root_translation: true,
            custom_scale: None,
            transfer_scale_shear: true,
            copy_events: true,
            name_suffix: String::new(),
        }
    }
}

fn norm_bone_name(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-' | '.'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn detect_side(name: &str) -> i8 {
    let low = name.to_lowercase();
    let is_l = name.contains('左')
        || low.ends_with("_l")
        || low.ends_with("-l")
        || low.ends_with(".l")
        || low.starts_with("l_")
        || low.contains("left");
    let is_r = name.contains('右')
        || low.ends_with("_r")
        || low.ends_with("-r")
        || low.ends_with(".r")
        || low.starts_with("r_")
        || low.contains("right");
    if is_l && !is_r {
        -1
    } else if is_r && !is_l {
        1
    } else {
        0
    }
}

// 根据中英文骨骼名称推断标准语义角色
pub fn infer_bone_role(name: &str, is_root: bool) -> Option<BoneRole> {
    if is_root {
        return Some(BoneRole::Root);
    }
    let low = name.to_lowercase();
    let side = detect_side(name);
    if low == "root" || name == "根" || name == "根骨" {
        return Some(BoneRole::Root);
    }
    if low.contains("hip") || low.contains("pelvis") || name.contains("骨盆") || name.contains("髋") || name.contains("躯干") || low == "body" || low == "torso" {
        return Some(BoneRole::Hips);
    }
    if low.contains("chest") || low.contains("upperbody") || name.contains("胸") {
        return Some(BoneRole::Chest);
    }
    if low.contains("spine") || low.contains("waist") || name.contains("脊") || name.contains("腰") {
        return Some(BoneRole::Spine);
    }
    if low.contains("neck") || name.contains("颈") || name.contains("脖") {
        return Some(BoneRole::Neck);
    }
    if low.contains("head") || name.contains("头") {
        return Some(BoneRole::Head);
    }
    if low.contains("weapon") || low.contains("sword") || low.contains("blade") || name.contains("剑") || name.contains("刀") || name.contains("武器") {
        return Some(if side < 0 { BoneRole::WeaponL } else { BoneRole::WeaponR });
    }
    if low.contains("tail") || low.contains("cape") || low.contains("cloak") || name.contains("尾") || name.contains("披风") {
        return Some(BoneRole::Tail);
    }
    if low.contains("shoulder") || low.contains("clavicle") || name.contains("肩") {
        return Some(if side > 0 { BoneRole::ShoulderR } else { BoneRole::ShoulderL });
    }
    if low.contains("forearm") || low.contains("lowerarm") || low.contains("elbow") || name.contains("小臂") || name.contains("前臂") {
        return Some(if side > 0 { BoneRole::ForearmR } else { BoneRole::ForearmL });
    }
    if low.contains("hand") || low.contains("wrist") || name.contains("手") {
        return Some(if side > 0 { BoneRole::HandR } else { BoneRole::HandL });
    }
    if low.contains("arm") || name.contains("臂") || name.contains("胳膊") {
        return Some(if side > 0 { BoneRole::UpperArmR } else { BoneRole::UpperArmL });
    }
    if low.contains("calf") || low.contains("shin") || low.contains("lowerleg") || low.contains("knee") || name.contains("小腿") {
        return Some(if side > 0 { BoneRole::CalfR } else { BoneRole::CalfL });
    }
    if low.contains("foot") || low.contains("ankle") || name.contains("脚") || name.contains("足") {
        return Some(if side > 0 { BoneRole::FootR } else { BoneRole::FootL });
    }
    if low.contains("thigh") || low.contains("leg") || name.contains("大腿") || name.contains("腿") {
        return Some(if side > 0 { BoneRole::ThighR } else { BoneRole::ThighL });
    }
    None
}

// 自动构建源骨架到目标骨架的骨骼映射（精确同名 -> 规范化同名 -> 语义角色匹配）
pub fn auto_map_retarget_bones(src: &SkeletonData, dst: &SkeletonData) -> Vec<RetargetBonePair> {
    let mut exact = HashMap::<&str, Vec<usize>>::new();
    let mut normalized = HashMap::<String, Vec<usize>>::new();
    let mut roles = HashMap::<BoneRole, Vec<usize>>::new();
    let mut dst_roles = vec![None; dst.bones.len()];
    //倒序入栈，使同名或同角色候选仍按骨架中的先后次序分配。
    for (i, bone) in dst.bones.iter().enumerate().rev() {
        exact.entry(&bone.name).or_default().push(i);
        normalized.entry(norm_bone_name(&bone.name)).or_default().push(i);
        dst_roles[i] = infer_bone_role(&bone.name, i == 0 && bone.parent.is_none());
        if let Some(role) = dst_roles[i] {
            roles.entry(role).or_default().push(i);
        }
    }

    let mut pairs = Vec::new();
    let mut used = vec![false; dst.bones.len()];
    for (si, bone) in src.bones.iter().enumerate() {
        let role = infer_bone_role(&bone.name, si == 0 && bone.parent.is_none());
        let choose = |candidates: Option<&mut Vec<usize>>| {
            let candidates = candidates?;
            while let Some(i) = candidates.pop() {
                if !used[i] { return Some(i); }
            }
            None
        };
        let matched = choose(exact.get_mut(bone.name.as_str()))
            .or_else(|| choose(normalized.get_mut(&norm_bone_name(&bone.name))))
            .or_else(|| choose(roles.get_mut(&role?)));
        if let Some(di) = matched {
            used[di] = true;
            pairs.push(RetargetBonePair {
                src_bone: si,
                dst_bone: di,
                role: role.or(dst_roles[di]),
                flip_rotation: false,
            });
        }
    }
    pairs
}

// 估算目标骨架与源骨架的身高/肢长比例，用于位移补偿
pub fn estimate_height_ratio(
    src: &SkeletonData,
    dst: &SkeletonData,
    _pairs: &[RetargetBonePair],
) -> f32 {
    let span = |skel: &SkeletonData| -> f32 {
        if skel.bones.is_empty() {
            return 1.0;
        }
        let worlds = compute_setup_worlds(&skel.bones);
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (i, tf) in worlds.iter().enumerate() {
            let p0 = tf.transform_point(Vec2::ZERO);
            let len = skel.bones.get(i).map_or(0.0, |b| b.length);
            let p1 = tf.transform_point(Vec2::new(len, 0.0));
            min_y = min_y.min(p0.y).min(p1.y);
            max_y = max_y.max(p0.y).max(p1.y);
        }
        let h = (max_y - min_y).abs();
        if h > 10.0 { h } else { 100.0 }
    };
    let s_h = span(src);
    let d_h = span(dst);
    (d_h / s_h).clamp(0.15, 6.0)
}

// 将源骨架中的一条动画重定向到目标骨架，保留原有缓动曲线与事件帧
pub fn retarget_animation(
    src: &SkeletonData,
    src_anim_idx: usize,
    dst: &SkeletonData,
    pairs: &[RetargetBonePair],
    opts: &RetargetOptions,
) -> Option<Animation> {
    let src_anim = src.animations.get(src_anim_idx)?;
    let ratio = opts
        .custom_scale
        .unwrap_or_else(|| estimate_height_ratio(src, dst, pairs));

    let mut source_tracks = vec![None; src.bones.len()];
    for track in &src_anim.bone_tracks {
        if let Some(entry) = source_tracks.get_mut(track.bone_index) {
            entry.get_or_insert(track);
        }
    }
    let mut bone_tracks = Vec::new();
    for pair in pairs {
        let Some(Some(src_track)) = source_tracks.get(pair.src_bone) else { continue };
        let (Some(sb), Some(db)) = (src.bones.get(pair.src_bone), dst.bones.get(pair.dst_bone)) else {
            continue;
        };

        let is_ik_or_locator = (sb.length <= 1e-4 && db.length <= 1e-4)
            || src
                .constraints
                .iter()
                .any(|c| matches!(c, Constraint::Ik(ik) if ik.target_bone == pair.src_bone))
            || dst
                .constraints
                .iter()
                .any(|c| matches!(c, Constraint::Ik(ik) if ik.target_bone == pair.dst_bone));
        let is_root_like = matches!(pair.role, Some(BoneRole::Root | BoneRole::Hips))
            || db.parent.is_none()
            || is_ik_or_locator;
        let t_scale = if opts.scale_root_translation && is_root_like {
            ratio
        } else if opts.scale_root_translation {
            let sl = sb.length.max(10.0);
            let dl = db.length.max(10.0);
            (dl / sl).clamp(0.25, 4.0)
        } else {
            1.0
        };
        let rot_sign = if pair.flip_rotation { -1.0 } else { 1.0 };

        let translate: Vec<KeyframeVec2> = src_track
            .translate
            .iter()
            .map(|k| KeyframeVec2 {
                time: k.time,
                x: k.x * t_scale,
                y: k.y * t_scale,
                curve: k.curve,
            })
            .collect();

        let translate_x: Vec<KeyframeF32> = src_track
            .translate_x
            .iter()
            .map(|k| KeyframeF32 {
                time: k.time,
                value: k.value * t_scale,
                curve: k.curve,
            })
            .collect();

        let translate_y: Vec<KeyframeF32> = src_track
            .translate_y
            .iter()
            .map(|k| KeyframeF32 {
                time: k.time,
                value: k.value * t_scale,
                curve: k.curve,
            })
            .collect();

        let rotate: Vec<KeyframeF32> = src_track
            .rotate
            .iter()
            .map(|k| KeyframeF32 {
                time: k.time,
                value: k.value * rot_sign,
                curve: k.curve,
            })
            .collect();

        let (scale, scale_x, scale_y, shear, shear_x, shear_y) = if opts.transfer_scale_shear {
            (
                src_track.scale.clone(),
                src_track.scale_x.clone(),
                src_track.scale_y.clone(),
                src_track
                    .shear
                    .iter()
                    .map(|k| KeyframeVec2 {
                        time: k.time,
                        x: k.x * rot_sign,
                        y: k.y * rot_sign,
                        curve: k.curve,
                    })
                    .collect(),
                src_track
                    .shear_x
                    .iter()
                    .map(|k| KeyframeF32 {
                        time: k.time,
                        value: k.value * rot_sign,
                        curve: k.curve,
                    })
                    .collect(),
                src_track
                    .shear_y
                    .iter()
                    .map(|k| KeyframeF32 {
                        time: k.time,
                        value: k.value * rot_sign,
                        curve: k.curve,
                    })
                    .collect(),
            )
        } else {
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new())
        };

        if !translate.is_empty()
            || !translate_x.is_empty()
            || !translate_y.is_empty()
            || !rotate.is_empty()
            || !scale.is_empty()
            || !scale_x.is_empty()
            || !scale_y.is_empty()
            || !shear.is_empty()
            || !shear_x.is_empty()
            || !shear_y.is_empty()
        {
            bone_tracks.push(BoneTrack {
                bone_index: pair.dst_bone,
                translate,
                translate_x,
                translate_y,
                rotate,
                scale,
                scale_x,
                scale_y,
                shear,
                shear_x,
                shear_y,
            });
        }
    }

    let name = if opts.name_suffix.trim().is_empty() {
        src_anim.name.clone()
    } else {
        format!("{}{}", src_anim.name, opts.name_suffix)
    };

    Some(Animation {
        name,
        duration: src_anim.duration,
        bone_tracks,
        slot_tracks: Vec::new(),
        deform_tracks: Vec::new(),
        ik_tracks: Vec::new(),
        transform_tracks: Vec::new(),
        path_tracks: Vec::new(),
        physics_tracks: Vec::new(),
        particle_tracks: Vec::new(),
        trail_tracks: Vec::new(),
        blend_pad_tracks: Vec::new(),
        draw_order: Vec::new(),
        events: if opts.copy_events {
            src_anim.events.clone()
        } else {
            Vec::new()
        },
    })
}

// 运行时手动骨骼映射覆盖条目
#[derive(Debug, Clone, Copy)]
pub struct RetargetBoneOverride {
    pub src_bone: usize,
    pub dst_bone: usize,
    pub flip_rotation: bool,
}

// 运行时批量动作重定向配置
#[derive(Debug, Clone)]
pub struct RetargetBatchOptions {
    // 仅重定向指定的源动画索引；为空时重定向源骨架全部动画
    pub animation_indices: Vec<usize>,
    // 是否在手动映射之外启用自动骨骼映射补全
    pub auto_map: bool,
    // 手动骨骼映射覆盖（优先级高于自动映射）
    pub bone_overrides: Vec<RetargetBoneOverride>,
    // 目标已存在同名动画时是否覆盖（false 保留目标原动画并跳过）
    pub overwrite: bool,
    // 单条动画重定向选项
    pub options: RetargetOptions,
}

impl Default for RetargetBatchOptions {
    fn default() -> Self {
        Self {
            animation_indices: Vec::new(),
            auto_map: true,
            bone_overrides: Vec::new(),
            overwrite: false,
            options: RetargetOptions::default(),
        }
    }
}

// 合并手动覆盖与自动映射，生成最终重定向骨骼配对表
pub fn resolve_retarget_pairs(
    src: &SkeletonData,
    dst: &SkeletonData,
    auto_map: bool,
    overrides: &[RetargetBoneOverride],
) -> Result<Vec<RetargetBonePair>, String> {
    let mut pairs = Vec::new();
    let mut used_src = vec![false; src.bones.len()];
    let mut used_dst = vec![false; dst.bones.len()];

    for ov in overrides {
        if ov.src_bone >= src.bones.len() {
            return Err(format!("源骨骼索引越界: {}", ov.src_bone));
        }
        if ov.dst_bone >= dst.bones.len() {
            return Err(format!("目标骨骼索引越界: {}", ov.dst_bone));
        }
        if used_src[ov.src_bone] || used_dst[ov.dst_bone] {
            return Err("手动骨骼映射存在重复的源骨骼或目标骨骼".into());
        }
        used_src[ov.src_bone] = true;
        used_dst[ov.dst_bone] = true;
        let sb = &src.bones[ov.src_bone];
        let db = &dst.bones[ov.dst_bone];
        let role = infer_bone_role(&sb.name, ov.src_bone == 0 && sb.parent.is_none())
            .or_else(|| infer_bone_role(&db.name, ov.dst_bone == 0 && db.parent.is_none()));
        pairs.push(RetargetBonePair {
            src_bone: ov.src_bone,
            dst_bone: ov.dst_bone,
            role,
            flip_rotation: ov.flip_rotation,
        });
    }

    if auto_map {
        for pair in auto_map_retarget_bones(src, dst) {
            if !used_src[pair.src_bone] && !used_dst[pair.dst_bone] {
                used_src[pair.src_bone] = true;
                used_dst[pair.dst_bone] = true;
                pairs.push(pair);
            }
        }
    }

    if pairs.is_empty() {
        return Err("源骨架与目标骨架没有可映射的骨骼".into());
    }
    Ok(pairs)
}

// 将源骨架动画批量重定向并合并至目标骨架副本，原骨架保持只读共享安全；返回新骨架及写入动画数
pub fn retarget_skeleton_animations(
    src: &SkeletonData,
    dst: &SkeletonData,
    batch: &RetargetBatchOptions,
) -> Result<(SkeletonData, usize), String> {
    if let Some(scale) = batch.options.custom_scale
        && (!scale.is_finite() || scale <= 0.0)
    {
        return Err("自定义位移缩放倍率必须为正有限实数".into());
    }
    let pairs = resolve_retarget_pairs(src, dst, batch.auto_map, &batch.bone_overrides)?;
    let anim_indices: Vec<usize> = if batch.animation_indices.is_empty() {
        (0..src.animations.len()).collect()
    } else {
        for &ai in &batch.animation_indices {
            if ai >= src.animations.len() {
                return Err(format!("源动画索引越界: {ai}"));
            }
        }
        batch.animation_indices.clone()
    };

    let mut merged = dst.clone();
    let mut applied = 0usize;
    for ai in anim_indices {
        let Some(anim) = retarget_animation(src, ai, dst, &pairs, &batch.options) else {
            continue;
        };
        if let Some(existing) = merged.animations.iter().position(|a| a.name == anim.name) {
            if batch.overwrite {
                merged.animations[existing] = anim;
                applied += 1;
            }
        } else {
            merged.animations.push(anim);
            applied += 1;
        }
    }
    Ok((merged, applied))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::create_demo_skeleton;

    #[test]
    fn retarget_maps_bilingual_bones_and_scales_root_motion() {
        let src = create_demo_skeleton();
        let mut dst = create_demo_skeleton();
        // 将目标骨架尺寸放大 1.5 倍并修改命名测试语义映射
        for b in &mut dst.bones {
            b.length *= 1.5;
            b.setup.x *= 1.5;
            b.setup.y *= 1.5;
        }
        if let Some(head) = dst.bones.iter_mut().find(|b| b.name.contains("头")) {
            head.name = "Head_Main".to_string();
        }
        let pairs = auto_map_retarget_bones(&src, &dst);
        assert!(pairs.len() >= 3, "应自动匹配多根骨骼");
        let ratio = estimate_height_ratio(&src, &dst, &pairs);
        assert!((ratio - 1.5).abs() < 0.25, "身高比例应接近 1.5，实际 {ratio}");
        let anim = retarget_animation(&src, 0, &dst, &pairs, &RetargetOptions::default()).unwrap();
        assert!(!anim.bone_tracks.is_empty());
    }

    #[test]
    fn batch_retarget_respects_overwrite_and_scales_zero_length_ik_targets() {
        let mut src = create_demo_skeleton();
        let mut dst = create_demo_skeleton();
        for b in &mut dst.bones {
            b.length *= 2.0;
            b.setup.x *= 2.0;
            b.setup.y *= 2.0;
        }
        // 在源骨架新增一根零长度 IK 目标骨与一条独有动画
        let ik_idx = src.bones.len();
        src.bones.push(crate::BoneData {
            name: "foot_ik_l".into(),
            parent: Some(0),
            length: 0.0,
            setup: crate::BonePose::default(),
            inherit: Default::default(),
            control: Default::default(),
        });
        dst.bones.push(crate::BoneData {
            name: "foot_ik_l".into(),
            parent: Some(0),
            length: 0.0,
            setup: crate::BonePose::default(),
            inherit: Default::default(),
            control: Default::default(),
        });
        src.animations.push(Animation {
            name: "SharedRun".into(),
            duration: 0.5,
            bone_tracks: vec![BoneTrack {
                bone_index: ik_idx,
                translate: vec![KeyframeVec2 {
                    time: 0.0,
                    x: 20.0,
                    y: 0.0,
                    curve: crate::Curve::Linear,
                }],
                ..Default::default()
            }],
            slot_tracks: Vec::new(),
            deform_tracks: Vec::new(),
            ik_tracks: Vec::new(),
            transform_tracks: Vec::new(),
            path_tracks: Vec::new(),
            physics_tracks: Vec::new(),
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
            draw_order: Vec::new(),
            events: Vec::new(),
        });

        // overwrite=false 保留目标原有同名动画，仅补齐缺失的 SharedRun
        let (merged, applied) =
            retarget_skeleton_animations(&src, &dst, &RetargetBatchOptions::default()).unwrap();
        assert_eq!(applied, 1);
        assert_eq!(merged.animations.len(), dst.animations.len() + 1);
        let run = merged.animations.iter().find(|a| a.name == "SharedRun").unwrap();
        let dx = run.bone_tracks[0].translate[0].x;
        assert!(
            (dx - 40.0).abs() < 4.0,
            "零长度 IK 目标位移应按约 2x 身高比缩放，实际 {dx}"
        );

        // overwrite=true 会替换目标已有同名动画
        let (overwritten, count) = retarget_skeleton_animations(
            &src,
            &dst,
            &RetargetBatchOptions {
                overwrite: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(count, src.animations.len());
        assert_eq!(overwritten.animations.len(), dst.animations.len() + 1);
    }
}
