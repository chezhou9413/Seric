// Spine / libGDX 开放文本图集 (.atlas) 解析器（兼容 3.x 与 4.x 格式，支持多页图集与旋转裁切）

use std::collections::HashMap;
use std::path::{Path, PathBuf};

// 单张图集页面描述
#[derive(Debug, Clone)]
pub struct AtlasPage {
    pub texture_id: u32,
    pub image_name: String,
    pub image_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub pma: bool,
}

// 图集中的单个子图区域
#[derive(Debug, Clone)]
pub struct AtlasRegion {
    pub name: String,
    pub page_index: usize,
    pub texture_id: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub orig_width: f32,
    pub orig_height: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    // 图集内顺时针旋转角度（0 / 90 / 180 / 270）
    pub rotate_deg: i32,
}

impl AtlasRegion {
    // 判断子图在打包时是否裁去了透明白边
    pub fn is_trimmed(&self) -> bool {
        self.offset_x.abs() > 1e-3
            || self.offset_y.abs() > 1e-3
            || (self.orig_width - self.width).abs() > 1e-3
            || (self.orig_height - self.height).abs() > 1e-3
    }

    // 将附件局部归一化 UV (0..1, 0..1) 映射为整张图集上的实际 UV，自动处理旋转打包
    pub fn map_uv(&self, lu: f32, lv: f32, page_w: f32, page_h: f32) -> [f32; 2] {
        let pw = page_w.max(1.0);
        let ph = page_h.max(1.0);
        match self.rotate_deg.rem_euclid(360) {
            90 => [
                (self.x + lv * self.height) / pw,
                (self.y + (1.0 - lu) * self.width) / ph,
            ],
            180 => [
                (self.x + (1.0 - lu) * self.width) / pw,
                (self.y + (1.0 - lv) * self.height) / ph,
            ],
            270 => [
                (self.x + (1.0 - lv) * self.height) / pw,
                (self.y + lu * self.width) / ph,
            ],
            _ => [
                (self.x + lu * self.width) / pw,
                (self.y + lv * self.height) / ph,
            ],
        }
    }

    // 将未裁切原图归一化 UV（MeshAttachment 专用）按白边偏移与旋转精确映射到图集区域
    pub fn map_uv_trimmed(&self, lu: f32, lv: f32, page_w: f32, page_h: f32) -> [f32; 2] {
        if !self.is_trimmed() {
            return self.map_uv(lu, lv, page_w, page_h);
        }
        let pw = page_w.max(1.0);
        let ph = page_h.max(1.0);
        let ow = self.orig_width.max(self.width).max(1.0);
        let oh = self.orig_height.max(self.height).max(1.0);
        let trim_top = (oh - self.offset_y - self.height).max(0.0);
        let px_u = (lu * ow - self.offset_x).clamp(0.0, self.width);
        let px_v = (lv * oh - trim_top).clamp(0.0, self.height);
        match self.rotate_deg.rem_euclid(360) {
            90 => [(self.x + px_v) / pw, (self.y + self.width - px_u) / ph],
            180 => [
                (self.x + self.width - px_u) / pw,
                (self.y + self.height - px_v) / ph,
            ],
            270 => [(self.x + self.height - px_v) / pw, (self.y + px_u) / ph],
            _ => [(self.x + px_u) / pw, (self.y + px_v) / ph],
        }
    }

    // 返回未旋转时的轴对齐 UV 矩形 [u0, v0, u1, v1]
    pub fn rect_uv(&self, page_w: f32, page_h: f32) -> [f32; 4] {
        let pw = page_w.max(1.0);
        let ph = page_h.max(1.0);
        [
            self.x / pw,
            self.y / ph,
            (self.x + self.width) / pw,
            (self.y + self.height) / ph,
        ]
    }
}

// 解析完成的图集集合
#[derive(Debug, Default)]
pub struct SpineAtlas {
    pub pages: Vec<AtlasPage>,
    pub regions: HashMap<String, AtlasRegion>,
}

