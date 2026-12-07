// 内置 MCP 模块统一入口（协议循环、Schema 清单与项目/管线两类工具路由）

pub mod pipeline_ops;
pub mod project_ops;
mod project_file;
pub mod schema;
pub mod server;

use serde_json::Value;

pub use pipeline_ops::resolve_anim_index;
pub(crate) use project_file::load_project_with_paths;
pub use project_ops::inspect_skeleton_json;
pub use server::run_stdio_mcp_server;

// 分发并执行单个 MCP 工具
pub fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "seric_list_projects" => project_ops::tool_list_projects(args),
        "seric_inspect_project" => project_ops::tool_inspect_project(args),
        "seric_create_project" => project_ops::tool_create_project(args),
        "seric_edit_bone" => project_ops::tool_edit_bone(args),
        "seric_edit_animation" => project_ops::tool_edit_animation(args),
        "seric_add_constraint" => project_ops::tool_add_constraint(args),
        "seric_import_spine" => pipeline_ops::tool_import_spine(args),
        "seric_import_live2d" => pipeline_ops::tool_import_live2d(args),
        "seric_export_spine" => pipeline_ops::tool_export_spine(args),
        "seric_import_dragonbones" => pipeline_ops::tool_import_dragonbones(args),
        "seric_import_psd" => pipeline_ops::tool_import_psd(args),
        "seric_pack_atlas" => pipeline_ops::tool_pack_atlas(args),
        "seric_compile_srb" => pipeline_ops::tool_compile_srb(args),
        "seric_render_frame" => pipeline_ops::tool_render_frame(args),
        "seric_export_media" => pipeline_ops::tool_export_media(args),
        other => Err(format!("未知 MCP 工具: '{other}'")),
    }
}

pub(crate) fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("缺少必填字符串参数 '{key}'"))
}

pub(crate) fn opt_f32(args: &Value, key: &str) -> Option<f32> {
    args.get(key).and_then(Value::as_f64).map(|v| v as f32)
}
