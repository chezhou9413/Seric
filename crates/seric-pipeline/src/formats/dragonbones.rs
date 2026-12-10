// DragonBones 5.x JSON + 图集转换器（自动翻转 Y 轴与旋转方向，支持矩形/网格/颜色/显隐/事件轨道）

use serde::Deserialize;
use seric_core::{
    Animation, Attachment, BlendMode, BoneData, BonePose, BoneTrack, Color, Curve, EventKeyframe,
    InheritMode, KeyframeBool, KeyframeColor, KeyframeF32, KeyframeVec2, MeshAttachment,
    RegionAttachment, SkeletonData, SlotData, SlotTrack, TextureAsset, Vec2, compile_skeleton,
};
use std::collections::HashMap;
use std::path::Path;

pub struct DragonBonesReport {
    pub skeleton: SkeletonData,
    pub armature_name: String,
    pub bone_count: usize,
    pub slot_count: usize,
    pub anim_count: usize,
}

#[derive(Deserialize)]
struct DbRoot {
    #[serde(rename = "frameRate", default = "default_fps")]
    frame_rate: f32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    armature: Vec<DbArmature>,
}

#[derive(Deserialize)]
struct DbArmature {
    name: String,
    #[serde(rename = "frameRate")]
    frame_rate: Option<f32>,
    #[serde(default)]
    bone: Vec<DbBone>,
    #[serde(default)]
    slot: Vec<DbSlot>,
    #[serde(default)]
    skin: Vec<DbSkin>,
    #[serde(default)]
    animation: Vec<DbAnimation>,
}

#[derive(Deserialize)]
struct DbBone {
    name: String,
    parent: Option<String>,
    #[serde(default = "default_len")]
    length: f32,
    #[serde(rename = "inheritRotation", default = "default_true")]
    inherit_rotation: bool,
    #[serde(rename = "inheritScale", default = "default_true")]
    inherit_scale: bool,
    #[serde(default)]
    transform: DbTransform,
}

#[derive(Deserialize)]
struct DbTransform {
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
    #[serde(rename = "skX", default)]
    sk_x: f32,
    #[serde(rename = "skY", default)]
    sk_y: f32,
    #[serde(rename = "scX", default = "default_one")]
    sc_x: f32,
    #[serde(rename = "scY", default = "default_one")]
    sc_y: f32,
}

impl Default for DbTransform {
    //省略变换的骨骼和图像使用单位缩放。
    fn default() -> Self { Self { x: 0.0, y: 0.0, sk_x: 0.0, sk_y: 0.0, sc_x: 1.0, sc_y: 1.0 } }
}

#[derive(Deserialize)]
struct DbSlot {
    name: String,
    parent: String,
    #[serde(rename = "blendMode", default)]
    blend_mode: Option<String>,
    #[serde(rename = "displayIndex", default)]
    display_index: i32,
    #[serde(default)]
    color: Option<DbColor>,
}

#[derive(Deserialize)]
struct DbColor {
    #[serde(rename = "aM", default = "default_100")]
    a_m: f32,
    #[serde(rename = "rM", default = "default_100")]
    r_m: f32,
    #[serde(rename = "gM", default = "default_100")]
    g_m: f32,
    #[serde(rename = "bM", default = "default_100")]
    b_m: f32,
}

impl Default for DbColor {
    fn default() -> Self { Self { a_m: 100.0, r_m: 100.0, g_m: 100.0, b_m: 100.0 } }
}

impl DbColor {
    fn to_seric(&self) -> Color {
        Color::new(
            (self.r_m / 100.0).clamp(0.0, 1.0),
            (self.g_m / 100.0).clamp(0.0, 1.0),
            (self.b_m / 100.0).clamp(0.0, 1.0),
            (self.a_m / 100.0).clamp(0.0, 1.0),
        )
    }
}

#[derive(Deserialize)]
struct DbSkin {
    #[serde(default)]
    name: String,
    #[serde(default)]
    slot: Vec<DbSkinSlot>,
}

#[derive(Deserialize)]
struct DbSkinSlot {
    name: String,
    #[serde(default)]
    display: Vec<DbDisplay>,
}

