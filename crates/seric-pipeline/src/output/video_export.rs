//将动画按帧送入视频编码器，成功结束后才替换目标文件。

use super::rasterizer::{
    ExportOptions, compute_time_plan, render_animation_frames, validate_options,
};
use seric_core::SkeletonData;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

//导出中心提供的视频容器。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VideoFormat {
    #[default]
    NativeAvi,
    Mp4H264,
    WebmAlpha,
}

impl VideoFormat {
    //返回交付文件扩展名。
    pub fn extension(self) -> &'static str {
        match self {
            Self::NativeAvi => "avi",
            Self::Mp4H264 => "mp4",
            Self::WebmAlpha => "webm",
        }
    }
}

//在当前进程的搜索路径里定位编码器，绘制参数页时无需反复启动进程。
pub(super) fn ffmpeg_path() -> Option<&'static Path> {
    static FFMPEG: OnceLock<Option<PathBuf>> = OnceLock::new();
    FFMPEG
        .get_or_init(|| {
            std::env::split_paths(&std::env::var_os("PATH")?)
                .map(|dir| {
                    dir.join(if cfg!(windows) {
                        "ffmpeg.exe"
                    } else {
                        "ffmpeg"
                    })
                })
                .find(|path| path.is_file())
        })
        .as_deref()
}

//供界面显示可用的编码格式。
pub fn is_ffmpeg_available() -> bool {
    ffmpeg_path().is_some()
}

//验证参数并按选定格式写入视频。
pub fn export_video(
    skeleton: &SkeletonData,
    opts: ExportOptions,
    format: VideoFormat,
    path: &Path,
) -> Result<usize, String> {
    validate_options(&opts)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建视频目录失败：{e}"))?;
    }
    if format == VideoFormat::NativeAvi {
        return super::avi::export_avi(skeleton, &opts, path);
    }
    let program =
        ffmpeg_path().ok_or("未找到 FFmpeg。将 ffmpeg 加入 PATH 并重启编辑器，或选择原生 AVI")?;
    let anim = skeleton
        .animations
        .get(opts.anim_index)
        .ok_or("视频动画索引越界")?;
    let (fps, start, span, _, frames) = compute_time_plan(anim.duration, &opts, 60);
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args([
        "-hide_banner",
        "-nostdin",
        "-loglevel",
        "error",
        "-nostats",
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgba",
        "-video_size",
        &format!("{}x{}", opts.width, opts.height),
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
    ]);
    let mut filters = Vec::new();
    let mut labels = String::new();
    let speed = opts.speed_scale.clamp(0.25, 4.0);
    for track in skeleton
        .audio_tracks
        .iter()
        .filter(|a| !a.muted && a.volume > 0.0 && a.start_time < start + span)
    {
        if !Path::new(&track.path).is_file() {
            return Err(format!("找不到音轨「{}」：{}", track.name, track.path));
        }
        cmd.arg("-i").arg(&track.path);
        let input = filters.len() + 1;
        let trim = (start - track.start_time).max(0.0);
        let end = start + span - track.start_time;
        let delay = ((track.start_time - start).max(0.0) * 1000.0 / speed).round() as u64;
        let tempo = speed.sqrt();
        filters.push(format!("[{input}:a]atrim=start={trim}:end={end},asetpts=PTS-STARTPTS,volume={},atempo={tempo},atempo={tempo},adelay={delay}:all=1[a{input}]", track.volume));
        labels.push_str(&format!("[a{input}]"));
    }
    cmd.args(["-map", "0:v:0"]);
    if !filters.is_empty() {
        filters.push(format!(
            "{labels}amix=inputs={}:normalize=0,apad[mix]",
            filters.len()
        ));
        cmd.args([
            "-filter_complex",
            &filters.join(";"),
            "-map",
            "[mix]",
            "-shortest",
            "-c:a",
            if format == VideoFormat::Mp4H264 {
                "aac"
            } else {
                "libopus"
            },
        ]);
    }
    match format {
        VideoFormat::Mp4H264 => {
            cmd.args([
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-crf",
                "18",
                "-movflags",
                "frag_keyframe+empty_moov",
                "-f",
                "mp4",
            ]);
        }
        VideoFormat::WebmAlpha => {
            cmd.args([
                "-c:v",
                "libvpx-vp9",
                "-pix_fmt",
                "yuva420p",
                "-auto-alt-ref",
                "0",
                "-b:v",
                "0",
                "-crf",
                "26",
                "-f",
                "webm",
            ]);
        }
        VideoFormat::NativeAvi => unreachable!(),
    }
    cmd.arg("pipe:1")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped());
    crate::atomic_file::replace_file(path, |file| {
        cmd.stdout(Stdio::from(file.try_clone()?));
        encode_ffmpeg(&mut cmd, skeleton, &opts).map(|_| ())
    })
    .map_err(|e| format!("导出 {} 失败：{e}", path.display()))?;
    Ok(frames)
}

