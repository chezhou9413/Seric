// 逐实例骨骼比例微调与插槽局部变换：支持单套标准骨架在运行时按身高、肢长与附件尺寸自适应

use crate::math::Affine2D;
use crate::model::{BonePose, SkeletonData};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn default_one() -> f32 {
    1.0
}

fn default_vec2_one() -> [f32; 2] {
    [1.0, 1.0]
}

// 单根骨骼的逐实例比例参数（在动画采样之后、世界约束之前叠加，保留原有动画与镜像）
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoneProportion {
    // 局部装配位移偏移 [dx, dy]（像素，叠加在骨骼局部坐标上）
    #[serde(default)]
    pub offset: [f32; 2],
    // 局部旋转偏移（度，叠加在动画旋转上）
    #[serde(default)]
    pub rotation: f32,
    // 局部缩放倍率 [sx, sy]（与动画缩放相乘，保留镜像符号与挤压拉伸动画）
    #[serde(default = "default_vec2_one")]
    pub scale: [f32; 2],
    // 有效骨长倍率（>0，同步作用于 IK/物理/路径约束及直属子骨沿父轴的装配起点）
    #[serde(default = "default_one")]
    pub length_scale: f32,
    // 动画位移增量倍率 [mx, my]（按体型缩放动画相对装配姿态的位移幅度，如步幅与重心起伏）
    #[serde(default = "default_vec2_one")]
    pub motion_scale: [f32; 2],
}

impl Default for BoneProportion {
    fn default() -> Self {
        Self {
            offset: [0.0, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
            length_scale: 1.0,
            motion_scale: [1.0, 1.0],
        }
    }
}

impl BoneProportion {
    // 校验所有参数为有限实数且骨长倍率为正
    pub fn validate(&self) -> Result<(), &'static str> {
        let finite = self.offset.iter().all(|v| v.is_finite())
            && self.rotation.is_finite()
            && self.scale.iter().all(|v| v.is_finite())
            && self.length_scale.is_finite()
            && self.motion_scale.iter().all(|v| v.is_finite());
        if !finite {
            return Err("骨骼比例参数包含无效数值");
        }
        if self.length_scale <= 0.0 {
            return Err("骨骼长度倍率必须大于 0");
        }
        Ok(())
    }

    // 判断是否为无偏移、无缩放的单位配置
    pub fn is_identity(&self) -> bool {
        self.offset == [0.0, 0.0]
            && self.rotation == 0.0
            && self.scale == [1.0, 1.0]
            && self.length_scale == 1.0
            && self.motion_scale == [1.0, 1.0]
    }
}

// 单个插槽的局部附件变换覆盖（仅作用于该插槽绘制、挂点与碰撞，不影响骨骼层级与子骨骼）
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlotTransform {
    // 相对所属骨骼关节的局部偏移 [dx, dy]（像素）
    #[serde(default)]
    pub offset: [f32; 2],
    // 附加局部旋转（度）
    #[serde(default)]
    pub rotation: f32,
    // 附加局部缩放 [sx, sy]
    #[serde(default = "default_vec2_one")]
    pub scale: [f32; 2],
}

