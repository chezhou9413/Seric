# Seric .NET 8 角色 API

引用 `Seric.Runtime.dll`，将与应用架构匹配的 `seric_ffi.dll`、`libseric_ffi.so` 或 `libseric_ffi.dylib` 放进应用输出目录。使用同一发行包里的托管程序集和原生库。图集使用相对于 SRB 的路径，宿主负责绘制。

开发包包含外部网格形变与四角细分 API。托管程序集位于 `bin/Release/net8.0/`，`native/` 内按平台提供 Windows x64、Linux x64、Linux ARM64 和 macOS 通用原生库。选择与宿主进程匹配的一份即可。[下载 .NET 8 开发包](https://chezhou9413.github.io/Seric/downloads/Seric-DotNet-dev.zip) · [SHA-256](https://chezhou9413.github.io/Seric/downloads/Seric-DotNet-dev.zip.sha256)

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

## 让已有网格跟随动画

用 `BindDeformGrid` 按插槽名绑定一个规则控制网，用 `SericMeshBinding` 把它的位移传给已有顶点。一个播放器上的多层网格可以共用同一个控制网。以下接口使用 .NET 的 `System.Numerics`，可直接使用开发包中的托管绑定与 0.0.3 原生库。

```csharp
using System.Numerics;
using Seric.Runtime;

//创建角色时绑定插槽。数值取自该角色的源工程，单位为装配像素。
var min = new Vector2(-64, -64);
var max = new Vector2(64, 64);
var body = actor.BindDeformGrid("躯干", 17, 17, min, max);
var hem  = actor.BindDeformGrid("衣摆", 17, 17, min, max);

//创建绘制层时，传入该层自身局部空间的装配顶点。输出数组可反复使用。
var coat = new SericMeshBinding(coatRestPositions, body, hem);
var output = new Vector3[coatRestPositions.Length];

//逐帧先推进一次角色。矩阵将该层局部位置映射到角色 XY 像素平面。
actor.Update(elapsedSeconds);
if (coat.Update(coatLocalToRig, output))
    UploadPositions(output); //宿主的顶点提交函数
```

普通层可只传 `body`。多个场在同一装配位置采样，位移相加后一次写回。需要跟踪单个位置时，`body.Sample(new Vector2(x, y))` 直接返回角色 XY 空间的像素位移。

| 接口约定 | 如何使用 |
| --- | --- |
| 控制网 | 源附件是轴对齐的矩形规则网格，列数和行数都至少为 2。`minimum` 和 `maximum` 是装配时左下和右上的角色坐标。每个格点占一个独立顶点，UV 覆盖整张 0 到 1 区域，左上为 (0,0)。控制附件须保留这套 UV 和完整拓扑，打包进子图集时应将控制附件排除在 UV 重映射之外。 |
| 插槽和朝向 | 运行时按插槽索引区间取几何，同材质合批也能区分。不同方向或皮肤允许更换顶点顺序，各附件沿用绑定时约定的格点和范围。隐藏插槽贡献零位移。可见附件缺少格点、裁剪改变拓扑或 UV 错误会报告插槽名。 |
| 目标网格 | 输入只需 `Vector3` 装配坐标，顶点数、拓扑和控制网可以不同。范围外位移为零，四条边都取边界的值。几何深度、UV、颜色、索引和材质由宿主管理。 |
| 坐标变换 | `localToRig` 使用 `System.Numerics.Matrix4x4` 的行向量约定，需为可逆仿射矩阵。局部坐标已经是角色 XY 像素时使用 `Matrix4x4.Identity`。采用行向量、共享场景坐标时，`localToRig = localToWorld * worldToRig`。运行时用逆矩阵的方向变换将位移带回本层，可处理旋转、镜像和非均匀缩放。 |
| 更新与生命周期 | 在播放器所在线程先更新角色，再更新各层。控制网只在该姿态首次使用时读取，采样权重随相对矩阵变化而重算。`Update` 返回 true 时填满输出，返回 false 时保留原缓冲。输出长度须等于装配顶点数。层更换拓扑或装配顶点时重新创建绑定，释放播放器后结束使用其控制网。 |

## 将四角贴图细分为可变形网格

`SericQuadSubdivision` 只用 .NET 和 `System.Numerics` 做几何运算。它可以独立使用，也可以将输出交给 `SericMeshBinding`。每边分为 n 段时，输出为 (n+1)² 个顶点、2n² 个三角形。8 段得到 81 个顶点，16 段得到 289 个。四角可以构成长方形或带深度的两片三角形。

```csharp
//初始化时按密度共享模板和输出索引。
var grid = new SericQuadSubdivision(segmentsPerEdge: 8);
int[] indices = grid.CreateIndices();

//sourceIndices 是两个源三角形的六个索引，positions、uv 各含四个角的原始值。
if (!SericQuadSubdivision.TryGetCornerOrder(sourceIndices, out var order))
    throw new ArgumentException("需要两个绕序一致、共用一条边的三角形");
var (a, b, c, d) = order;
var expandedPositions = new Vector3[grid.VertexCount];
var expandedUv = new Vector2[grid.VertexCount];
grid.Interpolate(positions[a], positions[b], positions[c], positions[d], expandedPositions);
grid.Interpolate(uv[a], uv[b], uv[c], uv[d], expandedUv);
```

原始索引须引用四个局部顶点 0 到 3。工具从实际三角形找出 A–C 共边并保留两面的绕序，镜像 UV 和折面高度都会按原来的两片三角形插值。源面的顺序已知为 ABC 和 ACD 时，可以直接将 A、B、C、D 传给 `Interpolate`。二维、三维和四分量通道共用相同的插值权重，每个输出通道的长度应为 `VertexCount`。将位置与各通道一起提交，后续动画只需更新位置。[细分工具源码](SericQuadSubdivision.cs)

## 绘制与释放

每帧先 Update，再取 `GetVertices()`、`GetIndices()`、`GetCommands()`。每个命令的 IndexOffset 和 IndexCount 以索引个数计，TextureId 对应资源的纹理 Id，0 表示白色纹理。混合编号 0、1、2、3 分别是 Normal、Additive、Multiply、Screen。`TryGetDarkColor` 提供同一批次的暗部色。选中效果已经体现在顶点透明度中，宿主材质须使用顶点 RGBA。

返回的 ReadOnlySpan 借用原生内存。更新、换装、高亮、跳帧和释放前应使用完当前视图，跨帧保存请用 ToArray。同一实例的调用在同一游戏线程内完成。用 using 释放实例和资源。新版角色包提供透明像素遮罩，裸 SRB 缺少遮罩时仍可按三角形点选。
