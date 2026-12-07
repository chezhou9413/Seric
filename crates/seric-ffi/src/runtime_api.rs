use crate::{clear_last_error, set_last_error};
use serde::Deserialize;
use serde_json::{Value, json};
use seric_core::instance_controls::BoneChannels;
use seric_core::playback::{QueuedClip, TrackOptions};
use seric_core::wardrobe::RuntimeAtlas;
use seric_core::{Color, SkeletonData, SkeletonInstance, Vec2};
use std::{
    ffi::{CStr, CString, c_char},
    ptr, slice,
};

//名称或序号都按本次请求所针对的骨架查找。
#[derive(Deserialize)]
#[serde(untagged)]
enum Id {
    Index(usize),
    Name(String),
}

impl Id {
    //验证索引或按原名解析。
    fn lookup<T>(&self, items: &[T], name: impl Fn(&T) -> &str) -> Result<usize, String> {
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

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Request {
    Queue {
        track: usize,
        animation: Id,
        looping: bool,
        alpha: f32,
        mix: f32,
        delay: f32,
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
}

//返回值归发起请求的宿主管理；后续调用不会使此前的结果失效。
pub struct SericReply {
    json: CString,
    pixels: Vec<u8>,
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
                    mix,
                    delay,
                },
            )?;
        }
        Request::GetTrack { track } => {
            if let Some(e) = pose.tracks.get(&track) {
                out = json!({"track":track,"entry":e.id,"animation":e.anim_index,"time":e.time,"start":e.start,"end":e.end,
                    "speed":e.speed,"alpha":e.alpha,"looping":e.looping,"queued":pose.queued_count(track),
                    "mixTime":e.mix_time,"mixDuration":e.mix_duration});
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
        Request::BoneChannels { bone, scale, shear } => {
            pose.set_bone_channels(
                bone.lookup(&data.bones, |v| &v.name)?,
                BoneChannels { scale, shear },
            )?;
            pose.refresh_pose(data);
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
            pose.refresh_pose(data);
        }
        Request::ConstraintMix { constraint, mix } => {
            pose.set_constraint_mix(
                data,
                constraint.lookup(&data.constraints, |v| v.name())?,
                mix,
            )?;
            pose.refresh_pose(data);
        }
        Request::SlotTint { slot, color } => {
            pose.set_slot_tint(
                slot.lookup(&data.slots, |v| &v.name)?,
                color.map(|[r, g, b, a]| Color { r, g, b, a }),
            )?;
            pose.refresh_pose(data);
        }
        Request::SlotAttachment { slot, attachment } => {
            if !pose.set_slot_attachment(
                data,
                slot.lookup(&data.slots, |v| &v.name)?,
                attachment.as_deref(),
            ) {
                return Err("当前装扮中找不到该附件".into());
            }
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
