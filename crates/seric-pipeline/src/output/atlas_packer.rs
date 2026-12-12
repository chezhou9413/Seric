// 自动图集打包器（Shelf 紧凑装箱 + 边缘像素扩边防采样黑边 + 重写骨架 UV）

use image::RgbaImage;
use seric_core::{Attachment, SkeletonData, TextureAsset};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct AtlasReport {
    pub atlas_png: PathBuf,
    pub width: u32,
    pub height: u32,
    pub packed_count: usize,
}

struct InputSprite {
    old_id: u32,
    name: String,
    img: RgbaImage,
}

// 将骨架引用的全部外部贴图合并为单张图集，写入 atlas.png / atlas.atlas 并重写全部附件 UV
pub fn pack_skeleton_atlas(
    skeleton: &mut SkeletonData,
    out_dir: &Path,
    padding: u32,
) -> Result<AtlasReport, String> {
    //拖尾采样整张纹理，没有可供重映射的子区域。
    if skeleton.attachments().any(|a| matches!(a, Attachment::Trail(t) if t.texture_id != 0)) {
        return Err("带贴图的拖尾需要独立纹理，不能合并图集。请直接导出角色包或单文件工程。".into());
    }
    if skeleton.textures.is_empty() {
        return Err("当前骨架没有可打包的外部贴图".to_string());
    }
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建图集目录失败: {e}"))?;

    let mut sprites = Vec::with_capacity(skeleton.textures.len());
    for tex in &skeleton.textures {
        let img = image::open(&tex.path)
            .map_err(|e| format!("打开贴图 '{}' 失败: {e}", tex.path))?
            .to_rgba8();
        sprites.push(InputSprite {
            old_id: tex.id,
            name: tex.name.clone(),
            img,
        });
    }

    // 按高度降序排列以提升行式装箱利用率
    sprites.sort_by_key(|s| std::cmp::Reverse(s.img.height()));

    let pad = padding.max(2);
    if pad > 4096 || sprites.iter().any(|s| s.img.width().max(s.img.height()) > 8192 - pad * 2) {
        return Err("图集单项含边距超过 8192 像素".into());
    }
    let total_area: u64 = sprites
        .iter()
        .map(|s| (s.img.width() + pad * 2) as u64 * (s.img.height() + pad * 2) as u64)
        .sum();
    let max_w = sprites.iter().map(|s| s.img.width() + pad * 2).max().unwrap_or(64);
    let target_w = next_pow2(((total_area as f64).sqrt() as u32).max(max_w).max(64)).min(8192);

    let mut placements: Vec<(usize, u32, u32)> = Vec::with_capacity(sprites.len());
    let mut cur_x = pad;
    let mut cur_y = pad;
    let mut row_h = 0u32;
    let mut used_w = 0u32;

    for (i, sp) in sprites.iter().enumerate() {
        let w = sp.img.width();
        let h = sp.img.height();
        if cur_x + w + pad > target_w {
            cur_x = pad;
            cur_y += row_h + pad * 2;
            if cur_y > 8192 { return Err("图集超过单页高度上限".into()); }
            row_h = 0;
        }
        placements.push((i, cur_x, cur_y));
        used_w = used_w.max(cur_x + w + pad);
        row_h = row_h.max(h);
        cur_x += w + pad * 2;
    }

    if cur_y + row_h + pad > 8192 {
        return Err("图集超过单页 8192 像素上限，请使用多页打包器".into());
    }
    let atlas_w = next_pow2(used_w.max(64));
    let atlas_h = next_pow2((cur_y + row_h + pad).max(64));
    let mut atlas = RgbaImage::new(atlas_w, atlas_h);

    let mut uv_map: HashMap<u32, [f32; 4]> = HashMap::new();
    let mut meta_lines = vec![
        "atlas.png".to_string(),
        format!("size: {atlas_w}, {atlas_h}"),
        "format: RGBA8888".to_string(),
        "filter: Linear, Linear".to_string(),
    ];

    for (idx, px, py) in placements {
        let sp = &sprites[idx];
        let w = sp.img.width();
        let h = sp.img.height();

        // 复制主体像素
        for y in 0..h {
            for x in 0..w {
                atlas.put_pixel(px + x, py + y, *sp.img.get_pixel(x, y));
            }
        }
        // 外扩 1px 边缘像素防止线性滤波采样黑边
        if px > 0 {
            for y in 0..h {
                atlas.put_pixel(px - 1, py + y, *sp.img.get_pixel(0, y));
            }
        }
        if px + w < atlas_w {
            for y in 0..h {
                atlas.put_pixel(px + w, py + y, *sp.img.get_pixel(w - 1, y));
            }
        }
        if py > 0 {
            for x in 0..w {
                atlas.put_pixel(px + x, py - 1, *sp.img.get_pixel(x, 0));
            }
        }
        if py + h < atlas_h {
            for x in 0..w {
                atlas.put_pixel(px + x, py + h, *sp.img.get_pixel(x, h - 1));
            }
        }

        let u0 = px as f32 / atlas_w as f32;
        let v0 = py as f32 / atlas_h as f32;
        let u1 = (px + w) as f32 / atlas_w as f32;
        let v1 = (py + h) as f32 / atlas_h as f32;
        uv_map.insert(sp.old_id, [u0, v0, u1, v1]);

        meta_lines.push(sp.name.clone());
        meta_lines.push(format!("  xy: {px}, {py}"));
        meta_lines.push(format!("  size: {w}, {h}"));
    }

    let atlas_png = out_dir.join("atlas.png");
    let atlas_meta = out_dir.join("atlas.atlas");
    atlas
        .save(&atlas_png)
        .map_err(|e| format!("保存图集图片失败: {e}"))?;
    crate::write_file_atomic(&atlas_meta, meta_lines.join("\n"))
        .map_err(|e| format!("保存图集清单失败: {e}"))?;

    // 将所有插槽与皮肤内的附件 UV 重映射至图集子区域并指向统一 texture_id = 1
    let remap_att = |att: &mut Attachment| match att {
        Attachment::Region(r) => {
            if let Some(&new_uv) = uv_map.get(&r.texture_id) {
                let [au0, av0, au1, av1] = new_uv;
                let du = au1 - au0;
                let dv = av1 - av0;
                r.uv = [
                    au0 + r.uv[0] * du,
                    av0 + r.uv[1] * dv,
                    au0 + r.uv[2] * du,
                    av0 + r.uv[3] * dv,
                ];
                r.texture_id = 1;
            }
        }
        Attachment::Mesh(m) => {
            if let Some(&new_uv) = uv_map.get(&m.texture_id) {
                let [au0, av0, au1, av1] = new_uv;
                let du = au1 - au0;
                let dv = av1 - av0;
                for uv in &mut m.uvs {
                    uv.x = au0 + uv.x * du;
                    uv.y = av0 + uv.y * dv;
                }
                m.texture_id = 1;
            }
        }
        Attachment::Particle(ptl) => {
            if ptl.texture_id > 0
                && let Some(&new_uv) = uv_map.get(&ptl.texture_id)
            {
                let [au0, av0, au1, av1] = new_uv;
                let du = au1 - au0;
                let dv = av1 - av0;
                ptl.uv = [
                    au0 + ptl.uv[0] * du,
                    av0 + ptl.uv[1] * dv,
                    au0 + ptl.uv[2] * du,
                    av0 + ptl.uv[3] * dv,
                ];
                ptl.texture_id = 1;
            }
        }
        Attachment::Trail(_) => {}
        Attachment::Clipping(_)
        | Attachment::Path(_)
        | Attachment::BoundingBox(_)
        | Attachment::Point(_) => {}
    };

    for att in skeleton.attachments_mut() {
        remap_att(att);
    }

    let packed_count = sprites.len();
    skeleton.textures = vec![TextureAsset {
        pick_alpha_edges: None,
        id: 1,
        name: "atlas".to_string(),
        path: atlas_png.to_string_lossy().into_owned(),
        width: atlas_w,
        height: atlas_h,
    }];

    Ok(AtlasReport {
        atlas_png,
        width: atlas_w,
        height: atlas_h,
        packed_count,
    })
}

fn next_pow2(n: u32) -> u32 {
    n.next_power_of_two()
}
