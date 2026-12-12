// 时间轴参考音频波形缓存、节拍吸附辅助与桌面原生音频预览播放

use super::SericApp;
use seric_core::AudioClipTrack;
use seric_pipeline::{DecodedAudio, LipSyncAnalysis, LipSyncConfig, analyze_audio_lipsync, load_wav_audio};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
#[cfg(windows)]
#[path = "wave_output.rs"]
mod wave_output;
#[cfg(not(windows))]
#[path = "desktop_audio.rs"]
mod wave_output;

// 编辑器音频波形与节拍对拍状态
pub struct AudioRuntime {
    waveforms: HashMap<String, DecodedAudio>,
    lipsync: Option<CachedLipSync>,
    pub load_errors: HashMap<String, String>,
    output: Option<wave_output::WaveOutput>,
    playback_key: Option<u64>,
    last_time: f32,
    pub show_beats: bool,
    pub beat_snap: bool,
}

//预览和写帧共用当前音源的分析结果，换源或换参数时重算。
struct CachedLipSync {
    path: String,
    config: LipSyncConfig,
    analysis: Arc<LipSyncAnalysis>,
}

impl Default for AudioRuntime {
    fn default() -> Self {
        Self {
            waveforms: HashMap::new(),
            lipsync: None,
            load_errors: HashMap::new(),
            output: None,
            playback_key: None,
            last_time: 0.0,
            show_beats: true,
            beat_snap: false,
        }
    }
}

impl AudioRuntime {
    //绘制波形时直接借用已解码的音频。
    pub fn waveform(&self, path: &str) -> Option<&DecodedAudio> {
        self.waveforms.get(path)
    }

    //重新导入同一路径时，让播放队列和口型预览使用新的采样数据。
    pub(super) fn store_waveform(&mut self, path: String, audio: DecodedAudio) {
        self.load_errors.remove(&path);
        if self.lipsync.as_ref().is_some_and(|cache| cache.path == path) {
            self.lipsync = None;
        }
        if self.waveforms.insert(path, audio).is_some() {
            self.playback_key = None;
        }
    }

    //仅在音源或参数变化时分析，调用者共享同一份逐帧结果。
    pub(super) fn lipsync_analysis(&mut self, path: &str, config: LipSyncConfig) -> Option<Arc<LipSyncAnalysis>> {
        if let Some(cached) = &self.lipsync
            && cached.path == path && cached.config == config
        {
            return Some(Arc::clone(&cached.analysis));
        }
        let analysis = Arc::new(analyze_audio_lipsync(self.ensure_waveform(path)?, config));
        self.lipsync = Some(CachedLipSync { path: path.to_owned(), config, analysis: Arc::clone(&analysis) });
        Some(analysis)
    }

    // 按路径懒加载并缓存 WAV 波形峰值，避免时间轴每帧重复读盘
    pub fn ensure_waveform(&mut self, path: &str) -> Option<&DecodedAudio> {
        if path.is_empty() {
            return None;
        }
        if !self.waveforms.contains_key(path) && !self.load_errors.contains_key(path) {
            match load_wav_audio(Path::new(path)) {
                Ok(decoded) => {
                    self.store_waveform(path.to_owned(), decoded);
                }
                Err(err) => {
                    self.load_errors.insert(path.to_string(), err);
                }
            }
        }
        self.waveforms.get(path)
    }

    // 若开启节拍吸附，将时间点对齐到最近的节拍（支持半拍细分）
    pub fn snap_time(&self, t: f32, bpm: f32, start: f32) -> f32 {
        if !self.beat_snap || bpm <= 1.0 {
            return t;
        }
        let step = 30.0 / bpm.clamp(30.0, 300.0); // 八分音符（半拍）网格
        start + ((t - start) / step).round() * step
    }
}

