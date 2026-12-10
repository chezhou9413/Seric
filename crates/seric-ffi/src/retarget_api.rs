// 运行时跨骨架动作重定向 C ABI：在资源加载期把源骨架动画迁移至目标骨架副本，保持原模板只读安全

use crate::runtime_api::{Id, SericReply};
use crate::{clear_last_error, set_last_error};
use serde::Deserialize;
use serde_json::json;
use seric_core::{
    RetargetBatchOptions, RetargetBoneOverride, RetargetOptions, SkeletonData,
    auto_map_retarget_bones, estimate_height_ratio, retarget_skeleton_animations,
};
use std::ffi::{CStr, c_char};
use std::ptr;

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BoneMapEntry {
    source: Id,
    target: Id,
    #[serde(default)]
    flip_rotation: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetargetJsonOptions {
    animations: Option<Vec<Id>>,
    #[serde(default = "default_true")]
    auto_map: bool,
    #[serde(default)]
    bone_map: Vec<BoneMapEntry>,
    #[serde(default = "default_true")]
    scale_root_translation: bool,
    custom_scale: Option<f32>,
    #[serde(default = "default_true")]
    transfer_scale_shear: bool,
    #[serde(default = "default_true")]
    copy_events: bool,
    #[serde(default)]
    name_suffix: String,
    #[serde(default)]
    overwrite: bool,
}

// 解析可选 UTF-8 JSON 配置并执行跨骨架动作批量重定向，返回独立的新骨架指针（由调用方用 seric_skeleton_free 释放）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_retarget_animations(
    source: *const SkeletonData,
    target: *const SkeletonData,
    options_json: *const c_char,
) -> *mut SkeletonData {
    clear_last_error();
    let result = (|| -> Result<SkeletonData, String> {
        let (Some(src), Some(dst)) = (unsafe { source.as_ref() }, unsafe { target.as_ref() }) else {
            return Err("源骨架或目标骨架指针为空".into());
        };
        let batch = if options_json.is_null() {
            RetargetBatchOptions::default()
        } else {
            let raw = unsafe { CStr::from_ptr(options_json) }
                .to_str()
                .map_err(|_| "重定向选项 JSON 不是有效的 UTF-8 字符串".to_string())?;
            if raw.trim().is_empty() {
                RetargetBatchOptions::default()
            } else {
                let parsed: RetargetJsonOptions =
                    serde_json::from_str(raw).map_err(|e| e.to_string())?;
                let animation_indices = match parsed.animations {
                    Some(list) => list
                        .iter()
                        .map(|id| id.lookup(&src.animations, |a| &a.name))
                        .collect::<Result<Vec<_>, _>>()?,
                    None => Vec::new(),
                };
                let bone_overrides = parsed
                    .bone_map
                    .iter()
                    .map(|entry| {
                        Ok(RetargetBoneOverride {
                            src_bone: entry.source.lookup(&src.bones, |b| &b.name)?,
                            dst_bone: entry.target.lookup(&dst.bones, |b| &b.name)?,
                            flip_rotation: entry.flip_rotation,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                RetargetBatchOptions {
                    animation_indices,
                    auto_map: parsed.auto_map,
                    bone_overrides,
                    overwrite: parsed.overwrite,
                    options: RetargetOptions {
                        scale_root_translation: parsed.scale_root_translation,
                        custom_scale: parsed.custom_scale,
                        transfer_scale_shear: parsed.transfer_scale_shear,
                        copy_events: parsed.copy_events,
                        name_suffix: parsed.name_suffix,
                    },
                }
            }
        };
        let (merged, _) = retarget_skeleton_animations(src, dst, &batch)?;
        Ok(merged)
    })();

    match result {
        Ok(skel) => Box::into_raw(Box::new(skel)),
        Err(err) => {
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

// 预览两个骨架的自动映射表与估算身高比例（返回 SericReply，用 seric_reply_json 读取并由 seric_reply_free 释放）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_retarget_preview(
    source: *const SkeletonData,
    target: *const SkeletonData,
) -> *mut SericReply {
    clear_last_error();
    let result = (|| -> Result<SericReply, String> {
        let (Some(src), Some(dst)) = (unsafe { source.as_ref() }, unsafe { target.as_ref() }) else {
            return Err("源骨架或目标骨架指针为空".into());
        };
        let pairs = auto_map_retarget_bones(src, dst);
        let height_ratio = estimate_height_ratio(src, dst, &pairs);
        let mapped: Vec<_> = pairs
            .iter()
            .map(|p| {
                json!({
                    "sourceIndex": p.src_bone,
                    "sourceName": src.bones[p.src_bone].name,
                    "targetIndex": p.dst_bone,
                    "targetName": dst.bones[p.dst_bone].name,
                    "role": p.role.map(|r| r.label(false)),
                    "flipRotation": p.flip_rotation,
                })
            })
            .collect();
        SericReply::from_json(json!({
            "heightRatio": height_ratio,
            "pairs": mapped,
        }))
    })();

    match result {
        Ok(reply) => Box::into_raw(Box::new(reply)),
        Err(err) => {
            set_last_error(err);
            ptr::null_mut()
        }
    }
}
