<div align="center">

<img src="site/assets/brand/seric_icon.png" alt="Seric Logo" width="84" />

# 丝线 · Seric

**MIT 开源的 Rust 原生 2D 骨骼动画编辑器与七端统一运行时**

<p>
  <a href="LICENSE.txt"><img src="https://img.shields.io/badge/License-MIT-e8a43b?style=flat-square" alt="MIT License" /></a>
  <a href="https://github.com/chezhou9413/Seric/releases/latest"><img src="https://img.shields.io/github/v/release/chezhou9413/Seric?style=flat-square&label=Release&color=4db8e8" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Rust-Edition%202024-3b4252?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Runtimes-7%20Platforms-2d7d6f?style=flat-square" alt="7 Runtimes" />
  <a href="https://chezhou9413.github.io/Seric/"><img src="https://img.shields.io/badge/Web%20Demo-Live%20WASM-3fcf8e?style=flat-square" alt="Live Demo" /></a>
</p>

<p>
  <a href="https://chezhou9413.github.io/Seric/"><strong>在线官网</strong></a>
  &nbsp;·&nbsp;
  <a href="https://chezhou9413.github.io/Seric/#demo"><strong>在线演练场</strong></a>
  &nbsp;·&nbsp;
  <a href="https://chezhou9413.github.io/Seric/demo/rhythm/"><strong>试玩《闹吃大战骨振兴》</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/chezhou9413/Seric/releases/latest"><strong>下载正式版</strong></a>
  &nbsp;·&nbsp;
  <a href="README.en.md"><strong>English</strong></a>
</p>

<br />

<img src="site/assets/screenshots/editor-animate-zh.webp" alt="丝线 Seric 桌面编辑器主界面" width="100%" />

</div>

---

**丝线（Seric）**是一套面向游戏与交互内容的开源 2D 骨骼动画工具链。它把骨骼装配、网格权重、约束物理、曲线动画、素材导入导出和跨引擎运行时放在同一套 Rust 核心上：

- **创作端**：在原生桌面编辑器里完成绑定、权重、口型与动画，工程可保存为**单个 `.seric` 文件**（内嵌主骨架、多角色附加场景、贴图、WAV 音轨与工作区布局），拷给同事即可直接打开。
- **运行端**：导出为紧凑二进制 `.srb` 角色包，**Web（WASM）、Unity、Godot 4.3、Unreal Engine 5、Cocos Creator 3.8、.NET 8 与 C99** 共用同一份求解器，避免换引擎后动作、物理或部件点选走样。
- **授权**：编辑器、CLI 与全部运行时均采用 **MIT 协议**，个人与商业项目免费使用，无按席位订阅和分成条款。

---

## 界面实景

<table>
  <tr>
    <td width="50%">
      <img src="site/assets/screenshots/editor-setup-zh.webp" alt="骨骼装配与权重绘制" width="100%" />
      <p align="center"><sub><strong>骨骼装配与权重</strong> · 装配期调顶点自动同步 UV，多骨权重与绘制顺序同栏管理</sub></p>
    </td>
    <td width="50%">
      <img src="site/assets/screenshots/editor-curve-zh.webp" alt="多通道贝塞尔曲线编辑器" width="100%" />
      <p align="center"><sub><strong>贝塞尔曲线编辑器</strong> · 逐通道调节位移、旋转、缩放与约束缓动切线</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="site/assets/screenshots/editor-plugins-zh.webp" alt="四语言脚本与原生插件工作台" width="100%" />
      <p align="center"><sub><strong>脚本与原生插件</strong> · 内置零依赖 Lua 5.4，兼容 JS / Python / C ABI 插件</sub></p>
    </td>
    <td width="50%">
      <img src="site/assets/screenshots/editor-export-zh.webp" alt="多端导出中心" width="100%" />
      <p align="center"><sub><strong>导出中心</strong> · 一键输出 .srb 角色包、Spine 4.3、单文件离线 HTML 与动图视频</sub></p>
    </td>
  </tr>
