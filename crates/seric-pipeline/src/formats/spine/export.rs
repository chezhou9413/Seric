//将丝线骨架导出为 Spine JSON、二进制骨架与配套图集。

use serde_json::{Map, Value, json};
use seric_core::{
    Animation, Attachment, BlendMode, BoneWeight, Color, Constraint, Curve, InheritMode,
    PathSpacingMode, SkeletonData, TextureAsset, Vec2,
};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

// Spine 导出高级选项（支持 4.3 / 4.1 JSON 及 4.3 二进制 .skel 同步输出）
#[derive(Debug, Clone)]
pub struct SpineExportOptions {
    pub fps: f32,
    pub scale: f32,
    pub pretty_json: bool,
    pub export_atlas: bool,
    pub spine_version: String,
    pub export_skel_binary: bool,
}

impl Default for SpineExportOptions {
    fn default() -> Self {
        Self {
            fps: 30.0,
            scale: 1.0,
            pretty_json: true,
            export_atlas: true,
            spine_version: "4.3.26".to_string(),
            export_skel_binary: false,
        }
    }
}

// Spine 导出结果摘要
pub struct SpineExportReport {
    pub json_path: std::path::PathBuf,
    pub skel_path: Option<std::path::PathBuf>,
    pub atlas_path: Option<std::path::PathBuf>,
    pub bone_count: usize,
    pub slot_count: usize,
    pub anim_count: usize,
}

// 将丝线骨架序列化为 Spine 4.3 JSON 字符串
pub fn export_skeleton_to_spine_json(skeleton: &SkeletonData, fps: f32) -> Result<String, String> {
    export_skeleton_to_spine_json_versioned(skeleton, fps, "4.3.26")
}

// 按指定版本号（如 "4.3.26" / "4.1.00"）序列化 Spine JSON 字符串
pub fn export_skeleton_to_spine_json_versioned(
    skeleton: &SkeletonData,
    fps: f32,
    version: &str,
) -> Result<String, String> {
    let mut root = Map::new();

    root.insert(
        "skeleton".to_string(),
        json!({
            "spine": version,
            "fps": fps.max(1.0),
            "images": "./"
        }),
    );

    // 1. 导出骨骼层级
    let bones_json: Vec<Value> = skeleton
        .bones
        .iter()
        .map(|b| {
            let mut m = Map::new();
            m.insert("name".to_string(), json!(b.name));
            if let Some(p) = b.parent
                && let Some(pb) = skeleton.bones.get(p)
            {
                m.insert("parent".to_string(), json!(pb.name));
            }
            if b.length.abs() > 1e-4 {
                m.insert("length".to_string(), json!(round4(b.length)));
            }
            if b.inherit != InheritMode::Normal {
                let mode = match b.inherit {
                    InheritMode::Normal => "normal",
                    InheritMode::OnlyTranslation => "onlyTranslation",
                    InheritMode::NoRotation => "noRotationOrReflection",
                    InheritMode::NoScale => "noScale",
                    InheritMode::NoScaleOrReflection => "noScaleOrReflection",
                };
                m.insert("transform".to_string(), json!(mode));
            }
            if b.setup.x.abs() > 1e-4 {
                m.insert("x".to_string(), json!(round4(b.setup.x)));
            }
            if b.setup.y.abs() > 1e-4 {
                m.insert("y".to_string(), json!(round4(b.setup.y)));
            }
            if b.setup.rotation.abs() > 1e-4 {
                m.insert("rotation".to_string(), json!(round4(b.setup.rotation)));
            }
            if (b.setup.scale_x - 1.0).abs() > 1e-4 {
                m.insert("scaleX".to_string(), json!(round4(b.setup.scale_x)));
            }
            if (b.setup.scale_y - 1.0).abs() > 1e-4 {
                m.insert("scaleY".to_string(), json!(round4(b.setup.scale_y)));
            }
            if b.setup.shear_x.abs() > 1e-4 {
                m.insert("shearX".to_string(), json!(round4(b.setup.shear_x)));
            }
            if b.setup.shear_y.abs() > 1e-4 {
                m.insert("shearY".to_string(), json!(round4(b.setup.shear_y)));
            }
            Value::Object(m)
        })
        .collect();
    root.insert("bones".to_string(), Value::Array(bones_json));

    // 2. 导出插槽
    let slots_json: Vec<Value> = skeleton
        .slots
        .iter()
        .map(|s| {
            let mut m = Map::new();
            m.insert("name".to_string(), json!(s.name));
            let bone_name = skeleton
                .bones
                .get(s.bone_index)
                .map(|b| b.name.as_str())
                .unwrap_or("root");
            m.insert("bone".to_string(), json!(bone_name));
            if !is_white(s.color) {
                m.insert("color".to_string(), json!(color_to_hex(s.color)));
            }
            if s.dark_color.r > 0.0 || s.dark_color.g > 0.0 || s.dark_color.b > 0.0 {
                m.insert("dark".to_string(), json!(color_to_rgb_hex(s.dark_color)));
            }
            if s.visible
                && let Some(att) = &s.attachment
            {
                m.insert("attachment".to_string(), json!(att.name()));
            }
            if s.blend_mode != BlendMode::Normal {
                let b = match s.blend_mode {
                    BlendMode::Normal => "normal",
                    BlendMode::Additive => "additive",
                    BlendMode::Multiply => "multiply",
                    BlendMode::Screen => "screen",
                };
                m.insert("blend".to_string(), json!(b));
            }
            Value::Object(m)
        })
        .collect();
    root.insert("slots".to_string(), Value::Array(slots_json));

    // 3. 导出约束（IK / Transform / Path / Physics）
    export_constraints(skeleton, &mut root);

    // 4. 导出默认皮肤与附加皮肤
    let mut skins_arr: Vec<Value> = Vec::new();
    let mut default_atts = Map::new();
    for slot in &skeleton.slots {
        let mut slot_entry = Map::new();
        if let Some(att) = &slot.attachment {
            slot_entry.insert(att.name().to_string(), encode_attachment(skeleton, att));
        }
        for att in &slot.extra_attachments {
            slot_entry.insert(att.name().to_string(), encode_attachment(skeleton, att));
        }
        if !slot_entry.is_empty() {
            default_atts.insert(slot.name.clone(), Value::Object(slot_entry));
        }
    }
    skins_arr.push(json!({
        "name": "default",
        "attachments": Value::Object(default_atts)
    }));

    for skin in &skeleton.skins {
        let mut skin_atts = Map::new();
        for entry in &skin.entries {
            let Some(slot) = skeleton.slots.get(entry.slot_index) else {
                continue;
            };
            let slot_obj = skin_atts
                .entry(slot.name.clone())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(m) = slot_obj.as_object_mut() {
                m.insert(
                    entry.attachment.name().to_string(),
                    encode_attachment(skeleton, &entry.attachment),
                );
            }
        }
        let mut skin_obj = Map::new();
        skin_obj.insert("name".to_string(), json!(skin.name));
        let bone_names: Vec<&str> = skin
            .bones
            .iter()
            .filter_map(|&bi| skeleton.bones.get(bi).map(|b| b.name.as_str()))
            .collect();
        if !bone_names.is_empty() {
            skin_obj.insert("bones".to_string(), json!(bone_names));
        }
        let (mut ik_n, mut tc_n, mut pc_n, mut ph_n, mut sl_n) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for &ci in &skin.constraints {
            match skeleton.constraints.get(ci) {
                Some(Constraint::Ik(c)) => ik_n.push(c.name.as_str()),
                Some(Constraint::Transform(c)) => tc_n.push(c.name.as_str()),
                Some(Constraint::Path(c)) => pc_n.push(c.name.as_str()),
                Some(Constraint::Physics(c)) => ph_n.push(c.name.as_str()),
                Some(Constraint::Slider(c)) => sl_n.push(c.name.as_str()),
                None => {}
            }
        }
        if !ik_n.is_empty() { skin_obj.insert("ik".to_string(), json!(ik_n)); }
        if !tc_n.is_empty() { skin_obj.insert("transform".to_string(), json!(tc_n)); }
        if !pc_n.is_empty() { skin_obj.insert("path".to_string(), json!(pc_n)); }
        if !ph_n.is_empty() { skin_obj.insert("physics".to_string(), json!(ph_n)); }
        if !sl_n.is_empty() { skin_obj.insert("slider".to_string(), json!(sl_n)); }
        skin_obj.insert("attachments".to_string(), Value::Object(skin_atts));
        skins_arr.push(Value::Object(skin_obj));
    }
    root.insert("skins".to_string(), Value::Array(skins_arr));

    // 5. 导出顶层事件注册表
    let mut event_defs = Map::new();
    for anim in &skeleton.animations {
        for ev in &anim.events {
            event_defs.entry(ev.name.clone()).or_insert_with(|| json!({}));
        }
    }
    if !event_defs.is_empty() {
        root.insert("events".to_string(), Value::Object(event_defs));
    }

    // 6. 导出全部动画轨道
    let mut anims_map = Map::new();
    for anim in &skeleton.animations {
        anims_map.insert(anim.name.clone(), encode_animation(skeleton, anim));
    }
    root.insert("animations".to_string(), Value::Object(anims_map));

    if version.starts_with("4.3.") { super::schema43::prepare_export(&mut root, skeleton)?; }
    super::schema43::export_attachment_timelines(&mut root);
    serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("序列化 Spine JSON 失败: {e}"))
}