impl SpineAtlas {
    // 按附件名或路径查找对应图集区域（兼容去后缀或带序列索引后缀）
    pub fn find_region(&self, key: &str) -> Option<&AtlasRegion> {
        if let Some(r) = self.regions.get(key) {
            return Some(r);
        }
        let trimmed = key.trim_end_matches(".png").trim_end_matches(".PNG");
        self.regions.get(trimmed)
    }

    // 解析 .atlas 文本文件，自动从同目录解析关联 PNG 尺寸
    pub fn parse_file(atlas_path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(atlas_path)
            .map_err(|e| format!("读取 .atlas 文件失败: {e}"))?;
        let base_dir = atlas_path.parent().unwrap_or_else(|| Path::new("."));
        Self::parse_str(&text, base_dir)
    }

    // 从字符串内容解析 Spine 3.x / 4.x 图集
    pub fn parse_str(text: &str, base_dir: &Path) -> Result<Self, String> {
        let mut atlas = Self::default();
        let mut current_page: Option<usize> = None;
        let mut current_region: Option<AtlasRegion> = None;

        let flush_region = |reg_slot: &mut Option<AtlasRegion>, map: &mut HashMap<String, AtlasRegion>| -> Result<(), String> {
            if let Some(mut r) = reg_slot.take() {
                if r.orig_width <= 0.0 {
                    r.orig_width = r.width;
                }
                if r.orig_height <= 0.0 {
                    r.orig_height = r.height;
                }
                if ![r.x, r.y, r.offset_x, r.offset_y, r.width, r.height, r.orig_width, r.orig_height].iter().all(|v| v.is_finite() && *v >= 0.0 && v.fract() == 0.0)
                    || r.width < 1.0 || r.height < 1.0 || r.width + r.offset_x > r.orig_width || r.height + r.offset_y > r.orig_height || r.rotate_deg % 90 != 0 {
                    return Err(format!("图集区域 {} 的尺寸、偏移或旋转无效", r.name));
                }
                if map.contains_key(&r.name) { return Err(format!("图集区域名称重复：{}", r.name)); }
                map.insert(r.name.clone(), r);
            }
            Ok(())
        };

        for raw_line in text.trim_start_matches('\u{feff}').lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim();

            if trimmed.is_empty() {
                flush_region(&mut current_region, &mut atlas.regions)?;
                current_page = None;
                continue;
            }

            // 尚未进入页面时，非空行即新页面图片文件名
            if current_page.is_none() {
                let image_name = trimmed.to_string();
                let image_path = base_dir.join(&image_name);
                let (w, h) = image::image_dimensions(&image_path).unwrap_or((0, 0));
                let tex_id = (atlas.pages.len() as u32) + 1;
                atlas.pages.push(AtlasPage {
                    texture_id: tex_id,
                    image_name,
                    image_path,
                    width: w,
                    height: h,
                    pma: false,
                });
                current_page = Some(atlas.pages.len() - 1);
                continue;
            }

            let page_idx = current_page.unwrap();
            let has_colon = trimmed.contains(':');

            if !has_colon {
                // 新的子图区域标题行
                flush_region(&mut current_region, &mut atlas.regions)?;
                let tex_id = atlas.pages[page_idx].texture_id;
                current_region = Some(AtlasRegion {
                    name: trimmed.to_string(),
                    page_index: page_idx,
                    texture_id: tex_id,
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                    orig_width: 0.0,
                    orig_height: 0.0,
                    offset_x: 0.0,
                    offset_y: 0.0,
                    rotate_deg: 0,
                });
                continue;
            }

            let Some((k, v)) = trimmed.split_once(':') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();

            if let Some(reg) = current_region.as_mut() {
                parse_region_prop(reg, key, val);
            } else if key == "size" {
                let nums = parse_f32_list(val);
                if nums.len() >= 2 && atlas.pages[page_idx].width == 0 {
                    atlas.pages[page_idx].width = nums[0].max(1.0) as u32;
                    atlas.pages[page_idx].height = nums[1].max(1.0) as u32;
                }
            } else if key == "pma" && val.eq_ignore_ascii_case("true") {
                atlas.pages[page_idx].pma = true;
            }
        }

