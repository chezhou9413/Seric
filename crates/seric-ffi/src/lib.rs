// 丝线 Seric 跨语言 C ABI 导出层（供 .NET / Unity / UE / Godot 调用）

use seric_core::demo::create_demo_skeleton;
use seric_core::{
    RenderCommand, RenderVertex, SkeletonData, SkeletonInstance, build_render_data, decode_srb,
    from_json_str,
};
use std::cell::RefCell;
use std::ffi::{CString, c_char};
use std::ptr;
use std::slice;
mod character_api;

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

pub(crate) fn set_last_error(msg: impl Into<String>) {
    let raw = msg.into().replace('\0', " ");
    let cstr = CString::new(raw).unwrap_or_else(|_| CString::new("未知错误").unwrap());
    LAST_ERROR.with(|cell| *cell.borrow_mut() = Some(cstr));
}

pub(crate) fn clear_last_error() {
    LAST_ERROR.with(|cell| *cell.borrow_mut() = None);
}

// 供外部读取的骨骼世界仿射矩阵
#[repr(C)]
pub struct SericBoneTransform {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

// 获取当前线程最近一次失败的 UTF-8 错误描述，无错误返回空指针
#[unsafe(no_mangle)]
pub extern "C" fn seric_last_error() -> *const c_char {
    LAST_ERROR.with(|cell| match cell.borrow().as_ref() {
        Some(cstr) => cstr.as_ptr(),
        None => ptr::null(),
    })
}

// 创建内置演示骨架（便于各引擎首次接入验证）
#[unsafe(no_mangle)]
pub extern "C" fn seric_skeleton_create_demo() -> *mut SkeletonData {
    clear_last_error();
    Box::into_raw(Box::new(create_demo_skeleton()))
}

// 从 .srb 二进制字节流加载骨架模板
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_load_srb(data: *const u8, len: usize) -> *mut SkeletonData {
    clear_last_error();
    if data.is_null() || len == 0 {
        set_last_error("SRB 输入缓冲区为空");
        return ptr::null_mut();
    }
    let bytes = unsafe { slice::from_raw_parts(data, len) };
    match decode_srb(bytes) {
        Ok(skel) => Box::into_raw(Box::new(skel)),
        Err(err) => {
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

//浏览器写入的字符串、索引和查询缓冲统一按四字节对齐。
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn seric_web_alloc(bytes: usize) -> *mut u32 {
    let words = bytes.div_ceil(4).max(1);
    Box::into_raw(vec![0u32; words].into_boxed_slice()).cast::<u32>()
}

//释放同一模块分配的交换缓冲，长度须与申请时相同。
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_web_free(pointer: *mut u32, bytes: usize) {
    if !pointer.is_null() {
        let words = bytes.div_ceil(4).max(1);
        unsafe { drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(pointer, words))) };
    }
}

// 从 .seric UTF-8 JSON 文本加载骨架模板
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_load_json(
    data: *const u8,
    len: usize,
) -> *mut SkeletonData {
    clear_last_error();
    if data.is_null() || len == 0 {
        set_last_error("JSON 输入缓冲区为空");
        return ptr::null_mut();
    }
    let bytes = unsafe { slice::from_raw_parts(data, len) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        set_last_error("JSON 不是有效的 UTF-8 编码");
        return ptr::null_mut();
    };
    match from_json_str(text) {
        Ok(skel) => Box::into_raw(Box::new(skel)),
        Err(err) => {
            set_last_error(err);
            ptr::null_mut()
        }
    }
}

// 查询骨架中的骨骼数量
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_bone_count(skeleton: *const SkeletonData) -> u32 {
    if skeleton.is_null() {
        return 0;
    }
    unsafe { (*skeleton).bones.len() as u32 }
}

// 查询骨架中的动画数量
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_animation_count(skeleton: *const SkeletonData) -> u32 {
    if skeleton.is_null() {
        return 0;
    }
    unsafe { (*skeleton).animations.len() as u32 }
}

// 查询骨架中的皮肤数量
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_skin_count(skeleton: *const SkeletonData) -> u32 {
    if skeleton.is_null() {
        return 0;
    }
    unsafe { (*skeleton).skins.len() as u32 }
}

// 查询骨架中的插槽数量
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_slot_count(skeleton: *const SkeletonData) -> u32 {
    if skeleton.is_null() {
        return 0;
    }
    unsafe { (*skeleton).slots.len() as u32 }
}

// 查询骨架中的贴图数量（供多图集运行时按 texture_id 绑定对应贴图）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_texture_count(skeleton: *const SkeletonData) -> u32 {
    if skeleton.is_null() {
        return 0;
    }
    unsafe { (*skeleton).textures.len() as u32 }
}

// 查询指定下标贴图的 ID、宽高与名称
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_texture_info(
    skeleton: *const SkeletonData,
    index: u32,
    out_id: *mut u32,
    out_width: *mut u32,
    out_height: *mut u32,
    out_name_buf: *mut c_char,
    buf_len: usize,
) -> bool {
    if skeleton.is_null() {
        return false;
    }
    let skel = unsafe { &*skeleton };
    let Some(tex) = skel.textures.get(index as usize) else {
        return false;
    };
    unsafe {
        if !out_id.is_null() { *out_id = tex.id; }
        if !out_width.is_null() { *out_width = tex.width; }
        if !out_height.is_null() { *out_height = tex.height; }
        if !out_name_buf.is_null() && buf_len > 0 {
            let bytes = tex.name.as_bytes();
            let mut n = bytes.len().min(buf_len - 1);
            while !tex.name.is_char_boundary(n) { n -= 1; }
            ptr::copy_nonoverlapping(bytes.as_ptr(), out_name_buf.cast::<u8>(), n);
            *out_name_buf.add(n) = 0;
        }
    }
    true
}

// 切换播放实例的皮肤（负数表示使用默认附件）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_skin(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    skin_index: i32,
) {
    if instance.is_null() || skeleton.is_null() {
        return;
    }
    let idx = (skin_index >= 0).then_some(skin_index as usize);
    unsafe {
        (*instance).set_skin(&*skeleton, idx);
    }
}