//按默认选项导出 Spine 4.3 JSON 与图集。
pub fn export_spine_to_files(
    skeleton: &SkeletonData,
    out_json_path: &Path,
    fps: f32,
) -> Result<SpineExportReport, String> {
    export_spine_with_options(
        skeleton,
        out_json_path,
        &SpineExportOptions {
            fps,
            ..Default::default()
        },
    )
}

//按选定的版本、缩放倍率和文件类型导出骨架及配套资产。
pub fn export_spine_with_options(
    skeleton: &SkeletonData,
    out_json_path: &Path,
    opts: &SpineExportOptions,
) -> Result<SpineExportReport, String> {
    if let Some(parent) = out_json_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建输出目录失败: {e}"))?;
    }
    let scaled_storage;
    let target_skel = if (opts.scale - 1.0).abs() > 1e-4 {
        scaled_storage = scale_skeleton_for_export(skeleton, opts.scale.clamp(0.05, 8.0));
        &scaled_storage
    } else {
        skeleton
    };

    let ver = if opts.spine_version.trim().is_empty() {
        "4.3.26"
    } else {
        opts.spine_version.trim()
    };
    let pretty_text = export_skeleton_to_spine_json_versioned(target_skel, opts.fps, ver)?;
    let final_text = if opts.pretty_json {
        pretty_text
    } else {
        let val: Value = serde_json::from_str(&pretty_text)
            .map_err(|e| format!("压缩 Spine JSON 失败: {e}"))?;
        serde_json::to_string(&val).map_err(|e| format!("输出紧凑 JSON 失败: {e}"))?
    };
    let binary = opts.export_skel_binary.then(|| super::skel_v4::convert(final_text.as_bytes(), "json", "skel")).transpose()?;
    let atlas_path = if opts.export_atlas && !target_skel.textures.is_empty() {
        let path = out_json_path.with_extension("atlas");
        let mut textures = target_skel.textures.clone();
        let directory = out_json_path.parent().unwrap_or_else(|| Path::new("."));
        crate::copy_project_textures(&mut textures, directory, "")?;
        crate::write_file_atomic(&path, build_companion_atlas(target_skel, &textures))
            .map_err(|e| format!("写入配套图集 {} 失败：{e}", path.display()))?;
        Some(path)
    } else { None };
    crate::write_file_atomic(out_json_path, final_text).map_err(|e| format!("写入 Spine JSON 失败：{e}"))?;

    let skel_path = if let Some(bytes) = binary {
        let sp = out_json_path.with_extension("skel");
        crate::write_file_atomic(&sp, bytes).map_err(|e| format!("写入 Spine .skel 失败：{e}"))?;
        Some(sp)
    } else {
        None
    };

    Ok(SpineExportReport {
        json_path: out_json_path.to_path_buf(),
        skel_path,
        atlas_path,
        bone_count: target_skel.bones.len(),
        slot_count: target_skel.slots.len(),
        anim_count: target_skel.animations.len(),
    })
}

