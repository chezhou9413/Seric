<div align="center">

<img src="site/assets/brand/seric_icon.png" alt="Seric Logo" width="84" />

# Seric

**MIT-licensed native Rust 2D skeletal animation editor and cross-engine runtime.**

<p>
  <a href="LICENSE.txt"><img src="https://img.shields.io/badge/License-MIT-e8a43b?style=flat-square" alt="MIT License" /></a>
  <a href="https://github.com/chezhou9413/Seric/releases/latest"><img src="https://img.shields.io/github/v/release/chezhou9413/Seric?style=flat-square&label=Release&color=4db8e8" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Rust-Edition%202024-3b4252?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Runtimes-7%20Platforms-2d7d6f?style=flat-square" alt="7 Runtimes" />
  <a href="https://chezhou9413.github.io/Seric/"><img src="https://img.shields.io/badge/Web%20Demo-Live%20WASM-3fcf8e?style=flat-square" alt="Live Demo" /></a>
</p>

<p>
  <a href="https://chezhou9413.github.io/Seric/"><strong>Website</strong></a>
  &nbsp;·&nbsp;
  <a href="https://chezhou9413.github.io/Seric/#demo"><strong>Live WASM Lab</strong></a>
  &nbsp;·&nbsp;
  <a href="https://chezhou9413.github.io/Seric/demo/rhythm/"><strong>Play Rhythm Duel</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/chezhou9413/Seric/releases/latest"><strong>Download</strong></a>
  &nbsp;·&nbsp;
  <a href="README.md"><strong>简体中文</strong></a>
</p>

<br />

<img src="site/assets/screenshots/editor-animate-en.webp" alt="Seric Desktop Editor" width="100%" />

</div>

---

**Seric** is an open-source 2D skeletal animation editor and unified runtime built on a single Rust solver:

- **Authoring**: Rig bones, paint mesh weights, tune spring physics and Bezier curves in a portable native desktop app. Save everything — primary skeleton, secondary stage rigs, textures, WAV audio, and workspace layouts — inside **one single `.seric` file**.
- **Delivery**: Export compact binary `.srb` character folders that run on the exact same solver across **Web (WASM), Unity, Godot 4.3, Unreal Engine 5, Cocos Creator 3.8, .NET 8, and C99**.
- **Licensing**: Editor, CLI, and all seven runtimes are **MIT-licensed** — free for indie and commercial projects with no per-seat subscriptions or royalties.

---

## Editor Screenshots

<table>
  <tr>
    <td width="50%">
      <img src="site/assets/screenshots/editor-setup-en.webp" alt="Rigging and Skin Weights" width="100%" />
      <p align="center"><sub><strong>Rigging &amp; Weights</strong> · UV-synced Setup vertex edits, weight brush, and slot draw order</sub></p>
    </td>
    <td width="50%">
      <img src="site/assets/screenshots/editor-curve-en.webp" alt="Bezier Curve Editor" width="100%" />
      <p align="center"><sub><strong>Bezier Curve Editor</strong> · Per-channel translate, rotate, scale, and constraint tangents</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="site/assets/screenshots/editor-plugins-en.webp" alt="Scripting and Native Plugins" width="100%" />
      <p align="center"><sub><strong>Scripting &amp; Plugins</strong> · Embedded Lua 5.4 plus JavaScript, Python, and C ABI plugins</sub></p>
    </td>
    <td width="50%">
      <img src="site/assets/screenshots/editor-export-en.webp" alt="Export Studio" width="100%" />
      <p align="center"><sub><strong>Export Studio</strong> · Export .srb packages, Spine 4.3, offline single-file HTML, GIF, and video</sub></p>
    </td>
  </tr>
</table>

---

## Key Capabilities

- **Blender-Style Customizable Docking**: Drag tabs to split or merge Outliner, Properties, standalone Constraints, Timeline, Curve Editor, and Plugins per workspace page.
- **Portable Single-File `.seric` Projects**: Bundles skeletons, multi-actor stage entries, textures, WAV tracks, and layout into one file (legacy `.sericproj` folders remain readable).
- **Strict Setup / Animate Separation & Dopesheet**: Moving mesh vertices in Setup syncs UVs without distorting textures; Animate mode handles FFD deformation, pins, and lattices. The dopesheet supports `Alt + Wheel` cursor-centered zoom, key dragging, Shift/box multi-select, **Repeat to End**, inline keyframe property editing, and single-step undo.
- **Constraints & Scene-Aware Physics**: 1/2-bone analytic IK, spring physics, transform, Bezier path, and slider constraints, control bones, and multi-skin swapping. Unity, Godot, UE5, and Cocos automatically feed character node motion into physics inertia (`translate_physics(dx, dy)` is available for custom hosts).
- **Pixel-Accurate Alpha Slot Picking**: Automatically baked during `.srb` package export for hit-testing deformed meshes without manual colliders.
- **Asset Interchange & Automation**: Native import for **PSD**, **Live2D** (`.model3.json` / `.moc3` / `.motion3.json`), **DragonBones 5.x**, and **Spine 3.8 / 4.0–4.3**, plus **Spine 4.3** export. Includes headless `seric` CLI and built-in stdio `seric mcp` for AI coding tools.

