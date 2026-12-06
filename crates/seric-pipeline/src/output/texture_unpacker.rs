// 图集纹理解包器（解析 .atlas 清单，还原 90°/180°/270° 旋转、原画布透明白边、反预乘 Alpha 与子目录）

use crate::formats::spine::atlas::SpineAtlas;
use crate::img_util::unpremultiply_rgba;
use image::{Rgba, RgbaImage};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// 纹理解包配置项
#[derive(Debug, Clone)]
pub struct TextureUnpackSettings {
    pub override_image_dir: Option<PathBuf>,
    pub unrotate: bool,
    pub restore_whitespace: bool,
    pub unpremultiply_alpha: bool,
    pub preserve_subfolders: bool,
    pub filter_regions: Option<HashSet<String>>,
}

impl Default for TextureUnpackSettings {
    fn default() -> Self {
        Self {
            override_image_dir: None,
            unrotate: true,
            restore_whitespace: true,
            unpremultiply_alpha: false,
            preserve_subfolders: true,
            filter_regions: None,
        }
    }
}

// 解包前预览的图集页面信息
#[derive(Debug, Clone)]
pub struct AtlasInspectPage {
    pub image_name: String,
    pub image_path: PathBuf,
    pub exists: bool,
    pub width: u32,
    pub height: u32,
    pub pma: bool,
}

// 解包前预览的单个子图区域信息
#[derive(Debug, Clone)]
pub struct AtlasInspectRegion {
    pub name: String,
    pub page_index: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub orig_width: u32,
    pub orig_height: u32,
    pub offset_x: u32,
    pub offset_y: u32,
    pub rotate_deg: i32,
    pub trimmed: bool,
}

// 预检 .atlas 清单报告
#[derive(Debug, Clone)]
pub struct AtlasInspectReport {
    pub atlas_path: PathBuf,
    pub pages: Vec<AtlasInspectPage>,
    pub regions: Vec<AtlasInspectRegion>,
}

// 纹理解包执行结果
#[derive(Debug, Clone)]
pub struct TextureUnpackReport {
    pub output_dir: PathBuf,
    pub unpacked_count: usize,
}

// 读取并预检任意 Spine 3.8 / 4.x .atlas 清单文件
pub fn inspect_spine_atlas(
    atlas_path: &Path,
    override_image_dir: Option<&Path>,
) -> Result<AtlasInspectReport, String> {
    let atlas = SpineAtlas::parse_file(atlas_path)?;
    if atlas.pages.is_empty() {
        return Err("图集文件中未解析到任何页面".to_string());
    }
    let mut pages = Vec::with_capacity(atlas.pages.len());
    for p in &atlas.pages {
        let img_path = match override_image_dir {
            Some(dir) => dir.join(&p.image_name),
            None => p.image_path.clone(),
        };
        let exists = img_path.exists();
        let (w, h) = if exists {
            image::image_dimensions(&img_path).map_err(|e| format!("读取图集页面尺寸 {} 失败：{e}", img_path.display()))?
        } else {
            (p.width, p.height)
        };
        pages.push(AtlasInspectPage {
            image_name: p.image_name.clone(),
            image_path: img_path,
            exists,
            width: w,
            height: h,
            pma: p.pma,
        });
    }
    let mut regions: Vec<AtlasInspectRegion> = atlas
        .regions
        .values()
        .map(|r| AtlasInspectRegion {
            name: r.name.clone(),
            page_index: r.page_index,
            x: r.x.max(0.0).round() as u32,
            y: r.y.max(0.0).round() as u32,
            width: r.width.max(1.0).round() as u32,
            height: r.height.max(1.0).round() as u32,
            orig_width: r.orig_width.max(r.width).max(1.0).round() as u32,
            orig_height: r.orig_height.max(r.height).max(1.0).round() as u32,
            offset_x: r.offset_x.max(0.0).round() as u32,
            offset_y: r.offset_y.max(0.0).round() as u32,
            rotate_deg: r.rotate_deg.rem_euclid(360),
            trimmed: r.is_trimmed(),
        })
        .collect();
    regions.sort_by(|a, b| a.page_index.cmp(&b.page_index).then_with(|| a.name.cmp(&b.name)));
    Ok(AtlasInspectReport {
        atlas_path: atlas_path.to_path_buf(),
        pages,
        regions,
    })
}

