// 纯 Rust 离线软件光栅化导出器（支持 PNG 序列帧、雪碧图、高清静帧与可配置 GIF 动图导出）

use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, Rgba, RgbaImage};
use seric_core::{BlendMode, Color, RenderVertex, SkeletonData, SkeletonInstance, build_render_data};
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

// 媒体光栅导出高级配置
#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub anim_index: usize,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub zoom: f32,
    pub bg_rgba: [u8; 4],
    pub auto_frame: bool,
    pub margin_ratio: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub start_time: Option<f32>,
    pub end_time: Option<f32>,
    pub speed_scale: f32,
    pub supersample: u32,
    pub gif_speed: i32,
    pub gif_repeat: u16,
    pub physics_warmup: bool,
    pub frame_prefix: String,
    pub frame_digits: usize,
    pub export_spritesheet: bool,
    pub spritesheet_cols: u32,
    // 可选世界空间导出裁剪框 [min_x, min_y, max_x, max_y]（优先于自动构图与手动平移）
    pub crop_bounds: Option<[f32; 4]>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            anim_index: 0,
            fps: 24,
            width: 512,
            height: 512,
            zoom: 1.5,
            bg_rgba: [0, 0, 0, 0],
            auto_frame: true,
            margin_ratio: 0.07,
            offset_x: 0.0,
            offset_y: 0.0,
            start_time: None,
            end_time: None,
            speed_scale: 1.0,
            supersample: 1,
            gif_speed: 10,
            gif_repeat: 0,
            physics_warmup: true,
            frame_prefix: "frame_".to_string(),
            frame_digits: 4,
            export_spritesheet: false,
            spritesheet_cols: 0,
            crop_bounds: None,
        }
    }
}

// 计算实际采样起止时间、步长与帧数
pub(super) fn compute_time_plan(anim_duration: f32, opts: &ExportOptions, max_fps: u32) -> (u32, f32, f32, f32, usize) {
    let fps = opts.fps.clamp(1, max_fps);
    let speed = opts.speed_scale.clamp(0.25, 4.0);
    let dur = anim_duration.max(0.01);
    let t_start = opts.start_time.unwrap_or(0.0).clamp(0.0, dur);
    let t_end = opts.end_time.unwrap_or(dur).clamp(t_start + 0.01, dur.max(t_start + 0.01));
    let span = (t_end - t_start).max(0.01);
    let out_dur = span / speed;
    let frame_count = ((out_dur * fps as f32).round() as usize).max(1);
    let sim_dt = span / frame_count as f32;
    (fps, t_start, span, sim_dt, frame_count)
}

// 导出指定动画为逐帧 PNG 序列（可选同时拼接输出雪碧图与元数据 JSON），返回导出的总帧数
pub fn export_png_sequence(
    skeleton: &SkeletonData,
    opts: ExportOptions,
    out_dir: &Path,
) -> Result<usize, String> {
    let prefix = opts.frame_prefix.trim();
    if prefix.contains(['/', '\\']) || Path::new(prefix).has_root() {
        return Err(format!("序列帧前缀不能包含目录：{prefix}"));
    }
    let anim = skeleton
        .animations
        .get(opts.anim_index)
        .ok_or_else(|| format!("无效动画索引: {}", opts.anim_index))?;
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;

    validate_options(&opts)?;
    let textures = load_cpu_textures(skeleton)?;
    let (fps, t_start, _span, sim_dt, frame_count) = compute_time_plan(anim.duration, &opts, 120);
    let mut sheet = opts.export_spritesheet.then(|| create_spritesheet(&opts, frame_count)).transpose()?;
    let framing = compute_framing(skeleton, opts.anim_index, t_start, frame_count, sim_dt, &opts);

    let mut inst = SkeletonInstance::new(skeleton);
    inst.set_animation(skeleton, Some(opts.anim_index), true);
    inst.evaluate_at(skeleton, t_start);
    if opts.physics_warmup && needs_sim_warmup(skeleton) {
        for _ in 0..frame_count {
            inst.update(skeleton, sim_dt);
        }
        inst.evaluate_at_preserving_sim(skeleton, t_start);
    }

    let prefix = if opts.frame_prefix.trim().is_empty() {
        "frame_"
    } else {
        opts.frame_prefix.trim()
    };
    let digits = opts.frame_digits.clamp(2, 6);

    for i in 0..frame_count {
        if i > 0 {
            inst.update(skeleton, sim_dt);
        }
        build_render_data(skeleton, &mut inst);
        let img = rasterize_frame_aa(&inst, &textures, &opts, framing);
        let path = out_dir.join(format!("{prefix}{:0digits$}.png", i + 1));
        img.save(&path)
            .map_err(|e| format!("写入帧图片 '{}' 失败: {e}", path.display()))?;
        if let Some((target, cols)) = &mut sheet {
            let ix = i as u32;
            image::imageops::replace(target, &img, i64::from(ix % *cols * opts.width), i64::from(ix / *cols * opts.height));
        }
    }
    if let Some((target, cols)) = sheet {
        write_spritesheet(&target, &opts, frame_count, cols, out_dir, prefix, fps)?;
    }

    Ok(frame_count)
}

