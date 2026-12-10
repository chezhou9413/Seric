// PSD 文件直接解析导入：自动提取可见图层、裁剪透明边、导出 PNG 并按原位生成骨架

use crate::img_util::find_rgba_opaque_bounds;
use image::RgbaImage;
use psd::Psd;
use seric_core::{
    Animation, Attachment, BlendMode, BoneData, BonePose, Color, InheritMode, RegionAttachment,
    SkeletonData, SlotData, TextureAsset, compile_skeleton,
};
use std::path::Path;

pub struct PsdImportReport {
    pub skeleton: SkeletonData,
    pub layer_count: usize,
    pub canvas_width: u32,
    pub canvas_height: u32,
}

// PSD 增量合并结果摘要
pub struct PsdMergeReport {
    pub updated_layers: usize,
    pub added_layers: usize,
    pub canvas_width: u32,
    pub canvas_height: u32,
}

//命令行和 MCP 导入 PSD 后交付可移动的工程包，图层纹理按工程内的相对路径定位。
pub fn import_psd_to_package(source: &Path, dest: &Path) -> Result<PsdImportReport, String> {
    crate::project_package::publish(dest, |dir| {
        let assets = dir.join("assets");
        let mut report = import_psd_to_skeleton(source, &assets)?;
        for texture in &mut report.skeleton.textures {
            let name = Path::new(&texture.path)
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("图层「{}」没有可用的贴图文件名", texture.name))?;
            texture.path = format!("assets/{name}");
        }
        crate::project_package::write_import(dir, &report.skeleton, "PSD")?;
        Ok(report)
    })
}

