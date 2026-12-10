/* 丝线 Seric C99 跨语言接口头文件（适用于 C/C++ / UE / Godot / .NET P/Invoke） */
#ifndef SERIC_H
#define SERIC_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct SericSkeleton SericSkeleton;
typedef struct SericInstance SericInstance;

/* 混合模式编号：0=Normal, 1=Additive, 2=Multiply, 3=Screen */
typedef struct SericVertex {
    float x, y;
    float u, v;
    float r, g, b, a;
} SericVertex;

typedef struct SericRenderCommand {
    uint32_t texture_id;
    uint32_t blend_mode;
    uint32_t index_offset;
    uint32_t index_count;
} SericRenderCommand;

typedef struct SericBoneTransform {
    float a, b, c, d;
    float tx, ty;
} SericBoneTransform;

const char* seric_last_error(void);

SericSkeleton* seric_skeleton_create_demo(void);
SericSkeleton* seric_skeleton_load_srb(const uint8_t* data, size_t len);
SericSkeleton* seric_skeleton_load_json(const uint8_t* data, size_t len);
uint32_t seric_skeleton_bone_count(const SericSkeleton* skeleton);
uint32_t seric_skeleton_slot_count(const SericSkeleton* skeleton);
uint32_t seric_skeleton_animation_count(const SericSkeleton* skeleton);
uint32_t seric_skeleton_skin_count(const SericSkeleton* skeleton);
uint32_t seric_skeleton_texture_count(const SericSkeleton* skeleton);
uint32_t seric_skeleton_constraint_count(const SericSkeleton* skeleton);
uint32_t seric_skeleton_blend_pad_count(const SericSkeleton* skeleton);
float seric_skeleton_animation_duration(const SericSkeleton* skeleton, uint32_t anim_index);
enum SericNameKind {
    SERIC_BONE = 0,
    SERIC_SLOT = 1,
    SERIC_ANIMATION = 2,
    SERIC_SKIN = 3,
    SERIC_TEXTURE_PATH = 4,
    SERIC_TEXTURE_NAME = 5,
    SERIC_CONSTRAINT = 6,
    SERIC_BLEND_PAD = 7,
    SERIC_SM_STATE = 8,
    SERIC_SM_PARAM = 9
};
/* 返回完整 UTF-8 字节数，不含结尾零。传空指针可以查询所需长度。 */
size_t seric_skeleton_name(const SericSkeleton* skeleton, uint32_t kind, uint32_t index, char* out, size_t capacity);
/* 骨骼的父骨骼或插槽的所属骨骼，根骨骼或无效索引返回 -1。 */
int32_t seric_skeleton_parent(const SericSkeleton* skeleton, uint32_t kind, uint32_t index);
/* 返回骨架索引元数据 UTF-8 JSON 字节数（不含结尾零），传空指针可查询所需长度。 */
size_t seric_skeleton_meta_json(const SericSkeleton* skeleton, char* out, size_t capacity);
bool seric_skeleton_texture_info(const SericSkeleton* skeleton, uint32_t index, uint32_t* out_id, uint32_t* out_width, uint32_t* out_height, char* out_name_buf, size_t buf_len);
void seric_skeleton_free(SericSkeleton* skeleton);

SericInstance* seric_instance_create(const SericSkeleton* skeleton);
void seric_instance_free(SericInstance* instance);
/* 角色空间像素与角度。flags 的位 0 驱动位置，位 1 驱动旋转，0 归还给动画。 */
bool seric_instance_set_bone_target(SericInstance* instance, uint32_t bone, uint32_t flags, float x, float y, float angle);
/* UTF-8 附件名，空串隐藏原图，NULL 恢复动画；未知名称返回 false。 */
bool seric_instance_set_slot_attachment(SericInstance* instance, const SericSkeleton* skeleton, uint32_t slot, const char* name);
void seric_instance_set_skin(SericInstance* instance, const SericSkeleton* skeleton, int32_t skin_index);
void seric_instance_set_skins(SericInstance* instance, const SericSkeleton* skeleton, const int32_t* skin_indices, uint32_t count);
void seric_instance_set_animation(SericInstance* instance, const SericSkeleton* skeleton, int32_t anim_index, bool looping);
void seric_instance_set_track(SericInstance* instance, const SericSkeleton* skeleton, uint32_t track_index, int32_t anim_index, bool looping, float alpha, float mix_duration);
void seric_instance_update(SericInstance* instance, const SericSkeleton* skeleton, float dt);
void seric_instance_evaluate(SericInstance* instance, const SericSkeleton* skeleton, float time);
void seric_instance_build_render(SericInstance* instance, const SericSkeleton* skeleton);
/* 每个插槽的两个 uint32_t 分别记录首个索引与索引数量。 */
void seric_instance_render_slot_ranges(SericInstance* instance, const SericSkeleton* skeleton, uint32_t (*ranges)[2], uint32_t slot_count);
/* 使用最近一次 build_render 的结果；角色局部坐标 Y 向上，命中结果从前到后。 */
uint32_t seric_instance_pick_slots(const SericInstance* instance, const SericSkeleton* skeleton, float x, float y, uint32_t* out, uint32_t capacity);
/* 选中插槽编号，传 -1 清除。下次 build_render 应用。 */
bool seric_instance_highlight_slot(SericInstance* instance, int32_t slot);
/* 为插槽绑定自定义材质 ID（0 恢复默认）；非零值在下次 build_render 时自动打断合批。 */
bool seric_instance_set_slot_material(SericInstance* instance, uint32_t slot_index, uint32_t material_id);
void seric_instance_clear_slot_materials(SericInstance* instance);