// 批量叠加多套皮肤（按数组顺序叠放，后加入者覆盖同名插槽，同步激活专属约束）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_skins(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    skin_indices: *const i32,
    count: u32,
) {
    if instance.is_null() || skeleton.is_null() {
        return;
    }
    let list: Vec<usize> = if skin_indices.is_null() || count == 0 {
        Vec::new()
    } else {
        unsafe { slice::from_raw_parts(skin_indices, count as usize) }
            .iter()
            .filter_map(|&i| (i >= 0).then_some(i as usize))
            .collect()
    };
    unsafe {
        (*instance).set_skins(&*skeleton, &list);
    }
}

// 释放骨架模板
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_skeleton_free(skeleton: *mut SkeletonData) {
    if !skeleton.is_null() {
        unsafe {
            drop(Box::from_raw(skeleton));
        }
    }
}

// 基于骨架模板创建运行时播放实例
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_create(
    skeleton: *const SkeletonData,
) -> *mut SkeletonInstance {
    clear_last_error();
    if skeleton.is_null() {
        set_last_error("骨架指针为空");
        return ptr::null_mut();
    }
    let inst = SkeletonInstance::new(unsafe { &*skeleton });
    Box::into_raw(Box::new(inst))
}

// 释放运行时播放实例
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_free(instance: *mut SkeletonInstance) {
    if !instance.is_null() {
        unsafe {
            drop(Box::from_raw(instance));
        }
    }
}

// 切换实例主轨道（Track 0）播放的动画（负数表示切回装配姿态）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_animation(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    anim_index: i32,
    looping: bool,
) {
    if instance.is_null() || skeleton.is_null() {
        return;
    }
    let idx = (anim_index >= 0).then_some(anim_index as usize);
    unsafe {
        (*instance).set_animation(&*skeleton, idx, looping);
    }
}