// 将 Spine .atlas 与对应图集 PNG 完整解包为独立透明散图 PNG
pub fn unpack_spine_atlas(
    atlas_path: &Path,
    output_dir: &Path,
    settings: &TextureUnpackSettings,
) -> Result<TextureUnpackReport, String> {
    let report = inspect_spine_atlas(atlas_path, settings.override_image_dir.as_deref())?;
    std::fs::create_dir_all(output_dir).map_err(|e| format!("创建解包输出目录失败: {e}"))?;

    // 按需加载每张页面大图
    let mut page_images: Vec<Option<RgbaImage>> = vec![None; report.pages.len()];
    let mut unpacked_count = 0usize;

    let mut destinations = HashSet::new();
    let mut selected = Vec::new();
    for reg in &report.regions {
        if settings.filter_regions.as_ref().is_some_and(|names| !names.contains(&reg.name)) { continue; }
        let out_path = build_safe_region_path(output_dir, &reg.name, settings.preserve_subfolders);
        if !destinations.insert(out_path.to_string_lossy().to_lowercase()) {
            return Err(format!("多个图集区域会写入同一文件：{}", out_path.display()));
        }
        let page = &report.pages[reg.page_index];
        let (w, h) = if reg.rotate_deg % 180 == 0 { (reg.width, reg.height) } else { (reg.height, reg.width) };
        if !page.exists || u64::from(reg.x) + u64::from(w) > u64::from(page.width) || u64::from(reg.y) + u64::from(h) > u64::from(page.height) {
            return Err(format!("图集页面 {} 缺失或区域 {} 超出边界", page.image_path.display(), reg.name));
        }
        super::rasterizer::check_image_size(reg.width, reg.height)?;
        if settings.restore_whitespace { super::rasterizer::check_image_size(reg.orig_width, reg.orig_height)?; }
        selected.push((reg, out_path));
    }
    if selected.is_empty() { return Err("没有匹配的图集区域可解包".into()); }
    for (reg, out_path) in selected {
        let page_meta = &report.pages[reg.page_index];
        if page_images[reg.page_index].is_none() {
            if !page_meta.exists {
                return Err(format!(
                    "找不到图集图片 '{}', 请确认 PNG 与 .atlas 同目录或指定图片目录",
                    page_meta.image_path.display()
                ));
            }
            let img = image::open(&page_meta.image_path)
                .map_err(|e| format!("读取图集图片 '{}' 失败: {e}", page_meta.image_path.display()))?
                .to_rgba8();
            page_images[reg.page_index] = Some(img);
        }
        let src = page_images[reg.page_index].as_ref().unwrap();
        let (pw, ph) = (src.width(), src.height());
        let un_pma = settings.unpremultiply_alpha || page_meta.pma;

        // 提取子图并按需精确反旋回正向姿态
        let (cw, ch) = if settings.unrotate {
            (reg.width, reg.height)
        } else if reg.rotate_deg == 90 || reg.rotate_deg == 270 {
            (reg.height, reg.width)
        } else {
            (reg.width, reg.height)
        };
        let mut sprite = RgbaImage::new(cw, ch);
        for sy in 0..ch {
            for sx in 0..cw {
                let (ax, ay) = if settings.unrotate {
                    match reg.rotate_deg {
                        90 => (reg.x + sy, reg.y + reg.width.saturating_sub(1).saturating_sub(sx)),
                        180 => (
                            reg.x + reg.width.saturating_sub(1).saturating_sub(sx),
                            reg.y + reg.height.saturating_sub(1).saturating_sub(sy),
                        ),
                        270 => (reg.x + reg.height.saturating_sub(1).saturating_sub(sy), reg.y + sx),
                        _ => (reg.x + sx, reg.y + sy),
                    }
                } else {
                    (reg.x + sx, reg.y + sy)
                };
                if ax < pw && ay < ph {
                    let px = *src.get_pixel(ax, ay);
                    sprite.put_pixel(
                        sx,
                        sy,
                        if un_pma {
                            Rgba(unpremultiply_rgba(px[0], px[1], px[2], px[3]))
                        } else {
                            px
                        },
                    );
                }
            }
        }

        // 按需恢复透明白边到打包前的原始画布尺寸与坐标
        let final_img = if settings.restore_whitespace && settings.unrotate && reg.trimmed {
            let ow = reg.orig_width.max(reg.width);
            let oh = reg.orig_height.max(reg.height);
            let trim_top = oh.saturating_sub(reg.offset_y).saturating_sub(reg.height);
            let mut full = RgbaImage::new(ow, oh);
            for sy in 0..reg.height {
                for sx in 0..reg.width {
                    let dx = reg.offset_x + sx;
                    let dy = trim_top + sy;
                    if dx < ow && dy < oh {
                        full.put_pixel(dx, dy, *sprite.get_pixel(sx, sy));
                    }
                }
            }
            full
        } else {
            sprite
        };

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("创建子目录 '{}' 失败: {e}", parent.display()))?;
        }
        final_img
            .save(&out_path)
            .map_err(|e| format!("写出散图 '{}' 失败: {e}", out_path.display()))?;
        unpacked_count += 1;
    }

    Ok(TextureUnpackReport {
        output_dir: output_dir.to_path_buf(),
        unpacked_count,
    })
}

