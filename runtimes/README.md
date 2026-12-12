# Seric 角色运行时与 API

选择丝线的 **导出 → 引擎角色包**。每个角色目录含同名 SRB 和相邻的 textures。动作、皮肤、骨骼与插槽沿用工程原名。各引擎用一个角色根对象承载画面与播放状态，需要挂武器或特效时再取得具体骨骼或插槽。SDK 的引擎目录可独立接入项目；C 和 .NET 使用 native 目录下与宿主架构匹配的库。

## 按操作找入口

| 宿主 | 播放动作 / 换装 | 点图 / 高亮 | 挂接与手册 |
| --- | --- | --- | --- |
| Web | playAnimation / setSkinNames | bindSlotPicking、pickAtClient / highlightSlot | getSlotTransform。[网页 API](seric-web/README.md) |
| Cocos Creator 3.8 | playAnimation / setSkinNames | 部件预览、游戏组件 SericSlotPicker / highlightSlot | findBone、findSlot。[Creator API](seric-cocos/README.md) |
| Godot 4.3 | play_animation / set_skins | 二维视图部件点选、pick_slots / highlight_slot | find_bone、find_slot。[GDScript API](seric-godot/README.md) |
| Unreal Engine 5 | Play Animation By Name / Set Skins By Name | 关卡部件点选、Pick Slots From Ray / Highlight Slot | Bone. 和 Slot. socket。[蓝图与 C++ API](seric-unreal/README.md) |
| .NET 8 | TryPlay / TrySetSkins | PickSlots / HighlightSlot | TryGetBoneWorld、TryGetSlotTransform。[C# API](seric-dotnet/README.md) |
| C99 / C++、Rust 核心 | set_track / set_skins | pick_slots / highlight_slot | skeleton_parent、bone_world。[原生 API](C-API.md) |
| Unity | SericAnimation、TrySetSkins | Scene 点图、重叠菜单、骨架浏览器 | SericBoneHierarchy、SericBoneFollower。[Unity 角色操作](seric-unity/Documentation~/角色操作.md) |

**选择画面中的图块**时，查询返回当前姿态下从前到后的插槽名称或编号。角色包内的图集遮罩按原图 5% 透明度门槛生成，运行时结合网格变形、裁剪和绘制顺序判断命中。Web、Creator、Godot、UE、.NET 与 C 的高亮保留选中图像原色并淡化其他部件。独立制作的 Point、BoundingBox 仍有各自的查询入口。早期裸 SRB 缺少遮罩时按三角形拾取；从源工程重新导出角色包即可获得透明留白穿透。如果在宿主中单独替换了图集透明轮廓，也需重新导出与其匹配的遮罩。

**换装与外部装备**分别使用皮肤列表和挂点。按名换装会先检查整组名称，成功后按数组顺序覆盖冲突插槽。空列表恢复默认附件。运行 `seric init-demo demo.seric` 和 `seric export-character demo.seric characters/Demo` 可生成各引擎示例使用的角色。用“剑柄”插槽挂接装备，用“炽焰赤刃”皮肤切换外观。

Unity 的 GameObject、Godot 的 Node2D、UE5 的 Actor 和 Cocos Creator 的角色节点在场景中平移时，播放组件会自动把位移传入骨架。带有物理约束的头发或披风会随角色移动产生惯性。需要自行驱动时，C 使用 `seric_instance_translate_physics`，.NET 使用 `TranslatePhysics`，Web 使用 `SericPose.translatePhysics`。每段位移只需提交一次，单位为骨架局部像素。[坐标和调用顺序](C-API.md)

## 各平台的交付内容

| 平台 | 原生库 | 取得方式 |
| --- | --- | --- |
| Windows x64 | `seric_ffi.dll` | 桌面便携包内含 C 头文件、MSVC 与 MinGW 导入库和 Win64 Godot 4.3 扩展。 |
| Linux x86_64 | `libseric_ffi.so` | 桌面压缩包内含 C 头文件和 Linux x86_64 Godot 4.3 扩展。 |
| Linux ARM64 | `libseric_ffi.so` | 发行 SDK 包含 glibc 原生库及 Godot 4.3 ARM64 扩展。 |
| macOS Apple Silicon 和 Intel | `libseric_ffi.dylib` | 通用运行时包的同一份库含 arm64、x86_64 两种架构，最低目标 macOS 11。完整编辑器与 Godot 扩展可在装有 Xcode 命令行工具的 Mac 上从源码生成。 |
| 浏览器 | `seric_ffi.wasm` | Web 目录附 JavaScript 模块和 TypeScript 声明。网页提供 WebAssembly 与 WebGL 2 后可播放，单文件 HTML 导出已内嵌播放器。 |

## 引擎接入

在丝线导出页选择**引擎角色包**，或执行 `seric export-character 角色.sericproj 导出目录/角色名`。将生成的 `角色名.srb` 和相邻的 `textures/` 一起交付。图集通过相对路径与固定 ID 引用，名称、骨骼父子关系、插槽和动作来自同一份 SRB。

- **C/C++** 使用 include/seric.h 和当前平台的动态库。接口提供名称和层级、图集页、动画、皮肤、事件、碰撞与部件拾取。[C99 接入](C-API.md)
- **.NET 8** 引用 seric-dotnet/bin/Release/net8.0/Seric.Runtime.dll，把匹配架构的原生库放入应用输出目录。通过 SericSkeleton.LoadSrb 和 SericPlayer 播放。开发版支持四角网格细分、按插槽绑定控制网以及叠加多个形变场。[.NET 接入示例](seric-dotnet/README.md) · [开发包下载](https://chezhou9413.github.io/Seric/downloads/Seric-DotNet-dev.zip)
- **Unity** 在 Package Manager 选择 `runtimes/seric-unity/package.json`。导入 `.srb` 和图集后可将角色拖入场景，或生成带骨骼和插槽层级的可编辑预制体。组件提供动作、轨道、皮肤、骨骼矩阵、事件、碰撞与物理接口。[Unity 接入与 API](seric-unity/README.md)
- **Godot 4.3** 启用导入插件后把 SRB 作为二维场景实例化，使用骨骼和插槽节点挂接装备。[Godot 接入](seric-godot/README.md)
- **Unreal Engine 5** 在 Content Browser 导入 SRB，把角色资产拖入关卡或赋给组件，在蓝图中按名播放或挂接。[UE5 接入](seric-unreal/README.md)
- **Web** 使用 `loadSericPlayer(url)` 加载 `.srb` 或 `.seric` 及图集，调用 `update` 和 `render` 播放。网页支持多轨混合、事件、换装、挂点和碰撞框。[网页接入示例](seric-web/README.md)
- **Cocos Creator 3.8** 用 Seric 菜单导入角色，生成自带图集与 Effect 的预制体，然后拖入 Canvas。默认按需创建挂接节点，也可导入完整层级。[Creator 接入说明](seric-cocos/README.md)

单个运行时实例播放一个骨架。多角色工程可在宿主中创建多个实例，分别设置位置、动画与绘制顺序。桌面系统的原生库各自匹配操作系统和处理器架构。iOS、Android 和独立游戏主机当前没有原生分发包。

## 轨道控制、事件与换装

| 运行时 | 从哪里调用 | 外部驱动与绘制 |
| --- | --- | --- |
| Rust / C | SkeletonInstance，或 seric_runtime_command | 获取带权重的网格、UV、着色、纹理页和 RGBA8 合图，交给宿主绘制 |
| .NET | SericPlayer.QueueAnimation、GetTrack、SetTrackOptions、PlaybackEvent、PackAtlas | SampleTrack 接外部时钟，纹理由调用方上传 |
| Unity | SericSkeletonRenderer、OnPlaybackEvent、PackSprites | Canvas 与遮罩、Animator 状态、Timeline 轨，URP 2D 灯光材质见包内 Sample |
| Godot | 导入角色的 queue_animation、set_track_options、set_bone_channels、pack_atlas 或 player.runtime_control | playback_event 信号，AnimationPlayer 可对 Player.sample_seconds 打键，打开 external_clock。receive_lights 选择接收 2D 灯光 |
| Unreal | USericComponent 的 QueueAnimation、SetTrackOptions、SetSlotTint、PackRuntimeAtlas、RuntimeCommand 蓝图节点 | OnPlaybackEvent 委托，Sequencer 可以驱动开启 External Clock 的 Sample Seconds |
| Web | SericWebPlayer.queueAnimation、setTrackOptions、onPlaybackEvent、packAtlas | WebGL 自动绑定新图集，sampleTrack 可由游戏或音频时钟驱动 |
| Cocos Creator | SericSkeleton.runtime 提供轨道和姿态接口，组件的 packAtlas 上传并绑定图集 | 节点派发 seric-playback，Animation 属性轨可驱动开启 externalClock 的 sampleSeconds |

### 同帧更新多个参数

Unity 的 `SericSkeletonRenderer` 和 .NET 的 `SericPlayer` 均提供 `ApplyControls`。回调结束后提交一次原生命令，统一求解并刷新网格。回调内读取的是上次提交的姿态。需要在两次设置之间读取结果时，仍可直接调用单项方法。

```csharp
player.ApplyControls(batch =>
{
    batch.SetConstraintMix("手部IK", 0.8f);
    batch.SetSlotAttachment("表情", "微笑");
});
```

批量调用还支持 `SetSlotTint`、`SetBoneChannels` 和 `SetBoneTarget`。部署时请同时更新托管封装和实现 `controlBatch` 的原生库。

所有宿主共享同一份事件参数、相对片段末尾的接播延迟和附件 UV 规则。C 请求字段和二进制缓冲约定见 [C API](C-API.md)，Unity 组件配置与音游示例见[角色操作](seric-unity/Documentation~/角色操作.md)。