// 按指定导出倍率同比缩放骨架几何、附件与位移动画轨道
fn scale_skeleton_for_export(src: &SkeletonData, scale: f32) -> SkeletonData {
    let mut s = src.clone();
    for b in &mut s.bones {
        b.length *= scale;
        b.setup.x *= scale;
        b.setup.y *= scale;
    }
    let scale_att = |att: &mut Attachment| match att {
        Attachment::Region(r) => {
            r.x *= scale;
            r.y *= scale;
            r.width *= scale;
            r.height *= scale;
        }
        Attachment::Mesh(m) => {
            for v in &mut m.vertices {
                v.x *= scale;
                v.y *= scale;
            }
            for wlist in &mut m.weights {
                for bw in wlist {
                    bw.local_pos.x *= scale;
                    bw.local_pos.y *= scale;
                }
            }
        }
        Attachment::Clipping(c) => {
            for v in &mut c.polygon {
                v.x *= scale;
                v.y *= scale;
            }
            for wlist in &mut c.weights {
                for bw in wlist {
                    bw.local_pos.x *= scale;
                    bw.local_pos.y *= scale;
                }
            }
        }
        Attachment::Path(p) => {
            for v in &mut p.points {
                v.x *= scale;
                v.y *= scale;
            }
            for wlist in &mut p.weights {
                for bw in wlist {
                    bw.local_pos.x *= scale;
                    bw.local_pos.y *= scale;
                }
            }
        }
        Attachment::BoundingBox(b) => {
            for v in &mut b.polygon {
                v.x *= scale;
                v.y *= scale;
            }
            for wlist in &mut b.weights {
                for bw in wlist {
                    bw.local_pos.x *= scale;
                    bw.local_pos.y *= scale;
                }
            }
        }
        Attachment::Point(pt) => {
            pt.x *= scale;
            pt.y *= scale;
        }
        Attachment::Particle(ptl) => {
            ptl.x *= scale;
            ptl.y *= scale;
            ptl.speed *= scale;
            ptl.gravity_x *= scale;
            ptl.gravity_y *= scale;
            ptl.size_start *= scale;
            ptl.size_end *= scale;
            match &mut ptl.shape {
                seric_core::ParticleEmitterShape::Point => {}
                seric_core::ParticleEmitterShape::Circle { radius }
                | seric_core::ParticleEmitterShape::Ring { radius } => *radius *= scale,
                seric_core::ParticleEmitterShape::Line { half_length } => *half_length *= scale,
                seric_core::ParticleEmitterShape::Box { half_width, half_height } => {
                    *half_width *= scale;
                    *half_height *= scale;
                }
            }
        }
        Attachment::Trail(tr) => {
            tr.tip_a.x *= scale;
            tr.tip_a.y *= scale;
            tr.tip_b.x *= scale;
            tr.tip_b.y *= scale;
            tr.width_start *= scale;
            tr.width_end *= scale;
            tr.min_step *= scale;
        }
    };
    for slot in &mut s.slots {
        if let Some(att) = slot.attachment.as_mut() {
            scale_att(att);
        }
        for att in &mut slot.extra_attachments {
            scale_att(att);
        }
    }
    for skin in &mut s.skins {
        for entry in &mut skin.entries {
            scale_att(&mut entry.attachment);
        }
    }
    for anim in &mut s.animations {
        for bt in &mut anim.bone_tracks {
            for k in &mut bt.translate {
                k.x *= scale;
                k.y *= scale;
            }
            for k in &mut bt.translate_x {
                k.value *= scale;
            }
            for k in &mut bt.translate_y {
                k.value *= scale;
            }
        }
        for dt in &mut anim.deform_tracks {
            for k in &mut dt.keys {
                for o in &mut k.offsets {
                    o.x *= scale;
                    o.y *= scale;
                }
            }
        }
    }
    s
}

// 生成与导出 JSON 匹配的 Spine 4.x .atlas 描述文件
fn build_companion_atlas(skeleton: &SkeletonData, textures: &[TextureAsset]) -> String {
    let tex_map: HashMap<u32, &TextureAsset> = skeleton.textures.iter().map(|t| (t.id, t)).collect();
    let mut per_tex: BTreeMap<u32, BTreeMap<String, (u32, u32, u32, u32)>> = BTreeMap::new();

    let mut collect_att = |att: &Attachment| match att {
        Attachment::Region(r) if r.texture_id > 0 => {
            if let Some(tex) = tex_map.get(&r.texture_id) {
                let tw = tex.width.max(1) as f32;
                let th = tex.height.max(1) as f32;
                let x = (r.uv[0] * tw).round().max(0.0) as u32;
                let y = (r.uv[1] * th).round().max(0.0) as u32;
                let w = ((r.uv[2] - r.uv[0]) * tw).round().max(1.0) as u32;
                let h = ((r.uv[3] - r.uv[1]) * th).round().max(1.0) as u32;
                per_tex
                    .entry(r.texture_id)
                    .or_default()
                    .insert(r.name.clone(), (x, y, w, h));
            }
        }
        Attachment::Mesh(m) if m.texture_id > 0 => {
            if let Some(tex) = tex_map.get(&m.texture_id) {
                // 网格 UV 已处于整张图集 0..1 空间，直接绑定整页尺寸以保证回导无损
                per_tex
                    .entry(m.texture_id)
                    .or_default()
                    .insert(m.name.clone(), (0, 0, tex.width.max(1), tex.height.max(1)));
            }
        }
        _ => {}
    };

    for attachment in skeleton.attachments() { collect_att(attachment); }

    let mut out = String::new();
    for (idx, tex) in textures.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let img_name = Path::new(&tex.path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| tex.name.clone());
        out.push_str(&format!("{img_name}\n"));
        out.push_str(&format!("size: {}, {}\n", tex.width.max(1), tex.height.max(1)));
        out.push_str("format: RGBA8888\nfilter: Linear, Linear\nrepeat: none\n");
        if let Some(regions) = per_tex.get(&tex.id) {
            for (name, (x, y, w, h)) in regions {
                out.push_str(&format!("{name}\n  bounds: {x}, {y}, {w}, {h}\n"));
            }
        }
    }
    out
}

