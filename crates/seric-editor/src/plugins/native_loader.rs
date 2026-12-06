// 原生 C ABI 动态库插件（.dll / .so / .dylib）加载与调用器

use libloading::{Library, Symbol};
use seric_plugin_api::{
    PluginManifest, PluginRequest, PluginResponse, SERIC_PLUGIN_API_VERSION,
};
use std::ffi::{CStr, CString, c_char};
use std::path::Path;

type ApiVersionFn = unsafe extern "C" fn() -> u32;
type ManifestFn = unsafe extern "C" fn() -> *mut c_char;
type ExecuteFn = unsafe extern "C" fn(*const c_char) -> *mut c_char;
type FreeStrFn = unsafe extern "C" fn(*mut c_char);

pub struct NativePlugin {
    lib: Library,
}

// 动态加载单个原生库并校验 ABI 版本，返回清单与句柄
pub fn load_native_plugin(path: &Path) -> Result<(PluginManifest, NativePlugin), String> {
    unsafe {
        let lib = Library::new(path)
            .map_err(|e| format!("加载动态库 {} 失败: {e}", path.display()))?;

        let api_fn: Symbol<'_, ApiVersionFn> = lib
            .get(b"seric_plugin_api_version")
            .map_err(|e| format!("{} 缺少 seric_plugin_api_version: {e}", path.display()))?;
        let ver = api_fn();
        if ver != SERIC_PLUGIN_API_VERSION {
            return Err(format!(
                "{} 插件 ABI 版本不匹配（期望 v{SERIC_PLUGIN_API_VERSION}，实际 v{ver}）",
                path.display()
            ));
        }

        let manifest_fn: Symbol<'_, ManifestFn> = lib
            .get(b"seric_plugin_manifest")
            .map_err(|e| format!("{} 缺少 seric_plugin_manifest: {e}", path.display()))?;
        let free_fn: Symbol<'_, FreeStrFn> = lib
            .get(b"seric_plugin_free_str")
            .map_err(|e| format!("{} 缺少 seric_plugin_free_str: {e}", path.display()))?;

        let _: Symbol<'_, ExecuteFn> = lib.get(b"seric_plugin_execute")
            .map_err(|e| format!("{} 缺少 seric_plugin_execute：{e}", path.display()))?;
        let ptr = manifest_fn();
        if ptr.is_null() {
            return Err(format!("{} 返回空清单指针", path.display()));
        }
        let text = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        free_fn(ptr);

        let manifest: PluginManifest = serde_json::from_str(&text)
            .map_err(|e| format!("解析 {} 清单 JSON 失败: {e}", path.display()))?;

        Ok((manifest, NativePlugin { lib }))
    }
}

// 调用原生插件执行指定动作
pub fn execute_native(plugin: &NativePlugin, req: &PluginRequest) -> Result<PluginResponse, String> {
    let req_json =
        serde_json::to_string(req).map_err(|e| format!("序列化插件请求失败: {e}"))?;
    let c_req =
        CString::new(req_json).map_err(|_| "请求 JSON 中包含非法空字节".to_string())?;

    unsafe {
        let exec_fn: Symbol<'_, ExecuteFn> = plugin
            .lib
            .get(b"seric_plugin_execute")
            .map_err(|e| format!("缺少 seric_plugin_execute: {e}"))?;
        let free_fn: Symbol<'_, FreeStrFn> = plugin
            .lib
            .get(b"seric_plugin_free_str")
            .map_err(|e| format!("缺少 seric_plugin_free_str: {e}"))?;

        let out_ptr = exec_fn(c_req.as_ptr());
        if out_ptr.is_null() {
            return Err("插件返回空结果指针".to_string());
        }
        let out_text = CStr::from_ptr(out_ptr).to_string_lossy().into_owned();
        free_fn(out_ptr);

        serde_json::from_str::<PluginResponse>(&out_text)
            .map_err(|e| format!("解析插件响应失败: {e}"))
    }
}
