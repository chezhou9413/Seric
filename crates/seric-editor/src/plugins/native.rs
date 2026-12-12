//原生插件的清单和动作都在独立宿主内调用。
use super::process::{self, ACTION_TIMEOUT};
use serde::de::DeserializeOwned;
use seric_plugin_api::{PluginManifest, PluginRequest, PluginResponse};
use std::path::Path;
use std::process::Command;

//通过宿主返回的一行记录获取结果，插件自己的标准输出可以继续用于日志。
fn call<T: DeserializeOwned>(path: &Path, digest: &str, operation: &str, input: Vec<u8>) -> Result<T, String> {
    let executable = std::env::current_exe()
        .map_err(|e| format!("定位插件宿主失败：{e}"))?
        .with_file_name(format!("seric-plugin-host{}", std::env::consts::EXE_SUFFIX));
    let mut cmd = Command::new(&executable);
    cmd.arg(operation).arg(path).arg(digest);
    let (status, output, errors) = process::run(cmd, input, ACTION_TIMEOUT)
        .map_err(|e| format!("插件 {}：{e}", path.display()))?;
    if !status.success() {
        return Err(format!(
            "插件 {} 退出（{status}）：{}",
            path.display(),
            String::from_utf8_lossy(&errors).trim()
        ));
    }
    let start = output
        .iter()
        .rposition(|&b| b == 0x1e)
        .ok_or_else(|| format!("插件 {} 缺少宿主响应", path.display()))?;
    let record = output[start + 1..]
        .split(|&c| c == b'\n')
        .next()
        .unwrap_or_default();
    serde_json::from_slice(record)
        .map_err(|e| format!("解析插件 {} 的宿主响应失败：{e}", path.display()))
}

//获取插件信息，在加载阶段同样隔离不兼容的动态库。
pub(super) fn manifest(path: &Path, digest: &str) -> Result<PluginManifest, String> {
    call(path, digest, "manifest", Vec::new())
}

//工作线程持有请求快照，等候独立宿主完成或超时退出。
pub(super) fn execute(path: &Path, digest: &str, request: &PluginRequest) -> Result<PluginResponse, String> {
    let input = serde_json::to_vec(request).map_err(|e| format!("序列化插件请求失败：{e}"))?;
    call(path, digest, "execute", input)
}