#[derive(Deserialize)]
struct DbDisplay {
    name: String,
    path: Option<String>,
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    transform: DbTransform,
    #[serde(default)]
    vertices: Vec<f32>,
    #[serde(default)]
    uvs: Vec<f32>,
    #[serde(default)]
    triangles: Vec<u32>,
    #[serde(default)]
    weights: Vec<f32>,
    #[serde(default, rename = "bonePose")]
    bone_pose: Vec<f32>,
    #[serde(default, rename = "slotPose")]
    slot_pose: Vec<f32>,
}

#[derive(Deserialize)]
struct DbAnimation {
    name: String,
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    bone: Vec<DbBoneAnim>,
    #[serde(default)]
    slot: Vec<DbSlotAnim>,
    #[serde(default)]
    frame: Vec<DbActionFrame>,
}

#[derive(Deserialize)]
struct DbBoneAnim {
    name: String,
    #[serde(rename = "translateFrame", default)]
    translate_frame: Vec<DbTranslateFrame>,
    #[serde(rename = "rotateFrame", default)]
    rotate_frame: Vec<DbRotateFrame>,
    #[serde(rename = "scaleFrame", default)]
    scale_frame: Vec<DbScaleFrame>,
}

#[derive(Deserialize)]
struct DbTranslateFrame {
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
    #[serde(rename = "tweenEasing")]
    tween_easing: Option<f32>,
    #[serde(default)]
    curve: Option<Vec<f32>>,
}

#[derive(Deserialize)]
struct DbRotateFrame {
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    rotate: f32,
    #[serde(rename = "tweenEasing")]
    tween_easing: Option<f32>,
    #[serde(default)]
    curve: Option<Vec<f32>>,
}

#[derive(Deserialize)]
struct DbScaleFrame {
    #[serde(default)]
    duration: f32,
    #[serde(default = "default_one")]
    x: f32,
    #[serde(default = "default_one")]
    y: f32,
    #[serde(rename = "tweenEasing")]
    tween_easing: Option<f32>,
    #[serde(default)]
    curve: Option<Vec<f32>>,
}

#[derive(Deserialize)]
struct DbSlotAnim {
    name: String,
    #[serde(rename = "colorFrame", default)]
    color_frame: Vec<DbColorFrame>,
    #[serde(rename = "displayFrame", default)]
    display_frame: Vec<DbDisplayFrame>,
}

#[derive(Deserialize)]
struct DbColorFrame {
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    value: DbColor,
    #[serde(rename = "tweenEasing")]
    tween_easing: Option<f32>,
    #[serde(default)]
    curve: Option<Vec<f32>>,
}

#[derive(Deserialize)]
struct DbDisplayFrame {
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    value: i32,
}

#[derive(Deserialize)]
struct DbActionFrame {
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    events: Vec<DbEvent>,
}

#[derive(Deserialize)]
struct DbEvent {
    name: String,
}

#[derive(Deserialize)]
struct DbTexAtlas {
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(rename = "SubTexture", default)]
    sub_textures: Vec<DbSubTexture>,
}

