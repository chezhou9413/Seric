//在编辑器进程外调用第三方动态库。
#[path = "../plugins/native_loader.rs"]
mod native_loader;
#[path = "../app/updater_crypto.rs"]
pub mod updater_crypto;

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

//用记录分隔符区分宿主回复和插件写入标准输出的日志。
fn reply(value: &impl serde::Serialize) -> Result<(), String> {
    let mut output = io::stdout().lock();
    output.write_all(&[0x1e]).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut output, value).map_err(|e| e.to_string())?;
    writeln!(output).map_err(|e| e.to_string())
}

//路径以系统原始编码传递，请求和回复都是 UTF-8 JSON。
fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().ok_or("缺少原生插件操作")?;
    let path = PathBuf::from(args.next().ok_or("缺少动态库路径")?);
    let digest = args.next().ok_or("缺少已确认的插件指纹")?;
    if digest != std::ffi::OsStr::new(&updater_crypto::sha256_file(&path)?) {
        return Err("插件内容已改变，请重新确认来源".into());
    }
    let (manifest, plugin) = native_loader::load_native_plugin(&path)?;
    if mode == "manifest" {
        return reply(&manifest);
    }
    if mode != "execute" {
        return Err("未知的原生插件操作".into());
    }
    let request = serde_json::from_reader(io::stdin().lock())
        .map_err(|e| format!("解析插件请求失败：{e}"))?;
    reply(&native_loader::execute_native(&plugin, &request)?)
}

//将宿主错误写到诊断管道，由编辑器显示。
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