// 解析 PSD 文件，将可见图层切图到 out_images_dir 并返回精确对齐的 SkeletonData
pub fn import_psd_to_skeleton(
    psd_path: &Path,
    out_images_dir: &Path,
) -> Result<PsdImportReport, String> {
    let bytes = std::fs::read(psd_path).map_err(|e| format!("读取 PSD 文件失败: {e}"))?;
    let psd = Psd::from_bytes(&bytes).map_err(|e| format!("解析 PSD 结构失败: {e}"))?;
    let layer_visibilities = parse_psd_layer_visibilities(&bytes)?;
    if layer_visibilities.len() != psd.layers().len() {
        return Err(format!(
            "PSD 图层可见性数量（{}）与解析图层数（{}）不一致",
            layer_visibilities.len(),
            psd.layers().len()
        ));
    }
    std::fs::create_dir_all(out_images_dir).map_err(|e| format!("创建切图输出目录失败: {e}"))?;

    let canvas_w = psd.width();
    let canvas_h = psd.height();
    crate::output::rasterizer::check_image_size(canvas_w, canvas_h)?;
    let half_w = canvas_w as f32 * 0.5;
    let half_h = canvas_h as f32 * 0.5;

    let project_name = psd_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "PSD 工程".to_string());

    let mut bones = vec![BoneData {
        name: "根骨骼".to_string(),
        parent: None,
        length: 40.0,
        inherit: InheritMode::Normal,
        setup: BonePose::default(),
        control: None,
    }];
    let mut slots = Vec::new();
    let mut textures = Vec::new();

    // 按 PSD 原始图层 flags（bit 1 == 0 表示可见）与父级图层组可见性过滤隐藏图层
    for (idx, layer) in psd.layers().iter().enumerate() {
        if !layer_visibilities[idx] {
            continue;
        }
        let full_rgba = layer.rgba();
        let expected = (canvas_w as usize) * (canvas_h as usize) * 4;
        if full_rgba.len() != expected {
            return Err(format!("图层 {} 的像素长度与画布不符", layer.name()));
        }
        let Some((min_x, min_y, max_x, max_y)) =
            find_rgba_opaque_bounds(canvas_w, canvas_h, &full_rgba, 1)
        else {
            continue;
        };

        //psd 的混合模式枚举位于私有模块，使用其公开方法返回的判别值。
        let blend_mode = match layer.blend_mode() as u8 {
            0 | 1 => BlendMode::Normal,
            4 => BlendMode::Multiply,
            9 => BlendMode::Screen,
            11 => BlendMode::Additive,
            _ => {
                return Err(format!(
                    "图层 {} 的混合模式 {:?} 需要先在 PSD 中合并",
                    layer.name(),
                    layer.blend_mode()
                ));
            }
        };
        let crop_w = max_x - min_x + 1;
        let crop_h = max_y - min_y + 1;
        let mut cropped = RgbaImage::new(crop_w, crop_h);
        for (row, destination) in cropped
            .as_mut()
            .chunks_exact_mut(crop_w as usize * 4)
            .enumerate()
        {
            let start = (((min_y as usize + row) * canvas_w as usize) + min_x as usize) * 4;
            destination.copy_from_slice(&full_rgba[start..start + destination.len()]);
        }

        let layer_name = layer.name().trim().to_string();
        let display_name = if layer_name.is_empty() {
            format!("图层_{idx}")
        } else {
            layer_name
        };
        let safe_file: String = display_name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let tex_id = (textures.len() + 1) as u32;
        let out_png = out_images_dir.join(format!("{tex_id:02}_{safe_file}.png"));
        cropped
            .save(&out_png)
            .map_err(|e| format!("保存图层切图 '{}' 失败: {e}", out_png.display()))?;

        // 将 PSD 左上角原点转换为 Seric 画布中心、Y 轴向上的世界坐标
        let center_x = (min_x as f32 + crop_w as f32 * 0.5) - half_w;
        let center_y = half_h - (min_y as f32 + crop_h as f32 * 0.5);

        let bone_idx = bones.len();
        bones.push(BoneData {
            name: display_name.clone(),
            parent: Some(0),
            length: (crop_w.max(crop_h) as f32 * 0.45).clamp(20.0, 120.0),
            inherit: InheritMode::Normal,
            setup: BonePose {
                x: center_x,
                y: center_y,
                rotation: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                shear_x: 0.0,
                shear_y: 0.0,
            },
            control: None,
        });

        textures.push(TextureAsset {
            pick_alpha_edges: None,
            id: tex_id,
            name: display_name.clone(),
            path: out_png.to_string_lossy().into_owned(),
            width: crop_w,
            height: crop_h,
        });

        slots.push(SlotData {
            name: display_name.clone(),
            bone_index: bone_idx,
            color: Color::new(1.0, 1.0, 1.0, f32::from(layer.opacity()) / 255.0),
            dark_color: Color::BLACK_ZERO,
            blend_mode,
            visible: true,
            attachment: Some(Attachment::Region(RegionAttachment {
                name: display_name,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                width: crop_w as f32,
                height: crop_h as f32,
                color: Color::WHITE,
                texture_id: tex_id,
                uv: [0.0, 0.0, 1.0, 1.0],
                sequence: None,
            })),
            extra_attachments: Vec::new(),
        });
    }

    if slots.is_empty() {
        return Err("PSD 中没有可导入的可见像素图层".into());
    }
    let mut skeleton = SkeletonData {
        name: project_name,
        bones,
        slots,
        animations: vec![Animation {
            name: "默认动画".to_string(),
            duration: 2.0,
            bone_tracks: Vec::new(),
            slot_tracks: Vec::new(),
            deform_tracks: Vec::new(),
            ik_tracks: Vec::new(),
            transform_tracks: Vec::new(),
            path_tracks: Vec::new(),
            physics_tracks: Vec::new(),
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
            draw_order: Vec::new(),
            events: Vec::new(),
        }],
        skins: Vec::new(),
        constraints: Vec::new(),
        textures,
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        blend_pads: Vec::new(),
        state_machine: None,
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    compile_skeleton(&mut skeleton)?;

    let layer_count = skeleton.slots.len();
    Ok(PsdImportReport {
        skeleton,
        layer_count,
        canvas_width: canvas_w,
        canvas_height: canvas_h,
    })
}

