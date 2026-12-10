// 扩展运行时 C ABI：动画时长/元数据计数、状态机查询重置、2D 风向、包围盒、特效清空、实例复位与批量推进

use seric_core::{SkeletonData, SkeletonInstance, build_render_data};
use std::ffi::c_char;
use std::ptr;

// 查询骨架中的约束数量
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_constraint_count(skeleton: *const SkeletonData) -> u32 {
    unsafe { skeleton.as_ref() }.map_or(0, |s| s.constraints.len() as u32)
}

// 查询骨架中的 2.5D 姿态混合盘数量
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_blend_pad_count(skeleton: *const SkeletonData) -> u32 {
    unsafe { skeleton.as_ref() }.map_or(0, |s| s.blend_pads.len() as u32)
}

// 查询指定下标动画的时长（秒）；越界或空指针返回 0
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_animation_duration(
    skeleton: *const SkeletonData,
    anim_index: u32,
) -> f32 {
    unsafe { skeleton.as_ref() }
        .and_then(|s| s.animations.get(anim_index as usize))
        .map_or(0.0, |a| a.duration)
}

// 查询最近一次 build_render 生成的全部可见顶点在角色局部空间中的包围盒 [min_x, min_y, max_x, max_y]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_bounds(
    instance: *const SkeletonInstance,
    out_min_x: *mut f32,
    out_min_y: *mut f32,
    out_max_x: *mut f32,
    out_max_y: *mut f32,
) -> bool {
    let Some(inst) = (unsafe { instance.as_ref() }) else {
        return false;
    };
    let Some([min_x, min_y, max_x, max_y]) = inst.compute_render_bounds() else {
        return false;
    };
    unsafe {
        if !out_min_x.is_null() { *out_min_x = min_x; }
        if !out_min_y.is_null() { *out_min_y = min_y; }
        if !out_max_x.is_null() { *out_max_x = max_x; }
        if !out_max_y.is_null() { *out_max_y = max_y; }
    }
    true
}

// 一键完全复位实例（清空轨道、队列、换装、比例、特效、物理与状态机，供对象池零残留复用）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_reset(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
) {
    if let (Some(inst), Some(skel)) = (unsafe { instance.as_mut() }, unsafe { skeleton.as_ref() }) {
        inst.reset_instance(skel);
    }
}

// 清空实例的全部世界空间粒子池与动态拖尾历史（角色瞬移或对象池复用时调用）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_clear_vfx(instance: *mut SkeletonInstance) {
    if let Some(inst) = unsafe { instance.as_mut() } {
        inst.clear_vfx();
    }
}

// 设置实例物理模拟的 2D 风向角度（度，0 为水平向右，90 为竖直向上）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_physics_wind_angle(
    instance: *mut SkeletonInstance,
    angle_deg: f32,
) {
    if angle_deg.is_finite()
        && let Some(inst) = unsafe { instance.as_mut() }
    {
        inst.physics_wind_angle_deg = angle_deg;
    }
}

// 重置内置状态机至入口默认状态并清空参数覆盖与触发器
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_sm_reset(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
) -> bool {
    let (Some(inst), Some(data)) = (unsafe { instance.as_mut() }, unsafe { skeleton.as_ref() }) else {
        return false;
    };
    let Some(ref sm) = data.state_machine else {
        return false;
    };
    let mut rt = std::mem::take(&mut inst.state_machine_rt);
    rt.reset(sm, data, inst);
    inst.state_machine_rt = rt;
    true
}

// 设置状态机水平朝向覆盖（负数朝左、正数朝右、0 取消朝向覆盖）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_sm_set_facing(
    instance: *mut SkeletonInstance,
    facing_x: i32,
) {
    if let Some(inst) = unsafe { instance.as_mut() } {
        inst.state_machine_rt.facing_x = if facing_x < 0 {
            Some(-1)
        } else if facing_x > 0 {
            Some(1)
        } else {
            None
        };
    }
}

// 查询状态机当前激活状态下标；未初始化或无状态机返回 -1
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_sm_active_state_index(
    instance: *const SkeletonInstance,
) -> i32 {
    let Some(inst) = (unsafe { instance.as_ref() }) else {
        return -1;
    };
    if !inst.state_machine_rt.initialized {
        return -1;
    }
    inst.state_machine_rt.active_state as i32
}

