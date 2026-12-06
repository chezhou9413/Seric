# Seric .NET 8 角色 API

引用 `Seric.Runtime.dll`，将与应用架构匹配的 `seric_ffi.dll`、`libseric_ffi.so` 或 `libseric_ffi.dylib` 放进应用输出目录。使用同一发行包里的托管程序集和原生库。图集使用相对于 SRB 的路径，宿主负责绘制。

```csharp
using Seric.Runtime;

using var asset = SericSkeleton.LoadSrb(File.ReadAllBytes("characters/Demo/Demo.srb"));
using var actor = new SericPlayer(asset);
actor.OnEventTriggered += name => Console.WriteLine(name);
actor.TryPlay("待机呼吸");
Console.WriteLine(string.Join(", ", asset.AnimationNames));
if (asset.SkinNames.Count > 0) actor.TrySetSkins(asset.SkinNames.Take(2).ToArray());

//在游戏的逐帧回调里传入真实时间步长，再按 GetCommands 的顺序提交网格。
actor.Update(1f / 60);
if (actor.TryGetSlotTransform("剑柄", out var mount))
    Console.WriteLine($"挂点 ({mount.Tx}, {mount.Ty})");

//x、y 为输入系统换算后的角色局部坐标，此例取角色原点。
var hits = actor.PickSlots(0, 0);
actor.HighlightSlot(hits.FirstOrDefault());
```

## 资源与实例

| 成员 | 语义 |
| --- | --- |
| `SericSkeleton.LoadSrb(bytes)`、`CreateDemo()` | 创建只读资源，资源损坏抛出携带原生诊断的异常。多个 SericPlayer 可共享同一资源。 |
| `AnimationNames`、`SkinNames`、`BoneNames`、`SlotNames` | 按导出索引排列的只读原名列表。对应的 FindAnimation、FindSkin、FindBone、FindSlot 在未找到时返回 -1。 |
| `BoneParents`、`SlotBones`、`Textures` | 可以构造自己的角色浏览器。根骨骼的父编号为 -1；每页图集公开持久 Id、Name、Path、Width、Height。 |
| `TryPlay(name, looping, mixDuration, track, alpha)`、`Play(index,…)`、`ClearTrack(track)` | 主轨为 0。过渡单位为秒，较高轨道可叠加动作；未知名称返回 false 并保留播放状态。 |
| `TrySetSkins(params string[])`、`SetSkins(indices)`、`SetSkin(index)` | 后面的皮肤覆盖冲突项；命名入口校验整套后生效。空数组恢复默认附件。 |
| `Update(dt)`、`Seek(seconds)` | 逐帧推进或定位主轨，几何和挂点随后可读。Seek 重置主轨过渡与物理，保持其他轨道各自时钟。 |
| `PickSlots(x,y)`、`HighlightSlot(name)`、`HighlightedSlot` | 返回点中插槽的原名，最上层排第一。空白返回空数组。传 null 清除高亮；错误名称保留原选择。 |
| `TryGetBoneWorld(name或index,out m)`、`TryGetSlotTransform(name,out m)` | 矩阵在角色空间，点变换为 (A·x+B·y+Tx, C·x+D·y+Ty)。宿主负责乘角色到场景的矩阵。 |
| `TryGetPointWorld(i,…)`、`HitTestBoundingBox(i,x,y)` | 查询显式 Point 和 BoundingBox 附件；角色 Y 轴向上。 |
| `SetPhysics(enabled,wind,gravity)`、`ResetPhysics()`、`OnEventTriggered` | 调整物理、清除角色传送前的惯性、逐帧接收动画事件。 |

## 绘制与释放

每帧先 Update，再取 `GetVertices()`、`GetIndices()`、`GetCommands()`。每个命令的 IndexOffset 和 IndexCount 以索引个数计，TextureId 对应资源的纹理 Id，0 表示白色纹理。混合编号 0、1、2、3 分别是 Normal、Additive、Multiply、Screen。`TryGetDarkColor` 提供同一批次的暗部色。选中效果已经体现在顶点透明度中，宿主材质须使用顶点 RGBA。

返回的 ReadOnlySpan 借用原生内存。更新、换装、高亮、跳帧和释放前应使用完当前视图，跨帧保存请用 ToArray。同一实例的调用在同一游戏线程内完成。用 using 释放实例和资源。新版角色包提供透明像素遮罩，裸 SRB 缺少遮罩时仍可按三角形点选。