#[derive(Deserialize)]
struct DbSubTexture {
    name: String,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

// 将 DragonBones 5.x 骨架与图集转换为可迁移的 Seric 工程包目录（.sericproj）
pub fn import_dragonbones_to_package(
    ske_json_path: &Path,
    tex_json_path: &Path,
    tex_png_path: &Path,
    out_pkg_dir: &Path,
    display_title: Option<&str>,
    source_note: Option<&str>,
) -> Result<DragonBonesReport, String> {
    let ske_text = std::fs::read_to_string(ske_json_path)
        .map_err(|e| format!("读取 DragonBones 骨架 JSON 失败: {e}"))?;
    let tex_text = std::fs::read_to_string(tex_json_path)
        .map_err(|e| format!("读取 DragonBones 图集 JSON 失败: {e}"))?;
    let root: DbRoot =
        serde_json::from_str(&ske_text).map_err(|e| format!("解析骨架 JSON 失败: {e}"))?;
    let atlas: DbTexAtlas =
        serde_json::from_str(&tex_text).map_err(|e| format!("解析图集 JSON 失败: {e}"))?;

    // 自动选择骨骼和动画数量最丰富的主骨架（过滤掉子弹/附属子骨架）
    let arm = root
        .armature
        .iter()
        .max_by_key(|a| a.bone.len() * 10 + a.animation.len() * 5 + a.slot.len())
        .ok_or_else(|| "DragonBones 文件中不含任何骨架 (armature)".to_string())?;

    let fps = arm.frame_rate.unwrap_or(root.frame_rate).max(1.0);
    let img = image::open(tex_png_path)
        .map_err(|e| format!("读取图集 PNG 失败: {e}"))?;
    let tex_w = if atlas.width > 0 { atlas.width } else { img.width() };
    let tex_h = if atlas.height > 0 { atlas.height } else { img.height() };

    let sub_map: HashMap<&str, &DbSubTexture> = atlas
        .sub_textures
        .iter()
        .map(|s| (s.name.as_str(), s))
        .collect();

    // 建立骨骼表与名称到索引的映射
    let bone_index_map: HashMap<&str, usize> = arm
        .bone
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.as_str(), i))
        .collect();

    let mut bones = Vec::with_capacity(arm.bone.len());
    for b in &arm.bone {
        let parent = b.parent.as_deref().and_then(|p| bone_index_map.get(p).copied());
        let inherit = match (b.inherit_rotation, b.inherit_scale) {
            (true, true) => InheritMode::Normal,
            (false, false) => InheritMode::OnlyTranslation,
            (false, true) => InheritMode::NoRotation,
            (true, false) => InheritMode::NoScale,
        };
        let rot = -b.transform.sk_y;
        let shear_x = -(b.transform.sk_x - b.transform.sk_y);
        bones.push(BoneData {
            name: b.name.clone(),
            parent,
            length: b.length.max(14.0),
            inherit,
            setup: BonePose {
                x: b.transform.x,
                y: -b.transform.y,
                rotation: rot,
                scale_x: b.transform.sc_x,
                scale_y: b.transform.sc_y,
                shear_x,
                shear_y: 0.0,
            },
            control: None,
        });
    }

    // 解析默认皮肤中每个插槽的附件列表
    let main_skin = arm.skin.iter().position(|skin| skin.name == "default").unwrap_or(0);
    let display_map: HashMap<_, _> = arm.skin.get(main_skin).into_iter().flat_map(|skin| &skin.slot)
        .map(|s| (s.name.as_str(), s.display.as_slice())).collect();
    let slot_index_map: HashMap<&str, usize> = arm
        .slot
        .iter()
        .enumerate()
        .map(|(i, s)| (s.name.as_str(), i))
        .collect();

    let mut slots = Vec::with_capacity(arm.slot.len());
    for s in &arm.slot {
        let bone_index = *bone_index_map.get(s.parent.as_str()).ok_or_else(|| format!("插槽 {} 缺少父骨骼 {}", s.name, s.parent))?;
        let blend_mode = match s.blend_mode.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("add") | Some("additive") => BlendMode::Additive,
            Some("multiply") => BlendMode::Multiply,
            Some("screen") => BlendMode::Screen,
            _ => BlendMode::Normal,
        };
        let color = s.color.as_ref().map(DbColor::to_seric).unwrap_or(Color::WHITE);
        let visible = s.display_index >= 0;

        let mut attachment = None;
        let mut extra_attachments = Vec::new();
        for (i, display) in display_map.get(s.name.as_str()).into_iter().flat_map(|list| list.iter()).enumerate() {
            if let Some(item) = convert_display(display, &sub_map, tex_w as f32, tex_h as f32)? {
                if i == s.display_index.max(0) as usize { attachment = Some(item); } else { extra_attachments.push(item); }
            }
        }

        slots.push(SlotData {
            name: s.name.clone(),
            bone_index,
            color,
            dark_color: Color::BLACK_ZERO,
            blend_mode,
            visible,
            attachment,
            extra_attachments,
        });
    }

    let mut skins = Vec::new();
    for (i, skin) in arm.skin.iter().enumerate() {
        if i == main_skin { continue; }
        let mut entries = Vec::new();
        for s in &skin.slot {
            let slot_index = *slot_index_map.get(s.name.as_str()).ok_or_else(|| format!("皮肤引用未知插槽 {}", s.name))?;
            let default = arm.slot[slot_index].display_index.max(0) as usize;
            for display in s.display.get(default).into_iter().chain(s.display.iter().enumerate().filter(|(j, _)| *j != default).map(|(_, d)| d)) {
                if let Some(attachment) = convert_display(display, &sub_map, tex_w as f32, tex_h as f32)? {
                    entries.push(seric_core::SkinEntry { slot_index, attachment });
                }
            }
        }
        skins.push(seric_core::Skin {
            name: skin.name.clone(),
            entries,
            bones: Vec::new(),
            constraints: Vec::new(),
        });
    }

    // 转换全部动画轨道（骨骼 TRS、插槽颜色/显隐、事件帧）
    let mut animations = Vec::with_capacity(arm.animation.len());
    for a in &arm.animation {
        let duration = (a.duration / fps).max(0.1);
        let mut bone_tracks = Vec::new();
        for ba in &a.bone {
            let Some(&bi) = bone_index_map.get(ba.name.as_str()) else {
                continue;
            };
            let mut translate = Vec::new();
            let mut t = 0.0_f32;
            for f in &ba.translate_frame {
                translate.push(KeyframeVec2 {
                    time: t / fps,
                    x: f.x,
                    y: -f.y,
                    curve: db_curve(f.tween_easing, f.curve.as_deref()),
                });
                t += f.duration;
            }
            let mut rotate = Vec::new();
            let mut t = 0.0_f32;
            for f in &ba.rotate_frame {
                rotate.push(KeyframeF32 {
                    time: t / fps,
                    value: -f.rotate,
                    curve: db_curve(f.tween_easing, f.curve.as_deref()),
                });
                t += f.duration;
            }
            let mut scale = Vec::new();
            let mut t = 0.0_f32;
            for f in &ba.scale_frame {
                scale.push(KeyframeVec2 {
                    time: t / fps,
                    x: f.x,
                    y: f.y,
                    curve: db_curve(f.tween_easing, f.curve.as_deref()),
                });
                t += f.duration;
            }
            if !translate.is_empty() || !rotate.is_empty() || !scale.is_empty() {
                bone_tracks.push(BoneTrack {
                    bone_index: bi,
                    translate,
                    rotate,
                    scale,
                    shear: Vec::new(),
                    ..Default::default()
                });
            }
        }

        let mut slot_tracks = Vec::new();
        for sa in &a.slot {
            let Some(&si) = slot_index_map.get(sa.name.as_str()) else {
                continue;
            };
            let mut color = Vec::new();
            let mut t = 0.0_f32;
            for f in &sa.color_frame {
                color.push(KeyframeColor {
                    time: t / fps,
                    color: f.value.to_seric(),
                    curve: db_curve(f.tween_easing, f.curve.as_deref()),
                });
                t += f.duration;
            }
            let mut visible = Vec::new();
            let mut attachment = Vec::new();
            let mut t = 0.0_f32;
            for f in &sa.display_frame {
                let name = if f.value < 0 { None } else {
                    let display = display_map.get(sa.name.as_str()).and_then(|list| list.get(f.value as usize))
                        .ok_or_else(|| format!("插槽 {} 的显示索引 {} 越界", sa.name, f.value))?;
                    Some(display.name.clone())
                };
                attachment.push(seric_core::KeyframeAttachment { time: t / fps, name });
                visible.push(KeyframeBool {
                    time: t / fps,
                    visible: f.value >= 0,
                });
                t += f.duration;
            }
            if !color.is_empty() || !visible.is_empty() {
                slot_tracks.push(SlotTrack {
                    slot_index: si,
                    color,
                    dark_color: Vec::new(),
                    visible,
                    attachment,
                });
            }
        }

        let mut events = Vec::new();
        let mut t = 0.0_f32;
        for af in &a.frame {
            for ev in &af.events {
                events.push(EventKeyframe {
                    time: t / fps,
                    name: ev.name.clone(),
                    int_value: 0,
                    float_value: 0.0,
                    string_value: String::new(),
                });
            }
            t += af.duration;
        }

        animations.push(Animation {
            name: a.name.clone(),
            duration,
            bone_tracks,
            slot_tracks,
            deform_tracks: Vec::new(),
            ik_tracks: Vec::new(),
            transform_tracks: Vec::new(),
            path_tracks: Vec::new(),
            physics_tracks: Vec::new(),
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
            draw_order: Vec::new(),
            events,
        });
    }

    let png_name = tex_png_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "atlas.png".to_string());


    let project_title = display_title
        .map(str::to_owned)
        .unwrap_or_else(|| if !arm.name.is_empty() { arm.name.clone() } else { root.name.clone() });

    let mut skeleton = SkeletonData {
        name: project_title,
        bones,
        slots,
        animations,
        skins,
        constraints: Vec::new(),
        textures: vec![TextureAsset {
            pick_alpha_edges: None,
            id: 1,
            name: png_name.clone(),
            path: format!("assets/{png_name}"),
            width: tex_w,
            height: tex_h,
        }],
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
    crate::project_package::publish(out_pkg_dir, |dir| {
        let assets = dir.join("assets");
        std::fs::create_dir(&assets).map_err(|e| format!("创建贴图目录失败：{e}"))?;
        crate::assets::copy_distinct(tex_png_path, &assets.join(&png_name))?;
        crate::project_package::write_import(dir, &skeleton, source_note.unwrap_or("DragonBones 5.x JSON"))
    })?;

    let report = DragonBonesReport {
        armature_name: arm.name.clone(),
        bone_count: skeleton.bones.len(),
        slot_count: skeleton.slots.len(),
        anim_count: skeleton.animations.len(),
        skeleton,
    };
    Ok(report)
}

