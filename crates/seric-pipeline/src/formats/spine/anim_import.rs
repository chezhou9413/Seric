// Spine 3.8 / 4.x 动画轨道转换器（支持 TRS/Shear/分轴轨道、颜色与附件显隐、FFD 变形、绘制顺序与事件）

use super::axis_curves::sample_axis;
use serde_json::Value;
use seric_core::{
    Animation, Attachment, BoneTrack, BoneWeight, Color, Constraint, Curve, DeformTrack,
    DrawOrderKeyframe, EventKeyframe, IkTrack, KeyframeAttachment, KeyframeColor, KeyframeDeform,
    KeyframeF32, KeyframeIk, KeyframePhysics, KeyframeTransform, KeyframeVec2, PathTrack,
    PhysicsTrack, SlotData, SlotTrack, TransformTrack, Vec2,
};
use std::collections::{BTreeMap, HashMap};

// 顶层事件默认值定义
#[derive(Debug, Default, Clone)]
pub(crate) struct EventDefaults {
    pub int_value: i32,
    pub float_value: f32,
    pub string_value: String,
}

// 解析顶层 events 字典中的默认值
pub(crate) fn parse_event_defaults(root: &Value) -> HashMap<String, EventDefaults> {
    let mut map = HashMap::new();
    let Some(obj) = root.get("events").and_then(Value::as_object) else {
        return map;
    };
    for (name, v) in obj {
        map.insert(
            name.clone(),
            EventDefaults {
                int_value: v.get("int").and_then(Value::as_i64).unwrap_or(0) as i32,
                float_value: json_f32(v, "float", 0.0),
                string_value: v.get("string").and_then(Value::as_str).unwrap_or("").to_string(),
            },
        );
    }
    map
}

