// 对齐 Spine 4.2/4.3 的运行时高级控制：整角色乘色、PMA、镜像翻转、默认混合表、滑块驱动、物理旋转惯性、跨皮肤借用、序列帧定帧与插槽拆层

use crate::math::{Color, Vec2};
use crate::model::{Constraint, SkeletonData};
use crate::runtime::SkeletonInstance;

impl SkeletonInstance {
    // 设置整角色全局乘色与透明度（与所有插槽颜色相乘，传 None 恢复纯白不透明）
    pub fn set_skeleton_color(&mut self, color: Option<Color>) -> Result<(), &'static str> {
        if let Some(c) = color {
            if [c.r, c.g, c.b, c.a]
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            {
                return Err("整骨架颜色分量须在 0 至 1 之间");
            }
            self.controls.ext.skeleton_color = c;
        } else {
            self.controls.ext.skeleton_color = Color::WHITE;
        }
        Ok(())
    }

    // 切换构建顶点颜色时是否输出预乘 Alpha（PMA）
    pub fn set_premultiplied_alpha(&mut self, enabled: bool) {
        self.controls.ext.premultiplied_alpha = enabled;
    }

    // 设置独立的水平/垂直翻转开关（作用于根骨缩放与位移，独立于状态机朝向）
    pub fn set_flip(&mut self, flip_x: bool, flip_y: bool) {
        self.controls.ext.flip_x = flip_x;
        self.controls.ext.flip_y = flip_y;
    }

    // 设置实例级全局时间倍率（0 冻结/顿帧，0.25 子弹时间，>1 加速）
    pub fn set_time_scale(&mut self, scale: f32) -> Result<(), &'static str> {
        if !scale.is_finite() || scale < 0.0 {
            return Err("全局时间倍率必须为非负有限实数");
        }
        self.time_scale = scale;
        Ok(())
    }

    // 设置默认动作过渡混合时长（秒）；在未显式传入混合时长或传负数时自动生效
    pub fn set_default_mix(&mut self, duration: f32) -> Result<(), &'static str> {
        if !duration.is_finite() || duration < 0.0 {
            return Err("默认过渡时长必须为非负有限实数");
        }
        self.controls.ext.default_mix = duration;
        Ok(())
    }

    // 配置特定「源动作 -> 目标动作」的默认过渡时长（传 None 移除该条目）
    pub fn set_mix_duration(
        &mut self,
        data: &SkeletonData,
        from_anim: usize,
        to_anim: usize,
        duration: Option<f32>,
    ) -> Result<(), &'static str> {
        if from_anim >= data.animations.len() || to_anim >= data.animations.len() {
            return Err("过渡表中的动画编号越界");
        }
        if let Some(d) = duration {
            if !d.is_finite() || d < 0.0 {
                return Err("过渡时长必须为非负有限实数");
            }
            self.controls.ext.mix_durations.insert((from_anim, to_anim), d);
        } else {
            self.controls.ext.mix_durations.remove(&(from_anim, to_anim));
        }
        Ok(())
    }

    // 解析两个动作间应使用的过渡时长（显式非负值优先，负值查混合表与默认混合时长）
    pub fn resolve_mix_duration(&self, from_anim: Option<usize>, to_anim: Option<usize>, requested: f32) -> f32 {
        if requested >= 0.0 {
            return requested;
        }
        if let (Some(from), Some(to)) = (from_anim, to_anim)
            && let Some(&d) = self.controls.ext.mix_durations.get(&(from, to))
        {
            return d;
        }
        self.controls.ext.default_mix
    }

    // 在运行时直接设置 Slider 滑块约束的归一化进度值（0..=1，传 None 归还给默认或骨骼驱动）
    pub fn set_slider_value(
        &mut self,
        data: &SkeletonData,
        constraint_index: usize,
        value: Option<f32>,
    ) -> Result<(), &'static str> {
        if !matches!(data.constraints.get(constraint_index), Some(Constraint::Slider(_))) {
            return Err("指定编号不是滑块约束");
        }
        if let Some(v) = value {
            if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                return Err("滑块进度值须在 0 至 1 之间");
            }
            self.controls.ext.slider_values.insert(constraint_index, v);
        } else {
            self.controls.ext.slider_values.remove(&constraint_index);
        }
        Ok(())
    }

    // 向物理模拟注入绕指定角色空间原点的旋转惯性（度），在下一个物理步产生离心与角速度摆动
    pub fn rotate_physics(&mut self, origin_x: f32, origin_y: f32, degrees: f32) -> bool {
        if !origin_x.is_finite() || !origin_y.is_finite() || !degrees.is_finite() {
            return false;
        }
        if self.physics_enabled && degrees.abs() > 1e-6 {
            let next_deg = self
                .pending_physics_rotation
                .map_or(degrees, |(_, prev)| prev + degrees);
            if !next_deg.is_finite() {
                return false;
            }
            self.pending_physics_rotation = Some((Vec2::new(origin_x, origin_y), next_deg));
        }
        true
    }

    // 从任意皮肤借用单个附件并覆盖到指定插槽（不影响其他插槽，skin_index 为 None 时清除覆盖）
    pub fn set_slot_attachment_from_skin(
        &mut self,
        data: &SkeletonData,
        slot: usize,
        skin_index: Option<usize>,
        attachment_name: Option<&str>,
    ) -> Result<(), &'static str> {
        if slot >= data.slots.len() {
            return Err("插槽编号越界");
        }
        let Some(si) = skin_index else {
            self.skin_overrides.retain(|(s, _)| *s != slot);
            return Ok(());
        };
        let Some(skin) = data.skins.get(si) else {
            return Err("皮肤编号越界");
        };
        let found = skin.entries.iter().find(|entry| {
            entry.slot_index == slot
                && attachment_name.is_none_or(|name| entry.attachment.name() == name)
        });
        let Some(entry) = found else {
            return Err("目标皮肤的该插槽中未找到指定附件");
        };
        self.skin_overrides.retain(|(s, _)| *s != slot);
        self.skin_overrides.push((slot, entry.attachment.clone()));
        Ok(())
    }

    // 锁定或恢复指定插槽上序列帧附件的显示帧号（传 None 恢复按时间与帧率自动轮播）
    pub fn set_slot_sequence_frame(
        &mut self,
        slot: usize,
        frame: Option<u32>,
    ) -> Result<(), &'static str> {
        if slot >= self.slot_states.len() {
            return Err("插槽编号越界");
        }
        if let Some(f) = frame {
            self.controls.ext.slot_sequence_frames.insert(slot, f);
        } else {
            self.controls.ext.slot_sequence_frames.remove(&slot);
        }
        Ok(())
    }

    // 设置插槽分段拆层点（在这些插槽之前强制拆批并递增批次所属层编号，供宿主插入外部物件）
    pub fn set_render_separators(
        &mut self,
        data: &SkeletonData,
        slots: Option<&[usize]>,
    ) -> Result<(), &'static str> {
        self.controls.ext.render_separators.clear();
        if let Some(list) = slots {
            for &s in list {
                if s >= data.slots.len() {
                    self.controls.ext.render_separators.clear();
                    return Err("拆层插槽编号越界");
                }
                self.controls.ext.render_separators.insert(s);
            }
        }
        Ok(())
    }

    // 查询指定绘制批次所属的分层编号（从 0 开始，每遇到一个拆层插槽加 1）
    pub fn command_part(&self, cmd_index: usize) -> u32 {
        self.command_part_indices.get(cmd_index).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Animation, Attachment, BlendMode, BoneData, BonePose, BoneTrack, Curve, EventKeyframe,
        InheritMode, KeyframeF32, PathAttachment, PathConstraint, PathRotateMode, PathSpacingMode,
        PhysicsConstraint, RegionAttachment, SequenceConfig, Skin, SkinEntry, SliderConstraint,
        SlotData,
    };
    use crate::playback::TrackOptions;
    use crate::render::build_render_data;

    fn make_parity_skeleton() -> SkeletonData {
        let mut skel = SkeletonData {
            name: "parity".into(),
            bones: vec![
                BoneData { name: "root".into(), parent: None, length: 0.0, setup: BonePose::default(), inherit: InheritMode::Normal, control: None },
                BoneData { name: "arm".into(), parent: Some(0), length: 40.0, setup: BonePose::default(), inherit: InheritMode::Normal, control: None },
                BoneData { name: "emblem".into(), parent: Some(0), length: 20.0, setup: BonePose { x: 10.0, y: 0.0, ..Default::default() }, inherit: InheritMode::NoScaleOrReflection, control: None },
                BoneData { name: "hair".into(), parent: Some(0), length: 30.0, setup: BonePose { x: 0.0, y: 50.0, rotation: -90.0, ..Default::default() }, inherit: InheritMode::Normal, control: None },
            ],
            slots: vec![
                SlotData {
                    name: "s0".into(),
                    bone_index: 1,
                    color: Color::WHITE,
                    dark_color: Color::BLACK_ZERO,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    attachment: Some(Attachment::Region(RegionAttachment {
                        name: "r0".into(),
                        x: 0.0,
                        y: 0.0,
                        rotation: 0.0,
                        width: 20.0,
                        height: 20.0,
                        color: Color::WHITE,
                        texture_id: 1,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        sequence: Some(SequenceConfig { cols: 2, rows: 2, frame_count: 4, fps: 4.0 }),
                    })),
                    extra_attachments: Vec::new(),
                },
                SlotData {
                    name: "s1".into(),
                    bone_index: 1,
                    color: Color::WHITE,
                    dark_color: Color::BLACK_ZERO,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    attachment: Some(Attachment::Region(RegionAttachment {
                        name: "r1".into(),
                        x: 0.0,
                        y: 0.0,
                        rotation: 0.0,
                        width: 20.0,
                        height: 20.0,
                        color: Color::WHITE,
                        texture_id: 1,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        sequence: None,
                    })),
                    extra_attachments: Vec::new(),
                },
                SlotData {
                    name: "path_slot".into(),
                    bone_index: 0,
                    color: Color::WHITE,
                    dark_color: Color::BLACK_ZERO,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    attachment: Some(Attachment::Path(PathAttachment {
                        name: "p".into(),
                        points: vec![Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0)],
                        weights: Vec::new(),
                        closed: false,
                        is_bezier: false,
                    })),
                    extra_attachments: Vec::new(),
                },
            ],
            skins: vec![Skin {
                name: "alt".into(),
                entries: vec![SkinEntry {
                    slot_index: 1,
                    attachment: Attachment::Region(RegionAttachment {
                        name: "hat".into(),
                        x: 0.0,
                        y: 0.0,
                        rotation: 0.0,
                        width: 30.0,
                        height: 30.0,
                        color: Color::WHITE,
                        texture_id: 9,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        sequence: None,
                    }),
                }],
                bones: Vec::new(),
                constraints: Vec::new(),
            }],
            animations: vec![
                Animation {
                    name: "Idle".into(),
                    duration: 1.0,
                    bone_tracks: vec![BoneTrack {
                        bone_index: 1,
                        rotate: vec![
                            KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Linear },
                            KeyframeF32 { time: 1.0, value: 40.0, curve: Curve::Linear },
                        ],
                        ..Default::default()
                    }],
                    slot_tracks: Vec::new(), deform_tracks: Vec::new(), ik_tracks: Vec::new(), transform_tracks: Vec::new(),
                    path_tracks: Vec::new(), physics_tracks: Vec::new(), particle_tracks: Vec::new(), trail_tracks: Vec::new(),
                    blend_pad_tracks: Vec::new(), draw_order: Vec::new(),
                    events: vec![
                        EventKeyframe { time: 0.2, name: "ev1".into(), int_value: 1, float_value: 0.0, string_value: String::new() },
                        EventKeyframe { time: 0.8, name: "ev2".into(), int_value: 2, float_value: 0.0, string_value: String::new() },
                    ],
                },
                Animation {
                    name: "Raise".into(),
                    duration: 1.0,
                    bone_tracks: vec![BoneTrack {
                        bone_index: 1,
                        rotate: vec![KeyframeF32 { time: 0.0, value: 80.0, curve: Curve::Linear }],
                        ..Default::default()
                    }],
                    slot_tracks: Vec::new(), deform_tracks: Vec::new(), ik_tracks: Vec::new(), transform_tracks: Vec::new(),
                    path_tracks: Vec::new(), physics_tracks: Vec::new(), particle_tracks: Vec::new(), trail_tracks: Vec::new(),
                    blend_pad_tracks: Vec::new(), draw_order: Vec::new(), events: Vec::new(),
                },
            ],
            constraints: vec![
                Constraint::Slider(SliderConstraint {
                    name: "pose_slider".into(),
                    animation_index: 0,
                    value: 0.0,
                    mix: 0.0,
                    driver_bone: None,
                    driver_min_x: 0.0,
                    driver_max_x: 100.0,
                    driver_source: Default::default(),
                    drive_properties_only: false,
                    targets: Vec::new(),
                }),
                Constraint::Physics(PhysicsConstraint {
                    name: "hair_phy".into(),
                    bone_index: 3,
                    inertia: 1.2,
                    strength: 30.0,
                    damping: 0.5,
                    gravity: 0.0,
                    wind: 0.0,
                    wind_angle: 0.0,
                    wind_turbulence: 0.0,
                    gravity_angle: -90.0,
                    rotate_mix: 1.0,
                    translate_mix: 1.0,
                    translate_y_mix: None,
                    scale_x_mix: 0.0,
                    shear_x_mix: 0.0,
                    mass: 1.0,
                    limit: 200.0,
                    max_angle: 90.0,
                    mix: 1.0,
                    step: 1.0 / 60.0,
                    enabled: true,
                }),
                Constraint::Path(PathConstraint {
                    name: "chain_path".into(),
                    path_slot: 2,
                    bones: vec![1],
                    position: 0.0,
                    spacing: 0.0,
                    mix_position: 0.0,
                    mix_rotate: 0.0,
                    position_percent: true,
                    spacing_mode: PathSpacingMode::Proportional,
                    rotate_mode: PathRotateMode::ChainScale,
                    offset_rotation: 0.0,
                }),
            ],
            textures: Vec::new(),
            update_order: vec![0, 1, 2, 3],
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
    fn empty_track_fade_out_mix_table_reverse_playback_and_time_scale() {
        let skel = make_parity_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_default_mix(0.3).unwrap();
        inst.set_mix_duration(&skel, 0, 1, Some(0.5)).unwrap();
        assert!((inst.resolve_mix_duration(Some(0), Some(1), -1.0) - 0.5).abs() < 1e-5);
        assert!((inst.resolve_mix_duration(Some(1), Some(0), -1.0) - 0.3).abs() < 1e-5);

        inst.set_track(&skel, 0, Some(0), false, 1.0, 0.0);
        inst.configure_track(&skel, 0, TrackOptions { speed: Some(0.0), ..Default::default() }).unwrap();
        inst.set_track(&skel, 1, Some(1), true, 1.0, 0.0);
        inst.set_empty_track(&skel, 1, 0.4).unwrap();
        inst.update(&skel, 0.2);
        assert!((inst.local_poses[1].rotation - 40.0).abs() < 1.5, "mid fade={}", inst.local_poses[1].rotation);
        inst.update(&skel, 0.25);
        assert!(!inst.tracks.contains_key(&1), "淡出结束后空轨应自动移除");

        inst.set_track(&skel, 0, Some(0), false, 1.0, 0.0);
        inst.configure_track(&skel, 0, TrackOptions { speed: Some(-1.0), ..Default::default() }).unwrap();
        inst.update(&skel, 1.0);
        let names: Vec<&str> = inst.triggered_events.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["ev2", "ev1"]);

        inst.set_track(&skel, 0, Some(0), true, 1.0, 0.0);
        inst.set_time_scale(0.0).unwrap();
        inst.update(&skel, 0.5);
        assert!((inst.time - 0.0).abs() < 1e-6);
    }

    #[test]
    fn skeleton_color_pma_flip_no_reflection_and_separators() {
        let skel = make_parity_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_track(&skel, 0, None, false, 1.0, 0.0);
        inst.set_flip(true, false);
        inst.set_skeleton_color(Some(Color { r: 0.8, g: 0.6, b: 0.4, a: 0.5 })).unwrap();
        inst.set_premultiplied_alpha(true);
        inst.set_render_separators(&skel, Some(&[1])).unwrap();
        inst.refresh_pose(&skel);
        build_render_data(&skel, &mut inst);

        let arm_w = inst.world_transforms[1];
        let emb_w = inst.world_transforms[2];
        assert!(arm_w.a * arm_w.d - arm_w.b * arm_w.c < 0.0);
        assert!(emb_w.a * emb_w.d - emb_w.b * emb_w.c > 0.0);

        assert!((inst.vertices[0].r - 0.4).abs() < 1e-4);
        assert!((inst.vertices[0].a - 0.5).abs() < 1e-4);

        assert_eq!(inst.commands.len(), 2);
        assert_eq!(inst.command_part(0), 0);
        assert_eq!(inst.command_part(1), 1);
    }

    #[test]
    fn slider_physics_rotate_path_chain_skin_borrow_and_sequence_frame() {
        let skel = make_parity_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        inst.set_track(&skel, 0, None, false, 1.0, 0.0);

        inst.set_constraint_mix(&skel, 0, Some(1.0)).unwrap();
        inst.set_slider_value(&skel, 0, Some(0.5)).unwrap();
        inst.refresh_pose(&skel);
        assert!((inst.local_poses[1].rotation - 20.0).abs() < 1e-2);

        inst.update(&skel, 1.0 / 60.0);
        assert!(inst.rotate_physics(0.0, 0.0, 25.0));
        inst.update(&skel, 1.0 / 60.0);
        assert!(inst.physics_states[0].rot_offset.abs() > 1.0);

        inst.set_constraint_mix(&skel, 0, Some(0.0)).unwrap();
        inst.set_constraint_mix(&skel, 2, Some(1.0)).unwrap();
        inst.refresh_pose(&skel);
        assert!((inst.local_poses[1].scale_x - 2.5).abs() < 0.05, "scale_x={}", inst.local_poses[1].scale_x);

        inst.set_slot_attachment_from_skin(&skel, 1, Some(0), Some("hat")).unwrap();
        inst.set_slot_sequence_frame(0, Some(3)).unwrap();
        inst.refresh_pose(&skel);
        build_render_data(&skel, &mut inst);
        assert!(inst.commands.iter().any(|c| c.texture_id == 9));
        let s0_min_u = inst.vertices[..6].iter().map(|v| v.u).fold(f32::INFINITY, f32::min);
        assert!((s0_min_u - 0.5).abs() < 1e-4, "序列帧 3 的 u0 应为 0.5，实际 {s0_min_u}");
    }
}
