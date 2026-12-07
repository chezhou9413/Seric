// 控制骨快捷创建（自由控制骨 / Transform 主控骨 / 滑块驱动骨）与局部变换限位裁剪

use super::{EditorMode, KeyChannels, SericApp, TransformTool};
use seric_core::{
    BoneControl, BoneControlShape, BoneData, BoneLimits, BonePose, Constraint, DriverSource,
    InheritMode, SkeletonInstance, SliderConstraint, TransformConstraint, Vec2, compile_skeleton,
};

// 返回控制骨形状默认推荐配色
pub fn default_control_color(shape: BoneControlShape) -> [u8; 3] {
    match shape {
        BoneControlShape::Bone => [236, 178, 76],
        BoneControlShape::Circle => [246, 188, 72],
        BoneControlShape::Diamond => [138, 178, 255],
        BoneControlShape::Box => [186, 134, 255],
        BoneControlShape::Crosshair => [56, 228, 198],
        BoneControlShape::SliderH => [92, 226, 168],
        BoneControlShape::SliderV => [248, 146, 108],
    }
}

impl SericApp {
    // 动画模式下按控制骨限位裁剪目标局部姿态
    pub fn clamp_pose_for_bone(&self, bone_idx: usize, pose: &mut BonePose) {
        if let Some(bone) = self.document.skeleton.bones.get(bone_idx)
            && let Some(ctrl) = &bone.control
        {
            ctrl.limits.clamp_pose(pose, &bone.setup);
        }
    }

    // 装配模式下移动控制骨时同步平移其位移限位区间与绑定的滑块驱动区间
    pub fn shift_control_limits_on_setup_move(&mut self, bone_idx: usize, dx: f32, dy: f32) {
        if dx.abs() <= 1e-4 && dy.abs() <= 1e-4 {
            return;
        }
        if let Some(bone) = self.document.skeleton.bones.get_mut(bone_idx)
            && let Some(ctrl) = &mut bone.control
        {
            ctrl.limits.shift_translation_ranges(dx, dy);
        }
        for c in &mut self.document.skeleton.constraints {
            if let Constraint::Slider(sc) = c
                && sc.driver_bone == Some(bone_idx)
            {
                let delta = match sc.driver_source {
                    DriverSource::BoneX => dx,
                    DriverSource::BoneY => dy,
                    _ => 0.0,
                };
                if delta.abs() > 1e-4 {
                    sc.driver_min_x += delta;
                    sc.driver_max_x += delta;
                }
            }
        }
    }

    // 在动画模式下将控制骨一键复位至 Setup 装配零位
    pub fn reset_control_bone_to_setup(&mut self, bone_idx: usize) {
        let Some(setup) = self.document.skeleton.bones.get(bone_idx).map(|b| b.setup) else {
            return;
        };
        self.push_history_snapshot();
        self.apply_edited_poses(&[(bone_idx, setup)], KeyChannels::ALL, None);
    }

    // 计算当前选骨在根骨骼局部空间中的参考落点（供新建控制骨使用）
    fn control_spawn_root_local(&self, bone_indices: &[usize], offset: Vec2) -> Vec2 {
        let mut setup_inst = SkeletonInstance::new(&self.document.skeleton);
        setup_inst.reset_to_setup_pose(&self.document.skeleton);
        setup_inst.update_world_transforms(&self.document.skeleton);

        let mut sum = Vec2::ZERO;
        let mut count = 0usize;
        for &bi in bone_indices {
            if let Some(&w) = setup_inst.world_transforms.get(bi) {
                sum.x += w.tx;
                sum.y += w.ty;
                count += 1;
            }
        }
        let world_pos = if count > 0 {
            Vec2::new(sum.x / count as f32 + offset.x, sum.y / count as f32 + offset.y)
        } else {
            offset
        };
        setup_inst.world_transforms[0]
            .inverse()
            .map(|inv| inv.transform_point(world_pos))
            .unwrap_or(world_pos)
    }