// 导出指定动画为动态 GIF 文件（支持真实透明背景、自定义画质、循环次数与 2x 超采样），返回导出的总帧数
pub fn export_gif(
    skeleton: &SkeletonData,
    opts: ExportOptions,
    out_path: &Path,
) -> Result<usize, String> {
    let anim = skeleton
        .animations
        .get(opts.anim_index)
        .ok_or_else(|| format!("无效动画索引: {}", opts.anim_index))?;
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建输出目录失败：{e}"))?;
    }

    validate_options(&opts)?;
    let textures = load_cpu_textures(skeleton)?;
    let (fps, t_start, _span, sim_dt, frame_count) = compute_time_plan(anim.duration, &opts, 50);
    let delay_ms = (1000 / fps).max(20);
    let framing = compute_framing(skeleton, opts.anim_index, t_start, frame_count, sim_dt, &opts);

    let file = File::create(out_path).map_err(|e| format!("创建 GIF 文件失败: {e}"))?;
    let speed = opts.gif_speed.clamp(1, 30);
    let mut encoder = GifEncoder::new_with_speed(file, speed);
    let repeat = if opts.gif_repeat == 0 {
        Repeat::Infinite
    } else {
        Repeat::Finite(opts.gif_repeat)
    };
    encoder
        .set_repeat(repeat)
        .map_err(|e| format!("设置 GIF 循环失败: {e}"))?;

    let mut inst = SkeletonInstance::new(skeleton);
    inst.set_animation(skeleton, Some(opts.anim_index), true);
    inst.evaluate_at(skeleton, t_start);
    if opts.physics_warmup && needs_sim_warmup(skeleton) {
        for _ in 0..frame_count {
            inst.update(skeleton, sim_dt);
        }
        inst.evaluate_at_preserving_sim(skeleton, t_start);
    }

    let transparent_bg = opts.bg_rgba[3] == 0;
    for i in 0..frame_count {
        if i > 0 {
            inst.update(skeleton, sim_dt);
        }
        build_render_data(skeleton, &mut inst);
        let mut img = rasterize_frame_aa(&inst, &textures, &opts, framing);
        if transparent_bg {
            // GIF 仅支持 1-bit 透明通道，按阈值清理半透边缘避免黑边残影
            for p in img.pixels_mut() {
                if p[3] < 128 {
                    *p = Rgba([0, 0, 0, 0]);
                } else {
                    p[3] = 255;
                }
            }
        }
        let frame = Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(delay_ms, 1));
        encoder
            .encode_frame(frame)
            .map_err(|e| format!("编码 GIF 第 {} 帧失败: {e}", i + 1))?;
    }
    Ok(frame_count)
}

