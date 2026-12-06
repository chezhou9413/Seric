//按 Spine 4.3 的公开数据结构交换约束、区域链接和附件时间轴。

use super::anim_import::json_f32;
use serde_json::{Map, Value, json};
use seric_core::{Constraint, DriverSource, SkeletonData};

const TYPES: [&str; 5] = ["ik", "transform", "path", "physics", "slider"];

//移动一个已存在的 JSON 字段。
fn rename(map: &mut Map<String, Value>, from: &str, to: &str) {
    if let Some(value) = map.remove(from) {
        map.insert(to.into(), value);
    }
}

//写入标准的有序约束表，沿用编辑器运行时的执行顺序。
pub(super) fn prepare_export(
    root: &mut Map<String, Value>,
    skeleton: &SkeletonData,
) -> Result<(), String> {
    let mut constraints = Vec::new();
    for kind in TYPES {
        if let Some(Value::Array(entries)) = root.remove(kind) {
            for mut entry in entries {
                let map = entry.as_object_mut().ok_or("约束定义无效")?;
                let index = map
                    .remove("order")
                    .and_then(|n| n.as_u64())
                    .ok_or("约束缺少顺序")? as usize;
                map.insert("type".into(), json!(kind));
                if skeleton
                    .skins
                    .iter()
                    .any(|s| s.constraints.contains(&index))
                {
                    map.insert("skin".into(), json!(true));
                }
                match kind {
                    "transform" => {
                        rename(map, "target", "source");
                        let local = map.remove("local").unwrap_or(json!(false));
                        map.insert("localSource".into(), local.clone());
                        map.insert("localTarget".into(), local);
                        rename(map, "relative", "additive");
                        let mut props = Map::new();
                        for channel in ["rotate", "x", "y", "scaleX", "scaleY", "shearY"] {
                            props.insert(channel.into(), json!({"to":{(channel):{}}}));
                        }
                        if let Some(Constraint::Transform(c)) = skeleton.constraints.get(index)
                            && c.translate_x_to_rotate != 0.0
                        {
                            props["x"]["to"]["rotate"] = json!({"scale":c.translate_x_to_rotate});
                        }
                        map.insert("properties".into(), Value::Object(props));
                    }
                    "path" => rename(map, "target", "slot"),
                    "physics" => {
                        if let Some(step) = map
                            .remove("step")
                            .and_then(|n| n.as_f64())
                            .filter(|v| *v > 0.0)
                        {
                            map.insert("fps".into(), json!(1.0 / step));
                        }
                    }
                    "slider" => {
                        let Some(Constraint::Slider(c)) = skeleton.constraints.get(index) else {
                            return Err("滑块索引无效".into());
                        };
                        let duration = if c.drive_properties_only {
                            1.0
                        } else {
                            skeleton
                                .animations
                                .get(c.animation_index)
                                .map_or(1.0, |a| a.duration.max(0.001))
                        };
                        if c.drive_properties_only || !c.targets.is_empty() {
                            encode_driver_animation(root, skeleton, c, map)?;
                        }
                        map.remove("value");
                        map.remove("min");
                        map.remove("max");
                        if c.driver_bone.is_some() && c.driver_source != DriverSource::Manual {
                            let span = c.driver_max_x - c.driver_min_x;
                            if span.abs() < 1e-6 {
                                return Err(format!("滑块「{}」的驱动范围为零", c.name));
                            }
                            map.insert(
                                "property".into(),
                                json!(match c.driver_source {
                                    DriverSource::BoneX | DriverSource::Manual => "x",
                                    DriverSource::BoneY => "y",
                                    DriverSource::BoneRotation => "rotate",
                                    DriverSource::BoneScaleX => "scaleX",
                                    DriverSource::BoneScaleY => "scaleY",
                                }),
                            );
                            map.insert("local".into(), json!(true));
                            map.insert("from".into(), json!(c.driver_min_x));
                            map.insert("scale".into(), json!(duration / span));
                            map.insert("max".into(), json!(duration));
                        } else {
                            map.remove("bone");
                            map.insert("time".into(), json!(c.value * duration));
                        }
                    }
                    _ => {}
                }
                constraints.push((index, entry));
            }
        }
    }
    constraints.sort_by_key(|(i, _)| *i);
    root.insert(
        "constraints".into(),
        Value::Array(constraints.into_iter().map(|(_, c)| c).collect()),
    );
    if let Some(bones) = root.get_mut("bones").and_then(Value::as_array_mut) {
        for (index, bone) in bones.iter_mut().enumerate() {
            if let Some(map) = bone.as_object_mut() {
                rename(map, "transform", "inherit");
                if skeleton.skins.iter().any(|s| s.bones.contains(&index)) {
                    map.insert("skin".into(), json!(true));
                }
            }
        }
    }
    if let Some(skins) = root.get_mut("skins").and_then(Value::as_array_mut) {
        for skin in skins {
            if let Some(slots) = skin.get_mut("attachments").and_then(Value::as_object_mut) {
                for slot in slots.values_mut().filter_map(Value::as_object_mut) {
                    for map in slot.values_mut().filter_map(Value::as_object_mut) {
                        rename(map, "parent", "source");
                        rename(map, "inverted", "inverse");
                    }
                }
            }
        }
    }
    Ok(())
}

