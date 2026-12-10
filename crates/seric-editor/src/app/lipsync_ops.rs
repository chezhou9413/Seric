// 音频自动口型动画生成（对齐 Spine 标准：支持嘴部插槽多附件切换帧与下巴/滑块控制骨包络帧）

mod keys;

use self::keys::GeneratedKeys;
use super::{EditorMode, SericApp};
use seric_core::{Animation, Attachment, BoneControlShape, Color, RegionAttachment};
use seric_pipeline::{LipSyncAnalysis, LipSyncConfig, auto_match_viseme_attachments};

// Spine 口型驱动目标模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LipSyncTargetMode {
    // 嘴部插槽多附件切换（写入 SlotTrack.attachment，导出 1:1 对齐 Spine 插槽附件轨）
    SlotAttachment,
    // 下巴骨或滑块控制骨通道驱动（写入 BoneTrack，适合单图网格变形与 Spine Slider 约束）
    BoneChannel,
}

// 骨骼口型驱动通道
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LipSyncBoneChannel {
    TranslateY,
    TranslateX,
    Rotate,
    ScaleY,
    ScaleX,
}

impl LipSyncBoneChannel {
    pub const ALL: [Self; 5] = [
        Self::TranslateY,
        Self::TranslateX,
        Self::Rotate,
        Self::ScaleY,
        Self::ScaleX,
    ];

    pub fn label_pair(self) -> (&'static str, &'static str) {
        match self {
            Self::TranslateY => ("位移 Y (px)", "Translate Y"),
            Self::TranslateX => ("位移 X (px)", "Translate X"),
            Self::Rotate => ("旋转 (°)", "Rotate (°)"),
            Self::ScaleY => ("缩放 Y (×)", "Scale Y"),
            Self::ScaleX => ("缩放 X (×)", "Scale X"),
        }
    }

    // 返回该通道默认的 (闭口值, 最大张口值)
    pub fn default_range(self) -> (f32, f32) {
        match self {
            Self::TranslateY => (0.0, -12.0),
            Self::TranslateX => (0.0, 12.0),
            Self::Rotate => (0.0, -16.0),
            Self::ScaleY => (1.0, 1.45),
            Self::ScaleX => (1.0, 1.25),
        }
    }
}

// 自动口型工作台状态（挂在 PanelState 中）
#[derive(Debug, Clone)]
pub struct LipSyncPanelState {
    pub audio_track_idx: usize,
    pub target_mode: LipSyncTargetMode,
    pub slot_idx: usize,
    pub bone_idx: usize,
    pub bone_channel: LipSyncBoneChannel,
    pub bone_closed_value: f32,
    pub bone_open_value: f32,
    // 与 LipSyncViseme::ALL 一一对应的插槽附件名（None 表示该口型未绑定，生成时自动回退相近口型）
    pub viseme_attachments: [Option<String>; 6],
    pub config: LipSyncConfig,
    // 覆盖音轨时间区间内目标轨道上已有关键帧，避免重复叠加
    pub replace_existing_range: bool,
    // 当音频结束时间超过当前动画时长时自动延长动画
    pub auto_extend_duration: bool,
    pub initialized: bool,
}

impl Default for LipSyncPanelState {
    fn default() -> Self {
        let (closed, open) = LipSyncBoneChannel::TranslateY.default_range();
        Self {
            audio_track_idx: 0,
            target_mode: LipSyncTargetMode::SlotAttachment,
            slot_idx: 0,
            bone_idx: 0,
            bone_channel: LipSyncBoneChannel::TranslateY,
            bone_closed_value: closed,
            bone_open_value: open,
            viseme_attachments: Default::default(),
            config: LipSyncConfig::default(),
            replace_existing_range: true,
            auto_extend_duration: true,
            initialized: false,
        }
    }
}

fn is_mouth_like_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("mouth")
        || lower.contains("lip")
        || lower.contains("jaw")
        || name.contains('嘴')
        || name.contains('口')
        || name.contains('唇')
        || name.contains("下巴")
}