// 解析全部 Spine 动画并转换为丝线 Animation 列表
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_spine_animations(
    root: &Value,
    bone_map: &HashMap<String, usize>,
    slot_map: &HashMap<String, usize>,
    slots: &[SlotData],
    skins: &[seric_core::Skin],
    constraints: &[Constraint],
    event_defaults: &HashMap<String, EventDefaults>,
    is_v4: bool,
) -> Result<Vec<Animation>, String> {
    let Some(anims_obj) = root.get("animations").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    let ik_map: HashMap<&str, usize> = constraints
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Constraint::Ik(ik) => Some((ik.name.as_str(), i)),
            _ => None,
        })
        .collect();
    let tc_map: HashMap<&str, usize> = constraints
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Constraint::Transform(tc) => Some((tc.name.as_str(), i)),
            _ => None,
        })
        .collect();
    let pc_map: HashMap<&str, usize> = constraints
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Constraint::Path(pc) => Some((pc.name.as_str(), i)),
            _ => None,
        })
        .collect();
    let phy_map: HashMap<&str, usize> = constraints
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Constraint::Physics(ph) => Some((ph.name.as_str(), i)),
            _ => None,
        })
        .collect();
    let mut out = Vec::with_capacity(anims_obj.len());

    for (anim_name, anim_val) in anims_obj {
        let mut duration = 0.0_f32;
        let mut bone_tracks = Vec::new();
        let mut slot_tracks = Vec::new();
        let mut deform_tracks = Vec::new();
        let mut ik_tracks = Vec::new();
        let mut transform_tracks = Vec::new();
        let mut path_tracks = Vec::new();
        let mut physics_tracks = Vec::new();
        let mut draw_order = Vec::new();
        let mut events = Vec::new();

        // 骨骼变换轨道
        if let Some(bones_obj) = anim_val.get("bones").and_then(Value::as_object) {
            for (bname, bval) in bones_obj {
                let Some(&bone_index) = bone_map.get(bname) else {
                    continue;
                };
                let mut track = BoneTrack {
                    bone_index,
                    ..Default::default()
                };

                if let Some(arr) = bval.get("translate").and_then(Value::as_array) {
                    track.translate = parse_vec2_keys(arr, "x", "y", 0.0, 0.0, is_v4, &mut duration);
                } else {
                    if let Some(tx) = bval.get("translatex").and_then(Value::as_array) {
                        track.translate_x = parse_axis_keys(tx, 0.0, is_v4, &mut duration);
                    }
                    if let Some(ty) = bval.get("translatey").and_then(Value::as_array) {
                        track.translate_y = parse_axis_keys(ty, 0.0, is_v4, &mut duration);
                    }
                }

                if let Some(arr) = bval.get("rotate").and_then(Value::as_array) {
                    track.rotate = parse_rotate_keys(arr, is_v4, &mut duration);
                }

                if let Some(arr) = bval.get("scale").and_then(Value::as_array) {
                    track.scale = parse_vec2_keys(arr, "x", "y", 1.0, 1.0, is_v4, &mut duration);
                } else {
                    if let Some(sx) = bval.get("scalex").and_then(Value::as_array) {
                        track.scale_x = parse_axis_keys(sx, 1.0, is_v4, &mut duration);
                    }
                    if let Some(sy) = bval.get("scaley").and_then(Value::as_array) {
                        track.scale_y = parse_axis_keys(sy, 1.0, is_v4, &mut duration);
                    }
                }

                if let Some(arr) = bval.get("shear").and_then(Value::as_array) {
                    track.shear = parse_vec2_keys(arr, "x", "y", 0.0, 0.0, is_v4, &mut duration);
                } else {
                    if let Some(shx) = bval.get("shearx").and_then(Value::as_array) {
                        track.shear_x = parse_axis_keys(shx, 0.0, is_v4, &mut duration);
                    }
                    if let Some(shy) = bval.get("sheary").and_then(Value::as_array) {
                        track.shear_y = parse_axis_keys(shy, 0.0, is_v4, &mut duration);
                    }
                }

                if !track.is_empty() {
                    bone_tracks.push(track);
                }
            }
        }

        // 插槽颜色与附件显隐轨道
        if let Some(slots_obj) = anim_val.get("slots").and_then(Value::as_object) {
            for (sname, sval) in slots_obj {
                let Some(&slot_index) = slot_map.get(sname) else {
                    continue;
                };
                let base_color = slots.get(slot_index).map(|s| s.color).unwrap_or(Color::WHITE);
                let mut track = SlotTrack {
                    slot_index,
                    ..Default::default()
                };

                let color_arr = sval
                    .get("rgba")
                    .or_else(|| sval.get("color"))
                    .or_else(|| sval.get("rgba2"))
                    .and_then(Value::as_array);
                if let Some(arr) = color_arr {
                    for (i, item) in arr.iter().enumerate() {
                        let time = json_f32(item, "time", 0.0);
                        duration = duration.max(time);
                        let hex = item
                            .get("color")
                            .or_else(|| item.get("light"))
                            .and_then(Value::as_str)
                            .unwrap_or("ffffffff");
                        let color = parse_hex_color(hex, base_color);
                        let next_t = arr.get(i + 1).map(|n| json_f32(n, "time", time)).unwrap_or(time);
                        let curve = parse_curve(item, time, 0.0, next_t, 1.0, is_v4);
                        track.color.push(KeyframeColor { time, color, curve });
                        if let Some(dark_hex) = item.get("dark").and_then(Value::as_str) {
                            let mut dc = parse_hex_color(dark_hex, Color::BLACK_ZERO);
                            dc.a = 0.0;
                            track.dark_color.push(KeyframeColor { time, color: dc, curve });
                        }
                    }
                } else if let Some(arr) = sval.get("alpha").and_then(Value::as_array) {
                    for (i, item) in arr.iter().enumerate() {
                        let time = json_f32(item, "time", 0.0);
                        duration = duration.max(time);
                        let a = json_f32(item, "value", 1.0).clamp(0.0, 1.0);
                        let next_t = arr.get(i + 1).map(|n| json_f32(n, "time", time)).unwrap_or(time);
                        let next_a = arr.get(i + 1).map(|n| json_f32(n, "value", a)).unwrap_or(a);
                        let curve = parse_curve(item, time, a, next_t, next_a, is_v4);
                        track.color.push(KeyframeColor {
                            time,
                            color: Color::new(base_color.r, base_color.g, base_color.b, a),
                            curve,
                        });
                    }
                }

                if let Some(arr) = sval.get("attachment").and_then(Value::as_array) {
                    for item in arr {
                        let time = json_f32(item, "time", 0.0);
                        duration = duration.max(time);
                        let name = item.get("name").and_then(Value::as_str).map(str::to_owned);
                        track.attachment.push(KeyframeAttachment { time, name });
                    }
                }

                if !track.color.is_empty()
                    || !track.dark_color.is_empty()
                    || !track.visible.is_empty()
                    || !track.attachment.is_empty()
                {
                    slot_tracks.push(track);
                }
            }
        }

        // IK 约束动画轨道（控制动画过程中 IK 开关、混合度、弯曲方向与压缩/拉伸）
        if let Some(ik_obj) = anim_val.get("ik").and_then(Value::as_object) {
            for (ik_name, arr_val) in ik_obj {
                let Some(&constraint_index) = ik_map.get(ik_name.as_str()) else {
                    continue;
                };
                let Some(arr) = arr_val.as_array() else {
                    continue;
                };
                let (def_comp, def_str) = match constraints.get(constraint_index) {
                    Some(Constraint::Ik(c)) => (c.compress, c.stretch),
                    _ => (false, false),
                };
                let mut keys = Vec::with_capacity(arr.len());
                for (i, item) in arr.iter().enumerate() {
                    let time = json_f32(item, "time", 0.0);
                    duration = duration.max(time);
                    let mix = json_f32(item, "mix", 1.0);
                    let softness = json_f32(item, "softness", 0.0);
                    let bend_positive = item
                        .get("bendPositive")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    let compress = item
                        .get("compress")
                        .and_then(Value::as_bool)
                        .unwrap_or(def_comp);
                    let stretch = item
                        .get("stretch")
                        .and_then(Value::as_bool)
                        .unwrap_or(def_str);
                    let (next_t, next_m) = arr
                        .get(i + 1)
                        .map(|n| (json_f32(n, "time", time), json_f32(n, "mix", mix)))
                        .unwrap_or((time, mix));
                    let curve = parse_curve(item, time, mix, next_t, next_m, is_v4);
                    keys.push(KeyframeIk {
                        time,
                        mix,
                        softness,
                        bend_positive,
                        compress,
                        stretch,
                        curve,
                    });
                }
                if !keys.is_empty() {
                    ik_tracks.push(IkTrack {
                        constraint_index,
                        keys,
                    });
                }
            }
        }

        // Transform 约束动画轨道
        if let Some(tc_obj) = anim_val.get("transform").and_then(Value::as_object) {
            for (tc_name, arr_val) in tc_obj {
                let Some(&constraint_index) = tc_map.get(tc_name.as_str()) else {
                    continue;
                };
                let Some(arr) = arr_val.as_array() else {
                    continue;
                };
                let mut keys = Vec::with_capacity(arr.len());
                for (i, item) in arr.iter().enumerate() {
                    let time = json_f32(item, "time", 0.0);
                    duration = duration.max(time);
                    let rotate_mix = json_f32_or(item, "mixRotate", "rotateMix", 1.0);
                    let translate_mix = json_f32_or(item, "mixX", "translateMix", 1.0);
                    let scale_mix = json_f32_or(item, "mixScaleX", "scaleMix", 1.0);
                    let shear_mix = json_f32_or(item, "mixShearY", "shearMix", 1.0);
                    let next_t = arr.get(i + 1).map(|n| json_f32(n, "time", time)).unwrap_or(time);
                    let curve = parse_curve(item, time, 0.0, next_t, 1.0, is_v4);
                    keys.push(KeyframeTransform {
                        time,
                        rotate_mix,
                        translate_mix,
                        scale_mix,
                        shear_mix,
                        curve,
                    });
                }
                if !keys.is_empty() {
                    transform_tracks.push(TransformTrack {
                        constraint_index,
                        keys,
                    });
                }
            }
        }

        // Path 约束动画轨道（position / spacing / mix）
        if let Some(pc_obj) = anim_val.get("path").and_then(Value::as_object) {
            for (pc_name, tl_val) in pc_obj {
                let Some(&constraint_index) = pc_map.get(pc_name.as_str()) else {
                    continue;
                };
                let Some(tl_obj) = tl_val.as_object() else {
                    continue;
                };
                let mut position = Vec::new();
                let mut spacing = Vec::new();
                let mut mix = Vec::new();
                if let Some(arr) = tl_obj.get("position").and_then(Value::as_array) {
                    position = parse_scalar_keys(arr, "position", "value", 0.0, is_v4, &mut duration);
                }
                if let Some(arr) = tl_obj.get("spacing").and_then(Value::as_array) {
                    spacing = parse_scalar_keys(arr, "spacing", "value", 0.0, is_v4, &mut duration);
                }
                if let Some(arr) = tl_obj.get("mix").and_then(Value::as_array) {
                    for (i, item) in arr.iter().enumerate() {
                        let time = json_f32(item, "time", 0.0);
                        duration = duration.max(time);
                        let mr = json_f32_or(item, "mixRotate", "rotateMix", 1.0);
                        let mp = json_f32_or(item, "mixX", "translateMix", 1.0);
                        let next_t = arr.get(i + 1).map(|n| json_f32(n, "time", time)).unwrap_or(time);
                        let curve = parse_curve(item, time, 0.0, next_t, 1.0, is_v4);
                        mix.push(KeyframeVec2 { time, x: mr, y: mp, curve });
                    }
                }
                if !position.is_empty() || !spacing.is_empty() || !mix.is_empty() {
                    path_tracks.push(PathTrack {
                        constraint_index,
                        position,
                        spacing,
                        mix,
                    });
                }
            }
        }

        // Physics 物理约束动画轨道（Spine 4.2 JSON：mix / wind / gravity）
        if let Some(phy_obj) = anim_val.get("physics").and_then(Value::as_object) {
            for (phy_name, tl_val) in phy_obj {
                let Some(&constraint_index) = phy_map.get(phy_name.as_str()) else {
                    continue;
                };
                let Some(tl_obj) = tl_val.as_object() else {
                    continue;
                };
                let base = match constraints.get(constraint_index) {
                    Some(Constraint::Physics(c)) => seric_core::PhysicsOverride::from_constraint(c),
                    _ => seric_core::PhysicsOverride::default(),
                };
                let keys = parse_physics_track_keys(tl_obj, base, is_v4, &mut duration);
                if !keys.is_empty() {
                    physics_tracks.push(PhysicsTrack {
                        constraint_index,
                        keys,
                    });
                }
            }
        }

        // FFD 变形轨道（支持网格、裁剪多边形与贝塞尔路径，保留同插槽多附件独立轨道）
        let deform_root = anim_val
            .get("attachments")
            .or_else(|| anim_val.get("deform"))
            .or_else(|| anim_val.get("ffd"))
            .and_then(Value::as_object);
        if let Some(skins_map) = deform_root {
            for (skin_name, slots_val) in skins_map {
                let Some(slots_obj) = slots_val.as_object() else {
                    continue;
                };
                for (sname, atts_val) in slots_obj {
                    let Some(&slot_index) = slot_map.get(sname) else {
                        continue;
                    };
                    let Some(slot) = slots.get(slot_index) else {
                        continue;
                    };
                    let Some(atts_obj) = atts_val.as_object() else {
                        continue;
                    };
                    for (att_name, keys_val) in atts_obj {
                        let Some(arr) = keys_val.get("deform").unwrap_or(keys_val).as_array() else { continue; };
                        let skin = skins.iter().find(|s| &s.name == skin_name);
                        let (vert_count, weights) = find_slot_deform_target(slot, att_name, skin, slot_index)
                            .ok_or_else(|| format!("动画 {anim_name} 引用了未知变形附件 {skin_name}/{sname}/{att_name}"))?;
                        let keys = parse_deform_keys(arr, vert_count, weights, is_v4, &mut duration)
                            .map_err(|e| format!("动画 {anim_name} 的附件 {att_name}：{e}"))?;
                        if !keys.is_empty() {
                            deform_tracks.push(DeformTrack {
                                slot_index,
                                attachment_name: Some(att_name.clone()),
                                skin_name: Some(skin_name.clone()),
                                keys,
                            });
                        }
                    }
                }
            }
        }

        // 绘制顺序轨道（兼容 drawOrder / draworder）
        let draw_arr = anim_val
            .get("drawOrder")
            .or_else(|| anim_val.get("draworder"))
            .and_then(Value::as_array);
        if let Some(arr) = draw_arr {
            let slot_count = slots.len();
            for item in arr {
                let time = json_f32(item, "time", 0.0);
                duration = duration.max(time);
                let mut order: Vec<Option<usize>> = vec![None; slot_count];
                let mut unchanged: Vec<usize> = Vec::with_capacity(slot_count);
                let mut moved = vec![false; slot_count];

                if let Some(offsets) = item.get("offsets").and_then(Value::as_array) {
                    for off in offsets {
                        let Some(sn) = off.get("slot").and_then(Value::as_str) else {
                            continue;
                        };
                        let Some(&orig_idx) = slot_map.get(sn) else {
                            continue;
                        };
                        let delta = off.get("offset").and_then(Value::as_i64).unwrap_or(0) as isize;
                        let target = (orig_idx as isize + delta).clamp(0, slot_count.saturating_sub(1) as isize) as usize;
                        order[target] = Some(orig_idx);
                        moved[orig_idx] = true;
                    }
                }
                for (i, &is_moved) in moved.iter().enumerate() {
                    if !is_moved {
                        unchanged.push(i);
                    }
                }
                let mut u_iter = unchanged.into_iter();
                let resolved: Vec<usize> = order
                    .into_iter()
                    .map(|slot_opt| slot_opt.or_else(|| u_iter.next()).unwrap_or(0))
                    .collect();
                draw_order.push(DrawOrderKeyframe { time, order: resolved });
            }
        }

        // 事件帧轨道
        if let Some(arr) = anim_val.get("events").and_then(Value::as_array) {
            for item in arr {
                let time = json_f32(item, "time", 0.0);
                duration = duration.max(time);
                let name = item.get("name").and_then(Value::as_str).unwrap_or("event").to_string();
                let def = event_defaults.get(&name).cloned().unwrap_or_default();
                let int_value = item
                    .get("int")
                    .and_then(Value::as_i64)
                    .map(|v| v as i32)
                    .unwrap_or(def.int_value);
                let float_value = json_f32(item, "float", def.float_value);
                let string_value = item
                    .get("string")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or(def.string_value);
                events.push(EventKeyframe {
                    time,
                    name,
                    int_value,
                    float_value,
                    string_value,
                });
            }
        }

        out.push(Animation {
            name: anim_name.clone(),
            duration: duration.max(0.05),
            bone_tracks,
            slot_tracks,
            deform_tracks,
            ik_tracks,
            transform_tracks,
            path_tracks,
            physics_tracks,
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
            draw_order,
            events,
        });
    }

    Ok(out)
}

