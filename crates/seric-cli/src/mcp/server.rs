// 标准 MCP (Model Context Protocol) JSON-RPC 2.0 stdio 服务器入口

use super::call_tool;
use super::schema::list_tools_schema;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

// 启动基于标准输入输出的 MCP 服务器循环（纯 JSON-RPC 2.0 换行分隔协议）
pub fn run_stdio_mcp_server() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let line = line_res.map_err(|e| format!("读取 stdin 失败: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                write_json(
                    &mut out,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": { "code": -32700, "message": format!("JSON 解析失败: {e}") }
                    }),
                )?;
                continue;
            }
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        // 通知类消息（无 id）不回写响应
        let Some(req_id) = id else {
            continue;
        };

        let response = match method {
            "initialize" => {
                let proto = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("2024-11-05");
                json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "protocolVersion": proto,
                        "capabilities": {
                            "tools": { "listChanged": false }
                        },
                        "serverInfo": {
                            "name": "seric-mcp",
                            "version": env!("CARGO_PKG_VERSION")
                        }
                    }
                })
            }
            "ping" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {}
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "tools": list_tools_schema()
                }
            }),
            "tools/call" => handle_tool_call(req_id, &params),
            other => json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {
                    "code": -32601,
                    "message": format!("不支持的方法: {other}")
                }
            }),
        };

        write_json(&mut out, &response)?;
    }

    Ok(())
}

fn handle_tool_call(req_id: Value, params: &Value) -> Value {
    let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match call_tool(tool_name, &args) {
        Ok(data) => {
            let text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| data.to_string());
            json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "content": [{ "type": "text", "text": text }],
                    "isError": false
                }
            })
        }
        Err(err) => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "content": [{ "type": "text", "text": format!("错误: {err}") }],
                "isError": true
            }
        }),
    }
}

fn write_json(out: &mut impl Write, val: &Value) -> Result<(), String> {
    serde_json::to_writer(&mut *out, val).map_err(|e| format!("序列化 MCP 响应失败: {e}"))?;
    out.write_all(b"\n").map_err(|e| format!("写入 stdout 失败: {e}"))?;
    out.flush().map_err(|e| format!("刷新 stdout 失败: {e}"))
}