// 渲染指定动画在某一时间点的单帧 PNG（支持 2x 超采样与自定义构图）
pub fn export_single_frame(
    skeleton: &SkeletonData,
    opts: ExportOptions,
    time_sec: f32,
    out_png: &Path,
) -> Result<(u32, u32), String> {
    if let Some(parent) = out_png.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建输出目录失败: {e}"))?;
    }
    validate_options(&opts)?;
    let textures = load_cpu_textures(skeleton)?;
    let mut inst = SkeletonInstance::new(skeleton);
    let has_anim = opts.anim_index < skeleton.animations.len();
    if has_anim {
        inst.set_animation(skeleton, Some(opts.anim_index), true);
        let dur = skeleton.animations[opts.anim_index].duration.max(0.01);
        inst.evaluate_at(skeleton, time_sec.clamp(0.0, dur));
    } else {
        inst.set_animation(skeleton, None, false);
        inst.evaluate_at(skeleton, 0.0);
    }
    build_render_data(skeleton, &mut inst);

    let framing = if let Some(bounds) = opts.crop_bounds {
        framing_from_crop_bounds(bounds, &opts)
    } else if !opts.auto_frame {
        (
            opts.width as f32 * 0.5 + opts.offset_x,
            opts.height as f32 * 0.5 + opts.offset_y,
            opts.zoom.clamp(0.05, 16.0),
        )
    } else if has_anim {
        let dur = skeleton.animations[opts.anim_index].duration.max(0.05);
        compute_framing(skeleton, opts.anim_index, 0.0, 8, dur / 8.0, &opts)
    } else {
        frame_from_vertices(&inst, &opts)
    };
    let img = rasterize_frame_aa(&inst, &textures, &opts, framing);
    img.save(out_png)
        .map_err(|e| format!("写入渲染帧 '{}' 失败: {e}", out_png.display()))?;
    Ok((opts.width, opts.height))
}

// 逐帧流式渲染动画帧并回调消费（供视频导出等复用，避免整段帧缓冲占满内存）
pub(crate) fn render_animation_frames(
    skeleton: &SkeletonData,
    opts: &ExportOptions,
    max_fps: u32,
    mut on_frame: impl FnMut(usize, RgbaImage) -> Result<(), String>,
) -> Result<(u32, usize), String> {
    let anim = skeleton
        .animations
        .get(opts.anim_index)
        .ok_or_else(|| format!("无效动画索引: {}", opts.anim_index))?;
    validate_options(opts)?;
    let textures = load_cpu_textures(skeleton)?;
    let (fps, t_start, _span, sim_dt, frame_count) = compute_time_plan(anim.duration, opts, max_fps);
    let framing = compute_framing(skeleton, opts.anim_index, t_start, frame_count, sim_dt, opts);

    let mut inst = SkeletonInstance::new(skeleton);
    inst.set_animation(skeleton, Some(opts.anim_index), true);
    inst.evaluate_at(skeleton, t_start);
    if opts.physics_warmup && needs_sim_warmup(skeleton) {
        for _ in 0..frame_count {
            inst.update(skeleton, sim_dt);
        }
        inst.evaluate_at_preserving_sim(skeleton, t_start);
    }

    for i in 0..frame_count {
        if i > 0 {
            inst.update(skeleton, sim_dt);
        }
        build_render_data(skeleton, &mut inst);
        let img = rasterize_frame_aa(&inst, &textures, opts, framing);
        on_frame(i, img)?;
    }
    Ok((fps, frame_count))
}

// 检测骨架是否包含需要循环导出预热的物理约束或世界空间预热粒子
fn needs_sim_warmup(skeleton: &SkeletonData) -> bool {
    skeleton
        .constraints
        .iter()
        .any(|c| matches!(c, seric_core::Constraint::Physics(p) if p.enabled && p.mix > 1e-4))
        || skeleton.attachments().any(|a| match a {
            seric_core::Attachment::Particle(p) => p.world_space && p.prewarm,
            seric_core::Attachment::Trail(t) => t.prewarm,
            _ => false,
        })
}

