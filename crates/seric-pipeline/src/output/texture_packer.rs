// 多页纹理打包器（MaxRects 紧凑装箱 + 90° 旋转 + 透明白边裁剪 + 1px 扩边 + PMA + .atlas 清单）

use crate::img_util::find_rgba_opaque_bounds;
use image::{Rgba, RgbaImage};
use std::path::{Path, PathBuf};

// 纹理打包配置项
#[derive(Debug, Clone)]
pub struct TexturePackSettings {
    pub max_width: u32,
    pub max_height: u32,
    pub pot: bool,
    pub square: bool,
    pub padding_x: u32,
    pub padding_y: u32,
    pub bleed_edge: bool,
    pub strip_whitespace_x: bool,
    pub strip_whitespace_y: bool,
    pub allow_rotation: bool,
    pub spine_v4_format: bool,
    pub filter_linear: bool,
    pub premultiply_alpha: bool,
    pub recursive: bool,
}

impl Default for TexturePackSettings {
    fn default() -> Self {
        Self {
            max_width: 2048,
            max_height: 2048,
            pot: true,
            square: false,
            padding_x: 2,
            padding_y: 2,
            bleed_edge: true,
            strip_whitespace_x: true,
            strip_whitespace_y: true,
            allow_rotation: true,
            spine_v4_format: true,
            filter_linear: true,
            premultiply_alpha: false,
            recursive: true,
        }
    }
}

// 打包后单个子图在图集页上的排布信息
#[derive(Debug, Clone)]
pub struct PackedRegionInfo {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub orig_width: u32,
    pub orig_height: u32,
    pub offset_x: u32,
    pub offset_y: u32,
    pub rotated: bool,
}

// 打包生成的单张图集页结果
#[derive(Debug, Clone)]
pub struct PackedPageInfo {
    pub image_name: String,
    pub image_path: PathBuf,
    pub pma: bool,
    pub width: u32,
    pub height: u32,
    pub utilization: f32,
    pub regions: Vec<PackedRegionInfo>,
}

// 纹理打包总报告
#[derive(Debug, Clone)]
pub struct TexturePackReport {
    pub atlas_path: PathBuf,
    pub pages: Vec<PackedPageInfo>,
    pub total_sprites: usize,
}

struct PreparedSprite {
    name: String,
    img: RgbaImage,
    orig_w: u32,
    orig_h: u32,
    offset_x: u32,
    offset_y: u32,
}

#[derive(Clone, Copy)]
struct FreeRect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

struct PlacedItem {
    sprite_idx: usize,
    x: u32,
    y: u32,
    rotated: bool,
}