pub(super) fn find_slot_deform_target<'a>(
    slot: &'a SlotData,
    att_name: &str,
    skin: Option<&'a seric_core::Skin>,
    slot_index: usize,
) -> Option<(usize, &'a [Vec<BoneWeight>])> {
    let extract = |att: &'a Attachment| -> Option<(usize, &'a [Vec<BoneWeight>])> {
        match att {
            Attachment::Mesh(m) => Some((m.vertices.len(), &m.weights)),
            Attachment::Clipping(c) => Some((c.polygon.len(), &c.weights)),
            Attachment::BoundingBox(b) => Some((b.polygon.len(), &b.weights)),
            Attachment::Path(p) => Some((p.points.len(), &p.weights)),
            Attachment::Region(_) | Attachment::Point(_) | Attachment::Particle(_) | Attachment::Trail(_) => None,
        }
    };
    if let Some(entry) = skin.and_then(|s| s.entries.iter().find(|e| e.slot_index == slot_index && e.attachment.name() == att_name)) { return extract(&entry.attachment); }
    if let Some(att) = slot.attachment.as_ref()
        && att.name() == att_name
        && let Some(res) = extract(att)
    {
        return Some(res);
    }
    for att in &slot.extra_attachments {
        if att.name() == att_name
            && let Some(res) = extract(att)
        {
            return Some(res);
        }
    }
    None
}

