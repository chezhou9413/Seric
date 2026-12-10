// 纯 Rust 原生 APNG 动图、FFmpeg 动态 WebP 与独立雪碧图（PNG + JSON 清单）导出器

use super::rasterizer::{ExportOptions, check_image_size, render_animation_frames, validate_options};
use super::video_export::ffmpeg_path;
use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder, RgbaImage};
use seric_core::SkeletonData;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

// 导出全彩 8-bit 透明通道 APNG 动图（无需外部依赖，直接组装标准 acTL/fcTL/fdAT 块）
pub fn export_apng(
    skeleton: &SkeletonData,
    opts: ExportOptions,
    out_path: &Path,
) -> Result<usize, String> {
    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 APNG 输出目录失败: {e}"))?;
    }
    let mut frames: Vec<RgbaImage> = Vec::new();
    let (fps, frame_count) = render_animation_frames(skeleton, &opts, 60, |_i, img| {
        frames.push(img);
        Ok(())
    })?;
    if frames.is_empty() {
        return Err("没有可编码的动画帧".to_string());
    }

    let width = opts.width;
    let height = opts.height;
    let delay_den = fps.clamp(1, 60) as u16;
    let delay_num = 1u16;
    let num_plays = u32::from(opts.gif_repeat);

    let mut out = Vec::with_capacity(frames.len() * (width as usize * height as usize / 8).max(1024));
    out.extend_from_slice(&PNG_SIG);

    let mut seq_num: u32 = 0;
    for (idx, img) in frames.iter().enumerate() {
        let mut png_buf = Vec::new();
        PngEncoder::new(&mut png_buf)
            .write_image(img.as_raw(), width, height, ColorType::Rgba8.into())
            .map_err(|e| format!("编码 APNG 第 {} 帧失败: {e}", idx + 1))?;
        let (ihdr, idats) = extract_png_ihdr_and_idat(&png_buf)?;

        if idx == 0 {
            write_chunk(&mut out, *b"IHDR", &ihdr);
            let mut actl = Vec::with_capacity(8);
            actl.extend_from_slice(&(frame_count as u32).to_be_bytes());
            actl.extend_from_slice(&num_plays.to_be_bytes());
            write_chunk(&mut out, *b"acTL", &actl);
        }

        // 每帧控制块 fcTL（dispose_op=1 背景清空，blend_op=0 直接覆盖，避免残影叠加）
        let mut fctl = Vec::with_capacity(26);
        fctl.extend_from_slice(&seq_num.to_be_bytes());
        seq_num += 1;
        fctl.extend_from_slice(&width.to_be_bytes());
        fctl.extend_from_slice(&height.to_be_bytes());
        fctl.extend_from_slice(&0u32.to_be_bytes());
        fctl.extend_from_slice(&0u32.to_be_bytes());
        fctl.extend_from_slice(&delay_num.to_be_bytes());
        fctl.extend_from_slice(&delay_den.to_be_bytes());
        fctl.push(1);
        fctl.push(0);
        write_chunk(&mut out, *b"fcTL", &fctl);

        if idx == 0 {
            for idat in idats {
                write_chunk(&mut out, *b"IDAT", &idat);
            }
        } else {
            for idat in idats {
                let mut fdat = Vec::with_capacity(4 + idat.len());
                fdat.extend_from_slice(&seq_num.to_be_bytes());
                seq_num += 1;
                fdat.extend_from_slice(&idat);
                write_chunk(&mut out, *b"fdAT", &fdat);
            }
        }
    }
    write_chunk(&mut out, *b"IEND", &[]);
    crate::write_file_atomic(out_path, &out).map_err(|e| format!("写入 APNG 文件失败: {e}"))?;
    Ok(frame_count)
}