impl Default for SlotTransform {
    fn default() -> Self {
        Self {
            offset: [0.0, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }
}

impl SlotTransform {
    // 校验偏移、旋转与缩放均为有限实数
    pub fn validate(&self) -> Result<(), &'static str> {
        let finite = self.offset.iter().all(|v| v.is_finite())
            && self.rotation.is_finite()
            && self.scale.iter().all(|v| v.is_finite());
        if !finite {
            return Err("插槽变换参数包含无效数值");
        }
        Ok(())
    }

    // 判断是否为单位变换
    pub fn is_identity(&self) -> bool {
        self.offset == [0.0, 0.0] && self.rotation == 0.0 && self.scale == [1.0, 1.0]
    }

    // 转换为骨骼局部空间中的仿射矩阵
    pub fn to_affine(self) -> Affine2D {
        Affine2D::from_trs(
            self.offset[0],
            self.offset[1],
            self.rotation,
            self.scale[0],
            self.scale[1],
        )
    }
}

// 单个实例持有的整体缩放、骨骼比例和插槽局部变换集合
#[derive(Clone, Default, Debug)]
pub struct RigProportions {
    pub root_scale: Option<[f32; 2]>,
    pub bones: BTreeMap<usize, BoneProportion>,
    pub slots: BTreeMap<usize, SlotTransform>,
}

impl RigProportions {
    // 是否存在影响骨骼局部姿态的比例覆盖（供跨帧混合快照按需启用）
    pub fn has_pose_overrides(&self) -> bool {
        self.root_scale.is_some() || !self.bones.is_empty()
    }

    // 是否完全为空
    pub fn is_empty(&self) -> bool {
        self.root_scale.is_none() && self.bones.is_empty() && self.slots.is_empty()
    }

    // 读取单根骨骼的长度倍率（未配置返回 1.0）
    pub fn bone_length_scale(&self, bone: usize) -> f32 {
        self.bones.get(&bone).map_or(1.0, |p| p.length_scale)
    }

    // 读取单个插槽的局部变换（未配置返回 None）
    pub fn slot_transform(&self, slot: usize) -> Option<SlotTransform> {
        self.slots.get(&slot).copied()
    }

    // 清空所有整体缩放、骨骼比例和插槽变换
    pub fn clear(&mut self) {
        self.root_scale = None;
        self.bones.clear();
        self.slots.clear();
    }