fn export_constraints(skeleton: &SkeletonData, root: &mut Map<String, Value>) {
    let mut iks = Vec::new();
    let mut transforms = Vec::new();
    let mut paths = Vec::new();
    let mut physics = Vec::new();
    let mut sliders = Vec::new();

    for (order, c) in skeleton.constraints.iter().enumerate() {
        match c {
            Constraint::Ik(ik) => {
                let bones: Vec<&str> = ik
                    .bones
                    .iter()
                    .filter_map(|&i| skeleton.bones.get(i).map(|b| b.name.as_str()))
                    .collect();
                if let Some(tb) = skeleton.bones.get(ik.target_bone) {
                    let mut m = Map::new();
                    m.insert("name".to_string(), json!(ik.name));
                    m.insert("order".to_string(), json!(order));
                    m.insert("bones".to_string(), json!(bones));
                    m.insert("target".to_string(), json!(tb.name));
                    m.insert("mix".to_string(), json!(round4(ik.mix)));
                    m.insert("bendPositive".to_string(), json!(ik.bend_positive));
                    m.insert("softness".to_string(), json!(round4(ik.softness)));
                    if ik.compress {
                        m.insert("compress".to_string(), json!(true));
                    }
                    if ik.stretch {
                        m.insert("stretch".to_string(), json!(true));
                    }
                    if ik.uniform {
                        m.insert("uniform".to_string(), json!(true));
                    }
                    iks.push(Value::Object(m));
                }
            }
            Constraint::Transform(tc) => {
                let bones: Vec<&str> = tc
                    .target_bones
                    .iter()
                    .filter_map(|&i| skeleton.bones.get(i).map(|b| b.name.as_str()))
                    .collect();
                if let Some(sb) = skeleton.bones.get(tc.source_bone) {
                    let mut m = Map::new();
                    m.insert("name".to_string(), json!(tc.name));
                    m.insert("order".to_string(), json!(order));
                    m.insert("bones".to_string(), json!(bones));
                    m.insert("target".to_string(), json!(sb.name));
                    if tc.local {
                        m.insert("local".to_string(), json!(true));
                    }
                    if tc.relative {
                        m.insert("relative".to_string(), json!(true));
                    }
                    if tc.offset_rotation.abs() > 1e-4 {
                        m.insert("rotation".to_string(), json!(round4(tc.offset_rotation)));
                    }
                    if tc.offset_x.abs() > 1e-4 {
                        m.insert("x".to_string(), json!(round4(tc.offset_x)));
                    }
                    if tc.offset_y.abs() > 1e-4 {
                        m.insert("y".to_string(), json!(round4(tc.offset_y)));
                    }
                    if tc.offset_scale_x.abs() > 1e-4 {
                        m.insert("scaleX".to_string(), json!(round4(tc.offset_scale_x)));
                    }
                    if tc.offset_scale_y.abs() > 1e-4 {
                        m.insert("scaleY".to_string(), json!(round4(tc.offset_scale_y)));
                    }
                    if tc.offset_shear_y.abs() > 1e-4 {
                        m.insert("shearY".to_string(), json!(round4(tc.offset_shear_y)));
                    }
                    m.insert("mixRotate".to_string(), json!(round4(tc.rotate_mix)));
                    m.insert("mixX".to_string(), json!(round4(tc.translate_mix)));
                    m.insert("mixScaleX".to_string(), json!(round4(tc.scale_mix)));
                    m.insert("mixShearY".to_string(), json!(round4(tc.shear_mix)));
                    transforms.push(Value::Object(m));
                }
            }
            Constraint::Path(pc) => {
                let bones: Vec<&str> = pc
                    .bones
                    .iter()
                    .filter_map(|&i| skeleton.bones.get(i).map(|b| b.name.as_str()))
                    .collect();
                if let Some(slot) = skeleton.slots.get(pc.path_slot) {
                    let spc_str = match pc.spacing_mode {
                        PathSpacingMode::Fixed => "fixed",
                        PathSpacingMode::Percent => "percent",
                        PathSpacingMode::Length => "length",
                        PathSpacingMode::Proportional => "proportional",
                    };
                    let rot_str = match pc.rotate_mode {
                        seric_core::PathRotateMode::Tangent => "tangent",
                        seric_core::PathRotateMode::Chain => "chain",
                        seric_core::PathRotateMode::ChainScale => "chainScale",
                    };
                    paths.push(json!({
                        "name": pc.name,
                        "order": order,
                        "bones": bones,
                        "target": slot.name,
                        "positionMode": if pc.position_percent { "percent" } else { "fixed" },
                        "spacingMode": spc_str,
                        "rotateMode": rot_str,
                        "rotation": round4(pc.offset_rotation),
                        "position": round4(pc.position),
                        "spacing": round4(pc.spacing),
                        "mixRotate": round4(pc.mix_rotate),
                        "mixX": round4(pc.mix_position),
                    }));
                }
            }
            Constraint::Physics(ph) => {
                if let Some(b) = skeleton.bones.get(ph.bone_index) {
                    physics.push(json!({
                        "name": ph.name,
                        "order": order,
                        "bone": b.name,
                        "inertia": round4(ph.inertia),
                        "strength": round4(ph.strength),
                        "damping": round4(ph.damping),
                        "mass": round4(ph.mass),
                        "gravity": round4(ph.gravity),
                        "wind": round4(ph.wind),
                        "rotate": round4(ph.rotate_mix),
                        "x": round4(ph.translate_mix),
                        "y": round4(ph.effective_y_mix()),
                        "scaleX": round4(ph.scale_x_mix),
                        "shearX": round4(ph.shear_x_mix),
                        "mix": round4(ph.mix),
                        "limit": round4(ph.limit),
                        "step": round4(ph.step),
                    }));
                }
            }
            Constraint::Slider(sl) => {
                let mut m = Map::new();
                m.insert("name".to_string(), json!(sl.name));
                m.insert("order".to_string(), json!(order));
                if let Some(a) = skeleton.animations.get(sl.animation_index) {
                    m.insert("animation".to_string(), json!(a.name));
                }
                if let Some(bi) = sl.driver_bone
                    && let Some(b) = skeleton.bones.get(bi)
                {
                    m.insert("bone".to_string(), json!(b.name));
                    m.insert("min".to_string(), json!(round4(sl.driver_min_x)));
                    m.insert("max".to_string(), json!(round4(sl.driver_max_x)));
                }
                m.insert("value".to_string(), json!(round4(sl.value)));
                m.insert("mix".to_string(), json!(round4(sl.mix)));
                sliders.push(Value::Object(m));
            }
        }
    }

    if !iks.is_empty() {
        root.insert("ik".to_string(), Value::Array(iks));
    }
    if !transforms.is_empty() {
        root.insert("transform".to_string(), Value::Array(transforms));
    }
    if !paths.is_empty() {
        root.insert("path".to_string(), Value::Array(paths));
    }
    if !physics.is_empty() {
        root.insert("physics".to_string(), Value::Array(physics));
    }
    if !sliders.is_empty() {
        root.insert("slider".to_string(), Value::Array(sliders));
    }
}