impl SericApp {
    // 弹窗导入本地 WAV 参考音频轨道
    pub fn import_audio_clip_dialog(&mut self, ctx: &eframe::egui::Context) {
        let picked = rfd::FileDialog::new()
            .add_filter("WAV 音频文件", &["wav"])
            .pick_file();
        Self::reset_focus_after_dialog(ctx);
        let Some(path) = picked else {
            return;
        };
        let path_str = path.to_string_lossy().into_owned();
        match load_wav_audio(&path) {
            Ok(decoded) => {
                let dur = decoded.duration_sec;
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "参考音频".to_string());
                self.push_history_snapshot();
                self.document.skeleton.audio_tracks.push(AudioClipTrack {
                    name: name.clone(),
                    path: path_str.clone(),
                    start_time: 0.0,
                    volume: 1.0,
                    muted: false,
                    bpm: 120.0,
                });
                self.audio.store_waveform(path_str, decoded);
                self.tutorial.push_event("audio_loaded");
                self.status_message = format!("已导入参考音频 '{name}'（{dur:.2}s）");
            }
            Err(err) => self.status_message = err,
        }
    }

    // 载入内置合成的 AIUEO 示范测试音频（无需本地 WAV 即可直接测试波形、节拍与自动口型）
    pub fn load_builtin_demo_audio(&mut self) {
        let wav_path = std::env::temp_dir().join("seric_demo_voice_aiueo.wav");
        let wav_bytes = seric_pipeline::synthesize_demo_voice_wav();
        if let Err(err) = seric_pipeline::write_file_atomic(&wav_path, &wav_bytes) {
            self.status_message = format!("写入内置测试音频失败: {err}");
            return;
        }
        let path_str = wav_path.to_string_lossy().into_owned();
        let decoded = match seric_pipeline::decode_wav_bytes(&wav_bytes) {
            Ok(d) => d,
            Err(err) => {
                self.status_message = format!("解码内置测试音频失败: {err}");
                return;
            }
        };
        let dur = decoded.duration_sec;
        let track_name = "内置测试音频 (AIUEO)".to_string();
        self.push_history_snapshot();
        let track_idx = if let Some(existing) = self
            .document
            .skeleton
            .audio_tracks
            .iter_mut()
            .position(|t| t.path == path_str || t.name == track_name)
        {
            self.document.skeleton.audio_tracks[existing].path = path_str.clone();
            self.document.skeleton.audio_tracks[existing].muted = false;
            self.document.skeleton.audio_tracks[existing].bpm = 120.0;
            existing
        } else {
            self.document.skeleton.audio_tracks.push(AudioClipTrack {
                name: track_name.clone(),
                path: path_str.clone(),
                start_time: 0.0,
                volume: 1.0,
                muted: false,
                bpm: 120.0,
            });
            self.document.skeleton.audio_tracks.len() - 1
        };
        self.audio.store_waveform(path_str, decoded);
        self.audio.show_beats = true;
        self.panels.lipsync.audio_track_idx = track_idx;
        self.tutorial.push_event("audio_loaded");
        self.status_message = format!("已载入内置测试音频（AIUEO 五元音 · {dur:.2}s · 120 BPM）");
    }

    //按当前时间、起点、音量和静音状态混合并流式预览全部音轨。
    pub fn sync_audio_playback(&mut self) {
        if !self.document.playing || self.view.mode != super::EditorMode::Animate {
            self.stop_audio_playback();
            return;
        }
        use std::hash::{Hash, Hasher};
        let tracks = &self.document.skeleton.audio_tracks;
        if !tracks.iter().any(|t| !t.muted && t.volume > 0.0) {
            self.stop_audio_playback();
            return;
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.document.instance.current_animation.hash(&mut hash);
        let speed = self.document.dopesheet.playback_speed.clamp(0.1, 4.0);
        speed.to_bits().hash(&mut hash);
        for t in tracks.iter().filter(|t| !t.muted && t.volume > 0.0) {
            (&t.path, t.start_time.to_bits(), t.volume.to_bits()).hash(&mut hash);
        }
        let key = hash.finish();
        //设备游标以实际播放秒数计，采样时再映射到动画时间。
        let time = self.document.instance.time / speed;
        let duration = self.current_duration() / speed;
        let restart = self.audio.playback_key != Some(key)
            || time < self.audio.last_time
            || self
                .audio
                .output
                .as_ref()
                .is_some_and(|s| (time * s.rate() as f32).round() as u64 > s.cursor + u64::from(s.rate() / 20));
        self.audio.last_time = time;
        if restart {
            self.audio.output = None;
            self.audio.playback_key = Some(key);
            for t in tracks.iter().filter(|t| !t.muted && t.volume > 0.0) {
                if self.audio.ensure_waveform(&t.path).is_none() {
                    self.status_message = self
                        .audio
                        .load_errors
                        .get(&t.path)
                        .cloned()
                        .unwrap_or_else(|| "缺少音轨路径".into());
                    return;
                }
            }
            match wave_output::WaveOutput::open(time) {
                Ok(stream) => self.audio.output = Some(stream),
                Err(message) => {
                    self.status_message = message;
                    return;
                }
            }
        }
        if let Some(stream) = &mut self.audio.output {
            let rate = stream.rate();
            let end = (duration * rate as f32).ceil() as u64;
            let result = stream.queue(end, |start, output| {
                mix_samples(
                    tracks,
                    &self.audio.waveforms,
                    start,
                    rate,
                    speed,
                    output,
                )
            });
            if let Err(message) = result {
                self.status_message = message;
                self.audio.output = None;
            }
        }
    }

    //暂停、换工程或离开编辑器时归还设备和排队的样本。
    pub fn stop_audio_playback(&mut self) {
        self.audio.output = None;
        self.audio.playback_key = None;
        self.audio.last_time = 0.0;
    }
}