</table>

---

## 核心特性

### 工作区与单文件工程
- **自由拆分与合并面板**：层级大纲、属性栏、独立约束专板、时间轴、曲线编辑器与插件栏均可像 Blender 一样拖放合并为标签页，或拆分到任意位置；每个工作区标签页独立记住自己的排版。
- **单文件 `.seric` 工程**：主骨架、附加多角色场景、贴图、WAV 音轨与 `workspace.json` 工作区布局一次性打包进单个 `.seric` 文件，跨机器直接打开；编辑器与命令行仍兼容历史 `.sericproj` 目录。

### 装配、变形与摄影表时间轴
- **装配 / 动画严格分离**：装配模式调整网格顶点时自动同步 UV，不拉扯贴图；动画模式专用于 FFD 顶点变形、控制钉与晶格动画。
- **摄影表时间轴**：支持 `Alt + 滚轮` 围绕鼠标缩放时间线、按住关键帧菱形左右拖动、Shift 或框选多帧整组移动、**循环到末尾**（按原间隔在原轨道重复选区并保留已有帧）、选中关键帧直接编辑时间/数值/曲线，以及单步完整撤销。
- **WAV 音轨与节拍对齐**：在时间轴直接预览波形、BPM 节拍线与对拍吸附，适合口型与音游动作制作。

### 约束、运行态物理与点图
- **五大骨骼约束**：单/双骨解析 IK、弹簧阻尼物理、变换约束、贝塞尔路径约束与滑块驱动，支持控制骨与多皮肤组合换装。
- **场景位移物理惯性**：Unity、Godot、UE5 与 Cocos Creator 会自动把角色节点的场景位移传给物理约束，跑动时头发与披风自然产生惯性；自定义宿主可通过 `translate_physics(dx, dy)` 传入局部像素位移。
- **像素级透明穿透点图**：导出引擎角色包时自动烘焙 Alpha 遮罩，运行时可直接按像素命中部件并穿透重叠层，免去手摆碰撞盒。

### 素材互通、导出与自动化
- **多格式导入**：原生导入 **PSD** 可见图层、**Live2D**（`.model3.json` / `.moc3` / `.motion3.json`）、**DragonBones 5.x** 以及 **Spine 3.8 / 4.0–4.3**（JSON 与图集，以及 Spine 3.8 二进制）；支持回导 **Spine 4.3**。
- **多格式交付**：导出 `.srb` 引擎角色包、单文件离线 HTML（内嵌 WASM + 图集）、PNG 序列、雪碧图、GIF、无压缩 AVI，以及混入工程 WAV 的 MP4 / 透明 WebM。
- **命令行与 AI MCP**：`seric` 命令行覆盖转换、图集打包、编译与离线渲染；内置 `seric mcp`（stdio）让 AI 助手直接查看骨架、体检并辅助编辑。