fn encode_attachment(skeleton: &SkeletonData, att: &Attachment) -> Value {
    match att {
        Attachment::Region(r) => {
            let mut m = Map::new();
            m.insert("x".to_string(), json!(round4(r.x)));
            m.insert("y".to_string(), json!(round4(r.y)));
            if r.rotation.abs() > 1e-4 {
                m.insert("rotation".to_string(), json!(round4(r.rotation)));
            }
            m.insert("width".to_string(), json!(round4(r.width)));
            m.insert("height".to_string(), json!(round4(r.height)));
            if !is_white(r.color) {
                m.insert("color".to_string(), json!(color_to_hex(r.color)));
            }
            Value::Object(m)
        }
        Attachment::Mesh(mesh) if mesh.parent_mesh.is_some() => {
            let link = mesh.parent_mesh.as_ref().unwrap();
            let mut m = Map::new();
            m.insert("type".to_string(), json!("linkedmesh"));
            m.insert("parent".to_string(), json!(link.attachment_name));
            if let Some(slot) = skeleton.slots.get(link.slot_index) { m.insert("slot".into(), json!(slot.name)); }
            if let Some(skin) = &link.skin { m.insert("skin".into(), json!(skin)); }
            m.insert("timelines".to_string(), json!(link.inherit_deform));
            if !is_white(mesh.color) {
                m.insert("color".to_string(), json!(color_to_hex(mesh.color)));
            }
            Value::Object(m)
        }
        Attachment::Mesh(mesh) => {
            let uvs: Vec<f32> = mesh
                .uvs
                .iter()
                .flat_map(|u| [round4(u.x), round4(u.y)])
                .collect();
            let has_weights = mesh.weights.len() == mesh.vertices.len()
                && mesh.weights.iter().any(|w| !w.is_empty());
            let vertices: Vec<f32> = if has_weights {
                let mut flat = Vec::new();
                for bw_list in &mesh.weights {
                    flat.push(bw_list.len() as f32);
                    for bw in bw_list {
                        flat.push(bw.bone_index as f32);
                        flat.push(round4(bw.local_pos.x));
                        flat.push(round4(bw.local_pos.y));
                        flat.push(round4(bw.weight));
                    }
                }
                flat
            } else {
                mesh.vertices
                    .iter()
                    .flat_map(|v| [round4(v.x), round4(v.y)])
                    .collect()
            };
            let mut m = Map::new();
            m.insert("type".to_string(), json!("mesh"));
            m.insert("uvs".to_string(), json!(uvs));
            m.insert("triangles".to_string(), json!(mesh.indices));
            //三角网格的边界由只属于一个三角形的边组成。
            let mut edges = HashMap::new();
            for tri in mesh.indices.chunks_exact(3) {
                for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                    *edges.entry((a.min(b), a.max(b))).or_insert(0u32) += 1;
                }
            }
            m.insert("hull".to_string(), json!(edges.values().filter(|&&n| n == 1).count()));
            m.insert("vertices".to_string(), json!(vertices));
            if !is_white(mesh.color) {
                m.insert("color".to_string(), json!(color_to_hex(mesh.color)));
            }
            Value::Object(m)
        }
        Attachment::Clipping(c) => {
            let verts = encode_weighted_vertices(&c.polygon, &c.weights);
            let mut m = Map::new();
            m.insert("type".to_string(), json!("clipping"));
            m.insert("vertexCount".to_string(), json!(c.polygon.len()));
            m.insert("vertices".to_string(), json!(verts));
            if let Some(end_idx) = c.end_slot
                && let Some(slot) = skeleton.slots.get(end_idx)
            {
                m.insert("end".to_string(), json!(slot.name));
            }
            if c.inverted {
                m.insert("inverted".to_string(), json!(true));
            }
            Value::Object(m)
        }
        Attachment::BoundingBox(b) => {
            let verts = encode_weighted_vertices(&b.polygon, &b.weights);
            let mut m = Map::new();
            m.insert("type".to_string(), json!("boundingbox"));
            m.insert("vertexCount".to_string(), json!(b.polygon.len()));
            m.insert("vertices".to_string(), json!(verts));
            if !is_white(b.color) {
                m.insert("color".to_string(), json!(color_to_hex(b.color)));
            }
            Value::Object(m)
        }
        Attachment::Point(pt) => {
            let mut m = Map::new();
            m.insert("type".to_string(), json!("point"));
            if pt.x.abs() > 1e-4 { m.insert("x".to_string(), json!(round4(pt.x))); }
            if pt.y.abs() > 1e-4 { m.insert("y".to_string(), json!(round4(pt.y))); }
            if pt.rotation.abs() > 1e-4 { m.insert("rotation".to_string(), json!(round4(pt.rotation))); }
            if !is_white(pt.color) {
                m.insert("color".to_string(), json!(color_to_hex(pt.color)));
            }
            Value::Object(m)
        }
        Attachment::Particle(ptl) => {
            // 第三方骨骼格式不含内置粒子，降级导出为发射器原点挂点以便外部引擎挂接特效
            let mut m = Map::new();
            m.insert("type".to_string(), json!("point"));
            if ptl.x.abs() > 1e-4 { m.insert("x".to_string(), json!(round4(ptl.x))); }
            if ptl.y.abs() > 1e-4 { m.insert("y".to_string(), json!(round4(ptl.y))); }
            if ptl.rotation.abs() > 1e-4 { m.insert("rotation".to_string(), json!(round4(ptl.rotation))); }
            Value::Object(m)
        }
        Attachment::Trail(tr) => {
            // 外部骨骼格式不含内置刀光，降级导出为刀柄挂点以便外部引擎挂接刀光
            let mut m = Map::new();
            m.insert("type".to_string(), json!("point"));
            if tr.tip_a.x.abs() > 1e-4 { m.insert("x".to_string(), json!(round4(tr.tip_a.x))); }
            if tr.tip_a.y.abs() > 1e-4 { m.insert("y".to_string(), json!(round4(tr.tip_a.y))); }
            Value::Object(m)
        }
        Attachment::Path(p) => {
            let (vc, verts) = if p.is_bezier {
                (p.points.len(), encode_weighted_vertices(&p.points, &p.weights))
            } else {
                // 折线锚点展开为 [inHandle, anchor, outHandle] 三元组
                let mut flat = Vec::with_capacity(p.points.len() * 6);
                for pt in &p.points {
                    for _ in 0..3 {
                        flat.push(round4(pt.x));
                        flat.push(round4(pt.y));
                    }
                }
                (p.points.len() * 3, flat)
            };
            json!({
                "type": "path",
                "closed": p.closed,
                "vertexCount": vc,
                "vertices": verts
            })
        }
    }
}

