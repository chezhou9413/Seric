# Seric for Unity

点选图像、定位重叠部件、换装、挂装备和由游戏代码驱动动画的例子见[角色操作指南](Documentation~/角色操作.md)。角色 Inspector 也提供“打开换装与动画指南”。

## 导入角色

1. 在 Package Manager 用 **Add package from disk** 选择本目录的 `package.json`，或用 **Add package from tarball** 安装对应平台的 UPM 包。编辑器和 Player 都需要与各自系统、架构匹配的 Seric 原生库。
2. 将丝线导出的 `.srb` 和图集复制到 `Assets`。保留骨架记录的贴图相对路径，或把同名图集页放在 SRB 旁边。单页角色也可以使用同目录下与 SRB 同名的图片。多页图集按骨架记录的页序绑定。贴图移位或改名时，在 SRB 的 **Atlas Overrides** 按页指定贴图，再点击 **Apply**。
3. 从 Project 把 SRB 模型拖入场景。右键 **Seric → 创建角色预制体** 会生成同目录的可编辑 `.prefab` 变体，后续重新导入 SRB 时可继承骨架更新。旧项目的 `.bytes` 可继续赋给组件，在 Inspector 点击 **补全图集和材质**。

SRB 导入资产包含共享的骨架数据和编辑模式首帧。角色根节点的 **Seric Animation** 控制动作、循环和初始皮肤，**Seric Skeleton Renderer** 提交图集和合批网格。渲染器的**浏览骨架与插槽**可按原名搜索和高亮部件。

新角色默认**按需创建挂点**。所有骨骼和插槽都能查询，在骨架浏览器点击**为此目标创建挂点**才会生成对应的 Transform。也可以给已有游戏物体添加 **Seric Bone Follower**，指定角色并选择目标。要在 Hierarchy 显示整套层级，可在 SRB 导入设置关闭**按需创建挂点**并 Apply。既有角色继续使用原有的完整层级。

## 材质与 Shader

| 资源 | 用途 |
| --- | --- |
| Normal、Additive、Multiply、Screen | 对应源插槽的四种混合模式。组件序列化引用包内的四个材质，每个绘制批次按页设置贴图和暗色。 |
| `Seric/2DDefault` | 内置渲染管线的无光照双色渲染，接收直通透明度图集。 |
| `Seric/2D Fill` | 用 Fill Color 和 Fill Amount 设置受击闪白或纯色染色，保留图集透明边缘。 |
| `Seric/2D Directional Lit` | 内置管线 Forward 渲染路径的平面主方向光和环境光。 |

在游戏中替换效果时，将对应混合模式的材质复制到 Assets，切换 Shader，再赋给角色变体的同名材质槽。这样可以保留该插槽的混合系数。编辑模式的静态首帧使用导入时烘焙的材质。

## C# 接口

| 调用入口 | 可用操作 |
| --- | --- |
| `rig.Info` | 读取动作名和时长、骨骼父索引、插槽所属骨骼、皮肤和图集页。用 `FindAnimation`、`FindBone`、`FindSlot`、`FindSkin` 按名查询，未命中返回 -1。 |
| `PlayAnimation`、`ClearTrack` | 按名称或索引播放，指定循环、轨道、权重和混合时长。按名称播放返回是否成功。 |
| `Paused`、`PlaybackSpeed`、`EvaluateAt` | 暂停、改变前进速度或立即采样主轨指定秒数。 |
| `SetSkin`、`SetSkins` | 按索引或名称切换单皮肤，按索引数组叠加多皮肤。 |
| `TryGetBoneWorldMatrix`、`TryGetPointWorld` | 读取骨骼的完整世界矩阵，或指定插槽当前挂点附件的位置和角度。 |
| `GetBoundingBoxVertices`、`HitTestBoundingBox` | 读取当前碰撞框的 Unity 世界坐标顶点，或检查世界坐标点是否命中。 |
| `OnSericEvent`、`PoseUpdated` | 订阅动画事件名，以及网格完成本帧姿态更新的通知。 |
| `SetPhysicsParameters`、`ResetPhysics` | 设置骨架物理约束、风力偏移和重力缩放，或清除物理惯性。 |
| `SetSkeleton` | 为脚本创建的渲染组件设置导入的骨架数据和图集页。需要完整挂接节点时直接实例化对应角色预制体。 |
| `SericBoneHierarchy` | 通过 `GetBoneTransform`、`GetSlotTransform` 用有效索引取得角色预制体内的挂接节点。 |
| `SericAnimation` | 使用 `Play` 按名控制动作。禁用动画组件后可自行用渲染器的 `Advance` 或 `EvaluateAt` 驱动。 |
| `SericBoneFollower` | 给装备指定 `source`、`targetName` 和 `useSlot`，跟随骨骼或插槽的位置和朝向。 |

```csharp
var rig = Instantiate(demoPrefab).GetComponent<Seric.Unity.SericSkeletonRenderer>();
rig.PlayAnimation("跃起挥斩", isLoop: false, mixDuration: 0.15f);
float seconds = rig.Info.animations[rig.Info.FindAnimation("跃起挥斩")].duration;
```

本包面向 MeshRenderer。Spine 的 Canvas / UGUI 渲染、URP 2D 灯光、整角色描边、Mecanim、Timeline 轨和动画排队目前仍是独立的功能缺口。

在骨架浏览器选中骨骼，点击 **用 Transform 驱动此骨骼** 可直接编辑场景姿态。添加 **Seric Weapon Slot** 可以替换外部装备，按名切换工程内附件可调用 `SetSlotAttachment`。[骨骼驱动与换武器](Documentation~/角色操作.md)