// 扫描散图目录并打包为单页或多页 Spine .atlas + PNG 图集
pub fn pack_folder_to_atlas(
    input_dir: &Path,
    output_dir: &Path,
    atlas_name: &str,
    settings: &TexturePackSettings,
) -> Result<TexturePackReport, String> {
    if !input_dir.exists() || !input_dir.is_dir() {
        return Err(format!("散图输入目录不存在: {}", input_dir.display()));
    }
    let mut files = Vec::new();
    collect_png_files(input_dir, input_dir, settings.recursive, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    if files.is_empty() {
        return Err("输入目录内未找到任何 PNG 散图文件".to_string());
    }
    pack_image_list_to_atlas(&files, output_dir, atlas_name, settings)
}

// 将指定 (区域名, PNG路径) 列表打包为 Spine .atlas + PNG 图集
pub fn pack_image_list_to_atlas(
    items: &[(String, PathBuf)],
    output_dir: &Path,
    atlas_name: &str,
    settings: &TexturePackSettings,
) -> Result<TexturePackReport, String> {
    if items.is_empty() {
        return Err("没有可打包的贴图".to_string());
    }
    let stem = atlas_name.trim();
    let stem = if stem.is_empty() { "atlas" } else { stem };
    std::fs::create_dir_all(output_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;

    let mut sprites = Vec::with_capacity(items.len());
    let mut names = std::collections::HashSet::new();
    for (name, path) in items {
        if name.trim().is_empty() || name.contains([':', '\n', '\r']) || !names.insert(name) {
            return Err(format!("图集区域名称无效或重复：{name}"));
        }
        let dyn_img = image::open(path).map_err(|e| format!("读取散图 {} 失败：{e}", path.display()))?;
        let rgba = dyn_img.to_rgba8();
        let (orig_w, orig_h) = (rgba.width(), rgba.height());
        if orig_w == 0 || orig_h == 0 {
            return Err(format!("散图 {} 的尺寸为零", path.display()));
        }
        let prepared = trim_sprite(
            name.clone(),
            rgba,
            settings.strip_whitespace_x,
            settings.strip_whitespace_y,
        );
        sprites.push(prepared);
    }
    if sprites.is_empty() {
        return Err("未能成功读取任何有效 PNG 贴图".to_string());
    }

    let max_w = settings.max_width.clamp(64, 8192);
    let max_h = settings.max_height.clamp(64, 8192);
    let pad_x = settings.padding_x.max(if settings.bleed_edge { 1 } else { 0 });
    let pad_y = settings.padding_y.max(if settings.bleed_edge { 1 } else { 0 });

    if pad_x >= max_w / 2 || pad_y >= max_h / 2 {
        return Err("边距超过图集可用尺寸".into());
    }

    // 按较长边与面积降序排布以显著提升 MaxRects 装箱密度
    let mut order: Vec<usize> = (0..sprites.len()).collect();
    order.sort_by(|&a, &b| {
        let sa = &sprites[a];
        let sb = &sprites[b];
        let ma = sa.img.width().max(sa.img.height());
        let mb = sb.img.width().max(sb.img.height());
        mb.cmp(&ma).then_with(|| {
            (sb.img.width() as u64 * sb.img.height() as u64)
                .cmp(&(sa.img.width() as u64 * sa.img.height() as u64))
        })
    });

    // 多页 MaxRects BSSF 装箱
    let mut pages_placed: Vec<Vec<PlacedItem>> = Vec::new();
    let mut remaining = order;
    while !remaining.is_empty() {
        let mut free = vec![FreeRect {
            x: pad_x,
            y: pad_y,
            w: max_w.saturating_sub(pad_x),
            h: max_h.saturating_sub(pad_y),
        }];
        let mut placed = Vec::new();
        let mut next_remaining = Vec::new();

        for idx in remaining {
            let sp = &sprites[idx];
            let rw = sp.img.width();
            let rh = sp.img.height();
            let req_w = rw + pad_x;
            let req_h = rh + pad_y;
            let rot_req_w = rh + pad_x;
            let rot_req_h = rw + pad_y;

            let fits_norm = req_w + pad_x <= max_w && req_h + pad_y <= max_h;
            let fits_rot = settings.allow_rotation && rot_req_w + pad_x <= max_w && rot_req_h + pad_y <= max_h;
            if !fits_norm && !fits_rot {
                return Err(format!(
                    "贴图 '{}' ({}x{}) 超出最大图集尺寸 ({}x{})，请调大 Max Size",
                    sp.name, rw, rh, max_w, max_h
                ));
            }

            if let Some((px, py, rotated, used_w, used_h)) =
                find_best_maxrect(&free, req_w, req_h, rot_req_w, rot_req_h, settings.allow_rotation)
            {
                split_free_rects(&mut free, FreeRect { x: px, y: py, w: used_w, h: used_h });
                prune_free_rects(&mut free);
                placed.push(PlacedItem {
                    sprite_idx: idx,
                    x: px,
                    y: py,
                    rotated,
                });
            } else {
                next_remaining.push(idx);
            }
        }

        if placed.is_empty() {
            return Err("装箱失败：存在无法放入单页最大尺寸的贴图".to_string());
        }
        pages_placed.push(placed);
        remaining = next_remaining;
    }

    // 逐页合成 PNG 并组装 Spine .atlas 清单
    let filter_str = if settings.filter_linear {
        "Linear, Linear"
    } else {
        "Nearest, Nearest"
    };
    let mut atlas_lines: Vec<String> = Vec::new();
    let mut page_reports = Vec::with_capacity(pages_placed.len());

    for (page_i, placed) in pages_placed.into_iter().enumerate() {
        let mut used_w = 1u32;
        let mut used_h = 1u32;
        let mut sprite_area = 0u64;
        for item in &placed {
            let sp = &sprites[item.sprite_idx];
            let (bw, bh) = if item.rotated {
                (sp.img.height(), sp.img.width())
            } else {
                (sp.img.width(), sp.img.height())
            };
            used_w = used_w.max(item.x + bw + pad_x);
            used_h = used_h.max(item.y + bh + pad_y);
            sprite_area += bw as u64 * bh as u64;
        }

        let mut page_w = if settings.pot { next_pow2(used_w) } else { used_w };
        let mut page_h = if settings.pot { next_pow2(used_h) } else { used_h };
        if settings.square {
            let side = page_w.max(page_h);
            page_w = side;
            page_h = side;
        }
        page_w = page_w.min(max_w).max(used_w);
        page_h = page_h.min(max_h).max(used_h);

        let mut canvas = RgbaImage::new(page_w, page_h);
        let image_name = if page_i == 0 {
            format!("{stem}.png")
        } else {
            format!("{stem}{}.png", page_i + 1)
        };
        let image_path = output_dir.join(&image_name);

        if page_i > 0 {
            atlas_lines.push(String::new());
        }
        atlas_lines.push(image_name.clone());
        atlas_lines.push(format!("size: {page_w}, {page_h}"));
        atlas_lines.push("format: RGBA8888".to_string());
        atlas_lines.push(format!("filter: {filter_str}"));
        if settings.premultiply_alpha {
            atlas_lines.push("pma: true".to_string());
        }
        if !settings.spine_v4_format {
            atlas_lines.push("repeat: none".to_string());
        }

        let mut regions = Vec::with_capacity(placed.len());
        for item in placed {
            let sp = &sprites[item.sprite_idx];
            let (w, h) = (sp.img.width(), sp.img.height());
            let (bw, bh) = if item.rotated { (h, w) } else { (w, h) };

            // 按 Spine 旋转约定写入像素：rotate=90 表示 90° 逆时针旋入图集 (x+sy, y+w-1-sx)
            for sy in 0..h {
                for sx in 0..w {
                    let px = *sp.img.get_pixel(sx, sy);
                    let px = if settings.premultiply_alpha {
                        premultiply_pixel(px)
                    } else {
                        px
                    };
                    let (dx, dy) = if item.rotated {
                        (item.x + sy, item.y + w - 1 - sx)
                    } else {
                        (item.x + sx, item.y + sy)
                    };
                    if dx < page_w && dy < page_h {
                        canvas.put_pixel(dx, dy, px);
                    }
                }
            }

            if settings.bleed_edge {
                bleed_rect_1px(&mut canvas, item.x, item.y, bw, bh);
            }

            // 输出 Spine 4.1 或 3.8 标准区域元数据
            atlas_lines.push(sp.name.clone());
            let trimmed = sp.offset_x != 0 || sp.offset_y != 0 || sp.orig_w != w || sp.orig_h != h;
            if settings.spine_v4_format {
                if item.rotated {
                    atlas_lines.push("  rotate: 90".to_string());
                }
                atlas_lines.push(format!("  bounds: {}, {}, {}, {}", item.x, item.y, w, h));
                if trimmed {
                    atlas_lines.push(format!(
                        "  offsets: {}, {}, {}, {}",
                        sp.offset_x, sp.offset_y, sp.orig_w, sp.orig_h
                    ));
                }
            } else {
                atlas_lines.push(format!("  rotate: {}", if item.rotated { "true" } else { "false" }));
                atlas_lines.push(format!("  xy: {}, {}", item.x, item.y));
                atlas_lines.push(format!("  size: {}, {}", w, h));
                atlas_lines.push(format!("  orig: {}, {}", sp.orig_w, sp.orig_h));
                atlas_lines.push(format!("  offset: {}, {}", sp.offset_x, sp.offset_y));
                atlas_lines.push("  index: -1".to_string());
            }

            regions.push(PackedRegionInfo {
                name: sp.name.clone(),
                x: item.x,
                y: item.y,
                width: w,
                height: h,
                orig_width: sp.orig_w,
                orig_height: sp.orig_h,
                offset_x: sp.offset_x,
                offset_y: sp.offset_y,
                rotated: item.rotated,
            });
        }

        canvas
            .save(&image_path)
            .map_err(|e| format!("保存图集图片 '{}' 失败: {e}", image_path.display()))?;
        let util = (sprite_area as f32 / (page_w as f32 * page_h as f32).max(1.0)).clamp(0.0, 1.0);
        page_reports.push(PackedPageInfo {
            pma: settings.premultiply_alpha,
            image_name,
            image_path,
            width: page_w,
            height: page_h,
            utilization: util,
            regions,
        });
    }

    let atlas_path = output_dir.join(format!("{stem}.atlas"));
    crate::write_file_atomic(&atlas_path, atlas_lines.join("\n"))
        .map_err(|e| format!("写入 .atlas 清单失败: {e}"))?;

    Ok(TexturePackReport {
        atlas_path,
        pages: page_reports,
        total_sprites: sprites.len(),
    })
}

fn collect_png_files(
    root: &Path,
    dir: &Path,
    recursive: bool,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("读取目录 '{}' 失败: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                collect_png_files(root, &path, true, out)?;
            }
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let name = rel
                .with_extension("")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((name, path));
        }
    }
    Ok(())
}

