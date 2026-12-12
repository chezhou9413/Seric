# 丝线 · Seric 插件开发指南

Seric 同时支持 **脚本插件（JavaScript / Python / 内置 Lua 5.4）** 与 **原生 C ABI 动态库插件（Rust / C / C++ / Zig）**。大多数工具型插件推荐直接使用 JS、Python 或 Lua 编写：无需编译、保存即热重载、支持 `Ctrl+Z` 一键撤销。

---

## 1. 四种插件运行环境对比

| 运行环境 | `plugin.json` 中 `runtime` | 外部依赖 | 适合场景 |
| --- | --- | --- | --- |
| **Lua 5.4（内置）** | `"lua"` | **无**（编辑器直接内嵌 Lua 5.4） | 轻量姿态工具、快速动画脚本、零环境分发 |
| **JavaScript** | `"js"` / `"javascript"` | Node.js / Bun / Deno（任选其一） | 批量动画生成、JSON 处理、前端生态工具 |
| **Python** | `"py"` / `"python"` | Python 3 | 骨架体检、数学/算法插帧、美术管线批处理 |
| **原生 DLL** | 无需 `plugin.json`，放 `.dll/.so/.dylib` | 需编译为动态库 | 高频密集计算或对接原生 C/Rust 引擎库 |

> 在编辑器左侧「插件工作区」或「偏好设置 → 插件与 AI / MCP」中点击 **`+ JS` / `+ Python` / `+ Lua`**，可直接在 `plugins/` 目录一键生成可立即运行的模板插件。

---

## 2. 脚本插件目录结构与 `plugin.json`

每个脚本插件是 `plugins/` 下的一个子文件夹，包含一份清单 `plugin.json` 和入口脚本文件：

```text
plugins/
├─ js_bounce_anim/
│  ├─ plugin.json
│  └─ main.js
└─ lua_pose_tools/
   ├─ plugin.json
   └─ main.lua
```

`plugin.json` 清单格式（动作标题支持简写 `"label"`，也可分别写 `"label_zh"` / `"label_en"`）：

```json
{
  "api_version": 1,
  "id": "user.my_tool",
  "name": "我的骨骼工具",
  "version": "0.0.1",
  "author": "Author",
  "description": "插件功能简介",
  "runtime": "lua",
  "entry": "main.lua",
  "actions": [
    {
      "id": "do_something",
      "label_zh": "执行动作",
      "label_en": "Run Action",
      "description": "悬停提示说明"
    }
  ],
  "ui_panels": [],
  "tutorials": []
}
```

清单扩展字段说明：

- `api_version`：插件协议版本号（当前为 `1`，用于宿主与编辑器核对协议兼容性，脚本插件可省略并使用默认值 `1`）。
- `ui_panels`：声明式自定义界面面板列表，可在插件工作区渲染滑块、开关、下拉框、文本输入与动作按钮等控件。
- `tutorials`：随插件附带的交互式教程章节列表（结构与 `tutorials/*.json` 的 `chapters` 相同），加载插件时自动合并至交互教程中心。

---

## 3. JavaScript / Python 插件协议（stdin / stdout JSON）

编辑器调用 JS / Python 插件时，将当前工程请求 JSON 写入子进程 `stdin`，并从 `stdout` 读取结果 JSON（Windows 下自动隐藏控制台窗口，强制 UTF-8 编码）。

### 输入 JSON（`req`）

```json
{
  "action_id": "add_bounce",
  "locale": "zh-CN",
  "selected_bone": 0,
  "current_time": 0.25,
  "ui_state": {
    "amplitude": 15.0
  },
  "ui_source": "amplitude",
  "skeleton": {
    "name": "hero",
    "bones": [...],
    "slots": [...],
    "animations": [...],
    "skins": [...],
    "constraints": [...],
    "textures": [...]
  }
}
```

- `ui_state`：当前插件自定义面板（`ui_panels`）中各控件的键值状态快照。
- `ui_source`：触发本次调用的面板控件 ID；由用户在 `ui_panels` 控件上交互触发时传入，直接点击普通动作按钮时为 `null` 或省略。

### 输出 JSON（`resp`）

- 只读查询（不改工程）：省略 `skeleton` 或设为 `null`。
- 修改工程：将修改后的 `skeleton` 对象一并返回，编辑器会自动校验拓扑、更新视口并压入撤销栈（`Ctrl+Z` 可撤回）。
- 更新面板状态：通过可选字段 `ui_ops` 返回控件值写回或重置指令，在动作完成后同步更新或持久化插件面板控件状态。

