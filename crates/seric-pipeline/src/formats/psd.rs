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

    // PSD 图层从底到顶遍历，保持与原文件一致的叠放顺序
    for (idx, layer) in psd.layers().iter().enumerate() {
        if !layer.visible() {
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
    current: &mut SkeletonData,
    layers: PsdImportReport,
) -> Result<PsdMergeReport, String> {
    use std::collections::{HashMap, HashSet};
    let mut merged = current.clone();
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
        let mut matches = merged
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.name == slot.name);
        let existing = matches.next().map(|(i, _)| i);
        if matches.next().is_some() {
            return Err(format!(
                "工程中有多个「{}」插槽，无法唯一匹配 PSD 图层",
                slot.name
            ));
        }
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
            if shared
                && let Some(Attachment::Mesh(m)) = &target.attachment
                && m.texture_id != 0
                && merged
                    .textures
                    .iter()
                    .find(|t| t.id == texture)
                    .is_some_and(|t| t.name != slot.name)
            {
                return Err(format!(
                    "网格「{}」使用共用图集，请先解包图集，再合并图层以保留 UV",
                    target.name
                ));
            }
            if texture != 0 && !shared {
                reuse = merged.textures.iter().position(|t| t.id == texture);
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
            let bone = src.bones[slot.bone_index].clone();
            if merged.bones.iter().any(|b| b.name == bone.name) {
                return Err(format!("新图层「{}」与既有骨骼重名", bone.name));
            }
            slot.bone_index = merged.bones.len();
            merged.bones.push(bone);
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
    *current = merged;
    Ok(PsdMergeReport {
        updated_layers: updated,
        added_layers: added,
        canvas_width: layers.canvas_width,
        canvas_height: layers.canvas_height,
    })
}