fn encode_animation(skeleton: &SkeletonData, anim: &Animation) -> Value {
    let mut anim_obj = Map::new();

    // 骨骼轨道
    let mut bones_map = Map::new();
    for track in &anim.bone_tracks {
        let Some(bone) = skeleton.bones.get(track.bone_index) else {
            continue;
        };
        let mut bm = Map::new();
        if !track.translate.is_empty() {
            let arr: Vec<Value> = track
                .translate
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    if k.x.abs() > 1e-4 {
                        obj.insert("x".to_string(), json!(round4(k.x)));
                    }
                    if k.y.abs() > 1e-4 {
                        obj.insert("y".to_string(), json!(round4(k.y)));
                    }
                    if let Some(n) = track.translate.get(i + 1) {
                        insert_v4_curve_vec2(&mut obj, k.curve, k.time, k.x, k.y, n.time, n.x, n.y);
                    }
                    Value::Object(obj)
                })
                .collect();
            bm.insert("translate".to_string(), Value::Array(arr));
        }
        if !track.rotate.is_empty() {
            let arr: Vec<Value> = track
                .rotate
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    if k.value.abs() > 1e-4 {
                        obj.insert("value".to_string(), json!(round4(k.value)));
                    }
                    if let Some(n) = track.rotate.get(i + 1) {
                        insert_v4_curve_1d(&mut obj, k.curve, k.time, k.value, n.time, n.value);
                    }
                    Value::Object(obj)
                })
                .collect();
            bm.insert("rotate".to_string(), Value::Array(arr));
        }
        if !track.scale.is_empty() {
            let arr: Vec<Value> = track
                .scale
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    if (k.x - 1.0).abs() > 1e-4 {
                        obj.insert("x".to_string(), json!(round4(k.x)));
                    }
                    if (k.y - 1.0).abs() > 1e-4 {
                        obj.insert("y".to_string(), json!(round4(k.y)));
                    }
                    if let Some(n) = track.scale.get(i + 1) {
                        insert_v4_curve_vec2(&mut obj, k.curve, k.time, k.x, k.y, n.time, n.x, n.y);
                    }
                    Value::Object(obj)
                })
                .collect();
            bm.insert("scale".to_string(), Value::Array(arr));
        }
        if !track.shear.is_empty() {
            let arr: Vec<Value> = track
                .shear
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    if k.x.abs() > 1e-4 {
                        obj.insert("x".to_string(), json!(round4(k.x)));
                    }
                    if k.y.abs() > 1e-4 {
                        obj.insert("y".to_string(), json!(round4(k.y)));
                    }
                    if let Some(n) = track.shear.get(i + 1) {
                        insert_v4_curve_vec2(&mut obj, k.curve, k.time, k.x, k.y, n.time, n.x, n.y);
                    }
                    Value::Object(obj)
                })
                .collect();
            bm.insert("shear".to_string(), Value::Array(arr));
        }
        let encode_1d_track = |keys: &[seric_core::KeyframeF32], default_val: f32| -> Value {
            let arr: Vec<Value> = keys
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    if (k.value - default_val).abs() > 1e-4 {
                        obj.insert("value".to_string(), json!(round4(k.value)));
                    }
                    if let Some(n) = keys.get(i + 1) {
                        insert_v4_curve_1d(&mut obj, k.curve, k.time, k.value, n.time, n.value);
                    }
                    Value::Object(obj)
                })
                .collect();
            Value::Array(arr)
        };
        if !track.translate_x.is_empty() {
            bm.insert("translatex".to_string(), encode_1d_track(&track.translate_x, 0.0));
        }
        if !track.translate_y.is_empty() {
            bm.insert("translatey".to_string(), encode_1d_track(&track.translate_y, 0.0));
        }
        if !track.scale_x.is_empty() {
            bm.insert("scalex".to_string(), encode_1d_track(&track.scale_x, 1.0));
        }
        if !track.scale_y.is_empty() {
            bm.insert("scaley".to_string(), encode_1d_track(&track.scale_y, 1.0));
        }
        if !track.shear_x.is_empty() {
            bm.insert("shearx".to_string(), encode_1d_track(&track.shear_x, 0.0));
        }
        if !track.shear_y.is_empty() {
            bm.insert("sheary".to_string(), encode_1d_track(&track.shear_y, 0.0));
        }
        if !bm.is_empty() {
            bones_map.insert(bone.name.clone(), Value::Object(bm));
        }
    }
    if !bones_map.is_empty() {
        anim_obj.insert("bones".to_string(), Value::Object(bones_map));
    }

    // 插槽颜色与显隐轨道
    let mut slots_map = Map::new();
    for track in &anim.slot_tracks {
        let Some(slot) = skeleton.slots.get(track.slot_index) else {
            continue;
        };
        let mut sm = Map::new();
        if !track.dark_color.is_empty() {
            let mut times: BTreeMap<i64, f32> = BTreeMap::new();
            for k in track.color.iter().chain(track.dark_color.iter()) {
                times.insert((k.time * 10000.0).round() as i64, k.time);
            }
            let arr: Vec<Value> = times
                .into_values()
                .map(|t| {
                    let light = seric_core::curve::sample_color(&track.color, t).unwrap_or(slot.color);
                    let dark = seric_core::curve::sample_color(&track.dark_color, t).unwrap_or(slot.dark_color);
                    let curve = track
                        .color
                        .iter()
                        .chain(track.dark_color.iter())
                        .find(|k| (k.time - t).abs() < 1e-4)
                        .map(|k| k.curve)
                        .unwrap_or(Curve::Linear);
                    let mut obj = Map::new();
                    if t > 0.0 {
                        obj.insert("time".to_string(), json!(round4(t)));
                    }
                    obj.insert("light".to_string(), json!(color_to_hex(light)));
                    obj.insert("dark".to_string(), json!(color_to_rgb_hex(dark)));
                    if curve == Curve::Step {
                        obj.insert("curve".to_string(), json!("stepped"));
                    }
                    Value::Object(obj)
                })
                .collect();
            sm.insert("rgba2".to_string(), Value::Array(arr));
        } else if !track.color.is_empty() {
            let arr: Vec<Value> = track
                .color
                .iter()
                .enumerate().map(|(index,k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    obj.insert("color".to_string(), json!(color_to_hex(k.color)));
                    if let Some(n) = track.color.get(index+1) {
                        let (a,b) = (k.color,n.color);
                        insert_channel_curves(&mut obj,k.curve,k.time,n.time,[(a.r,b.r),(a.g,b.g),(a.b,b.b),(a.a,b.a)]);
                    }
                    Value::Object(obj)
                })
                .collect();
            sm.insert("rgba".to_string(), Value::Array(arr));
        }
        if !track.attachment.is_empty() {
            let arr: Vec<Value> = track
                .attachment
                .iter()
                .map(|k| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    match &k.name {
                        Some(n) => obj.insert("name".to_string(), json!(n)),
                        None => obj.insert("name".to_string(), Value::Null),
                    };
                    Value::Object(obj)
                })
                .collect();
            sm.insert("attachment".to_string(), Value::Array(arr));
        } else if !track.visible.is_empty() {
            let att_name = slot.attachment.as_ref().map(|a| a.name());
            let arr: Vec<Value> = track
                .visible
                .iter()
                .map(|k| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    if k.visible
                        && let Some(n) = att_name
                    {
                        obj.insert("name".to_string(), json!(n));
                    } else {
                        obj.insert("name".to_string(), Value::Null);
                    }
                    Value::Object(obj)
                })
                .collect();
            sm.insert("attachment".to_string(), Value::Array(arr));
        }
        if !sm.is_empty() {
            slots_map.insert(slot.name.clone(), Value::Object(sm));
        }
    }
    if !slots_map.is_empty() {
        anim_obj.insert("slots".to_string(), Value::Object(slots_map));
    }

    // IK 约束动画轨道
    if !anim.ik_tracks.is_empty() {
        let mut ik_map = Map::new();
        for ik_t in &anim.ik_tracks {
            let Some(Constraint::Ik(ik)) = skeleton.constraints.get(ik_t.constraint_index) else {
                continue;
            };
            let arr: Vec<Value> = ik_t
                .keys
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    obj.insert("mix".to_string(), json!(round4(k.mix)));
                    if k.softness.abs() > 1e-4 {
                        obj.insert("softness".to_string(), json!(round4(k.softness)));
                    }
                    if !k.bend_positive {
                        obj.insert("bendPositive".to_string(), json!(false));
                    }
                    if k.compress {
                        obj.insert("compress".to_string(), json!(true));
                    }
                    if k.stretch {
                        obj.insert("stretch".to_string(), json!(true));
                    }
                    if let Some(n) = ik_t.keys.get(i + 1) {
                        insert_channel_curves(&mut obj, k.curve, k.time, n.time, [(k.mix,n.mix),(k.softness,n.softness)]);
                    }
                    Value::Object(obj)
                })
                .collect();
            ik_map.insert(ik.name.clone(), Value::Array(arr));
        }
        if !ik_map.is_empty() {
            anim_obj.insert("ik".to_string(), Value::Object(ik_map));
        }
    }

    // Transform 约束动画轨道
    if !anim.transform_tracks.is_empty() {
        let mut tc_map = Map::new();
        for tc_t in &anim.transform_tracks {
            let Some(Constraint::Transform(tc)) = skeleton.constraints.get(tc_t.constraint_index) else {
                continue;
            };
            let arr: Vec<Value> = tc_t
                .keys
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    obj.insert("mixRotate".to_string(), json!(round4(k.rotate_mix)));
                    obj.insert("mixX".to_string(), json!(round4(k.translate_mix)));
                    obj.insert("mixScaleX".to_string(), json!(round4(k.scale_mix)));
                    obj.insert("mixScaleY".to_string(), json!(round4(k.scale_mix)));
                    obj.insert("mixShearY".to_string(), json!(round4(k.shear_mix)));
                    if let Some(n) = tc_t.keys.get(i + 1) {
                        insert_channel_curves(&mut obj, k.curve, k.time, n.time, [
                            (k.rotate_mix,n.rotate_mix),(k.translate_mix,n.translate_mix),(k.translate_mix,n.translate_mix),
                            (k.scale_mix,n.scale_mix),(k.scale_mix,n.scale_mix),(k.shear_mix,n.shear_mix),
                        ]);
                    }
                    Value::Object(obj)
                })
                .collect();
            tc_map.insert(tc.name.clone(), Value::Array(arr));
        }
        if !tc_map.is_empty() {
            anim_obj.insert("transform".to_string(), Value::Object(tc_map));
        }
    }

    // Path 约束动画轨道
    if !anim.path_tracks.is_empty() {
        let mut pc_map = Map::new();
        for pc_t in &anim.path_tracks {
            let Some(Constraint::Path(pc)) = skeleton.constraints.get(pc_t.constraint_index) else {
                continue;
            };
            let mut pm = Map::new();
            if !pc_t.position.is_empty() {
                let arr: Vec<Value> = pc_t
                    .position
                    .iter()
                    .enumerate()
                    .map(|(i, k)| {
                        let mut obj = Map::new();
                        if k.time > 0.0 {
                            obj.insert("time".to_string(), json!(k.time));
                        }
                        obj.insert("value".to_string(), json!(round4(k.value)));
                        if let Some(n) = pc_t.position.get(i + 1) {
                            insert_v4_curve_1d(&mut obj, k.curve, k.time, k.value, n.time, n.value);
                        }
                        Value::Object(obj)
                    })
                    .collect();
                pm.insert("position".to_string(), Value::Array(arr));
            }
            if !pc_t.spacing.is_empty() {
                let arr: Vec<Value> = pc_t
                    .spacing
                    .iter()
                    .enumerate()
                    .map(|(i, k)| {
                        let mut obj = Map::new();
                        if k.time > 0.0 {
                            obj.insert("time".to_string(), json!(k.time));
                        }
                        obj.insert("value".to_string(), json!(round4(k.value)));
                        if let Some(n) = pc_t.spacing.get(i + 1) {
                            insert_v4_curve_1d(&mut obj, k.curve, k.time, k.value, n.time, n.value);
                        }
                        Value::Object(obj)
                    })
                    .collect();
                pm.insert("spacing".to_string(), Value::Array(arr));
            }
            if !pc_t.mix.is_empty() {
                let arr: Vec<Value> = pc_t
                    .mix
                    .iter()
                    .enumerate()
                    .map(|(i, k)| {
                        let mut obj = Map::new();
                        if k.time > 0.0 {
                            obj.insert("time".to_string(), json!(k.time));
                        }
                        obj.insert("mixRotate".to_string(), json!(round4(k.x)));
                        obj.insert("mixX".to_string(), json!(round4(k.y)));
                        if let Some(n) = pc_t.mix.get(i + 1) {
                            insert_v4_curve_vec2(&mut obj, k.curve, k.time, k.x, k.y, n.time, n.x, n.y);
                        }
                        Value::Object(obj)
                    })
                    .collect();
                pm.insert("mix".to_string(), Value::Array(arr));
            }
            if !pm.is_empty() {
                pc_map.insert(pc.name.clone(), Value::Object(pm));
            }
        }
        if !pc_map.is_empty() {
            anim_obj.insert("path".to_string(), Value::Object(pc_map));
        }
    }

    // Physics 物理约束动画轨道（Spine 4.2 全参数通道）
    if !anim.physics_tracks.is_empty() {
        let mut phy_map = Map::new();
        for phy_t in &anim.physics_tracks {
            let Some(Constraint::Physics(ph)) = skeleton.constraints.get(phy_t.constraint_index) else {
                continue;
            };
            if phy_t.keys.is_empty() {
                continue;
            }
            let encode_sub = |get_val: fn(&seric_core::KeyframePhysics, &seric_core::PhysicsConstraint) -> f32| -> Vec<Value> {
                let mut arr = Vec::with_capacity(phy_t.keys.len());
                for (i, k) in phy_t.keys.iter().enumerate() {
                    let v = get_val(k, ph);
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    obj.insert("value".to_string(), json!(round4(v)));
                    if let Some(n) = phy_t.keys.get(i + 1) {
                        insert_v4_curve_1d(&mut obj, k.curve, k.time, v, n.time, get_val(n, ph));
                    }
                    arr.push(Value::Object(obj));
                }
                arr
            };

            let mut pm = Map::new();
            pm.insert("mix".to_string(), Value::Array(encode_sub(|k, _| k.mix)));
            pm.insert("wind".to_string(), Value::Array(encode_sub(|k, _| k.wind)));
            pm.insert("gravity".to_string(), Value::Array(encode_sub(|k, _| k.gravity)));
            if phy_t.keys.iter().any(|k| k.inertia.is_some()) {
                pm.insert("inertia".to_string(), Value::Array(encode_sub(|k, p| k.inertia.unwrap_or(p.inertia))));
            }
            if phy_t.keys.iter().any(|k| k.strength.is_some()) {
                pm.insert("strength".to_string(), Value::Array(encode_sub(|k, p| k.strength.unwrap_or(p.strength))));
            }
            if phy_t.keys.iter().any(|k| k.damping.is_some()) {
                pm.insert("damping".to_string(), Value::Array(encode_sub(|k, p| k.damping.unwrap_or(p.damping))));
            }
            if phy_t.keys.iter().any(|k| k.mass.is_some()) {
                pm.insert("mass".to_string(), Value::Array(encode_sub(|k, p| k.mass.unwrap_or(p.mass))));
            }
            phy_map.insert(ph.name.clone(), Value::Object(pm));
        }
        if !phy_map.is_empty() {
            anim_obj.insert("physics".to_string(), Value::Object(phy_map));
        }
    }

    // FFD 变形轨道（兼容同插槽多附件独立轨道）
    if !anim.deform_tracks.is_empty() {
        let mut deform = json!({});
        for dt in &anim.deform_tracks {
            let Some(slot) = skeleton.slots.get(dt.slot_index) else {
                continue;
            };
            let att_name = match &dt.attachment_name {
                Some(n) => n.as_str(),
                None => match &slot.attachment {
                    Some(att) => att.name(),
                    None => continue,
                },
            };
            let skin_name = dt.skin_name.as_deref().unwrap_or("default");
            let skin = skeleton.skins.iter().find(|s| s.name == skin_name);
            let att_weights = super::anim_import::find_slot_deform_target(slot, att_name, skin, dt.slot_index).map(|(_, weights)| weights);
            let keys_json: Vec<Value> = dt
                .keys
                .iter()
                .enumerate().map(|(index, k)| {
                    let verts: Vec<f32> = if let Some(weights) = att_weights.filter(|w| !w.is_empty()) {
                        seric_core::deform::influence_offsets(weights, &k.offsets).flat_map(|v| [round4(v.x), round4(v.y)]).collect()
                    } else {
                        k.offsets
                            .iter()
                            .flat_map(|v| [round4(v.x), round4(v.y)])
                            .collect()
                    };
                    let mut obj = Map::new();
                    if k.time > 0.0 {
                        obj.insert("time".to_string(), json!(k.time));
                    }
                    obj.insert("vertices".to_string(), json!(verts));
                    if let Some(next) = dt.keys.get(index + 1) {
                        insert_v4_curve_1d(&mut obj, k.curve, k.time, 0.0, next.time, 1.0);
                    }
                    Value::Object(obj)
                })
                .collect();
            deform[skin_name][&slot.name][att_name] = Value::Array(keys_json);
        }
        anim_obj.insert("deform".into(), deform);
    }

    // 绘制顺序轨道
    if !anim.draw_order.is_empty() {
        let arr: Vec<Value> = anim
            .draw_order
            .iter()
            .map(|d| {
                let mut offsets = Vec::new();
                for (new_pos, &orig_idx) in d.order.iter().enumerate() {
                    if new_pos != orig_idx
                        && let Some(slot) = skeleton.slots.get(orig_idx)
                    {
                        offsets.push(json!({
                            "slot": slot.name,
                            "offset": new_pos as isize - orig_idx as isize
                        }));
                    }
                }
                json!({
                    "time": round4(d.time),
                    "offsets": offsets
                })
            })
            .collect();
        anim_obj.insert("drawOrder".to_string(), Value::Array(arr));
    }

    // 事件轨道
    if !anim.events.is_empty() {
        let arr: Vec<Value> = anim
            .events
            .iter()
            .map(|ev| {
                let mut obj = Map::new();
                if ev.time > 0.0 {
                    obj.insert("time".to_string(), json!(round4(ev.time)));
                }
                obj.insert("name".to_string(), json!(ev.name));
                if ev.int_value != 0 {
                    obj.insert("int".to_string(), json!(ev.int_value));
                }
                if ev.float_value.abs() > 1e-4 {
                    obj.insert("float".to_string(), json!(round4(ev.float_value)));
                }
                if !ev.string_value.is_empty() {
                    obj.insert("string".to_string(), json!(ev.string_value));
                }
                Value::Object(obj)
            })
            .collect();
        anim_obj.insert("events".to_string(), Value::Array(arr));
    }

    Value::Object(anim_obj)
}

