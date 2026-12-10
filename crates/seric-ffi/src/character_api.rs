//供各宿主按资源原名驱动角色，并与提交给 GPU 的同一帧几何交互。
use seric_core::{SkeletonData, SkeletonInstance, picking};
use std::{ffi::c_char, ptr, slice};

//UTF-8 名称按字节计长，调用方可以先传空指针查询所需长度。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_name(data: *const SkeletonData, kind: u32, index: u32, out: *mut c_char, capacity: usize) -> usize {
    let Some(data) = (unsafe { data.as_ref() }) else { return 0 };
    let i = index as usize;
    let name: Option<&str> = match kind {
        0 => data.bones.get(i).map(|v| v.name.as_str()),
        1 => data.slots.get(i).map(|v| v.name.as_str()),
        2 => data.animations.get(i).map(|v| v.name.as_str()),
        3 => data.skins.get(i).map(|v| v.name.as_str()),
        4 => data.textures.get(i).map(|v| v.path.as_str()),
        5 => data.textures.get(i).map(|v| v.name.as_str()),
        6 => data.constraints.get(i).map(|v| v.name()),
        7 => data.blend_pads.get(i).map(|v| v.name.as_str()),
        8 => data.state_machine.as_ref().and_then(|sm| sm.states.get(i)).map(|v| v.name.as_str()),
        9 => data.state_machine.as_ref().and_then(|sm| sm.parameters.get(i)).map(|v| v.name.as_str()),
        _ => None,
    };
    let Some(name) = name else { return 0 };
    if !out.is_null() && capacity > 0 {
        let mut len = name.len().min(capacity - 1);
        while !name.is_char_boundary(len) { len -= 1; }
        unsafe { ptr::copy_nonoverlapping(name.as_ptr(), out.cast(), len); *out.add(len) = 0; }
    }
    name.len()
}

//骨骼返回父骨骼，插槽返回所属骨骼，根节点或无效索引返回 -1。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_parent(data: *const SkeletonData, kind: u32, index: u32) -> i32 {
    let Some(data) = (unsafe { data.as_ref() }) else { return -1 };
    let i = index as usize;
    match kind {
        0 => data.bones.get(i).and_then(|bone| bone.parent),
        1 => data.slots.get(i).map(|slot| slot.bone_index),
        _ => None,
    }.map_or(-1, |parent| parent as i32)
}

//返回所有命中数，最多写入 capacity 项，最上层插槽排在第一位。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_pick_slots(pose: *const SkeletonInstance, data: *const SkeletonData, x: f32, y: f32, out: *mut u32, capacity: u32) -> u32 {
    let (Some(pose), Some(data)) = (unsafe { pose.as_ref() }, unsafe { data.as_ref() }) else { return 0 };
    let dest = if out.is_null() { &mut [] } else { unsafe { slice::from_raw_parts_mut(out, capacity as usize) } };
    picking::pick_slots(data, pose, x, y, dest) as u32
}

//保留选中图块原色并降低其他图块透明度，-1 恢复正常显示。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_highlight_slot(pose: *mut SkeletonInstance, slot: i32) -> bool {
    let Some(pose) = (unsafe { pose.as_mut() }) else { return false };
    if slot < -1 || (slot >= 0 && slot as usize >= pose.slot_states.len()) { return false; }
    pose.highlighted_slot = usize::try_from(slot).ok();
    true
}

//按角色空间的像素位置与角度驱动骨骼。位 0 控制位置，位 1 控制旋转。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_bone_target(instance: *mut SkeletonInstance, bone: u32, flags: u32, x: f32, y: f32, angle: f32) -> bool {
    unsafe { instance.as_mut() }.is_some_and(|i| i.set_bone_target(bone as usize, flags, seric_core::Vec2::new(x, y), angle))
}

//按 UTF-8 附件名换装。空字符串隐藏，空指针归还给动画。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_slot_attachment(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    slot: u32,
    name: *const std::ffi::c_char,
) -> bool {
    crate::clear_last_error();
    let (Some(i), Some(s)) = (unsafe { instance.as_mut() }, unsafe { skeleton.as_ref() }) else {
        crate::set_last_error("传入的实例或骨架指针为空");
        return false;
    };
    let name_opt = if name.is_null() {
        None
    } else {
        let Ok(value) = (unsafe { std::ffi::CStr::from_ptr(name) }).to_str() else {
            crate::set_last_error("附件名称不是合法的 UTF-8 字符串");
            return false;
        };
        Some(value)
    };
    if !i.set_slot_attachment(s, slot as usize, name_opt) {
        if (slot as usize) >= s.slots.len() {
            crate::set_last_error(format!("插槽索引越界: {slot}"));
        } else {
            crate::set_last_error(format!(
                "插槽 #{slot} 中未找到附件 '{}'",
                name_opt.unwrap_or_default()
            ));
        }
        return false;
    }
    true
}

//导出轻量索引元数据 JSON（UTF-8，不含结尾零）。传空指针或零容量时返回所需字节数。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_meta_json(
    data: *const SkeletonData,
    out: *mut c_char,
    capacity: usize,
) -> usize {
    crate::clear_last_error();
    let Some(data) = (unsafe { data.as_ref() }) else {
        crate::set_last_error("骨架指针为空");
        return 0;
    };
    let bytes = match seric_core::encode_srb_meta_json(data) {
        Ok(bytes) => bytes,
        Err(err) => {
            crate::set_last_error(err);
            return 0;
        }
    };
    if !out.is_null() && capacity > 0 {
        let mut len = bytes.len().min(capacity - 1);
        while len < bytes.len() && len > 0 && (bytes[len] & 0xC0) == 0x80 {
            len -= 1;
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), out.cast(), len);
            *out.add(len) = 0;
        }
    }
    bytes.len()
}
