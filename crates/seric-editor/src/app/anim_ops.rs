// 动画片段、关键帧插删、事件帧与贝塞尔曲线编辑操作

use super::keying::remove_current_key;
use super::{KeyChannels, SericApp};
use seric_core::{
    Animation, BonePose, Color, EventKeyframe, KeyframeAttachment, KeyframeBool, KeyframeColor,
    SlotTrack,
};

impl SericApp {
    //从播放末尾再次启动时回到区间起点。
    pub(crate) fn toggle_playback(&mut self) {
        let doc = &mut self.document;
        if !doc.playing && !self.panels.state_machine_playtest {
            let start = match doc.dopesheet.preview_range {
                Some((a, b)) if doc.instance.time >= b => Some(a),
                _ if doc.instance.playback_finished() => Some(doc.instance.tracks[&0].start),
                _ => None,
            };
            if let Some(t) = start {
                doc.instance.evaluate_at(&doc.skeleton, t);
            }
        }
        doc.playing = !doc.playing;
    }

    // 按比例缩放当前动画的全部关键帧时间与总时长
    pub fn scale_active_animation_time(&mut self, factor: f32) {
        let Some(anim_idx) = self.document.instance.current_animation else {
            return;
        };
        let old = self.document.skeleton.animations[anim_idx].duration;
        if old <= 0.0 || !factor.is_finite() || factor <= 0.0 { return; }
        let duration = (old * factor).clamp(0.1, 60.0);
        if duration == old { return; }
        let factor = duration / old;
        self.push_history_snapshot();
        let anim = &mut self.document.skeleton.animations[anim_idx];
        for bt in &mut anim.bone_tracks {
            for k in &mut bt.translate { k.time *= factor; }
            for keys in [&mut bt.translate_x, &mut bt.translate_y, &mut bt.scale_x, &mut bt.scale_y,
                &mut bt.shear_x, &mut bt.shear_y, &mut bt.rotate] {
                for k in keys { k.time *= factor; }
            }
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
        for t in &mut anim.particle_tracks {
            for k in &mut t.rate_scale { k.time *= factor; }
            for k in &mut t.burst { k.time *= factor; }
        }
        for t in &mut anim.trail_tracks {
            for k in &mut t.active { k.time *= factor; }
        }
        for t in &mut anim.blend_pad_tracks {
            for k in &mut t.xy { k.time *= factor; }
        }
        for dk in &mut anim.draw_order { dk.time *= factor; }
        for ev in &mut anim.events { ev.time *= factor; }
        self.set_animation_duration(anim_idx, duration, factor);
        self.status_message = format!("已按 ×{factor:.2} 缩放当前动画时间轴");
    }

    //直接修改时长保持原时间，整段伸缩时同步移动预览区间和播放头。
    pub(crate) fn set_animation_duration(&mut self, index: usize, duration: f32, scale: f32) {
        let doc = &mut self.document;
        let old = std::mem::replace(&mut doc.skeleton.animations[index].duration, duration);
        doc.instance.resize_clip(index, old, duration, scale);
        doc.dopesheet.preview_range = doc.dopesheet.preview_range.and_then(|(a, b)| {
            let end = (b * scale).min(duration);
            (end > a * scale).then_some((a * scale, end))
        });
        doc.dopesheet.selected_keys.clear();
        self.refresh_pose();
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
        let time = self.document.instance.time;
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
        if let Some(existing) = track.color.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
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
        let time = self.document.instance.time;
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
        if let Some(existing) = track.dark_color.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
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
        let time = self.document.instance.time;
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
        if let Some(existing) = track.visible.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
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
        let time = self.document.instance.time;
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
        if let Some(existing) = track.attachment.iter_mut().find(|k| (k.time - time).abs() <= crate::app::KEY_EPS) {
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
        let time = self.document.instance.time;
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
        remove_current_key(&mut self.document.skeleton.animations[anim_idx].events, now, |e| e.time);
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
            for keys in [&mut track.translate, &mut track.scale, &mut track.shear] {
                for k in keys { if (k.time - now).abs() <= crate::app::KEY_EPS { k.curve = curve; } }
            }
            for keys in [&mut track.translate_x, &mut track.translate_y, &mut track.scale_x, &mut track.scale_y,
                &mut track.shear_x, &mut track.shear_y, &mut track.rotate] {
                for k in keys { if (k.time - now).abs() <= crate::app::KEY_EPS { k.curve = curve; } }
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
                    t.rate_scale.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                        || t.burst.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS)
                });
            if has_ptl_key {
                self.push_history_snapshot();
                if let Some(track) = self.document.skeleton.animations[anim_idx]
                    .particle_tracks
                    .iter_mut()
                    .find(|t| t.slot_index == si)
                {
                    remove_current_key(&mut track.rate_scale, now, |k| k.time);
                    remove_current_key(&mut track.burst, now, |k| k.time);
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
                .is_some_and(|t| t.active.iter().any(|k| (k.time - now).abs() <= crate::app::KEY_EPS));
            if has_tr_key {
                self.push_history_snapshot();
                if let Some(track) = self.document.skeleton.animations[anim_idx]
                    .trail_tracks
                    .iter_mut()
                    .find(|t| t.slot_index == si)
                {
                    remove_current_key(&mut track.active, now, |k| k.time);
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
                remove_current_key(&mut track.translate, now, |k| k.time);
                for keys in [&mut track.translate_x, &mut track.translate_y, &mut track.scale_x, &mut track.scale_y,
                    &mut track.shear_x, &mut track.shear_y, &mut track.rotate] {
                    remove_current_key(keys, now, |k| k.time);
                }
                remove_current_key(&mut track.scale, now, |k| k.time);
                remove_current_key(&mut track.shear, now, |k| k.time);
            }
            self.document.dirty_bones.remove(&bone_idx);
            self.document.pending_manual_poses.remove(&bone_idx);
        }
        self.refresh_pose();
        self.status_message = format!("已删除 {} 根选中骨骼在 {now:.2}s 附近的关键帧", targets.len());
    }
}
