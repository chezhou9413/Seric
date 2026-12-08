// 丝线官网中英双语产品文案、实景截图配置、七端接入代码示例与发行包清单
export const REPO_URL = 'https://github.com/chezhou9413/Seric';
export const RELEASES_URL = `${REPO_URL}/releases/latest`;
export const ISSUES_URL = `${REPO_URL}/issues`;
const DOTNET_DEV_ARCHIVE = 'Seric-DotNet-dev.zip';

export const I18N = {
  zh: {
    metaTitle: '丝线 Seric — 开源 2D 骨骼动画编辑器与跨引擎运行时',
    metaDesc: 'MIT 开源的 2D 骨骼动画编辑器和跨引擎运行时：支持自由拆分停靠工作区、单文件 .seric 工程、PSD/Live2D/Spine/DragonBones 导入，以及 Web、Unity、Godot、UE5、Cocos、.NET 与 C99 统一运行。',
    skipLink: '跳到正文',
    brandTitle: '丝线',
    brandSub: 'Seric',
    pages: {
      overview: '概览',
      editor: '编辑器',
      demo: '在线演示',
      runtimes: '引擎接入',
      projects: '项目接入',
      download: '下载',
    },
    nav: {
      github: 'GitHub',
      downloadBtn: '下载',
    },
    pager: {
      prev: '上一页：',
      next: '下一页：',
    },
    hero: {
      title: '给 2D 角色做骨骼动画，画完直接进引擎',
      lead: '丝线（Seric）是一款 MIT 开源的 2D 骨骼动画编辑器与跨引擎运行时。读得进 PSD、Live2D、Spine 和 DragonBones，工程存成一个 .seric 单文件，导出 .srb 后直接跑在网页和七大游戏引擎里，不按席位收年费。',
      ctaDownload: '免费下载',
      ctaDemo: '打开在线演示',
      ctaRhythm: '试玩节奏对决',
      fact1Val: 'MIT 开源免费',
      fact1Sub: '个人和商业项目都能用，没有席位费和抽成',
      fact2Val: '单文件 .seric 工程',
      fact2Sub: '贴图、音频和界面排版打包在一起，拷走就能打开',
      fact3Val: '一套内核跑七端',
      fact3Sub: 'Web、Unity、Godot、UE5、Cocos、.NET、C99 行为一致',
      stageBadge: 'WebAssembly 实时渲染',
      stageHintDefault: '点击角色部件可像素级拾取，按 Alt 穿透重叠层，拖拽平移，滚轮缩放',
      stageHintPicked: '命中插槽：',
      stageHintLayers: '层（按 Alt 切换）',
      btnBones: '骨骼',
      btnWire: '网格线框',
      btnRefit: '复位',
      telBones: '骨骼',
      telTris: '面数',
      telDraws: '批次',
      telSolve: '求解',
      telSrb: '体积',
      routes: [
        {
          page: 'editor',
          title: '桌面编辑器与自由排版',
          desc: '层级树、属性、独立约束专板与时间轴都能自由拆合并，支持曲线精修和四语言脚本插件。',
          cta: '查看编辑器实景',
        },
        {
          page: 'demo',
          title: '在线演练场与节奏对决',
          desc: '直接在浏览器里试跑原生 .srb 角色包，或者打开手机/电脑都能玩的《闹吃大战骨振兴》。',
          cta: '进入在线演示',
        },
        {
          page: 'runtimes',
          title: '七大引擎运行时与 CLI',
          desc: '同一份 Rust 求解器编译到 Web、Unity、Godot 4.3、UE5、Cocos 3.8、.NET 和 C99，附完整示例。',
          cta: '查看接入方式',
        },
      ],
    },
    editor: {
      title: '桌面编辑器实景',
      desc: '用 Rust 写的桌面工作台，解压打开就能用。下面 5 张图都是编辑器实际界面，点击可以放大看细节。',
      zoomHint: '点击看 1440×860 原图',
      closeLightbox: '关闭',
      tabs: [
        {
          id: 'animate',
          title: '动画与摄影表时间轴',
          desc: '骨骼视口、层级大纲与关键帧时间轴联动，支持选中关键帧改数值、曲线和 Alt+滚轮缩放时间线。',
          caption: '「闹吃」角色动画工程：17 根骨骼、口型附件切换与 143 秒双人节拍时间轴。',
          img: './assets/screenshots/editor-animate-zh.webp',
        },
        {
          id: 'setup',
          title: '骨骼装配与权重绘制',
          desc: '装配模式改顶点自动同步 UV 不拉扯画面，支持多骨权重笔刷、绘制顺序和网格细分。',
          caption: '「古振兴」角色装配视图：调整骨骼父子层级、关节位置与插槽绘制顺序。',
          img: './assets/screenshots/editor-setup-zh.webp',
        },
        {
          id: 'curve',
          title: '贝塞尔曲线编辑器',
          desc: '逐通道微调位置、旋转、缩放和约束曲线，支持自动平滑、镜像对齐与自由折角切线。',
          caption: '曲线编辑器浮窗：直接拖拽关键帧手柄控制节奏起落和回弹幅度。',
          img: './assets/screenshots/editor-curve-zh.webp',
        },
        {
          id: 'plugins',
          title: '脚本与原生插件栏',
          desc: '内置零依赖 Lua 5.4，同时也支持 JavaScript、Python 和 C ABI 插件，改动全部接入撤销栈。',
          caption: '脚本插件工作台：直接在工程里运行姿态翻转、弹性生成或骨架体检脚本。',
          img: './assets/screenshots/editor-plugins-zh.webp',
        },
        {
          id: 'export',
          title: '多端导出中心',
          desc: '一套工程按需导出 .srb 引擎角色包、单文件 .seric、Spine 4.3、单文件 HTML、GIF 或视频。',
          caption: '导出中心：将角色打包成带图集与像素点图遮罩的跨引擎角色目录。',
          img: './assets/screenshots/editor-export-zh.webp',
        },
      ],
      specs: [
        {
          title: '排版、装配与动画工作流',
          draft: false,
          items: [
            '界面像 Blender 一样自由排布：层级大纲、属性栏、独立约束专板、时间轴和曲线编辑器都可以拖拽合并为标签页，或拆分到任意一侧。',
            '单文件 .seric 工程会把主骨架、附加多角色场景、贴图、WAV 音轨和工作区布局打包在一起，直接发给同事就能打开。',
            '装配期调网格顶点会自动同步 UV，画面保持原样不变形；切到动画模式再做 FFD 变形、控制钉和晶格动画，不再互相打架。',
            '摄影表时间轴支持框选、右键菜单、选中关键帧直接编辑时间/数值/缓动，按住 Alt 加滚轮就能围绕鼠标位置缩放时间轴。',
          ],
        },
        {
          title: '素材互通、约束与自动化',
          draft: true,
          items: [
            '直接导入 PSD 可见图层、Live2D（.model3.json / .moc3 / .motion3.json）、DragonBones 5.x 以及 Spine 3.8 和 4.x，也支持导出 Spine 4.3。',
            '内置 IK、物理弹簧、变换约束、贝塞尔路径约束、滑块驱动与多皮肤换装，多角色可以放在同一舞台对拍。',
            '导出引擎角色包时自动烘焙像素级透明穿透遮罩，运行时可直接点选具体部位，不用手动给每个部件摆碰撞盒。',
            '命令行 seric 覆盖格式转换、图集打包、编译 .srb 和离线渲染，并自带 stdio MCP 服务方便 AI 助手读写骨架。',
          ],
        },
      ],
    },
    demo: {
      title: '浏览器里直接跑真实 .srb 角色包',
      desc: '这里放的不是预渲染视频，而是由编辑器导出的闹吃（90.6 KB）和古振兴（117.8 KB）两个二进制 .srb 文件，在当前网页用 seric_ffi.wasm 实时解算、WebGL 2 绘制。',
      rhythmTitle: '《闹吃大战骨振兴》网页节奏对决',
      rhythmDesc: '同一套 .srb 角色包做的双人音游试玩：实时节拍判定、口型与重拍动作切换，打开就能玩。',
      rhythmCta: '开始试玩',
      rhythmDevice: '支持手机触屏和电脑键盘',
      loading: '正在加载 .srb 骨架和图集…',
      play: '播放',
      pause: '暂停',
      refit: '居中',
      secAnim: '动作切换（0.2s 混合）',
      speedLabel: '倍速',
      secOverlays: '叠加检视',
      togBones: '骨骼层级',
      togWire: '网格线框',
      togBounds: '挂点与包围盒',
      togLoop: '循环',
      secPick: '像素级透明点图',
      pickEmpty: '点击画布上的角色部位即可查看命中的插槽；按住 Alt 再点可以切到被遮挡的下层部件。',
      pickHitPrefix: '当前命中：',
      pickStack: '重叠列表：',
    },
    runtimes: {
      title: '一套角色包，七个平台同一种表现',
      desc: '编辑器导出的引擎角色包保留工程里的原始动作名、皮肤名、骨骼名和插槽名。所有平台共用同一套 Rust 求解器，避免换引擎后动作走样。',
      copy: '复制代码',
      copied: '已复制',
      readDocs: '打开 GitHub 文档',
      items: [
        {
          id: 'web',
          label: 'Web (WASM)',
          title: '浏览器 WebAssembly + WebGL 2',
          desc: '直接用原生 ES 模块或 @seric/web-runtime 加载 .srb 和图集，支持多轨混合、换装、弹簧物理与像素级点选；也能在编辑器里直接导出单个离线 HTML 给美术或策划审阅。',
          bullets: [
            'seric_ffi.wasm 与桌面编辑器共用同一份 Rust 核心源码',
            '一行 bindSlotPicking 启用透明穿透部件拾取',
            '自带完整 TypeScript 类型声明文件',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-web/README.md`,
          code: `import { loadSericPlayer } from '@seric/web-runtime';

const canvas = document.querySelector('#actor');
const actor = await loadSericPlayer('/characters/Fedora/Fedora.srb');

actor.playAnimation('sing_phrase', true, 0.2);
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
          title: 'Unity 本地安装包（UPM）',
          desc: '在 Package Manager 里从本地磁盘添加 com.seric.runtime.tgz，把角色包拖进 Assets 就能在 Scene 预览和点选部件，支持 URP 与 Built-in 管线。',
          bullets: [
            '右键「Seric → 创建角色预制体」直接生成可复用变体',
            'Scene 视图里可以直接点选插槽并查看层级',
            '内置 SericBoneFollower，方便给手部或头部挂特效和武器',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unity/README.md`,
          code: `public class HeroController : MonoBehaviour
{
    public SericAnimation seric;

    void Start()
    {
        seric.Play("idle", loop: true, mixDuration: 0.2f);
    }

    public void OnBeatAccent()
    {
        seric.Play("accent", loop: false, mixDuration: 0.12f);
    }
}`,
        },
        {
          id: 'godot',
          label: 'Godot 4.3',
          title: 'Godot 4.3 GDExtension 插件',
          desc: '把插件复制到 res://addons/seric/ 并在项目设置里启用，直接把 .srb 拖进 2D 场景即可播放。SDK 里已经打包好 Windows、Linux（x64/ARM64）与 macOS 原生库。',
          bullets: [
            '原生 C++ GDExtension 调用 seric_ffi，没有脚本层求值开销',
            '2D 视口支持部件点选和按需获取骨骼挂点',
            'GDScript 直接按原始名称播放动作和切换皮肤',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-godot/README.md`,
          code: `extends SericCharacter

func _ready() -> void:
    play_animation("idle", true, 0.2)

func _input(event: InputEvent) -> void:
    if event is InputEventMouseButton and event.pressed:
        var hits := pick_slots(get_local_mouse_position())
        highlight_slot(hits[0] if hits.size() > 0 else "")`,
        },
        {
          id: 'unreal',
          label: 'Unreal Engine 5',
          title: 'Unreal Engine 5（C++ 与蓝图）',
          desc: '把 SericRuntime 放到工程的 Plugins/ 目录后编译，在 Content Browser 直接导入角色包并拖进关卡，图集和混合材质自动关联。',
          bullets: [
            '提供完整的蓝图节点与 C++ 组件接口',
            '支持关卡内射线点选部件（Pick Slots From Ray）',
            '自动暴露 Bone.* 与 Slot.* Socket 供挂接粒子和道具',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unreal/README.md`,
          code: `if (USericSkeletonComponent* Seric = FindComponentByClass<USericSkeletonComponent>())
{
    Seric->PlayAnimationByName(TEXT("sing_phrase"), true, 0.2f);
    FTransform Hand = Seric->GetSocketTransform(TEXT("Slot.手部"));
}`,
        },
        {
          id: 'cocos',
          label: 'Cocos Creator 3.8',
          title: 'Cocos Creator 3.8 动态网格组件',
          desc: '基于 Creator 3.8 原生动态网格渲染的 Canvas 组件，适合 H5、微信小游戏和跨端 2D 项目，支持轨道混合、动画事件、换装和部件命中查询。',
          bullets: [
            '独立压缩包分发，内置编译好的运行时模块与材质效果',
            '支持编辑态预览和运行态像素透明穿透拾取',
            'TypeScript API 与 Web 端保持一致，迁移成本低',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-cocos/README.md`,
          code: `import { _decorator, Component } from 'cc';
import { SericSkeleton } from './seric/SericSkeleton';
const { ccclass, property } = _decorator;

@ccclass('StageActor')
export class StageActor extends Component {
  @property(SericSkeleton) actor!: SericSkeleton;

  start() {
    this.actor.playAnimation('idle', true, 0.2);
  }
}`,
        },
        {
          id: 'native',
          label: '.NET 8 / C99',
          title: '跨平台 C99 ABI 与 .NET 8 封装',
          desc: '使用自研引擎、SDL、Raylib、MonoGame 或其他带 FFI 的语言时，直接对接 include/seric.h 和对应平台的动态库即可拿到平铺顶点与绘制批次。',
          bullets: [
            '提供 Win64 DLL（含 MSVC/MinGW 导入库）、Linux x64/ARM64 .so 和 macOS 通用 .dylib',
            '连续内存输出顶点、索引与批次，减少托管语言 GC 压力',
            '.NET 8 封装开箱提供 SericSkeleton / SericPlayer 类型',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/C-API.md`,
          code: `using Seric.Runtime;

var bytes = System.IO.File.ReadAllBytes("characters/Fedora/Fedora.srb");
using var skeleton = SericSkeleton.LoadSrb(bytes);
using var player = new SericPlayer(skeleton);
player.TryPlay("sing_phrase", looping: true, mixDuration: 0.2f);
player.Update(deltaTime);

var hits = player.PickSlots(localX, localY);`,
        },
        {
          id: 'mcp',
          label: 'CLI & MCP',
          title: '命令行批处理与 AI MCP 接口',
          desc: '无头命令行工具 seric 适合写进构建脚本或美术导出流程，同时内置 stdio MCP 服务，让 AI 编程助手能直接读骨架结构、做体检和改绑定。',
          bullets: [
            '直接读写单文件 .seric 与历史 .sericproj 目录',
            '支持命令行导入 PSD / Live2D / Spine / DragonBones 并打包图集',
            '内置 seric mcp，无需额外写桥接服务',
          ],
          docUrl: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md`,
          code: `# 生成内置示例、查看骨架摘要并导出引擎角色包
seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo

# 启动标准 stdio MCP 服务供 AI 助手接入
seric mcp`,
        },
      ],
      compareTitle: '工程特性对照',
      compareHead: ['关注点', '丝线 Seric', '传统商业 2D 骨骼软件'],
      compareRows: [
        ['授权与成本', 'MIT 开源，编辑器和七端运行时均免费，无席位与营收限制', '按席位买断或年付订阅，团队扩人成本随人头增长'],
        ['工程与资产迁移', '单文件 .seric 打包贴图和音轨；原生导入 PSD、Live2D、DragonBones 与 Spine 3.8/4.x，可导出 Spine 4.3', '多为封闭私有格式，跨工具或跨大版本迁移容易断兼容'],
        ['跨引擎一致性', '同一套 Rust 核心同时编译成原生库与 WASM，求解、物理和点图结果一致', '不同引擎由不同语言各自实现，升级周期与边界行为容易分叉'],
        ['界面与扩展性', 'Blender 式自由拆合并面板 + Lua 5.4 / JS / Python / DLL 插件 + stdio MCP', '界面排版受限，缺少轻量化多语言脚本与标准 AI 协议'],
        ['审阅与网页交付', '直接导出单文件离线 HTML 或几十 KB 的 .srb 在浏览器实时跑', '常需输出大体积视频/序列帧，或单独维护网页预览工程'],
      ],
    },
    projects: {
      title: '项目接入',
      intro: '下载完整示例，查看宿主项目怎样加载丝线动画、驱动已有贴图。',
      api: '.NET 运行时 API',
      openCase: '查看 RimWorld 案例',
      caseTitle: 'RimWorld 1.7 模组案例',
      summary: '用丝线 .NET 8 运行时让原版智人随呼吸起伏，让防尘大衣的下摆随脚步摆动。同一个案例还演示了哈士奇摇尾和挂在头部的独立飘带动画。',
      download: '下载 RimWorld 示例 ZIP',
      checksum: 'SHA-256 校验文件',
      plate: '源工程中的绑定参考图',
      body: '躯干正面',
      hem: '衣摆正面',
      husky: '哈士奇侧面',
      grid: '每张图使用 17 × 17 个格点定位形变。游戏中保留角色和衣物原有的贴图与颜色。',
      installTitle: '在游戏中查看',
      install: '解压后，将含有 About 的 SericRimWorldExample 文件夹复制到 RimWorld 的 Mods 目录。先启用 Harmony，再启用示例模组，然后载入有原版智人或哈士奇的地图。',
      editTitle: '编辑动画与源码',
      edit: 'Art/Seric 内有三份可编辑的 .seric 工程。模组 C# 源码位于内层 1.7/Source，使用 .NET 10 SDK 编译。根目录的 README.md 说明了动画导出、编译和部署步骤。',
    },
    download: {
      title: '下载丝线',
      desc: '所有正式发行包由 GitHub Actions 自动构建并附带 SHA-256 校验文件。解压即可运行，不写注册表，不依赖外部运行库。',
      latestLabel: '当前版本',
      allReleases: '发行说明与全部版本',
      sourceGuide: '从源码构建',
      shaLabel: 'SHA-256',
      recWinTitle: 'Windows x64 桌面便携版',
      recWinDesc: '解压整个 ZIP 到任意可写目录，双击 seric-editor.exe 即可使用，随包附带 seric 命令行、插件宿主与 Win64 运行时。',
      recWinCta: '下载 Windows ZIP',
      recLinuxTitle: 'Linux x86_64 桌面发行版',
      recLinuxDesc: '在 Ubuntu 22.04 上构建，支持 X11 和 Wayland，包含桌面编辑器、seric 命令行与 Linux x64 原生库。',
      recLinuxCta: '下载 Linux TAR.GZ',
      groupDesktop: '桌面编辑器',
      groupRuntimes: '游戏引擎与运行时包',
      cliTitle: '下载后三条命令快速体验 CLI',
      cliCopy: '复制命令',
      cliCopied: '已复制',
      cliSnippet: `seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo`,
      cardsDesktop: [
        {
          key: 'win',
          featured: true,
          title: 'Windows x64 桌面便携版',
          desc: '解压即用，保留同目录插件、语言包和示例教程，内含 seric CLI、C 头文件与 Win64 动态库。',
          asset: 'Seric-{version}-windows-x64.zip',
          cta: '下载 Windows ZIP',
        },
        {
          key: 'linux',
          featured: false,
          title: 'Linux x86_64 桌面发行版',
          desc: '支持 X11 与 Wayland（需要系统已安装 OpenGL、ALSA 与中文字体），内含编辑器与 CLI。',
          asset: 'Seric-{version}-linux-x86_64.tar.gz',
          cta: '下载 Linux TAR.GZ',
        },
      ],
      cardsRuntimes: [
        {
          key: 'sdk',
          title: '跨引擎 Runtime SDK',
          desc: '含 Win64、Linux x64/ARM64 与 macOS 双架构原生库，以及 C99、.NET 8、Godot 4.3、UE5 接入源码。',
          asset: 'Seric-{version}-Runtime-SDK.zip',
          cta: '下载 Runtime SDK',
        },
        {
          key: 'dotnet-dev',
          title: '.NET 8 运行时（开发版）',
          desc: '按插槽驱动已有网格、叠加形变并细分四角贴图。含 C# 源码、托管 DLL 和 0.0.3 的 Windows、Linux、macOS 原生库。',
          siteAsset: DOTNET_DEV_ARCHIVE,
          cta: '下载 .NET 开发包',
        },
        {
          key: 'unity',
          title: 'Unity UPM 本地包',
          desc: '通过 Package Manager 安装，带 URP/Built-in 材质、Scene 点图工具和骨骼跟随脚本。',
          asset: 'com.seric.runtime-{version}.tgz',
          cta: '下载 Unity 包',
        },
        {
          key: 'web',
          title: 'Web WASM 运行时',
          desc: '包含 seric_ffi.wasm、ES 模块与 TypeScript 声明，可直接 npm 安装或放进静态站点使用。',
          asset: 'seric-web-runtime-{version}.tgz',
          cta: '下载 Web 运行时',
        },
        {
          key: 'cocos',
          title: 'Cocos Creator 3.8 组件',
          desc: 'Creator 3.8 Canvas 动态网格播放组件、材质与 SericSlotPicker 点选脚本。',
          asset: 'Seric-{version}-Cocos-Creator-3.8.zip',
          cta: '下载 Cocos 组件',
        },
      ],
      macNote: 'macOS（Apple Silicon / Intel）用户：Runtime SDK 已附带双架构通用原生库；完整 Seric.app 桌面版可参照 GitHub README 运行 bash scripts/build-desktop.sh 构建。',
    },
    footer: {
      license: 'MIT License · 开源免费',
      note: '官网演示角色（闹吃 / 古振兴）直接由 seric_ffi.wasm 实时驱动',
      links: [
        { label: 'GitHub', href: REPO_URL },
        { label: 'Releases', href: RELEASES_URL },
        { label: '插件开发指南', href: `${REPO_URL}/blob/main/docs/plugin-dev-guide.md` },
        { label: 'AI / MCP 手册', href: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md` },
        { label: '提交问题', href: ISSUES_URL },
      ],
    },
  },

  en: {
    metaTitle: 'Seric — Open-Source 2D Skeletal Animation Editor & Runtime',
    metaDesc: 'MIT-licensed 2D skeletal animation editor and unified runtime with customizable docking UI, single-file .seric projects, PSD/Live2D/Spine/DragonBones import, and 7 engine targets.',
    skipLink: 'Skip to content',
    brandTitle: 'Seric',
    brandSub: '2D Animation',
    pages: {
      overview: 'Overview',
      editor: 'Editor',
      demo: 'Live Demo',
      runtimes: 'Runtimes',
      projects: 'Projects',
      download: 'Download',
    },
    nav: {
      github: 'GitHub',
      downloadBtn: 'Download',
    },
    pager: {
      prev: 'Previous: ',
      next: 'Next: ',
    },
    hero: {
      title: '2D skeletal animation, built to ship straight to your engine.',
      lead: 'Seric is an MIT-licensed 2D rigging editor and cross-engine runtime written in Rust. Import PSD, Live2D, Spine, or DragonBones files, keep everything inside one portable .seric project, and export compact .srb rigs to the web and six native targets.',
      ctaDownload: 'Download Free',
      ctaDemo: 'Try Live Demo',
      ctaRhythm: 'Play Rhythm Duel',
      fact1Val: 'MIT Licensed',
      fact1Sub: 'Free for indie and commercial teams with no seat fees',
      fact2Val: 'Single-File .seric',
      fact2Sub: 'Rigs, textures, audio, and layouts bundled in one file',
      fact3Val: 'One Core, 7 Targets',
      fact3Sub: 'Web, Unity, Godot, UE5, Cocos, .NET 8, and C99',
      stageBadge: 'Live WebAssembly Stage',
      stageHintDefault: 'Click any body part to pick by alpha · Alt cycles layers · Drag to pan · Scroll to zoom',
      stageHintPicked: 'Picked slot: ',
      stageHintLayers: 'layers (Alt cycles)',
      btnBones: 'Bones',
      btnWire: 'Wireframe',
      btnRefit: 'Reset',
      telBones: 'Bones',
      telTris: 'Tris',
      telDraws: 'Draws',
      telSolve: 'Solve',
      telSrb: 'Size',
      routes: [
        {
          page: 'editor',
          title: 'Customizable Desktop Editor',
          desc: 'Split, merge, and dock Outliner, Properties, Constraints, Timeline, and Curve Editor like Blender.',
          cta: 'Explore the Editor',
        },
        {
          page: 'demo',
          title: 'Live WASM Lab & Rhythm Duel',
          desc: 'Inspect real exported .srb characters in WebGL 2 or play the touch-friendly rhythm duel demo.',
          cta: 'Open Live Demo',
        },
        {
          page: 'runtimes',
          title: 'Seven Unified Runtimes & CLI',
          desc: 'Drop the same .srb character folder into Web, Unity, Godot 4.3, UE5, Cocos 3.8, .NET, or C99.',
          cta: 'Read Integration Code',
        },
      ],
    },
    editor: {
      title: 'Inside the Desktop Editor',
      desc: 'A portable Rust desktop workbench with GPU-accelerated UI. Click any 1440×860 screenshot below to inspect it at full resolution.',
      zoomHint: 'Click to inspect 1440×860',
      closeLightbox: 'Close',
      tabs: [
        {
          id: 'animate',
          title: 'Animation & Dopesheet',
          desc: 'Outliner, live viewport, attachment swaps, keyframe inspector, and Alt+Wheel zoomable timeline.',
          caption: 'Naochi project: 17 bones, lip-sync attachment swaps, and a 143-second beat-synced timeline.',
          img: './assets/screenshots/editor-animate-en.webp',
        },
        {
          id: 'setup',
          title: 'Rigging & Skin Weights',
          desc: 'Setup mesh edits stay UV-locked without stretching art; switch to Animate for FFD deformation and pins.',
          caption: 'Gu Zhenxing setup workspace: bone hierarchy, joint placement, and slot draw order.',
          img: './assets/screenshots/editor-setup-en.webp',
        },
        {
          id: 'curve',
          title: 'Bezier Curve Editor',
          desc: 'Tune translate, rotate, scale, and constraint easing curves with aligned, auto-smooth, or broken tangents.',
          caption: 'Curve editor window: visual easing control over rhythm anticipation and follow-through.',
          img: './assets/screenshots/editor-curve-en.webp',
        },
        {
          id: 'plugins',
          title: 'Scripting & Native Plugins',
          desc: 'Ships with embedded Lua 5.4 and supports JS, Python, and C ABI plugins, all wired into undo history.',
          caption: 'Plugin dock: run pose mirroring, bounce generators, or rig audits directly on the active skeleton.',
          img: './assets/screenshots/editor-plugins-en.webp',
        },
        {
          id: 'export',
          title: 'Export Studio',
          desc: 'Export .srb engine packages, single-file .seric projects, Spine 4.3, offline HTML, GIF, or video.',
          caption: 'Export Studio: package rigs with packed atlases and baked alpha hit-test masks.',
          img: './assets/screenshots/editor-export-en.webp',
        },
      ],
      specs: [
        {
          title: 'Layout, Rigging & Animation',
          draft: false,
          items: [
            'Blender-style docking tree: drag tabs to merge or split Outliner, Properties, standalone Constraints, Timeline, and Curve Editor per workspace page.',
            'Single-file .seric projects bundle primary and secondary skeletons, textures, WAV audio, and workspace layout into one portable file.',
            'Strict Setup/Animate separation: moving mesh vertices in Setup syncs UVs without distorting art; FFD deformation, pins, and lattices live in Animate.',
            'Dopesheet supports box-select, right-click actions, inline keyframe time/value/curve editing, and Alt+Wheel zooming around the cursor.',
          ],
        },
        {
          title: 'Interchange, Constraints & Automation',
          draft: true,
          items: [
            'Native import for PSD layers, Live2D (.model3.json / .moc3 / .motion3.json), DragonBones 5.x, and Spine 3.8 / 4.x, plus Spine 4.3 export.',
            'Built-in IK, spring physics, transform, Bezier path, and slider constraints, multi-skin swapping, and multi-character stage alignment.',
            'Automatic alpha hit-test masks baked on export enable pixel-accurate slot picking at runtime without hand-authored colliders.',
            'Headless seric CLI handles conversions, atlas packing, .srb builds, and offline rendering, plus a built-in stdio MCP server.',
          ],
        },
      ],
    },
    demo: {
      title: 'Live .srb Characters in Your Browser',
      desc: 'Not a pre-rendered video. These are the actual exported Naochi (90.6 KB) and Gu Zhenxing (117.8 KB) binary .srb packages solved live via seric_ffi.wasm and rendered with WebGL 2.',
      rhythmTitle: 'Play the Rhythm Duel Demo',
      rhythmDesc: 'A full playable 2-character rhythm battle built on the exact same .srb character packages, with beat-synced lip-sync and hit accents.',
      rhythmCta: 'Play Now',
      rhythmDevice: 'Touchscreen & keyboard supported',
      loading: 'Loading .srb skeleton and atlas…',
      play: 'Play',
      pause: 'Pause',
      refit: 'Fit',
      secAnim: 'Animations (0.2s mix)',
      speedLabel: 'Speed',
      secOverlays: 'Inspect Overlays',
      togBones: 'Bones',
      togWire: 'Wireframe',
      togBounds: 'Bounds & Sockets',
      togLoop: 'Loop',
      secPick: 'Pixel Alpha Slot Picking',
      pickEmpty: 'Click any character part on the stage to highlight its slot. Hold Alt while clicking to cycle overlapping layers.',
      pickHitPrefix: 'Selected: ',
      pickStack: 'Overlap stack: ',
    },
    runtimes: {
      title: 'One Character Package, Seven Targets',
      desc: 'Exported packages keep your original animation, skin, bone, and slot names intact. Every engine shares the same Rust solver so motion stays identical everywhere.',
      copy: 'Copy',
      copied: 'Copied',
      readDocs: 'Read Docs on GitHub',
      items: [
        {
          id: 'web',
          label: 'Web (WASM)',
          title: 'WebAssembly + WebGL 2',
          desc: 'Load .srb files and atlases from ES modules or @seric/web-runtime with track mixing, skins, physics, and slot picking — or export standalone single-file HTML reviews.',
          bullets: [
            'seric_ffi.wasm compiles from the exact same Rust core as the editor',
            'One-line bindSlotPicking for alpha-aware interactive hit testing',
            'Ships with TypeScript definitions out of the box',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-web/README.md`,
          code: `import { loadSericPlayer } from '@seric/web-runtime';

const canvas = document.querySelector('#actor');
const actor = await loadSericPlayer('/characters/Fedora/Fedora.srb');

actor.playAnimation('sing_phrase', true, 0.2);
actor.bindSlotPicking(canvas, (slot, hits) => {
  console.log('Hit slot:', slot, 'Stack:', hits.length);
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
          title: 'Unity Local UPM Package',
          desc: 'Install com.seric.runtime.tgz via Package Manager, drop your exported folder into Assets, and preview or pick slots right inside the Scene view.',
          bullets: [
            'Create reusable character prefabs straight from the context menu',
            'Scene-view slot picker and inspector browser included',
            'SericBoneFollower attaches VFX and props to animated bones',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unity/README.md`,
          code: `public class HeroController : MonoBehaviour
{
    public SericAnimation seric;

    void Start()
    {
        seric.Play("idle", loop: true, mixDuration: 0.2f);
    }

    public void OnBeatAccent()
    {
        seric.Play("accent", loop: false, mixDuration: 0.12f);
    }
}`,
        },
        {
          id: 'godot',
          label: 'Godot 4.3',
          title: 'Godot 4.3 GDExtension',
          desc: 'Copy into res://addons/seric/ and enable the plugin. Prebuilt native libraries for Windows, Linux (x64/ARM64), and universal macOS are included in the Runtime SDK.',
          bullets: [
            'Native C++ GDExtension over seric_ffi with zero GDScript solver cost',
            'Editor slot picking and socket queries built in',
            'Call animations and skins by their authored names in GDScript',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-godot/README.md`,
          code: `extends SericCharacter

func _ready() -> void:
    play_animation("idle", true, 0.2)

func _input(event: InputEvent) -> void:
    if event is InputEventMouseButton and event.pressed:
        var hits := pick_slots(get_local_mouse_position())
        highlight_slot(hits[0] if hits.size() > 0 else "")`,
        },
        {
          id: 'unreal',
          label: 'Unreal Engine 5',
          title: 'Unreal Engine 5 (C++ & Blueprints)',
          desc: 'Place SericRuntime into Plugins/ and build. Import .srb character packages through Content Browser with automatic atlas and blend-mode material setup.',
          bullets: [
            'Full Blueprint nodes alongside C++ component methods',
            'Pick Slots From Ray for interactive 2D/2.5D hit testing',
            'Exposes Bone.* and Slot.* sockets for VFX and attachments',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-unreal/README.md`,
          code: `if (USericSkeletonComponent* Seric = FindComponentByClass<USericSkeletonComponent>())
{
    Seric->PlayAnimationByName(TEXT("sing_phrase"), true, 0.2f);
    FTransform Hand = Seric->GetSocketTransform(TEXT("Slot.Hand"));
}`,
        },
        {
          id: 'cocos',
          label: 'Cocos Creator 3.8',
          title: 'Cocos Creator 3.8 Dynamic Mesh',
          desc: 'Canvas component rendered via Cocos dynamic mesh APIs, built for web, mini-games, and cross-platform 2D titles with track mixing, events, skins, and slot picking.',
          bullets: [
            'Self-contained archive with prebuilt runtime module and shader effects',
            'Editor preview and runtime alpha-mask picking via SericSlotPicker',
            'Mirrors the Web TypeScript API for straightforward sharing',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-cocos/README.md`,
          code: `import { _decorator, Component } from 'cc';
import { SericSkeleton } from './seric/SericSkeleton';
const { ccclass, property } = _decorator;

@ccclass('StageActor')
export class StageActor extends Component {
  @property(SericSkeleton) actor!: SericSkeleton;

  start() {
    this.actor.playAnimation('idle', true, 0.2);
  }
}`,
        },
        {
          id: 'native',
          label: '.NET 8 / C99',
          title: 'C99 ABI & .NET 8 Bindings',
          desc: 'Integrate with custom engines, SDL, Raylib, or MonoGame through include/seric.h and native shared libraries returning flat vertex, index, and batch buffers.',
          bullets: [
            'Win64 DLL (+ MSVC/MinGW import libs), Linux x64/ARM64 .so, universal macOS .dylib',
            'Flat unmanaged buffers keep managed GC overhead near zero',
            'Strongly typed .NET 8 SericSkeleton and SericPlayer wrappers',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/C-API.md`,
          code: `using Seric.Runtime;

var bytes = System.IO.File.ReadAllBytes("characters/Fedora/Fedora.srb");
using var skeleton = SericSkeleton.LoadSrb(bytes);
using var player = new SericPlayer(skeleton);
player.TryPlay("sing_phrase", looping: true, mixDuration: 0.2f);
player.Update(deltaTime);

var hits = player.PickSlots(localX, localY);`,
        },
        {
          id: 'mcp',
          label: 'CLI & MCP',
          title: 'Headless CLI & AI MCP Server',
          desc: 'Automate asset conversion, atlas packing, .srb compilation, and frame rendering in CI, or connect AI coding tools directly through the built-in stdio MCP server.',
          bullets: [
            'Reads and edits both single-file .seric and legacy .sericproj directories',
            'Convert PSD, Live2D, Spine, or DragonBones rigs from the shell',
            'Run seric mcp to expose skeleton inspection and edits over stdio',
          ],
          docUrl: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md`,
          code: `# Generate a sample project, inspect it, and export an engine package
seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo

# Start the built-in stdio MCP server for AI clients
seric mcp`,
        },
      ],
      compareTitle: 'How Seric Compares',
      compareHead: ['Area', 'Seric', 'Proprietary 2D Rigging Tools'],
      compareRows: [
        ['Licensing', 'MIT open-source for editor and all 7 runtimes; zero seat or revenue fees', 'Per-seat commercial licenses or annual subscriptions that scale with team size'],
        ['Files & Interchange', 'Portable single-file .seric projects; native PSD, Live2D, DragonBones & Spine 3.8/4.x import, Spine 4.3 export', 'Closed project formats with tight version lock-in across upgrades'],
        ['Cross-Engine Parity', 'One Rust solver compiled to native libraries and WASM keeps physics and picking identical', 'Separate runtime rewrites per engine often drift on edge cases and versions'],
        ['Workspace & Scripting', 'Blender-style split/merge docking, Lua 5.4 / JS / Python / DLL plugins, and stdio MCP', 'Fixed panel chrome and limited scripting or automation standards'],
        ['Web & Client Review', 'One-click offline single-file HTML or compact .srb files running live in WebGL 2', 'Usually requires exporting heavy videos, image sequences, or custom preview apps'],
      ],
    },
    projects: {
      title: 'Project integrations',
      intro: 'Download a working project to see how a host loads Seric animations and deforms existing artwork.',
      api: '.NET runtime API',
      openCase: 'View the RimWorld example',
      caseTitle: 'RimWorld 1.7 mod example',
      summary: 'The Seric .NET 8 runtime makes a pawn breathe and a duster hem sway as the pawn walks. The same mod animates a husky’s tail and attaches a ribbon with its own animation to the head.',
      download: 'Download the RimWorld ZIP',
      checksum: 'SHA-256 checksum',
      plate: 'Binding references from the source rigs',
      body: 'Torso, front',
      hem: 'Duster hem, front',
      husky: 'Husky, side',
      grid: 'Each reference uses a 17 × 17 control grid. In game, the pawns and their clothing keep their original textures and colors.',
      installTitle: 'See it in game',
      install: 'Extract the ZIP and copy the SericRimWorldExample folder that contains About into RimWorld’s Mods directory. Enable Harmony first, then the example mod. Load a map with a vanilla human or husky.',
      editTitle: 'Edit the rigs and code',
      edit: 'Art/Seric contains three editable .seric projects. The mod’s C# source is in the inner 1.7/Source folder and builds with the .NET 10 SDK. The included Chinese README.md covers export, build, and deployment.',
    },
    download: {
      title: 'Download Seric',
      desc: 'Release archives are built automatically via GitHub Actions and ship with matching SHA-256 checksums. Extract and run — no installer or external runtime required.',
      latestLabel: 'Current Release',
      allReleases: 'Release Notes & All Assets',
      sourceGuide: 'Build from Source',
      shaLabel: 'SHA-256',
      recWinTitle: 'Windows x64 Portable',
      recWinDesc: 'Extract the ZIP into a writable folder and run seric-editor.exe. Includes the seric CLI, plugin host, C headers, and Win64 runtime.',
      recWinCta: 'Download Windows ZIP',
      recLinuxTitle: 'Linux x86_64 Archive',
      recLinuxDesc: 'Built on Ubuntu 22.04 with X11 and Wayland support. Includes the desktop editor, seric CLI, and Linux x64 native library.',
      recLinuxCta: 'Download Linux TAR.GZ',
      groupDesktop: 'Desktop Editor',
      groupRuntimes: 'Engine Runtimes & SDK',
      cliTitle: 'Try the CLI in three commands',
      cliCopy: 'Copy',
      cliCopied: 'Copied',
      cliSnippet: `seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo`,
      cardsDesktop: [
        {
          key: 'win',
          featured: true,
          title: 'Windows x64 Portable',
          desc: 'Extract and launch seric-editor.exe. Bundles plugins, locales, tutorials, CLI, C headers, and Win64 DLL.',
          asset: 'Seric-{version}-windows-x64.zip',
          cta: 'Download Windows ZIP',
        },
        {
          key: 'linux',
          featured: false,
          title: 'Linux x86_64 Archive',
          desc: 'Runs on X11 and Wayland (requires OpenGL, ALSA, and CJK fonts for Chinese UI). Includes editor and CLI.',
          asset: 'Seric-{version}-linux-x86_64.tar.gz',
          cta: 'Download Linux TAR.GZ',
        },
      ],
      cardsRuntimes: [
        {
          key: 'sdk',
          title: 'Cross-Engine Runtime SDK',
          desc: 'Native libraries for Win64, Linux x64/ARM64, and universal macOS, plus C99, .NET 8, Godot 4.3, and UE5 sources.',
          asset: 'Seric-{version}-Runtime-SDK.zip',
          cta: 'Download Runtime SDK',
        },
        {
          key: 'dotnet-dev',
          title: '.NET 8 Runtime (Development Build)',
          desc: 'Drive existing meshes from animation slots, combine deformations, and subdivide quads. Includes C# source, the managed DLL, and 0.0.3 native libraries for Windows, Linux, and macOS.',
          siteAsset: DOTNET_DEV_ARCHIVE,
          cta: 'Download .NET Dev Build',
        },
        {
          key: 'unity',
          title: 'Unity UPM Package',
          desc: 'Install locally via Package Manager with URP/Built-in shaders, Scene slot picking, and bone followers.',
          asset: 'com.seric.runtime-{version}.tgz',
          cta: 'Download Unity Package',
        },
        {
          key: 'web',
          title: 'Web WASM Runtime',
          desc: 'Contains seric_ffi.wasm, ES modules, and TypeScript definitions for npm or static websites.',
          asset: 'seric-web-runtime-{version}.tgz',
          cta: 'Download Web Runtime',
        },
        {
          key: 'cocos',
          title: 'Cocos Creator 3.8 Component',
          desc: 'Dynamic mesh Canvas component, shader effects, and SericSlotPicker script for Creator 3.8.',
          asset: 'Seric-{version}-Cocos-Creator-3.8.zip',
          cta: 'Download Cocos Package',
        },
      ],
      macNote: 'macOS (Apple Silicon & Intel): universal native libraries are included in the Runtime SDK; build the full Seric.app desktop bundle from source via bash scripts/build-desktop.sh.',
    },
    footer: {
      license: 'MIT License · Free & Open Source',
      note: 'Live site demos (Naochi / Gu Zhenxing) run directly on seric_ffi.wasm',
      links: [
        { label: 'GitHub', href: REPO_URL },
        { label: 'Releases', href: RELEASES_URL },
        { label: 'Plugin Guide', href: `${REPO_URL}/blob/main/docs/plugin-dev-guide.md` },
        { label: 'AI / MCP Guide', href: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md` },
        { label: 'Issues', href: ISSUES_URL },
      ],
    },
  },
};