uint32_t seric_instance_event_count(const SericInstance* instance);
size_t seric_instance_event_name(const SericInstance* instance, uint32_t event_index, char* out_buf, size_t buf_len);

const SericVertex* seric_instance_vertices(const SericInstance* instance, uint32_t* out_count);
const uint32_t* seric_instance_indices(const SericInstance* instance, uint32_t* out_count);
const SericRenderCommand* seric_instance_commands(const SericInstance* instance, uint32_t* out_count);
bool seric_instance_command_dark_color(const SericInstance* instance, uint32_t cmd_index, float* out_r, float* out_g, float* out_b);
/* 读取绘制命令对应的自定义材质 ID（与 seric_instance_commands 下标对齐，0 表示默认材质）。 */
uint32_t seric_instance_command_material(const SericInstance* instance, uint32_t cmd_index);
bool seric_instance_bone_world(const SericInstance* instance, uint32_t bone_index, SericBoneTransform* out_transform);
bool seric_instance_point_world(const SericInstance* instance, const SericSkeleton* skeleton, uint32_t slot_index, float* out_x, float* out_y, float* out_rotation_deg);
bool seric_instance_bounding_box_hit_test(const SericInstance* instance, const SericSkeleton* skeleton, uint32_t slot_index, float world_x, float world_y);
uint32_t seric_instance_bounding_box_vertices(const SericInstance* instance, const SericSkeleton* skeleton, uint32_t slot_index, float* out_xy, uint32_t vertex_capacity);
void seric_instance_reset_physics(SericInstance* instance);
//提交骨架局部像素位移（右、上为正），在下一个物理步产生惯性。
bool seric_instance_translate_physics(SericInstance* instance, float dx, float dy);
/* 跨宿主控制。请求为 UTF-8 JSON，图像为从上向下的 RGBA8；返回空指针时读取 seric_last_error。 */
typedef struct SericReply SericReply;
/* 运行时跨骨架动作重定向：返回合并后的新骨架（由 seric_skeleton_free 释放），options_json 传 NULL 使用全自动映射与默认选项。 */
SericSkeleton* seric_skeleton_retarget_animations(const SericSkeleton* source, const SericSkeleton* target, const char* options_json);
/* 预览两个骨架的自动映射表与估算身高比例（由 seric_reply_json 读取、seric_reply_free 释放）。 */
SericReply* seric_skeleton_retarget_preview(const SericSkeleton* source, const SericSkeleton* target);
SericReply* seric_runtime_command(SericInstance* instance, const SericSkeleton* skeleton, const char* request, const uint8_t* pixels, size_t size);
const char* seric_reply_json(const SericReply* reply);
const uint8_t* seric_reply_pixels(const SericReply* reply, size_t* size);
void seric_reply_free(SericReply* reply);
size_t seric_playback_event_count(const SericInstance* instance);
int32_t seric_track_clock(const SericInstance* instance, uint32_t track, float* time, uint32_t* looping);
bool seric_instance_sample_track(SericInstance* instance, const SericSkeleton* skeleton, uint32_t track, int32_t animation, float seconds, float alpha);
//设置实例上的混合盘坐标与状态机输入。
bool seric_instance_set_blend_pad(SericInstance* instance, const SericSkeleton* skeleton, uint32_t pad_index, float x, float y);
bool seric_instance_clear_blend_pad(SericInstance* instance, uint32_t pad_index);
bool seric_instance_sm_set_float(SericInstance* instance, const char* param_utf8, float value);
bool seric_instance_sm_set_bool(SericInstance* instance, const char* param_utf8, bool value);
bool seric_instance_sm_fire_trigger(SericInstance* instance, const char* trigger_utf8);
//先推进状态机，再用同一帧的时间差调用 seric_instance_update。
bool seric_instance_sm_step(SericInstance* instance, const SericSkeleton* skeleton, float dt);
bool seric_instance_sm_reset(SericInstance* instance, const SericSkeleton* skeleton);
void seric_instance_sm_set_facing(SericInstance* instance, int32_t facing_x);
int32_t seric_instance_sm_active_state_index(const SericInstance* instance);
size_t seric_instance_sm_active_state(const SericInstance* instance, const SericSkeleton* skeleton, char* out, size_t capacity);
void seric_instance_refresh(SericInstance* instance, const SericSkeleton* skeleton);
void seric_instance_reset(SericInstance* instance, const SericSkeleton* skeleton);
void seric_instance_clear_vfx(SericInstance* instance);
bool seric_instance_bounds(const SericInstance* instance, float* out_min_x, float* out_min_y, float* out_max_x, float* out_max_y);
void seric_instance_set_physics_params(SericInstance* instance, bool enabled, float wind_offset, float gravity_scale);
void seric_instance_set_physics_wind_angle(SericInstance* instance, float angle_deg);
bool seric_instance_rotate_physics(SericInstance* instance, float origin_x, float origin_y, float degrees);
bool seric_instance_set_empty_track(SericInstance* instance, const SericSkeleton* skeleton, uint32_t track, float mix_duration);
bool seric_instance_set_time_scale(SericInstance* instance, float scale);
void seric_instance_set_flip(SericInstance* instance, bool flip_x, bool flip_y);
void seric_instance_set_premultiplied_alpha(SericInstance* instance, bool enabled);
uint32_t seric_instance_command_part(const SericInstance* instance, uint32_t cmd_index);
uint32_t seric_batch_update(SericInstance* const* instances, const SericSkeleton* const* skeletons, uint32_t count, float dt, bool build_render);

#ifdef __cplusplus
}
#endif

#endif /* SERIC_H */
