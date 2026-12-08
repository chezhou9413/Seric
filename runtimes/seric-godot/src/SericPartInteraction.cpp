#include "SericNode2D.h"
#include <cmath>
#include <string>

using namespace godot;

//多轨道沿用同一份骨架状态，-1 清除指定轨道。
bool SericNode2D::set_track(int32_t track, int32_t animation, bool loop, float alpha, float mix) {
    if (!instance || track < 0 || animation < -1 || !std::isfinite(mix) || mix < 0 || !std::isfinite(alpha)
        || (animation >= 0 && uint32_t(animation) >= seric_skeleton_animation_count(skeleton))) return false;
    if (track == 0) { animation_index = animation; looping = loop; }
    seric_instance_set_track(instance, skeleton, track, animation, loop, alpha, mix);
    return true;
}

//定位主轨道时间并同步挂点，支持暂停或编辑器中的逐帧选择。
void SericNode2D::seek(double time) {
    if (!instance || !std::isfinite(time)) return;
    reset_physics();
    seric_instance_evaluate(instance, skeleton, float(time));
    seric_instance_build_render(instance, skeleton);
    emit_signal("pose_updated");
    queue_redraw();
}

//将 Godot 向下为正的坐标换成共享求解器的平面坐标。
PackedInt32Array SericNode2D::pick_slots(const Vector2& local_pos) const {
    PackedInt32Array result;
    if (!instance) return result;
    const auto count = seric_skeleton_slot_count(skeleton);
    result.resize(count);
    const auto hits = seric_instance_pick_slots(instance, skeleton, local_pos.x, -local_pos.y,
        reinterpret_cast<uint32_t*>(result.ptrw()), count);
    result.resize(hits);
    return result;
}

//立即更新显示，保持同一帧的时间和物理状态。
bool SericNode2D::highlight_slot(int32_t slot) {
    if (!seric_instance_highlight_slot(instance, slot)) return false;
    seric_instance_build_render(instance, skeleton);
    queue_redraw();
    return true;
}

//按骨架导出的原始插槽名查找索引，未命中返回 -1。
int32_t SericNode2D::find_slot_index(const String& slot_name) const {
    if (!skeleton) return -1;
    const uint32_t count = seric_skeleton_slot_count(skeleton);
    std::string buf;
    for (uint32_t i = 0; i < count; ++i) {
        const size_t len = seric_skeleton_name(skeleton, SERIC_SLOT, i, nullptr, 0);
        buf.resize(len + 1);
        seric_skeleton_name(skeleton, SERIC_SLOT, i, buf.data(), buf.size());
        if (String::utf8(buf.c_str(), static_cast<int64_t>(len)) == slot_name) {
            return static_cast<int32_t>(i);
        }
    }
    return -1;
}

//按插槽原名替换自定义 CanvasItem 材质（传空恢复默认材质，同材质复用于相邻插槽时自动合批）。
bool SericNode2D::set_slot_material(const String& slot_name, const Ref<Material>& material) {
    const int32_t idx = find_slot_index(slot_name);
    return idx >= 0 && set_slot_material_index(idx, material);
}

//按插槽编号替换自定义 CanvasItem 材质（传空恢复默认材质）。
bool SericNode2D::set_slot_material_index(int32_t slot_idx, const Ref<Material>& material) {
    if (!instance || !skeleton || slot_idx < 0) return false;
    uint32_t mat_id = 0;
    if (material.is_valid()) {
        for (const auto& kv : custom_materials) {
            if (kv.second == material) { mat_id = kv.first; break; }
        }
        if (mat_id == 0) {
            mat_id = next_custom_material_id++;
            custom_materials[mat_id] = material;
        }
    }
    if (!seric_instance_set_slot_material(instance, static_cast<uint32_t>(slot_idx), mat_id)) return false;
    seric_instance_build_render(instance, skeleton);
    queue_redraw();
    return true;
}

//清除全部插槽的自定义材质覆盖并恢复默认合批。
void SericNode2D::clear_slot_materials() {
    custom_materials.clear();
    next_custom_material_id = 1;
    if (!instance || !skeleton) return;
    seric_instance_clear_slot_materials(instance);
    seric_instance_build_render(instance, skeleton);
    queue_redraw();
}

//设置角色物理约束的风力偏移和重力倍数。
void SericNode2D::set_physics(bool enabled, float wind, float gravity) {
    if (instance) seric_instance_set_physics_params(instance, enabled, wind, gravity);
}

//额外位移使用骨架像素，右和上为正。
bool SericNode2D::translate_physics(float dx, float dy) {
    return instance && seric_instance_translate_physics(instance, dx, dy);
}

//传送或跳转后从当前位置重新开始积分。
void SericNode2D::reset_physics() {
    if (is_inside_tree()) previous_physics_position = get_global_position();
    if (instance) seric_instance_reset_physics(instance);
}
