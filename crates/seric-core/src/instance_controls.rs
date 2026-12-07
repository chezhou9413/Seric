use crate::{Color, Constraint, PhysicsOverride, SkeletonData, SkeletonInstance};
use serde::Deserialize;
use std::collections::BTreeMap;

//骨骼局部缩放和斜切可按通道覆盖，未传通道继续播放动画。
#[derive(Copy, Clone, Default, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoneChannels {
    pub scale: Option<[f32; 2]>,
    pub shear: Option<[f32; 2]>,
}

//每个角色独立保存宿主对姿态和约束的覆盖。
#[derive(Clone, Default, Debug)]
pub struct InstanceControls {
    bones: BTreeMap<usize, BoneChannels>,
    pub(crate) constraints: BTreeMap<usize, f32>,
    pub(crate) colors: BTreeMap<usize, Color>,
}

impl SkeletonInstance {
    //局部缩放为比例、斜切为角度，空通道归还动画。
    pub fn set_bone_channels(
        &mut self,
        bone: usize,
        value: BoneChannels,
    ) -> Result<(), &'static str> {
        if bone >= self.local_poses.len()
            || value
                .scale
                .into_iter()
                .chain(value.shear)
                .flatten()
                .any(|v| !v.is_finite())
        {
            return Err("骨骼或局部姿态值无效");
        }
        if value.scale.is_none() && value.shear.is_none() {
            self.controls.bones.remove(&bone);
        } else {
            self.controls.bones.insert(bone, value);
        }
        Ok(())
    }

    //覆盖单条约束的混合量，清空后继续跟随作者设置的轨道。
    pub fn set_constraint_mix(
        &mut self,
        data: &SkeletonData,
        index: usize,
        mix: Option<f32>,
    ) -> Result<(), &'static str> {
        if index >= data.constraints.len() || mix.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
            return Err("约束编号或混合量无效");
        }
        if let Some(weight) = mix {
            self.controls.constraints.insert(index, weight);
        } else {
            self.controls.constraints.remove(&index);
        }
        Ok(())
    }

    //逐插槽设置乘色，清除后恢复当前帧的原始颜色。
    pub fn set_slot_tint(&mut self, slot: usize, color: Option<Color>) -> Result<(), &'static str> {
        if slot >= self.slot_states.len()
            || color.is_some_and(|c| {
                [c.r, c.g, c.b, c.a]
                    .iter()
                    .any(|v| !(0.0..=1.0).contains(v))
            })
        {
            return Err("插槽或 RGBA 颜色无效");
        }
        if let Some(c) = color {
            self.controls.colors.insert(slot, c);
        } else {
            self.controls.colors.remove(&slot);
        }
        Ok(())
    }

    //在动画和滑块之后、世界约束之前施加实例参数。
    pub(crate) fn apply_instance_controls(&mut self, data: &SkeletonData) {
        for (&bone, c) in &self.controls.bones {
            let Some(p) = self.local_poses.get_mut(bone) else {
                continue;
            };
            if let Some([x, y]) = c.scale {
                p.scale_x = x;
                p.scale_y = y;
            }
            if let Some([x, y]) = c.shear {
                p.shear_x = x;
                p.shear_y = y;
            }
        }

        for (&i, &mix) in &self.controls.constraints {
            match data.constraints.get(i) {
                Some(Constraint::Ik(c)) => {
                    let v = self.ik_overrides[i].get_or_insert((
                        c.mix,
                        c.softness,
                        c.bend_positive,
                        c.compress,
                        c.stretch,
                    ));
                    v.0 = mix;
                }
                Some(Constraint::Transform(_)) => {
                    self.transform_overrides[i] = Some((mix, mix, mix, mix))
                }
                Some(Constraint::Path(_)) => {
                    let p = self.path_overrides[i].get_or_insert_with(Default::default);
                    p.mix_rotate = Some(mix);
                    p.mix_position = Some(mix);
                }
                Some(Constraint::Physics(c)) => {
                    self.physics_overrides[i]
                        .get_or_insert_with(|| PhysicsOverride::from_constraint(c))
                        .mix = mix
                }
                _ => {}
            }
        }
    }
}
