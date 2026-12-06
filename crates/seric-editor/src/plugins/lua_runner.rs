// 内置 Lua 5.4 沙箱脚本执行器（零外部解释器依赖，内置 seric.ui 控件构造库与热重载）

use mlua::{Function, Lua, LuaSerdeExt, Table, Value as LuaValue};
use serde_json::Value;
use seric_plugin_api::{PluginRequest, PluginResponse};
use std::path::Path;

// 注入 seric.ui 便捷构造方法，供 Lua 插件用简洁代码声明窗口、面板与控件
const LUA_UI_PRELUDE: &str = r#"
seric.ui = {
    window = function(id, title, widgets, width, height)
        return { op = "upsert_panel", panel = { id = id, title = title, mount = "floating_window", open = true, width = width or 300, height = height or 220, widgets = widgets or {} } }
    end,
    panel = function(id, title, mount, widgets)
        return { op = "upsert_panel", panel = { id = id, title = title, mount = mount or "plugin_panel", open = true, widgets = widgets or {} } }
    end,
    append = function(panel_id, widgets)
        return { op = "append_widgets", panel_id = panel_id, widgets = widgets or {} }
    end,
    remove = function(panel_id)
        return { op = "remove_panel", panel_id = panel_id }
    end,
    set_open = function(panel_id, open)
        return { op = "set_open", panel_id = panel_id, open = open and true or false }
    end,
    set_value = function(key, value)
        return { op = "set_value", key = key, value = value }
    end,
    row = function(children, spacing)
        return { type = "row", spacing = spacing, children = children or {} }
    end,
    col = function(children, spacing)
        return { type = "column", spacing = spacing, children = children or {} }
    end,
    section = function(title, children, default_open)
        return { type = "section", title = title, default_open = (default_open ~= false), children = children or {} }
    end,
    separator = function() return { type = "separator" } end,
    spacer = function(size) return { type = "spacer", size = size or 6 } end,
    label = function(text, muted, bold)
        return { type = "label", text = tostring(text), muted = muted and true or false, bold = bold and true or false }
    end,
    badge = function(text, color)
        return { type = "badge", text = tostring(text), color = color }
    end,
    progress = function(value, text)
        return { type = "progress", value = value or 0, text = text }
    end,
    button = function(action_id, label, icon, fill_width, tooltip)
        return { type = "button", action_id = action_id, label = label, icon = icon, fill_width = fill_width and true or false, tooltip = tooltip }
    end,
    checkbox = function(key, label, default, action_id)
        return { type = "checkbox", key = key, label = label, default = default and true or false, action_id = action_id }
    end,
    slider = function(key, label, min, max, default, suffix, action_id)
        return { type = "slider", key = key, label = label, min = min or 0, max = max or 1, default = default or 0, suffix = suffix, action_id = action_id }
    end,
    drag_float = function(key, label, default, speed, min, max, suffix, action_id)
        return { type = "drag_float", key = key, label = label, default = default or 0, speed = speed or 0.5, min = min, max = max, suffix = suffix, action_id = action_id }
    end,
    text_input = function(key, label, default, placeholder, action_id)
        return { type = "text_input", key = key, label = label, default = default or "", placeholder = placeholder, action_id = action_id }
    end,
    select = function(key, label, options, default, action_id)
        return { type = "select", key = key, label = label, options = options or {}, default = default or "", action_id = action_id }
    end,
    color = function(key, label, rgb, action_id)
        return { type = "color_picker", key = key, label = label, default_rgb = rgb or {255, 255, 255}, action_id = action_id }
    end
}
"#;

// 加载并执行 Lua 插件脚本中的 execute(req) 函数
pub fn execute_lua(entry_path: &Path, req: &PluginRequest) -> Result<PluginResponse, String> {
    let code = std::fs::read_to_string(entry_path)
        .map_err(|e| format!("读取 Lua 插件 '{}' 失败: {e}", entry_path.display()))?;
    let req_json = super::script_runner::build_script_request_json(req)?;

    let lua = Lua::new();
    lua.set_memory_limit(256 << 20).map_err(|e| e.to_string())?;
    let deadline = std::time::Instant::now() + super::process::ACTION_TIMEOUT;
    lua.set_hook(mlua::HookTriggers::new().every_nth_instruction(8192), move |_, _| {
        if std::time::Instant::now() >= deadline { return Err(mlua::Error::runtime("Lua 脚本执行超时")); }
        Ok(mlua::VmState::Continue)
    });

    // 注入轻量 seric 辅助库（seric.version / seric.array / seric.ui）
    let helper = lua
        .create_table()
        .map_err(|e| format!("初始化 Lua 辅助库失败: {e}"))?;
    helper
        .set("version", env!("CARGO_PKG_VERSION"))
        .map_err(|e| format!("设置 Lua 版本号失败: {e}"))?;
    let array_fn = lua
        .create_function(|lua, tbl: Option<Table>| {
            let t = match tbl {
                Some(t) => t,
                None => lua.create_table()?,
            };
            t.set_metatable(Some(lua.array_metatable()));
            Ok(t)
        })
        .map_err(|e| format!("注册 seric.array 失败: {e}"))?;
    helper
        .set("array", array_fn)
        .map_err(|e| format!("挂载 seric.array 失败: {e}"))?;
    lua.globals()
        .set("seric", helper)
        .map_err(|e| format!("注册 seric 全局表失败: {e}"))?;
    lua.load(LUA_UI_PRELUDE)
        .set_name("seric_ui_prelude.lua")
        .exec()
        .map_err(|e| format!("加载 seric.ui 辅助库失败: {e}"))?;

    lua.load(&code)
        .set_name(entry_path.to_string_lossy())
        .exec()
        .map_err(|e| format!("执行 Lua 脚本语法/初始化失败: {e}"))?;

    let exec_fn: Function = lua
        .globals()
        .get("execute")
        .map_err(|_| "Lua 插件脚本必须定义全局函数 `function execute(req)`".to_string())?;

    let lua_req = lua
        .to_value(&req_json)
        .map_err(|e| format!("向 Lua 转换骨架数据失败: {e}"))?;

    let lua_ret: LuaValue = exec_fn
        .call(lua_req)
        .map_err(|e| format!("Lua execute() 运行异常: {e}"))?;

    let out_val: Value = lua
        .from_value(lua_ret)
        .map_err(|e| format!("转换 Lua 返回值失败: {e}"))?;

    super::script_runner::parse_response(out_val)
}