impl SericApp {
    // 打开音频自动口型工作台，并按当前骨架自动探测嘴部插槽、口型附件与下巴/滑块控制骨
    pub fn open_lipsync_window(&mut self, audio_track_idx: Option<usize>) {
        self.panels.show_lipsync_window = true;
        self.panels.lipsync.config.fps = self.config.default_fps.clamp(8, 60);

        if let Some(ti) = audio_track_idx {
            self.panels.lipsync.audio_track_idx = ti;
        }
        if !self.document.skeleton.audio_tracks.is_empty() {
            self.panels.lipsync.audio_track_idx = self
                .panels
                .lipsync
                .audio_track_idx
                .min(self.document.skeleton.audio_tracks.len() - 1);
        }

        let slot_count = self.document.skeleton.slots.len();
        let bone_count = self.document.skeleton.bones.len();

        if !self.panels.lipsync.initialized || self.panels.lipsync.slot_idx >= slot_count {
            let best_slot = self
                .selection
                .selected_slot
                .filter(|&i| {
                    self.document
                        .skeleton
                        .slots
                        .get(i)
                        .is_some_and(|s| is_mouth_like_name(&s.name) || !s.extra_attachments.is_empty())
                })
                .or_else(|| {
                    self.document
                        .skeleton
                        .slots
                        .iter()
                        .position(|s| is_mouth_like_name(&s.name))
                })
                .or_else(|| {
                    self.document
                        .skeleton
                        .slots
                        .iter()
                        .position(|s| !s.extra_attachments.is_empty())
                })
                .or(self.selection.selected_slot)
                .unwrap_or(0);
            self.panels.lipsync.slot_idx = best_slot.min(slot_count.saturating_sub(1));
            self.auto_match_lipsync_slot_attachments();
        }

        if !self.panels.lipsync.initialized || self.panels.lipsync.bone_idx >= bone_count {
            let sel_bone = self.selection.selected_bone;
            let best_bone = (sel_bone < bone_count
                && self.document.skeleton.bones[sel_bone]
                    .control
                    .as_ref()
                    .is_some_and(|c| matches!(c.shape, BoneControlShape::SliderH | BoneControlShape::SliderV)))
            .then_some(sel_bone)
            .or_else(|| {
                (sel_bone < bone_count && is_mouth_like_name(&self.document.skeleton.bones[sel_bone].name))
                    .then_some(sel_bone)
            })
            .or_else(|| {
                self.document
                    .skeleton
                    .bones
                    .iter()
                    .position(|b| is_mouth_like_name(&b.name))
            })
            .or_else(|| {
                self.document.skeleton.bones.iter().position(|b| {
                    let n = b.name.to_ascii_lowercase();
                    n.contains("head") || b.name.contains('头')
                })
            })
            .unwrap_or(sel_bone.min(bone_count.saturating_sub(1)));
            self.panels.lipsync.bone_idx = best_bone;
            self.sync_lipsync_bone_defaults(best_bone);
        }

        // 若目标插槽仅有单张图且尚无多嘴型附件，默认切到骨骼驱动，保证一键即可生成可见口型动画
        if !self.panels.lipsync.initialized
            && self.slot_attachment_names(self.panels.lipsync.slot_idx).len() <= 1
        {
            self.panels.lipsync.target_mode = LipSyncTargetMode::BoneChannel;
        }
        self.panels.lipsync.initialized = true;
    }

    // 收集指定插槽下全部可切换的附件名称（默认附件 + extra_attachments + 当前激活皮肤条目）
    pub fn slot_attachment_names(&self, slot_idx: usize) -> Vec<String> {
        let mut names = Vec::new();
        let Some(slot) = self.document.skeleton.slots.get(slot_idx) else {
            return names;
        };
        if let Some(att) = &slot.attachment {
            names.push(att.name().to_string());
        }
        for att in &slot.extra_attachments {
            let n = att.name().to_string();
            if !names.contains(&n) {
                names.push(n);
            }
        }
        for &si in self.document.instance.effective_skins() {
            if let Some(skin) = self.document.skeleton.skins.get(si) {
                for entry in &skin.entries {
                    if entry.slot_index == slot_idx {
                        let n = entry.attachment.name().to_string();
                        if !names.contains(&n) {
                            names.push(n);
                        }
                    }
                }
            }
        }
        names
    }

    // 按当前目标插槽的可用附件自动匹配 6 口型/4 级开合映射
    pub fn auto_match_lipsync_slot_attachments(&mut self) {
        let names = self.slot_attachment_names(self.panels.lipsync.slot_idx);
        self.panels.lipsync.viseme_attachments =
            auto_match_viseme_attachments(self.panels.lipsync.config.viseme_mode, &names);
    }