// 解析单条 FFD 变形轨道：刚性顶点直接映射，加权顶点按权重条目精确归并到所属顶点
fn parse_deform_keys(
    arr: &[Value],
    vert_count: usize,
    weights: &[Vec<BoneWeight>],
    is_v4: bool,
    duration: &mut f32,
) -> Result<Vec<KeyframeDeform>, String> {
    let has_weights = weights.len() == vert_count && weights.iter().any(|w| !w.is_empty());


    let mut keys = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let time = json_f32(item, "time", 0.0);
        *duration = duration.max(time);
        let count = if has_weights { weights.iter().map(Vec::len).sum() } else { vert_count };
        let mut values = vec![Vec2::ZERO; count];
        let start = item.get("offset").and_then(Value::as_u64).unwrap_or(0);
        if let Some(verts) = item.get("vertices").and_then(Value::as_array) {
            let end = start.checked_add(verts.len() as u64).ok_or("FFD 偏移溢出")?;
            if end > count as u64 * 2 { return Err("FFD 坐标超出附件顶点范围".into()); }
            for (i, v) in verts.iter().enumerate() {
                let value = v.as_f64().ok_or("FFD 坐标不是数值")? as f32;
                if !value.is_finite() { return Err("FFD 坐标无效".into()); }
                let k = start as usize + i;
                if k.is_multiple_of(2) { values[k / 2].x = value; } else { values[k / 2].y = value; }
            }
        }
        let offsets = if has_weights { seric_core::deform::pack_influence_offsets(weights, values)? } else { values };
        let next_t = arr.get(i + 1).map(|n| json_f32(n, "time", time)).unwrap_or(time);
        let curve = parse_curve(item, time, 0.0, next_t, 1.0, is_v4);
        keys.push(KeyframeDeform { time, offsets, curve });
    }
    Ok(keys)
}

