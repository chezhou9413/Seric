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
| 构建与绘制 | build_render 之后读取 vertices、indices、commands。按命令顺序提交，从 index_offset 开始使用 index_count 个索引。command_dark_color 和 command_material 对应同一批次（材质 ID 为 0 表示默认材质）。顶点 RGBA 包含选中效果。 |
| 自定义材质 | `seric_instance_set_slot_material(pose, slot, material_id)` 为指定插槽绑定非零材质 ID（0 恢复默认），`seric_instance_clear_slot_materials` 清除全部覆盖。不同材质 ID 在下次 build_render 时自动打断合批，相邻同 ID 仍合并为单批。 |
| 多页图集 | texture_info 取得持久 ID 和尺寸。seric_skeleton_name 的 SERIC_TEXTURE_PATH 返回相对 SRB 的路径，SERIC_TEXTURE_NAME 返回显示名。纯色图块使用纹理 ID 0。 |
| 部件点选 | 调用 pick_slots 前先 build_render。坐标为角色局部像素，Y 向上。返回命中总数，最多写 capacity 项，顺序从前到后。capacity 设为 1 即可取最前者。新版引擎角色包还会排除透明像素。 |
| 主动选择 | highlight_slot 的参数为插槽编号或 -1，越界返回 false 并保留旧值。随后 build_render，画面中其余部件会淡化。需要自行绘制轮廓时，render_slot_ranges 会构建几何并返回每一插槽的索引起点和数量。 |
| 挂接与碰撞 | bone_world 返回角色空间仿射矩阵。先查插槽所属骨骼即可定位装备。point_world、bounding_box_vertices 和 bounding_box_hit_test 读取作者制作的 Point 和 BoundingBox，坐标同样在角色空间。 |
| 物理 | set_physics_params 接收开关、风力偏移和重力倍数。translate_physics 传入角色在场景里的位移。reset_physics 清除积分和待处理位移。 |
| 释放 | 各只读数组指针的有效期止于实例重建几何或释放。先 instance_free，再 skeleton_free。 |

在调用 `seric_instance_update` 前，将角色世界位置相对上一帧的差值转换到当前骨架的局部坐标，再调用 `seric_instance_translate_physics(instance, dx, dy)`。两个分量均为像素，X 向右，Y 向上。启用物理时，多次调用会累加位移，下一个有效物理步会消费一次。零时长的姿态刷新会保留待处理位移。传入非有限值或累加溢出会返回 `false`。角色瞬移后，同步宿主记录的上一帧位置并调用 `seric_instance_reset_physics`，即可从新位置开始模拟。

## 手动驱动与装备

`seric_instance_set_bone_target(instance, bone, flags, x, y, angle)` 接收角色空间的像素与角度。flags 的位 0 控制位置，位 1 控制旋转。传 0 交还给动画。世界矩阵和子骨在下一次 update 或 evaluate 时使用新目标。

`seric_instance_set_slot_attachment(instance, data, slot, name)` 使用 UTF-8 附件名，空串隐藏插槽，空指针恢复动画选择。无效名称返回 false 并保留当前选择。随后 update 并重新 build_render 即会显示结果。两个接口只修改当前实例。

## 轨道、事件与运行时换装

`seric_runtime_command(instance, skeleton, request, pixels, length)` 接收 UTF-8 JSON。成功后可用 `seric_reply_json` 读取结果，合图另用 `seric_reply_pixels` 读取二进制像素。两个指针都在 `seric_reply_free` 前有效。执行失败返回空指针，原因见 `seric_last_error`。每个实例独立保存队列、姿态覆盖和换装。对同一个实例的操作应在同一线程串行调用。

| op | 请求字段 | 结果与单位 |
| --- | --- | --- |
| `queue` | `track, animation, looping, alpha, mix, delay` | 延迟相对于当前片段结束或循环的下一圈末尾，负数提前切入。空轨正延迟等待起播。mix 为过渡秒数 |
| `getTrack` | `track` | 返回当前条目或 null，含 entry、animation、time、start、end、looping、speed、alpha、queued 和过渡时间 |
| `getQueue` / `clearQueue` | `track` | 按接播顺序列出后续动作，或取消后续动作。直接 set_track 会替换该轨的原队列 |
| `setTrackOptions` | `track, options` | options 的 time、start、end、speed、alpha、looping 可独立传入。时间以秒计，速度非负，权重为 0 至 1。speed 为 0 时暂停该轨 |
| `events` | 无 | 返回最近一次 update 的事件快照，每项含 kind、track、entry、animation、time |
| `boneTarget` | `bone, position, rotation` | 位置是角色空间像素对 [x,y]，角度为度。省略的通道恢复动画 |
| `boneChannels` | `bone, scale, shear` | 单骨骼的局部缩放和两轴斜切，均为两个数。斜切以度计 |
| `constraintMix` | `constraint, mix` | 单条 IK、变换、路径、物理或滑块约束使用 0 至 1 的混合量。null 恢复动画 |
| `slotTint` | `slot, color` | RGBA 各分量在 0 至 1 之间，与动画和附件颜色相乘。null 恢复 |
| `slotAttachment` | `slot, attachment` | 原名选择，空串隐藏，null 恢复 |
| `remap` | `slot, attachment, page, uv?, sourceUv?` | 把现有区域或网格的 UV 映射至纹理页。保留原权重、顶点和变形。page 为 null 时恢复原图 |
| `packAtlas` | `page, maxSize, padding, parts`，另传 pixels | 返回 width、height、regions，像素在 reply 的二进制缓冲。使用独立的非零页号；重打同页会替换该页的旧映射 |

骨骼、插槽、动作和约束都可以按原名或从零开始的索引指定。纹理页使用持久 ID。合图输入按 parts 顺序连接各张图片，行从上向下，像素为非预乘 RGBA8。每项含 slot、attachment、width、height 和可选的 sourceUv。UV 矩形为左上与右下角的归一化坐标，未指定源矩形时从模板附件读取。裁过边的网格可显式传入原图在源图集中的完整矩形。运行时按高度排架并在四边扩展像素，单页放不下时返回错误。

`kind` 的取值为 `start`、`interrupt`、`event`、`complete`、`end`、`dispose`。循环每圈触发一次 complete。被替换的未完成条目收到 interrupt，退场混合结束后发出 end 和 dispose。kind 为 event 时，marker 包含 time、name、int_value、float_value、string_value。重复播放同名动作时，可按 entry 区分。调用方可先用 `seric_playback_event_count` 判断本帧是否有事件，再复制到宿主回调。

`seric_track_clock` 读取单条轨道的时钟，空轨返回 -1。`seric_instance_sample_track` 供外部时间轴逐帧采样带权重的单轨，传 -1 释放。绝对时间定位不补发沿途的关键帧事件。`seric_instance_refresh` 重求当前姿态并保留事件快照。C 和 .NET 宿主自己管理绘制设备，上传新页时须使用返回的同一 page ID。