    // 将比例微调叠加到当前帧局部姿态上（按父骨长度同步推进直属子骨沿轴起点，保留原有动画与镜像）
    pub(crate) fn apply_to_poses(&self, data: &SkeletonData, local_poses: &mut [BonePose]) {
        if !self.has_pose_overrides() {
            return;
        }
        for (i, pose) in local_poses.iter_mut().enumerate() {
            let Some(bone) = data.bones.get(i) else {
                continue;
            };
            let parent_len_scale = bone
                .parent
                .filter(|&p| data.bones.get(p).is_some_and(|pb| pb.length > 1e-4))
                .map_or(1.0, |p| self.bone_length_scale(p));
            let prop = self.bones.get(&i).copied();
            let root_scale = if bone.parent.is_none() {
                self.root_scale
            } else {
                None
            };
            if parent_len_scale == 1.0 && prop.is_none() && root_scale.is_none() {
                continue;
            }
            let setup = bone.setup;
            let anim_dx = pose.x - setup.x;
            let anim_dy = pose.y - setup.y;
            let prop = prop.unwrap_or_default();
            pose.x = setup.x * parent_len_scale + anim_dx * prop.motion_scale[0] + prop.offset[0];
            pose.y = setup.y + anim_dy * prop.motion_scale[1] + prop.offset[1];
            pose.rotation += prop.rotation;
            pose.scale_x *= prop.scale[0];
            pose.scale_y *= prop.scale[1];
            if let Some([rx, ry]) = root_scale {
                pose.x *= rx;
                pose.y *= ry;
                pose.scale_x *= rx;
                pose.scale_y *= ry;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Animation, Attachment, BlendMode, BoneData, BoneTrack, Constraint, Curve, IkConstraint,
        KeyframeVec2, PointAttachment, RegionAttachment, SkeletonData, SlotData,
    };
    use crate::render::build_render_data;
    use crate::{Color, SkeletonInstance, Vec2};

    fn make_ik_test_skeleton() -> SkeletonData {
        let mut skel = SkeletonData {
            name: "rig".into(),
            bones: vec![
                BoneData { name: "root".into(), parent: None, length: 0.0, setup: BonePose::default(), inherit: Default::default(), control: Default::default() },
                BoneData { name: "hips".into(), parent: Some(0), length: 0.0, setup: BonePose { x: 0.0, y: 100.0, ..Default::default() }, inherit: Default::default(), control: Default::default() },
                BoneData { name: "thigh".into(), parent: Some(1), length: 40.0, setup: BonePose { x: 0.0, y: 0.0, rotation: -90.0, ..Default::default() }, inherit: Default::default(), control: Default::default() },
                BoneData { name: "calf".into(), parent: Some(2), length: 40.0, setup: BonePose { x: 40.0, y: 0.0, rotation: 0.0, ..Default::default() }, inherit: Default::default(), control: Default::default() },
                BoneData { name: "foot_ik".into(), parent: Some(0), length: 0.0, setup: BonePose { x: 10.0, y: 20.0, ..Default::default() }, inherit: Default::default(), control: Default::default() },
            ],
            slots: vec![
                SlotData {
                    name: "body".into(),
                    bone_index: 1,
                    color: Color::WHITE,
                    dark_color: Color::BLACK_ZERO,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    attachment: Some(Attachment::Region(RegionAttachment {
                        name: "body".into(),
                        texture_id: 0,
                        x: 0.0,
                        y: 0.0,
                        rotation: 0.0,
                        width: 20.0,
                        height: 20.0,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        color: Color::WHITE,
                        sequence: None,
                    })),
                    extra_attachments: Vec::new(),
                },
                SlotData {
                    name: "socket".into(),
                    bone_index: 1,
                    color: Color::WHITE,
                    dark_color: Color::BLACK_ZERO,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    attachment: Some(Attachment::Point(PointAttachment {
                        name: "socket".into(),
                        x: 0.0,
                        y: 10.0,
                        rotation: 0.0,
                        color: Color::WHITE,
                    })),
                    extra_attachments: Vec::new(),
                },
            ],
            skins: Vec::new(),
            animations: vec![
                Animation {
                    name: "Idle".into(),
                    duration: 1.0,
                    bone_tracks: vec![BoneTrack {
                        bone_index: 1,
                        translate: vec![
                            KeyframeVec2 { time: 0.0, x: 0.0, y: 10.0, curve: Curve::Linear },
                            KeyframeVec2 { time: 1.0, x: 0.0, y: 10.0, curve: Curve::Linear },
                        ],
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
                },
                Animation {
                    name: "Walk".into(),
                    duration: 1.0,
                    bone_tracks: vec![BoneTrack {
                        bone_index: 1,
                        translate: vec![
                            KeyframeVec2 { time: 0.0, x: 0.0, y: 10.0, curve: Curve::Linear },
                            KeyframeVec2 { time: 1.0, x: 0.0, y: 10.0, curve: Curve::Linear },
                        ],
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
                },
            ],
            constraints: vec![Constraint::Ik(IkConstraint {
                name: "leg_ik".into(),
                bones: vec![2, 3],
                target_bone: 4,
                mix: 1.0,
                softness: 0.0,
                bend_positive: false,
                compress: false,
                stretch: false,
                uniform: false,
                enabled: true,
            })],
            textures: Vec::new(),
            update_order: vec![0, 1, 2, 3, 4],
            topology_revision: 1,
            hierarchy_groups: Vec::new(),
            draw_order_groups: Vec::new(),
            audio_tracks: Vec::new(),
            blend_pads: Vec::new(),
            state_machine: None,
            control_pins: Vec::new(),
            auto_mesh_settings: Default::default(),
        };
        crate::compile_skeleton(&mut skel).unwrap();
        skel
    }

    #[test]
    fn length_scale_updates_child_origin_and_ik_without_crossfade_double_apply() {
        let skel = make_ik_test_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        // 延长大腿与小腿 1.5 倍，并上调骨盆、放大动画起伏幅度
        inst.set_bone_proportion(
            1,
            Some(BoneProportion {
                offset: [0.0, 20.0],
                motion_scale: [1.0, 1.5],
                scale: [1.2, 1.2],
                ..Default::default()
            }),
        )
        .unwrap();
        inst.set_bone_proportion(2, Some(BoneProportion { length_scale: 1.5, ..Default::default() }))
            .unwrap();
        inst.set_bone_proportion(3, Some(BoneProportion { length_scale: 1.5, ..Default::default() }))
            .unwrap();
        inst.evaluate_at(&skel, 0.0);

        // 骨盆应为 setup(100) + anim(10)*1.5 + offset(20) = 135
        assert!((inst.local_poses[1].y - 135.0).abs() < 1e-3);
        // 小腿局部起点应随父骨 length_scale(1.5) 移至 40*1.5 = 60
        assert!((inst.local_poses[3].x - 60.0).abs() < 1e-3);
        // 双骨 IK 使用延长后的有效骨长，脚端应精准到达目标点
        let foot_tip = inst.world_transforms[3].transform_point(Vec2::new(60.0, 0.0));
        let target = Vec2::new(inst.world_transforms[4].tx, inst.world_transforms[4].ty);
        assert!(
            (foot_tip.x - target.x).hypot(foot_tip.y - target.y) < 0.1,
            "延长骨长后 IK 末端应命中目标: tip={foot_tip:?}, target={target:?}"
        );

        // 带混合时长切换同名位移的动画时，缩放与偏移不得被重复叠加
        inst.set_track(&skel, 0, Some(1), true, 1.0, 0.4);
        inst.update(&skel, 0.2);
        assert!(
            (inst.local_poses[1].y - 135.0).abs() < 1e-2,
            "跨动作过渡期间位移偏移不得重复叠加: {}",
            inst.local_poses[1].y
        );
        assert!(
            (inst.local_poses[1].scale_x - 1.2).abs() < 1e-3,
            "跨动作过渡期间局部缩放不得重复相乘: {}",
            inst.local_poses[1].scale_x
        );
    }

    #[test]
    fn root_scale_preserves_horizontal_flip_and_slot_transform_isolates_children() {
        let skel = make_ik_test_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_root_scale(Some([0.8, 0.8])).unwrap();
        inst.state_machine_rt.facing_x = Some(-1);
        inst.evaluate_at(&skel, 0.0);
        assert!((inst.local_poses[0].scale_x + 0.8).abs() < 1e-4);
        assert!((inst.local_poses[0].scale_y - 0.8).abs() < 1e-4);

        // 独立调整插槽局部变换不得改变子骨世界坐标
        let thigh_before = inst.world_transforms[2];
        inst.set_slot_transform(
            0,
            Some(SlotTransform {
                offset: [15.0, 25.0],
                rotation: 0.0,
                scale: [2.0, 2.0],
            }),
        )
        .unwrap();
        inst.set_slot_transform(
            1,
            Some(SlotTransform {
                offset: [0.0, 5.0],
                rotation: 0.0,
                scale: [1.0, 2.0],
            }),
        )
        .unwrap();
        inst.evaluate_at(&skel, 0.0);
        assert_eq!(inst.world_transforms[2], thigh_before);

        build_render_data(&skel, &mut inst);
        assert_eq!(inst.indices.len(), 6);
        let min_y = inst.vertices.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
        let max_y = inst.vertices.iter().map(|v| v.y).fold(f32::NEG_INFINITY, f32::max);
        // 原区域高 20，插槽缩放 2.0 再乘根缩放 0.8 -> 世界高度 32
        assert!(((max_y - min_y) - 32.0).abs() < 1e-2, "slot height={}", max_y - min_y);
        let (pt, _) = inst.evaluate_point_world(&skel, 1).unwrap();
        // 相对 hips(0, 110*0.8=88) 在插槽局部 offset(0,5) + pt(0,10)*scale_y(2) = +25，再乘根缩放 0.8 -> +20
        assert!((pt.y - (88.0 + 20.0)).abs() < 1e-2, "挂点 y={}", pt.y);
    }
}
