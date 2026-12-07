// MCP 工程查询与骨架/动画/约束编程编辑工具集

use super::{opt_f32, req_str};
use serde_json::{Value, json};
use seric_core::demo::create_demo_skeleton;
use seric_core::{
    Animation, BoneData, BonePose, BoneTrack, Constraint, Curve, EventKeyframe, IkConstraint,
    InheritMode, KeyframeF32, KeyframeVec2, PhysicsConstraint, SkeletonData, SliderConstraint,
    TransformConstraint, compile_skeleton, encode_srb, remove_bone, to_json_string,
};
use std::path::Path;

//导出及渲染使用经过工程目录或单文件解包目录解析的媒体路径。
pub fn load_project_with_paths(path: &Path) -> Result<SkeletonData, String> {
    let (mut skel, source) = super::project_file::load(path)?;
    if let Some(base) = source.asset_root.as_deref().or_else(|| source.file.parent()) {
        for media in skel.textures.iter_mut().map(|t| &mut t.path)
            .chain(skel.audio_tracks.iter_mut().map(|a| &mut a.path)) {
            if Path::new(media).is_relative() { *media = base.join(&*media).to_string_lossy().into_owned(); }
        }
    }
    Ok(skel)
}

// 输出完整工程结构摘要 JSON
pub fn inspect_skeleton_json(skel: &SkeletonData) -> Value {
    let bones: Vec<Value> = skel
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            json!({
                "index": i,
                "name": b.name,
                "parent": b.parent.and_then(|p| skel.bones.get(p).map(|pb| pb.name.as_str())),
                "length": b.length,
                "setup": {
                    "x": b.setup.x, "y": b.setup.y, "rotation": b.setup.rotation,
                    "scale_x": b.setup.scale_x, "scale_y": b.setup.scale_y,
                    "shear_x": b.setup.shear_x, "shear_y": b.setup.shear_y
                }
            })
        })
        .collect();
    let slots: Vec<Value> = skel
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            json!({
                "index": i,
                "name": s.name,
                "bone": skel.bones.get(s.bone_index).map(|b| b.name.as_str()).unwrap_or(""),
                "visible": s.visible,
                "attachment": s.attachment.as_ref().map(|a| a.name())
            })
        })
        .collect();
    let animations: Vec<Value> = skel
        .animations
        .iter()
        .enumerate()
        .map(|(i, a)| {
            json!({
                "index": i, "name": a.name, "duration": a.duration,
                "bone_tracks": a.bone_tracks.len(), "slot_tracks": a.slot_tracks.len(),
                "deform_tracks": a.deform_tracks.len(), "ik_tracks": a.ik_tracks.len(),
                "events": a.events.len()
            })
        })
        .collect();
    let constraints: Vec<Value> = skel
        .constraints
        .iter()
        .map(|c| {
            let kind = match c {
                Constraint::Ik(_) => "ik",
                Constraint::Transform(_) => "transform",
                Constraint::Path(_) => "path",
                Constraint::Physics(_) => "physics",
                Constraint::Slider(_) => "slider",
            };
            json!({ "name": c.name(), "kind": kind })
        })
        .collect();

    json!({
        "name": skel.name,
        "counts": {
            "bones": skel.bones.len(), "slots": skel.slots.len(), "skins": skel.skins.len(),
            "constraints": skel.constraints.len(), "animations": skel.animations.len(),
            "textures": skel.textures.len()
        },
        "bones": bones,
        "slots": slots,
        "skins": skel.skins.iter().map(|s| &s.name).collect::<Vec<_>>(),
        "constraints": constraints,
        "animations": animations,
        "textures": skel.textures
    })
}

pub fn tool_list_projects(args: &Value) -> Result<Value, String> {
    let root = Path::new(args.get("root_dir").and_then(Value::as_str).unwrap_or("samples"));
    let rd = std::fs::read_dir(root)
        .map_err(|e| format!("读取扫描根目录 '{}' 失败: {e}", root.display()))?;
    let mut found = Vec::new();
    collect_projects_from_entries(rd, 2, &mut found);
    Ok(json!({ "root": root.display().to_string(), "projects": found }))
}