//DragonBones 将矩阵存为 a,b,c,d,tx,ty，转换为核心使用的行主序。
fn bind_matrix(raw: &[f32]) -> Result<seric_core::Affine2D, String> {
    let &[a, c, b, d, tx, ty] = raw else { return Err("绑定矩阵需要六个数值".into()); };
    Ok(seric_core::Affine2D { a, b, c, d, tx, ty })
}

//先用插槽绑定矩阵得到世界坐标，再按每个骨骼的逆绑定矩阵计算局部顶点。
fn mesh_weights(display: &DbDisplay) -> Result<Vec<Vec<seric_core::BoneWeight>>, String> {
    if display.weights.is_empty() { return Ok(Vec::new()); }
    let slot = bind_matrix(&display.slot_pose)?;
    let mut inverses = HashMap::new();
    for entry in display.bone_pose.chunks_exact(7) {
        let id = entry[0];
        if id < 0.0 || id.fract() != 0.0 { return Err("绑定骨骼索引无效".into()); }
        let inverse = bind_matrix(&entry[1..])?.inverse().ok_or("骨骼绑定矩阵不可逆")?;
        inverses.insert(id as usize, inverse);
    }
    let mut stream = display.weights.iter().copied();
    let mut result = Vec::with_capacity(display.vertices.len() / 2);
    for xy in display.vertices.chunks_exact(2) {
        let count = stream.next().ok_or("权重表缺少顶点")?;
        if count < 1.0 || count.fract() != 0.0 || count as usize > stream.len() / 2 { return Err("顶点影响骨骼数量无效".into()); }
        let world = slot.transform_point(Vec2::new(xy[0], xy[1]));
        let mut row = Vec::with_capacity(count as usize);
        for _ in 0..count as usize {
            let id = stream.next().ok_or("缺少骨骼索引")?;
            let weight = stream.next().ok_or("缺少骨骼权重")?;
            if id < 0.0 || id.fract() != 0.0 || weight < 0.0 { return Err("骨骼权重无效".into()); }
            let bone_index = id as usize;
            let pos = inverses.get(&bone_index).ok_or("找不到骨骼绑定姿态")?.transform_point(world);
            row.push(seric_core::BoneWeight { bone_index, weight, local_pos: Vec2::new(pos.x, -pos.y) });
        }
        result.push(row);
    }
    if stream.len() != 0 || !display.bone_pose.len().is_multiple_of(7) { return Err("绑定数据有多余条目".into()); }
    Ok(result)
}