fn frame_from_vertices(inst: &SkeletonInstance, opts: &ExportOptions) -> (f32, f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for v in inst.vertices.iter() {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
    }
    if !min_x.is_finite() || (max_x - min_x) < 1.0 || (max_y - min_y) < 1.0 {
        return (
            opts.width as f32 * 0.5 + opts.offset_x,
            opts.height as f32 * 0.55 + opts.offset_y,
            opts.zoom,
        );
    }
    let fill_ratio = (1.0 - opts.margin_ratio.clamp(0.0, 0.4) * 2.0).max(0.2);
    let bw = (max_x - min_x).max(16.0);
    let bh = (max_y - min_y).max(16.0);
    let fit_zoom = ((opts.width as f32 * fill_ratio) / bw)
        .min((opts.height as f32 * fill_ratio) / bh)
        .clamp(0.1, 16.0);
    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;
    (
        opts.width as f32 * 0.5 - mid_x * fit_zoom + opts.offset_x,
        opts.height as f32 * 0.5 + mid_y * fit_zoom + opts.offset_y,
        fit_zoom,
    )
}

// 根据视口拖选的世界空间裁剪框计算精准像素缩放与画布中心偏移
fn framing_from_crop_bounds(bounds: [f32; 4], opts: &ExportOptions) -> (f32, f32, f32) {
    let min_x = bounds[0].min(bounds[2]);
    let max_x = bounds[0].max(bounds[2]);
    let min_y = bounds[1].min(bounds[3]);
    let max_y = bounds[1].max(bounds[3]);
    let bw = (max_x - min_x).max(8.0);
    let bh = (max_y - min_y).max(8.0);
    let fit_zoom = (opts.width as f32 / bw)
        .min(opts.height as f32 / bh)
        .clamp(0.05, 32.0);
    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;
    (
        opts.width as f32 * 0.5 - mid_x * fit_zoom,
        opts.height as f32 * 0.5 + mid_y * fit_zoom,
        fit_zoom,
    )
}

//限定单个 RGBA 工作缓冲区的字节数，超限在渲染和创建输出文件前报告。
pub(crate) fn check_image_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 134_217_728 {
        return Err(format!("图像尺寸 {w} × {h} 超出单张 RGBA 图像 512 MiB 的工作上限"));
    }
    Ok(())
}

//按实际采样倍率检查画布，并拒绝无法用于矩阵和时间计算的参数。
pub(super) fn validate_options(opts: &ExportOptions) -> Result<(), String> {
    let scale = if opts.supersample >= 2 { 2 } else { 1 };
    check_image_size(opts.width.saturating_mul(scale), opts.height.saturating_mul(scale))?;
    if ![opts.speed_scale, opts.zoom, opts.offset_x, opts.offset_y, opts.margin_ratio].iter().all(|v| v.is_finite())
        || opts.start_time.is_some_and(|t| !t.is_finite()) || opts.end_time.is_some_and(|t| !t.is_finite()) {
        return Err("导出范围或构图参数含无效数值".into());
    }
    Ok(())
}

fn load_cpu_textures(skeleton: &SkeletonData) -> Result<HashMap<u32, RgbaImage>, String> {
    skeleton.textures.iter().map(|tex| {
        let img = image::open(&tex.path).map_err(|e| format!("打开贴图 {}（{}）失败：{e}", tex.name, tex.path))?;
        Ok((tex.id, img.into_rgba8()))
    }).collect()
}