// 裁剪图片四周纯透明白边，并按 Spine 左下原点规则计算 offset_x / offset_y
fn trim_sprite(name: String, img: RgbaImage, trim_x: bool, trim_y: bool) -> PreparedSprite {
    let (orig_w, orig_h) = (img.width(), img.height());
    if !trim_x && !trim_y {
        return PreparedSprite { name, img, orig_w, orig_h, offset_x: 0, offset_y: 0 };
    }
    let Some((min_x, min_y, max_x, max_y)) =
        find_rgba_opaque_bounds(orig_w, orig_h, img.as_raw(), 1)
    else {
        // 全透明图片保留 1x1 占位像素
        let tiny = RgbaImage::new(1, 1);
        return PreparedSprite {
            name,
            img: tiny,
            orig_w,
            orig_h,
            offset_x: 0,
            offset_y: 0,
        };
    };
    let (left, right) = if trim_x { (min_x, max_x) } else { (0, orig_w - 1) };
    let (top, bottom) = if trim_y { (min_y, max_y) } else { (0, orig_h - 1) };
    let tw = right - left + 1;
    let th = bottom - top + 1;
    if tw == orig_w && th == orig_h {
        return PreparedSprite { name, img, orig_w, orig_h, offset_x: 0, offset_y: 0 };
    }
    let mut cropped = RgbaImage::new(tw, th);
    for y in 0..th {
        for x in 0..tw {
            cropped.put_pixel(x, y, *img.get_pixel(left + x, top + y));
        }
    }
    let offset_x = left;
    let offset_y = orig_h - top - th;
    PreparedSprite {
        name,
        img: cropped,
        orig_w,
        orig_h,
        offset_x,
        offset_y,
    }
}