// 设置指定轨道的动画叠加权重与平滑过渡时长（秒）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_track(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    track_index: u32,
    anim_index: i32,
    looping: bool,
    alpha: f32,
    mix_duration: f32,
) {
    if instance.is_null() || skeleton.is_null() {
        return;
    }
    let idx = (anim_index >= 0).then_some(anim_index as usize);
    unsafe {
        (*instance).set_track(&*skeleton, track_index as usize, idx, looping, alpha, mix_duration);
    }
}

// 查询本帧 update 触发的事件数量
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_event_count(instance: *const SkeletonInstance) -> u32 {
    if instance.is_null() {
        return 0;
    }
    unsafe { (*instance).triggered_events.len() as u32 }
}

// 将本帧触发的第 event_index 个事件名写入调用方缓冲区（UTF-8 以 \0 结尾），返回写入字节数
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_event_name(
    instance: *const SkeletonInstance,
    event_index: u32,
    out_buf: *mut c_char,
    buf_len: usize,
) -> usize {
    if instance.is_null() {
        return 0;
    }
    let inst = unsafe { &*instance };
    let Some(ev) = inst.triggered_events.get(event_index as usize) else {
        return 0;
    };
    let bytes = ev.name.as_bytes();
    if out_buf.is_null() || buf_len == 0 { return bytes.len(); }
    let mut copy_len = bytes.len().min(buf_len - 1);
    while !ev.name.is_char_boundary(copy_len) { copy_len -= 1; }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out_buf.cast::<u8>(), copy_len);
        *out_buf.add(copy_len) = 0;
    }
    copy_len
}

// 按增量时间推进动画并更新全部骨骼世界矩阵
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_update(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    dt: f32,
) {
    if instance.is_null() || skeleton.is_null() {
        return;
    }
    unsafe {
        (*instance).update(&*skeleton, dt);
    }
}

// 直接采样到指定时间并更新世界矩阵
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_evaluate(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
    time: f32,
) {
    if instance.is_null() || skeleton.is_null() {
        return;
    }
    unsafe {
        (*instance).evaluate_at(&*skeleton, time);
    }
}

// 生成当前帧的顶点、索引与合批绘制命令
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_build_render(
    instance: *mut SkeletonInstance,
    skeleton: *const SkeletonData,
) {
    if instance.is_null() || skeleton.is_null() {
        return;
    }
    unsafe {
        build_render_data(&*skeleton, &mut *instance);
    }
}

//绘制时同步写入每个插槽的索引起点和数量，供场景编辑器拾取真实可见图块。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_render_slot_ranges(
    instance: *mut SkeletonInstance, skeleton: *const SkeletonData, ranges: *mut [u32; 2], slot_count: u32,
) {
    if instance.is_null() || skeleton.is_null() || ranges.is_null() { return; }
    unsafe {
        seric_core::render::build_render_with_slot_ranges(&*skeleton, &mut *instance,
            slice::from_raw_parts_mut(ranges, slot_count as usize));
    }
}

// 获取当前帧只读顶点数组指针与长度
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_vertices(
    instance: *const SkeletonInstance,
    out_count: *mut u32,
) -> *const RenderVertex {
    if instance.is_null() {
        if !out_count.is_null() {
            unsafe { *out_count = 0 };
        }
        return ptr::null();
    }
    let inst = unsafe { &*instance };
    if !out_count.is_null() {
        unsafe { *out_count = inst.vertices.len() as u32 };
    }
    inst.vertices.as_ptr()
}

// 获取当前帧只读三角形索引数组指针与长度
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_indices(
    instance: *const SkeletonInstance,
    out_count: *mut u32,
) -> *const u32 {
    if instance.is_null() {
        if !out_count.is_null() {
            unsafe { *out_count = 0 };
        }
        return ptr::null();
    }
    let inst = unsafe { &*instance };
    if !out_count.is_null() {
        unsafe { *out_count = inst.indices.len() as u32 };
    }
    inst.indices.as_ptr()
}