//增量切图写入独立目录，全部图层通过检查后才替换当前骨架。
pub fn merge_psd_into_skeleton(
    skeleton: &mut SkeletonData,
    psd_path: &Path,
    out_images_dir: &Path,
) -> Result<PsdMergeReport, String> {
    let (merged, report) = prepare_psd_merge(skeleton, psd_path, out_images_dir)?;
    *skeleton = merged;
    Ok(report)
}

//生成合并后的骨架，让编辑器在成功时直接将原工程移入撤销历史。
pub fn prepare_psd_merge(
    skeleton: &SkeletonData,
    psd_path: &Path,
    out_images_dir: &Path,
) -> Result<(SkeletonData, PsdMergeReport), String> {
    std::fs::create_dir_all(out_images_dir).map_err(|e| format!("创建切图目录失败：{e}"))?;
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let revision = out_images_dir.join(format!("merge-{}-{time}", std::process::id()));
    std::fs::create_dir(&revision).map_err(|e| format!("创建本次切图目录失败：{e}"))?;
    let result = import_psd_to_skeleton(psd_path, &revision)
        .and_then(|layers| merge_layers(skeleton, layers));
    if result.is_err()
        && let Err(e) = std::fs::remove_dir_all(&revision)
    {
        return Err(format!(
            "{}；清理本次切图 {} 失败：{e}",
            result.err().unwrap(),
            revision.display()
        ));
    }
    result
}

//以唯一图层名匹配既有插槽。复用常规导入的透明度、混合模式和原位布局。
fn merge_layers(
    current: &SkeletonData,
    layers: PsdImportReport,
) -> Result<(SkeletonData, PsdMergeReport), String> {
    use std::collections::{HashMap, HashSet};
    let mut merged = current.clone();
    //仅为原有工程建立索引，保留同名插槽的歧义检查。
    let mut slots_by_name = HashMap::with_capacity(current.slots.len());
    for (i, slot) in current.slots.iter().enumerate() {
        slots_by_name.entry(slot.name.as_str()).and_modify(|index| *index = None).or_insert(Some(i));
    }
    let mut bone_names: HashSet<_> = current.bones.iter().map(|bone| bone.name.as_str()).collect();
    let textures_by_id: HashMap<_, _> = current.textures.iter().enumerate().map(|(i, texture)| (texture.id, i)).collect();
    let mut references = HashMap::new();
    for attachment in current.attachments() {
        let id = match attachment {
            Attachment::Region(r) => r.texture_id,
            Attachment::Mesh(m) => m.texture_id,
            _ => continue,
        };
        *references.entry(id).or_insert(0usize) += 1;
    }
    let mut highest = merged.textures.iter().map(|t| t.id).max().unwrap_or(0);
    let mut updated = 0;
    let mut added = 0;
    let mut names = HashSet::new();
    let src = layers.skeleton;
    for (mut slot, mut image) in src.slots.into_iter().zip(src.textures) {
        if !names.insert(slot.name.clone()) {
            return Err(format!("PSD 中有重名图层「{}」，请先为各层命名", slot.name));
        }
        let existing = match slots_by_name.get(slot.name.as_str()) {
            Some(None) => return Err(format!("工程中有多个「{}」插槽，无法唯一匹配 PSD 图层", slot.name)),
            index => index.copied().flatten(),
        };
        let mut reuse = None;
        if let Some(index) = existing {
            let target = &mut merged.slots[index];
            let texture = match &target.attachment {
                Some(Attachment::Region(r)) => r.texture_id,
                Some(Attachment::Mesh(m)) => m.texture_id,
                _ => {
                    return Err(format!(
                        "「{}」当前是非图像插槽，无法合并此图层",
                        target.name
                    ));
                }
            };
            let shared = references.get(&texture).copied().unwrap_or(0) > 1;
            let texture_index = textures_by_id.get(&texture).copied();
            if shared
                && let Some(Attachment::Mesh(m)) = &target.attachment
                && m.texture_id != 0
                && texture_index.is_some_and(|i| merged.textures[i].name != slot.name)
            {
                return Err(format!(
                    "网格「{}」使用共用图集，请先解包图集，再合并图层以保留 UV",
                    target.name
                ));
            }
            if texture != 0 && !shared {
                reuse = texture_index;
            }
        }
        let id = if let Some(i) = reuse {
            merged.textures[i].id
        } else {
            highest = highest.checked_add(1).ok_or("纹理 ID 已用尽")?;
            highest
        };
        image.id = id;
        if let Some(index) = existing {
            let target = &mut merged.slots[index];
            match &mut target.attachment {
                Some(Attachment::Region(r)) => {
                    r.texture_id = id;
                    r.width = image.width as f32;
                    r.height = image.height as f32;
                    r.uv = [0.0, 0.0, 1.0, 1.0];
                }
                Some(Attachment::Mesh(m)) => m.texture_id = id,
                _ => unreachable!("图层类型已检查"),
            }
            updated += 1;
        } else {
            let bone = &src.bones[slot.bone_index];
            if !bone_names.insert(bone.name.as_str()) {
                return Err(format!("新图层「{}」与既有骨骼重名", bone.name));
            }
            slot.bone_index = merged.bones.len();
            merged.bones.push(bone.clone());
            if let Some(Attachment::Region(r)) = &mut slot.attachment {
                r.texture_id = id;
            }
            merged.slots.push(slot);
            added += 1;
        }
        if let Some(i) = reuse {
            merged.textures[i] = image;
        } else {
            merged.textures.push(image);
        }
    }
    compile_skeleton(&mut merged)?;
    let report = PsdMergeReport {
        updated_layers: updated,
        added_layers: added,
        canvas_width: layers.canvas_width,
        canvas_height: layers.canvas_height,
    };
    Ok((merged, report))
}

