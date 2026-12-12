// 统一多语言插件宿主：同时托管 JavaScript / Python / 内置 Lua 5.4 脚本插件与原生 C ABI 动态库

mod lua_runner;
mod process;
mod native;
pub mod panel;
pub mod script_runner;
pub mod ui_runtime;

use script_runner::{ScriptLang, detect_runtime_info, execute_script};
use serde::Deserialize;
use serde_json::{Map, Value};
use seric_plugin_api::{
    PluginAction, PluginManifest, PluginRequest, PluginResponse, PluginUiOp, PluginUiPanel,
    TutorialChapter,
};
use std::path::{Path, PathBuf};

pub use panel::show_plugin_panel;

// 插件运行环境类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginRuntime {
    NativeDll,
    JavaScript,
    Python,
    Lua,
}

impl PluginRuntime {
    pub fn badge(self) -> &'static str {
        match self {
            Self::NativeDll => "DLL",
            Self::JavaScript => "JS",
            Self::Python => "PY",
            Self::Lua => "LUA",
        }
    }
}

#[derive(Clone)]
enum PluginBackend {
    Native(PathBuf, String),
    Script {
        entry_path: PathBuf,
        plugin_dir: PathBuf,
    },
}

// 脚本插件动作清单（支持简写 label 或中英文 label_zh / label_en）
#[derive(Deserialize)]
struct ScriptActionFile {
    id: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    label_zh: Option<String>,
    #[serde(default)]
    label_en: Option<String>,
    #[serde(default)]
    description: String,
}

// 脚本插件目录中的 plugin.json 清单格式
#[derive(Deserialize)]
struct ScriptManifestFile {
    #[serde(default)]
    api_version: Option<u32>,
    id: String,
    name: String,
    #[serde(default = "default_ver")]
    version: String,
    #[serde(default = "default_author")]
    author: String,
    #[serde(default)]
    description: String,
    runtime: String,
    entry: String,
    #[serde(default)]
    actions: Vec<ScriptActionFile>,
    #[serde(default)]
    ui_panels: Vec<PluginUiPanel>,
    #[serde(default)]
    tutorials: Vec<TutorialChapter>,
}

fn default_ver() -> String { env!("CARGO_PKG_VERSION").to_string() }
fn default_author() -> String { "User".to_string() }

pub struct LoadedPlugin {
    pub file_name: String,
    pub runtime: PluginRuntime,
    pub manifest: PluginManifest,
    pub ui_panels: Vec<PluginUiPanel>,
    pub ui_values: Map<String, Value>,
    backend: PluginBackend,
}

impl LoadedPlugin {
    // 应用插件返回的动态 UI 操作列表（创建浮窗、追加控件、回写控件值等）
    pub fn apply_ui_ops(&mut self, ops: Vec<PluginUiOp>) {
        ui_runtime::apply_ui_ops(&mut self.ui_panels, &mut self.ui_values, ops);
    }
}

//执行中的插件只持有请求快照，回到界面线程后核对目标工程。
pub struct PendingAction {
    pub plugin: usize,
    pub action_id: String,
    pub revision: u64,
    pub sandbox: bool,
    pub started: std::time::Instant,
    pub result: std::sync::mpsc::Receiver<(String, Result<PluginResponse, String>)>,
}

#[derive(Default)]
pub struct PluginHost {
    pub awaiting_trust: Vec<(PathBuf, String)>,
    pub plugins: Vec<LoadedPlugin>,
    pub errors: Vec<String>,
    pub plugins_dir: PathBuf,
    pub js_runtime: Option<String>,
    pub py_runtime: Option<String>,
    pub pending: Option<PendingAction>,
}

impl PluginHost {
    // 确定插件扫描目录（优先当前目录或可执行文件上层的 plugins/）
    pub fn resolve_plugins_dir() -> PathBuf {
        crate::platform::user_dir("plugins")
    }

