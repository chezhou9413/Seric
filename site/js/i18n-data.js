//中英双语全站文案、编辑器双语截图映射与七端代码示例。
export const REPO_URL = 'https://github.com/chezhou9413/Seric';
export const RELEASES_URL = `${REPO_URL}/releases/latest`;
export const ISSUES_URL = `${REPO_URL}/issues`;

export const I18N = {
  zh: {
    metaTitle: '丝线 · Seric — Rust 原生 2D 骨骼动画编辑器与跨引擎运行时',
    metaDesc: 'MIT 开源免费的商业级 2D 骨骼动画全链路方案：Rust 原生桌面编辑器、PSD/Live2D/Spine/DragonBones 素材互通、AI MCP 与七大游戏/网页统一运行时。',
    skipLink: '跳至正文内容',
    brandTitle: '丝线',
    brandSub: 'Seric 2D',
    nav: {
      runtime: '实时演示',
      editor: '编辑器',
      advantages: '核心优势',
      engines: '引擎接入',
      download: '下载',
      github: 'GitHub',
      downloadBtn: '获取 v0.0.1',
    },
    hero: {
      title: '一套 Rust 内核，打通 2D 骨骼创作与七端交付',
      lead: '丝线（Seric）是 MIT 开源的 2D 骨骼动画编辑器与跨引擎运行时。原生导入 PSD、Live2D、DragonBones 与 Spine 素材，在 14 MB 桌面编辑器中完成绑定、网格权重与物理模拟，一键导出 .srb 角色包直跑网页与主流游戏引擎。',
      ctaDownload: '前往 GitHub 下载',
      ctaLab: '体验实时演练场',
      ctaRepo: '浏览源码仓库',
      fact1Val: 'MIT 零授权费',
      fact1Sub: '无席位订阅，无运行时分成',
      fact2Val: '~14 MB 原生包',
      fact2Sub: '纯 Rust 构建，零臃肿运行库',
      fact3Val: '7 大运行时一致',
      fact3Sub: 'Web / Unity / Godot / UE5 / Cocos / .NET / C',
      stageBadge: 'WebAssembly + WebGL 2 实时驱动',
      stageHintDefault: '移动鼠标轻拂物理垂纱 · 单击部件像素级拾取 · 滚轮缩放',
      stageHintPicked: '已拾取部件：',
      stageHintLayers: '层（Alt 单击穿透下一层）',
      btnBones: '骨骼叠加',
      btnGust: '拂风测试',
      btnRefit: '复位视角',
      telBones: '骨骼',
      telTris: '三角形',
      telDraws: '批次',
      telSolve: '求解',
      telSrb: '体积',
    },
    lab: {
      title: '直接运行真实导出的 .srb 角色包',
      desc: '下方画面并非视频或 GIF，而是由 seric export-character 导出的原生二进制 .srb 文件，在当前浏览器通过 seric_ffi.wasm 实时求解、WebGL 2 绘制。你可以自由切换动作混合、皮肤换装、物理风力与实时骨骼线框。',
      loading: '正在加载原生 .srb 骨架与图集…',
      play: '播放',
      pause: '暂停',
      refit: '居中适配',
      secAnim: '动作列表（平滑混合 0.2s）',
      secSkins: '实时皮肤换装',
      secPhysics: '实时物理约束',
      windLabel: '风力偏移',
      gravityLabel: '重力倍率',
      speedLabel: '播放倍速',
      btnGust: '施加阵风',
      btnResetPhys: '重置惯性',
      secOverlays: '运行时实时检视',
      togBones: '骨骼层级',
      togWire: '网格线框',
      togBounds: '挂点与包围盒',
      togLoop: '循环播放',
      secPick: '像素级透明穿透点图',
      pickEmpty: '单击画布任意部位即可拾取并高亮（按 Alt 逐层切换重叠部件，点空白清除）。',
      pickHitPrefix: '当前选中：',
      pickStack: '穿透队列：',
      secEvents: '实时动画事件帧',
      eventsEmpty: '切换至含事件帧的动作（如机甲 1502B walk / attack_02 或丝线灵偶跃起挥斩）可实时捕获回调。',
      footerLeft: '所有角色均直接通过 runtimes/seric-web 的 loadSericPlayer 加载。',
      footerLicense: '查看 DragonBonesJS MIT 示范署名',
    },
    editor: {
      title: '原生桌面编辑器实景',
      desc: '基于 Rust 与 GPU 加速即时界面打造的便携工作台，内置五套艺术主题、五国语言包、可拖拽多页工作区与交互式八章教程。点击任意截图可放大细看。',
      zoomHint: '点击查看 1440×860 实拍原图',
      closeLightbox: '关闭预览',
      tabs: [
        {
          id: 'animate',
          title: '动画与实时物理工作区',
          desc: '大纲层级、实时骨骼视口、13 组弹簧物理参数与关键帧时间轴同屏联动，所见即所得。',
          caption: '加载原创「凝砂族 · 垂纱裙装」工程：21 根骨骼与 13 组弹簧约束实时结算。',
          img: './assets/screenshots/editor-animate-zh.webp',
        },
        {
          id: 'setup',
          title: '骨骼装配与权重绘制',
          desc: 'Setup 模式下精准定位父子骨骼、绘制层级排序、网格顶点划分与多骨平滑权重笔刷。',
          caption: '装配「重装机甲 1002」：高对比骨骼轮廓、插槽属性与图层顺序同栏管理。',
          img: './assets/screenshots/editor-setup-zh.webp',
        },
        {
          id: 'curve',
          title: '多通道贝塞尔曲线编辑器',
          desc: '独立浮窗支持平移/旋转/缩放通道曲线精修、切线模式切换与一键视图自动适配。',
          caption: '精修「机甲战士 1502B」动作曲线：可视化调节加减速节奏与关键帧张力。',
          img: './assets/screenshots/editor-curve-zh.webp',
        },
        {
          id: 'plugins',
          title: '四语言脚本与插件工作台',
          desc: '编辑器内嵌零依赖 Lua 5.4，并原生支持 JS、Python 与 C ABI 插件热重载及 Ctrl+Z 撤销。',
          caption: '深海星夜主题下的插件侧栏：声明式滑块面板直接驱动工程批量生成动作。',
          img: './assets/screenshots/editor-plugins-zh.webp',
        },
        {
          id: 'export',
          title: '多端一站式导出中心',
          desc: '一键输出 .srb 引擎角色包（含透明点图遮罩）、Spine 4.3、单文件离线 HTML 及 GIF/MP4/WebM。',
          caption: 'Export Studio：按目标平台打包相对图集与校验信息，直接交付游戏与网页工程。',
          img: './assets/screenshots/editor-export-zh.webp',
        },
      ],
    },
    advantages: {
      title: '专为商业项目与独立团队打造的核心优势',
      desc: '不是玩具级工具，也不是昂贵的封闭黑盒。丝线把工业级动画能力建立在开源、轻量化与跨引擎一致性之上。',
      pillars: [
        {
          title: 'MIT 彻底开源，商业零授权成本',
          body: '编辑器、命令行与全部 7 套运行时统一采用 MIT 协议。无论独立工作室还是商业大作，均无需按年付费订阅，不受席位与营收条款约束。',
          metric: 'License: MIT · 0 席位费 · 0 分成',
          cyan: false,
        },
        {
          title: '全生态素材互通，彻底告别格式锁定',
          body: '纯 Rust 原生解析 PSD 可见图层自动切图，直接导入 Live2D Cubism 3/4/5（.moc3/.model3.json）、DragonBones 5.x 与 Spine 3.8 / 4.x，并支持回导 Spine 4.3。',
          metric: 'PSD / Live2D / Spine / DragonBones -> .srb',
          cyan: true,
        },
        {
          title: '一套 Rust 求解器，七端表现完全一致',
          body: '骨骼约束、IK、网格变形、弹簧物理、多轨混合与双色染色全部沉淀在 seric-core。Web WASM、Unity、Godot、UE5、Cocos、.NET 与 C99 共享同一份数值结果。',
          metric: '1 Core Solver -> 7 Native & Web Targets',
          cyan: false,
        },
        {
          title: '内置像素级透明穿透点图遮罩',
          body: '导出引擎角色包时自动按 5% Alpha 门槛烘焙位图遮罩，运行时结合实时网格变形与裁剪顺序精准命中部件，省去手绘碰撞体的繁琐维护。',
          metric: '5% Alpha Mask · Alt 多层穿透拾取',
          cyan: true,
        },
        {
          title: 'AI 原生 MCP 与四语言插件热重载',
          body: '内置 seric mcp（stdio），让 AI 助手可直接查骨架、改绑定、跑体检与离线出图；编辑器内置 Lua 5.4 并支持 JS / Python / 原生 DLL 插件，每步支持撤销。',
          metric: 'seric mcp + Lua 5.4 / JS / Python / C ABI',
          cyan: false,
        },
        {
          title: '极致轻量与自动化交付管线',
          body: 'Windows 便携桌面包仅 ~14 MB，解压即用无需安装运行库。支持多角色场景 + WAV 音轨预览、单文件离线 HTML 交付，以及全套 CLI 接入 CI/CD。',
          metric: '14 MB 便携包 · 单文件 HTML · CLI 批处理',
          cyan: true,
        },
      ],
      compareTitle: '生产管线对比一览',
      compareHead: ['核心维度', '丝线 · Seric', '传统商业 2D 骨骼软件'],
      compareRows: [
        ['商业授权与成本', 'MIT 开源永久免费，编辑器与全端运行时零授权费', '按席位高额授权费或年付订阅，团队扩容成本陡增'],
        ['存量资产迁移', '原生导入 PSD、Live2D (.moc3)、DragonBones 与 Spine 3.8/4.x，可导出 Spine 4.3', '通常仅限自家封闭格式或高版本不向后兼容，迁移成本高'],
        ['多引擎行为一致性', '同一套 Rust 核心编译至原生库与 WASM，求解、物理与点图零偏差', '各引擎运行时由不同语言重复维护，版本与细节易分叉'],
        ['AI 与脚本自动化', '原生内置 stdio MCP 服务 + 内置 Lua 5.4 / JS / Python / DLL 插件与 CLI', '缺乏标准 AI 协议与轻量化多语言热重载插件生态'],
        ['网页与审阅交付', '一键导出单文件离线 HTML（内嵌 WASM + 图集），或 10 KB 级 .srb 直跑网页', '需单独搭建预览环境或输出体积庞大的序列帧 / 视频'],
        ['编辑器体积与启动', '纯 Rust + GPU 渲染，桌面便携包约 14 MB，冷启动迅速', '依赖庞大 JVM / Electron 运行环境，内存占用偏高'],
      ],
    },
    engines: {
      title: '一套角色包，无缝接入七大平台',
      desc: '在编辑器选择「导出 → 引擎角色包」，所有平台沿用工程内原生的动作名、皮肤名、骨骼与插槽名称，无需重复配置。',
      copy: '复制代码',
      copied: '已复制',
      readDocs: '查看 GitHub 接入文档',
      items: [
        {
          id: 'web',
          label: 'Web (WASM)',
          title: '浏览器 WebAssembly + WebGL 2',
          desc: '通过原生 ES 模块或 @seric/web-runtime 加载 .srb 与图集，完整支持多轨混合、换装、风力物理与点击选图，也可导出单文件离线 HTML。',
          bullets: [
            'seric_ffi.wasm 与桌面编辑器共享同一套 Rust 求解核心',
            'bindSlotPicking 一行开启像素级透明穿透点选高亮',
            '附带完整 TypeScript 类型声明（index.d.ts / player.d.ts）',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-web/README.md`,
          code: `import { loadSericPlayer } from '@seric/web-runtime';

const canvas = document.querySelector('#actor');
const actor = await loadSericPlayer('/characters/Demo/Demo.srb');

actor.playAnimation('跃起挥斩', true, 0.2);
actor.setSkinNames(['炽焰赤刃']);
actor.setPhysics(true, 8.0, 1.0);
actor.bindSlotPicking(canvas, (slot, hits) => {
  console.log('命中部件:', slot, '重叠层数:', hits.length);
});

let last = performance.now();
function loop(now) {
  actor.update((now - last) / 1000);
  last = now;
  actor.render(canvas, canvas.width / 2, canvas.height / 2, 1);
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);`,
        },
        {
          id: 'unity',
          label: 'Unity',
          title: 'Unity UPM 本地安装包',
          desc: '通过 Package Manager 安装 com.seric.runtime.tgz，将 .srb 与图集拖入 Assets 即可在 Scene 预览、点图选部件并自动绑定材质。',
          bullets: [
            '右键「Seric → 创建角色预制体」快速制作角色变体',
            '支持 Scene 视图部件点选、重叠菜单与骨架浏览器',
            '内置 SericBoneFollower 挂接武器、特效与骨骼层级',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unity/README.md`,
          code: `// 在 Unity 中驱动丝线角色动作、换装与挂点
public class HeroController : MonoBehaviour
{
    public SericAnimation seric;

    void Start()
    {
        seric.Play("待机呼吸", loop: true, mixDuration: 0.2f);
        seric.TrySetSkins(new[] { "炽焰赤刃" });
    }

    public void TriggerSlash()
    {
        seric.Play("跃起挥斩", loop: false, mixDuration: 0.15f);
    }
}`,
        },
        {
          id: 'godot',
          label: 'Godot 4.3',
          title: 'Godot 4.3 原生 GDExtension',
          desc: '将插件目录复制到 res://addons/seric/ 并启用，直接把 .srb 拖入 2D 场景即可播放。SDK 预置 Windows x64、Linux x64/ARM64 与 macOS 通用库。',
          bullets: [
            '2D 编辑器内直接支持部件点选与透明穿透高亮',
            '原生 C++ GDExtension 桥接 seric_ffi，零脚本性能瓶颈',
            'GDScript 直接按原名调用动作、换装与骨骼挂点查询',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-godot/README.md`,
          code: `extends SericCharacter

func _ready() -> void:
    play_animation("待机呼吸", true, 0.2)
    set_skins(["炽焰赤刃"])

func _input(event: InputEvent) -> void:
    if event is InputEventMouseButton and event.pressed:
        var hits := pick_slots(get_local_mouse_position())
        highlight_slot(hits[0] if hits.size() > 0 else "")`,
        },
        {
          id: 'unreal',
          label: 'Unreal Engine 5',
          title: 'Unreal Engine 5 插件（C++ & 蓝图）',
          desc: '将 SericRuntime 放入工程 Plugins/ 编译后，在 Content Browser 直接导入角色包并拖入关卡，图集与混合材质自动绑定。',
          bullets: [
            '完整蓝图节点：Play Animation By Name、Set Skins By Name',
            '支持关卡射线拾取部件（Pick Slots From Ray）与高亮',
            '自动暴露 Bone.* 与 Slot.* Socket，方便挂接粒子与武器',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unreal/README.md`,
          code: `// UE5 C++ 组件调用示例（同样提供完整蓝图节点）
if (USericSkeletonComponent* Seric = FindComponentByClass<USericSkeletonComponent>())
{
    Seric->PlayAnimationByName(TEXT("跃起挥斩"), true, 0.2f);
    Seric->SetSkinsByName({ TEXT("炽焰赤刃") });
    FTransform Grip = Seric->GetSocketTransform(TEXT("Slot.剑柄"));
}`,
        },
        {
          id: 'cocos',
          label: 'Cocos Creator 3.8',
          title: 'Cocos Creator 3.8 动态网格组件',
          desc: '基于引擎原生动态网格绘制的 Canvas 组件，原生支持轨道混合、动画事件、换装、挂点与 SericSlotPicker 点选交互。',
          bullets: [
            '独立压缩包分发，内置编译优化后的运行时模块与 Shader 效果',
            '支持编辑态部件预览与运行态像素透明穿透拾取',
            '适合微信小游戏、H5 与跨端 2D 商业项目',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-cocos/README.md`,
          code: `import { _decorator, Component } from 'cc';
import { SericSkeleton } from './seric/SericSkeleton';
const { ccclass, property } = _decorator;

@ccclass('HeroActor')
export class HeroActor extends Component {
  @property(SericSkeleton) actor!: SericSkeleton;

  start() {
    this.actor.playAnimation('待机呼吸', true, 0.2);
    this.actor.setSkinNames(['炽焰赤刃']);
  }
}`,
        },
        {
          id: 'native',
          label: '.NET 8 / C99',
          title: '跨平台 C99 ABI 与 .NET 8 封装',
          desc: '通过 include/seric.h 与各平台原生动态库接入自研引擎、SDL/Raylib、MonoGame 或任意支持 C FFI 的语言。',
          bullets: [
            '提供 Win64 DLL（含 MSVC/MinGW 导入库）、Linux x64/ARM64 .so 与 macOS 通用 .dylib',
            '零 GC 压力的平铺顶点/索引/绘制批次缓冲输出',
            '.NET 8 提供强类型 SericPlayer 与 TryPlay / PickSlots 接口',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/C-API.md`,
          code: `// .NET 8 托管接口示例
using Seric.Runtime;

using var skeleton = SericSkeleton.Load("characters/Demo/Demo.srb");
using var player = new SericPlayer(skeleton);
player.TryPlay("待机呼吸", loop: true, mixSeconds: 0.2f);
player.TrySetSkins(new[] { "炽焰赤刃" });
player.Update(deltaTime);

var hits = player.PickSlots(localX, localY);`,
        },
        {
          id: 'mcp',
          label: 'CLI & AI MCP',
          title: '命令行批处理与 AI MCP 协议',
          desc: '内置 seric 命令行与 stdio MCP 服务器，把格式迁移、图集打包、拓扑审计与离线渲染全部融入自动化管线或 AI 工作流。',
          bullets: [
            'seric mcp 让支持 MCP 的 AI 客户端直接查看与操作骨骼工程',
            '一条命令导入 PSD / Live2D / Spine / DragonBones 为工程包',
            '支持离线渲染单帧 PNG、序列帧与 GIF，用于自动回归检查',
          ],
          docUrl: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md`,
          code: `# 一键生成演示工程并导出跨引擎角色包
seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo

# 纯 Rust 导入 Live2D 模型与图集打包
seric import-live2d hero.model3.json out/hero.sericproj
seric pack-atlas out/hero.sericproj out/packed

# 启动标准 stdio MCP 服务供 AI 助手调用
seric mcp`,
        },
      ],
    },
    download: {
      title: '从 GitHub Releases 免费获取丝线',
      desc: '所有正式发行包均由 GitHub Actions 自动构建并附带 SHA-256 校验文件，点击直达 GitHub 下载。',
      latestLabel: '当前正式版本',
      allReleases: '查看全部发行包与更新日志',
      sourceGuide: '查看源码构建指南',
      shaLabel: 'SHA-256 校验',
      cards: [
        {
          key: 'win',
          featured: true,
          title: 'Windows x64 桌面便携版',
          desc: '解压至可写目录双击 seric-editor.exe 即用。随包内置 CLI、插件宿主、C 头文件与 Win64 运行时。',
          asset: 'Seric-0.0.1-windows-x64.zip',
          cta: '下载 Windows ZIP',
        },
        {
          key: 'linux',
          featured: false,
          title: 'Linux x86_64 桌面发行版',
          desc: 'Ubuntu 22.04 构建，原生支持 X11 与 Wayland，内置编辑器、CLI 与 Linux x64 原生库。',
          asset: 'Seric-0.0.1-linux-x86_64.tar.gz',
          cta: '下载 Linux TAR.GZ',
        },
        {
          key: 'sdk',
          featured: false,
          title: '跨引擎 Runtime SDK',
          desc: '涵盖 Win64、Linux x64/ARM64 与 macOS 通用原生库，以及 C99、.NET 8、Godot 4.3 与 UE5 接入源码。',
          asset: 'Seric-0.0.1-Runtime-SDK.zip',
          cta: '下载 Runtime SDK',
        },
        {
          key: 'unity',
          featured: false,
          title: 'Unity UPM 运行时包',
          desc: 'Package Manager 本地安装，自带 URP/Built-in 材质、Scene 点图工具与骨骼跟随组件。',
          asset: 'com.seric.runtime-0.0.1.tgz',
          cta: '下载 Unity 包',
        },
        {
          key: 'web',
          featured: false,
          title: 'Web WASM 运行时',
          desc: '包含 seric_ffi.wasm、原生 ES 模块与 TypeScript 声明，支持 npm 安装或静态站点直引。',
          asset: 'seric-web-runtime-0.0.1.tgz',
          cta: '下载 Web 运行时',
        },
        {
          key: 'cocos',
          featured: false,
          title: 'Cocos Creator 3.8 组件',
          desc: 'Creator 3.8 Canvas 动态网格组件、Shader 与 SericSlotPicker 交互拾取脚本。',
          asset: 'Seric-0.0.1-Cocos-Creator-3.8.zip',
          cta: '下载 Cocos 组件',
        },
      ],
      macNote: 'macOS（Apple Silicon / Intel）用户：Runtime SDK 已内置双架构通用动态库；完整 Seric.app 桌面编辑器可按 GitHub README 源码命令一键构建。',
    },
    footer: {
      blurb: '丝线（Seric）是一套 MIT 开源的 Rust 原生 2D 骨骼动画编辑器、命令行与七端统一运行时。',
      links: [
        { label: 'GitHub 仓库', href: REPO_URL },
        { label: '正式发行包', href: RELEASES_URL },
        { label: '插件开发指南', href: `${REPO_URL}/blob/main/docs/plugin-dev-guide.md` },
        { label: 'AI / MCP 手册', href: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md` },
        { label: '问题反馈', href: ISSUES_URL },
      ],
      license: 'MIT License · 开源自由商用',
      attribution: '演练场部分机甲与特效素材改编自 DragonBonesJS 官方示例（MIT 许可），凝砂族素材为 Seric 演示原创作品。',
    },
  },

  en: {
    metaTitle: 'Seric — Native Rust 2D Skeletal Animation Editor & Cross-Engine Runtime',
    metaDesc: 'MIT open-source 2D skeletal animation suite: ~14 MB native Rust desktop editor, PSD/Live2D/Spine/DragonBones interchange, AI MCP, and one unified solver across 7 engines.',
    skipLink: 'Skip to main content',
    brandTitle: 'Seric',
    brandSub: '2D Animation Suite',
    nav: {
      runtime: 'Live Runtime',
      editor: 'Editor',
      advantages: 'Why Seric',
      engines: 'Runtimes',
      download: 'Download',
      github: 'GitHub',
      downloadBtn: 'Get v0.0.1',
    },
    hero: {
      title: 'One Rust Core from 2D Rigging to Seven Runtimes',
      lead: 'Seric is an MIT-licensed 2D skeletal animation editor and unified runtime. Import PSD, Live2D, DragonBones, and Spine assets natively, rig meshes and spring physics in a ~14 MB desktop app, and export compact .srb packages directly to Web and major game engines.',
      ctaDownload: 'Download on GitHub',
      ctaLab: 'Open Live Lab',
      ctaRepo: 'View Source',
      fact1Val: 'MIT · Zero Fees',
      fact1Sub: 'No per-seat licenses, no runtime royalties',
      fact2Val: '~14 MB Native',
      fact2Sub: 'Pure Rust & GPU UI without Electron overhead',
      fact3Val: '7 Unified Targets',
      fact3Sub: 'Web / Unity / Godot / UE5 / Cocos / .NET / C',
      stageBadge: 'Live WebAssembly + WebGL 2 Runtime',
      stageHintDefault: 'Move cursor to sway spring physics · Click parts for alpha-masked picking · Scroll to zoom',
      stageHintPicked: 'Picked slot: ',
      stageHintLayers: 'layers (Alt+click cycles depth)',
      btnBones: 'Bones',
      btnGust: 'Wind Gust',
      btnRefit: 'Reset View',
      telBones: 'Bones',
      telTris: 'Tris',
      telDraws: 'Draws',
      telSolve: 'Solve',
      telSrb: 'SRB',
    },
    lab: {
      title: 'Real Exported .srb Characters Running Live in WebAssembly',
      desc: 'Nothing here is a pre-recorded video or GIF. Every showcase below loads an actual .srb character package exported by seric export-character and evaluates bones, skins, spring physics, and meshes in real time via seric_ffi.wasm and WebGL 2.',
      loading: 'Loading native .srb skeleton and atlas…',
      play: 'Play',
      pause: 'Pause',
      refit: 'Fit View',
      secAnim: 'Animations (0.2s Cross-Fade)',
      secSkins: 'Live Skin Switching',
      secPhysics: 'Real-Time Spring Physics',
      windLabel: 'Wind',
      gravityLabel: 'Gravity',
      speedLabel: 'Speed',
      btnGust: 'Send Wind Gust',
      btnResetPhys: 'Reset Inertia',
      secOverlays: 'Runtime Geometry Inspector',
      togBones: 'Skeleton Bones',
      togWire: 'Mesh Wireframe',
      togBounds: 'Mounts & Bounds',
      togLoop: 'Loop',
      secPick: 'Pixel-Accurate Alpha Picking',
      pickEmpty: 'Click any visible part on canvas to highlight it. Hold Alt to cycle overlapping layers; click empty space to clear.',
      pickHitPrefix: 'Highlighted: ',
      pickStack: 'Hit stack: ',
      secEvents: 'Live Keyframe Events',
      eventsEmpty: 'Switch to an action with event keyframes (e.g. Mecha 1502B walk / attack_02 or Seric Puppet leap slash) to observe live callbacks.',
      footerLeft: 'Every demo runs directly on runtimes/seric-web via loadSericPlayer.',
      footerLicense: 'DragonBonesJS MIT Attribution',
    },
    editor: {
      title: 'Inside the Native Desktop Editor',
      desc: 'Built in Rust with GPU-accelerated immediate-mode panels, five curated studio themes, five built-in locales, draggable workspace tabs, and an 8-chapter interactive tutorial system. Click any screenshot to inspect at full resolution.',
      zoomHint: 'Click to inspect full 1440×860 capture',
      closeLightbox: 'Close preview',
      tabs: [
        {
          id: 'animate',
          title: 'Animate & Live Physics Workspace',
          desc: 'Hierarchy outliner, bone viewport, 13 live spring physics constraints, and dopesheet timeline working in sync.',
          caption: 'Original Ningsha rig in Animate mode: 21 bones and 13 spring physics chains evaluated live.',
          img: './assets/screenshots/editor-animate-en.webp',
        },
        {
          id: 'setup',
          title: 'Setup Rigging & Weight Tools',
          desc: 'Bind skeletons, arrange draw order, edit mesh vertices, and paint smooth multi-bone weights with high-contrast overlays.',
          caption: 'Heavy Mecha 1002 in Setup mode with bone silhouette indicators and slot inspector.',
          img: './assets/screenshots/editor-setup-en.webp',
        },
        {
          id: 'curve',
          title: 'Multi-Channel Bezier Curve Editor',
          desc: 'Dedicated floating graph editor with translate/rotate/scale channels, tangent handles, and instant auto-fit framing.',
          caption: 'Refining motion curves on Mecha 1502B with visual easing handles and keyframe inspection.',
          img: './assets/screenshots/editor-curve-en.webp',
        },
        {
          id: 'plugins',
          title: 'Four-Runtime Plugin Workbench',
          desc: 'Ships with zero-dependency embedded Lua 5.4 plus hot-reloading JavaScript, Python, and native C ABI plugins with full Ctrl+Z undo.',
          caption: 'Plugin dock in Midnight Indigo theme with declarative UI controls driving live project edits.',
          img: './assets/screenshots/editor-plugins-en.webp',
        },
        {
          id: 'export',
          title: 'Unified Export Studio',
          desc: 'Package .srb characters with baked alpha hit masks, export Spine 4.3 JSON, standalone offline HTML, or GIF/MP4/WebM.',
          caption: 'Export Studio outputs ready-to-drop character packages with relative atlases for every target.',
          img: './assets/screenshots/editor-export-en.webp',
        },
      ],
    },
    advantages: {
      title: 'Why Studios and Indie Teams Choose Seric',
      desc: 'Production rigging power without seat taxes, closed runtimes, or brittle format walls.',
      pillars: [
        {
          title: 'MIT Open Source, Zero Seat Tax',
          body: 'Both the desktop editor and all seven engine runtimes ship under the MIT License. Scale your animation team freely without recurring seat fees or runtime revenue clauses.',
          metric: 'License: MIT · $0 Seats · $0 Royalties',
          cyan: false,
        },
        {
          title: 'Universal Format Bridge, Zero Lock-In',
          body: 'Pure-Rust native importers slice PSD layers automatically and convert Live2D Cubism 3/4/5 (.moc3/.model3.json), DragonBones 5.x, and Spine 3.8/4.x — plus export back to Spine 4.3.',
          metric: 'PSD / Live2D / Spine / DragonBones -> .srb',
          cyan: true,
        },
        {
          title: 'One Deterministic Rust Solver Everywhere',
          body: 'IK, mesh skinning, spring physics, multi-track mixing, and two-color tinting all live in seric-core. Web WASM, Unity, Godot, UE5, Cocos, .NET, and C99 share identical math.',
          metric: '1 Core Solver -> 7 Native & Web Targets',
          cyan: false,
        },
        {
          title: 'Baked Pixel-Accurate Alpha Slot Picking',
          body: 'Exporting a character package automatically bakes 5%-alpha hit masks. Runtimes evaluate deformed mesh triangles, clipping, and draw order for exact click-through selection.',
          metric: '5% Alpha Mask · Depth-Ordered Hit Stack',
          cyan: true,
        },
        {
          title: 'AI-Native MCP & Four Plugin Runtimes',
          body: 'Run seric mcp over stdio so AI agents can inspect rigs, audit topology, and render preview frames. Extend the editor with embedded Lua 5.4, JS, Python, or native C ABI plugins.',
          metric: 'seric mcp + Lua 5.4 / JS / Python / C ABI',
          cyan: false,
        },
        {
          title: '14 MB Footprint & CI-Ready CLI Pipeline',
          body: 'Portable Windows build weighs ~14 MB and launches instantly with zero runtime installer. Includes multi-actor WAV timeline preview, single-file offline HTML export, and full CLI.',
          metric: '14 MB Portable · Single-File HTML · CLI',
          cyan: true,
        },
      ],
      compareTitle: 'Pipeline Comparison',
      compareHead: ['Capability', 'Seric', 'Legacy Commercial 2D Suites'],
      compareRows: [
        ['Licensing & Commercial Cost', 'MIT open source — free editor and all 7 runtimes with zero royalties', 'Expensive per-seat licenses or recurring subscriptions tied to runtime terms'],
        ['Existing Asset Migration', 'Native import for PSD, Live2D (.moc3), DragonBones, and Spine 3.8/4.x; exports Spine 4.3', 'Closed proprietary formats and strict version mismatches lock teams in'],
        ['Cross-Engine Parity', 'One Rust core compiled to native libs & WASM guarantees identical poses and physics', 'Separate runtime rewrites in C#/C++/JS frequently diverge in behavior'],
        ['AI & Script Automation', 'Built-in stdio MCP server, zero-dep Lua 5.4, JS/Python/DLL plugins, and full CLI', 'Limited scripting workflows and no native AI MCP inspection protocol'],
        ['Web & Client Review', 'One-click self-contained offline HTML (WASM + atlas) or 10 KB .srb web playback', 'Requires custom viewer hosting or heavy video/frame-sequence exports'],
        ['Footprint & Startup', 'Pure Rust + GPU UI in a ~14 MB portable zip with instant cold start', 'Heavy JVM / Electron bundles with higher idle memory usage'],
      ],
    },
    engines: {
      title: 'One Character Package, Seven Production Targets',
      desc: 'Export once via Export -> Engine Character Package. Animations, skins, bones, and slots retain their exact author names across every engine.',
      copy: 'Copy',
      copied: 'Copied',
      readDocs: 'Read Engine Docs on GitHub',
      items: [
        {
          id: 'web',
          label: 'Web (WASM)',
          title: 'Browser WebAssembly + WebGL 2',
          desc: 'Load .srb character packages via ES modules or @seric/web-runtime with multi-track mixing, skins, real-time physics, and slot picking — or export single-file offline HTML.',
          bullets: [
            'seric_ffi.wasm compiles the exact same Rust core used by the desktop editor',
            'bindSlotPicking enables pixel-accurate click highlighting in one call',
            'Ships with full TypeScript declarations (index.d.ts / player.d.ts)',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-web/README.md`,
          code: `import { loadSericPlayer } from '@seric/web-runtime';

const canvas = document.querySelector('#actor');
const actor = await loadSericPlayer('/characters/Demo/Demo.srb');

actor.playAnimation('跃起挥斩', true, 0.2);
actor.setSkinNames(['炽焰赤刃']);
actor.setPhysics(true, 8.0, 1.0);
actor.bindSlotPicking(canvas, (slot, hits) => {
  console.log('Picked slot:', slot, 'Stack depth:', hits.length);
});

let last = performance.now();
function loop(now) {
  actor.update((now - last) / 1000);
  last = now;
  actor.render(canvas, canvas.width / 2, canvas.height / 2, 1);
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);`,
        },
        {
          id: 'unity',
          label: 'Unity',
          title: 'Unity UPM Package',
          desc: 'Install com.seric.runtime.tgz via Package Manager, drop .srb + textures into Assets, and drag characters straight into your scene.',
          bullets: [
            'Create reusable character prefabs via Seric context menu',
            'Scene-view slot picking, overlap menu, and live skeleton browser',
            'SericBoneFollower attaches weapons, VFX, and gameplay sockets cleanly',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unity/README.md`,
          code: `// Drive animations, skins, and attachments in Unity C#
public class HeroController : MonoBehaviour
{
    public SericAnimation seric;

    void Start()
    {
        seric.Play("待机呼吸", loop: true, mixDuration: 0.2f);
        seric.TrySetSkins(new[] { "炽焰赤刃" });
    }

    public void TriggerSlash()
    {
        seric.Play("跃起挥斩", loop: false, mixDuration: 0.15f);
    }
}`,
        },
        {
          id: 'godot',
          label: 'Godot 4.3',
          title: 'Godot 4.3 Native GDExtension',
          desc: 'Copy into res://addons/seric/ and enable the plugin. Prebuilt binaries cover Windows x64, Linux x64/ARM64, and universal macOS.',
          bullets: [
            '2D viewport part picking and highlight directly inside the Godot editor',
            'Native C++ GDExtension backed by seric_ffi for full frame budgets',
            'Clean GDScript API for animation tracks, skins, and bone sockets',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-godot/README.md`,
          code: `extends SericCharacter

func _ready() -> void:
    play_animation("待机呼吸", true, 0.2)
    set_skins(["炽焰赤刃"])

func _input(event: InputEvent) -> void:
    if event is InputEventMouseButton and event.pressed:
        var hits := pick_slots(get_local_mouse_position())
        highlight_slot(hits[0] if hits.size() > 0 else "")`,
        },
        {
          id: 'unreal',
          label: 'Unreal Engine 5',
          title: 'Unreal Engine 5 Plugin (C++ & Blueprints)',
          desc: 'Drop SericRuntime into Plugins/, compile your C++ project, and import characters directly in Content Browser with bound blend materials.',
          bullets: [
            'Full Blueprint support: Play Animation By Name & Set Skins By Name',
            'Level ray picking (Pick Slots From Ray) and part highlight',
            'Automatic Bone.* and Slot.* sockets for weapons and Niagara VFX',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unreal/README.md`,
          code: `// UE5 C++ runtime component (full Blueprint nodes also included)
if (USericSkeletonComponent* Seric = FindComponentByClass<USericSkeletonComponent>())
{
    Seric->PlayAnimationByName(TEXT("跃起挥斩"), true, 0.2f);
    Seric->SetSkinsByName({ TEXT("炽焰赤刃") });
    FTransform Grip = Seric->GetSocketTransform(TEXT("Slot.剑柄"));
}`,
        },
        {
          id: 'cocos',
          label: 'Cocos Creator 3.8',
          title: 'Cocos Creator 3.8 Dynamic Mesh Component',
          desc: 'Canvas playback component powered by native dynamic meshes with multi-track mixing, events, skin compositing, and SericSlotPicker.',
          bullets: [
            'Standalone package with pre-optimized runtime bundle and custom effect',
            'Supports editor part preview and runtime alpha-masked hit queries',
            'Ready for H5, mini-games, and cross-platform 2D titles',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-cocos/README.md`,
          code: `import { _decorator, Component } from 'cc';
import { SericSkeleton } from './seric/SericSkeleton';
const { ccclass, property } = _decorator;

@ccclass('HeroActor')
export class HeroActor extends Component {
  @property(SericSkeleton) actor!: SericSkeleton;

  start() {
    this.actor.playAnimation('待机呼吸', true, 0.2);
    this.actor.setSkinNames(['炽焰赤刃']);
  }
}`,
        },
        {
          id: 'native',
          label: '.NET 8 / C99',
          title: 'Cross-Platform C99 ABI & .NET 8 SDK',
          desc: 'Integrate with custom engines, SDL, Raylib, MonoGame, or any FFI-capable language via include/seric.h and prebuilt native libraries.',
          bullets: [
            'Win64 DLL (with MSVC/MinGW import libs), Linux x64/ARM64 .so, universal macOS .dylib',
            'Flat zero-allocation vertex, index, and draw command buffers per frame',
            'Strongly-typed .NET 8 SericPlayer wrapper with TryPlay and PickSlots',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/C-API.md`,
          code: `// Managed .NET 8 API example
using Seric.Runtime;

using var skeleton = SericSkeleton.Load("characters/Demo/Demo.srb");
using var player = new SericPlayer(skeleton);
player.TryPlay("待机呼吸", loop: true, mixSeconds: 0.2f);
player.TrySetSkins(new[] { "炽焰赤刃" });
player.Update(deltaTime);

var hits = player.PickSlots(localX, localY);`,
        },
        {
          id: 'mcp',
          label: 'CLI & AI MCP',
          title: 'Batch CLI & AI MCP Server',
          desc: 'Automate asset conversion, atlas packing, structural audits, and headless rendering via CLI — or connect AI assistants over stdio MCP.',
          bullets: [
            'seric mcp exposes rig inspection, editing, and frame rendering to AI tools',
            'Convert PSD, Live2D, Spine, and DragonBones into .sericproj in one command',
            'Headless PNG frame and GIF export for automated visual regression checks',
          ],
          docUrl: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md`,
          code: `# Generate built-in demo and export cross-engine character package
seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo

# Import Live2D model in pure Rust and pack single atlas
seric import-live2d hero.model3.json out/hero.sericproj
seric pack-atlas out/hero.sericproj out/packed

# Start stdio MCP server for AI clients
seric mcp`,
        },
      ],
    },
    download: {
      title: 'Download Free from GitHub Releases',
      desc: 'Every release artifact is built transparently by GitHub Actions and paired with a matching SHA-256 checksum file.',
      latestLabel: 'Latest Release',
      allReleases: 'All Releases & Changelog',
      sourceGuide: 'Build from Source Guide',
      shaLabel: 'SHA-256',
      cards: [
        {
          key: 'win',
          featured: true,
          title: 'Windows x64 Portable Desktop',
          desc: 'Extract anywhere and launch seric-editor.exe. Includes CLI, plugin host, C headers, and Win64 runtime libraries.',
          asset: 'Seric-0.0.1-windows-x64.zip',
          cta: 'Download Windows ZIP',
        },
        {
          key: 'linux',
          featured: false,
          title: 'Linux x86_64 Desktop',
          desc: 'Built on Ubuntu 22.04 with X11 & Wayland support, bundling editor, CLI, and Linux x64 native runtime.',
          asset: 'Seric-0.0.1-linux-x86_64.tar.gz',
          cta: 'Download Linux TAR.GZ',
        },
        {
          key: 'sdk',
          featured: false,
          title: 'Cross-Engine Runtime SDK',
          desc: 'Prebuilt libraries for Win64, Linux x64/ARM64, and universal macOS alongside C99, .NET 8, Godot 4.3, and UE5 integrations.',
          asset: 'Seric-0.0.1-Runtime-SDK.zip',
          cta: 'Download Runtime SDK',
        },
        {
          key: 'unity',
          featured: false,
          title: 'Unity UPM Runtime',
          desc: 'Local Package Manager archive with shaders, URP/Built-in materials, Scene picking, and bone followers.',
          asset: 'com.seric.runtime-0.0.1.tgz',
          cta: 'Download Unity Package',
        },
        {
          key: 'web',
          featured: false,
          title: 'Web WASM Runtime',
          desc: 'Bundles seric_ffi.wasm, ES modules, and TypeScript types for npm bundlers or static websites.',
          asset: 'seric-web-runtime-0.0.1.tgz',
          cta: 'Download Web Runtime',
        },
        {
          key: 'cocos',
          featured: false,
          title: 'Cocos Creator 3.8 Extension',
          desc: 'Dynamic mesh Canvas component, effect shader, and SericSlotPicker interaction helper.',
          asset: 'Seric-0.0.1-Cocos-Creator-3.8.zip',
          cta: 'Download Cocos Package',
        },
      ],
      macNote: 'macOS (Apple Silicon & Intel): Universal native libraries are bundled in Runtime SDK; build Seric.app locally from source in one command via the GitHub README.',
    },
    footer: {
      blurb: 'Seric is an MIT open-source native Rust 2D skeletal animation editor, CLI pipeline, and unified seven-engine runtime.',
      links: [
        { label: 'GitHub Repo', href: REPO_URL },
        { label: 'Releases', href: RELEASES_URL },
        { label: 'Plugin Guide', href: `${REPO_URL}/blob/main/docs/plugin-dev-guide.md` },
        { label: 'AI / MCP Guide', href: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md` },
        { label: 'Issues', href: ISSUES_URL },
      ],
      license: 'MIT License · Free for Commercial & Indie Use',
      attribution: 'Selected mecha and VFX showcase rigs are adapted from DragonBonesJS official samples under the MIT License; Ningsha is an original Seric showcase rig.',
    },
  },
};