//转换插槽中的图像或带权网格，保留附件选择顺序。
fn convert_display(
    d: &DbDisplay,
    sub_map: &HashMap<&str, &DbSubTexture>,
    tex_w: f32,
    tex_h: f32,
) -> Result<Option<Attachment>, String> {
    if matches!(d.kind.as_deref(), Some("boundingBox" | "armature" | "path")) { return Ok(None); }
    let key = d.path.as_deref().unwrap_or(d.name.as_str());
    let sub = sub_map.get(key).ok_or_else(|| format!("图集中找不到附件 {} 的区域 {key}", d.name))?;
    let u0 = sub.x / tex_w.max(1.0);
    let v0 = sub.y / tex_h.max(1.0);
    let u1 = (sub.x + sub.width) / tex_w.max(1.0);
    let v1 = (sub.y + sub.height) / tex_h.max(1.0);

    if d.kind.as_deref() == Some("mesh") {
        if d.vertices.len() < 6 || !d.vertices.len().is_multiple_of(2) || d.uvs.len() != d.vertices.len() { return Err(format!("网格 {} 的顶点与 UV 不匹配", d.name)); }
        let mut verts = Vec::with_capacity(d.vertices.len() / 2);
        let mut uvs = Vec::with_capacity(d.uvs.len() / 2);
        for chunk in d.vertices.chunks_exact(2) {
            let t = &d.transform;
            let x = t.sc_x * t.sk_y.to_radians().cos() * chunk[0] - t.sc_y * t.sk_x.to_radians().sin() * chunk[1] + t.x;
            let y = t.sc_x * t.sk_y.to_radians().sin() * chunk[0] + t.sc_y * t.sk_x.to_radians().cos() * chunk[1] + t.y;
            verts.push(Vec2::new(x, -y));
        }
        for chunk in d.uvs.chunks_exact(2) {
            uvs.push(Vec2::new(u0 + chunk[0] * (u1 - u0), v0 + chunk[1] * (v1 - v0)));
        }
        return Ok(Some(Attachment::Mesh(MeshAttachment {
            name: d.name.clone(),
            vertices: verts,
            uvs,
            indices: d.triangles.clone(),
            weights: mesh_weights(d).map_err(|e| format!("网格 {}：{e}", d.name))?,
            color: Color::WHITE,
            texture_id: 1,
            parent_mesh: None,
        })));
    }

    Ok(Some(Attachment::Region(RegionAttachment {
        name: d.name.clone(),
        x: d.transform.x,
        y: -d.transform.y,
        rotation: -d.transform.sk_y,
        width: sub.width * d.transform.sc_x,
        height: sub.height * d.transform.sc_y,
        color: Color::WHITE,
        texture_id: 1,
        uv: [u0, v0, u1, v1],
        sequence: None,
    })))
}