// 直接解析 PSD 图层记录中的原始可见位与分组栈，规避 psd 0.3.5 对 bit 1 取反及未继承组隐藏状态的问题
fn parse_psd_layer_visibilities(bytes: &[u8]) -> Result<Vec<bool>, String> {
    const PSD_HEADER_LEN: usize = 26;
    if bytes.len() < PSD_HEADER_LEN || &bytes[0..4] != b"8BPS" {
        return Err("PSD 文件头无效".to_string());
    }
    let mut pos = PSD_HEADER_LEN;
    // 跳过 Color Mode Data 与 Image Resources 两个主段
    for _ in 0..2 {
        let len = read_be_u32(bytes, &mut pos)? as usize;
        advance_pos(bytes.len(), &mut pos, len)?;
    }

    let lm_len = read_be_u32(bytes, &mut pos)? as usize;
    if lm_len == 0 {
        return Ok(Vec::new());
    }
    let lm_end = pos
        .checked_add(lm_len)
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| "PSD 图层与蒙版段长度越界".to_string())?;
    let layer_info_len = read_be_u32(bytes, &mut pos)? as usize;
    if layer_info_len == 0 {
        return Ok(Vec::new());
    }
    if pos + 2 > lm_end {
        return Err("PSD 图层数量字段越界".to_string());
    }
    let layer_count = read_be_i16(bytes, &mut pos)?.unsigned_abs() as usize;

    let mut records = Vec::with_capacity(layer_count);
    for _ in 0..layer_count {
        // 矩形边界（top/left/bottom/right 共 16 字节）
        advance_pos(lm_end, &mut pos, 16)?;
        let channel_count = read_be_u16(bytes, &mut pos)? as usize;
        // 每个通道记录占 6 字节（2 字节 ID + 4 字节数据长度）
        advance_pos(lm_end, &mut pos, channel_count.saturating_mul(6))?;
        // 混合模式签名(4) + 混合模式键(4) + 不透明度(1) + 剪贴标记(1)
        advance_pos(lm_end, &mut pos, 10)?;
        if pos >= lm_end {
            return Err("PSD 图层标志位越界".to_string());
        }
        // Adobe PSD 规范：flags bit 1（0x02）为 1 表示隐藏，0 表示可见
        let own_visible = (bytes[pos] & 0x02) == 0;
        pos += 1;
        // 跳过 1 字节填充位
        advance_pos(lm_end, &mut pos, 1)?;

        let extra_len = read_be_u32(bytes, &mut pos)? as usize;
        let extra_end = pos
            .checked_add(extra_len)
            .filter(|&end| end <= lm_end)
            .ok_or_else(|| "PSD 图层扩展数据越界".to_string())?;

        // 跳过图层蒙版数据、混合范围数据与 4 字节对齐的 Pascal 图层名
        let mask_len = read_be_u32(bytes, &mut pos)? as usize;
        advance_pos(extra_end, &mut pos, mask_len)?;
        let ranges_len = read_be_u32(bytes, &mut pos)? as usize;
        advance_pos(extra_end, &mut pos, ranges_len)?;
        if pos >= extra_end {
            return Err("PSD 图层名长度越界".to_string());
        }
        let name_len = bytes[pos] as usize;
        pos += 1;
        let name_pad = (4 - ((name_len + 1) % 4)) % 4;
        advance_pos(extra_end, &mut pos, name_len + name_pad)?;

        // 读取 lsct 分组分隔标记，保持与 psd::Psd::layers() 一致的分组识别规则
        let mut divider_type = None;
        while pos + 12 <= extra_end
            && (&bytes[pos..pos + 4] == b"8BIM" || &bytes[pos..pos + 4] == b"8B64")
        {
            let key = &bytes[pos + 4..pos + 8];
            let block_len =
                u32::from_be_bytes([bytes[pos + 8], bytes[pos + 9], bytes[pos + 10], bytes[pos + 11]])
                    as usize;
            pos += 12;
            let block_end = pos
                .checked_add(block_len)
                .filter(|&end| end <= extra_end)
                .ok_or_else(|| "PSD 附加图层块长度越界".to_string())?;
            if key == b"lsct" && block_len >= 4 {
                let code = i32::from_be_bytes([
                    bytes[pos],
                    bytes[pos + 1],
                    bytes[pos + 2],
                    bytes[pos + 3],
                ]);
                if matches!(code, 0..=3) {
                    divider_type = Some(code);
                }
            }
            pos = block_end;
        }
        pos = extra_end;
        records.push((own_visible, divider_type));
    }

    // 与 psd 0.3.5 一致，反转记录顺序后按分组栈计算每个像素图层的最终可见性
    records.reverse();
    let mut group_visible_stack = vec![true];
    let mut visibilities = Vec::with_capacity(records.len());
    for (own_visible, divider_type) in records {
        let parent_visible = *group_visible_stack.last().unwrap_or(&true);
        match divider_type {
            Some(1) | Some(2) => group_visible_stack.push(parent_visible && own_visible),
            Some(3) => {
                if group_visible_stack.len() > 1 {
                    group_visible_stack.pop();
                }
            }
            _ => visibilities.push(parent_visible && own_visible),
        }
    }
    Ok(visibilities)
}