//每个分量各写一组绝对贝塞尔控制点，供外部运行时独立采样。
fn insert_channel_curves<const N: usize>(obj: &mut Map<String, Value>, curve: Curve, t0: f32, t1: f32, channels: [(f32, f32); N]) {
    match curve {
        Curve::Linear => {}
        Curve::Step => { obj.insert("curve".into(), json!("stepped")); }
        Curve::Bezier {cx1, cy1, cx2, cy2} => {
            let dt = t1-t0;
            let handles: Vec<_> = channels.into_iter().flat_map(|(v0,v1)| [
                round4(t0+cx1*dt), round4(v0+cy1*(v1-v0)), round4(t0+cx2*dt), round4(v0+cy2*(v1-v0))
            ]).collect();
            obj.insert("curve".into(), json!(handles));
        }
    }
}

//写入标量通道的插值。
fn insert_v4_curve_1d(obj: &mut Map<String, Value>, curve: Curve, t0: f32, v0: f32, t1: f32, v1: f32) {
    insert_channel_curves(obj, curve, t0, t1, [(v0,v1)]);
}

//二维通道的两个控制点组共用时间参数。
#[allow(clippy::too_many_arguments)]
fn insert_v4_curve_vec2(obj: &mut Map<String, Value>, curve: Curve, t0: f32, x0: f32, y0: f32, t1: f32, x1: f32, y1: f32) {
    insert_channel_curves(obj, curve, t0, t1, [(x0,x1),(y0,y1)]);
}