fn find_best_maxrect(
    free: &[FreeRect],
    req_w: u32,
    req_h: u32,
    rot_w: u32,
    rot_h: u32,
    allow_rot: bool,
) -> Option<(u32, u32, bool, u32, u32)> {
    let mut best: Option<(u32, u32, u32, u32, bool, u32, u32)> = None;
    for fr in free {
        if fr.w >= req_w && fr.h >= req_h {
            let short = (fr.w - req_w).min(fr.h - req_h);
            let long = (fr.w - req_w).max(fr.h - req_h);
            let cand = (short, long, fr.x, fr.y, false, req_w, req_h);
            if best.is_none_or(|b| (cand.0, cand.1) < (b.0, b.1)) {
                best = Some(cand);
            }
        }
        if allow_rot && fr.w >= rot_w && fr.h >= rot_h {
            let short = (fr.w - rot_w).min(fr.h - rot_h);
            let long = (fr.w - rot_w).max(fr.h - rot_h);
            let cand = (short, long, fr.x, fr.y, true, rot_w, rot_h);
            if best.is_none_or(|b| (cand.0, cand.1) < (b.0, b.1)) {
                best = Some(cand);
            }
        }
    }
    best.map(|(_, _, x, y, rot, uw, uh)| (x, y, rot, uw, uh))
}