//将带有类型的约束整理成共用导入器可读取的分组，并保留跨类型排序。
pub(super) fn prepare_import(root: &mut Value) -> Result<(), String> {
    let Some(groups) = root.get_mut("constraints").map(Value::take) else {
        return Ok(());
    };
    let list = groups.as_array().ok_or("Spine 4.3 constraints 应为数组")?;
    for (index, c) in list.iter().enumerate() {
        let mut m = c.as_object().cloned().ok_or("约束缺少定义")?;
        let kind = m
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if !TYPES.contains(&kind.as_str()) {
            return Err(format!("不支持的 Spine 约束类型：{kind}"));
        }
        m.insert("order".into(), json!(index));
        match kind.as_str() {
            "transform" => {
                rename(&mut m, "source", "target");
                rename(&mut m, "localSource", "local");
                rename(&mut m, "additive", "relative");
            }
            "path" => rename(&mut m, "slot", "target"),
            "slider" => {
                let from = json_f32(c, "from", 0.0);
                let max = json_f32(c, "max", 1.0);
                let scale = json_f32(c, "scale", 1.0);
                m.insert("min".into(), json!(from));
                if scale.abs() > 1e-6 {
                    m.insert("max".into(), json!(from + max / scale));
                }
            }
            _ => {}
        }
        let array = root
            .as_object_mut()
            .ok_or("Spine JSON 根节点无效")?
            .entry(kind)
            .or_insert_with(|| Value::Array(Vec::new()));
        array
            .as_array_mut()
            .ok_or("约束分组格式无效")?
            .push(Value::Object(m));
    }
    Ok(())
}

//标准的附件动画表按皮肤、插槽、附件和通道组织。
pub(super) fn export_attachment_timelines(root: &mut Map<String, Value>) {
    let Some(anims) = root.get_mut("animations").and_then(Value::as_object_mut) else {
        return;
    };
    for anim in anims.values_mut().filter_map(Value::as_object_mut) {
        let Some(mut deform) = anim.remove("deform") else {
            continue;
        };
        if let Some(skins) = deform.as_object_mut() {
            for slots in skins.values_mut().filter_map(Value::as_object_mut) {
                for attachments in slots.values_mut().filter_map(Value::as_object_mut) {
                    for keys in attachments.values_mut() {
                        *keys = json!({"deform":keys.take()});
                    }
                }
            }
        }
        anim.insert("attachments".into(), deform);
    }
}