    // 扫描并加载 plugins/ 下全部动态库与 JS/Python/Lua 脚本插件包
    pub fn reload(&mut self, trusted: &std::collections::BTreeMap<PathBuf, String>) {
        self.awaiting_trust.clear();
        self.pending = None;
        self.plugins.clear();
        self.errors.clear();
        self.plugins_dir = Self::resolve_plugins_dir();
        self.js_runtime = detect_runtime_info(ScriptLang::JavaScript);
        self.py_runtime = detect_runtime_info(ScriptLang::Python);

        let expected_ext = std::env::consts::DLL_EXTENSION;
        for path in crate::platform::resource_files("plugins", &mut self.errors) {
            if path.is_file() && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(expected_ext)) {
                let path = match path.canonicalize() {
                    Ok(path) => path,
                    Err(err) => {
                        self.errors.push(format!("解析插件路径 {} 失败：{err}", path.display()));
                        continue;
                    }
                };
                let digest = match crate::app::updater_crypto::sha256_file(&path) {
                    Ok(value) => value,
                    Err(err) => {
                        self.errors.push(format!("{}：{err}", path.display()));
                        continue;
                    }
                };
                //清单由动态库代码生成，确认前不能请求清单。
                if trusted.get(&path) != Some(&digest) {
                    self.awaiting_trust.push((path, digest));
                    continue;
                }
                match native::manifest(&path, &digest) {
                    Ok(manifest) => {
                        let ui_panels = manifest.ui_panels.clone();
                        self.plugins.push(LoadedPlugin {
                            file_name: path
                                .file_name()
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                            runtime: PluginRuntime::NativeDll,
                            manifest,
                            ui_panels,
                            ui_values: Map::new(),
                            backend: PluginBackend::Native(path, digest),
                        });
                    }
                    Err(err) => self.errors.push(err),
                }
            } else if path.is_dir() && path.join("plugin.json").is_file() {
                match load_script_plugin_dir(&path) {
                    Ok(plugin) => self.plugins.push(plugin),
                    Err(err) => self.errors.push(err),
                }
            }
        }
        self.plugins.sort_by_key(|p| p.file_name.clone());
        let mut ids = std::collections::HashSet::new();
        self.plugins.retain(|p| {
            if p.manifest.id.trim().is_empty() || !ids.insert(p.manifest.id.clone()) {
                self.errors.push(format!("插件 {} 的标识符为空或重复：{}", p.file_name, p.manifest.id)); false
            } else { true }
        });
        self.plugins.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    }

    // 执行指定插件动作（自动按运行环境路由至 DLL / JS / Python / 内置 Lua 5.4）
    pub fn start(&mut self, plugin_idx: usize, req: PluginRequest, revision: u64, sandbox: bool) -> Result<(), String> {
        if self.pending.is_some() { return Err("已有插件操作正在执行".into()); }
        let plugin = self
            .plugins
            .get(plugin_idx)
            .ok_or_else(|| "插件索引越界".to_string())?;
        let backend = plugin.backend.clone();
        let runtime = plugin.runtime;
        let action_id = req.action_id.clone();
        let (tx, result) = std::sync::mpsc::channel();
        std::thread::Builder::new().name(format!("seric-plugin-{}", plugin.manifest.id)).spawn(move || {
            let reply = match (&backend, runtime) {
            (PluginBackend::Native(path, digest), _) => native::execute(path, digest, &req),
            (PluginBackend::Script { entry_path, plugin_dir }, PluginRuntime::JavaScript) => {
                execute_script(ScriptLang::JavaScript, entry_path, plugin_dir, &req)
            }
            (PluginBackend::Script { entry_path, plugin_dir }, PluginRuntime::Python) => {
                execute_script(ScriptLang::Python, entry_path, plugin_dir, &req)
            }
            (PluginBackend::Script { entry_path, .. }, PluginRuntime::Lua) => {
                lua_runner::execute_lua(entry_path, &req)
            }
            _ => Err("不支持的插件后端组合".to_string()),
            };
            let _ = tx.send((req.project_json, reply));
        }).map_err(|e| format!("创建插件工作线程失败：{e}"))?;
        self.pending = Some(PendingAction { plugin: plugin_idx, action_id, revision, sandbox, started: std::time::Instant::now(), result });
        Ok(())
    }

    // 一键在 plugins/ 目录生成可立即运行的 JS / Python / Lua 脚本插件模板
    pub fn scaffold_script_plugin(&self, runtime: PluginRuntime) -> Result<PathBuf, String> {
        let (prefix, rt_str, entry, code) = match runtime {
            PluginRuntime::JavaScript => (
                "my_js_plugin",
                "js",
                "main.js",
                r#"// 丝线 JavaScript 插件模板（演示读取 UI 状态与动态创建浮窗）
const fs = require("fs");
const req = JSON.parse(fs.readFileSync(0, "utf8"));
const skel = req.skeleton;
const angle = Number((req.ui_state && req.ui_state.angle) ?? 15);

if (req.action_id === "hello_wave") {
  const b = skel.bones[req.selected_bone] || skel.bones[0];
  b.setup.rotation += angle;
  process.stdout.write(JSON.stringify({
    ok: true,
    message: `JS 插件已将骨骼 ${b.name} 旋转 ${angle >= 0 ? "+" : ""}${angle}°`,
    skeleton: skel
  }));
} else if (req.action_id === "open_window") {
  process.stdout.write(JSON.stringify({
    ok: true,
    message: "已打开 JS 自定义工具浮窗",
    ui_ops: [{
      op: "upsert_panel",
      panel: {
        id: "js_float_win",
        title: "JS 自定义工具窗",
        mount: "floating_window",
        open: true,
        width: 280,
        height: 180,
        widgets: [
          { type: "label", text: "调节滑条并点击下方按钮旋转当前骨骼", muted: true },
          { type: "slider", key: "angle", label: "旋转角", min: -90, max: 90, default: angle, suffix: "°" },
          { type: "button", action_id: "hello_wave", label: "执行旋转", icon: "rotate", fill_width: true }
        ]
      }
    }]
  }));
} else {
  process.stdout.write(JSON.stringify({ ok: true, message: "JS 插件运行正常" }));
}
"#,
            ),
            PluginRuntime::Python => (
                "my_py_plugin",
                "python",
                "main.py",
                r#"# 丝线 Python 插件模板（演示读取 UI 状态与动态创建浮窗）
import json, sys

req = json.load(sys.stdin)
skel = req["skeleton"]
angle = float((req.get("ui_state") or {}).get("angle", 15.0))

if req["action_id"] == "hello_wave":
    idx = min(req["selected_bone"], len(skel["bones"]) - 1)
    bone = skel["bones"][idx]
    bone["setup"]["rotation"] += angle
    print(json.dumps({
        "ok": True,
        "message": f"Python 插件已将骨骼 {bone['name']} 旋转 {angle:+.1f}°",
        "skeleton": skel
    }, ensure_ascii=False))
elif req["action_id"] == "open_window":
    print(json.dumps({
        "ok": True,
        "message": "已打开 Python 自定义工具浮窗",
        "ui_ops": [{
            "op": "upsert_panel",
            "panel": {
                "id": "py_float_win",
                "title": "Python 自定义工具窗",
                "mount": "floating_window",
                "open": True,
                "width": 280,
                "height": 180,
                "widgets": [
                    {"type": "label", "text": "可追加到属性栏或创建任意悬浮窗口", "muted": True},
                    {"type": "slider", "key": "angle", "label": "旋转角", "min": -90.0, "max": 90.0, "default": angle, "suffix": "°"},
                    {"type": "button", "action_id": "hello_wave", "label": "执行旋转", "icon": "rotate", "fill_width": True}
                ]
            }
        }]
    }, ensure_ascii=False))
else:
    print(json.dumps({"ok": True, "message": "Python 插件运行正常"}, ensure_ascii=False))
"#,
            ),
            PluginRuntime::Lua => (
                "my_lua_plugin",
                "lua",
                "main.lua",
                r#"-- 丝线内置 Lua 5.4 插件模板（内置 seric.ui 辅助库，保存即热重载）
function execute(req)
    local skel = req.skeleton
    local angle = (req.ui_state and req.ui_state.angle) or 15.0
    if req.action_id == "hello_wave" then
        local idx = (req.selected_bone or 0) + 1
        local bone = skel.bones[idx] or skel.bones[1]
        bone.setup.rotation = bone.setup.rotation + angle
        return {
            ok = true,
            message = string.format("Lua 插件已将骨骼 %s 旋转 %+.1f°", bone.name, angle),
            skeleton = skel
        }
    elseif req.action_id == "open_window" then
        return {
            ok = true,
            message = "已打开 Lua 自定义工具浮窗",
            ui_ops = {
                seric.ui.window("lua_float_win", "Lua 自定义工具窗", {
                    seric.ui.label("内置 seric.ui 一行构建原生 UI 窗口", true),
                    seric.ui.slider("angle", "旋转角", -90, 90, angle, "°"),
                    seric.ui.button("hello_wave", "应用骨骼旋转", "rotate", true)
                }, 280, 180)
            }
        }
    end
    return { ok = true, message = "Lua 插件运行正常" }
end
"#,
            ),
            PluginRuntime::NativeDll => return Err("原生 DLL 请参考 crates/seric-plugin-sample".to_string()),
        };

        let mut dir = self.plugins_dir.join(prefix);
        let mut n = 2usize;
        while dir.exists() {
            dir = self.plugins_dir.join(format!("{prefix}_{n}"));
            n += 1;
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("创建插件目录失败: {e}"))?;

        let folder_name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let manifest = serde_json::json!({
            "id": format!("user.{folder_name}"),
            "name": format!("自定义 {} 插件", runtime.badge()),
            "version": env!("CARGO_PKG_VERSION"),
            "author": "User",
            "description": format!("通过 {} 编写的丝线脚本插件模板（含 UI API 示范）", runtime.badge()),
            "runtime": rt_str,
            "entry": entry,
            "actions": [
                {
                    "id": "hello_wave",
                    "label": "选中骨骼旋转",
                    "description": "按控件设定角度旋转当前选中骨骼"
                },
                {
                    "id": "open_window",
                    "label": "打开自定义工具窗",
                    "description": "演示插件通过 UI API 创建独立交互浮窗"
                }
            ],
            "ui_panels": [
                {
                    "id": "bone_quick_panel",
                    "title": format!("{} 插件 · 骨骼快捷区", runtime.badge()),
                    "mount": "properties_bone",
                    "open": true,
                    "widgets": [
                        { "type": "slider", "key": "angle", "label": "角度", "min": -90.0, "max": 90.0, "default": 15.0, "suffix": "°" },
                        { "type": "button", "action_id": "hello_wave", "label": "应用旋转", "icon": "rotate" }
                    ]
                }
            ]
        });
        let manifest_text = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("序列化 plugin.json 失败: {e}"))?;
        std::fs::write(dir.join("plugin.json"), manifest_text)
            .map_err(|e| format!("写入 plugin.json 失败: {e}"))?;
        std::fs::write(dir.join(entry), code).map_err(|e| format!("写入脚本入口失败: {e}"))?;
        Ok(dir)
    }
}