    // 在根骨骼下新建一根独立自由控制骨（不绑定约束，适合作为总控/组控或手动挂接）
    pub fn add_free_control_bone(&mut self, shape: BoneControlShape) -> Option<usize> {
        let sel = self
            .selection
            .selected_bone
            .min(self.document.skeleton.bones.len().saturating_sub(1));
        let pos = self.control_spawn_root_local(&[sel], Vec2::new(42.0, 24.0));
        self.push_history_snapshot();
        let ctrl_idx = self.document.skeleton.bones.len();
        let name = format!("控制骨_{ctrl_idx}");
        self.document.skeleton.bones.push(BoneData {
            name: name.clone(),
            parent: Some(0),
            length: 0.0,
            inherit: InheritMode::Normal,
            setup: BonePose {
                x: pos.x,
                y: pos.y,
                ..BonePose::default()
            },
            control: Some(BoneControl {
                shape,
                color: Some(default_control_color(shape)),
                size: 16.0,
                limits: BoneLimits::default(),
            }),
        });
        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.status_message = format!("创建控制骨失败: {err}");
            return None;
        }
        self.select_single_bone(ctrl_idx);
        self.selection.selected_slot = None;
        self.view.tool = TransformTool::Move;
        self.refresh_pose();
        self.status_message = format!("已新建控制骨 '{name}'");
        Some(ctrl_idx)
    }

    // 一键为当前选中的单根或多根骨骼创建圆环控制骨，并自动绑定 Transform 相对变换约束
    pub fn add_transform_control_bone_for_selected(&mut self) -> Option<usize> {
        self.sanitize_bone_selection();
        let mut targets: Vec<usize> = self
            .selection
            .selected_bones
            .iter()
            .copied()
            .filter(|&b| b < self.document.skeleton.bones.len())
            .collect();
        if targets.is_empty() && !self.document.skeleton.bones.is_empty() {
            targets.push(self.selection.selected_bone);
        }
        if targets.is_empty() {
            return None;
        }
        let pos = self.control_spawn_root_local(&targets, Vec2::new(0.0, 28.0));
        let base_name = self.document.skeleton.bones[targets[0]].name.clone();
        self.push_history_snapshot();

        let ctrl_idx = self.document.skeleton.bones.len();
        let ctrl_name = format!("总控_{base_name}");
        self.document.skeleton.bones.push(BoneData {
            name: ctrl_name.clone(),
            parent: Some(0),
            length: 0.0,
            inherit: InheritMode::Normal,
            setup: BonePose {
                x: pos.x,
                y: pos.y,
                ..BonePose::default()
            },
            control: Some(BoneControl {
                shape: BoneControlShape::Circle,
                color: Some(default_control_color(BoneControlShape::Circle)),
                size: 18.0,
                limits: BoneLimits::default(),
            }),
        });
        self.document
            .skeleton
            .constraints
            .push(Constraint::Transform(TransformConstraint {
                name: format!("控制_{base_name}"),
                source_bone: ctrl_idx,
                target_bones: targets.clone(),
                translate_mix: 1.0,
                rotate_mix: 1.0,
                scale_mix: 0.0,
                shear_mix: 0.0,
                translate_x_to_rotate: 0.0,
                offset_rotation: 0.0,
                offset_x: 0.0,
                offset_y: 0.0,
                offset_scale_x: 0.0,
                offset_scale_y: 0.0,
                offset_shear_y: 0.0,
                local: true,
                relative: true,
            }));
        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.status_message = format!("创建变换控制骨失败: {err}");
            return None;
        }
        self.select_single_bone(ctrl_idx);
        self.selection.selected_slot = None;
        self.view.tool = TransformTool::Move;
        self.refresh_pose();
        self.status_message = format!(
            "已创建变换控制骨 '{ctrl_name}'（驱动 {} 根骨骼），可直接拖拽或旋转",
            targets.len()
        );
        Some(ctrl_idx)
    }

    // 一键创建带可视化滑轨与限位的滑块控制骨，并自动绑定 Slider 属性/动画驱动约束
    pub fn add_slider_control_bone(&mut self, vertical: bool) -> Option<usize> {
        let sel = self
            .selection
            .selected_bone
            .min(self.document.skeleton.bones.len().saturating_sub(1));
        let offset = if vertical {
            Vec2::new(86.0, 0.0)
        } else {
            Vec2::new(0.0, 86.0)
        };
        let pos = self.control_spawn_root_local(&[sel], offset);
        let half_span = 60.0_f32;
        let shape = if vertical {
            BoneControlShape::SliderV
        } else {
            BoneControlShape::SliderH
        };
        let limits = if vertical {
            BoneLimits {
                lock_x: true,
                lock_y: false,
                lock_rotation: true,
                x_range: None,
                y_range: Some([pos.y - half_span, pos.y + half_span]),
                rotation_range: None,
            }
        } else {
            BoneLimits {
                lock_x: false,
                lock_y: true,
                lock_rotation: true,
                x_range: Some([pos.x - half_span, pos.x + half_span]),
                y_range: None,
                rotation_range: None,
            }
        };

        self.push_history_snapshot();
        let ctrl_idx = self.document.skeleton.bones.len();
        let ctrl_name = format!(
            "{}_{}",
            if vertical { "竖滑块" } else { "横滑块" },
            ctrl_idx
        );
        self.document.skeleton.bones.push(BoneData {
            name: ctrl_name.clone(),
            parent: Some(0),
            length: 0.0,
            inherit: InheritMode::Normal,
            setup: BonePose {
                x: pos.x,
                y: pos.y,
                ..BonePose::default()
            },
            control: Some(BoneControl {
                shape,
                color: Some(default_control_color(shape)),
                size: 14.0,
                limits,
            }),
        });
        let anim_idx = self.document.instance.current_animation.unwrap_or(0);
        let (drv_src, min_v, max_v) = if vertical {
            (DriverSource::BoneY, pos.y - half_span, pos.y + half_span)
        } else {
            (DriverSource::BoneX, pos.x - half_span, pos.x + half_span)
        };
        self.document
            .skeleton
            .constraints
            .push(Constraint::Slider(SliderConstraint {
                name: format!("滑块驱动_{ctrl_name}"),
                animation_index: anim_idx,
                value: 0.5,
                mix: 1.0,
                driver_bone: Some(ctrl_idx),
                driver_min_x: min_v,
                driver_max_x: max_v,
                driver_source: drv_src,
                drive_properties_only: false,
                targets: Vec::new(),
            }));
        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.status_message = format!("创建滑块控制骨失败: {err}");
            return None;
        }
        self.select_single_bone(ctrl_idx);
        self.selection.selected_slot = None;
        self.view.tool = TransformTool::Move;
        self.refresh_pose();
        let mode_hint = if self.view.mode == EditorMode::Setup {
            "（Setup 拖动整体移动滑轨，Animate 沿滑轨滑动驱动）"
        } else {
            "（可直接沿滑轨拖动驱动）"
        };
        self.status_message = format!("已创建滑块控制骨 '{ctrl_name}'{mode_hint}");
        Some(ctrl_idx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_bone_wizards_and_animate_limits_work() {
        let mut app = SericApp::new();
        app.switch_editor_mode(EditorMode::Setup);

        // 1. 一键创建水平滑块控制骨并验证限位与驱动范围
        let slider_bone = app.add_slider_control_bone(false).unwrap();
        let rest = app.document.skeleton.bones[slider_bone].setup;
        let ctrl = app.document.skeleton.bones[slider_bone].control.as_ref().unwrap();
        assert_eq!(ctrl.shape, BoneControlShape::SliderH);
        assert!(ctrl.limits.lock_y && ctrl.limits.lock_rotation);
        let xr = ctrl.limits.x_range.unwrap();
        assert!((xr[0] - (rest.x - 60.0)).abs() < 1e-3);
        assert!((xr[1] - (rest.x + 60.0)).abs() < 1e-3);

        // 2. Setup 模式下平移滑块控制骨时，限位区间与 Slider 驱动区间同步平移
        let mut moved_setup = rest;
        moved_setup.x += 35.0;
        moved_setup.y -= 15.0;
        app.apply_edited_poses(&[(slider_bone, moved_setup)], KeyChannels::TRANSLATE, None);
        let new_xr = app.document.skeleton.bones[slider_bone]
            .control
            .as_ref()
            .unwrap()
            .limits
            .x_range
            .unwrap();
        assert!((new_xr[0] - (xr[0] + 35.0)).abs() < 1e-3);
        let synced_slider = app.document.skeleton.constraints.iter().find_map(|c| match c {
            Constraint::Slider(s) if s.driver_bone == Some(slider_bone) => Some(s),
            _ => None,
        });
        assert!((synced_slider.unwrap().driver_min_x - new_xr[0]).abs() < 1e-3);

        // 3. Animate 模式下超界拖拽应被严格裁剪在限位与锁定轴内
        app.switch_editor_mode(EditorMode::Animate);
        let mut wild = moved_setup;
        wild.x += 500.0;
        wild.y += 200.0;
        wild.rotation = 75.0;
        app.apply_edited_poses(&[(slider_bone, wild)], KeyChannels::ALL, None);
        let clamped = app.editable_pose(slider_bone);
        assert!((clamped.x - new_xr[1]).abs() < 1e-3);
        assert!((clamped.y - moved_setup.y).abs() < 1e-3);
        assert!((clamped.rotation - moved_setup.rotation).abs() < 1e-3);

        // 4. 一键创建 Transform 主控骨自动绑定所选骨骼
        app.select_single_bone(2);
        let trans_ctrl = app.add_transform_control_bone_for_selected().unwrap();
        assert_eq!(
            app.document.skeleton.bones[trans_ctrl].control.as_ref().unwrap().shape,
            BoneControlShape::Circle
        );
        assert!(app.document.skeleton.constraints.iter().any(|c| matches!(
            c,
            Constraint::Transform(tc) if tc.source_bone == trans_ctrl && tc.target_bones == vec![2]
        )));
    }
}