> [!NOTE]
> **可选外部工具**：Spine 4.x 二进制骨架的导入/导出需安装 [`spine-converter`](https://github.com/MindsMaster/spine-converter/releases)（加入 `PATH` 或设置 `SERIC_SPINE_CONVERTER`）；导出 MP4 / 透明 WebM 需在 `PATH` 中安装带相应编码器的 FFmpeg。

---

## 获取与快速上手

所有正式发行包均由 GitHub Actions 自动构建并附带同名 `.sha256` 校验文件，前往 [GitHub Releases](https://github.com/chezhou9413/Seric/releases/latest) 免费下载。

.NET 8 运行时另提供开发包，支持按插槽驱动外部网格、叠加形变和细分四角贴图。包内含托管 DLL、C# 源码及四个平台的原生库。[下载开发包](https://chezhou9413.github.io/Seric/downloads/Seric-DotNet-dev.zip) · [SHA-256](https://chezhou9413.github.io/Seric/downloads/Seric-DotNet-dev.zip.sha256) · [接入示例](runtimes/seric-dotnet/README.md)

| 平台 | 启动方式 | 配置与用户数据目录 |
| --- | --- | --- |
| **Windows x64** | 解压 ZIP 到任意可写目录，双击 `seric-editor.exe` | 便携目录内保留配置、插件与教程 |
| **Linux x86_64** | 解压 `.tar.gz` 并运行 `./seric-editor`（支持 X11 / Wayland） | `~/.config/seric` 与 `~/.local/share/seric`（支持 XDG） |
| **macOS (Apple Silicon / Intel)** | 参照下方构建命令生成架构 ZIP，将 `Seric.app` 拖入「应用程序」 | `~/Library/Application Support/Seric` |

> [!TIP]
> 解压后请保留同包的插件宿主、`plugins`、`locales` 和 `tutorials` 目录。Linux 桌面需要 ALSA、OpenGL、X11 或 Wayland 及文件选择器门户，安装 Noto CJK 或文泉驿字体可正常显示中文；Lua 5.4 已内置，Python 3 与 JS 示例脚本从 `PATH` 查找解释器。

### 三条命令体验 CLI

将解压目录中的 `seric` 加入 `PATH`（macOS 位于 `Seric.app/Contents/MacOS/`），即可生成内置演示并导出跨引擎角色包：

```sh
seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo
```

更多无头批处理与 AI 接入说明见 `seric --help` 与 [AI / MCP 指南](docs/ai-mcp-guide.md)。

---

## 跨引擎运行时与扩展

Windows x64 与 Linux x86_64 运行时随桌面包交付；**跨引擎 Runtime SDK** 额外提供 Linux ARM64 与包含 Apple Silicon / Intel 双架构的 macOS 通用动态库。总览见 [动画运行时说明](runtimes/README.md)。

| 目标平台 | 目录 / 交付物 | 说明与文档 |
| --- | --- | --- |
| **Web (WASM + WebGL 2)** | [`runtimes/seric-web`](runtimes/seric-web/README.md) | 原生 ES 模块 / npm 包，`loadSericPlayer` 加载 `.srb` 或导出单文件离线 HTML |
| **Unity** | [`runtimes/seric-unity`](runtimes/seric-unity/README.md) | UPM 本地包（`.tgz`），内置 URP/Built-in 材质、Scene 点图与角色预制体 |
| **Godot 4.3** | [`runtimes/seric-godot`](runtimes/seric-godot/README.md) | 原生 C++ GDExtension，拖入 `.srb` 即播，支持部件点选与挂点查询 |
| **Unreal Engine 5** | [`runtimes/seric-unreal`](runtimes/seric-unreal/README.md) | C++ 与完整蓝图节点，自动绑定图集材质并暴露 `Bone.*` / `Slot.*` Socket |
| **Cocos Creator 3.8** | [`runtimes/seric-cocos`](runtimes/seric-cocos/README.md) | Canvas 动态网格组件，支持轨道混合、换装、事件与像素级点选 |
| **.NET 8** | [`runtimes/seric-dotnet`](runtimes/seric-dotnet/README.md) | 强类型 `SericSkeleton` / `SericPlayer` 托管封装 |
| **C99 FFI** | [`runtimes/C-API.md`](runtimes/C-API.md) | `include/seric.h` 与全平台动态库（Win64 附 MSVC / MinGW 导入库） |
| **插件与 AI MCP** | [`docs/plugin-dev-guide.md`](docs/plugin-dev-guide.md) · [`docs/ai-mcp-guide.md`](docs/ai-mcp-guide.md) | Lua 5.4 / JS / Python / C ABI 插件开发与 stdio MCP 协议 |

---

## 源码构建

<details>
<summary><strong>macOS 与 Linux 本地构建桌面包</strong></summary>

<br />

需要安装 Rust（`rustup` / `stable`）、Python 3、SCons、CMake 和 .NET 8 SDK。macOS 另需 Xcode 命令行工具；Debian / Ubuntu 需安装：

```bash
sudo apt-get install -y build-essential pkg-config libasound2-dev libxkbcommon-dev \
  libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev
```

在源码根目录执行：

```bash
bash scripts/build-desktop.sh
```

脚本会按本机架构编译编辑器、CLI、插件、C ABI 与 Godot 4.3 扩展，并在 `dist/` 生成压缩包与 SHA-256 校验文件。自动下载按摘要锁定的 `godot-cpp` SDK（本地已有同版可通过 `GODOT_CPP` 环境变量指定目录）；macOS 应用包使用本机临时签名（ad hoc）。

</details>

<details>
<summary><strong>Windows 本地构建桌面包</strong></summary>

<br />

安装 Rust `x86_64-pc-windows-gnullvm` 工具链、LLVM-MinGW、Python 3、SCons 与 .NET 8 SDK，将 LLVM-MinGW 的 `bin` 加入 `PATH`，在 Git Bash 中执行：

```bash
rustup default stable-x86_64-pc-windows-gnullvm
bash scripts/build-desktop.sh x86_64-pc-windows-gnullvm
```

</details>

<details>
<summary><strong>重建 Web WASM 与 Cocos 运行时模块</strong></summary>

<br />

修改求解器或 Web 播放器后，在源码根目录执行以下命令，同步生成编辑器内嵌 WASM、官网播放器模块、Creator 模块与独立下载包：

```sh
rustup target add wasm32-unknown-unknown
npm ci --prefix runtimes/seric-cocos
python scripts/build_web.py
python scripts/package_web_runtimes.py
```

</details>

<details>
<summary><strong>工作区代码结构</strong></summary>

<br />

| Crate / 目录 | 说明 |
| --- | --- |
| `crates/seric-core` | 骨架求值、五大约束与物理、渲染批次及 `.srb` 编解码 |
| `crates/seric-pipeline` | 单文件 `.seric` 容器、PSD/Live2D/DragonBones/Spine 转换、图集打包与离线渲染 |
| `crates/seric-editor` | 原生 GPU 加速桌面编辑器与自由停靠工作区 |
| `crates/seric-cli` | 无头命令行工具与内置 stdio MCP 服务器 |
| `crates/seric-ffi` | C99 ABI 与 WebAssembly 导出桥接层 |
| `crates/seric-plugin-api` / `seric-plugin-sample` | 原生插件接口定义与示例动态库 |
| `runtimes/` | Web、Unity、Godot 4.3、UE5、Cocos Creator 3.8 与 .NET 8 运行时 |
| `site/` | 中英双语静态官网与可玩网页节奏对决演示 |

</details>

---

## 反馈与发布

- **问题反馈**：请前往 [GitHub Issues](https://github.com/chezhou9413/Seric/issues)，附上 Seric 版本、操作系统与复现步骤（可用内置演示或小型可公开工程辅助说明）。
- 向 `main` 推送或提交合并请求时，持续集成会运行 Rust 工作区测试，包括教程目标校验和 FFmpeg 音视频导出，同时核对版本、编译 .NET 运行时并检查 Creator 类型。发布流程也会运行同一套检查。
- 发布时将版本号与对应的 `docs/releases/v版本号.md` 提交到 `main`，在该分支手动运行工作流并勾选 `publish`，或推送对应的 `v版本号` 标签。工作流会在检查通过后公开六个发行包及其 SHA-256 校验文件。手动运行时保留默认选项即可只构建和核对附件。[发行包工作流](https://github.com/chezhou9413/Seric/actions/workflows/desktop.yml)

---

<div align="center">
  <sub>Copyright © Seric Contributors · Released under the <a href="LICENSE.txt">MIT License</a></sub>
</div>