// 预采样动画包围盒，自动居中并按指定边距比例适配画布（或按用户手动缩放+偏移构图）
fn compute_framing(
    skeleton: &SkeletonData,
    anim_index: usize,
    t_start: f32,
    frame_count: usize,
    dt: f32,
    opts: &ExportOptions,
) -> (f32, f32, f32) {
    if let Some(bounds) = opts.crop_bounds {
        return framing_from_crop_bounds(bounds, opts);
    }
    if !opts.auto_frame {
        return (
            opts.width as f32 * 0.5 + opts.offset_x,
            opts.height as f32 * 0.5 + opts.offset_y,
            opts.zoom.clamp(0.05, 16.0),
        );
    }
    let mut inst = SkeletonInstance::new(skeleton);
    inst.set_animation(skeleton, Some(anim_index), true);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let step = (frame_count / 12).max(1);

    for i in (0..frame_count).step_by(step) {
        inst.evaluate_at(skeleton, t_start + i as f32 * dt);
        build_render_data(skeleton, &mut inst);
        for v in inst.vertices.iter() {
            min_x = min_x.min(v.x);
            max_x = max_x.max(v.x);
            min_y = min_y.min(v.y);
            max_y = max_y.max(v.y);
        }
    }

    if !min_x.is_finite() || (max_x - min_x) < 1.0 || (max_y - min_y) < 1.0 {
        return (
            opts.width as f32 * 0.5 + opts.offset_x,
            opts.height as f32 * 0.55 + opts.offset_y,
            opts.zoom,
        );
    }

    let fill_ratio = (1.0 - opts.margin_ratio.clamp(0.0, 0.4) * 2.0).max(0.2);
    let bw = (max_x - min_x).max(16.0);
    let bh = (max_y - min_y).max(16.0);
    let fit_zoom = ((opts.width as f32 * fill_ratio) / bw)
        .min((opts.height as f32 * fill_ratio) / bh)
        .clamp(0.1, 16.0);
    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;
    let cx = opts.width as f32 * 0.5 - mid_x * fit_zoom + opts.offset_x;
    let cy = opts.height as f32 * 0.5 + mid_y * fit_zoom + opts.offset_y;
    (cx, cy, fit_zoom)
}

// 支持 1x / 2x 超采样抗锯齿的光栅化入口
fn rasterize_frame_aa(
    inst: &SkeletonInstance,
    textures: &HashMap<u32, RgbaImage>,
    opts: &ExportOptions,
    framing: (f32, f32, f32),
) -> RgbaImage {
    let ss = if opts.supersample >= 2 { 2 } else { 1 };
    if ss == 1 {
        return rasterize_frame(inst, textures, opts.width, opts.height, opts.bg_rgba, framing);
    }
    let hi = rasterize_frame(
        inst,
        textures,
        opts.width * 2,
        opts.height * 2,
        opts.bg_rgba,
        (framing.0 * 2.0, framing.1 * 2.0, framing.2 * 2.0),
    );
    downsample_2x(&hi)
}