    // 切换驱动骨骼时，若该骨带 Spine 滑块控制限位则自动同步通道与闭口/张口行程
    pub fn sync_lipsync_bone_defaults(&mut self, bone_idx: usize) {
        let Some(bone) = self.document.skeleton.bones.get(bone_idx) else {
            return;
        };
        if let Some(ctrl) = &bone.control {
            match ctrl.shape {
                BoneControlShape::SliderH => {
                    if let Some([min_x, max_x]) = ctrl.limits.x_range {
                        self.panels.lipsync.bone_channel = LipSyncBoneChannel::TranslateX;
                        self.panels.lipsync.bone_closed_value = 0.0;
                        self.panels.lipsync.bone_open_value = (max_x - min_x).max(1.0);
                        return;
                    }
                }
                BoneControlShape::SliderV => {
                    if let Some([min_y, max_y]) = ctrl.limits.y_range {
                        self.panels.lipsync.bone_channel = LipSyncBoneChannel::TranslateY;
                        self.panels.lipsync.bone_closed_value = 0.0;
                        self.panels.lipsync.bone_open_value = (max_y - min_y).max(1.0);
                        return;
                    }
                }
                _ => {}
            }
        }
        let (closed, open) = self.panels.lipsync.bone_channel.default_range();
        self.panels.lipsync.bone_closed_value = closed;
        self.panels.lipsync.bone_open_value = open;
    }

    // Spine 风格快捷挂图：把工程中已加载的贴图作为备选附件追加到目标插槽（用于快速组装嘴型插槽）
    pub fn add_texture_as_slot_extra_attachment(
        &mut self,
        slot_idx: usize,
        texture_id: u32,
    ) -> Option<String> {
        let tex = self
            .document
            .skeleton
            .textures
            .iter()
            .find(|t| t.id == texture_id)?
            .clone();
        if slot_idx >= self.document.skeleton.slots.len() {
            return None;
        }
        let existing = self.slot_attachment_names(slot_idx);
        let base_name = if tex.name.trim().is_empty() {
            format!("mouth_tex_{texture_id}")
        } else {
            tex.name.trim().to_string()
        };
        let mut att_name = base_name.clone();
        let mut seq = 2usize;
        while existing.contains(&att_name) {
            att_name = format!("{base_name}_{seq}");
            seq += 1;
        }

        // 继承插槽默认区域附件的位置与旋转，确保切口型时嘴巴稳稳对齐在同一处
        let (x, y, rotation, width, height, color) = match self.document.skeleton.slots[slot_idx].attachment.as_ref() {
            Some(Attachment::Region(r)) => (
                r.x,
                r.y,
                r.rotation,
                tex.width.max(1) as f32,
                tex.height.max(1) as f32,
                r.color,
            ),
            _ => (
                0.0,
                0.0,
                0.0,
                tex.width.max(1) as f32,
                tex.height.max(1) as f32,
                Color::WHITE,
            ),
        };

        self.push_history_snapshot();
        self.document.skeleton.slots[slot_idx]
            .extra_attachments
            .push(Attachment::Region(RegionAttachment {
                name: att_name.clone(),
                texture_id,
                x,
                y,
                rotation,
                width,
                height,
                uv: [0.0, 0.0, 1.0, 1.0],
                color,
                sequence: None,
            }));
        self.auto_match_lipsync_slot_attachments();
        self.refresh_pose();
        self.status_message = format!(
            "已向插槽 '{}' 添加备选嘴型附件 '{}'",
            self.document.skeleton.slots[slot_idx].name, att_name
        );
        Some(att_name)
    }

    // 对当前选中的音轨执行实时口型分析（供面板波形预览与正式写帧复用）
    pub fn analyze_selected_lipsync_audio(&mut self) -> Option<std::sync::Arc<LipSyncAnalysis>> {
        let state = &self.panels.lipsync;
        let track = self.document.skeleton.audio_tracks.get(state.audio_track_idx)?;
        self.audio.lipsync_analysis(&track.path, state.config)
    }