fn parse_scalar_keys(
    arr: &[Value],
    primary_key: &str,
    alt_key: &str,
    def_val: f32,
    is_v4: bool,
    duration: &mut f32,
) -> Vec<KeyframeF32> {
    let mut keys = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let time = json_f32(item, "time", 0.0);
        *duration = duration.max(time);
        let value = json_f32_or(item, primary_key, alt_key, def_val);
        let (next_t, next_v) = arr
            .get(i + 1)
            .map(|n| (json_f32(n, "time", time), json_f32_or(n, primary_key, alt_key, value)))
            .unwrap_or((time, value));
        let curve = parse_curve(item, time, value, next_t, next_v, is_v4);
        keys.push(KeyframeF32 { time, value, curve });
    }
    keys
}

// 合并 Spine 4.2 物理轨道分项（mix / wind / gravity）为统一关键帧序列
fn parse_physics_track_keys(
    tl_obj: &serde_json::Map<String, Value>,
    base: seric_core::PhysicsOverride,
    is_v4: bool,
    duration: &mut f32,
) -> Vec<KeyframePhysics> {
    let parse_sub = |key: &str, def: f32, dur: &mut f32| -> Vec<(f32, f32, Curve)> {
        let Some(arr) = tl_obj.get(key).and_then(Value::as_array) else {
            return Vec::new();
        };
        arr.iter()
            .enumerate()
            .map(|(i, item)| {
                let t = json_f32(item, "time", 0.0);
                let v = json_f32(item, "value", def);
                let nt = arr.get(i + 1).map(|n| json_f32(n, "time", t)).unwrap_or(t);
                let nv = arr.get(i + 1).map(|n| json_f32(n, "value", v)).unwrap_or(v);
                *dur = dur.max(t);
                (t, v, parse_curve(item, t, v, nt, nv, is_v4))
            })
            .collect()
    };

    let mix_k = parse_sub("mix", base.mix, duration);
    let wind_k = parse_sub("wind", base.wind, duration);
    let grav_k = parse_sub("gravity", base.gravity, duration);
    let inert_k = parse_sub("inertia", base.inertia, duration);
    let str_k = parse_sub("strength", base.strength, duration);
    let damp_k = parse_sub("damping", base.damping, duration);
    let mass_k = parse_sub("mass", base.mass, duration);
    let mut times: BTreeMap<i64, f32> = BTreeMap::new();
    for &(t, _, _) in mix_k
        .iter()
        .chain(wind_k.iter())
        .chain(grav_k.iter())
        .chain(inert_k.iter())
        .chain(str_k.iter())
        .chain(damp_k.iter())
        .chain(mass_k.iter())
    {
        times.insert((t * 10000.0).round() as i64, t);
    }

    times
        .into_values()
        .map(|t| {
            let curve = mix_k
                .iter()
                .chain(wind_k.iter())
                .chain(grav_k.iter())
                .chain(inert_k.iter())
                .chain(str_k.iter())
                .chain(damp_k.iter())
                .chain(mass_k.iter())
                .find(|(kt, _, _)| (*kt - t).abs() < 1e-4)
                .map(|(_, _, c)| *c)
                .unwrap_or(Curve::Linear);
            KeyframePhysics {
                time: t,
                mix: sample_axis(&mix_k, t, base.mix),
                wind: sample_axis(&wind_k, t, base.wind),
                gravity: sample_axis(&grav_k, t, base.gravity),
                inertia: (!inert_k.is_empty()).then(|| sample_axis(&inert_k, t, base.inertia)),
                strength: (!str_k.is_empty()).then(|| sample_axis(&str_k, t, base.strength)),
                damping: (!damp_k.is_empty()).then(|| sample_axis(&damp_k, t, base.damping)),
                mass: (!mass_k.is_empty()).then(|| sample_axis(&mass_k, t, base.mass)),
                wind_angle: None,
                curve,
            }
        })
        .collect()
}