// 获取当前帧合批绘制指令数组指针与长度
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_commands(
    instance: *const SkeletonInstance,
    out_count: *mut u32,
) -> *const RenderCommand {
    if instance.is_null() {
        if !out_count.is_null() {
            unsafe { *out_count = 0 };
        }
        return ptr::null();
    }
    let inst = unsafe { &*instance };
    if !out_count.is_null() {
        unsafe { *out_count = inst.commands.len() as u32 };
    }
    inst.commands.as_ptr()
}

// 读取指定骨骼的世界仿射矩阵（可用于在引擎中挂接粒子或武器）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_bone_world(
    instance: *const SkeletonInstance,
    bone_index: u32,
    out_transform: *mut SericBoneTransform,
) -> bool {
    if instance.is_null() || out_transform.is_null() {
        return false;
    }
    let inst = unsafe { &*instance };
    let Some(&m) = inst.world_transforms.get(bone_index as usize) else {
        return false;
    };
    unsafe {
        *out_transform = SericBoneTransform {
            a: m.a,
            b: m.b,
            c: m.c,
            d: m.d,
            tx: m.tx,
            ty: m.ty,
        };
    }
    true
}

// 读取指定合批绘制命令对应的双色染色暗部 RGB（与 seric_instance_commands 下标对齐）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_command_dark_color(
    instance: *const SkeletonInstance,
    cmd_index: u32,
    out_r: *mut f32,
    out_g: *mut f32,
    out_b: *mut f32,
) -> bool {
    if instance.is_null() {
        return false;
    }
    let inst = unsafe { &*instance };
    let Some(&c) = inst.command_dark_colors.get(cmd_index as usize) else {
        return false;
    };
    unsafe {
        if !out_r.is_null() {
            *out_r = c.r;
        }
        if !out_g.is_null() {
            *out_g = c.g;
        }
        if !out_b.is_null() {
            *out_b = c.b;
        }
    }
    true
}

// 为指定插槽绑定自定义材质 ID（0 恢复默认材质；非零值在下次 build_render 时自动打断合批）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_slot_material(
    instance: *mut SkeletonInstance,
    slot_index: u32,
    material_id: u32,
) -> bool {
    let Some(inst) = (unsafe { instance.as_mut() }) else {
        return false;
    };
    inst.set_slot_material(slot_index as usize, material_id)
}

// 清除实例上全部插槽的自定义材质覆盖（下次 build_render 恢复默认合批）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_clear_slot_materials(instance: *mut SkeletonInstance) {
    if let Some(inst) = unsafe { instance.as_mut() } {
        inst.clear_slot_materials();
    }
}

// 读取指定合批绘制命令对应的自定义材质 ID（与 seric_instance_commands 下标对齐；0 为默认材质）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_command_material(
    instance: *const SkeletonInstance,
    cmd_index: u32,
) -> u32 {
    let Some(inst) = (unsafe { instance.as_ref() }) else {
        return 0;
    };
    inst.command_material(cmd_index as usize)
}

//提交宿主平移，单位为骨架像素，正方向为右和上。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_translate_physics(instance: *mut SkeletonInstance, dx: f32, dy: f32) -> bool {
    unsafe { instance.as_mut() }.is_some_and(|inst| inst.translate_physics(dx, dy))
}

//重置实例中全部物理弹簧约束的惯性状态（切换角色姿态或瞬移时调用）。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_reset_physics(instance: *mut SkeletonInstance) {
    if instance.is_null() {
        return;
    }
    unsafe {
        (*instance).reset_physics();
    }
}

// 配置实例的物理开关、全局附加风力与重力缩放系数
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_set_physics_params(
    instance: *mut SkeletonInstance,
    enabled: bool,
    wind_offset: f32,
    gravity_scale: f32,
) {
    if instance.is_null() {
        return;
    }
    let inst = unsafe { &mut *instance };
    inst.physics_enabled = enabled;
    inst.physics_wind_offset = wind_offset;
    inst.physics_gravity_scale = gravity_scale;
}

