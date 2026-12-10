// 净室实现 Spine 3.8 / 4.x 开放 JSON + .atlas 转换器（支持骨骼/皮肤/网格权重/裁剪/路径/约束与便携工程包生成）

use super::anim_import::{
    json_f32, json_f32_or, parse_event_defaults, parse_hex_color, parse_spine_animations,
};
use super::atlas::SpineAtlas;
use super::skel::decode_skel_to_json;
use serde_json::Value;
use seric_core::{
    Affine2D, Attachment, BlendMode, BoneData, BonePose, BoneWeight, BoundingBoxAttachment,
    ClippingAttachment, Color, Constraint, DriverSource, IkConstraint, InheritMode, LinkedMeshRef,
    MeshAttachment, PathAttachment, PathSpacingMode, PhysicsConstraint, PointAttachment,
    RegionAttachment, SkeletonData, Skin, SkinEntry, SliderConstraint, SlotData, TextureAsset,
    TransformConstraint, Vec2, compile_skeleton, compute_setup_worlds,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// Spine 导入转换结果摘要
pub struct SpineImportReport {
    pub skeleton: SkeletonData,
    pub spine_version: String,
    pub bone_count: usize,
    pub slot_count: usize,
    pub skin_count: usize,
    pub constraint_count: usize,
    pub anim_count: usize,
    pub texture_count: usize,
}

// 贴图来源解析器（优先使用 .atlas，缺省时尝试同目录或 images/ 下的散图 PNG）
struct TextureResolver {
    atlas: SpineAtlas,
    search_dirs: Vec<PathBuf>,
    loose_map: HashMap<String, u32>,
    loose_files: Vec<(u32, String, PathBuf, u32, u32)>,
}

impl TextureResolver {
    fn new(atlas: SpineAtlas, json_dir: &Path, images_hint: Option<&str>) -> Self {
        let mut search_dirs = Vec::new();
        if let Some(h) = images_hint
            && !h.is_empty()
        {
            search_dirs.push(json_dir.join(h));
        }
        search_dirs.push(json_dir.join("images"));
        search_dirs.push(json_dir.to_path_buf());
        Self {
            atlas,
            search_dirs,
            loose_map: HashMap::new(),
            loose_files: Vec::new(),
        }
    }

    fn resolve_loose_png(&mut self, key: &str) -> Option<(u32, u32, u32)> {
        if let Some(&id) = self.loose_map.get(key) {
            let entry = self.loose_files.iter().find(|e| e.0 == id)?;
            return Some((id, entry.3, entry.4));
        }
        let clean = key.trim_end_matches(".png").trim_end_matches(".PNG");
        for dir in &self.search_dirs {
            let cand = dir.join(format!("{clean}.png"));
            if cand.is_file() {
                let (w, h) = image::image_dimensions(&cand).unwrap_or((64, 64));
                let next_id = (self.atlas.pages.len() + self.loose_files.len()) as u32 + 1;
                let file_name = format!("loose_{next_id}_{}.png", clean.replace(['/', '\\'], "_"));
                self.loose_map.insert(key.to_string(), next_id);
                self.loose_files.push((next_id, file_name, cand, w, h));
                return Some((next_id, w, h));
            }
        }
        None
    }
}

// 将 Spine JSON 或 Spine 3.8 二进制 .skel + 可选 .atlas 直接转换为内存 SkeletonData
pub fn import_spine_json_to_skeleton(
    input_path: &Path,
    atlas_path: Option<&Path>,
) -> Result<(SpineImportReport, Vec<(String, PathBuf, bool)>), String> {
    let raw_bytes = std::fs::read(input_path)
        .map_err(|e| format!("读取 Spine 骨架文件失败: {e}"))?;
    let raw_bytes = raw_bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&raw_bytes);
    let is_json = raw_bytes
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|&b| b == b'{');
    let mut root: Value = if is_json {
        serde_json::from_slice(raw_bytes).map_err(|e| format!("解析 Spine JSON 失败: {e}"))?
    } else {
        decode_skel_to_json(raw_bytes)?
    };
    let json_dir = input_path.parent().unwrap_or_else(|| Path::new("."));

    let spine_version = root
        .get("skeleton")
        .and_then(|s| s.get("spine"))
        .and_then(Value::as_str)
        .unwrap_or("4.1")
        .to_string();
    if spine_version.starts_with("4.3.") { super::schema43::prepare_import(&mut root)?; }
    let is_v4 = spine_version.starts_with("4.");
    let images_hint = root
        .get("skeleton")
        .and_then(|s| s.get("images"))
        .and_then(Value::as_str);

    // 自动探测同目录同名 .atlas 文件（兼容 .skel.bytes 等复合扩展名）
    let resolved_atlas_path = atlas_path.map(Path::to_path_buf).or_else(|| {
        let fname = input_path.file_name()?.to_string_lossy();
        let stem = fname
            .strip_suffix(".skel.bytes")
            .or_else(|| fname.strip_suffix(".skel"))
            .or_else(|| fname.strip_suffix(".json"))
            .unwrap_or(&fname);
        let cand1 = json_dir.join(format!("{stem}.atlas"));
        if cand1.is_file() {
            return Some(cand1);
        }
        let cand2 = json_dir.join(format!("{stem}.atlas.txt"));
        if cand2.is_file() {
            return Some(cand2);
        }
        None
    });

    let atlas = match resolved_atlas_path {
        Some(p) => SpineAtlas::parse_file(&p)?,
        None => SpineAtlas::default(),
    };
    let mut tex_resolver = TextureResolver::new(atlas, json_dir, images_hint);

    // 1. 解析骨骼层级
    let raw_bones = root
        .get("bones")
        .and_then(Value::as_array)
        .ok_or_else(|| "Spine JSON 中缺少 bones 数组".to_string())?;
    let mut bone_map: HashMap<String, usize> = HashMap::with_capacity(raw_bones.len());
    let mut bones: Vec<BoneData> = Vec::with_capacity(raw_bones.len());

    for (idx, b) in raw_bones.iter().enumerate() {
        let name = b
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("bone")
            .to_string();
        bone_map.insert(name.clone(), idx);
        let parent = b.get("parent").and_then(Value::as_str).map(|p|
            bone_map.get(p).copied().ok_or_else(|| format!("骨骼 {name} 的父骨骼 {p} 不存在或位于子骨骼之后"))
        ).transpose()?;
        let inherit_str = b
            .get("inherit")
            .or_else(|| b.get("transform"))
            .and_then(Value::as_str)
            .unwrap_or("normal");
        let inherit = match inherit_str {
            "onlyTranslation" => InheritMode::OnlyTranslation,
            "noRotationOrReflection" => InheritMode::NoRotation,
            "noScale" => InheritMode::NoScale,
            "noScaleOrReflection" => InheritMode::NoScaleOrReflection,
            _ => InheritMode::Normal,
        };
        bones.push(BoneData {
            name,
            parent,
            length: json_f32(b, "length", 0.0),
            inherit,
            setup: BonePose {
                x: json_f32(b, "x", 0.0),
                y: json_f32(b, "y", 0.0),
                rotation: json_f32(b, "rotation", 0.0),
                scale_x: json_f32(b, "scaleX", 1.0),
                scale_y: json_f32(b, "scaleY", 1.0),
                shear_x: json_f32(b, "shearX", 0.0),
                shear_y: json_f32(b, "shearY", 0.0),
            },
            control: None,
        });
    }

    // 预计算初始装配态世界矩阵（用于蒙皮网格反向求初始局部顶点）
    let setup_world = compute_setup_worlds(&bones);

    // 2. 解析插槽列表
    let raw_slots = root.get("slots").and_then(Value::as_array);
    let mut slot_map: HashMap<String, usize> = HashMap::new();
    let mut slot_default_att_names: Vec<Option<String>> = Vec::new();
    let mut slots: Vec<SlotData> = Vec::new();

    if let Some(arr) = raw_slots {
        for (idx, s) in arr.iter().enumerate() {
            let name = s
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("slot")
                .to_string();
            slot_map.insert(name.clone(), idx);
            let bone_index = s
                .get("bone")
                .and_then(Value::as_str)
                .and_then(|bn| bone_map.get(bn).copied())
                .ok_or_else(|| format!("插槽 {name} 的骨骼不存在"))?;
            let color = s
                .get("color")
                .and_then(Value::as_str)
                .map(|h| parse_hex_color(h, Color::WHITE))
                .unwrap_or(Color::WHITE);
            let dark_color = s
                .get("dark")
                .and_then(Value::as_str)
                .map(|h| parse_hex_color(h, Color::new(0.0, 0.0, 0.0, 0.0)))
                .unwrap_or(Color::new(0.0, 0.0, 0.0, 0.0));
            let blend_mode = match s.get("blend").and_then(Value::as_str) {
                Some("additive") => BlendMode::Additive,
                Some("multiply") => BlendMode::Multiply,
                Some("screen") => BlendMode::Screen,
                _ => BlendMode::Normal,
            };
            let def_att = s.get("attachment").and_then(Value::as_str).map(str::to_owned);
            slot_default_att_names.push(def_att.clone());
            slots.push(SlotData {
                name,
                bone_index,
                color,
                dark_color,
                blend_mode,
                visible: def_att.is_some(),
                attachment: None,
                extra_attachments: Vec::new(),
            });
        }
    }

    // 3. 先解析五大约束（含 4.3 Slider），再解析皮肤，便于解析皮肤专属约束索引
    let anim_names: Vec<String> = root
        .get("animations")
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let mut constraints = parse_constraints(&root, &bone_map, &slot_map, &anim_names);
    let constraint_map: HashMap<&str, usize> = constraints
        .iter()
        .enumerate()
        .map(|(i, c)| (c.name(), i))
        .collect();

    // 4. 解析皮肤与附件（两遍遍历：先建所有常规附件与源网格索引，再解析跨插槽/跨皮肤链接网格）
    let mut skins: Vec<Skin> = Vec::new();
    let mut mesh_registry: HashMap<(String, usize, String), (MeshAttachment, Vec<f32>)> = HashMap::new();
    let raw_skin_entries = extract_skin_entries(&root);
    let mut deferred_links: Vec<(Option<usize>, usize, String, &Value)> = Vec::new();

    for (skin_name, slots_obj, skin_bone_names, skin_constraint_names) in &raw_skin_entries {
        let mut entries: Vec<SkinEntry> = Vec::new();
        let target_skin_idx = if *skin_name == "default" {
            None
        } else {
            Some(skins.len())
        };
        for (slot_name, atts_val) in *slots_obj {
            let Some(&slot_index) = slot_map.get(slot_name) else {
                continue;
            };
            let Some(atts_obj) = atts_val.as_object() else {
                continue;
            };
            let bone_index = slots[slot_index].bone_index;
            let preferred_att = slot_default_att_names[slot_index].as_deref();

            let mut built_atts: Vec<(String, Attachment)> = Vec::new();
            for (att_key, att_val) in atts_obj {
                if att_val.get("type").and_then(Value::as_str) == Some("linkedmesh") || att_val.get("source").is_some() {
                    deferred_links.push((target_skin_idx, slot_index, att_key.clone(), att_val));
                    continue;
                }
                if let Some(att) = parse_attachment(
                    att_key,
                    att_val,
                    bone_index,
                    &slot_map,
                    &setup_world,
                    &mut tex_resolver,
                ) {
                    if let Attachment::Mesh(ref m) = att {
                        let raw_uvs = json_f32_vec(att_val, "uvs");
                        mesh_registry.insert(((*skin_name).to_owned(), slot_index, att_key.clone()), (m.clone(), raw_uvs));
                    }
                    built_atts.push((att_key.clone(), att));
                }
            }

            for (att_key, att) in built_atts {
                if *skin_name == "default" {
                    let is_preferred = preferred_att == Some(att_key.as_str());
                    if is_preferred {
                        if let Some(prev) = slots[slot_index].attachment.replace(att) {
                            slots[slot_index].extra_attachments.push(prev);
                        }
                        slots[slot_index].visible = true;
                    } else if slots[slot_index].attachment.is_none() && preferred_att.is_none() {
                        slots[slot_index].extra_attachments.push(att);
                    } else if slots[slot_index].attachment.is_none() {
                        slots[slot_index].attachment = Some(att);
                    } else {
                        slots[slot_index].extra_attachments.push(att);
                    }
                } else {
                    if slots[slot_index].attachment.is_none() && preferred_att == Some(att_key.as_str()) {
                        slots[slot_index].attachment = Some(att.clone());
                        slots[slot_index].visible = true;
                    }
                    entries.push(SkinEntry {
                        slot_index,
                        attachment: att,
                    });
                }
            }
        }
        let skin_bones: Vec<usize> = skin_bone_names
            .iter()
            .filter_map(|bn| bone_map.get(*bn).copied())
            .collect();
        let skin_constraints: Vec<usize> = skin_constraint_names
            .iter()
            .filter_map(|cn| constraint_map.get(*cn).copied())
            .collect();
        if *skin_name != "default" {
            skins.push(Skin {
                name: (*skin_name).to_string(),
                entries,
                bones: skin_bones,
                constraints: skin_constraints,
            });
        }
    }

    // 第二遍解析所有链接网格（跨插槽与跨皮肤均可精确关联源网格）
    for (skin_idx_opt, slot_index, att_key, att_val) in deferred_links {
        let parent_slot = match att_val.get("slot").and_then(Value::as_str) {
            Some(name) => *slot_map.get(name).ok_or_else(|| format!("链接网格「{att_key}」引用了未知插槽「{name}」"))?,
            None => slot_index,
        };
        let att = parse_linked_mesh(&att_key, att_val, parent_slot, &mesh_registry, &mut tex_resolver)
            .ok_or_else(|| format!("链接网格「{att_key}」找不到指定皮肤和插槽中的源网格"))?;
        let preferred_att = slot_default_att_names[slot_index].as_deref();
        match skin_idx_opt {
            None => {
                let is_preferred = preferred_att == Some(att_key.as_str());
                if is_preferred {
                    if let Some(prev) = slots[slot_index].attachment.replace(att) {
                        slots[slot_index].extra_attachments.push(prev);
                    }
                    slots[slot_index].visible = true;
                } else if slots[slot_index].attachment.is_none() && preferred_att.is_none() {
                    slots[slot_index].extra_attachments.push(att);
                } else if slots[slot_index].attachment.is_none() {
                    slots[slot_index].attachment = Some(att);
                } else {
                    slots[slot_index].extra_attachments.push(att);
                }
            }
            Some(si) => {
                if slots[slot_index].attachment.is_none() && preferred_att == Some(att_key.as_str()) {
                    slots[slot_index].attachment = Some(att.clone());
                    slots[slot_index].visible = true;
                }
                if let Some(sk) = skins.get_mut(si) {
                    sk.entries.push(SkinEntry {
                        slot_index,
                        attachment: att,
                    });
                }
            }
        }
    }
    skins.retain(|s| !s.entries.is_empty() || !s.bones.is_empty() || !s.constraints.is_empty());

    // 5. 解析动画与事件
    let event_defaults = parse_event_defaults(&root);
    let animations = parse_spine_animations(
        &root,
        &bone_map,
        &slot_map,
        &slots,
        &skins,
        &constraints,
        &event_defaults,
        is_v4,
    )?;

    if spine_version.starts_with("4.3.") {
        for constraint in &mut constraints {
            if let Constraint::Slider(slider) = constraint && slider.driver_bone.is_none()
                && let Some(anim) = animations.get(slider.animation_index) && anim.duration > 0.0 {
                slider.value /= anim.duration;
            }
        }
    }

    // 6. 汇总贴图资产与源文件拷贝列表
    let mut textures: Vec<TextureAsset> = Vec::new();
    let mut copy_files: Vec<(String, PathBuf, bool)> = Vec::new();

    for page in &tex_resolver.atlas.pages {
        let file_name = Path::new(&page.image_name)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("page_{}.png", page.texture_id));
        let file_name = format!("{}_{}", page.texture_id, file_name);
        textures.push(TextureAsset {
            pick_alpha_edges: None,
            id: page.texture_id,
            name: file_name.clone(),
            path: format!("assets/{file_name}"),
            width: page.width,
            height: page.height,
        });
        if !page.image_path.is_file() {
            return Err(format!("找不到图集页面 {}", page.image_path.display()));
        }
        copy_files.push((file_name, page.image_path.clone(), page.pma));
    }
    for (id, file_name, path, w, h) in &tex_resolver.loose_files {
        textures.push(TextureAsset {
            pick_alpha_edges: None,
            id: *id,
            name: file_name.clone(),
            path: format!("assets/{file_name}"),
            width: *w,
            height: *h,
        });
        copy_files.push((file_name.clone(), path.clone(), false));
    }

    let proj_name = input_path
        .file_name()
        .map(|s| {
            let n = s.to_string_lossy();
            n.strip_suffix(".skel.bytes")
                .or_else(|| n.strip_suffix(".skel"))
                .or_else(|| n.strip_suffix(".json"))
                .unwrap_or(&n)
                .to_string()
        })
        .unwrap_or_else(|| "spine_import".to_string());

    let mut skeleton = SkeletonData {
        name: proj_name,
        bones,
        slots,
        animations,
        skins,
        constraints,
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

    let report = SpineImportReport {
        bone_count: skeleton.bones.len(),
        slot_count: skeleton.slots.len(),
        skin_count: skeleton.skins.len(),
        constraint_count: skeleton.constraints.len(),
        anim_count: skeleton.animations.len(),
        texture_count: skeleton.textures.len(),
        spine_version,
        skeleton,
    };
    Ok((report, copy_files))
}