//视频与动态 WebP 共用管道管理，取消时也能唤醒阻塞的写入线程。
pub(super) fn encode_ffmpeg(
    cmd: &mut Command, skeleton: &SkeletonData, opts: &ExportOptions,
) -> io::Result<usize> {
    let mut child = cmd.stdin(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut input = child.stdin.take().expect("已配置编码器输入管道");
    let errors = child.stderr.take().expect("已配置编码器错误管道");
    std::thread::scope(|scope| {
        let diagnostics = scope.spawn(move || read_error_tail(errors));
        let writer = scope.spawn(move || {
            render_animation_frames(skeleton, opts, 60, |_, img| {
                input.write_all(img.as_raw()).map_err(|e| format!("写入编码器失败：{e}"))
            })
        });
        let status = if let Some(progress) = &opts.progress {
            loop {
                if let Some(status) = child.try_wait()? { break status; }
                if progress.cancelled() {
                    if let Err(err) = child.kill() && child.try_wait()?.is_none() { return Err(err); }
                    break child.wait()?;
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        } else {
            child.wait()?
        };
        let tail = diagnostics.join().map_err(|_| io::Error::other("编码器诊断线程中止"))??;
        let rendered = writer.join().map_err(|_| io::Error::other("渲染线程中止"))?;
        if opts.progress.as_ref().is_some_and(|p| p.cancelled()) {
            return Err(io::Error::other("导出已取消"));
        }
        if !status.success() {
            let reason = rendered.err().unwrap_or_default();
            return Err(io::Error::other(format!("{reason} FFmpeg {status}：{}", tail.trim())));
        }
        rendered.map(|(_, count)| count).map_err(io::Error::other)
    })
}

//持续读取错误管道以免阻塞编码器，只保留最后一段诊断。
fn read_error_tail(mut reader: impl Read) -> io::Result<String> {
    let mut tail = std::collections::VecDeque::with_capacity(8192);
    let mut buf = [0; 4096];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        tail.drain(..(tail.len() + n).saturating_sub(8192));
        tail.extend(&buf[..n]);
    }
    Ok(String::from_utf8_lossy(tail.make_contiguous()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    //在安装 FFmpeg 的验收机上编码两条有时间偏移的 WAV，并由 ffprobe 检查成片。
    #[test]
    #[ignore = "需要可用的 FFmpeg 和 ffprobe"]
    fn ffmpeg_output_has_video_and_mixed_audio() {
        let mut rig = seric_core::demo::create_demo_skeleton();
        let dir = std::env::temp_dir().join(format!("seric-encoder-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for i in 0..2 {
            let path = dir.join(format!("声音 {i}.wav"));
            let wave: Vec<_> = (0..4800)
                .map(|n| (n as f32 * (0.04 + i as f32 * 0.02)).sin() * 0.2)
                .collect();
            std::fs::write(&path, crate::encode_mono_wav_16bit(&wave, 16000)).unwrap();
            rig.audio_tracks.push(seric_core::AudioClipTrack {
                name: format!("轨道 {i}"),
                path: path.to_string_lossy().into_owned(),
                start_time: i as f32 * 0.15,
                volume: 0.5,
                muted: false,
                bpm: 120.0,
            });
        }
        for format in [VideoFormat::Mp4H264, VideoFormat::WebmAlpha] {
            let out = dir.join(format!("成片.{}", format.extension()));
            let options = ExportOptions {
                width: 64,
                height: 64,
                fps: 12,
                end_time: Some(0.65),
                physics_warmup: false,
                ..Default::default()
            };
            let frames = export_video(&rig, options, format, &out).unwrap();
            let report = Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-count_frames",
                    "-show_streams",
                    "-of",
                    "json",
                ])
                .arg(&out)
                .output()
                .unwrap();
            assert!(
                report.status.success(),
                "{}",
                String::from_utf8_lossy(&report.stderr)
            );
            let json: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
            let streams = json["streams"].as_array().unwrap();
            assert!(streams.iter().any(|s| s["codec_type"] == "audio"));
            assert!(streams.iter().any(|s| {
                s["codec_type"] == "video"
                    && s["nb_read_frames"]
                        .as_str()
                        .unwrap()
                        .parse::<usize>()
                        .unwrap()
                        == frames
            }));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
