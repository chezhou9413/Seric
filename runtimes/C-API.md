# Seric C99 与 C++ 角色 API

在 C 或 C++ 中包含 `seric.h`，链接同一平台运行时。Win64 提供 MSVC 的 .lib 和 MinGW 的 .dll.a。struct 布局和所有函数原型见发行包的 `include/seric.h`。Rust 宿主也可以直接使用 seric-core 的 SkeletonData、SkeletonInstance、build_render_data 和 picking::pick_slots。

## 资源、名称与播放

1. 将 SRB 文件的字节交给 `seric_skeleton_load_srb`。返回空指针表示失败，`seric_last_error()` 给出当前线程的 UTF-8 诊断。也可用 `seric_skeleton_load_json` 加载 Seric 工程 JSON。
2. 使用 `seric_skeleton_*_count` 和 `seric_skeleton_name` 遍历骨骼、插槽、动作及皮肤。名称种类为 SERIC_BONE、SERIC_SLOT、SERIC_ANIMATION、SERIC_SKIN。将输出指针设为 NULL 可查询完整字节数，再准备长度加一的缓冲。`seric_skeleton_parent` 查询骨骼的父节点或插槽所属骨骼，根骨骼返回 -1。
3. 每个角色实例单独调用 `seric_instance_create`。模板可共享，需存活至所有实例释放。同一实例的更新、查询和渲染在同一线程按顺序执行。
4. `seric_instance_set_track(pose,data,track,anim,loop,alpha,mix_seconds)` 播放动作。0 为主轨，较高轨用于叠加，动作编号 -1 清除该轨。`seric_instance_set_skins` 按顺序叠加皮肤，后项优先；传 NULL 和 0 恢复默认附件。

```c
#include "seric.h"
#include <stdlib.h>

/* 把本帧位置处的最前插槽选中，返回它的编号。 */
int pick_part(SericInstance *pose, const SericSkeleton *asset, float x, float y) {
    uint32_t top = 0;
    uint32_t count = seric_instance_pick_slots(pose, asset, x, y, &top, 1);
    int selected = count ? (int)top : -1;
    seric_instance_highlight_slot(pose, selected);
    seric_instance_build_render(pose, asset);
    return selected;
}
```

## 每帧调用顺序

| 环节 | 接口与约定 |
| --- | --- |
| 推进或定位 | `seric_instance_update(pose,data,dt)` 以秒推进。定位主轨时调用 reset_physics 和 evaluate。主轨从对应绝对时间求值。 |
| 事件 | event_count 和 event_name 给出最近一次 update 的事件，下一次 update 会替换列表。event_name 支持 NULL 查询完整长度，给定缓冲时返回实际写入字节数。 |
| 构建与绘制 | build_render 之后读取 vertices、indices、commands。按命令顺序提交，从 index_offset 开始使用 index_count 个索引。command_dark_color 对应同一批次。顶点 RGBA 包含选中效果。 |
| 多页图集 | texture_info 取得持久 ID 和尺寸。seric_skeleton_name 的 SERIC_TEXTURE_PATH 返回相对 SRB 的路径，SERIC_TEXTURE_NAME 返回显示名。纯色图块使用纹理 ID 0。 |
| 部件点选 | 调用 pick_slots 前先 build_render。坐标为角色局部像素，Y 向上。返回命中总数，最多写 capacity 项，顺序从前到后。capacity 设为 1 即可取最前者。新版引擎角色包还会排除透明像素。 |
| 主动选择 | highlight_slot 的参数为插槽编号或 -1，越界返回 false 并保留旧值。随后 build_render，画面中其余部件会淡化。需要自行绘制轮廓时，render_slot_ranges 会构建几何并返回每一插槽的索引起点和数量。 |
| 挂接与碰撞 | bone_world 返回角色空间仿射矩阵。先查插槽所属骨骼即可定位装备。point_world、bounding_box_vertices 和 bounding_box_hit_test 读取作者制作的 Point 和 BoundingBox，坐标同样在角色空间。 |
| 物理 | set_physics_params 接收开关、风力偏移和重力倍数。reset_physics 清除积分。 |
| 释放 | 各只读数组指针的有效期止于实例重建几何或释放。先 instance_free，再 skeleton_free。 |

## 手动驱动与装备

`seric_instance_set_bone_target(instance, bone, flags, x, y, angle)` 接收角色空间的像素与角度。flags 的位 0 控制位置，位 1 控制旋转。传 0 交还给动画。世界矩阵和子骨在下一次 update 或 evaluate 时使用新目标。

`seric_instance_set_slot_attachment(instance, data, slot, name)` 使用 UTF-8 附件名，空串隐藏插槽，空指针恢复动画选择。无效名称返回 false 并保留当前选择。随后 update 并重新 build_render 即会显示结果。两个接口只修改当前实例。