// 查询指定插槽上挂点附件的世界坐标与旋转角（度）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_point_world(
    instance: *const SkeletonInstance,
    skeleton: *const SkeletonData,
    slot_index: u32,
    out_x: *mut f32,
    out_y: *mut f32,
    out_rotation_deg: *mut f32,
) -> bool {
    if instance.is_null() || skeleton.is_null() {
        return false;
    }
    let inst = unsafe { &*instance };
    let skel = unsafe { &*skeleton };
    let Some((pos, rot)) = inst.evaluate_point_world(skel, slot_index as usize) else {
        return false;
    };
    unsafe {
        if !out_x.is_null() { *out_x = pos.x; }
        if !out_y.is_null() { *out_y = pos.y; }
        if !out_rotation_deg.is_null() { *out_rotation_deg = rot; }
    }
    true
}

// 检测世界坐标点是否落入指定插槽的碰撞框多边形内
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_bounding_box_hit_test(
    instance: *const SkeletonInstance,
    skeleton: *const SkeletonData,
    slot_index: u32,
    world_x: f32,
    world_y: f32,
) -> bool {
    if instance.is_null() || skeleton.is_null() {
        return false;
    }
    let inst = unsafe { &*instance };
    let skel = unsafe { &*skeleton };
    inst.hit_test_bounding_box(skel, slot_index as usize, seric_core::Vec2::new(world_x, world_y))
}