```json
{
  "ok": true,
  "message": "已成功生成弹性动画",
  "skeleton": { ... },
  "ui_ops": []
}
```

### JavaScript 最小示例（`main.js`）

```js
const fs = require("fs");
const req = JSON.parse(fs.readFileSync(0, "utf8"));
const skel = req.skeleton;

const bone = skel.bones[req.selected_bone] || skel.bones[0];
bone.setup.rotation += 15;

process.stdout.write(JSON.stringify({
  ok: true,
  message: `已将骨骼 ${bone.name} 旋转 +15°`,
  skeleton: skel
}));
```

### Python 最小示例（`main.py`）

```python
import json, sys

req = json.load(sys.stdin)
skel = req["skeleton"]
bone = skel["bones"][min(req["selected_bone"], len(skel["bones"]) - 1)]
bone["setup"]["rotation"] += 15.0

print(json.dumps({
    "ok": True,
    "message": f"已将骨骼 {bone['name']} 旋转 +15°",
    "skeleton": skel
}, ensure_ascii=False))
```

完整参考示例见仓库内置的 `plugins/js_bounce_anim/` 与 `plugins/lua_pose_tools/`。

---

## 4. 内置 Lua 5.4 插件协议（零外部依赖）

Lua 5.4 引擎直接编译在 `seric-editor` 内部，用户电脑无需安装任何 Lua 环境。每次点击动作时编辑器都会重新读取 `.lua` 文件，改完脚本保存即刻生效。

脚本只需定义全局函数 `function execute(req)` 并返回 Lua 表：

```lua
function execute(req)
    local skel = req.skeleton
    -- 注意：Lua 数组下标从 1 开始，selected_bone 从 0 开始
    local bone = skel.bones[(req.selected_bone or 0) + 1] or skel.bones[1]
    bone.setup.rotation = bone.setup.rotation + 15.0
    return {
        ok = true,
        message = "Lua 已将骨骼 " .. bone.name .. " 旋转 +15°",
        skeleton = skel,
    }
end
```

### Lua 空数组提示：`seric.array({})`

Lua 的空表 `{}` 在转换为 JSON 时默认会映射为对象 `{}`。在 Lua 中**新建空数组字段**（例如空的 `translate`、`scale`、`shear`、`slot_tracks` 等）时，使用编辑器内置的 `seric.array({})` 辅助函数即可正确序列化为 JSON `[]`。完整示例见 `plugins/lua_pose_tools/main.lua`。

---

## 5. 原生 Rust / C ABI 动态库插件

对于高性能算法插件，仍支持将动态库（`.dll` / `.so` / `.dylib`）直接放入 `plugins/` 目录。参考 `crates/seric-plugin-sample`：

```rust
use seric_plugin_api::{
    PluginAction, PluginManifest, PluginRequest, PluginResponse, SericPlugin, export_seric_plugin,
};

#[derive(Default)]
pub struct MyPlugin;

impl SericPlugin for MyPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "com.example.my_plugin".into(),
            name: "我的动效插件".into(),
            version: "0.0.1".into(),
            author: "Author".into(),
            description: "自定义骨骼批处理工具".into(),
            actions: vec![PluginAction {
                id: "run".into(),
                label_zh: "执行批处理".into(),
                label_en: "Run Batch".into(),
                description: "对当前骨架执行自定义操作".into(),
            }],
            ui_panels: Vec::new(),
            tutorials: Vec::new(),
        }
    }

    fn execute(&self, req: &PluginRequest) -> PluginResponse {
        PluginResponse::info(format!("收到动作: {}", req.action_id))
    }
}

export_seric_plugin!(MyPlugin);
```

首次发现原生插件时，插件面板先显示文件路径和 SHA-256 指纹。核实来源后点击“信任此版本并加载”，编辑器才会请求清单。移动插件或替换文件内容后需要重新确认。动态库初始化会执行本机代码。

原生插件由编辑器同目录的 `seric-plugin-host` 独立加载。每次动作都收到完整的工程和界面状态，插件需要保留的控件值可用 `ui_ops` 返回。单次调用的时限为 15 秒，宿主异常退出会在编辑器中显示错误。

非 Rust 原生语言需导出以下 4 个标准 C 符号（ABI v1）：

```c
uint32_t seric_plugin_api_version(void);          // 返回 1
char*    seric_plugin_manifest(void);             // 返回 PluginManifest UTF-8 JSON
char*    seric_plugin_execute(const char* req);   // 接收 PluginRequest JSON，返回 PluginResponse JSON
void     seric_plugin_free_str(char* ptr);        // 释放上述两个函数返回的字符串
```
