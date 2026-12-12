use crate::{clear_last_error, set_last_error};
use serde::Deserialize;
use serde_json::{Value, json};
use seric_core::instance_controls::BoneChannels;
use seric_core::playback::{QueuedClip, TrackOptions};
use seric_core::wardrobe::RuntimeAtlas;
use seric_core::{
    BoneAimControl, BoneProportion, Color, RuntimeRegionSpec, SkeletonData, SkeletonInstance,
    SlotTransform, TrackBlendMode, Vec2,
};
use std::{
    ffi::{CStr, CString, c_char},
    ptr, slice,
};

//名称或序号都按本次请求所针对的骨架查找。
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Id {
    Index(usize),
    Name(String),
}

impl Id {
    //验证索引或按原名解析。
    pub(crate) fn lookup<T>(&self, items: &[T], name: impl Fn(&T) -> &str) -> Result<usize, String> {
        match self {
            Self::Index(i) if *i < items.len() => Ok(*i),
            Self::Name(s) => items
                .iter()
                .position(|v| name(v) == s)
                .ok_or_else(|| format!("找不到：{s}")),
            Self::Index(i) => Err(format!("索引越界：{i}")),
        }
    }
}

//换装数据中的原图可来自独立图片或宿主已经裁出的图集区域。
#[derive(Deserialize)]
struct Part {
    slot: Id,
    attachment: String,
    width: usize,
    height: usize,
    #[serde(rename = "sourceUv")]
    source: Option<[f32; 4]>,
}

// 单条骨骼比例批量配置项
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BoneProportionSpec {
    bone: Id,
    offset: Option<[f32; 2]>,
    rotation: Option<f32>,
    scale: Option<[f32; 2]>,
    length_scale: Option<f32>,
    motion_scale: Option<[f32; 2]>,
}