fn collect_projects_from_entries(rd: std::fs::ReadDir, depth: usize, out: &mut Vec<Value>) {
    for entry in rd.flatten() {
        let p = entry.path();
        if seric_pipeline::project_package::is_work_directory(&p) { continue; }
        if p.is_dir() && p.join("project.seric").is_file() {
            out.push(json!({
                "name": p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                "path": p.display().to_string(),
                "kind": "package"
            }));
        } else if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("seric") {
            out.push(json!({
                "name": p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                "path": p.display().to_string(),
                "kind": "file"
            }));
        } else if p.is_dir() && depth > 0
            && let Ok(sub_rd) = std::fs::read_dir(&p)
        {
            collect_projects_from_entries(sub_rd, depth - 1, out);
        }
    }
}

pub fn tool_inspect_project(args: &Value) -> Result<Value, String> {
    let skel = load_project_with_paths(Path::new(req_str(args, "project_path")?))?;
    Ok(inspect_skeleton_json(&skel))
}

pub fn tool_create_project(args: &Value) -> Result<Value, String> {
    let out_str = req_str(args, "output_path")?;
    let out_path = Path::new(out_str);
    let template = args.get("template").and_then(Value::as_str).unwrap_or("blank");
    let mut skel = if template == "demo" {
        create_demo_skeleton()
    } else {
        SkeletonData {
            name: args.get("name").and_then(Value::as_str).unwrap_or("new_skeleton").to_string(),
            bones: vec![BoneData {
                name: "root".to_string(),
                parent: None,
                length: 40.0,
                inherit: InheritMode::Normal,
                setup: BonePose::default(),
                control: None,
            }],
            slots: Vec::new(),
            animations: vec![Animation {
                name: "idle".to_string(),
                duration: 1.0,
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
            textures: Vec::new(),
            draw_order_groups: Vec::new(),
            hierarchy_groups: Vec::new(),
            control_pins: Vec::new(),
            audio_tracks: Vec::new(),
            update_order: vec![0],
            topology_revision: 0,
        }
    };
    if let Some(n) = args.get("name").and_then(Value::as_str) {
        skel.name = n.to_string();
    }
    compile_skeleton(&mut skel)?;

    if out_str.ends_with(".sericproj") || out_path.is_dir() {
        seric_pipeline::project_package::publish(out_path, |dir| {
            std::fs::create_dir(dir.join("assets")).and_then(|()| std::fs::create_dir(dir.join("runtime")))
                .map_err(|e| format!("创建工程目录失败：{e}"))?;
            seric_pipeline::write_file_atomic(dir.join("project.seric"), to_json_string(&skel)?)
                .map_err(|e| format!("写入 project.seric 失败：{e}"))?;
            seric_pipeline::write_file_atomic(dir.join("runtime/skeleton.srb"), encode_srb(&skel)?)
                .map_err(|e| format!("写入 skeleton.srb 失败：{e}"))
        })?;
    } else {
        if let Some(p) = out_path.parent() && !p.as_os_str().is_empty() {
            std::fs::create_dir_all(p).map_err(|e| format!("创建目录失败: {e}"))?;
        }
        seric_pipeline::write_file_atomic(out_path, to_json_string(&skel)?)
            .map_err(|e| format!("写入工程失败: {e}"))?;
    }
    Ok(json!({ "status": "ok", "output_path": out_str, "name": skel.name, "bones": skel.bones.len() }))
}

pub fn tool_edit_bone(args: &Value) -> Result<Value, String> {
    let path = Path::new(req_str(args, "project_path")?);
    let action = req_str(args, "action")?;
    let name = req_str(args, "name")?;
    let (mut skel, original) = super::project_file::load(path)?;

    match action {
        "add" => {
            let parent_idx = match args.get("parent").and_then(Value::as_str) {
                Some(parent_name) => skel
                    .bones
                    .iter()
                    .position(|b| b.name == parent_name)
                    .ok_or_else(|| format!("未找到父骨骼: {parent_name}"))?,
                None => 0,
            };
            skel.bones.push(BoneData {
                name: name.to_string(),
                parent: Some(parent_idx),
                length: opt_f32(args, "length").unwrap_or(40.0),
                inherit: InheritMode::Normal,
                setup: BonePose {
                    x: opt_f32(args, "x").unwrap_or(0.0),
                    y: opt_f32(args, "y").unwrap_or(0.0),
                    rotation: opt_f32(args, "rotation").unwrap_or(0.0),
                    scale_x: opt_f32(args, "scale_x").unwrap_or(1.0),
                    scale_y: opt_f32(args, "scale_y").unwrap_or(1.0),
                    shear_x: opt_f32(args, "shear_x").unwrap_or(0.0),
                    shear_y: opt_f32(args, "shear_y").unwrap_or(0.0),
                },
                control: None,
            });
        }
        "update" => {
            let bone = skel.bones.iter_mut().find(|b| b.name == name)
                .ok_or_else(|| format!("未找到骨骼 '{name}'"))?;
            if let Some(v) = opt_f32(args, "length") { bone.length = v; }
            if let Some(v) = opt_f32(args, "x") { bone.setup.x = v; }
            if let Some(v) = opt_f32(args, "y") { bone.setup.y = v; }
            if let Some(v) = opt_f32(args, "rotation") { bone.setup.rotation = v; }
            if let Some(v) = opt_f32(args, "scale_x") { bone.setup.scale_x = v; }
            if let Some(v) = opt_f32(args, "scale_y") { bone.setup.scale_y = v; }
            if let Some(v) = opt_f32(args, "shear_x") { bone.setup.shear_x = v; }
            if let Some(v) = opt_f32(args, "shear_y") { bone.setup.shear_y = v; }
        }
        "delete" => {
            let idx = skel.bones.iter().position(|b| b.name == name)
                .ok_or_else(|| format!("未找到骨骼 '{name}'"))?;
            remove_bone(&mut skel, idx)?;
        }
        other => return Err(format!("未知骨骼操作: '{other}'")),
    }

    original.save(&mut skel)?;
    Ok(json!({ "status": "ok", "action": action, "bone": name, "bone_count": skel.bones.len() }))
}

pub fn tool_edit_animation(args: &Value) -> Result<Value, String> {
    let path = Path::new(req_str(args, "project_path")?);
    let anim_name = req_str(args, "animation")?;
    let action = args.get("action").and_then(Value::as_str).unwrap_or("upsert_keys");
    let (mut skel, original) = super::project_file::load(path)?;

    if action == "delete" {
        let before = skel.animations.len();
        skel.animations.retain(|a| a.name != anim_name);
        if skel.animations.len() == before {
            return Err(format!("未找到动画 '{anim_name}'"));
        }
        original.save(&mut skel)?;
        return Ok(json!({ "status": "ok", "deleted": anim_name }));
    }

    let anim_idx = match skel.animations.iter().position(|a| a.name == anim_name) {
        Some(i) => i,
        None => {
            skel.animations.push(Animation {
                name: anim_name.to_string(),
                duration: 1.0,
                bone_tracks: Vec::new(),
                slot_tracks: Vec::new(),
                deform_tracks: Vec::new(),
                ik_tracks: Vec::new(),
                transform_tracks: Vec::new(),
                path_tracks: Vec::new(),
                physics_tracks: Vec::new(),
                draw_order: Vec::new(),
                events: Vec::new(),
            });
            skel.animations.len() - 1
        }
    };

    if action == "upsert_keys" {
        if let Some(bone_name) = args.get("bone").and_then(Value::as_str) {
            let bone_index = skel.bones.iter().position(|b| b.name == bone_name)
                .ok_or_else(|| format!("未找到骨骼 '{bone_name}'"))?;
            let anim = &mut skel.animations[anim_idx];
            let track_pos = match anim.bone_tracks.iter().position(|t| t.bone_index == bone_index) {
                Some(i) => i,
                None => {
                    anim.bone_tracks.push(BoneTrack { bone_index, ..Default::default() });
                    anim.bone_tracks.len() - 1
                }
            };
            let track = &mut anim.bone_tracks[track_pos];

            if let Some(arr) = args.get("translate").and_then(Value::as_array) {
                for item in arr {
                    let t = opt_f32(item, "time").unwrap_or(0.0);
                    anim.duration = anim.duration.max(t);
                    track.translate.retain(|k| (k.time - t).abs() > 0.005);
                    track.translate.push(KeyframeVec2 {
                        time: t,
                        x: opt_f32(item, "x").unwrap_or(0.0),
                        y: opt_f32(item, "y").unwrap_or(0.0),
                        curve: parse_curve_arg(item.get("curve")),
                    });
                }
                track.translate.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            if let Some(arr) = args.get("rotate").and_then(Value::as_array) {
                for item in arr {
                    let t = opt_f32(item, "time").unwrap_or(0.0);
                    anim.duration = anim.duration.max(t);
                    track.rotate.retain(|k| (k.time - t).abs() > 0.005);
                    track.rotate.push(KeyframeF32 {
                        time: t,
                        value: opt_f32(item, "value").unwrap_or(0.0),
                        curve: parse_curve_arg(item.get("curve")),
                    });
                }
                track.rotate.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            if let Some(arr) = args.get("scale").and_then(Value::as_array) {
                for item in arr {
                    let t = opt_f32(item, "time").unwrap_or(0.0);
                    anim.duration = anim.duration.max(t);
                    track.scale.retain(|k| (k.time - t).abs() > 0.005);
                    track.scale.push(KeyframeVec2 {
                        time: t,
                        x: opt_f32(item, "x").unwrap_or(1.0),
                        y: opt_f32(item, "y").unwrap_or(1.0),
                        curve: parse_curve_arg(item.get("curve")),
                    });
                }
                track.scale.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
        }
        if let Some(evs) = args.get("events").and_then(Value::as_array) {
            let anim = &mut skel.animations[anim_idx];
            for item in evs {
                let t = opt_f32(item, "time").unwrap_or(0.0);
                anim.duration = anim.duration.max(t);
                anim.events.push(EventKeyframe {
                    time: t,
                    name: item.get("name").and_then(Value::as_str).unwrap_or("event").to_string(),
                    int_value: item.get("int").and_then(Value::as_i64).unwrap_or(0) as i32,
                    float_value: opt_f32(item, "float").unwrap_or(0.0),
                    string_value: item.get("string").and_then(Value::as_str).unwrap_or("").to_string(),
                });
            }
            anim.events.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }

    let dur = skel.animations[anim_idx].duration;
    original.save(&mut skel)?;
    Ok(json!({ "status": "ok", "animation": anim_name, "duration": dur }))
}

pub fn tool_add_constraint(args: &Value) -> Result<Value, String> {
    let path = Path::new(req_str(args, "project_path")?);
    let kind = req_str(args, "kind")?;
    let name = req_str(args, "name")?.to_string();
    let (mut skel, original) = super::project_file::load(path)?;

    let find_bone = |bname: &str| {
        skel.bones
            .iter()
            .position(|b| b.name == bname)
            .ok_or_else(|| format!("未找到骨骼: {bname}"))
    };
    let bone_list: Vec<usize> = match args.get("bones").and_then(Value::as_array) {
        Some(arr) => arr
            .iter()
            .map(|v| {
                let bname = v
                    .as_str()
                    .ok_or_else(|| "bones 数组元素必须为骨骼名称字符串".to_string())?;
                find_bone(bname)
            })
            .collect::<Result<Vec<usize>, String>>()?,
        None => Vec::new(),
    };

    let constraint = match kind {
        "ik" => {
            let target_bone = find_bone(req_str(args, "target_bone")?)?;
            if bone_list.is_empty() {
                return Err("IK 约束需要至少 1 个受控骨骼 (bones)".to_string());
            }
            Constraint::Ik(IkConstraint {
                name, bones: bone_list, target_bone,
                mix: opt_f32(args, "mix").unwrap_or(1.0),
                bend_positive: args.get("bend_positive").and_then(Value::as_bool).unwrap_or(true),
                softness: opt_f32(args, "softness").unwrap_or(0.0),
                compress: args.get("compress").and_then(Value::as_bool).unwrap_or(false),
                stretch: args.get("stretch").and_then(Value::as_bool).unwrap_or(false),
                uniform: args.get("uniform").and_then(Value::as_bool).unwrap_or(false),
                enabled: true,
            })
        }
        "transform" => {
            let source_bone = find_bone(req_str(args, "target_bone")?)?;
            Constraint::Transform(TransformConstraint {
                name, source_bone, target_bones: bone_list,
                translate_mix: opt_f32(args, "mix").unwrap_or(1.0),
                rotate_mix: opt_f32(args, "mix").unwrap_or(1.0),
                scale_mix: 0.0,
                shear_mix: 0.0,
                translate_x_to_rotate: 0.0,
                offset_rotation: 0.0,
                offset_x: 0.0,
                offset_y: 0.0,
                offset_scale_x: 0.0,
                offset_scale_y: 0.0,
                offset_shear_y: 0.0,
                local: args.get("local").and_then(Value::as_bool).unwrap_or(true),
                relative: args.get("relative").and_then(Value::as_bool).unwrap_or(true),
            })
        }
        "physics" => {
            let bone_index = *bone_list.first().ok_or_else(|| "Physics 约束需要指定 bones[0]".to_string())?;
            let mut phy = PhysicsConstraint::new_default(name, bone_index);
            phy.inertia = opt_f32(args, "inertia").unwrap_or(1.0);
            phy.strength = opt_f32(args, "strength").unwrap_or(60.0);
            phy.damping = opt_f32(args, "damping").unwrap_or(0.85);
            phy.gravity = opt_f32(args, "gravity").unwrap_or(1.0);
            phy.wind = opt_f32(args, "wind").unwrap_or(0.0);
            phy.rotate_mix = opt_f32(args, "mix").unwrap_or(1.0);
            phy.translate_mix = opt_f32(args, "translate_mix").unwrap_or(0.15);
            Constraint::Physics(phy)
        }
        "slider" => {
            let anim_name = req_str(args, "animation")?;
            let animation_index = skel.animations.iter().position(|a| a.name == anim_name)
                .ok_or_else(|| format!("未找到动画 '{anim_name}'"))?;
            Constraint::Slider(SliderConstraint {
                name, animation_index, value: 0.5,
                mix: opt_f32(args, "mix").unwrap_or(1.0),
                driver_bone: None, driver_min_x: 0.0, driver_max_x: 100.0,
                driver_source: seric_core::DriverSource::Manual,
                drive_properties_only: false,
                targets: Vec::new(),
            })
        }
        other => return Err(format!("不支持的约束类型: '{other}'")),
    };

    skel.constraints.push(constraint);
    original.save(&mut skel)?;
    Ok(json!({ "status": "ok", "constraint_count": skel.constraints.len() }))
}

fn parse_curve_arg(v: Option<&Value>) -> Curve {
    let Some(val) = v else { return Curve::Linear };
    if let Some(s) = val.as_str() {
        return match s {
            "step" | "stepped" => Curve::Step,
            "ease_in_out" => Curve::EASE_IN_OUT,
            "ease_out" => Curve::EASE_OUT,
            "overshoot" => Curve::OVERSHOOT,
            _ => Curve::Linear,
        };
    }
    if let Some(arr) = val.as_array() && arr.len() >= 4 {
        return Curve::Bezier {
            cx1: arr[0].as_f64().unwrap_or(0.0) as f32,
            cy1: arr[1].as_f64().unwrap_or(0.0) as f32,
            cx2: arr[2].as_f64().unwrap_or(1.0) as f32,
            cy2: arr[3].as_f64().unwrap_or(1.0) as f32,
        };
    }
    Curve::Linear
}
