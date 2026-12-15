//官网双语文案、运行时代码示例与发行包清单。
export const REPO_URL = 'https://github.com/chezhou9413/Seric';
export const RELEASES_URL = `${REPO_URL}/releases/latest`;
export const ISSUES_URL = `${REPO_URL}/issues`;
const DOTNET_DEV_ARCHIVE = 'Seric-DotNet-dev.zip';

export const I18N = {
  zh: {
    metaTitle: '丝线 Seric — 开源 2D 骨骼动画编辑器与跨引擎运行时',
    metaDesc: '丝线是开源的 2D 骨骼动画编辑器。支持分层 PSD 导入、蒙皮、关键帧动画和多引擎导出。',
    skipLink: '跳到正文',
    brandTitle: '丝线',
    brandSub: 'Seric',
    pages: {
      overview: '概览',
      editor: '编辑器',
      demo: '在线演示',
      runtimes: '引擎接入',
      projects: '项目案例',
      download: '下载',
    },
    nav: {
      github: 'GitHub',
      downloadBtn: '下载',
    },
    film: {
      title: 'Seric 功能演示', start: '打开案例', bones: '骨骼绑定', mesh: '网格蒙皮',
      keys: '关键帧与曲线', walk: '双足 IK', physics: '弹簧约束', skins: '换装',
      jump: '跃起挥斩', export: '导出与引擎接入',
    },
    hero: {
      title: '2D 骨骼动画编辑器',
      lead: '导入分层原画，绑定骨骼，在时间轴上编排动作。导出的动画可以在网页、Unity 和 Godot 中播放。',
      download: '下载编辑器', explore: '在线演示', watch: '观看宣传片', license: 'MIT 开源',
      gallery: '动画案例', more: '查看全部动作',
      error: '立绘加载失败，请检查网络后刷新页面。',
      telBones: '骨骼', telTris: '三角形', telDraws: '批次', telSolve: '求解',
    },
    editor: {
      title: '制作一段骨骼动画',
      desc: '在桌面编辑器中打开内置模板。下面的预览可以切换动作、显示网格，也可以拖动时间轴逐帧查看。',
      steps: [
        ['装配骨骼', '导入分层 PSD，把头部、手臂和线缆分别放进插槽。拖动关节，设置骨骼的父子关系。'],
        ['绘制权重', '给风向袋的三节骨链分配网格权重。打开线框，检查关节处有没有折角。'],
        ['编排动作', '在时间轴上标记起跳和落地，用曲线调整加速与减速。将时间轴和曲线面板并排停靠，方便对照。'],
        ['切换皮肤', '让蓝白、红白两套外壳共用一副骨架。播放时切换皮肤，看天线能否跟着头部转动。'],
      ],
      export: '保存与导出',
      details: '将贴图、音轨和动画保存在 .seric 工程里。导出独立 HTML 给同事预览，或将 .srb 文件和贴图交给引擎加载。',
      plugins: '插件开发指南',
    },
    demo: {
      title: '动画案例',
      desc: '选择模板，切换动作或拖动时间轴。滚轮缩放，拖动画布平移。',
      rhythmTitle: '丝线节奏对决',
      rhythmDesc: '选一套立绘，跟着音乐击中落下的音符。',
      rhythmCta: '开始试玩', rhythmDevice: '支持触屏和键盘',
      loading: '正在加载动画与贴图…',
      play: '播放', pause: '暂停', refit: '居中',
      secAnim: '动作', speedLabel: '倍速', skins: '换装',
      secOverlays: '舞台显示', togBones: '骨骼', togWire: '线框',
      togBounds: '包围盒', togLoop: '循环', secPick: '插槽拾取',
      pickEmpty: '点选部件查看插槽。按住 Alt 再点，可选中下方的图层。',
      pickHitPrefix: '已选 ', pickStack: '重叠图层 ',
    },
    runtimes: {
      title: '引擎接入',
      desc: '把 .srb 文件和贴图放入项目，按动作名控制播放。选择开发环境查看代码和安装文档。',
      copy: '复制代码',
      copied: '已复制',
      readDocs: '打开 GitHub 文档',
      items: [
        {
          id: 'web',
          label: 'Web (WASM)',
          title: '浏览器 WebAssembly + WebGL 2',
          desc: '用 @seric/web-runtime 加载 .srb 文件和贴图，控制动作混合、换装和部件点选。需要离线预览时，可在编辑器中导出独立 HTML。',
          bullets: [
            'seric_ffi.wasm 与桌面编辑器共用同一份 Rust 核心源码',
            'bindSlotPicking 会跳过部件中的透明区域',
            '自带完整 TypeScript 类型声明文件',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-web/README.md`,
          code: `import { loadSericPlayer } from '@seric/web-runtime';

const canvas = document.querySelector('#actor');
const actor = await loadSericPlayer('/characters/portrait/portrait.srb');

actor.playAnimation('WaveHello', true, 0.2);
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
        seric.Play("Sway", loop: true, mixDuration: 0.2f);
    }

    public void OnBeatAccent()
    {
        seric.Play("HappyNod", loop: false, mixDuration: 0.12f);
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
    play_animation("Sway", true, 0.2)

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
    Seric->PlayAnimationByName(TEXT("WaveHello"), true, 0.2f);
    FTransform Hand = Seric->GetSocketTransform(TEXT("Bone.wrist_L"));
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
    this.actor.playAnimation('Sway', true, 0.2);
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

var bytes = System.IO.File.ReadAllBytes("characters/portrait/portrait.srb");
using var skeleton = SericSkeleton.LoadSrb(bytes);
using var player = new SericPlayer(skeleton);
player.TryPlay("WaveHello", looping: true, mixDuration: 0.2f);
player.Update(deltaTime);

var hits = player.PickSlots(localX, localY);`,
        },
        {
          id: 'mcp',
          label: 'CLI & MCP',
          title: '命令行与 MCP 服务',
          desc: '在构建脚本中批量转换格式、打包图集和导出动画，或通过 MCP 服务读取骨架和编辑绑定。',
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

# 启动stdio MCP 服务
seric mcp`,
        },
      ],
    },
    projects: {
      title: '项目案例',
      intro: '下载完整示例，查看宿主项目怎样加载丝线动画、驱动已有贴图。',
      api: '.NET 运行时 API',
      openCase: '查看 RimWorld 案例',
      caseTitle: 'RimWorld 1.7 模组案例',
      summary: '用丝线 .NET 8 运行时让原版智人随呼吸起伏，让防尘大衣的下摆随脚步摆动。同一个案例还演示了哈士奇摇尾和挂在头部的独立飘带动画。',
      download: '下载 RimWorld 示例 ZIP',
      checksum: 'SHA-256 校验文件',
      installTitle: '在游戏中查看',
      install: '解压后，将含有 About 的 SericRimWorldExample 文件夹复制到 RimWorld 的 Mods 目录。先启用 Harmony，再启用示例模组，然后载入有原版智人或哈士奇的地图。',
      editTitle: '编辑动画与源码',
      edit: 'Art/Seric 内有三份可编辑的 .seric 工程。模组 C# 源码位于内层 1.7/Source，使用 .NET 10 SDK 编译。根目录的 README.md 说明了动画导出、编译和部署步骤。',
    },
    download: {
      title: '下载丝线',
      desc: '选择系统对应的发行包。下载后可用 SHA-256 文件校验。',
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
      cliTitle: '命令行示例',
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
      note: '丝线 Seric · 2D 骨骼动画编辑器',
      links: [
        { label: 'GitHub', href: REPO_URL },
        { label: 'Releases', href: RELEASES_URL },
        { label: '插件开发指南', href: `${REPO_URL}/blob/main/docs/plugin-dev-guide.md` },
        { label: 'MCP 手册', href: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md` },
        { label: '提交问题', href: ISSUES_URL },
      ],
    },
  },

  en: {
    metaTitle: 'Seric — Open-Source 2D Skeletal Animation Editor & Runtime',
    metaDesc: 'MIT-licensed 2D skeletal animation editor and unified runtime with customizable docking UI, single-file .seric projects, PSD/Live2D/Spine/DragonBones import, and 7 engine targets.',
    skipLink: 'Skip to content',
    brandTitle: 'Seric',
    brandSub: '丝线',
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
    film: {
      title: 'Seric in action', start: 'Open a sample', bones: 'Rigging', mesh: 'Mesh weights',
      keys: 'Keyframes & curves', walk: 'Foot IK', physics: 'Springs', skins: 'Skins',
      jump: 'Leaping slash', export: 'Export & engines',
    },
    hero: {
      title: '2D skeletal animation editor',
      lead: 'Rig layered artwork and animate it on a timeline. Play your animations on the web, in Unity or in Godot.',
      download: 'Download editor', explore: 'Live demos', watch: 'Watch trailer', license: 'MIT License',
      gallery: 'Animation examples', more: 'Explore all clips',
      error: 'Could not load the portrait. Check your connection and refresh.',
      telBones: 'Bones', telTris: 'Tris', telDraws: 'Draws', telSolve: 'Solve',
    },
    editor: {
      title: 'Animating with Seric',
      desc: 'Open a built-in template in the desktop editor. Use the preview below to explore its rig, inspect the mesh and scrub the timeline.',
      steps: [
        ['Rig the artwork', 'Import a layered PSD. Place the head, arms and cables in separate slots and connect the joints.'],
        ['Paint weights', 'Paint weights along the three bones of the windsock. Check the wireframe for kinks at the joints.'],
        ['Time the motion', 'Key the jump and landing on the timeline. Dock the curve editor next to it to adjust the easing.'],
        ['Switch skins', 'Bind both shells to the same rig. Switch skins during playback to check that the antenna turns with the head.'],
      ],
      export: 'Save and export',
      details: 'Keep textures, audio and animation in a .seric project. Share a standalone HTML preview or export an .srb file and textures to your engine.',
      plugins: 'Plugin guide',
    },
    demo: {
      title: 'Animation examples',
      desc: 'Pick a template, switch clips or scrub the timeline. Scroll to zoom and drag to pan.',
      rhythmTitle: 'Seric Rhythm Duel',
      rhythmDesc: 'Pick a portrait and hit the falling notes in time with the music.',
      rhythmCta: 'Play now', rhythmDevice: 'Touch and keyboard',
      loading: 'Loading animation and textures…',
      play: 'Play', pause: 'Pause', refit: 'Fit',
      secAnim: 'Clips', speedLabel: 'Speed', skins: 'Costume',
      secOverlays: 'Stage', togBones: 'Bones', togWire: 'Wireframe',
      togBounds: 'Bounds', togLoop: 'Loop', secPick: 'Slot picking',
      pickEmpty: 'Click a part to inspect its slot. Alt-click to select a layer underneath.',
      pickHitPrefix: 'Selected ', pickStack: 'Layers ',
    },
    runtimes: {
      title: 'Engine integration',
      desc: 'Add the .srb file and textures to your project. Choose a platform for code samples and setup instructions.',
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
            'Use bindSlotPicking to skip transparent pixels when selecting parts',
            'Ships with TypeScript definitions out of the box',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-web/README.md`,
          code: `import { loadSericPlayer } from '@seric/web-runtime';

const canvas = document.querySelector('#actor');
const actor = await loadSericPlayer('/characters/portrait/portrait.srb');

actor.playAnimation('WaveHello', true, 0.2);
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
        seric.Play("Sway", loop: true, mixDuration: 0.2f);
    }

    public void OnBeatAccent()
    {
        seric.Play("HappyNod", loop: false, mixDuration: 0.12f);
    }
}`,
        },
        {
          id: 'godot',
          label: 'Godot 4.3',
          title: 'Godot 4.3 GDExtension',
          desc: 'Copy into res://addons/seric/ and enable the plugin. Prebuilt native libraries for Windows, Linux (x64/ARM64), and universal macOS are included in the Runtime SDK.',
          bullets: [
            'A C++ GDExtension calls the native seric_ffi solver',
            'Editor slot picking and socket queries built in',
            'Call animations and skins by their authored names in GDScript',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/seric-godot/README.md`,
          code: `extends SericCharacter

func _ready() -> void:
    play_animation("Sway", true, 0.2)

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
    Seric->PlayAnimationByName(TEXT("WaveHello"), true, 0.2f);
    FTransform Hand = Seric->GetSocketTransform(TEXT("Bone.wrist_L"));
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
    this.actor.playAnimation('Sway', true, 0.2);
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
            'Read vertices and indices from unmanaged buffers',
            'Strongly typed .NET 8 SericSkeleton and SericPlayer wrappers',
          ],
          docUrl: `${REPO_URL}/blob/main/runtimes/C-API.md`,
          code: `using Seric.Runtime;

var bytes = System.IO.File.ReadAllBytes("characters/portrait/portrait.srb");
using var skeleton = SericSkeleton.LoadSrb(bytes);
using var player = new SericPlayer(skeleton);
player.TryPlay("WaveHello", looping: true, mixDuration: 0.2f);
player.Update(deltaTime);

var hits = player.PickSlots(localX, localY);`,
        },
        {
          id: 'mcp',
          label: 'CLI & MCP',
          title: 'Command line and MCP',
          desc: 'Convert assets, pack atlases and render frames from a build script. Use the MCP service to inspect and edit rigs.',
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

# Start the built-in stdio MCP server
seric mcp`,
        },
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
      installTitle: 'See it in game',
      install: 'Extract the ZIP and copy the SericRimWorldExample folder that contains About into RimWorld’s Mods directory. Enable Harmony first, then the example mod. Load a map with a vanilla human or husky.',
      editTitle: 'Edit the rigs and code',
      edit: 'Art/Seric contains three editable .seric projects. The mod’s C# source is in the inner 1.7/Source folder and builds with the .NET 10 SDK. The included Chinese README.md covers export, build, and deployment.',
    },
    download: {
      title: 'Download Seric',
      desc: 'Choose a package for your platform. Use the SHA-256 file to verify your download.',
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
      note: 'Seric · 2D skeletal animation editor',
      links: [
        { label: 'GitHub', href: REPO_URL },
        { label: 'Releases', href: RELEASES_URL },
        { label: 'Plugin Guide', href: `${REPO_URL}/blob/main/docs/plugin-dev-guide.md` },
        { label: 'MCP Guide', href: `${REPO_URL}/blob/main/docs/ai-mcp-guide.md` },
        { label: 'Issues', href: ISSUES_URL },
      ],
    },
  },
};