// 单条插槽局部变换批量配置项
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SlotTransformSpec {
    slot: Id,
    offset: Option<[f32; 2]>,
    rotation: Option<f32>,
    scale: Option<[f32; 2]>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Request {
    ControlBatch { commands: Vec<Request> },
    Queue {
        track: usize,
        animation: Id,
        looping: bool,
        alpha: f32,
        mix: Option<f32>,
        delay: f32,
    },
    SetEmptyTrack {
        track: usize,
        mix: Option<f32>,
    },
    QueueEmpty {
        track: usize,
        mix: Option<f32>,
        delay: Option<f32>,
    },
    DefaultMix {
        duration: f32,
    },
    MixDuration {
        from: Id,
        to: Id,
        duration: Option<f32>,
    },
    TimeScale {
        scale: f32,
    },
    GetTrack {
        track: usize,
    },
    SetTrackOptions {
        track: usize,
        options: TrackOptions,
    },
    GetQueue {
        track: usize,
    },
    ClearQueue {
        track: usize,
    },
    Events,
    BoneChannels {
        bone: Id,
        scale: Option<[f32; 2]>,
        shear: Option<[f32; 2]>,
    },
    BoneTarget {
        bone: Id,
        position: Option<[f32; 2]>,
        rotation: Option<f32>,
    },
    ConstraintMix {
        constraint: Id,
        mix: Option<f32>,
    },
    SlotTint {
        slot: Id,
        color: Option<[f32; 4]>,
    },
    SlotAttachment {
        slot: Id,
        attachment: Option<String>,
    },
    Remap {
        slot: Id,
        attachment: String,
        page: Option<u32>,
        uv: Option<[f32; 4]>,
        #[serde(rename = "sourceUv")]
        source: Option<[f32; 4]>,
    },
    PackAtlas {
        page: u32,
        #[serde(rename = "maxSize")]
        max_size: usize,
        padding: usize,
        parts: Vec<Part>,
    },
    RigScale {
        scale: Option<[f32; 2]>,
    },
    BoneProportion {
        bone: Id,
        offset: Option<[f32; 2]>,
        rotation: Option<f32>,
        scale: Option<[f32; 2]>,
        #[serde(rename = "lengthScale")]
        length_scale: Option<f32>,
        #[serde(rename = "motionScale")]
        motion_scale: Option<[f32; 2]>,
    },
    SlotTransform {
        slot: Id,
        offset: Option<[f32; 2]>,
        rotation: Option<f32>,
        scale: Option<[f32; 2]>,
    },
    SetProportions {
        scale: Option<[f32; 2]>,
        bones: Option<Vec<BoneProportionSpec>>,
        slots: Option<Vec<SlotTransformSpec>>,
        #[serde(rename = "clearExisting")]
        clear_existing: Option<bool>,
    },
    ClearProportions,
    TrackMask {
        track: usize,
        bones: Option<Vec<Id>>,
        #[serde(rename = "includeDescendants")]
        include_descendants: Option<bool>,
        #[serde(rename = "blendMode")]
        blend_mode: Option<TrackBlendMode>,
    },
    SlotDarkColor {
        slot: Id,
        color: Option<Vec<f32>>,
    },
    BoneVisible {
        bone: Id,
        visible: bool,
        #[serde(rename = "includeDescendants")]
        include_descendants: Option<bool>,
    },
    ClearBoneVisibility,
    DrawOrder {
        slots: Option<Vec<Id>>,
    },
    SlotCustomRegion {
        slot: Id,
        region: Option<RuntimeRegionSpec>,
    },
    BoneAim {
        bone: Id,
        target: Option<[f32; 2]>,
        mix: Option<f32>,
        #[serde(rename = "minAngle")]
        min_angle: Option<f32>,
        #[serde(rename = "maxAngle")]
        max_angle: Option<f32>,
        #[serde(rename = "angleOffset")]
        angle_offset: Option<f32>,
        damping: Option<f32>,
    },
    ParticleBurst {
        slot: Id,
        count: u32,
    },
    SlotParticleRate {
        slot: Id,
        #[serde(rename = "rateScale")]
        rate_scale: Option<f32>,
    },
    SlotTrailActive {
        slot: Id,
        active: Option<bool>,
    },
    ClearVfx {
        particles: Option<bool>,
        trails: Option<bool>,
    },
    PhysicsParams {
        enabled: Option<bool>,
        wind: Option<f32>,
        #[serde(rename = "windAngle")]
        wind_angle: Option<f32>,
        gravity: Option<f32>,
    },
    BlendPad {
        pad: Id,
        xy: Option<[f32; 2]>,
    },
    SkeletonColor {
        color: Option<[f32; 4]>,
    },
    PremultipliedAlpha {
        enabled: bool,
    },
    Flip {
        x: bool,
        y: bool,
    },
    SliderValue {
        constraint: Id,
        value: Option<f32>,
    },
    RotatePhysics {
        origin: [f32; 2],
        degrees: f32,
    },
    SlotAttachmentFromSkin {
        slot: Id,
        skin: Option<Id>,
        attachment: Option<String>,
    },
    SlotSequenceFrame {
        slot: Id,
        frame: Option<u32>,
    },
    RenderSeparators {
        slots: Option<Vec<Id>>,
    },
    ResetInstance,
}

//返回值归发起请求的宿主管理；后续调用不会使此前的结果失效。
pub struct SericReply {
    json: CString,
    pixels: Vec<u8>,
}

impl SericReply {
    // 从 JSON 值构建不带像素缓冲的返回值
    pub(crate) fn from_json(value: Value) -> Result<Self, String> {
        let json = CString::new(value.to_string()).map_err(|e| e.to_string())?;
        Ok(Self {
            json,
            pixels: Vec::new(),
        })
    }
}

fn build_bone_proportion(
    offset: Option<[f32; 2]>,
    rotation: Option<f32>,
    scale: Option<[f32; 2]>,
    length_scale: Option<f32>,
    motion_scale: Option<[f32; 2]>,
) -> Option<BoneProportion> {
    if offset.is_none()
        && rotation.is_none()
        && scale.is_none()
        && length_scale.is_none()
        && motion_scale.is_none()
    {
        return None;
    }
    Some(BoneProportion {
        offset: offset.unwrap_or([0.0, 0.0]),
        rotation: rotation.unwrap_or(0.0),
        scale: scale.unwrap_or([1.0, 1.0]),
        length_scale: length_scale.unwrap_or(1.0),
        motion_scale: motion_scale.unwrap_or([1.0, 1.0]),
    })
}

fn build_slot_transform(
    offset: Option<[f32; 2]>,
    rotation: Option<f32>,
    scale: Option<[f32; 2]>,
) -> Option<SlotTransform> {
    if offset.is_none() && rotation.is_none() && scale.is_none() {
        return None;
    }
    Some(SlotTransform {
        offset: offset.unwrap_or([0.0, 0.0]),
        rotation: rotation.unwrap_or(0.0),
        scale: scale.unwrap_or([1.0, 1.0]),
    })
}

//批量与单条控制复用同一套参数检查，调用方在提交时刷新姿态。
fn apply_control(pose: &mut SkeletonInstance, data: &SkeletonData, command: Request) -> Result<(), String> {
    match command {
        Request::BoneChannels { bone, scale, shear } => {
            pose.set_bone_channels(
                bone.lookup(&data.bones, |v| &v.name)?,
                BoneChannels { scale, shear },
            )?;
        }
        Request::BoneTarget {
            bone,
            position,
            rotation,
        } => {
            let [x, y] = position.unwrap_or_default();
            let flags = position.is_some() as u32 | ((rotation.is_some() as u32) << 1);
            if !pose.set_bone_target(
                bone.lookup(&data.bones, |v| &v.name)?,
                flags,
                Vec2::new(x, y),
                rotation.unwrap_or_default(),
            ) {
                return Err("无效的骨骼目标".into());
            }
        }
        Request::ConstraintMix { constraint, mix } => {
            pose.set_constraint_mix(
                data,
                constraint.lookup(&data.constraints, |v| v.name())?,
                mix,
            )?;
        }
        Request::SlotTint { slot, color } => {
            pose.set_slot_tint(
                slot.lookup(&data.slots, |v| &v.name)?,
                color.map(|[r, g, b, a]| Color { r, g, b, a }),
            )?;
        }
        Request::SlotAttachment { slot, attachment } => {
            if !pose.set_slot_attachment(
                data,
                slot.lookup(&data.slots, |v| &v.name)?,
                attachment.as_deref(),
            ) {
                return Err("当前装扮中找不到该附件".into());
            }
        }
        _ => return Err("批量接口只接受骨骼通道、目标、约束混合、插槽乘色和附件命令".into()),
    }
    Ok(())
}

//面向各语言绑定的同一份控制协议。图集像素走独立的二进制通道。
fn execute(
    pose: &mut SkeletonInstance,
    data: &SkeletonData,
    req: Request,
    pixels: &[u8],
) -> Result<(Value, Vec<u8>), String> {
    let mut out = Value::Null;
    let mut buffer = Vec::new();
    match req {
        Request::Queue {
            track,
            animation,
            looping,
            alpha,
            mix,
            delay,
        } => {
            let animation = animation.lookup(&data.animations, |v| &v.name)?;
            pose.queue_clip(
                data,
                track,
                QueuedClip {
                    animation,
                    looping,
                    alpha,
                    mix: mix.unwrap_or(-1.0),
                    delay,
                    empty: false,
                },
            )?;
        }
        Request::SetEmptyTrack { track, mix } => {
            pose.set_empty_track(data, track, mix.unwrap_or(-1.0))?;
            pose.refresh_pose(data);
        }
        Request::QueueEmpty { track, mix, delay } => {
            pose.queue_empty_clip(data, track, mix.unwrap_or(-1.0), delay.unwrap_or(0.0))?;
        }
        Request::DefaultMix { duration } => {
            pose.set_default_mix(duration)?;
        }
        Request::MixDuration { from, to, duration } => {
            let from_idx = from.lookup(&data.animations, |v| &v.name)?;
            let to_idx = to.lookup(&data.animations, |v| &v.name)?;
            pose.set_mix_duration(data, from_idx, to_idx, duration)?;
        }
        Request::TimeScale { scale } => {
            pose.set_time_scale(scale)?;
        }
        Request::GetTrack { track } => {
            if let Some(e) = pose.tracks.get(&track) {
                out = json!({"track":track,"entry":e.id,"animation":e.anim_index,"empty":e.empty,"time":e.time,"start":e.start,"end":e.end,
                    "speed":e.speed,"alpha":e.alpha,"looping":e.looping,"queued":pose.queued_count(track),
                    "mixTime":e.mix_time,"mixDuration":e.mix_duration,"holdPrevious":e.hold_previous,
                    "eventThreshold":e.event_threshold,"attachmentThreshold":e.attachment_threshold,
                    "drawOrderThreshold":e.draw_order_threshold,"shortestRotation":e.shortest_rotation});
            }
        }
        Request::SetTrackOptions { track, options } => {
            pose.configure_track(data, track, options)?
        }
        Request::GetQueue { track } => out = json!(pose.queued_clips(track).collect::<Vec<_>>()),
        Request::ClearQueue { track } => pose.clear_queue(track),
        Request::Events => {
            out = serde_json::to_value(pose.playback_events()).map_err(|e| e.to_string())?
        }
        Request::ControlBatch { commands } => {
            pose.apply_control_batch(data, |pose| {
                for (index, command) in commands.into_iter().enumerate() {
                    apply_control(pose, data, command)
                        .map_err(|e| format!("第 {} 条控制命令失败：{e}", index + 1))?;
                }
                Ok(())
            })?;
        }
        command @ (Request::BoneChannels { .. } | Request::BoneTarget { .. }
            | Request::ConstraintMix { .. } | Request::SlotTint { .. } | Request::SlotAttachment { .. }) => {
            apply_control(pose, data, command)?;
            pose.refresh_pose(data);
        }
        Request::Remap {
            slot,
            attachment,
            page,
            uv,
            source,
        } => {
            let slot = slot.lookup(&data.slots, |v| &v.name)?;
            let map = page
                .map(|id| {
                    pose.region_map(
                        data,
                        slot,
                        &attachment,
                        id,
                        source,
                        uv.unwrap_or([0., 0., 1., 1.]),
                    )
                })
                .transpose()?;
            pose.wardrobe.assign(slot, &attachment, map);
        }
        Request::PackAtlas {
            page,
            max_size,
            padding,
            parts,
        } => {
            if page == 0 || data.textures.iter().any(|p| p.id == page) {
                return Err("运行时图集需使用独立的非零纹理编号".into());
            }
            let sizes = parts
                .iter()
                .map(|p| [p.width, p.height])
                .collect::<Vec<_>>();
            let atlas = RuntimeAtlas::pack(&sizes, pixels, max_size, padding)?;
            let mut maps = Vec::with_capacity(parts.len());
            let mut seen = std::collections::BTreeSet::new();
            for (part, rect) in parts.iter().zip(&atlas.regions) {
                let slot = part.slot.lookup(&data.slots, |v| &v.name)?;
                if !seen.insert((slot, &part.attachment)) {
                    return Err("图集中同一插槽的附件重复".into());
                }
                let map =
                    pose.region_map(data, slot, &part.attachment, page, part.source, rect.uv)?;
                maps.push((slot, &part.attachment, map));
            }
            pose.wardrobe.clear_page(page);
            for (slot, name, map) in maps {
                pose.wardrobe.assign(slot, name, Some(map));
            }
            pose.wardrobe.pages.insert(page, atlas.page(page));
            out = json!({"page":page,"width":atlas.width,"height":atlas.height,"regions":atlas.regions});
            buffer = atlas.rgba;
        }
        Request::RigScale { scale } => {
            pose.set_root_scale(scale)?;
            pose.refresh_pose(data);
        }
        Request::BoneProportion {
            bone,
            offset,
            rotation,
            scale,
            length_scale,
            motion_scale,
        } => {
            let idx = bone.lookup(&data.bones, |v| &v.name)?;
            let prop = build_bone_proportion(offset, rotation, scale, length_scale, motion_scale);
            pose.set_bone_proportion(idx, prop)?;
            pose.refresh_pose(data);
        }
        Request::SlotTransform {
            slot,
            offset,
            rotation,
            scale,
        } => {
            let idx = slot.lookup(&data.slots, |v| &v.name)?;
            let tf = build_slot_transform(offset, rotation, scale);
            pose.set_slot_transform(idx, tf)?;
            pose.refresh_pose(data);
        }
        Request::SetProportions {
            scale,
            bones,
            slots,
            clear_existing,
        } => {
            // 先完整解析并校验所有条目，避免校验失败导致实例处于半更新状态
            if let Some([x, y]) = scale
                && (!x.is_finite() || !y.is_finite())
            {
                return Err("整体缩放比例包含无效数值".into());
            }
            let mut parsed_bones = Vec::new();
            if let Some(list) = bones {
                for item in list {
                    let idx = item.bone.lookup(&data.bones, |v| &v.name)?;
                    let prop = build_bone_proportion(
                        item.offset,
                        item.rotation,
                        item.scale,
                        item.length_scale,
                        item.motion_scale,
                    );
                    if let Some(p) = prop {
                        p.validate()?;
                    }
                    parsed_bones.push((idx, prop));
                }
            }
            let mut parsed_slots = Vec::new();
            if let Some(list) = slots {
                for item in list {
                    let idx = item.slot.lookup(&data.slots, |v| &v.name)?;
                    let tf = build_slot_transform(item.offset, item.rotation, item.scale);
                    if let Some(t) = tf {
                        t.validate()?;
                    }
                    parsed_slots.push((idx, tf));
                }
            }
            if clear_existing.unwrap_or(true) {
                pose.clear_proportions();
            }
            if scale.is_some() {
                pose.set_root_scale(scale)?;
            }
            for (idx, prop) in parsed_bones {
                pose.set_bone_proportion(idx, prop)?;
            }
            for (idx, tf) in parsed_slots {
                pose.set_slot_transform(idx, tf)?;
            }
            pose.refresh_pose(data);
        }
        Request::ClearProportions => {
            pose.clear_proportions();
            pose.refresh_pose(data);
        }
        Request::TrackMask {
            track,
            bones,
            include_descendants,
            blend_mode,
        } => {
            let resolved = bones
                .map(|list| {
                    list.iter()
                        .map(|id| id.lookup(&data.bones, |b| &b.name))
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?;
            pose.set_track_mask(
                data,
                track,
                resolved.as_deref(),
                include_descendants.unwrap_or(false),
                blend_mode,
            )?;
            pose.refresh_pose(data);
        }
        Request::SlotDarkColor { slot, color } => {
            let idx = slot.lookup(&data.slots, |s| &s.name)?;
            let parsed = match color {
                None => None,
                Some(v) if v.len() == 3 => Some(Color {
                    r: v[0],
                    g: v[1],
                    b: v[2],
                    a: 0.0,
                }),
                Some(v) if v.len() == 4 => Some(Color {
                    r: v[0],
                    g: v[1],
                    b: v[2],
                    a: v[3],
                }),
                Some(_) => return Err("暗部颜色需为 3 或 4 个浮点分量".into()),
            };
            pose.set_slot_dark_color(idx, parsed)?;
            pose.refresh_pose(data);
        }
        Request::BoneVisible {
            bone,
            visible,
            include_descendants,
        } => {
            let idx = bone.lookup(&data.bones, |b| &b.name)?;
            pose.set_bone_visible(data, idx, visible, include_descendants.unwrap_or(true))?;
            pose.refresh_pose(data);
        }
        Request::ClearBoneVisibility => {
            pose.clear_bone_visibility();
            pose.refresh_pose(data);
        }
        Request::DrawOrder { slots } => {
            let resolved = slots
                .map(|list| {
                    list.iter()
                        .map(|id| id.lookup(&data.slots, |s| &s.name))
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?;
            pose.set_draw_order(data, resolved.as_deref())?;
            pose.refresh_pose(data);
        }
        Request::SlotCustomRegion { slot, region } => {
            let idx = slot.lookup(&data.slots, |s| &s.name)?;
            pose.set_slot_custom_region(idx, region)?;
            pose.refresh_pose(data);
        }
        Request::BoneAim {
            bone,
            target,
            mix,
            min_angle,
            max_angle,
            angle_offset,
            damping,
        } => {
            let idx = bone.lookup(&data.bones, |b| &b.name)?;
            let cfg = target.map(|t| BoneAimControl {
                target: t,
                mix: mix.unwrap_or(1.0),
                min_angle,
                max_angle,
                angle_offset: angle_offset.unwrap_or(0.0),
                damping: damping.unwrap_or(0.0),
            });
            pose.set_bone_aim(idx, cfg)?;
            pose.refresh_pose(data);
        }
        Request::ParticleBurst { slot, count } => {
            let idx = slot.lookup(&data.slots, |s| &s.name)?;
            pose.trigger_particle_burst(data, idx, count)?;
            pose.refresh_pose(data);
        }
        Request::SlotParticleRate { slot, rate_scale } => {
            let idx = slot.lookup(&data.slots, |s| &s.name)?;
            pose.set_slot_particle_rate(idx, rate_scale)?;
            pose.refresh_pose(data);
        }
        Request::SlotTrailActive { slot, active } => {
            let idx = slot.lookup(&data.slots, |s| &s.name)?;
            pose.set_slot_trail_active(idx, active)?;
            pose.refresh_pose(data);
        }
        Request::ClearVfx { particles, trails } => {
            if particles.unwrap_or(true) {
                pose.clear_particles();
            }
            if trails.unwrap_or(true) {
                pose.clear_trails();
            }
        }
        Request::PhysicsParams {
            enabled,
            wind,
            wind_angle,
            gravity,
        } => {
            if let Some(v) = enabled {
                pose.physics_enabled = v;
            }
            if let Some(v) = wind {
                if !v.is_finite() {
                    return Err("风力偏移必须是有限实数".into());
                }
                pose.physics_wind_offset = v;
            }
            if let Some(v) = wind_angle {
                if !v.is_finite() {
                    return Err("风向角度必须是有限实数".into());
                }
                pose.physics_wind_angle_deg = v;
            }
            if let Some(v) = gravity {
                if !v.is_finite() {
                    return Err("重力倍率必须是有限实数".into());
                }
                pose.physics_gravity_scale = v;
            }
        }
        Request::BlendPad { pad, xy } => {
            let idx = pad.lookup(&data.blend_pads, |p| &p.name)?;
            if let Some([x, y]) = xy {
                if !x.is_finite() || !y.is_finite() {
                    return Err("混合盘坐标必须是有限实数".into());
                }
                pose.set_blend_pad_override(data, idx, x, y);
            } else if let Some(slot) = pose.blend_pad_overrides.get_mut(idx) {
                *slot = None;
            }
            pose.refresh_pose(data);
        }
        Request::SkeletonColor { color } => {
            pose.set_skeleton_color(color.map(|[r, g, b, a]| Color { r, g, b, a }))?;
        }
        Request::PremultipliedAlpha { enabled } => {
            pose.set_premultiplied_alpha(enabled);
        }
        Request::Flip { x, y } => {
            pose.set_flip(x, y);
            pose.refresh_pose(data);
        }
        Request::SliderValue { constraint, value } => {
            let idx = constraint.lookup(&data.constraints, |c| c.name())?;
            pose.set_slider_value(data, idx, value)?;
            pose.refresh_pose(data);
        }
        Request::RotatePhysics { origin, degrees } => {
            if !pose.rotate_physics(origin[0], origin[1], degrees) {
                return Err("物理旋转原点或角度无效".into());
            }
        }
        Request::SlotAttachmentFromSkin {
            slot,
            skin,
            attachment,
        } => {
            let slot_idx = slot.lookup(&data.slots, |s| &s.name)?;
            let skin_idx = skin
                .map(|id| id.lookup(&data.skins, |s| &s.name))
                .transpose()?;
            pose.set_slot_attachment_from_skin(data, slot_idx, skin_idx, attachment.as_deref())?;
            pose.refresh_pose(data);
        }
        Request::SlotSequenceFrame { slot, frame } => {
            let slot_idx = slot.lookup(&data.slots, |s| &s.name)?;
            pose.set_slot_sequence_frame(slot_idx, frame)?;
        }
        Request::RenderSeparators { slots } => {
            let resolved = slots
                .map(|list| {
                    list.iter()
                        .map(|id| id.lookup(&data.slots, |s| &s.name))
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?;
            pose.set_render_separators(data, resolved.as_deref())?;
        }
        Request::ResetInstance => {
            pose.reset_instance(data);
        }
    }
    Ok((out, buffer))
}

//执行一次命令；失败原因由 seric_last_error 返回，不部分提交合图。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_runtime_command(
    instance: *mut SkeletonInstance,
    data: *const SkeletonData,
    request: *const c_char,
    pixels: *const u8,
    len: usize,
) -> *mut SericReply {
    clear_last_error();
    let result = (|| -> Result<SericReply, String> {
        let (Some(pose), Some(data)) = (unsafe { instance.as_mut() }, unsafe { data.as_ref() })
        else {
            return Err("角色实例尚未加载".into());
        };
        if request.is_null() || (len > 0 && pixels.is_null()) {
            return Err("命令或图像缓冲为空".into());
        }
        let req = serde_json::from_slice(unsafe { CStr::from_ptr(request) }.to_bytes())
            .map_err(|e| e.to_string())?;
        let bytes = if len == 0 {
            &[]
        } else {
            unsafe { slice::from_raw_parts(pixels, len) }
        };
        let (value, pixels) = execute(pose, data, req, bytes)?;
        let json = CString::new(value.to_string()).map_err(|e| e.to_string())?;
        Ok(SericReply { json, pixels })
    })();
    match result {
        Ok(reply) => Box::into_raw(Box::new(reply)),
        Err(e) => {
            set_last_error(e);
            ptr::null_mut()
        }
    }
}

//借用以空字符结尾的 UTF-8 结果。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_reply_json(reply: *const SericReply) -> *const c_char {
    unsafe { reply.as_ref() }.map_or(ptr::null(), |r| r.json.as_ptr())
}

//借用合图的 RGBA8 像素，复制后即可释放返回值。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_reply_pixels(
    reply: *const SericReply,
    len: *mut usize,
) -> *const u8 {
    let Some(r) = (unsafe { reply.as_ref() }) else {
        return ptr::null();
    };
    if let Some(l) = unsafe { len.as_mut() } {
        *l = r.pixels.len();
    }
    r.pixels.as_ptr()
}

//释放一次请求的返回值。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_reply_free(reply: *mut SericReply) {
    if !reply.is_null() {
        drop(unsafe { Box::from_raw(reply) })
    }
}

//快速判断本帧是否需要跨宿主派发事件。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_playback_event_count(pose: *const SkeletonInstance) -> usize {
    unsafe { pose.as_ref() }.map_or(0, |p| p.playback_events().len())
}

//外部时间轴逐帧采样，保留其他轨道、队列和上一帧事件。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_sample_track(
    pose: *mut SkeletonInstance,
    data: *const SkeletonData,
    track: u32,
    animation: i32,
    seconds: f32,
    alpha: f32,
) -> bool {
    clear_last_error();
    let (Some(p), Some(d)) = (unsafe { pose.as_mut() }, unsafe { data.as_ref() }) else {
        set_last_error("角色实例尚未加载");
        return false;
    };
    let track = track as usize;
    if animation == -1 {
        p.set_track(d, track, None, false, 1.0, 0.0);
        p.refresh_pose(d);
        return true;
    }
    let Some(clip) = d.animations.get(animation as usize) else {
        set_last_error("动画索引越界");
        return false;
    };
    if !seconds.is_finite() || !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
        set_last_error("采样时间或权重无效");
        return false;
    }
    if p.tracks
        .get(&track)
        .is_none_or(|e| e.anim_index != animation as usize)
    {
        p.set_track(d, track, Some(animation as usize), false, alpha, 0.0);
    }
    let options = TrackOptions {
        time: Some(seconds.clamp(0.0, clip.duration)),
        speed: Some(0.0),
        alpha: Some(alpha),
        start: Some(0.0),
        end: Some(clip.duration),
        looping: Some(false),
        ..Default::default()
    };
    match p.configure_track(d, track, options) {
        Ok(()) => true,
        Err(e) => {
            set_last_error(e);
            false
        }
    }
}

//提供不分配内存的高频轨道时钟查询。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_track_clock(
    pose: *const SkeletonInstance,
    track: u32,
    time: *mut f32,
    looping: *mut u32,
) -> i32 {
    let Some(e) = unsafe { pose.as_ref() }.and_then(|p| p.tracks.get(&(track as usize))) else {
        return -1;
    };
    if let Some(t) = unsafe { time.as_mut() } {
        *t = e.time
    }
    if let Some(l) = unsafe { looping.as_mut() } {
        *l = u32::from(e.looping)
    }
    e.anim_index as i32
}

//重新生成当前姿态，保留轨道事件和时间。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_refresh(
    pose: *mut SkeletonInstance,
    data: *const SkeletonData,
) {
    if let (Some(p), Some(d)) = (unsafe { pose.as_mut() }, unsafe { data.as_ref() }) {
        p.refresh_pose(d)
    }
}
