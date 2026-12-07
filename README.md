# 丝线 · Seric 0.0.2

Seric 是一套 2D 骨骼动画工具。可以在编辑器中装配骨架、绘制权重、编辑曲线和多角色场景，也可以通过命令行转换工程，将运行时接入游戏或网页。

桌面用户可下载 Windows x64 ZIP 或 Linux x86_64 压缩包。引擎开发者可下载跨平台 SDK、Unity 安装包、Web 运行时或 Cocos Creator 组件。每项下载都附有同名 SHA-256 校验文件。[在线官网与演示](https://chezhou9413.github.io/Seric/) · [下载正式版本](https://github.com/chezhou9413/Seric/releases/latest)

在解压目录将 `seric` 加入 PATH，运行以下命令即可查看内置演示，并为引擎接入示例生成角色包。

```sh
seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo
```

## 桌面版

| 平台 | 打开编辑器 | 用户配置和资源 |
| --- | --- | --- |
| Windows x64 | 把整个 ZIP 解压到可写目录，双击 `seric-editor.exe`。 | 便携版沿用原有的配置和插件目录。 |
| Linux x86_64 | 解压 `.tar.gz`，在解压目录运行 `./seric-editor`。发行包在 Ubuntu 22.04 上构建，支持 X11 和 Wayland。 | 设置在 `~/.config/seric`，插件、教程和备份在 `~/.local/share/seric`，也支持 XDG 自定义目录。 |
| macOS（Apple Silicon、Intel） | 在 Mac 上使用下方构建命令生成对应架构的 ZIP，解压后可将 `Seric.app` 拖入「应用程序」。 | `~/Library/Application Support/Seric` |

保留同包的插件宿主、`plugins`、`locales` 和 `tutorials`。WAV 时间轴预览使用系统默认音频输出设备。Linux 桌面需要 ALSA、OpenGL、X11 或 Wayland，以及桌面环境的文件选择器门户。安装 Noto CJK 或文泉驿字体可显示中文。示例脚本从 PATH 查找 Python 3 和 JavaScript 解释器，Lua 5.4 随编辑器提供。

插件侧栏按工作区记住开关。单击侧栏标题右侧的 **×** 关闭，在「视图 → 插件面板」重新打开。新建自定义页面默认收起插件侧栏。按住上方工作区标签拖到目标标签的左半或右半，即可插在它前面或后面。右键标签可以移动或删除，当前标签旁的 **×** 也可删除页面。最后一个工作区会保留。删除工作区只移除该页布局，工程和动画继续保留。

编辑器保存的 `.seric` 单文件工程内嵌主骨架、附加骨架、贴图和音轨，可直接复制到另一台电脑。随工程导出的 `workspace.json` 只包含工作区页面和停靠布局。编辑器和 CLI 也可打开 `.sericproj` 目录工程。游戏运行时使用导出的 `.srb`。命令行用法见 `seric --help`，macOS 的可执行文件在 `Seric.app/Contents/MacOS/`。

时间线上按住菱形向左或向右拖动即可调整关键帧时间。用 Shift 多选，或从轨道空白处拖框后，按住任一已选帧可整组移动。多选后点 **循环到末尾**，会在原轨道上重复选区，保留已有帧。比如选第 0、10 帧，会依次补到第 20、30 帧，直到动画结束。一次撤销可还原整次拖动或循环。

## 素材交换与导出

- 原生导入 PSD、Live2D（`.model3.json` / `.moc3` / `.motion3.json`）、DragonBones、Spine 3.8 和 4.0 至 4.3 的 JSON 与图集，以及 Spine 3.8 的二进制骨架。可以导出 Spine 4.3 JSON 与图集。
- Spine 4.x 的二进制导入和 4.3 二进制导出需要单独安装 `spine-converter`。将工具加入 PATH，或将环境变量 `SERIC_SPINE_CONVERTER` 指向可执行文件，再打开编辑器。转换器发现格式损失时会报告错误。[转换器发布页](https://github.com/MindsMaster/spine-converter/releases)
- PNG 序列、雪碧图、GIF 和无压缩 AVI 可直接导出。MP4 和透明 WebM 需要在 PATH 中安装带相应编码器的 FFmpeg，视频可按时间、音量和静音设置混合工程中的 WAV。
- 单文件 HTML 内嵌骨架、贴图和 WebAssembly。使用支持 WebGL 2 的浏览器打开，可以播放、切换动画和叠加皮肤。

## 运行时与扩展

Windows x64 和 Linux x86_64 的运行时随桌面包交付。跨引擎 Runtime SDK 同时提供 Linux ARM64 和包含 Apple Silicon、Intel 两种架构的 macOS 原生库。各包内的原生库和引擎接入方法见[动画运行时说明](runtimes/README.md)。

| 目录或文件 | 用法 |
| --- | --- |
| `include/seric.h`、根目录原生库 | Windows 使用 `seric_ffi.dll`，Linux 使用 `libseric_ffi.so`，macOS 使用 `libseric_ffi.dylib`。Win64 包另附 MSVC 和 MinGW 导入库。 |
| `runtimes/seric-dotnet` | .NET 8 封装。引用 `bin/Release/net8.0/Seric.Runtime.dll`，将对应架构的原生库放入应用输出目录。 |
| `runtimes/seric-unity` | 在 Package Manager 安装本地包，将 `.srb` 和图集导入 Assets，从 Project 拖入角色即可。需要编辑变体时右键选择「Seric → 创建角色预制体」。[Unity 材质与 C# 接口](runtimes/seric-unity/README.md) |
| `runtimes/seric-godot` | 复制到 Godot 4.3 的 res://addons/seric/ 并启用插件。将 SRB 拖进二维场景，使用部件点选或按需取得挂点。[Godot 操作](runtimes/seric-godot/README.md) |
| `runtimes/seric-unreal` | 将插件放入 UE5 C++ 工程的 Plugins/SericRuntime/ 后编译，在 Content Browser 导入角色，拖入关卡。图集和混合材质随导入器绑定。[UE 蓝图接口](runtimes/seric-unreal/README.md) |
| `runtimes/seric-web` | 网页使用 `loadSericPlayer` 加载骨架和图集，支持独立 URL、单文件 HTML 和 npm 本地包。[网页示例](runtimes/seric-web/README.md) |
| `runtimes/seric-cocos` | Creator 3.8 的 Canvas 播放组件，使用游戏引擎动态网格绘制，支持轨道混合、事件、图集、换装与命中查询。[组件安装](runtimes/seric-cocos/README.md) |
| `docs/plugin-dev-guide.md`、`docs/ai-mcp-guide.md` | 编辑器插件、命令行和 stdio MCP 接口说明。 |

## 源码构建

**macOS 和 Linux** 安装 Rust（rustup/stable）、Python 3、SCons、CMake 和 .NET 8 SDK。Mac 还需要 Xcode 命令行工具。Debian/Ubuntu 构建还需要 `build-essential pkg-config libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev`。在源码根目录运行：

```bash
bash scripts/build-desktop.sh
```

脚本按本机架构编译编辑器、CLI、插件、C ABI 和 Godot 4.3 扩展，在 `dist/` 生成压缩包和 SHA-256。它会下载按摘要锁定的 godot-cpp SDK，已有同版 SDK 可通过 `GODOT_CPP` 指定目录。macOS 应用包使用本机临时签名（ad hoc）。

**Windows** 安装 Rust 的 `x86_64-pc-windows-gnullvm` 工具链、LLVM-MinGW、Python 3、SCons 和 .NET 8 SDK，将 LLVM-MinGW 的 `bin` 加入 PATH。在 Git Bash 中运行以下命令生成桌面包。

```bash
rustup default stable-x86_64-pc-windows-gnullvm
bash scripts/build-desktop.sh x86_64-pc-windows-gnullvm
```

骨架求值、渲染批次和 SRB 编解码位于 `crates/seric-core`，格式转换与离线导出位于 `crates/seric-pipeline`。编辑器、命令行、插件 SDK、示例插件和 C 接口分别位于 `crates` 下的对应目录。

更新求解器或 Web 播放器后，从源码根目录运行以下命令，生成编辑器内嵌的 WASM、Creator 模块和两个独立下载包。

```sh
rustup target add wasm32-unknown-unknown
npm ci --prefix runtimes/seric-cocos
python scripts/build_web.py
python scripts/package_web_runtimes.py
```

## 反馈与发布

报告问题时请提供 Seric 版本、操作系统和复现步骤。可以用内置演示描述问题，或附上可公开的小型示例。[提交问题](https://github.com/chezhou9413/Seric/issues)

维护者将版本号和对应的 `docs/releases/v版本号.md` 提交到 `main` 后，在 Actions 中运行「Seric 发行包」，勾选正式发布。工作流从所选提交构建六个包，核对附件后创建对应标签并公开 Release。手动运行时也可以仅生成构建产物。[发行工作流](https://github.com/chezhou9413/Seric/actions/workflows/desktop.yml)
