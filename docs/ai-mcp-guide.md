# 丝线 · Seric AI / MCP 与 CLI 集成指南

丝线在 `seric.exe` 中原生内置了 **MCP (Model Context Protocol) JSON-RPC 2.0 stdio 服务器** 与结构化命令行，支持 Antigravity、Claude Code、Codex、Cursor 等任意 AI 代理直接读写骨骼、制作动画、转换 Spine/Live2D/DragonBones/PSD、编译 `.srb` 并渲染单帧 PNG 视觉验收。

## 1. MCP 客户端配置

将以下片段添加到你的 MCP 配置文件（在编辑器 `设置 -> 插件与 AI / MCP` 面板中也可一键复制当前路径）：

```json
{
  "mcpServers": {
    "seric": {
      "command": "seric",
      "args": ["mcp"]
    }
  }
}
```

请将发行包中的 `seric` 所在目录加入客户端的 PATH，或将 `command` 填为本机实际的可执行文件路径。

## 2. 内置 MCP 工具清单（共 15 项）

| 工具名 | 用途 |
| :--- | :--- |
| `seric_list_projects` | 扫描目录列出 `.seric` 与 `.sericproj` 工程 |
| `seric_inspect_project` | 返回完整骨骼层级、插槽、皮肤、约束、动画与贴图 JSON 详情 |
| `seric_create_project` | 创建空白骨架或内置演示工程 |
| `seric_edit_bone` | 新增、修改装配姿态或删除骨骼（工程包自动同步 `.srb`） |
| `seric_edit_animation` | 创建/删除动画，或批量写入骨骼位移/旋转/缩放关键帧与事件帧 |
| `seric_add_constraint` | 添加 IK、Transform、Physics 或 Slider 约束 |
| `seric_import_spine` | 导入 Spine 3.8 或 4.0 至 4.3 的 `.json`、`.skel` 和图集为 `.sericproj`。导入 4.x 二进制需要安装 `spine-converter` 并加入 PATH，或设置 `SERIC_SPINE_CONVERTER`。 |
| `seric_import_live2d` | 纯 Rust 解析 Live2D Cubism 3/4/5 的 `.model3.json`、`.moc3` 与 `.motion3.json`，还原骨骼层级、遮罩、滑块驱动与 FFD 变形，输出 `.sericproj`。 |
| `seric_export_spine` | 导出丝线工程为 Spine 4.3 `.json` 和配套的 `.atlas`。 |
| `seric_import_dragonbones` | 导入 DragonBones 5.x 骨架与图集 |
| `seric_import_psd` | 自动解析 PSD 可见图层切图并建骨 |
| `seric_pack_atlas` | 执行 Shelf 图集打包与 UV 重映射 |
| `seric_compile_srb` | 编译跨引擎 `.srb` 紧凑二进制资产 |
| `seric_render_frame` | 离线渲染任意时间点单帧透明 PNG，供 AI 直接目视检查姿势 |
| `seric_export_media` | 导出循环 GIF 动图或透明 PNG 序列帧 |

## 3. CLI 子命令一览与调用示例

| 子命令 | 参数签名 | 说明 |
| :--- | :--- | :--- |
| `mcp` | `seric mcp` | 启动标准 stdio MCP 服务器（供 AI 直接调用） |
| `inspect` | `seric inspect <in.seric\|pkg>` | 输出结构化 JSON 骨架/动画详情 |
| `render-frame` | `seric render-frame <in.seric\|pkg> <out.png> [anim] [time_sec] [size]` | 按动画索引或名称渲染指定时刻单帧透明 PNG |
| `compile` | `seric compile <in.seric\|pkg> <out.srb>` | 编译紧凑二进制运行资产 `.srb` |
| `export-character` | `seric export-character <in.seric\|pkg> <folder>` | 导出带相对图集路径的可移动引擎角色包 |
| `import-psd` | `seric import-psd <in.psd> <out_dir>` | PSD 可见图层直导切图并生成工程包 |
| `import-dragonbones` | `seric import-dragonbones <ske.json> <tex.json> <tex.png> <out_pkg_dir> [title]` | 转换 DragonBones 5.x 工程包 |
| `import-spine` | `seric import-spine <in.json\|.skel> <out_pkg_dir> [atlas.atlas]` | 转换 Spine 3.8 / 4.x 为 `.sericproj` 工程包 |
| `import-live2d` | `seric import-live2d <in.model3.json\|in.moc3> <out_pkg_dir> [title]` | 纯 Rust 转换 Live2D Cubism 3/4/5 为 `.sericproj` 工程包 |
| `export-spine` | `seric export-spine <in.seric\|pkg> <out.json> [fps]` | 导出丝线工程为 Spine 4.3 JSON 与配套 `.atlas` |
| `pack-atlas` | `seric pack-atlas <in.seric\|pkg> <out_dir>` | 打包单张图集并同步输出 `project.seric` 与 `skeleton.srb` |
| `export-gif` | `seric export-gif <in.seric\|pkg> <out.gif> [anim_index] [fps]` | 离线渲染导出 GIF 动图 |
| `export-frames` | `seric export-frames <in.seric\|pkg> <out_dir> [anim_index] [fps]` | 离线导出透明 PNG 序列帧 |
| `audit` | `seric audit <in.seric\|pkg>` | 校验拓扑并输出工程资产指标 |
| `init-demo` | `seric init-demo [out.seric]` | 生成内置演示工程文件 |

```powershell
# 启动 MCP 服务（由 AI 客户端通过 stdio 调用）
seric mcp

# 查询工程完整结构 JSON
seric init-demo demo.seric
seric inspect demo.seric

# 渲染指定动画（支持索引或动画名）第 0.5 秒单帧 PNG
seric render-frame demo.seric out.png 0 0.5 512

# 纯 Rust 导入 Live2D 模型为便携工程包
seric import-live2d path\to\hero.model3.json out\hero.sericproj

# 编辑器命令行直开指定工程包
seric-editor demo.seric
```
