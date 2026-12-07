use crate::{Attachment, SkeletonData, SkeletonInstance, TextureAsset, Vec2};
use serde::Serialize;
use std::collections::BTreeMap;

//只替换纹理与 UV，蒙皮、变形、序列帧和裁剪沿用模板附件。
#[derive(Clone, Copy, Debug)]
pub struct RegionMap {
    pub page: u32,
    source: [f32; 4],
    target: [f32; 4],
}

impl RegionMap {
    //把模板内的 UV 线性映射到新图块。
    pub fn uv(&self, u: f32, v: f32) -> (f32, f32) {
        let [a, b, c, d] = self.source;
        let [x, y, z, w] = self.target;
        (
            x + (u - a) * (z - x) / (c - a),
            y + (v - b) * (w - y) / (d - b),
        )
    }
}

//同一骨架模板的不同实例分别保存换图和透明点选遮罩。
#[derive(Debug, Default, Clone)]
pub struct Wardrobe {
    maps: BTreeMap<usize, BTreeMap<String, RegionMap>>,
    pub pages: BTreeMap<u32, TextureAsset>,
}

impl Wardrobe {
    //重新打包同一页时撤销该页的旧映射，保留其他页和其他角色。
    pub fn clear_page(&mut self, page: u32) {
        self.maps.retain(|_, entries| {
            entries.retain(|_, m| m.page != page);
            !entries.is_empty()
        });
        self.pages.remove(&page);
    }

    //按当前实际显示的附件选取映射，表情切换不会串图。
    pub fn region(&self, slot: usize, attachment: &str) -> Option<&RegionMap> {
        self.maps.get(&slot)?.get(attachment)
    }

    //只改动指定插槽的一个附件。
    pub fn assign(&mut self, slot: usize, name: &str, map: Option<RegionMap>) {
        if let Some(m) = map {
            self.maps.entry(slot).or_default().insert(name.into(), m);
        } else if let Some(items) = self.maps.get_mut(&slot) {
            items.remove(name);
        }
    }
}

impl SkeletonInstance {
    //从作者提供的 UV 区域或现有网格边界建立可重复使用的映射。
    pub fn region_map(
        &self,
        data: &SkeletonData,
        slot: usize,
        name: &str,
        page: u32,
        source: Option<[f32; 4]>,
        target: [f32; 4],
    ) -> Result<RegionMap, &'static str> {
        let which = Some(name.to_owned());
        let location = data
            .attachment_location_for_skins(slot, self.effective_skins(), Some(&which))
            .ok_or("当前装扮中找不到指定的模板附件")?;
        let uv = match location.get(data) {
            Attachment::Region(r) => r.uv,
            Attachment::Mesh(m) => m.uvs.iter().fold(
                [
                    f32::INFINITY,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                ],
                |[l, t, r, b], &Vec2 { x, y }| [l.min(x), t.min(y), r.max(x), b.max(y)],
            ),
            _ => return Err("只能给可绘制的区域或网格换图"),
        };
        let uv = source.unwrap_or(uv);
        if page == 0 || !rect_valid(uv) || !rect_valid(target) {
            return Err("图集编号或 UV 区域无效");
        }
        Ok(RegionMap {
            page,
            source: uv,
            target,
        })
    }
}

//允许翻转的 UV，但面积必须非零。
fn rect_valid(r: [f32; 4]) -> bool {
    r.iter().all(|n| n.is_finite()) && r[0] != r[2] && r[1] != r[3]
}

//返回与输入顺序一一对应的像素矩形和归一化 UV。
#[derive(Debug, Clone, Serialize)]
pub struct AtlasRect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    pub uv: [f32; 4],
}

//合图输出使用从上向下的直通透明度 RGBA8。
pub struct RuntimeAtlas {
    pub width: usize,
    pub height: usize,
    pub regions: Vec<AtlasRect>,
    pub rgba: Vec<u8>,
}

impl RuntimeAtlas {
    //在一张图中按高度排架，边缘像素外扩以免线性采样串色。
    pub fn pack(
        sizes: &[[usize; 2]],
        pixels: &[u8],
        limit: usize,
        pad: usize,
    ) -> Result<Self, &'static str> {
        if sizes.is_empty() || limit == 0 || limit > 16384 || pad > limit / 2 {
            return Err("图集尺寸无效");
        }
        let mut offsets = Vec::with_capacity(sizes.len());
        let mut total: usize = 0;
        for &[w, h] in sizes {
            if w == 0 || h == 0 || w > limit - 2 * pad || h > limit - 2 * pad {
                return Err("图块超过图集边长");
            }
            offsets.push(total);
            total = total
                .checked_add(
                    w.checked_mul(h)
                        .and_then(|n| n.checked_mul(4))
                        .ok_or("图块过大")?,
                )
                .ok_or("图块过多")?;
        }
        if total != pixels.len() {
            return Err("图块 RGBA 字节数与尺寸不符");
        }
        let mut order: Vec<_> = (0..sizes.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(sizes[i][1]));
        let mut positions = vec![(0, 0); sizes.len()];
        let (mut x, mut y, mut row, mut width) = (0usize, 0usize, 0usize, 0usize);
        for i in order {
            let [w, h] = sizes[i];
            if x + w + 2 * pad > limit {
                x = 0;
                y += row;
                row = 0;
            }
            if y + h + 2 * pad > limit {
                return Err("指定尺寸放不下全部换装图块");
            }
            positions[i] = (x + pad, y + pad);
            x += w + 2 * pad;
            row = row.max(h + 2 * pad);
            width = width.max(x);
        }
        let height = y + row;
        let count = width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(4))
            .ok_or("图集过大")?;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(count).map_err(|_| "无法分配图集")?;
        rgba.resize(count, 0);
        let mut regions = Vec::with_capacity(sizes.len());
        for (i, &[w, h]) in sizes.iter().enumerate() {
            let (x, y) = positions[i];
            for row in 0..h + 2 * pad {
                let sy = row.saturating_sub(pad).min(h - 1);
                let src = offsets[i] + sy * w * 4;
                let dst = ((y + row - pad) * width + x) * 4;
                rgba[dst..dst + w * 4].copy_from_slice(&pixels[src..src + w * 4]);
                for n in 0..pad {
                    rgba[dst - (n + 1) * 4..dst - n * 4].copy_from_slice(&pixels[src..src + 4]);
                    let right = dst + (w + n) * 4;
                    rgba[right..right + 4].copy_from_slice(&pixels[src + (w - 1) * 4..src + w * 4]);
                }
            }
            regions.push(AtlasRect {
                x,
                y,
                width: w,
                height: h,
                uv: [
                    x as f32 / width as f32,
                    y as f32 / height as f32,
                    (x + w) as f32 / width as f32,
                    (y + h) as f32 / height as f32,
                ],
            });
        }
        Ok(Self {
            width,
            height,
            regions,
            rgba,
        })
    }

    //从输出像素生成与引擎角色包相同的透明命中信息。
    pub fn page(&self, id: u32) -> TextureAsset {
        let mut edges = Vec::new();
        let mut previous = false;
        for (i, px) in self.rgba.chunks_exact(4).enumerate() {
            let visible = px[3] >= 13;
            if visible != previous {
                edges.push(i as u32);
                previous = visible;
            }
        }
        TextureAsset {
            id,
            width: self.width as u32,
            height: self.height as u32,
            name: format!("runtime-{id}"),
            path: String::new(),
            pick_alpha_edges: Some(edges),
        }
    }
}