fn parse_rotate_keys(arr: &[Value], is_v4: bool, duration: &mut f32) -> Vec<KeyframeF32> {
    let mut keys = Vec::with_capacity(arr.len());
    let mut prev_unwrapped: Option<f32> = None;
    for (i, item) in arr.iter().enumerate() {
        let time = json_f32(item, "time", 0.0);
        *duration = duration.max(time);
        let raw_val = json_f32_or(item, "value", "angle", 0.0);
        // Spine 3.8 旋转始终走最短弧（(-180, 180]），导入时展开为连续角度避免跨越 180° 反转
        let value = if !is_v4 {
            match prev_unwrapped {
                Some(prev) => prev + seric_core::shortest_angle_diff(prev, raw_val),
                None => raw_val,
            }
        } else {
            raw_val
        };
        prev_unwrapped = Some(value);

        let (next_t, next_v) = arr
            .get(i + 1)
            .map(|n| (json_f32(n, "time", time), json_f32_or(n, "value", "angle", value)))
            .unwrap_or((time, value));
        let curve = parse_curve(item, time, value, next_t, next_v, is_v4);
        keys.push(KeyframeF32 { time, value, curve });
    }
    keys
}

fn parse_vec2_keys(
    arr: &[Value],
    kx: &str,
    ky: &str,
    def_x: f32,
    def_y: f32,
    is_v4: bool,
    duration: &mut f32,
) -> Vec<KeyframeVec2> {
    let mut x_keys = Vec::with_capacity(arr.len());
    let mut y_keys = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let time = json_f32(item, "time", 0.0);
        let next = arr.get(i + 1).unwrap_or(item);
        let end = json_f32(next, "time", time);
        *duration = duration.max(time);
        let x = json_f32(item, kx, def_x);
        let y = json_f32(item, ky, def_y);
        let cx = parse_curve(item, time, x, end, json_f32(next, kx, def_x), is_v4);
        let cy = if is_v4 && let Some(points) = item.get("curve").and_then(Value::as_array).and_then(|p| p.get(4..8)) {
            curve_from_points(points, time, y, end, json_f32(next, ky, def_y), true)
        } else { cx };
        x_keys.push((time, x, cx));
        y_keys.push((time, y, cy));
    }
    x_keys.sort_by(|a,b| a.0.total_cmp(&b.0));
    y_keys.sort_by(|a,b| a.0.total_cmp(&b.0));
    super::axis_curves::combine(&x_keys, &y_keys, def_x, def_y)
}