// 导出动态 WebP 动图（经系统 FFmpeg libwebp_anim 流式编码，支持透明背景与高压缩比）
pub fn export_animated_webp(
    skeleton: &SkeletonData,
    opts: ExportOptions,
    out_path: &Path,
) -> Result<usize, String> {
    let ffmpeg = ffmpeg_path().ok_or_else(|| {
        "导出动态 WebP 需要系统 PATH 中可用的 FFmpeg（带 libwebp 编码器）；无 FFmpeg 时可改用纯内置 APNG 或 GIF 动图。".to_string()
    })?;
    validate_options(&opts)?;
    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 WebP 输出目录失败: {e}"))?;
    }

    let fps = opts.fps.clamp(1, 60);
    let size = format!("{}x{}", opts.width, opts.height);
    let tmp = out_path.with_extension("webp.tmp.webp");
    let mut cmd = Command::new(ffmpeg);
    cmd.args([
        "-y",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &size,
        "-r",
        &fps.to_string(),
        "-i",
        "-",
        "-c:v",
        "libwebp_anim",
        "-lossless",
        "0",
        "-quality",
        "88",
        "-loop",
        &opts.gif_repeat.to_string(),
    ])
    .arg(&tmp)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 FFmpeg 编码 WebP 失败: {e}"))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法打开 FFmpeg 标准输入管道".to_string())?;
    let mut stderr = child.stderr.take();

    let render_res = render_animation_frames(skeleton, &opts, 60, |_i, img| {
        stdin
            .write_all(img.as_raw())
            .map_err(|e| format!("向 FFmpeg 写入 WebP 帧失败: {e}"))
    });
    drop(stdin);

    let mut err_text = String::new();
    if let Some(ref mut se) = stderr {
        let _ = se.read_to_string(&mut err_text);
    }
    let status = child
        .wait()
        .map_err(|e| format!("等待 FFmpeg 退出失败: {e}"))?;

    match render_res {
        Ok((_, count)) if status.success() => {
            std::fs::rename(&tmp, out_path).or_else(|_| {
                std::fs::copy(&tmp, out_path)?;
                std::fs::remove_file(&tmp)
            }).map_err(|e| format!("保存 WebP 文件失败: {e}"))?;
            Ok(count)
        }
        Ok(_) => {
            let _ = std::fs::remove_file(&tmp);
            Err(format!("FFmpeg 编码 WebP 失败：{}", err_text.lines().last().unwrap_or("未知错误")))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

// 单独导出单张雪碧图 PNG 与配套帧坐标清单 JSON（不散落零碎单帧文件）
pub fn export_spritesheet(
    skeleton: &SkeletonData,
    opts: ExportOptions,
    out_png: &Path,
) -> Result<(usize, u32, u32), String> {
    if let Some(parent) = out_png.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建雪碧图输出目录失败: {e}"))?;
    }
    let mut frames: Vec<RgbaImage> = Vec::new();
    let (fps, frame_count) = render_animation_frames(skeleton, &opts, 120, |_i, img| {
        frames.push(img);
        Ok(())
    })?;
    if frames.is_empty() {
        return Err("没有可拼接的雪碧图帧".to_string());
    }
    let cols = if opts.spritesheet_cols > 0 {
        opts.spritesheet_cols.min(frame_count as u32).max(1)
    } else {
        (frame_count as f32).sqrt().ceil().max(1.0) as u32
    };
    let rows = (frame_count as u32).div_ceil(cols);
    let sheet_w = opts
        .width
        .checked_mul(cols)
        .ok_or_else(|| "雪碧图宽度溢出".to_string())?;
    let sheet_h = opts
        .height
        .checked_mul(rows)
        .ok_or_else(|| "雪碧图高度溢出".to_string())?;
    check_image_size(sheet_w, sheet_h)?;

    let mut sheet = RgbaImage::new(sheet_w, sheet_h);
    for (i, frame) in frames.iter().enumerate() {
        let ix = i as u32;
        image::imageops::replace(
            &mut sheet,
            frame,
            i64::from((ix % cols) * opts.width),
            i64::from((ix / cols) * opts.height),
        );
    }
    sheet
        .save(out_png)
        .map_err(|e| format!("写入雪碧图 '{}' 失败: {e}", out_png.display()))?;

    let image_name = out_png
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "spritesheet.png".to_string());
    let meta_frames: Vec<_> = (0..frame_count as u32)
        .map(|i| {
            serde_json::json!({
                "index": i,
                "x": (i % cols) * opts.width,
                "y": (i / cols) * opts.height,
                "w": opts.width,
                "h": opts.height
            })
        })
        .collect();
    let meta = serde_json::json!({
        "image": image_name,
        "fps": fps,
        "frame_width": opts.width,
        "frame_height": opts.height,
        "columns": cols,
        "rows": rows,
        "frame_count": frame_count,
        "frames": meta_frames
    });
    let json_path = out_png.with_extension("json");
    crate::write_file_atomic(
        json_path,
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("写入雪碧图清单失败: {e}"))?;
    Ok((frame_count, sheet_w, sheet_h))
}