// 从大端序字节流读取 u16 并推进游标
fn read_be_u16(bytes: &[u8], pos: &mut usize) -> Result<u16, String> {
    let end = pos.checked_add(2).filter(|&e| e <= bytes.len()).ok_or("PSD 数据意外截断")?;
    let val = u16::from_be_bytes([bytes[*pos], bytes[*pos + 1]]);
    *pos = end;
    Ok(val)
}

// 从大端序字节流读取 i16 并推进游标
fn read_be_i16(bytes: &[u8], pos: &mut usize) -> Result<i16, String> {
    let end = pos.checked_add(2).filter(|&e| e <= bytes.len()).ok_or("PSD 数据意外截断")?;
    let val = i16::from_be_bytes([bytes[*pos], bytes[*pos + 1]]);
    *pos = end;
    Ok(val)
}

// 从大端序字节流读取 u32 并推进游标
fn read_be_u32(bytes: &[u8], pos: &mut usize) -> Result<u32, String> {
    let end = pos.checked_add(4).filter(|&e| e <= bytes.len()).ok_or("PSD 数据意外截断")?;
    let val = u32::from_be_bytes([
        bytes[*pos],
        bytes[*pos + 1],
        bytes[*pos + 2],
        bytes[*pos + 3],
    ]);
    *pos = end;
    Ok(val)
}