// 解析单轴分离关键帧（如 translatex / translatey / scalex / shearx），完整保留独立曲线
fn parse_axis_keys(
    arr: &[Value],
    default_val: f32,
    is_v4: bool,
    duration: &mut f32,
) -> Vec<KeyframeF32> {
    let mut keys = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let time = json_f32(item, "time", 0.0);
        let value = json_f32(item, "value", default_val);
        let next = arr.get(i + 1).unwrap_or(item);
        let curve = parse_curve(
            item,
            time,
            value,
            json_f32(next, "time", time),
            json_f32(next, "value", default_val),
            is_v4,
        );
        *duration = duration.max(time);
        keys.push(KeyframeF32 { time, value, curve });
    }
    keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    keys
}

// 解析 Spine 3.8 归一化曲线与 Spine 4.x 绝对坐标贝塞尔曲线
fn parse_curve(item: &Value, t0: f32, v0: f32, t1: f32, v1: f32, is_v4: bool) -> Curve {
    let Some(c) = item.get("curve") else {
        return Curve::Linear;
    };
    if c.as_str() == Some("stepped") {
        return Curve::Step;
    }
    if let Some(cx1) = c.as_f64() {
        // Spine 3.8 简写形式：curve / c2 / c3 / c4
        return Curve::Bezier {
            cx1: (cx1 as f32).clamp(0.0, 1.0),
            cy1: json_f32(item, "c2", 0.0),
            cx2: json_f32(item, "c3", 1.0).clamp(0.0, 1.0),
            cy2: json_f32(item, "c4", 1.0),
        };
    }
    if let Some(arr) = c.as_array()
        && arr.len() >= 4
    {
        return curve_from_points(arr, t0, v0, t1, v1, is_v4);
    }
    Curve::Linear
}

