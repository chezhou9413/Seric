#include "SericNode2D.h"
#include <cmath>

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