fn load_script_plugin_dir(dir: &Path) -> Result<LoadedPlugin, String> {
    let manifest_path = dir.join("plugin.json");
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("读取 {} 失败: {e}", manifest_path.display()))?;
    let raw: ScriptManifestFile = serde_json::from_str(&text)
        .map_err(|e| format!("解析 {} 失败: {e}", manifest_path.display()))?;

    if let Some(version) = raw.api_version && version != seric_plugin_api::SERIC_PLUGIN_API_VERSION {
        return Err(format!("插件 {} 声明的协议版本 {version} 与宿主不匹配", raw.name));
    }
    let runtime = match raw.runtime.to_lowercase().as_str() {
        "js" | "javascript" | "node" => PluginRuntime::JavaScript,
        "py" | "python" => PluginRuntime::Python,
        "lua" => PluginRuntime::Lua,
        other => {
            return Err(format!(
                "{} 指定了不支持的脚本 runtime '{}'（支持 js / python / lua）",
                manifest_path.display(),
                other
            ));
        }
    };

    let entry_path = dir.join(&raw.entry);
    if !entry_path.is_file() {
        return Err(format!("插件入口脚本不存在: {}", entry_path.display()));
    }

    let folder_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let actions = raw
        .actions
        .into_iter()
        .map(|a| {
            let fallback = a.label.unwrap_or_else(|| a.id.clone());
            let label_zh = a.label_zh.unwrap_or_else(|| fallback.clone());
            let label_en = a.label_en.unwrap_or(fallback);
            PluginAction {
                id: a.id,
                label_zh,
                label_en,
                description: a.description,
            }
        })
        .collect();

    let ui_panels = raw.ui_panels;
    Ok(LoadedPlugin {
        file_name: format!("{folder_name}/{}", raw.entry),
        runtime,
        manifest: PluginManifest {
            id: raw.id,
            name: raw.name,
            version: raw.version,
            author: raw.author,
            description: raw.description,
            actions,
            ui_panels: ui_panels.clone(),
            tutorials: raw.tutorials,
        },
        ui_panels,
        ui_values: Map::new(),
        backend: PluginBackend::Script {
            entry_path,
            plugin_dir: dir.to_path_buf(),
        },
    })
}