    // 将口型分析结果正式写入当前动画轨道（自动进入动画模式并记录撤销快照）
    pub fn apply_lipsync_to_animation(&mut self) -> usize {
        let state = &self.panels.lipsync;
        let skeleton = &self.document.skeleton;
        let Some(track) = skeleton.audio_tracks.get(state.audio_track_idx) else {
            self.status_message = "请先导入一段 WAV 参考音频".to_string();
            return 0;
        };
        let target = match state.target_mode {
            LipSyncTargetMode::SlotAttachment => skeleton.slots.get(state.slot_idx).map(|s| s.name.as_str()),
            LipSyncTargetMode::BoneChannel => skeleton.bones.get(state.bone_idx).map(|b| b.name.as_str()),
        };
        let Some(target) = target else {
            self.status_message = match state.target_mode {
                LipSyncTargetMode::SlotAttachment => "请选择有效的嘴部插槽",
                LipSyncTargetMode::BoneChannel => "请选择有效的驱动骨骼",
            }.to_string();
            return 0;
        };
        let Some(analysis) = self.audio.lipsync_analysis(&track.path, state.config) else {
            self.status_message = format!("无法解码参考音频 '{}'", track.name);
            return 0;
        };
        let offset = track.start_time;
        let clip_start = offset.max(0.0);
        let audio_end = offset + analysis.duration_sec;
        let anim_idx = self.document.instance.current_animation.unwrap_or(0);
        let clip_end = match skeleton.animations.get(anim_idx) {
            Some(anim) if !state.auto_extend_duration => audio_end.min(anim.duration),
            _ => audio_end,
        };
        if clip_end <= clip_start || analysis.frames.is_empty() {
            self.status_message = "音频在当前动画范围内没有可生成的口型关键帧".to_string();
            return 0;
        }
        let keys = match state.target_mode {
            LipSyncTargetMode::SlotAttachment => GeneratedKeys::attachments(state, &skeleton.slots[state.slot_idx], &analysis, offset, clip_end),
            LipSyncTargetMode::BoneChannel => GeneratedKeys::bone(state, &analysis, offset, clip_end),
        };
        let written = keys.len();
        if written == 0 {
            self.status_message = "音频范围内没有可写入的口型关键帧".to_string();
            return 0;
        }
        let msg = match state.target_mode {
            LipSyncTargetMode::SlotAttachment => format!("已根据 '{}' 为插槽 '{target}' 生成 {written} 个口型附件关键帧", track.name),
            LipSyncTargetMode::BoneChannel => format!("已根据 '{}' 为骨骼 '{target}'（{}）生成 {written} 个口型关键帧", track.name, state.bone_channel.label_pair().0),
        };

        self.push_history_snapshot();
        self.clear_pending_manual_edits();
        self.view.mode = EditorMode::Animate;
        if self.document.skeleton.animations.is_empty() {
            self.document.skeleton.animations.push(Animation {
                name: "lipsync".to_string(),
                duration: clip_end.max(1.0),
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
        }
        let anim = &mut self.document.skeleton.animations[anim_idx];
        if clip_end > anim.duration {
            let old_duration = anim.duration;
            anim.duration = (clip_end * 100.0).ceil() / 100.0;
            for entry in self.document.instance.tracks.values_mut() {
                if entry.anim_index == anim_idx && entry.end == old_duration {
                    entry.end = anim.duration;
                }
            }
        }
        keys.apply(anim, &self.panels.lipsync, clip_start..=clip_end);
        if self.document.instance.current_animation.is_none() {
            self.document.instance.set_animation(&self.document.skeleton, Some(anim_idx), true);
        }
        self.refresh_pose();
        self.tutorial.push_event("lipsync_generated");
        self.status_message = msg;
        written
    }

    // 切换自动口型语音试听，播放中再次触发会立即停止并释放音频设备
    pub fn toggle_preview_play_lipsync(&mut self) {
        if self.document.playing {
            self.document.playing = false;
            self.stop_audio_playback();
            return;
        }
        let start = self
            .document
            .skeleton
            .audio_tracks
            .get(self.panels.lipsync.audio_track_idx)
            .map(|t| t.start_time.max(0.0))
            .unwrap_or(0.0);
        self.view.mode = EditorMode::Animate;
        self.seek_to_time(start);
        self.document.playing = true;
        self.sync_audio_playback();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::AudioClipTrack;
    use seric_pipeline::{DecodedAudio, LipSyncVisemeMode, compute_waveform_peaks};
    use std::f32::consts::PI;

    fn make_voiced_audio() -> DecodedAudio {
        let sr = 16000u32;
        let mut samples = Vec::new();
        // 0.2s 静音 -> 0.35s 元音 A -> 0.35s 元音 I -> 0.2s 静音
        samples.resize((sr as f32 * 0.2) as usize, 0.0);
        for i in 0..(sr as f32 * 0.35) as usize {
            let t = i as f32 / sr as f32;
            samples.push((2.0 * PI * 760.0 * t).sin() * 0.65 + (2.0 * PI * 1200.0 * t).sin() * 0.25);
        }
        for i in 0..(sr as f32 * 0.35) as usize {
            let t = i as f32 / sr as f32;
            samples.push((2.0 * PI * 300.0 * t).sin() * 0.35 + (2.0 * PI * 2300.0 * t).sin() * 0.55);
        }
        samples.extend(std::iter::repeat_n(0.0, (sr as f32 * 0.2) as usize));
        let peaks = compute_waveform_peaks(&samples, 128);
        DecodedAudio {
            sample_rate: sr,
            channels: 1,
            duration_sec: samples.len() as f32 / sr as f32,
            mono_samples: samples,
            peaks,
        }
    }

    #[test]
    fn lipsync_generates_spine_slot_attachment_and_bone_keys() {
        let mut app = SericApp::new();
        let fake_path = "virtual_voice_test.wav".to_string();
        app.audio.store_waveform(fake_path.clone(), make_voiced_audio());
        app.document.skeleton.audio_tracks.push(AudioClipTrack {
            name: "voice".to_string(),
            path: fake_path,
            start_time: 0.1,
            volume: 1.0,
            muted: false,
            bpm: 120.0,
        });

        // 给 0 号插槽挂接标准 Spine 嘴型附件
        let slot_idx = 0;
        let tex_id = app.document.skeleton.textures.first().map(|t| t.id).unwrap_or(0);
        for name in ["mouth_closed", "mouth_A", "mouth_I", "mouth_U", "mouth_E", "mouth_O"] {
            app.document.skeleton.slots[slot_idx]
                .extra_attachments
                .push(Attachment::Region(RegionAttachment {
                    name: name.to_string(),
                    texture_id: tex_id,
                    x: 0.0,
                    y: 0.0,
                    rotation: 0.0,
                    width: 32.0,
                    height: 32.0,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    color: Color::WHITE,
                    sequence: None,
                }));
        }

        app.open_lipsync_window(Some(0));
        app.panels.lipsync.slot_idx = slot_idx;
        app.panels.lipsync.config.viseme_mode = LipSyncVisemeMode::Vowel6;
        app.auto_match_lipsync_slot_attachments();
        app.panels.lipsync.target_mode = LipSyncTargetMode::SlotAttachment;
        let slot_written = app.apply_lipsync_to_animation();
        assert!(slot_written >= 3);

        let anim_idx = app.document.instance.current_animation.unwrap();
        let st = app.document.skeleton.animations[anim_idx]
            .slot_tracks
            .iter()
            .find(|t| t.slot_index == slot_idx)
            .expect("应已写入嘴部插槽附件轨道");
        assert_eq!(st.attachment.len(), slot_written);
        assert_eq!(st.attachment.last().unwrap().name.as_deref(), Some("mouth_closed"));

        // 切换到骨骼通道驱动并验证写入简化后的 TranslateY 包络帧
        app.panels.lipsync.target_mode = LipSyncTargetMode::BoneChannel;
        app.panels.lipsync.bone_idx = 0;
        app.panels.lipsync.bone_channel = LipSyncBoneChannel::TranslateY;
        app.panels.lipsync.bone_closed_value = 0.0;
        app.panels.lipsync.bone_open_value = -15.0;
        let bone_written = app.apply_lipsync_to_animation();
        assert!(bone_written >= 3);
        let bt = app.document.skeleton.animations[anim_idx]
            .bone_tracks
            .iter()
            .find(|t| t.bone_index == 0)
            .expect("应已写入骨骼位移轨道");
        assert!(bt.translate.iter().any(|k| k.y < -5.0));
    }
}