//把按通道存储的绝对控制点换算成两帧之间的缓动。
fn curve_from_points(arr: &[Value], t0: f32, v0: f32, t1: f32, v1: f32, is_v4: bool) -> Curve {
    let p0 = arr[0].as_f64().unwrap_or(0.0) as f32;
    let p1 = arr[1].as_f64().unwrap_or(0.0) as f32;
    let p2 = arr[2].as_f64().unwrap_or(1.0) as f32;
    let p3 = arr[3].as_f64().unwrap_or(1.0) as f32;
    if is_v4 && (t1 - t0).abs() > 1e-5 {
        let dt = t1 - t0;
        let dv = v1 - v0;
        let cx1 = ((p0 - t0) / dt).clamp(0.0, 1.0);
        let cx2 = ((p2 - t0) / dt).clamp(0.0, 1.0);
        let cy1 = if dv.abs() > 1e-5 { (p1 - v0) / dv } else { 0.0 };
        let cy2 = if dv.abs() > 1e-5 { (p3 - v0) / dv } else { 1.0 };
        return Curve::Bezier { cx1, cy1, cx2, cy2 };
    }
    Curve::Bezier {
        cx1: p0.clamp(0.0, 1.0),
        cy1: p1,
        cx2: p2.clamp(0.0, 1.0),
        cy2: p3,
    }
}

// 解析 RRGGBBAA 或 RRGGBB 十六进制颜色
pub(crate) fn parse_hex_color(hex: &str, fallback: Color) -> Color {
    let s = hex.trim().trim_start_matches('#');
    if !matches!(s.len(), 6 | 8) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return fallback;
    }
    let parse_u8 = |range: std::ops::Range<usize>| u8::from_str_radix(&s[range], 16).ok();
    let (Some(r), Some(g), Some(b)) = (parse_u8(0..2), parse_u8(2..4), parse_u8(4..6)) else {
        return fallback;
    };
    let a = if s.len() == 8 {
        parse_u8(6..8).unwrap_or(255)
    } else {
        255
    };
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0)
}

pub(crate) fn json_f32(v: &Value, key: &str, def: f32) -> f32 {
    v.get(key)
        .and_then(Value::as_f64)
        .map(|n| n as f32)
        .unwrap_or(def)
}

pub(crate) fn json_f32_or(v: &Value, primary: &str, alt: &str, def: f32) -> f32 {
    json_f32(v, primary, json_f32(v, alt, def))
}
