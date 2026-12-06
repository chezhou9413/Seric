//逐帧写入未压缩 AVI，文件完成前保留原目标文件。

use super::rasterizer::{
    ExportOptions, compute_time_plan, render_animation_frames, validate_options,
};
use seric_core::SkeletonData;
use std::io::{self, BufWriter, Write};
use std::path::Path;

//预先检查经典 RIFF 的长度上限，图像内存与视频时长无关。
pub(super) fn export_avi(
    skeleton: &SkeletonData,
    opts: &ExportOptions,
    path: &Path,
) -> Result<usize, String> {
    validate_options(opts)?;
    let anim = skeleton
        .animations
        .get(opts.anim_index)
        .ok_or("视频动画索引越界")?;
    let (fps, _, _, _, frames) = compute_time_plan(anim.duration, opts, 60);
    let n = u32::try_from(frames).map_err(|_| "AVI 帧数超出上限")?;
    let (w, h) = (opts.width, opts.height);
    let stride = (u64::from(w) * 3).next_multiple_of(4);
    let size = u32::try_from(stride * u64::from(h)).map_err(|_| "AVI 单帧尺寸超出上限")?;
    let header = avi_header(w, h, fps, n, size);
    let step = u64::from(size) + 8;
    let movi = step * u64::from(n) + 4;
    let total = 4_u64
        .saturating_add(header.len() as u64)
        .saturating_add(8)
        .saturating_add(movi)
        .saturating_add(8 + 16 * u64::from(n));
    let total =
        u32::try_from(total).map_err(|_| "未压缩 AVI 超过 4 GiB，请缩短片段或选用 MP4/WebM")?;
    crate::atomic_file::replace_file(path, |file| {
        let mut out = BufWriter::new(file);
        out.write_all(b"RIFF")?;
        out.write_all(&total.to_le_bytes())?;
        out.write_all(b"AVI ")?;
        out.write_all(&header)?;
        out.write_all(b"LIST")?;
        out.write_all(&(movi as u32).to_le_bytes())?;
        out.write_all(b"movi")?;
        let mut pixels = vec![0u8; size as usize];
        render_animation_frames(skeleton, opts, 60, |_, img| {
            for (input, row) in img
                .rows()
                .rev()
                .zip(pixels.chunks_exact_mut(stride as usize))
            {
                for (pixel, bgr) in input.zip(row.chunks_exact_mut(3)) {
                    let a = u32::from(pixel[3]);
                    for (target, channel) in bgr.iter_mut().zip([2, 1, 0]) {
                        *target = ((u32::from(pixel[channel]) * a
                            + u32::from(opts.bg_rgba[channel]) * (255 - a)
                            + 127)
                            / 255) as u8;
                    }
                }
            }
            out.write_all(b"00db")
                .and_then(|_| out.write_all(&size.to_le_bytes()))
                .and_then(|_| out.write_all(&pixels))
                .map_err(|e| format!("写入 AVI 画面失败：{e}"))
        })
        .map_err(io::Error::other)?;
        out.write_all(b"idx1")?;
        out.write_all(&(n * 16).to_le_bytes())?;
        for i in 0..n {
            out.write_all(b"00db")?;
            out.write_all(&0x10_u32.to_le_bytes())?;
            out.write_all(&((4 + u64::from(i) * step) as u32).to_le_bytes())?;
            out.write_all(&size.to_le_bytes())?;
        }
        out.flush()
    })
    .map_err(|e| format!("写入 AVI {} 失败：{e}", path.display()))?;
    Ok(frames)
}

//建立固定长度的视频头和 DIB 图像描述。
fn avi_header(width: u32, height: u32, fps: u32, n: u32, frame_size: u32) -> Vec<u8> {
    let usec_per_frame = 1_000_000 / fps;
    // avih 主头 (56 字节)
    let mut avih = Vec::with_capacity(56);
    avih.extend_from_slice(&usec_per_frame.to_le_bytes());
    avih.extend_from_slice(&frame_size.saturating_mul(fps).to_le_bytes());
    avih.extend_from_slice(&0u32.to_le_bytes());
    avih.extend_from_slice(&0x10u32.to_le_bytes()); // AVIF_HASINDEX
    avih.extend_from_slice(&n.to_le_bytes());
    avih.extend_from_slice(&0u32.to_le_bytes());
    avih.extend_from_slice(&1u32.to_le_bytes()); //视频流数
    avih.extend_from_slice(&frame_size.to_le_bytes());
    avih.extend_from_slice(&width.to_le_bytes());
    avih.extend_from_slice(&height.to_le_bytes());
    avih.extend_from_slice(&[0u8; 16]);

    // strh 流头 (56 字节)
    let mut strh = Vec::with_capacity(56);
    strh.extend_from_slice(b"vids");
    strh.extend_from_slice(b"DIB ");
    strh.extend_from_slice(&0u32.to_le_bytes());
    strh.extend_from_slice(&0u32.to_le_bytes());
    strh.extend_from_slice(&0u32.to_le_bytes());
    strh.extend_from_slice(&1u32.to_le_bytes()); //时间单位
    strh.extend_from_slice(&fps.to_le_bytes()); //每秒单位数
    strh.extend_from_slice(&0u32.to_le_bytes());
    strh.extend_from_slice(&n.to_le_bytes());
    strh.extend_from_slice(&frame_size.to_le_bytes());
    strh.extend_from_slice(&0u32.to_le_bytes());
    strh.extend_from_slice(&0u32.to_le_bytes());
    strh.extend_from_slice(&0u16.to_le_bytes());
    strh.extend_from_slice(&0u16.to_le_bytes());
    strh.extend_from_slice(&(width as u16).to_le_bytes());
    strh.extend_from_slice(&(height as u16).to_le_bytes());

    // strf BITMAPINFOHEADER (40 字节)
    let mut strf = Vec::with_capacity(40);
    strf.extend_from_slice(&40u32.to_le_bytes());
    strf.extend_from_slice(&(width as i32).to_le_bytes());
    strf.extend_from_slice(&(height as i32).to_le_bytes());
    strf.extend_from_slice(&1u16.to_le_bytes());
    strf.extend_from_slice(&24u16.to_le_bytes());
    strf.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    strf.extend_from_slice(&frame_size.to_le_bytes());
    strf.extend_from_slice(&[0u8; 16]);

    let strl = make_list(
        b"strl",
        &[make_chunk(b"strh", &strh), make_chunk(b"strf", &strf)],
    );
    make_list(b"hdrl", &[make_chunk(b"avih", &avih), strl])
}

//按字对齐写入 RIFF 数据块。
fn make_chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let pad = data.len() & 1;
    let mut out = Vec::with_capacity(8 + data.len() + pad);
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if pad == 1 {
        out.push(0);
    }
    out
}

//组合一组 RIFF 子块。
fn make_list(tag: &[u8; 4], children: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    for c in children {
        body.extend_from_slice(c);
    }
    make_list_raw(tag, &body)
}

//写入 LIST 类型标识和内容长度。
fn make_list_raw(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"LIST");
    out.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(body);
    out
}