//对齐各音轨的采样率和时间偏移，在固定长度的输出段中合成 PCM。
fn mix_samples(
    tracks: &[AudioClipTrack],
    audio: &HashMap<String, DecodedAudio>,
    start: u64,
    rate: u32,
    speed: f32,
    output: &mut [i16],
) {
    let mut mix = [0.0f32; 2048];
    let mix = &mut mix[..output.len()];
    for track in tracks.iter().filter(|t| !t.muted && t.volume > 0.0) {
        let Some(wav) = audio.get(&track.path) else {
            continue;
        };
        let ratio = f64::from(wav.sample_rate) * f64::from(speed) / f64::from(rate);
        let base = (start as f64 * f64::from(speed) / f64::from(rate) - f64::from(track.start_time))
            * f64::from(wav.sample_rate);
        for (j, sum) in mix.iter_mut().enumerate() {
            let position = base + j as f64 * ratio;
            if position < 0.0 {
                continue;
            }
            let i = position as usize;
            let Some(&v) = wav.mono_samples.get(i) else {
                break;
            };
            let next = wav.mono_samples.get(i + 1).copied().unwrap_or(v);
            *sum += (v + (next - v) * position.fract() as f32) * track.volume;
        }
    }
    for (out, value) in output.iter_mut().zip(mix) {
        *out = (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    //延迟启动的轨道参与混音，静音轨道不会改变结果。
    #[test]
    fn mix_honors_clip_start_gain_and_mute() {
        let pcm = seric_pipeline::encode_mono_wav_16bit(&[0.5; 4], 4);
        let audio = HashMap::from([("a".into(), seric_pipeline::decode_wav_bytes(&pcm).unwrap())]);
        let track = AudioClipTrack {
            name: "a".into(),
            path: "a".into(),
            start_time: 0.0,
            volume: 0.5,
            muted: false,
            bpm: 120.0,
        };
        let tracks = [
            track.clone(),
            AudioClipTrack {
                start_time: 0.5,
                ..track.clone()
            },
            AudioClipTrack {
                muted: true,
                ..track
            },
        ];
        let mut out = [0; 6];
        mix_samples(&tracks, &audio, 0, 4, 1.0, &mut out);
        assert_eq!(out, [8192, 8192, 16384, 16384, 8192, 8192]);
    }
}
