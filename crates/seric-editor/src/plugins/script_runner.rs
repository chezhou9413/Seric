// JavaScript (Node / Bun / Deno) 与 Python 子进程 JSON 协议脚本插件执行器

use serde_json::{Value, json};
use seric_plugin_api::{PluginRequest, PluginResponse, PluginUiOp};
use std::path::Path;
use std::process::Command;


// 脚本语言解释器类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptLang {
    JavaScript,
    Python,
}

// 返回指定脚本语言的候选解释器及其运行前缀参数与版本探测参数
fn script_candidates(lang: ScriptLang) -> &'static [(&'static str, &'static [&'static str], &'static [&'static str])] {
    match lang {
        ScriptLang::JavaScript => &[
            ("node", &[], &["--version"]),
            ("bun", &["run"], &["--version"]),
            ("deno", &["run", "--allow-read"], &["--version"]),
        ],
        ScriptLang::Python => &[
            ("python", &[], &["--version"]),
            ("py", &["-3"], &["-3", "--version"]),
            ("python3", &[], &["--version"]),
        ],
    }
}

// 构造脚本插件共用的请求 JSON（JS / Python / Lua 共用）
pub(super) fn build_script_request_json(req: &PluginRequest) -> Result<Value, String> {
    let skel_val: Value = serde_json::from_str(&req.project_json)
        .map_err(|e| format!("解析当前工程 JSON 失败: {e}"))?;
    Ok(json!({
        "action_id": req.action_id,
        "locale": req.locale,
        "selected_bone": req.selected_bone,
        "current_time": req.current_time,
        "ui_state": req.ui_state,
        "ui_source": req.ui_source,
        "skeleton": skel_val,
    }))
}

// 探测当前系统可用的 JS / Python 解释器状态，用于偏好设置展示
pub fn detect_runtime_info(lang: ScriptLang) -> Option<String> {
    for &(bin, _, ver_args) in script_candidates(lang) {
        let mut cmd = Command::new(bin);
        cmd.args(ver_args);
        if let Ok((status, out, err)) = super::process::run(cmd, Vec::new(), std::time::Duration::from_secs(2)) && status.success() {
            let stdout = String::from_utf8_lossy(&out);
            let stderr = String::from_utf8_lossy(&err);
            let ver = stdout
                .lines()
                .next()
                .or_else(|| stderr.lines().next())
                .unwrap_or("")
                .trim()
                .to_string();
            return Some(format!("{bin} ({ver})"));
        }
    }
    None
}

// 通过 stdin/stdout JSON 协议执行 JS 或 Python 脚本插件（零弹窗、崩溃隔离、改完即生效）
pub fn execute_script(
    lang: ScriptLang,
    entry_path: &Path,
    plugin_dir: &Path,
    req: &PluginRequest,
) -> Result<PluginResponse, String> {
    let (bin, prefix_args) = resolve_interpreter(lang)?;
    let payload = build_script_request_json(req)?;
    let input_bytes =
        serde_json::to_vec(&payload).map_err(|e| format!("序列化脚本请求失败: {e}"))?;

    let mut cmd = Command::new(bin);
    cmd.args(prefix_args)
        .arg(std::path::absolute(entry_path).map_err(|e| format!("解析插件入口失败：{e}"))?)
        .current_dir(plugin_dir)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    let (status, stdout, stderr) = super::process::run(cmd, input_bytes, super::process::ACTION_TIMEOUT)?;
    let stderr_text = String::from_utf8_lossy(&stderr).trim().to_string();
    if !status.success() {
        return Err(if stderr_text.is_empty() {
            format!("脚本退出码非零 ({})", status)
        } else {
            format!("脚本运行出错: {stderr_text}")
        });
    }

    let stdout_text = String::from_utf8_lossy(&stdout).trim().to_string();
    let out_val: Value = serde_json::from_str(&stdout_text).map_err(|e| {
        format!("脚本输出不是有效 JSON: {e}（原始输出: {}）", truncate(&stdout_text, 160))
    })?;

    parse_response(out_val)
}

//脚本语言共用响应协议，错误字段和无效的界面操作会带出具体原因。
pub(super) fn parse_response(value: Value) -> Result<PluginResponse, String> {
    #[derive(serde::Deserialize)]
    struct Reply {
        ok: Option<bool>,
        message: Option<String>,
        skeleton: Option<Value>,
        updated_project_json: Option<String>,
        #[serde(default)]
        ui_ops: Vec<PluginUiOp>,
    }
    if !value.is_object() { return Err("插件必须返回 JSON 对象".into()); }
    let reply: Reply = serde_json::from_value(value).map_err(|e| format!("插件响应字段无效：{e}"))?;
    if reply.ok.is_none() && reply.message.is_none() && reply.skeleton.is_none() && reply.updated_project_json.is_none() && reply.ui_ops.is_empty() {
        return Err("插件响应没有结果或操作".into());
    }
    let project = match reply.skeleton {
        Some(v) if v.is_object() => Some(serde_json::to_string(&v).map_err(|e| e.to_string())?),
        Some(_) => return Err("插件返回的 skeleton 必须是对象".into()),
        None => reply.updated_project_json,
    };
    Ok(PluginResponse { ok: reply.ok.unwrap_or(true), message: reply.message.unwrap_or_else(|| "插件执行完成".into()), updated_project_json: project, ui_ops: reply.ui_ops })
}

fn resolve_interpreter(lang: ScriptLang) -> Result<(&'static str, &'static [&'static str]), String> {
    for &(bin, run_args, ver_args) in script_candidates(lang) {
        let mut cmd = Command::new(bin);
        cmd.args(ver_args);
        if super::process::run(cmd, Vec::new(), std::time::Duration::from_secs(2)).is_ok_and(|(s, _, _)| s.success()) {
            return Ok((bin, run_args));
        }
    }
    Err(match lang {
        ScriptLang::JavaScript => "未检测到 Node.js / Bun / Deno，请先安装并加入 PATH".to_string(),
        ScriptLang::Python => "未检测到 Python 3，请先安装并加入 PATH".to_string(),
    })
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push_str("...");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    //插件返回畸形界面操作时拒绝整次操作，正常的只读响应可以接收。
    #[test]
    fn rejects_malformed_output_before_applying_edits() {
        assert!(parse_response(json!({"ok":true,"ui_ops":[{"op":"unknown-op"}]})).is_err());
        assert!(parse_response(json!({"skeleton":42})).is_err());
        assert!(parse_response(json!([])).is_err());
        let valid = parse_response(json!({"ok":true,"message":"done"})).unwrap();
        assert_eq!(valid.message,"done");
        assert!(valid.updated_project_json.is_none());
    }
}