// 预乘 Alpha 2x2 盒式降采样，边缘顺滑且杜绝透明边缘暗环
fn downsample_2x(hi: &RgbaImage) -> RgbaImage {
    let w = (hi.width() / 2).max(1);
    let h = (hi.height() / 2).max(1);
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut r = 0.0_f32;
            let mut g = 0.0_f32;
            let mut b = 0.0_f32;
            let mut a = 0.0_f32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let p = hi.get_pixel(x * 2 + dx, y * 2 + dy);
                    let pa = p[3] as f32 / 255.0;
                    r += (p[0] as f32 / 255.0) * pa;
                    g += (p[1] as f32 / 255.0) * pa;
                    b += (p[2] as f32 / 255.0) * pa;
                    a += pa;
                }
            }
            let oa = a * 0.25;
            if oa <= 1e-4 {
                out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            } else {
                let inv = 1.0 / a;
                out.put_pixel(
                    x,
                    y,
                    Rgba([
                        ((r * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((g * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                        ((b * inv).clamp(0.0, 1.0) * 255.0).round() as u8,
                        (oa.clamp(0.0, 1.0) * 255.0).round() as u8,
                    ]),
                );
            }
        }
    }
    out
}

//每帧直接写入雪碧图中的对应位置，整段动画共用一个输出缓冲区。
fn create_spritesheet(opts: &ExportOptions, count: usize) -> Result<(RgbaImage, u32), String> {
    let count = u32::try_from(count).map_err(|_| "雪碧图帧数超限")?;
    let cols = if opts.spritesheet_cols > 0 { opts.spritesheet_cols.min(count) } else { (f64::from(count).sqrt().ceil() as u32).max(1) };
    let width = opts.width.checked_mul(cols).ok_or("雪碧图宽度超限")?;
    let height = opts.height.checked_mul(count.div_ceil(cols)).ok_or("雪碧图高度超限")?;
    check_image_size(width, height)?;
    Ok((RgbaImage::new(width, height), cols))
}

//输出最终图像与对应的逐帧像素区域。
fn write_spritesheet(sheet: &RgbaImage, opts: &ExportOptions, count: usize, cols: u32, out_dir: &Path, prefix: &str, fps: u32) -> Result<(), String> {
    let (fw, fh) = (opts.width, opts.height);
    let rows = sheet.height() / fh;
    let meta_frames: Vec<_> = (0..count as u32).map(|i| serde_json::json!({
        "index": i, "x": (i % cols) * fw, "y": (i / cols) * fh, "w": fw, "h": fh
    })).collect();
    let clean_prefix = prefix.trim_end_matches('_');
    let base = if clean_prefix.is_empty() { "spritesheet" } else { clean_prefix };
    let png_path = out_dir.join(format!("{base}_sheet.png"));
    sheet
        .save(&png_path)
        .map_err(|e| format!("写入雪碧图 '{}' 失败: {e}", png_path.display()))?;
    let json_val = serde_json::json!({
        "image": format!("{base}_sheet.png"),
        "fps": fps,
        "frame_width": fw,
        "frame_height": fh,
        "columns": cols,
        "rows": rows,
        "frame_count": count,
        "frames": meta_frames
    });
    crate::write_file_atomic(
        out_dir.join(format!("{base}_sheet.json")),
        serde_json::to_string_pretty(&json_val).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("写入雪碧图清单失败: {e}"))?;
    Ok(())
}

// 逐批次软件光栅化三角形到目标画布
fn rasterize_frame(
    inst: &SkeletonInstance,
    textures: &HashMap<u32, RgbaImage>,
    width: u32,
    height: u32,
    bg_rgba: [u8; 4],
    framing: (f32, f32, f32),
) -> RgbaImage {
    let mut fb = RgbaImage::from_pixel(width, height, Rgba(bg_rgba));
    let (cx, cy, zoom) = framing;

    for (cmd_idx, cmd) in inst.commands.iter().enumerate() {
        let tex = textures.get(&cmd.texture_id);
        let blend_mode = cmd.blend_mode;
        let dark = inst
            .command_dark_colors
            .get(cmd_idx)
            .copied()
            .unwrap_or(Color::BLACK_ZERO);
        let start = cmd.index_offset as usize;
        let end = (start + cmd.index_count as usize).min(inst.indices.len());

        for tri_idx in inst.indices[start..end].chunks_exact(3) {
            let (i0, i1, i2) = (tri_idx[0] as usize, tri_idx[1] as usize, tri_idx[2] as usize);
            if i0 >= inst.vertices.len() || i1 >= inst.vertices.len() || i2 >= inst.vertices.len() {
                continue;
            }
            draw_tri(
                &mut fb,
                inst.vertices[i0],
                inst.vertices[i1],
                inst.vertices[i2],
                cx,
                cy,
                zoom,
                tex,
                blend_mode,
                dark,
            );
        }
    }
    fb
}

#[allow(clippy::too_many_arguments)]
fn draw_tri(
    fb: &mut RgbaImage,
    v0: RenderVertex,
    v1: RenderVertex,
    v2: RenderVertex,
    cx: f32,
    cy: f32,
    zoom: f32,
    tex: Option<&RgbaImage>,
    blend_mode: u32,
    dark: Color,
) {
    let p0 = (cx + v0.x * zoom, cy - v0.y * zoom);
    let p1 = (cx + v1.x * zoom, cy - v1.y * zoom);
    let p2 = (cx + v2.x * zoom, cy - v2.y * zoom);

    let area = edge(p0, p1, p2);
    if area.abs() < 1e-4 {
        return;
    }
    let inv_area = 1.0 / area;

    let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as u32;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil().min((fb.width() - 1) as f32) as u32;
    let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as u32;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil().min((fb.height() - 1) as f32) as u32;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = edge(p1, p2, p) * inv_area;
            let w1 = edge(p2, p0, p) * inv_area;
            let w2 = edge(p0, p1, p) * inv_area;
            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }

            let u = v0.u * w0 + v1.u * w1 + v2.u * w2;
            let v = v0.v * w0 + v1.v * w1 + v2.v * w2;
            let (tr, tg, tb, ta) = match tex {
                Some(img) => sample_tex(img, u, v),
                None => (1.0, 1.0, 1.0, 1.0),
            };
            let lr = v0.r * w0 + v1.r * w1 + v2.r * w2;
            let lg = v0.g * w0 + v1.g * w1 + v2.g * w2;
            let lb = v0.b * w0 + v1.b * w1 + v2.b * w2;
            let sr = (lr * tr + dark.r * (1.0 - tr)).min(1.0);
            let sg = (lg * tg + dark.g * (1.0 - tg)).min(1.0);
            let sb = (lb * tb + dark.b * (1.0 - tb)).min(1.0);
            let sa = (v0.a * w0 + v1.a * w1 + v2.a * w2) * ta;
            if sa <= 1e-3 {
                continue;
            }

            let dst = fb.get_pixel_mut(x, y);
            let dr = dst[0] as f32 / 255.0;
            let dg = dst[1] as f32 / 255.0;
            let db = dst[2] as f32 / 255.0;
            let da = dst[3] as f32 / 255.0;

            let (or, og, ob, oa) = if blend_mode == BlendMode::Additive as u32 {
                // 预乘空间线性相加后再还原直通 RGB，兼顾透明底与不透明底发光效果
                let oa = (da + sa * (1.0 - da)).min(1.0);
                if oa <= 1e-4 {
                    (0.0, 0.0, 0.0, 0.0)
                } else {
                    (
                        ((dr * da + sr * sa) / oa).min(1.0),
                        ((dg * da + sg * sa) / oa).min(1.0),
                        ((db * da + sb * sa) / oa).min(1.0),
                        oa,
                    )
                }
            } else if blend_mode == BlendMode::Screen as u32 {
                let oa = sa + da * (1.0 - sa);
                if oa <= 1e-4 {
                    (0.0, 0.0, 0.0, 0.0)
                } else {
                    let srp = sr * sa;
                    let sgp = sg * sa;
                    let sbp = sb * sa;
                    let drp = dr * da;
                    let dgp = dg * da;
                    let dbp = db * da;
                    (
                        ((drp + srp - drp * srp) / oa).min(1.0),
                        ((dgp + sgp - dgp * sgp) / oa).min(1.0),
                        ((dbp + sbp - dbp * sbp) / oa).min(1.0),
                        oa,
                    )
                }
            } else if blend_mode == BlendMode::Multiply as u32 {
                let oa = sa + da * (1.0 - sa);
                if oa <= 1e-4 {
                    (0.0, 0.0, 0.0, 0.0)
                } else {
                    (
                        (dr * da * (1.0 - sa) + dr * sr * da * sa + sr * sa * (1.0 - da)) / oa,
                        (dg * da * (1.0 - sa) + dg * sg * da * sa + sg * sa * (1.0 - da)) / oa,
                        (db * da * (1.0 - sa) + db * sb * da * sa + sb * sa * (1.0 - da)) / oa,
                        oa,
                    )
                }
            } else {
                let oa = sa + da * (1.0 - sa);
                if oa <= 1e-4 {
                    (0.0, 0.0, 0.0, 0.0)
                } else {
                    (
                        (sr * sa + dr * da * (1.0 - sa)) / oa,
                        (sg * sa + dg * da * (1.0 - sa)) / oa,
                        (sb * sa + db * da * (1.0 - sa)) / oa,
                        oa,
                    )
                }
            };

            *dst = Rgba([
                (or.clamp(0.0, 1.0) * 255.0).round() as u8,
                (og.clamp(0.0, 1.0) * 255.0).round() as u8,
                (ob.clamp(0.0, 1.0) * 255.0).round() as u8,
                (oa.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }
    }
}

#[inline]
fn edge(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
}

fn sample_tex(img: &RgbaImage, u: f32, v: f32) -> (f32, f32, f32, f32) {
    let x = (u.clamp(0.0, 1.0) * (img.width() - 1) as f32).round() as u32;
    let y = (v.clamp(0.0, 1.0) * (img.height() - 1) as f32).round() as u32;
    let p = img.get_pixel(x, y);
    (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0)
}