// 将 Spine JSON + .atlas 转换为完整丝线便携工程包（.sericproj）并预编译 .srb
pub fn import_spine_to_package(
    json_path: &Path,
    atlas_path: Option<&Path>,
    out_pkg_dir: &Path,
    display_title: Option<&str>,
) -> Result<SpineImportReport, String> {
    let (mut report, copy_files) = import_spine_json_to_skeleton(json_path, atlas_path)?;
    if let Some(title) = display_title {
        report.skeleton.name = title.to_string();
    }

    crate::project_package::publish(out_pkg_dir, |dir| {
        let assets = dir.join("assets");
        std::fs::create_dir(&assets).map_err(|e| format!("创建贴图目录失败：{e}"))?;
        for (name, source, pma) in &copy_files {
            copy_spine_texture_straight_alpha(source, &assets.join(name), *pma)?;
        }
        crate::project_package::write_import(dir, &report.skeleton, &format!("Spine {}", report.spine_version))
    })?;

    Ok(report)
}

fn extract_skin_entries(
    root: &Value,
) -> Vec<(&str, &serde_json::Map<String, Value>, Vec<&str>, Vec<&str>)> {
    static EMPTY_MAP: std::sync::OnceLock<serde_json::Map<String, Value>> = std::sync::OnceLock::new();
    let empty = EMPTY_MAP.get_or_init(serde_json::Map::new);
    let mut list = Vec::new();
    let Some(skins_val) = root.get("skins") else {
        return list;
    };
    if let Some(arr) = skins_val.as_array() {
        for skin in arr {
            let name = skin.get("name").and_then(Value::as_str).unwrap_or("default");
            let atts = skin
                .get("attachments")
                .and_then(Value::as_object)
                .unwrap_or(empty);
            let sb: Vec<&str> = skin
                .get("bones")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let mut sc: Vec<&str> = Vec::new();
            for key in ["ik", "transform", "path", "physics", "slider"] {
                if let Some(a) = skin.get(key).and_then(Value::as_array) {
                    sc.extend(a.iter().filter_map(Value::as_str));
                }
            }
            list.push((name, atts, sb, sc));
        }
    } else if let Some(map) = skins_val.as_object() {
        for (name, val) in map {
            if let Some(atts) = val.as_object() {
                list.push((name.as_str(), atts, Vec::new(), Vec::new()));
            }
        }
    }
    list
}