//将属性驱动烘成专用滑块动作，其他播放器按同一输入时间采样。
fn encode_driver_animation(
    root: &mut Map<String, Value>,
    skeleton: &SkeletonData,
    slider: &seric_core::SliderConstraint,
    map: &mut Map<String, Value>,
) -> Result<(), String> {
    use seric_core::PropertyTargetKind as K;
    let animations = root
        .get_mut("animations")
        .and_then(Value::as_object_mut)
        .ok_or("缺少动作表")?;
    let mut name = format!("{}_driver", slider.name);
    while animations.contains_key(&name) {
        name.push('_');
    }
    let mut clip = if slider.drive_properties_only {
        json!({})
    } else {
        let source = skeleton
            .animations
            .get(slider.animation_index)
            .ok_or("驱动滑块缺少动作")?;
        animations
            .get(&source.name)
            .cloned()
            .unwrap_or_else(|| json!({}))
    };
    let duration = if slider.drive_properties_only {
        1.0
    } else {
        skeleton.animations[slider.animation_index]
            .duration
            .max(0.001)
    };
    let first = slider.targets.first().map(|t| t.additive).unwrap_or(false);
    if slider.targets.iter().any(|t| t.additive != first) {
        return Err(format!(
            "滑块「{}」同时使用叠加与绝对目标，请分别导出两组滑块",
            slider.name
        ));
    }
    map.insert("additive".into(), json!(first));
    for target in &slider.targets {
        let (group, object, channel, setup, is_scale) = match target.kind {
            K::BoneTranslateX
            | K::BoneTranslateY
            | K::BoneRotation
            | K::BoneScaleX
            | K::BoneScaleY
            | K::BoneShearX => {
                let b = skeleton
                    .bones
                    .get(target.target_index)
                    .ok_or("驱动目标骨骼越界")?;
                let (ch, base, is_scale) = match target.kind {
                    K::BoneTranslateX => ("translatex", b.setup.x, false),
                    K::BoneTranslateY => ("translatey", b.setup.y, false),
                    K::BoneRotation => ("rotate", b.setup.rotation, false),
                    K::BoneScaleX => ("scalex", b.setup.scale_x, true),
                    K::BoneScaleY => ("scaley", b.setup.scale_y, true),
                    _ => ("shearx", b.setup.shear_x, false),
                };
                ("bones", b.name.as_str(), ch, base, is_scale)
            }
            K::SlotAlpha => (
                "slots",
                skeleton
                    .slots
                    .get(target.target_index)
                    .ok_or("驱动目标插槽越界")?
                    .name
                    .as_str(),
                "alpha",
                0.0,
                false,
            ),
            K::PhysicsWind | K::PhysicsStrength | K::PhysicsMix | K::PathPosition => {
                let c = skeleton
                    .constraints
                    .get(target.target_index)
                    .ok_or("驱动目标约束越界")?;
                let (g, ch) = match target.kind {
                    K::PhysicsWind => ("physics", "wind"),
                    K::PhysicsStrength => ("physics", "strength"),
                    K::PhysicsMix => ("physics", "mix"),
                    _ => ("path", "position"),
                };
                (g, c.name(), ch, 0.0, false)
            }
            K::IkMix | K::TransformMix => {
                let c = skeleton
                    .constraints
                    .get(target.target_index)
                    .ok_or("驱动目标约束越界")?;
                (
                    if matches!(target.kind, K::IkMix) {
                        "ik"
                    } else {
                        "transform"
                    },
                    c.name(),
                    "",
                    0.0,
                    false,
                )
            }
        };
        let value = |v: f32| {
            if target.additive {
                v
            } else if is_scale && setup.abs() > 1e-6 {
                v / setup
            } else {
                v - setup
            }
        };
        let keys:Vec<_>=(0..=32).map(|i| {let t=i as f32/32.0; let v=value(target.min_value+(target.max_value-target.min_value)*seric_core::curve::sample_curve(target.curve,t));
            if group=="ik" {json!({"time":t*duration,"mix":v})} else if group=="transform" {json!({"time":t*duration,"mixRotate":v,"mixX":v,"mixY":v,"mixScaleX":v,"mixScaleY":v,"mixShearY":v})}
            else {json!({"time":t*duration,"value":v})}
        }).collect();
        if channel.is_empty() {
            clip[group][object] = keys.into();
        } else {
            clip[group][object][channel] = keys.into();
        }
    }
    animations.insert(name.clone(), clip);
    map.insert("animation".into(), json!(name));
    Ok(())
}