// 在给定上界内推进字节游标
fn advance_pos(limit: usize, pos: &mut usize, count: usize) -> Result<(), String> {
    let next = pos.checked_add(count).filter(|&e| e <= limit).ok_or("PSD 段长度越界")?;
    *pos = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestLayer<'a> {
        name: &'a str,
        // PSD 规范中 bit 1 为 1 表示隐藏，0 表示可见
        visible: bool,
        divider: Option<i32>,
        rgba: Option<[u8; 4]>,
    }

    // 构造一个 2x2 的标准 PSD 文件字节流用于验证可见图层与分组过滤
    fn build_test_psd(layers: &[TestLayer<'_>]) -> Vec<u8> {
        let mut out = Vec::new();
        // 1. File Header (26 bytes): 8BPS, version=1, reserved=6B, channels=4, height=2, width=2, depth=8, mode=RGB(3)
        out.extend_from_slice(b"8BPS");
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&[0u8; 6]);
        out.extend_from_slice(&4u16.to_be_bytes());
        out.extend_from_slice(&2u32.to_be_bytes());
        out.extend_from_slice(&2u32.to_be_bytes());
        out.extend_from_slice(&8u16.to_be_bytes());
        out.extend_from_slice(&3u16.to_be_bytes());
        // 2. Color Mode Data (empty) & 3. Image Resources (empty)
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes());

        // 4. Layer and Mask Information
        let mut layer_info = Vec::new();
        layer_info.extend_from_slice(&(layers.len() as i16).to_be_bytes());
        let mut channel_blobs = Vec::new();
        for layer in layers {
            let has_pixels = layer.rgba.is_some();
            let (top, left, bottom, right) = if has_pixels {
                (0i32, 0i32, 2i32, 2i32)
            } else {
                (0, 0, 0, 0)
            };
            layer_info.extend_from_slice(&top.to_be_bytes());
            layer_info.extend_from_slice(&left.to_be_bytes());
            layer_info.extend_from_slice(&bottom.to_be_bytes());
            layer_info.extend_from_slice(&right.to_be_bytes());

            let chan_ids: &[i16] = &[-1, 0, 1, 2];
            layer_info.extend_from_slice(&(chan_ids.len() as u16).to_be_bytes());
            let pixel_bytes = if has_pixels { 4usize } else { 0usize };
            for &cid in chan_ids {
                layer_info.extend_from_slice(&cid.to_be_bytes());
                // 2 字节压缩类型（0=Raw）+ 像素字节数
                layer_info.extend_from_slice(&((2 + pixel_bytes) as u32).to_be_bytes());
            }

            layer_info.extend_from_slice(b"8BIM");
            layer_info.extend_from_slice(b"norm");
            layer_info.push(255); // opacity
            layer_info.push(0); // clipping base
            // bit 3 = 1 (Photoshop 5.0+), bit 1 = 1 表示隐藏，0 表示可见
            let flags = if layer.visible { 0x08u8 } else { 0x0Au8 };
            layer_info.push(flags);
            layer_info.push(0); // filler

            let mut extra = Vec::new();
            extra.extend_from_slice(&0u32.to_be_bytes()); // mask
            extra.extend_from_slice(&0u32.to_be_bytes()); // blending ranges
            let name_bytes = layer.name.as_bytes();
            extra.push(name_bytes.len() as u8);
            extra.extend_from_slice(name_bytes);
            let pad = (4 - ((name_bytes.len() + 1) % 4)) % 4;
            extra.resize(extra.len() + pad, 0);
            if let Some(div) = layer.divider {
                extra.extend_from_slice(b"8BIM");
                extra.extend_from_slice(b"lsct");
                extra.extend_from_slice(&4u32.to_be_bytes());
                extra.extend_from_slice(&div.to_be_bytes());
            }
            layer_info.extend_from_slice(&(extra.len() as u32).to_be_bytes());
            layer_info.extend_from_slice(&extra);

            let rgba = layer.rgba.unwrap_or([0, 0, 0, 0]);
            for &ch_val in &[rgba[3], rgba[0], rgba[1], rgba[2]] {
                channel_blobs.extend_from_slice(&0u16.to_be_bytes()); // Raw
                if has_pixels {
                    channel_blobs.extend_from_slice(&[ch_val; 4]);
                }
            }
        }
        layer_info.extend_from_slice(&channel_blobs);
        if layer_info.len() % 2 != 0 {
            layer_info.push(0);
        }

        let mut lm = Vec::new();
        lm.extend_from_slice(&(layer_info.len() as u32).to_be_bytes());
        lm.extend_from_slice(&layer_info);
        lm.extend_from_slice(&0u32.to_be_bytes()); // global layer mask info

        out.extend_from_slice(&(lm.len() as u32).to_be_bytes());
        out.extend_from_slice(&lm);

        // 5. Image Data Section (Raw, 4 channels * 4 pixels)
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&[255u8; 16]);
        out
    }

    #[test]
    fn import_psd_imports_only_visible_layers_and_skips_hidden_layers_and_groups() {
        let dir = std::env::temp_dir().join(format!("seric_psd_vis_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let psd_path = dir.join("visibility_case.psd");
        let out_imgs = dir.join("imgs");

        // Photoshop 文件中图层自底向上存储：先写组底界（divider=3），再写组内子层，最后写组头（divider=1）
        let bytes = build_test_psd(&[
            TestLayer { name: "visible_root", visible: true, divider: None, rgba: Some([255, 0, 0, 255]) },
            TestLayer { name: "hidden_root", visible: false, divider: None, rgba: Some([0, 255, 0, 255]) },
            TestLayer { name: "</Layer group>", visible: true, divider: Some(3), rgba: None },
            TestLayer { name: "visible_in_visible_group", visible: true, divider: None, rgba: Some([0, 0, 255, 255]) },
            TestLayer { name: "hidden_in_visible_group", visible: false, divider: None, rgba: Some([255, 255, 0, 255]) },
            TestLayer { name: "visible_group", visible: true, divider: Some(1), rgba: None },
            TestLayer { name: "</Layer group>", visible: true, divider: Some(3), rgba: None },
            TestLayer { name: "visible_child_in_hidden_group", visible: true, divider: None, rgba: Some([255, 0, 255, 255]) },
            TestLayer { name: "hidden_group", visible: false, divider: Some(1), rgba: None },
        ]);
        std::fs::write(&psd_path, &bytes).unwrap();

        let report = import_psd_to_skeleton(&psd_path, &out_imgs).unwrap();
        let imported: Vec<&str> = report.skeleton.slots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(imported, vec!["visible_in_visible_group", "visible_root"]);

        // 再验证全部图层均为可见（无隐藏层）时也能完整导入，不会报错
        let all_vis_path = dir.join("all_visible.psd");
        let all_vis_bytes = build_test_psd(&[
            TestLayer { name: "body", visible: true, divider: None, rgba: Some([200, 100, 50, 255]) },
            TestLayer { name: "head", visible: true, divider: None, rgba: Some([100, 200, 50, 255]) },
        ]);
        std::fs::write(&all_vis_path, &all_vis_bytes).unwrap();
        let all_vis_report = import_psd_to_skeleton(&all_vis_path, &dir.join("imgs2")).unwrap();
        let names: Vec<&str> = all_vis_report.skeleton.slots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["head", "body"]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