fn parse_attachment(
    att_key: &str,
    v: &Value,
    bone_index: usize,
    slot_map: &HashMap<String, usize>,
    setup_world: &[Affine2D],
    tex_resolver: &mut TextureResolver,
) -> Option<Attachment> {
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("region");
    let color = v
        .get("color")
        .and_then(Value::as_str)
        .map(|h| parse_hex_color(h, Color::WHITE))
        .unwrap_or(Color::WHITE);

    match kind {
        "region" => {
            let lookup = v
                .get("path")
                .or_else(|| v.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(att_key);
            let x = json_f32(v, "x", 0.0);
            let y = json_f32(v, "y", 0.0);
            let rotation = json_f32(v, "rotation", 0.0);
            let sx = json_f32(v, "scaleX", 1.0);
            let sy = json_f32(v, "scaleY", 1.0);

            if let Some(reg) = tex_resolver.atlas.find_region(lookup).cloned() {
                let page = &tex_resolver.atlas.pages[reg.page_index];
                let pw = page.width as f32;
                let ph = page.height as f32;
                let width = json_f32(v, "width", reg.orig_width) * sx;
                let height = json_f32(v, "height", reg.orig_height) * sy;

                // 若图集子图进行了旋转或裁白边打包，转为精确 4 顶点网格保留裁切尺寸偏移与旋转 UV
                if reg.rotate_deg.rem_euclid(360) != 0 || reg.is_trimmed() {
                    let mat = Affine2D::from_trs(x, y, rotation, 1.0, 1.0);
                    let ow = reg.orig_width.max(reg.width).max(1.0);
                    let oh = reg.orig_height.max(reg.height).max(1.0);
                    let x0 = -width * 0.5 + (reg.offset_x / ow) * width;
                    let x1 = x0 + (reg.width / ow) * width;
                    let y0 = -height * 0.5 + (reg.offset_y / oh) * height;
                    let y1 = y0 + (reg.height / oh) * height;
                    let local_corners = [
                        (Vec2::new(x0, y0), 0.0_f32, 1.0_f32),
                        (Vec2::new(x1, y0), 1.0, 1.0),
                        (Vec2::new(x1, y1), 1.0, 0.0),
                        (Vec2::new(x0, y1), 0.0, 0.0),
                    ];
                    let vertices = local_corners.iter().map(|(p, _, _)| mat.transform_point(*p)).collect();
                    let uvs = local_corners
                        .iter()
                        .map(|(_, lu, lv)| {
                            let uv = reg.map_uv(*lu, *lv, pw, ph);
                            Vec2::new(uv[0], uv[1])
                        })
                        .collect();
                    return Some(Attachment::Mesh(MeshAttachment {
                        name: att_key.to_string(),
                        vertices,
                        uvs,
                        indices: vec![0, 1, 2, 0, 2, 3],
                        weights: Vec::new(),
                        color,
                        texture_id: reg.texture_id,
                        parent_mesh: None,
                    }));
                }

                return Some(Attachment::Region(RegionAttachment {
                    name: att_key.to_string(),
                    x,
                    y,
                    rotation,
                    width,
                    height,
                    color,
                    texture_id: reg.texture_id,
                    uv: reg.rect_uv(pw, ph),
                    sequence: None,
                }));
            }

            let (texture_id, lw, lh) = tex_resolver
                .resolve_loose_png(lookup)
                .unwrap_or((0, 64, 64));
            let width = json_f32(v, "width", lw as f32) * sx;
            let height = json_f32(v, "height", lh as f32) * sy;
            Some(Attachment::Region(RegionAttachment {
                name: att_key.to_string(),
                x,
                y,
                rotation,
                width,
                height,
                color,
                texture_id,
                uv: [0.0, 0.0, 1.0, 1.0],
                sequence: None,
            }))
        }
        "mesh" => {
            let lookup = v
                .get("path")
                .or_else(|| v.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(att_key);
            let raw_uvs = json_f32_vec(v, "uvs");
            let raw_verts = json_f32_vec(v, "vertices");
            let indices: Vec<u32> = v
                .get("triangles")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect())
                .unwrap_or_default();
            let vert_count = raw_uvs.len() / 2;
            if vert_count < 3 || indices.len() < 3 {
                return None;
            }

            let (texture_id, uvs) = if let Some(reg) = tex_resolver.atlas.find_region(lookup).cloned() {
                let page = &tex_resolver.atlas.pages[reg.page_index];
                let pw = page.width as f32;
                let ph = page.height as f32;
                let mapped = raw_uvs
                    .chunks_exact(2)
                    .map(|c| {
                        let uv = reg.map_uv_trimmed(c[0], c[1], pw, ph);
                        Vec2::new(uv[0], uv[1])
                    })
                    .collect();
                (reg.texture_id, mapped)
            } else {
                let tex_id = tex_resolver.resolve_loose_png(lookup).map(|t| t.0).unwrap_or(0);
                let mapped = raw_uvs.chunks_exact(2).map(|c| Vec2::new(c[0], c[1])).collect();
                (tex_id, mapped)
            };

            let (vertices, weights) = decode_spine_mesh_vertices(
                &raw_verts,
                vert_count,
                bone_index,
                setup_world,
            );

            Some(Attachment::Mesh(MeshAttachment {
                name: att_key.to_string(),
                vertices,
                uvs,
                indices,
                weights,
                color,
                texture_id,
                parent_mesh: None,
            }))
        }
        "boundingbox" => {
            let raw_verts = json_f32_vec(v, "vertices");
            let vert_count = v.get("vertexCount").and_then(Value::as_u64).unwrap_or(0) as usize;
            let (polygon, weights) = decode_spine_mesh_vertices(
                &raw_verts,
                if vert_count > 0 { vert_count } else { raw_verts.len() / 2 },
                bone_index,
                setup_world,
            );
            Some(Attachment::BoundingBox(BoundingBoxAttachment {
                name: att_key.to_string(),
                polygon,
                weights,
                color,
            }))
        }
        "point" => Some(Attachment::Point(PointAttachment {
            name: att_key.to_string(),
            x: json_f32(v, "x", 0.0),
            y: json_f32(v, "y", 0.0),
            rotation: json_f32(v, "rotation", 0.0),
            color,
        })),
        "clipping" => {
            let raw_verts = json_f32_vec(v, "vertices");
            let vert_count = v.get("vertexCount").and_then(Value::as_u64).unwrap_or(0) as usize;
            let (polygon, weights) = decode_spine_mesh_vertices(
                &raw_verts,
                if vert_count > 0 { vert_count } else { raw_verts.len() / 2 },
                bone_index,
                setup_world,
            );
            let end_slot = v
                .get("end")
                .and_then(Value::as_str)
                .and_then(|s| slot_map.get(s).copied());
            let inverted = v.get("inverse").or_else(|| v.get("inverted")).and_then(Value::as_bool).unwrap_or(false);
            Some(Attachment::Clipping(ClippingAttachment {
                name: att_key.to_string(),
                polygon,
                end_slot,
                weights,
                inverted,
            }))
        }
        "path" => {
            let raw_verts = json_f32_vec(v, "vertices");
            let vert_count = v.get("vertexCount").and_then(Value::as_u64).unwrap_or(0) as usize;
            let (all_pts, all_weights) = decode_spine_mesh_vertices(
                &raw_verts,
                if vert_count > 0 { vert_count } else { raw_verts.len() / 2 },
                bone_index,
                setup_world,
            );
            // 保留完整三次贝塞尔控制点与蒙皮权重，供路径约束动态跟随骨骼并平滑采样
            let is_bezier = all_pts.len() >= 6 && all_pts.len() % 3 == 0;
            Some(Attachment::Path(PathAttachment {
                name: att_key.to_string(),
                points: all_pts,
                closed: v.get("closed").and_then(Value::as_bool).unwrap_or(false),
                weights: all_weights,
                is_bezier,
            }))
        }
        _ => None,
    }
}

fn parse_linked_mesh(
    att_key: &str,
    v: &Value,
    slot_index: usize,
    mesh_registry: &HashMap<(String, usize, String), (MeshAttachment, Vec<f32>)>,
    tex_resolver: &mut TextureResolver,
) -> Option<Attachment> {
    let parent_name = v.get("source").or_else(|| v.get("parent")).and_then(Value::as_str)?;
    let skin = v.get("skin").and_then(Value::as_str).unwrap_or("default");
    let (parent_mesh, parent_raw_uvs) = mesh_registry.get(&(skin.to_owned(), slot_index, parent_name.to_owned()))?;
    let mut cloned = parent_mesh.clone();
    cloned.name = att_key.to_string();
    let inherit_deform = v
        .get("timelines")
        .or_else(|| v.get("deform"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    cloned.parent_mesh = Some(LinkedMeshRef {
        slot_index,
        skin: (skin != "default").then(|| skin.to_owned()),
        attachment_name: parent_name.to_string(),
        inherit_deform,
    });
    let lookup = v
        .get("path")
        .or_else(|| v.get("name"))
        .and_then(Value::as_str)
        .unwrap_or(att_key);
    if let Some(reg) = tex_resolver.atlas.find_region(lookup).cloned() {
        let page = &tex_resolver.atlas.pages[reg.page_index];
        let pw = page.width as f32;
        let ph = page.height as f32;
        cloned.texture_id = reg.texture_id;
        if parent_raw_uvs.len() == cloned.vertices.len() * 2 {
            cloned.uvs = parent_raw_uvs
                .chunks_exact(2)
                .map(|c| {
                    let uv = reg.map_uv_trimmed(c[0], c[1], pw, ph);
                    Vec2::new(uv[0], uv[1])
                })
                .collect();
        }
    } else if let Some((id, _, _)) = tex_resolver.resolve_loose_png(lookup) {
        cloned.texture_id = id;
    }
    Some(Attachment::Mesh(cloned))
}

// 解析刚性网格顶点或 Spine 交错权重顶点 [count, bone_idx, x, y, weight, ...]
fn decode_spine_mesh_vertices(
    raw: &[f32],
    vert_count: usize,
    slot_bone: usize,
    setup_world: &[Affine2D],
) -> (Vec<Vec2>, Vec<Vec<BoneWeight>>) {
    if raw.len() == vert_count * 2 {
        let verts = raw.chunks_exact(2).map(|c| Vec2::new(c[0], c[1])).collect();
        return (verts, Vec::new());
    }

    let slot_inv = setup_world
        .get(slot_bone)
        .and_then(|m| m.inverse())
        .unwrap_or(Affine2D::IDENTITY);
    let mut vertices = Vec::with_capacity(vert_count);
    let mut weights = Vec::with_capacity(vert_count);
    let mut cursor = 0usize;

    for _ in 0..vert_count {
        if cursor >= raw.len() {
            vertices.push(Vec2::ZERO);
            weights.push(Vec::new());
            continue;
        }
        let bone_cnt = raw[cursor].round().max(0.0) as usize;
        cursor += 1;
        let mut bw_list = Vec::with_capacity(bone_cnt);
        let mut world_acc = Vec2::ZERO;
        for _ in 0..bone_cnt {
            if cursor + 3 >= raw.len() {
                break;
            }
            let bone_index = raw[cursor].round().max(0.0) as usize;
            let lx = raw[cursor + 1];
            let ly = raw[cursor + 2];
            let weight = raw[cursor + 3];
            cursor += 4;
            if bone_index < setup_world.len() {
                let wp = setup_world[bone_index].transform_point(Vec2::new(lx, ly));
                world_acc.x += wp.x * weight;
                world_acc.y += wp.y * weight;
                bw_list.push(BoneWeight {
                    bone_index,
                    weight,
                    local_pos: Vec2::new(lx, ly),
                });
            }
        }
        vertices.push(slot_inv.transform_point(world_acc));
        weights.push(bw_list);
    }

    (vertices, weights)
}

fn parse_constraints(
    root: &Value,
    bone_map: &HashMap<String, usize>,
    slot_map: &HashMap<String, usize>,
    anim_names: &[String],
) -> Vec<Constraint> {
    let mut ordered: Vec<(i64, Constraint)> = Vec::new();

    if let Some(arr) = root.get("ik").and_then(Value::as_array) {
        for c in arr {
            let name = c.get("name").and_then(Value::as_str).unwrap_or("ik").to_string();
            let order = c.get("order").and_then(Value::as_i64).unwrap_or(0);
            let bones: Vec<usize> = c
                .get("bones")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str().and_then(|n| bone_map.get(n).copied())).collect())
                .unwrap_or_default();
            let Some(target_bone) = c
                .get("target")
                .and_then(Value::as_str)
                .and_then(|n| bone_map.get(n).copied())
            else {
                continue;
            };
            if !bones.is_empty() {
                ordered.push((
                    order,
                    Constraint::Ik(IkConstraint {
                        name,
                        bones,
                        target_bone,
                        mix: json_f32(c, "mix", 1.0),
                        bend_positive: c.get("bendPositive").and_then(Value::as_bool).unwrap_or(true),
                        softness: json_f32(c, "softness", 0.0),
                        compress: c.get("compress").and_then(Value::as_bool).unwrap_or(false),
                        stretch: c.get("stretch").and_then(Value::as_bool).unwrap_or(false),
                        uniform: c.get("uniform").and_then(Value::as_bool).unwrap_or(false),
                        enabled: true,
                    }),
                ));
            }
        }
    }

    if let Some(arr) = root.get("transform").and_then(Value::as_array) {
        for c in arr {
            let name = c.get("name").and_then(Value::as_str).unwrap_or("transform").to_string();
            let order = c.get("order").and_then(Value::as_i64).unwrap_or(0);
            let target_bones: Vec<usize> = c
                .get("bones")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str().and_then(|n| bone_map.get(n).copied())).collect())
                .unwrap_or_default();
            let Some(source_bone) = c
                .get("target")
                .and_then(Value::as_str)
                .and_then(|n| bone_map.get(n).copied())
            else {
                continue;
            };
            if !target_bones.is_empty() {
                let local = c.get("local").and_then(Value::as_bool).unwrap_or(false);
                let relative = c.get("relative").and_then(Value::as_bool).unwrap_or(false);
                ordered.push((
                    order,
                    Constraint::Transform(TransformConstraint {
                        name,
                        source_bone,
                        target_bones,
                        translate_mix: json_f32_or(c, "mixX", "translateMix", 1.0),
                        rotate_mix: json_f32_or(c, "mixRotate", "rotateMix", 1.0),
                        scale_mix: json_f32_or(c, "mixScaleX", "scaleMix", 0.0),
                        shear_mix: json_f32_or(c, "mixShearY", "shearMix", 0.0),
                        translate_x_to_rotate: 0.0,
                        offset_rotation: json_f32(c, "rotation", 0.0),
                        offset_x: json_f32(c, "x", 0.0),
                        offset_y: json_f32(c, "y", 0.0),
                        offset_scale_x: json_f32(c, "scaleX", 0.0),
                        offset_scale_y: json_f32(c, "scaleY", 0.0),
                        offset_shear_y: json_f32(c, "shearY", 0.0),
                        local,
                        relative,
                    }),
                ));
            }
        }
    }

    if let Some(arr) = root.get("path").and_then(Value::as_array) {
        for c in arr {
            let name = c.get("name").and_then(Value::as_str).unwrap_or("path").to_string();
            let order = c.get("order").and_then(Value::as_i64).unwrap_or(0);
            let bones: Vec<usize> = c
                .get("bones")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str().and_then(|n| bone_map.get(n).copied())).collect())
                .unwrap_or_default();
            let Some(path_slot) = c
                .get("target")
                .and_then(Value::as_str)
                .and_then(|n| slot_map.get(n).copied())
            else {
                continue;
            };
            if !bones.is_empty() {
                let pos_mode = c.get("positionMode").and_then(Value::as_str).unwrap_or("percent");
                let spc_mode = c.get("spacingMode").and_then(Value::as_str).unwrap_or("length");
                let spacing_mode = match spc_mode {
                    "fixed" => PathSpacingMode::Fixed,
                    "percent" => PathSpacingMode::Percent,
                    "proportional" => PathSpacingMode::Proportional,
                    _ => PathSpacingMode::Length,
                };
                let rot_mode = c.get("rotateMode").and_then(Value::as_str).unwrap_or("tangent");
                let rotate_mode = match rot_mode {
                    "chain" => seric_core::PathRotateMode::Chain,
                    "chainScale" => seric_core::PathRotateMode::ChainScale,
                    _ => seric_core::PathRotateMode::Tangent,
                };
                ordered.push((
                    order,
                    Constraint::Path(seric_core::PathConstraint {
                        name,
                        path_slot,
                        bones,
                        position: json_f32(c, "position", 0.0),
                        spacing: json_f32(c, "spacing", 0.0),
                        mix_position: json_f32_or(c, "mixX", "translateMix", 1.0),
                        mix_rotate: json_f32_or(c, "mixRotate", "rotateMix", 1.0),
                        position_percent: pos_mode != "fixed",
                        spacing_mode,
                        rotate_mode,
                        offset_rotation: json_f32(c, "rotation", 0.0),
                    }),
                ));
            }
        }
    }

    if let Some(arr) = root.get("physics").and_then(Value::as_array) {
        for c in arr {
            let name = c.get("name").and_then(Value::as_str).unwrap_or("physics").to_string();
            let order = c.get("order").and_then(Value::as_i64).unwrap_or(0);
            let Some(bone_index) = c
                .get("bone")
                .and_then(Value::as_str)
                .and_then(|n| bone_map.get(n).copied())
            else {
                continue;
            };
            let x_mix = json_f32(c, "x", 0.0);
            let y_val = c.get("y").and_then(Value::as_f64).map(|v| v as f32);
            let mut phy = PhysicsConstraint::new_default(name, bone_index);
            phy.inertia = json_f32(c, "inertia", 1.0);
            phy.strength = json_f32(c, "strength", 100.0);
            phy.damping = json_f32(c, "damping", 0.85);
            phy.mass = json_f32(c, "mass", 1.0).max(0.05);
            phy.gravity = json_f32(c, "gravity", 1.0);
            phy.wind = json_f32(c, "wind", 0.0);
            phy.wind_angle = json_f32(c, "windAngle", 0.0);
            phy.wind_turbulence = json_f32(c, "windTurbulence", 0.35);
            phy.gravity_angle = json_f32(c, "gravityAngle", -90.0);
            phy.rotate_mix = json_f32(c, "rotate", 1.0);
            phy.translate_mix = x_mix;
            phy.translate_y_mix = y_val;
            phy.scale_x_mix = json_f32(c, "scaleX", 0.0);
            phy.shear_x_mix = json_f32(c, "shearX", 0.0);
            phy.mix = json_f32(c, "mix", 1.0);
            phy.limit = json_f32(c, "limit", 500.0).max(20.0);
            let fps_step = json_f32(c, "fps", 60.0).clamp(20.0, 240.0);
            phy.step = c
                .get("step")
                .and_then(Value::as_f64)
                .map(|v| (v as f32).clamp(1.0 / 240.0, 1.0 / 20.0))
                .unwrap_or(1.0 / fps_step);
            ordered.push((order, Constraint::Physics(phy)));
        }
    }

    if let Some(arr) = root.get("slider").and_then(Value::as_array) {
        for c in arr {
            let name = c.get("name").and_then(Value::as_str).unwrap_or("slider").to_string();
            let order = c.get("order").and_then(Value::as_i64).unwrap_or(0);
            let anim_index = c
                .get("animation")
                .and_then(Value::as_str)
                .and_then(|an| anim_names.iter().position(|n| n == an))
                .unwrap_or(0);
            let driver_bone = c
                .get("bone")
                .and_then(Value::as_str)
                .and_then(|bn| bone_map.get(bn).copied());
            let driver_source = if driver_bone.is_none() { DriverSource::Manual } else { match c.get("property").and_then(Value::as_str) {
                Some("y") => DriverSource::BoneY, Some("rotate") => DriverSource::BoneRotation,
                Some("scaleX") => DriverSource::BoneScaleX, Some("scaleY") => DriverSource::BoneScaleY, _ => DriverSource::BoneX,
            } };
            ordered.push((
                order,
                Constraint::Slider(SliderConstraint {
                    name,
                    animation_index: anim_index,
                    value: json_f32(c, "value", json_f32(c, "time", 0.0)),
                    mix: json_f32(c, "mix", 1.0),
                    driver_bone,
                    driver_min_x: json_f32(c, "min", 0.0),
                    driver_max_x: json_f32(c, "max", 100.0),
                    driver_source,
                    drive_properties_only: anim_names.is_empty(),
                    targets: Vec::new(),
                }),
            ));
        }
    }

    // 严格按 Spine order 字段排序，保证父链约束先于子链约束求解（如大腿 IK 先于脚部 IK）
    ordered.sort_by_key(|(ord, _)| *ord);
    ordered.into_iter().map(|(_, c)| c).collect()
}

fn json_f32_vec(v: &Value, key: &str) -> Vec<f32> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect())
        .unwrap_or_default()
}

//按图集页面声明转换预乘颜色，保留直通透明贴图的原始颜色。
fn copy_spine_texture_straight_alpha(src_path: &Path, dst_path: &Path, pma: bool) -> Result<(), String> {
    let img = image::open(src_path).map_err(|e| format!("读取贴图 {} 失败：{e}", src_path.display()))?;
    if !pma {
        return crate::assets::copy_distinct(src_path, dst_path);
    }
    let mut rgba = img.to_rgba8();
    for p in rgba.pixels_mut() {
        *p = image::Rgba(crate::img_util::unpremultiply_rgba(p[0], p[1], p[2], p[3]));
    }
    rgba.save(dst_path)
        .map_err(|e| format!("写入解预乘贴图 '{}' 失败: {e}", dst_path.display()))?;
    Ok(())
}