fn extract_png_ihdr_and_idat(bytes: &[u8]) -> Result<(Vec<u8>, Vec<Vec<u8>>), String> {
    if bytes.len() < 8 || bytes[0..8] != PNG_SIG {
        return Err("无效的 PNG 帧数据".to_string());
    }
    let mut pos = 8usize;
    let mut ihdr = None;
    let mut idats = Vec::new();
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.checked_add(len).ok_or_else(|| "PNG 块长度溢出".to_string())?;
        if data_end + 4 > bytes.len() {
            return Err("PNG 块被截断".to_string());
        }
        let payload = &bytes[data_start..data_end];
        if kind == b"IHDR" {
            ihdr = Some(payload.to_vec());
        } else if kind == b"IDAT" {
            idats.push(payload.to_vec());
        } else if kind == b"IEND" {
            break;
        }
        pos = data_end + 4;
    }
    let ihdr = ihdr.ok_or_else(|| "PNG 帧缺少 IHDR 块".to_string())?;
    Ok((ihdr, idats))
}

fn write_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let crc = crc32_ieee(&kind, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32_ieee(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in kind.iter().chain(data.iter()) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::demo::create_demo_skeleton;

    // 原生 APNG 应写出有效签名与 acTL/fcTL/fdAT 块，雪碧图与裁剪框应输出精准尺寸
    #[test]
    fn apng_spritesheet_and_crop_bounds_export_cleanly() {
        let skel = create_demo_skeleton();
        let dir = tempfile::tempdir().expect("tempdir");

        let apng_path = dir.path().join("demo.png");
        let mut opts = ExportOptions {
            anim_index: 0,
            fps: 8,
            width: 64,
            height: 64,
            physics_warmup: false,
            crop_bounds: Some([-120.0, -40.0, 120.0, 200.0]),
            ..Default::default()
        };
        let frames = export_apng(&skel, opts.clone(), &apng_path).expect("export apng");
        assert!(frames >= 2);
        let bytes = std::fs::read(&apng_path).expect("read apng");
        assert_eq!(&bytes[0..8], &PNG_SIG);
        assert!(bytes.windows(4).any(|w| w == b"acTL"));
        assert!(bytes.windows(4).any(|w| w == b"fcTL"));
        assert!(bytes.windows(4).any(|w| w == b"fdAT"));

        opts.spritesheet_cols = 4;
        let sheet_path = dir.path().join("demo_sheet.png");
        let (cnt, sw, sh) = export_spritesheet(&skel, opts, &sheet_path).expect("export sheet");
        assert_eq!(cnt, frames);
        assert_eq!(sw, 64 * 4.min(cnt as u32));
        assert!(sh >= 64);
        assert!(sheet_path.with_extension("json").is_file());

        // 仅含内置粒子发射器的骨架也应光栅化出有效非透明像素并成功导出 PNG
        let mut p_skel = seric_core::SkeletonData {
            name: "fx_only".to_string(),
            bones: vec![seric_core::BoneData {
                name: "root".to_string(),
                parent: None,
                length: 20.0,
                inherit: Default::default(),
                setup: Default::default(),
                control: None,
            }],
            slots: vec![seric_core::SlotData {
                name: "sparks".to_string(),
                bone_index: 0,
                attachment: Some(seric_core::Attachment::Particle(
                    seric_core::ParticleAttachment::from_preset(
                        "sparks",
                        seric_core::ParticlePreset::GlowDust,
                    ),
                )),
                extra_attachments: Vec::new(),
                color: seric_core::Color::WHITE,
                dark_color: seric_core::Color::BLACK_ZERO,
                blend_mode: seric_core::BlendMode::Additive,
                visible: true,
            }],
            animations: vec![seric_core::Animation {
                name: "idle".to_string(),
                duration: 1.0,
                ..Default::default()
            }],
            skins: Vec::new(),
            constraints: Vec::new(),
            textures: Vec::new(),
            draw_order_groups: Vec::new(),
            hierarchy_groups: Vec::new(),
            control_pins: Vec::new(),
            audio_tracks: Vec::new(),
            blend_pads: Vec::new(),
            state_machine: None,
            auto_mesh_settings: Default::default(),
            update_order: vec![0],
            topology_revision: 1,
        };
        seric_core::compile_skeleton(&mut p_skel).expect("compile particle skeleton");
        let p_png = dir.path().join("particle_frame.png");
        let p_opts = ExportOptions {
            anim_index: 0,
            fps: 12,
            width: 96,
            height: 96,
            bg_rgba: [0, 0, 0, 0],
            crop_bounds: Some([-80.0, -80.0, 80.0, 80.0]),
            ..Default::default()
        };
        crate::output::rasterizer::export_single_frame(&p_skel, p_opts, 0.2, &p_png)
            .expect("export particle frame");
        let img = image::open(&p_png).expect("open particle frame").to_rgba8();
        let lit_pixels = img.pixels().filter(|px| px[3] > 10).count();
        assert!(lit_pixels > 20, "粒子帧应渲染出明显发光像素，实际: {lit_pixels}");
    }
}