//读取当前碰撞轮廓的世界坐标。容量以顶点数表示，缓冲不足时仅返回所需数量。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seric_instance_bounding_box_vertices(
    instance: *const SkeletonInstance, skeleton: *const SkeletonData, slot: u32, out_xy: *mut f32, capacity: u32,
) -> u32 {
    if instance.is_null() || skeleton.is_null() { return 0; }
    let (inst, data) = unsafe { (&*instance, &*skeleton) };
    let Some(seric_core::Attachment::BoundingBox(bbox)) = inst.resolve_attachment(data, slot as usize) else { return 0; };
    let n = bbox.polygon.len() as u32;
    if out_xy.is_null() || capacity < n { return n; }
    let Some(vertices) = inst.evaluate_bounding_box_world(data, slot as usize) else { return 0; };
    let out = unsafe { std::slice::from_raw_parts_mut(out_xy, vertices.len() * 2) };
    for (xy, p) in out.chunks_exact_mut(2).zip(vertices) { xy.copy_from_slice(&[p.x, p.y]); }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::{Attachment, BlendMode, BoundingBoxAttachment, Color, PointAttachment, SlotData, Vec2, encode_srb};

    //编号相距很远的轨道只占用两个条目，取消叠加后主轨道继续播放。
    #[test]
    fn sparse_tracks_preserve_playback_order_and_primary() {
        let skeleton = create_demo_skeleton();
        let mut instance = SkeletonInstance::new(&skeleton);
        unsafe {
            seric_instance_set_track(&mut instance, &skeleton, u32::MAX, 1, true, 0.5, 0.0);
            seric_instance_update(&mut instance, &skeleton, 1.0 / 60.0);
            assert_eq!(instance.tracks.keys().copied().collect::<Vec<_>>(), [0, u32::MAX as usize]);
            assert!(instance.tracks.values().all(|track| track.time > 0.0));
            seric_instance_set_track(&mut instance, &skeleton, u32::MAX, -1, true, 1.0, 0.0);
        }
        assert_eq!(instance.tracks.len(), 1);
        assert_eq!(instance.current_animation, Some(0));
    }

    #[test]
    fn ffi_multi_skin_point_and_bbox_roundtrip() {
        let mut skel = create_demo_skeleton();
        let pt_slot = skel.slots.len() as u32;
        skel.slots.push(SlotData {
            name: "socket".into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Point(PointAttachment {
                name: "socket".into(),
                x: 15.0,
                y: 5.0,
                rotation: 20.0,
                color: Color::WHITE,
            })),
            extra_attachments: Vec::new(),
        });
        let bb_slot = skel.slots.len() as u32;
        skel.slots.push(SlotData {
            name: "box".into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::BoundingBox(BoundingBoxAttachment {
                name: "box".into(),
                polygon: vec![Vec2::new(-10.0, -10.0), Vec2::new(10.0, -10.0), Vec2::new(10.0, 10.0), Vec2::new(-10.0, 10.0)],
                weights: Vec::new(),
                color: Color::WHITE,
            })),
            extra_attachments: Vec::new(),
        });
        let srb = encode_srb(&skel).unwrap();
        unsafe {
            let s = seric_skeleton_load_srb(srb.as_ptr(), srb.len());
            assert!(!s.is_null());
            assert_eq!(seric_skeleton_slot_count(s), skel.slots.len() as u32);
            let inst = seric_instance_create(s);
            let skins = [0i32, 1i32];
            seric_instance_set_skins(inst, s, skins.as_ptr(), skins.len() as u32);
            seric_instance_evaluate(inst, s, 0.0);
            let mut bm = SericBoneTransform { a: 0.0, b: 0.0, c: 0.0, d: 0.0, tx: 0.0, ty: 0.0 };
            assert!(seric_instance_bone_world(inst, 0, &mut bm));
            let (mut px, mut py, mut pr) = (0.0, 0.0, 0.0);
            assert!(seric_instance_point_world(inst, s, pt_slot, &mut px, &mut py, &mut pr));
            assert!(seric_instance_bounding_box_hit_test(inst, s, bb_slot, bm.tx, bm.ty));
            assert!(!seric_instance_bounding_box_hit_test(inst, s, bb_slot, bm.tx + 99.0, bm.ty));
            let need = character_api::seric_skeleton_meta_json(s, ptr::null_mut(), 0);
            assert!(need > 0);
            let mut buf = vec![0u8; need + 1];
            let written = character_api::seric_skeleton_meta_json(s, buf.as_mut_ptr().cast(), buf.len());
            assert_eq!(written, need);
            assert_eq!(buf[need], 0);
            let meta = std::str::from_utf8(&buf[..need]).unwrap();
            assert!(meta.contains("\"bones\"") && meta.contains("\"slots\"") && meta.contains("\"update_order\""));
            seric_instance_free(inst);
            seric_skeleton_free(s);
        }
    }

    // 验证 C FFI 按插槽设置/清除自定义材质 ID 及查询批次材质 ID 的往返行为
    #[test]
    fn ffi_slot_material_override_roundtrip() {
        let skel = create_demo_skeleton();
        let mut inst = SkeletonInstance::new(&skel);
        unsafe {
            seric_instance_evaluate(&mut inst, &skel, 0.0);
            seric_instance_build_render(&mut inst, &skel);
            let mut base_cmds = 0u32;
            let _ = seric_instance_commands(&inst, &mut base_cmds);
            assert!(base_cmds >= 1);
            assert_eq!(seric_instance_command_material(&inst, 0), 0);

            assert!(!seric_instance_set_slot_material(&mut inst, 9999, 42));
            assert!(seric_instance_set_slot_material(&mut inst, 0, 42));
            seric_instance_build_render(&mut inst, &skel);
            let mut split_cmds = 0u32;
            let _ = seric_instance_commands(&inst, &mut split_cmds);
            assert!(split_cmds >= 1);
            assert!(
                (0..split_cmds).any(|i| seric_instance_command_material(&inst, i) == 42),
                "应至少存在一个材质 ID 为 42 的绘制批次"
            );

            seric_instance_clear_slot_materials(&mut inst);
            seric_instance_build_render(&mut inst, &skel);
            let mut restored_cmds = 0u32;
            let _ = seric_instance_commands(&inst, &mut restored_cmds);
            assert_eq!(restored_cmds, base_cmds);
            assert!((0..restored_cmds).all(|i| seric_instance_command_material(&inst, i) == 0));
        }
    }
}
mod runtime_api;