fn split_free_rects(free: &mut Vec<FreeRect>, used: FreeRect) {
    let mut i = 0;
    while i < free.len() {
        let fr = free[i];
        if used.x >= fr.x + fr.w
            || used.x + used.w <= fr.x
            || used.y >= fr.y + fr.h
            || used.y + used.h <= fr.y
        {
            i += 1;
            continue;
        }
        free.swap_remove(i);
        if used.y > fr.y {
            free.push(FreeRect { x: fr.x, y: fr.y, w: fr.w, h: used.y - fr.y });
        }
        if used.y + used.h < fr.y + fr.h {
            free.push(FreeRect {
                x: fr.x,
                y: used.y + used.h,
                w: fr.w,
                h: (fr.y + fr.h) - (used.y + used.h),
            });
        }
        if used.x > fr.x {
            free.push(FreeRect { x: fr.x, y: fr.y, w: used.x - fr.x, h: fr.h });
        }
        if used.x + used.w < fr.x + fr.w {
            free.push(FreeRect {
                x: used.x + used.w,
                y: fr.y,
                w: (fr.x + fr.w) - (used.x + used.w),
                h: fr.h,
            });
        }
    }
}

fn prune_free_rects(free: &mut Vec<FreeRect>) {
    let mut i = 0;
    while i < free.len() {
        let mut contained = false;
        let a = free[i];
        for (j, b) in free.iter().enumerate() {
            if i != j
                && a.x >= b.x
                && a.y >= b.y
                && a.x + a.w <= b.x + b.w
                && a.y + a.h <= b.y + b.h
            {
                contained = true;
                break;
            }
        }
        if contained {
            free.swap_remove(i);
        } else {
            i += 1;
        }
    }
}

fn bleed_rect_1px(canvas: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32) {
    let (cw, ch) = (canvas.width(), canvas.height());
    if w == 0 || h == 0 {
        return;
    }
    if x > 0 {
        for dy in 0..h {
            if y + dy < ch {
                let p = *canvas.get_pixel(x, y + dy);
                canvas.put_pixel(x - 1, y + dy, p);
            }
        }
    }
    if x + w < cw {
        for dy in 0..h {
            if y + dy < ch {
                let p = *canvas.get_pixel(x + w - 1, y + dy);
                canvas.put_pixel(x + w, y + dy, p);
            }
        }
    }
    if y > 0 {
        for dx in 0..w {
            if x + dx < cw {
                let p = *canvas.get_pixel(x + dx, y);
                canvas.put_pixel(x + dx, y - 1, p);
            }
        }
    }
    if y + h < ch {
        for dx in 0..w {
            if x + dx < cw {
                let p = *canvas.get_pixel(x + dx, y + h - 1);
                canvas.put_pixel(x + dx, y + h, p);
            }
        }
    }
}

#[inline]
fn premultiply_pixel(p: Rgba<u8>) -> Rgba<u8> {
    let a = p[3] as u16;
    Rgba([
        ((p[0] as u16 * a + 127) / 255) as u8,
        ((p[1] as u16 * a + 127) / 255) as u8,
        ((p[2] as u16 * a + 127) / 255) as u8,
        p[3],
    ])
}

fn next_pow2(v: u32) -> u32 {
    let mut p = 64u32;
    while p < v && p < 8192 {
        p *= 2;
    }
    p
}
