# Unreal Engine 5 角色导入

将插件复制到 C++ 工程的 `Plugins/SericRuntime/`，确认对应目标的 Seric 原生库已经就位，启用插件后编译工程。编辑器模块注册 SRB 角色资产，游戏模块负责播放和蓝图调用。

1. 在丝线导出**引擎角色包**。在 Content Browser 点击 **Import**，选择导出目录里的 SRB。保持 `textures/` 相邻。导入器会创建角色资产和按页引用的 Texture2D，共用的四个材质放在 `/Game/Seric/Materials/`，执行 **Save All** 保存在工程中。
2. 把角色资产从 Content Browser 拖入关卡，或把资产赋给 **Seric Component → Character**。角色首帧、图集与混合模式随资源设置。骨架字节随资产烘焙，游戏发布时可以直接使用资产引用。
3. 蓝图调用 **Play Animation By Name**、**Set Skins By Name**。动作、皮肤、骨骼和插槽名都能从 Character 资产读取。**Attach Component to Component** 的 Parent 使用角色组件，Socket Name 使用 `Slot.插槽名` 或 `Bone.骨骼名`。`On Seric Event` 用于订阅动画事件。

例如，内置演示可以用 `Play Animation By Name("跃起挥斩", false, 0.15)` 播放挥斩。把“苍蓝光刃（默认）”“炽焰赤刃”依次传给 **Set Skins By Name** 可切换外观。

Normal、Additive 和 Multiply 使用引擎混合模式。Screen 材质使用 SceneColor 读取背景，多个半透明物体相互覆盖时的结果受 UE 透明渲染阶段限制。每种混合的组件材质均可覆盖。资产重导时将更新生成的纹理，应把游戏自己的贴图和角色逻辑放在独立资源中。

## 在关卡和蓝图中点选

在关卡编辑器的模式菜单选 **Seric 部件点选**，先选角色 Actor，再单击角色身上的图块。Shift 单击会依次切换该点的重叠插槽。组件的 **Seric → Picking → Highlighted Slot** 可以按名选择部件。选中的图像保持原色，其他部件淡化，退出模式恢复整图。[Unreal 编辑器模式注册](https://dev.epicgames.com/documentation/unreal-engine/API/Editor/UnrealEd/FEditorModeRegistry/RegisterMode/2?application_version=5.5)

游戏中从 Player Controller 的 **Deproject Mouse Position to World** 取得 World Location 和 World Direction，接到角色组件的 **Pick Slots From Ray**。取返回数组的第一项交给 **Highlight Slot**。无命中时传空字符串。可把其余候选做成菜单供玩家选择。在移动端用触点屏幕坐标调用 **Deproject Screen Position to World**。这些接口直接使用渲染平面，角色可旋转或缩放。

| 蓝图节点或属性 | 用法 |
| --- | --- |
| **Load Character**、**Character** | 载入 Content Browser 导入的资产。名称、嵌入字节和多页图集随 Cook 打包。 |
| **Play Animation By Name**、**Clear Track** | 以秒为单位过渡。轨道 0 播主动作，较高轨道接收额外动作与 Alpha。 |
| **Seek**、**Set Skins By Name** | 定位主轨时间或换装，立即刷新网格。数组后项优先，空数组恢复默认附件。 |
| **Does Socket Exist**、**Get Socket Transform** | Socket 名使用 Bone.原名 或 Slot.原名；可在角色动画期间跟随。UE 的 FTransform 表示位移、旋转及带符号的缩放。 |
| **Pick Slots From Ray**、**Pick Slots At World Location** | 返回实际绘制顺序下的插槽名，最上层在前。后者接收画面上已知的世界位置。 |
| **Highlight Slot**、**Highlighted Slot** | 传空字符串清除，未知名称返回 false，原选择保留。 |
| **On Seric Event**、**Set Seric Physics**、**Reset Seric Physics** | 订阅角色事件、调整风力和重力或重置惯性。 |
| **Get Point World Transform**、**Hit Test Bounding Box** | 用于作者明确制作的 Point、BoundingBox 附件。可视图像点选使用 Pick Slots。 |

```cpp
//Player 为已绑定 Character 资产的 USericComponent，Weapon 为游戏自己的场景组件。
Player->PlayAnimationByName(TEXT("跃起挥斩"), false, .15f);
const FName Socket(TEXT("Slot.剑柄"));
if (Player->DoesSocketExist(Socket))
    Weapon->AttachToComponent(Player, FAttachmentTransformRules::SnapToTargetNotIncludingScale, Socket);
const TArray<FString> Hits = Player->PickSlotsFromRay(WorldOrigin, WorldDirection);
Player->HighlightSlot(Hits.IsEmpty() ? FString() : Hits[0]);
```

也可通过 `LoadSrbFromFile` 直接读取文件并建立实例内的名称表，使用同一套按名播放、点选和挂接接口。此入口需要调用方先绑定图集和材质。新版角色包可剔除点选位置的透明像素，早期裸 SRB 按可见三角形计算。