// 查询状态机当前激活状态名（UTF-8，不含结尾零）；out 传空可先查询字节数
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_sm_active_state(
    instance: *const SkeletonInstance,
    skeleton: *const SkeletonData,
    out: *mut c_char,
    capacity: usize,
) -> usize {
    let (Some(inst), Some(data)) = (unsafe { instance.as_ref() }, unsafe { skeleton.as_ref() }) else {
        return 0;
    };
    if !inst.state_machine_rt.initialized {
        return 0;
    }
    let Some(name) = data
        .state_machine
        .as_ref()
        .and_then(|sm| sm.states.get(inst.state_machine_rt.active_state))
        .map(|s| s.name.as_str())
    else {
        return 0;
    };
    if !out.is_null() && capacity > 0 {
        let mut len = name.len().min(capacity - 1);
        while !name.is_char_boundary(len) {
            len -= 1;
        }
        unsafe {
            ptr::copy_nonoverlapping(name.as_ptr(), out.cast(), len);
            *out.add(len) = 0;
        }
    }
    name.len()
}

// 单次跨 ABI 调用批量推进多个角色实例（可选同步重建顶点，减少大群同屏 FFI 边界开销）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_batch_update(
    instances: *const *mut SkeletonInstance,
    skeletons: *const *const SkeletonData,
    count: u32,
    dt: f32,
    build_render: bool,
) -> u32 {
    if instances.is_null() || skeletons.is_null() || count == 0 || !dt.is_finite() {
        return 0;
    }
    let inst_ptrs = unsafe { std::slice::from_raw_parts(instances, count as usize) };
    let skel_ptrs = unsafe { std::slice::from_raw_parts(skeletons, count as usize) };
    let mut updated = 0u32;
    for (&inst_ptr, &skel_ptr) in inst_ptrs.iter().zip(skel_ptrs.iter()) {
        let (Some(inst), Some(skel)) = (unsafe { inst_ptr.as_mut() }, unsafe { skel_ptr.as_ref() })
        else {
            continue;
        };
        inst.update(skel, dt);
        if build_render {
            build_render_data(skel, inst);
        }
        updated += 1;
    }
    updated
}

// 在 mix_duration 秒内平滑淡出清空指定轨道（mix_duration < 0 走默认混合表）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_empty_track(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    track: u32,
    mix_duration: f32,
) -> bool {
    let (Some(inst), Some(skel)) = (unsafe { instance.as_mut() }, unsafe { skeleton.as_ref() }) else {
        return false;
    };
    inst.set_empty_track(skel, track as usize, mix_duration).is_ok()
}

// 设置实例全局时间缩放倍率（0 为冻结/顿帧，0.25 为慢动作）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_time_scale(
    instance: *mut SkeletonInstance,
    scale: f32,
) -> bool {
    unsafe { instance.as_mut() }.is_some_and(|inst| inst.set_time_scale(scale).is_ok())
}

// 注入绕角色空间指定原点的旋转物理惯性（度），在下一个物理步产生离心与摆动
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_rotate_physics(
    instance: *mut SkeletonInstance,
    origin_x: f32,
    origin_y: f32,
    degrees: f32,
) -> bool {
    unsafe { instance.as_mut() }.is_some_and(|inst| inst.rotate_physics(origin_x, origin_y, degrees))
}

// 设置独立的整骨架水平/垂直翻转开关
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_flip(
    instance: *mut SkeletonInstance,
    flip_x: bool,
    flip_y: bool,
) {
    if let Some(inst) = unsafe { instance.as_mut() } {
        inst.set_flip(flip_x, flip_y);
    }
}

// 切换顶点颜色是否按预乘 Alpha（PMA）输出
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_premultiplied_alpha(
    instance: *mut SkeletonInstance,
    enabled: bool,
) {
    if let Some(inst) = unsafe { instance.as_mut() } {
        inst.set_premultiplied_alpha(enabled);
    }
}

// 查询指定绘制批次所属的插槽拆层编号（0 起，每经过一个 render_separators 拆层槽递增 1）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_command_part(
    instance: *const SkeletonInstance,
    cmd_index: u32,
) -> u32 {
    unsafe { instance.as_ref() }.map_or(0, |inst| inst.command_part(cmd_index as usize))
}