fn is_white(c: Color) -> bool {
    (c.r - 1.0).abs() < 1e-3
        && (c.g - 1.0).abs() < 1e-3
        && (c.b - 1.0).abs() < 1e-3
        && (c.a - 1.0).abs() < 1e-3
}

fn color_to_hex(c: Color) -> String {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02x}{:02x}{:02x}{:02x}", f(c.r), f(c.g), f(c.b), f(c.a))
}

fn color_to_rgb_hex(c: Color) -> String {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02x}{:02x}{:02x}", f(c.r), f(c.g), f(c.b))
}

fn encode_weighted_vertices(verts: &[Vec2], weights: &[Vec<BoneWeight>]) -> Vec<f32> {
    let has_weights = weights.len() == verts.len() && weights.iter().any(|w| !w.is_empty());
    if has_weights {
        let mut flat = Vec::new();
        for bw_list in weights {
            flat.push(bw_list.len() as f32);
            for bw in bw_list {
                flat.push(bw.bone_index as f32);
                flat.push(round4(bw.local_pos.x));
                flat.push(round4(bw.local_pos.y));
                flat.push(round4(bw.weight));
            }
        }
        flat
    } else {
        verts.iter().flat_map(|v| [round4(v.x), round4(v.y)]).collect()
    }
}

fn round4(v: f32) -> f32 {
    (v * 10000.0).round() / 10000.0
}