fn db_curve(tween: Option<f32>, curve: Option<&[f32]>) -> Curve {
    if let Some(c) = curve
        && c.len() >= 4
    {
        return Curve::Bezier {
            cx1: c[0],
            cy1: c[1],
            cx2: c[2],
            cy2: c[3],
        };
    }
    match tween {
        None => Curve::Step,
        Some(v) if v.abs() < 1e-4 => Curve::Linear,
        Some(_) => Curve::EASE_IN_OUT,
    }
}

fn default_fps() -> f32 { 24.0 }
fn default_len() -> f32 { 24.0 }
fn default_one() -> f32 { 1.0 }
fn default_100() -> f32 { 100.0 }
fn default_true() -> bool { true }

//插槽姿态和骨骼逆绑定共同决定带权顶点的局部坐标。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weighted_vertex_uses_slot_and_inverse_bone_pose() {
        let d: DbDisplay = serde_json::from_value(serde_json::json!({
            "name":"ribbon", "vertices":[2,3], "weights":[1,0,1],
            "slotPose":[1,0,0,1,10,20], "bonePose":[0,1,0,0,1,4,6]
        })).unwrap();
        let w = mesh_weights(&d).unwrap();
        assert_eq!(w[0][0].local_pos, Vec2::new(8.0,-17.0));
        assert_eq!((d.transform.sc_x,d.transform.sc_y), (1.0,1.0));
    }
}