fn build_safe_region_path(root: &Path, name: &str, preserve_subfolders: bool) -> PathBuf {
    let clean = name.trim().replace('\\', "/");
    let stripped = clean.trim_end_matches(".png").trim_end_matches(".PNG");
    let parts: Vec<&str> = stripped
        .split('/')
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .collect();
    if parts.is_empty() {
        return root.join("region.png");
    }
    if preserve_subfolders {
        let mut p = root.to_path_buf();
        for seg in &parts[..parts.len() - 1] {
            p.push(sanitize_filename(seg));
        }
        p.push(format!("{}.png", sanitize_filename(parts[parts.len() - 1])));
        p
    } else {
        let flat = parts
            .into_iter()
            .map(sanitize_filename)
            .collect::<Vec<_>>()
            .join("_");
        root.join(format!("{flat}.png"))
    }
}

fn sanitize_filename(s: &str) -> String {
    let mut name: String = s.trim_end_matches([' ', '.']).chars()
        .map(|c| match c {
            c if c.is_control() => '_',
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if name.is_empty() || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit()) { name.insert(0, '_'); }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::texture_packer::{TexturePackSettings, pack_folder_to_atlas};

    #[test]
    fn roundtrip_pack_and_unpack_with_trim_and_rotation() {
        let tmp = std::env::temp_dir().join("seric_atlas_roundtrip_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let in_dir = tmp.join("in/sub");
        let pack_dir = tmp.join("packed");
        let out_dir = tmp.join("unpacked");
        std::fs::create_dir_all(&in_dir).unwrap();

        // 构造含透明白边与非对称彩色图案的散图以验证裁剪和 90° 旋转精确还原
        let mut img = RgbaImage::new(24, 16);
        for y in 3..11 {
            for x in 5..19 {
                img.put_pixel(x, y, Rgba([(x * 11) as u8, (y * 19) as u8, 200, 255]));
            }
        }
        img.save(in_dir.join("arm.png")).unwrap();

        let mut cfg = TexturePackSettings::default();
        cfg.allow_rotation = true;
        cfg.strip_whitespace_x = true;
        cfg.strip_whitespace_y = true;
        let pack = pack_folder_to_atlas(&tmp.join("in"), &pack_dir, "hero", &cfg).unwrap();
        assert_eq!(pack.total_sprites, 1);

        let unpack = unpack_spine_atlas(&pack.atlas_path, &out_dir, &TextureUnpackSettings::default()).unwrap();
        assert_eq!(unpack.unpacked_count, 1);
        let restored = image::open(out_dir.join("sub/arm.png")).unwrap().to_rgba8();
        assert_eq!(restored.dimensions(), img.dimensions());
        assert_eq!(restored.as_raw(), img.as_raw());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
