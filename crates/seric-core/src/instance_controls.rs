use crate::proportions::{BoneProportion, RigProportions, SlotTransform};
use crate::runtime_ext::RuntimeExt;
use crate::{Affine2D, Color, Constraint, PhysicsOverride, SkeletonData, SkeletonInstance};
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
    pub proportions: RigProportions,
    pub ext: RuntimeExt,
}

impl SkeletonInstance {
    //只暂存批量接口能改动的五组参数，任一命令无效时恢复整批。
    pub fn apply_control_batch(
        &mut self, data: &SkeletonData,
        apply: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let bones = self.controls.bones.clone();
        let constraints = self.controls.constraints.clone();
        let colors = self.controls.colors.clone();
        let targets = self.bone_targets.clone();
        let equipment = self.slot_equipment.clone();
        if let Err(err) = apply(self) {
            self.controls.bones = bones;
            self.controls.constraints = constraints;
            self.controls.colors = colors;
            self.bone_targets = targets;
            self.slot_equipment = equipment;
            return Err(err);
        }
        self.refresh_pose(data);
        Ok(())
    }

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

    // 设置实例整体缩放 [sx, sy]（作用于所有根骨及其根位移，传 None 恢复默认）
    pub fn set_root_scale(&mut self, scale: Option<[f32; 2]>) -> Result<(), &'static str> {
        if let Some([x, y]) = scale {
            if !x.is_finite() || !y.is_finite() {
                return Err("整体缩放比例包含无效数值");
            }
            if x == 1.0 && y == 1.0 {
                self.controls.proportions.root_scale = None;
            } else {
                self.controls.proportions.root_scale = Some([x, y]);
            }
        } else {
            self.controls.proportions.root_scale = None;
        }
        Ok(())
    }

    // 设置单根骨骼的比例参数（传 None 或单位值时清除覆盖）
    pub fn set_bone_proportion(
        &mut self,
        bone: usize,
        value: Option<BoneProportion>,
    ) -> Result<(), &'static str> {
        if bone >= self.local_poses.len() {
            return Err("骨骼编号越界");
        }
        if let Some(prop) = value {
            prop.validate()?;
            if prop.is_identity() {
                self.controls.proportions.bones.remove(&bone);
            } else {
                self.controls.proportions.bones.insert(bone, prop);
            }
        } else {
            self.controls.proportions.bones.remove(&bone);
        }
        Ok(())
    }

    // 设置单个插槽的局部附件变换（不影响骨骼层级与子骨，传 None 或单位值时清除）
    pub fn set_slot_transform(
        &mut self,
        slot: usize,
        value: Option<SlotTransform>,
    ) -> Result<(), &'static str> {
        if slot >= self.slot_states.len() {
            return Err("插槽编号越界");
        }
        if let Some(tf) = value {
            tf.validate()?;
            if tf.is_identity() {
                self.controls.proportions.slots.remove(&slot);
            } else {
                self.controls.proportions.slots.insert(slot, tf);
            }
        } else {
            self.controls.proportions.slots.remove(&slot);
        }
        Ok(())
    }

    // 清除实例上全部整体缩放、骨骼比例和插槽局部变换
    pub fn clear_proportions(&mut self) {
        self.controls.proportions.clear();
    }

    // 读取结合实例骨长倍率后的有效骨长（供 IK、物理与路径约束使用）
    pub fn effective_bone_length(&self, data: &SkeletonData, bone: usize) -> f32 {
        data.bones
            .get(bone)
            .map_or(0.0, |b| b.length * self.controls.proportions.bone_length_scale(bone))
    }

    // 计算叠加插槽局部变换后的最终世界矩阵
    pub(crate) fn slot_world_transform(&self, slot_idx: usize, bone_world: Affine2D) -> Affine2D {
        self.controls
            .proportions
            .slot_transform(slot_idx)
            .map_or(bone_world, |t| bone_world.mul(t.to_affine()))
    }

    //在动画和滑块之后、世界约束之前施加实例参数。
    pub(crate) fn apply_instance_controls(&mut self, data: &SkeletonData) {
        self.controls.proportions.apply_to_poses(data, &mut self.local_poses);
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

        // 应用插槽粒子倍率、拖尾开关与绘制顺序覆写
        for (&slot, &rate) in &self.controls.ext.particle_rate_overrides {
            if let Some(st) = self.slot_states.get_mut(slot) {
                st.particle_rate_scale *= rate;
            }
        }
        for (&slot, &active) in &self.controls.ext.trail_active_overrides {
            if let Some(st) = self.slot_states.get_mut(slot) {
                st.trail_active = active;
            }
        }
        if let Some(order) = &self.controls.ext.draw_order_override
            && order.len() == data.slots.len()
        {
            self.draw_order.clear();
            self.draw_order.extend_from_slice(order);
        }
    }
}