> [!NOTE]
> **Optional external tools**: Spine 4.x binary `.skel` import/export uses [`spine-converter`](https://github.com/MindsMaster/spine-converter/releases) (on `PATH` or via `SERIC_SPINE_CONVERTER`). Exporting MP4 or transparent WebM uses FFmpeg on `PATH`.

---

## Download & Quick Start

Prebuilt releases with SHA-256 checksums are published automatically via GitHub Actions on [GitHub Releases](https://github.com/chezhou9413/Seric/releases/latest).

Pushes and pull requests to `main` run the Rust workspace tests, including tutorial target validation and FFmpeg audio and video export. CI also checks release metadata, builds the .NET runtime, and type-checks the Creator integration. To publish, commit the version and its `docs/releases/vVERSION.md` notes to `main`. Run the packaging workflow on `main` with `publish` selected, or push the matching `vVERSION` tag. Packaging runs the same CI checks. A manual run with the default settings builds and verifies the six packages for inspection. [Packaging workflow](https://github.com/chezhou9413/Seric/actions/workflows/desktop.yml)

The .NET 8 development build adds slot-driven deformation for existing meshes, additive deformation fields, and quad subdivision. It includes C# source, the managed DLL, and native libraries for Windows x64, Linux x64/ARM64, and universal macOS. [Download the development build](https://chezhou9413.github.io/Seric/downloads/Seric-DotNet-dev.zip) · [SHA-256](https://chezhou9413.github.io/Seric/downloads/Seric-DotNet-dev.zip.sha256) · [Integration examples](runtimes/seric-dotnet/README.md)

| Platform | How to Launch | Config & User Data |
| --- | --- | --- |
| **Windows x64** | Extract the ZIP into any writable folder and run `seric-editor.exe` | Portable next to the executable |
| **Linux x86_64** | Extract `.tar.gz` and run `./seric-editor` (X11 & Wayland) | `~/.config/seric` & `~/.local/share/seric` (XDG supported) |
| **macOS (Apple Silicon / Intel)** | Build locally via `bash scripts/build-desktop.sh` and copy `Seric.app` | `~/Library/Application Support/Seric` |

Add `seric` to your `PATH` and run three commands to generate a sample project and export an engine-ready character package:

```sh
seric init-demo demo.seric
seric inspect demo.seric
seric export-character demo.seric characters/Demo
```

---

## Cross-Engine Runtimes

Desktop archives include Win64 / Linux x64 native libraries; the **Cross-Engine Runtime SDK** also bundles Linux ARM64 and universal macOS (Apple Silicon + Intel) libraries. See [Runtime Overview](runtimes/README.md).

| Target | Package / Docs | Highlights |
| --- | --- | --- |
| **Web (WASM + WebGL 2)** | [`runtimes/seric-web`](runtimes/seric-web/README.md) | ES module / npm package via `loadSericPlayer`, plus standalone offline HTML export |
| **Unity** | [`runtimes/seric-unity`](runtimes/seric-unity/README.md) | Local UPM `.tgz` with URP/Built-in shaders, Scene slot picking, and prefabs |
| **Godot 4.3** | [`runtimes/seric-godot`](runtimes/seric-godot/README.md) | Native C++ GDExtension with 2D slot picking and bone socket queries |
| **Unreal Engine 5** | [`runtimes/seric-unreal`](runtimes/seric-unreal/README.md) | C++ & Blueprints, automatic atlas materials, `Bone.*` and `Slot.*` sockets |
| **Cocos Creator 3.8** | [`runtimes/seric-cocos`](runtimes/seric-cocos/README.md) | Dynamic mesh Canvas component with track mixing, events, skins, and slot picking |
| **.NET 8** | [`runtimes/seric-dotnet`](runtimes/seric-dotnet/README.md) | Strongly typed `SericSkeleton` and `SericPlayer` wrappers |
| **C99 ABI** | [`runtimes/C-API.md`](runtimes/C-API.md) | `include/seric.h` and shared libraries (Win64 includes MSVC & MinGW import libs) |
| **Plugins & AI MCP** | [`docs/plugin-dev-guide.md`](docs/plugin-dev-guide.md) · [`docs/ai-mcp-guide.md`](docs/ai-mcp-guide.md) | Lua 5.4 / JS / Python / C ABI plugins and stdio MCP server |

---

## Build from Source

<details>
<summary><strong>macOS &amp; Linux</strong></summary>

<br />

Install Rust (`stable`), Python 3, SCons, CMake, and .NET 8 SDK (plus Xcode Command Line Tools on macOS, or `build-essential pkg-config libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev` on Debian/Ubuntu):

```bash
bash scripts/build-desktop.sh
```

</details>

<details>
<summary><strong>Windows</strong></summary>

<br />

Install Rust `x86_64-pc-windows-gnullvm`, LLVM-MinGW (on `PATH`), Python 3, SCons, and .NET 8 SDK, then run in Git Bash:

```bash
rustup default stable-x86_64-pc-windows-gnullvm
bash scripts/build-desktop.sh x86_64-pc-windows-gnullvm
```

</details>

<details>
<summary><strong>Web WASM &amp; Cocos Modules</strong></summary>

<br />

```sh
rustup target add wasm32-unknown-unknown
npm ci --prefix runtimes/seric-cocos
python scripts/build_web.py
python scripts/package_web_runtimes.py
```

</details>

---

<div align="center">
  <sub>Copyright © Seric Contributors · Released under the <a href="LICENSE.txt">MIT License</a></sub>
</div>