        flush_region(&mut current_region, &mut atlas.regions)?;

        // 兜底为未读取到尺寸的页面推断最小包围盒
        for (pi, page) in atlas.pages.iter_mut().enumerate() {
            if page.width == 0 || page.height == 0 {
                let mut mw = 1.0_f32;
                let mut mh = 1.0_f32;
                for r in atlas.regions.values().filter(|r| r.page_index == pi) {
                    let (rw, rh) = if r.rotate_deg % 180 != 0 {
                        (r.height, r.width)
                    } else {
                        (r.width, r.height)
                    };
                    mw = mw.max(r.x + rw);
                    mh = mh.max(r.y + rh);
                }
                page.width = mw.ceil() as u32;
                page.height = mh.ceil() as u32;
            }
        }

        for region in atlas.regions.values() {
            let page = &atlas.pages[region.page_index];
            let (w,h) = if region.rotate_deg % 180 == 0 { (region.width, region.height) } else { (region.height, region.width) };
            if region.x + w > page.width as f32 || region.y + h > page.height as f32 {
                return Err(format!("图集区域 {} 超出页面 {}（{} × {}）", region.name, page.image_name, page.width, page.height));
            }
        }
        if atlas.regions.is_empty() { return Err("图集中没有可用区域".into()); }
        Ok(atlas)
    }
}

fn parse_region_prop(reg: &mut AtlasRegion, key: &str, val: &str) {
    match key {
        "bounds" => {
            // Spine 4.x 格式: bounds: x, y, w, h
            let n = parse_f32_list(val);
            if n.len() >= 4 {
                reg.x = n[0];
                reg.y = n[1];
                reg.width = n[2];
                reg.height = n[3];
            }
        }
        "offsets" => {
            // Spine 4.x 格式: offsets: ox, oy, ow, oh
            let n = parse_f32_list(val);
            if n.len() >= 4 {
                reg.offset_x = n[0];
                reg.offset_y = n[1];
                reg.orig_width = n[2];
                reg.orig_height = n[3];
            }
        }
        "xy" => {
            // Spine 3.x 格式: xy: x, y
            let n = parse_f32_list(val);
            if n.len() >= 2 {
                reg.x = n[0];
                reg.y = n[1];
            }
        }
        "size" => {
            let n = parse_f32_list(val);
            if n.len() >= 2 {
                reg.width = n[0];
                reg.height = n[1];
            }
        }
        "orig" => {
            let n = parse_f32_list(val);
            if n.len() >= 2 {
                reg.orig_width = n[0];
                reg.orig_height = n[1];
            }
        }
        "offset" => {
            let n = parse_f32_list(val);
            if n.len() >= 2 {
                reg.offset_x = n[0];
                reg.offset_y = n[1];
            }
        }
        "rotate" => {
            reg.rotate_deg = match val {
                "true" => 90,
                "false" => 0,
                other => other.parse::<i32>().unwrap_or(0),
            };
        }
        _ => {}
    }
}

fn parse_f32_list(val: &str) -> Vec<f32> {
    val.split(',')
        .filter_map(|s| s.trim().parse::<f32>().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    //声明尺寸可单独用于解析，越界和重名区域都应指出原始资源名。
    #[test]
    fn validates_rotated_regions_and_repeated_names() {
        let header = "\u{feff}sheet.png\nsize: 32,16\npma: true\n";
        let region = "ribbon\n  bounds: 22,0,14,8\n  rotate: 90\n";
        let atlas = SpineAtlas::parse_str(&format!("{header}{region}"), Path::new("")).unwrap();
        assert!(atlas.pages[0].pma);
        assert!(SpineAtlas::parse_str(&format!("{header}{region}{region}"), Path::new("")).unwrap_err().contains("重复"));
        assert!(SpineAtlas::parse_str(&format!("{header}ribbon\n  bounds: 30,0,4,4"), Path::new("")).unwrap_err().contains("ribbon"));
    }
}
