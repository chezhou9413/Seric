// 动画片段、关键帧插删、事件帧与贝塞尔曲线编辑操作

use super::{KeyChannels, SericApp};
use seric_core::{
    Animation, BonePose, Color, EventKeyframe, KeyframeAttachment, KeyframeBool, KeyframeColor,
    SlotTrack,
};

impl SericApp {
    // 按比例缩放当前动画的全部关键帧时间与总时长
    pub fn scale_active_animation_time(&mut self, factor: f32) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        anim.duration = (anim.duration * factor).clamp(0.1, 60.0);
        for bt in &mut anim.bone_tracks {
            for k in &mut bt.translate { k.time *= factor; }
            for k in &mut bt.rotate { k.time *= factor; }
            for k in &mut bt.scale { k.time *= factor; }
            for k in &mut bt.shear { k.time *= factor; }
        }
        for st in &mut anim.slot_tracks {
            for k in &mut st.color { k.time *= factor; }
            for k in &mut st.dark_color { k.time *= factor; }
            for k in &mut st.visible { k.time *= factor; }
            for k in &mut st.attachment { k.time *= factor; }
        }
        for dt in &mut anim.deform_tracks {
            for k in &mut dt.keys { k.time *= factor; }
        }
        for it in &mut anim.ik_tracks {
            for k in &mut it.keys { k.time *= factor; }
        }
        for tt in &mut anim.transform_tracks {
            for k in &mut tt.keys { k.time *= factor; }
        }
        for pt in &mut anim.path_tracks {
            for k in &mut pt.position { k.time *= factor; }
            for k in &mut pt.spacing { k.time *= factor; }
            for k in &mut pt.mix { k.time *= factor; }
        }
        for pt in &mut anim.physics_tracks {
            for k in &mut pt.keys { k.time *= factor; }
        }
        for dk in &mut anim.draw_order { dk.time *= factor; }
        for ev in &mut anim.events { ev.time *= factor; }
        self.refresh_pose();
        self.status_message = format!("已按 ×{factor:.2} 缩放当前动画时间轴");
    }

    // 平滑切换到指定动画（自动从当前实时姿态做无缝混合过渡，保留物理惯性避免弹跳）
    pub fn switch_animation(&mut self, target_idx: usize) {
        if target_idx >= self.document.skeleton.animations.len() {
            return;
        }
        let looping = self.document.instance.looping;
        let mix = if self.view.mode == super::EditorMode::Animate {
            self.document.mix_duration.max(0.16)
        } else {
            0.0
        };
        self.view.mode = super::EditorMode::Animate;
        self.clear_pending_manual_edits();
        self.document.instance.set_track(&self.document.skeleton, 0, Some(target_idx), looping, 1.0, mix);
        self.document.playing = true;
        self.refresh_pose();
    }

    pub fn add_new_animation(&mut self) {
        self.push_history_snapshot();
        let n = self.document.skeleton.animations.len() + 1;
        self.document.skeleton.animations.push(Animation {
            name: format!("新动作_{n}"),
            duration: 1.5,
            bone_tracks: Vec::new(),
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
        let idx = self.document.skeleton.animations.len() - 1;
        let looping = self.document.instance.looping;
        self.document.instance.set_animation(&self.document.skeleton, Some(idx), looping);
        self.refresh_pose();
        self.status_message = format!("已新建动画片段 '新动作_{n}'");
    }

    pub fn upsert_pose_keyframe(&mut self, bone_idx: usize, pose: BonePose) {
        self.upsert_pose_channels(bone_idx, pose, KeyChannels::ALL);
    }

    // 在当前时间写入指定插槽的颜色/透明度关键帧
    pub fn upsert_slot_color_keyframe(&mut self, slot_idx: usize, color: Color) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        let curve = self.document.active_curve;
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim.slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx) {
            Some(t) => t,
            None => {
                anim.slot_tracks.push(SlotTrack {
                    slot_index: slot_idx,
                    ..Default::default()
                });
                anim.slot_tracks.last_mut().unwrap()
            }
        };
        if let Some(existing) = track.color.iter_mut().find(|k| (k.time - time).abs() < 0.015) {
            existing.color = color;
            existing.curve = curve;
        } else {
            track.color.push(KeyframeColor { time, color, curve });
            track.color.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        self.status_message = format!("已在 {time:.2}s 写入插槽颜色关键帧");
    }

    // 在当前时间写入指定插槽的双色染色暗部关键帧
    pub fn upsert_slot_dark_color_keyframe(&mut self, slot_idx: usize, dark: Color) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        let curve = self.document.active_curve;
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim.slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx) {
            Some(t) => t,
            None => {
                anim.slot_tracks.push(SlotTrack {
                    slot_index: slot_idx,
                    ..Default::default()
                });
                anim.slot_tracks.last_mut().unwrap()
            }
        };
        let dc = Color::new(dark.r, dark.g, dark.b, 0.0);
        if let Some(existing) = track.dark_color.iter_mut().find(|k| (k.time - time).abs() < 0.015) {
            existing.color = dc;
            existing.curve = curve;
        } else {
            track.dark_color.push(KeyframeColor { time, color: dc, curve });
            track.dark_color.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        self.status_message = format!("已在 {time:.2}s 写入插槽暗部染色关键帧");
    }

    // 在当前时间写入指定插槽的显隐开关关键帧
    pub fn upsert_slot_visible_keyframe(&mut self, slot_idx: usize, visible: bool) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim.slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx) {
            Some(t) => t,
            None => {
                anim.slot_tracks.push(SlotTrack {
                    slot_index: slot_idx,
                    ..Default::default()
                });
                anim.slot_tracks.last_mut().unwrap()
            }
        };
        if let Some(existing) = track.visible.iter_mut().find(|k| (k.time - time).abs() < 0.015) {
            existing.visible = visible;
        } else {
            track.visible.push(KeyframeBool { time, visible });
            track.visible.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        self.status_message = format!("已在 {time:.2}s 写入插槽显隐关键帧");
    }

    // 在当前时间写入指定插槽的附件切换关键帧（None 表示隐藏/卸载附件）
    pub fn upsert_slot_attachment_keyframe(&mut self, slot_idx: usize, attachment_name: Option<String>) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim.slot_tracks.iter_mut().find(|t| t.slot_index == slot_idx) {
            Some(t) => t,
            None => {
                anim.slot_tracks.push(SlotTrack {
                    slot_index: slot_idx,
                    ..Default::default()
                });
                anim.slot_tracks.last_mut().unwrap()
            }
        };
        if let Some(existing) = track.attachment.iter_mut().find(|k| (k.time - time).abs() < 0.015) {
            existing.name = attachment_name.clone();
        } else {
            track.attachment.push(KeyframeAttachment {
                time,
                name: attachment_name.clone(),
            });
            track.attachment.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.refresh_pose();
        self.status_message = format!(
            "已在 {time:.2}s 写入插槽附件切换帧：{}",
            attachment_name.as_deref().unwrap_or("（空）")
        );
    }

    // 在当前时间插入命名事件关键帧
    pub fn add_event_at_now(&mut self) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let name = self.document.new_event_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        anim.events.push(EventKeyframe {
            time,
            name: name.clone(),
            int_value: 0,
            float_value: 0.0,
            string_value: String::new(),
        });
        anim.events.sort_by(|a, b| a.time.total_cmp(&b.time));
        self.status_message = format!("已在 {time:.2}s 插入事件 '{name}'");
    }

    // 删除当前时间附近的事件帧
    pub fn delete_event_near_now(&mut self) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        self.push_history_snapshot();
        self.document.skeleton.animations[anim_idx]
            .events
            .retain(|e| (e.time - now).abs() > 0.03);
        self.status_message = format!("已删除 {now:.2}s 附近的事件帧");
    }

    pub fn apply_active_curve_to_current_key(&mut self) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        let bone_idx = self.selection.selected_bone;
        let curve = self.document.active_curve;
        self.push_history_snapshot();
        if let Some(track) = self.document.skeleton.animations[anim_idx]
            .bone_tracks
            .iter_mut()
            .find(|t| t.bone_index == bone_idx)
        {
            for k in &mut track.translate {
                if (k.time - now).abs() <= 0.03 {
                    k.curve = curve;
                }
            }
            for k in &mut track.rotate {
                if (k.time - now).abs() <= 0.03 {
                    k.curve = curve;
                }
            }
            for k in &mut track.scale {
                if (k.time - now).abs() <= 0.03 {
                    k.curve = curve;
                }
            }
            self.refresh_pose();
            self.status_message = format!("已将当前曲线应用到 {now:.2}s 关键帧");
        }
    }

    pub fn delete_keyframe_near_now(&mut self) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let now = self.document.instance.time;
        if let Some(si) = self.selection.selected_slot
            && matches!(self.document.attachment(si), Some(seric_core::Attachment::Particle(_)))
        {
            let has_ptl_key = self.document.skeleton.animations[anim_idx]
                .particle_tracks
                .iter()
                .find(|t| t.slot_index == si)
                .is_some_and(|t| {
                    t.rate_scale.iter().any(|k| (k.time - now).abs() <= 0.03)
                        || t.burst.iter().any(|k| (k.time - now).abs() <= 0.03)
                });
            if has_ptl_key {
                self.push_history_snapshot();
                if let Some(track) = self.document.skeleton.animations[anim_idx]
                    .particle_tracks
                    .iter_mut()
                    .find(|t| t.slot_index == si)
                {
                    track.rate_scale.retain(|k| (k.time - now).abs() > 0.03);
                    track.burst.retain(|k| (k.time - now).abs() > 0.03);
                }
                self.refresh_pose();
                self.status_message = format!("已删除粒子插槽在 {now:.2}s 附近的关键帧");
                return;
            }
        }
        if let Some(si) = self.selection.selected_slot
            && matches!(self.document.attachment(si), Some(seric_core::Attachment::Trail(_)))
        {
            let has_tr_key = self.document.skeleton.animations[anim_idx]
                .trail_tracks
                .iter()
                .find(|t| t.slot_index == si)
                .is_some_and(|t| t.active.iter().any(|k| (k.time - now).abs() <= 0.03));
            if has_tr_key {
                self.push_history_snapshot();
                if let Some(track) = self.document.skeleton.animations[anim_idx]
                    .trail_tracks
                    .iter_mut()
                    .find(|t| t.slot_index == si)
                {
                    track.active.retain(|k| (k.time - now).abs() > 0.03);
                }
                self.refresh_pose();
                self.status_message = format!("已删除拖尾插槽在 {now:.2}s 附近的关键帧");
                return;
            }
        }
        self.sanitize_bone_selection();
        let targets = self.selection.selected_bones.clone();
        self.push_history_snapshot();
        for &bone_idx in &targets {
            if let Some(track) = self.document.skeleton.animations[anim_idx]
                .bone_tracks
                .iter_mut()
                .find(|t| t.bone_index == bone_idx)
            {
                track.translate.retain(|k| (k.time - now).abs() > 0.03);
                track.rotate.retain(|k| (k.time - now).abs() > 0.03);
                track.scale.retain(|k| (k.time - now).abs() > 0.03);
                track.shear.retain(|k| (k.time - now).abs() > 0.03);
            }
            self.document.dirty_bones.remove(&bone_idx);
            self.document.pending_manual_poses.remove(&bone_idx);
        }
        self.refresh_pose();
        self.status_message = format!("已删除 {} 根选中骨骼在 {now:.2}s 附近的关键帧", targets.len());
    }
}
