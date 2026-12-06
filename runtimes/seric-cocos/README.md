# Seric 运行时 · Cocos Creator 3.8

`SericSkeleton` 在游戏的 Canvas 中播放 Seric 骨架。组件将蒙皮、裁剪和变形后的三角形按绘制顺序提交给 Creator 的动态网格，支持多页图集、双色染色及正常、叠加、正片叠底、滤色四种混合。

## 放入工程

1. 将发行包的 `assets/seric` 和 `extensions/seric-character` 分别复制到 Creator 工程的同名目录，在扩展管理器的“项目”页启用 `seric-character`。
2. 在丝线的导出页选择**引擎角色包**，保留导出的 SRB 和相邻的 `textures/`。在 Creator 选择 **Seric → 导入角色…** 并选择 SRB。
3. 将 `assets/SericCharacters/角色名/角色名.prefab` 拖到 Canvas 下。二进制、图集和 Effect 已绑定。默认导入生成紧凑角色，首次查找挂点时才创建相应节点。需要在层级面板逐个编辑时用 **Seric → 导入含完整挂点层级的角色…**。重导已有完整预制体会保留层级模式，游戏逻辑和偏移可放入外层预制体。
4. `actor.playAnimation("待机呼吸")` 按名称播放。`actor.setSkinNames(["素体", "外衣"])` 叠加工程内的皮肤。`actor.findSlot("插槽名")` 返回可挂装备的节点，`actor.getBoneTransform("骨骼名")` 返回完整的二维仿射矩阵。

已有工程也可以继续在组件上指定 BufferAsset、图集列表和 Effect。**Default Animation** 使用从 0 开始的动作序号，**Looping** 控制初始循环。

## 从游戏脚本控制

假设游戏脚本在 `assets/scripts`，且与角色组件挂在同一节点：

```ts
import { _decorator, Component } from 'cc';
import { SericSkeleton } from '../seric/SericSkeleton';
const { ccclass } = _decorator;

@ccclass('HeroController')
export class HeroController extends Component {
  //场景组件已加载，此时可选择动作并接收动画事件。
  start() {
    const actor = this.getComponent(SericSkeleton)!;
    this.node.on('seric-event', (name: string) => console.log(name), this);
    actor.play(0, true, 0.15);
  }
}
```

`play(index, loop, mixSeconds, track, alpha)` 设置动作和轨道。`seek(seconds)` 跳转，`setSkins(indices)` 按顺序叠加皮肤。`getPoint(slot)` 和 `hitTest(slot, x, y)` 使用角色节点的局部坐标。从脚本更换角色时，先分配该角色的图集，再调用 `load(bufferAsset)`。

组件使用从 Seric WebAssembly 核心生成的独立 JavaScript 模块，资源由游戏工程打包，渲染由 Creator 的 `MeshRenderer` 与 `UIMeshRenderer` 完成。接入目标为 Creator 3.8 的 Web Desktop 和 Web Mobile。混合效果与原生发布、小游戏平台的设备兼容性以目标工程验证为准。

## 在编辑器和游戏内点选

在资源面板选中导入的角色预制体，打开 **Seric → 部件预览 → 打开选中资源**。也可以直接打开丝线导出的 SRB。单击真实图像高亮部件，选“重叠”菜单可查看下层，或在“部件”中搜索原名。动作和时间滑块可检查指定姿态。该面板使用独立预览实例。

游戏内在 Canvas 上添加 **SericSlotPicker**，把角色的 SericSkeleton 拖入 **Targets**，最前角色放第一项。Canvas 自带的相机会自动绑定。轻点选中，点空白清除；移动端可以将按钮 ClickEvents 绑定到控制器的 `selectNextOverlap`。角色根节点发送 `seric-slot-selected`，参数为插槽原名或 null。

若要同步正在编辑的实例，在层级面板选角色，点击预览面板中的 **打开场景角色**。切换动作、定位时间或点图后，Scene 中对应角色也显示同一姿态和高亮。**在层级中定位** 会选中完整预制体里的插槽节点；紧凑预制体会选角色根节点。关闭面板恢复默认姿态。[Creator 场景脚本接口](https://docs.cocos.com/creator/3.8/manual/zh/editor/extension/scene-script.html)

| SericSkeleton API | 使用方式 |
| --- | --- |
| `skeleton` | onLoad 加载后可枚举 `animations`、`skins`、`bones`、`slots`。 |
| `playAnimation(name,loop,mix,track,alpha)`、`clearTrack(track)` | 从主轨 0 播放，多轨按编号混合。mix 单位为秒，未知动作返回 false。 |
| `setSkinNames(names)` | 后面的皮肤覆盖同一插槽，空数组恢复默认附件。任一名称缺失会保留原装扮。 |
| `findBone(name)`、`findSlot(name)` | 返回可直接 addChild 的 Node 或 null。挂点跟随当前动画、镜像与缩放。完整斜切矩阵由 `getBoneTransform` 提供。 |
| `pickAtScreen(camera,x,y)`、`pickSlots(x,y)` | 前者接收 getLocation() 像素和绘制角色的相机，后者用角色局部坐标。返回从前到后的插槽名。 |
| `highlightSlot(name)`、`highlightedSlot` | 已选部件保持原图。传 null 清除，未知名称返回 false。 |
| `seek(seconds)`、`setPhysics(enabled,wind,gravity)`、`resetPhysics()` | 控制主轨时间、物理参数和积分状态。 |
| `getPoint(slotIndex)`、`hitTest(slotIndex,x,y)` | 查询专门制作的 Point 或 BoundingBox 附件。可视图块使用 pickSlots。 |

```ts
//在控制器的 start 中取得同节点角色。weapon 是游戏提供的装备节点。
const actor = this.getComponent(SericSkeleton)!;
actor.playAnimation('跃起挥斩', false, 0.15);
const mount = actor.findSlot('剑柄');
if (mount) mount.addChild(weapon);
const skins = actor.skeleton?.skins.map(s => s.name) ?? [];
if (skins.length) actor.setSkinNames(skins.slice(0, 2));
```

导入新版引擎角色包可跳过图集中的透明留白。旧版 SRB 按变形后的三角形命中。Creator 面板接入采用官方扩展机制。[Creator 3.8 扩展面板](https://docs.cocos.com/creator/3.8/manual/zh/editor/extension/panel.html)
