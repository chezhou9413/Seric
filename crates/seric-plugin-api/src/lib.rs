// 丝线 Seric 稳定插件 SDK（面向第三方开发者的公开协议、UI 扩展 API 与安全导出宏）

pub mod tutorial;
pub mod ui;

use serde::{Deserialize, Serialize};
pub use serde_json;
use std::ffi::{CStr, CString, c_char};
pub use tutorial::{
    SandboxPreset, TutorialChapter, TutorialDemo, TutorialDifficulty, TutorialGoal,
    TutorialPackFile, TutorialStep,
};
pub use ui::{PluginUiMount, PluginUiNode, PluginUiOp, PluginUiPanel};

// 插件 ABI 主版本号，宿主与插件不匹配时拒绝加载以避免内存不兼容
pub const SERIC_PLUGIN_API_VERSION: u32 = 1;

// 插件注册到编辑器的单个可执行动作
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginAction {
    pub id: String,
    pub label_zh: String,
    pub label_en: String,
    pub description: String,
}

// 插件元信息清单
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub actions: Vec<PluginAction>,
    // 插件加载时自动注册到编辑器的静态 UI 面板或悬浮窗
    #[serde(default)]
    pub ui_panels: Vec<PluginUiPanel>,
    // 插件自带的交互式教学章节（自动合并到编辑器教程中心，支持沙箱演练）
    #[serde(default)]
    pub tutorials: Vec<TutorialChapter>,
}

// 宿主传给插件的执行上下文
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginRequest {
    pub action_id: String,
    pub locale: String,
    pub selected_bone: usize,
    pub current_time: f32,
    // 当前完整 .seric 工程 JSON 字符串
    pub project_json: String,
    // 当前插件全部 UI 控件的持久化状态值（key -> JSON 值）
    #[serde(default)]
    pub ui_state: serde_json::Map<String, serde_json::Value>,
    // 触发本次回调的 UI 面板或控件来源 ID
    #[serde(default)]
    pub ui_source: Option<String>,
}

// 插件执行后返回给宿主的结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginResponse {
    pub ok: bool,
    pub message: String,
    // 若插件修改了工程结构，返回更新后的 .seric JSON，宿主自动校验并纳入撤销栈
    pub updated_project_json: Option<String>,
    // 动态创建/更新/追加/关闭插件 UI 窗口或控件的操作指令列表
    #[serde(default)]
    pub ui_ops: Vec<PluginUiOp>,
}

impl PluginResponse {
    // 构造只读提示结果（不改动工程数据）
    pub fn info(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
            updated_project_json: None,
            ui_ops: Vec::new(),
        }
    }

    // 构造修改工程后的成功结果
    pub fn updated(message: impl Into<String>, updated_project_json: String) -> Self {
        Self {
            ok: true,
            message: message.into(),
            updated_project_json: Some(updated_project_json),
            ui_ops: Vec::new(),
        }
    }

    // 构造失败结果
    pub fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
            updated_project_json: None,
            ui_ops: Vec::new(),
        }
    }

    // 链式附加一条或多条动态 UI 操作指令
    pub fn with_ui_ops(mut self, ops: Vec<PluginUiOp>) -> Self {
        self.ui_ops = ops;
        self
    }
}

// 第三方 Rust 插件需实现的安全 trait
pub trait SericPlugin: Default + Send + Sync + 'static {
    fn manifest(&self) -> PluginManifest;
    fn execute(&self, req: &PluginRequest) -> PluginResponse;
}

// 将 Rust 字符串转换为由插件分配的 C 字符串指针（由宿主调用 seric_plugin_free_str 释放）
pub fn into_c_string_ptr(text: String) -> *mut c_char {
    let clean = text.replace('\0', " ");
    CString::new(clean)
        .unwrap_or_else(|_| CString::new("{\"ok\":false,\"message\":\"UTF-8 编码错误\"}").unwrap())
        .into_raw()
}

// 安全读取宿主传入的 C 字符串
pub unsafe fn from_c_str(ptr: *const c_char) -> Result<String, String> {
    if ptr.is_null() {
        return Err("插件收到空输入指针".to_string());
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(str::to_owned)
        .map_err(|e| format!("无效 UTF-8 参数: {e}"))
}

// 释放由插件通过 into_c_string_ptr 分配的字符串
pub unsafe fn free_c_string_ptr(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

// 一行导出标准 Seric 动态库插件所需的全部 C ABI 符号（用户无需手写 unsafe）
#[macro_export]
macro_rules! export_seric_plugin {
    ($plugin_ty:ty) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn seric_plugin_api_version() -> u32 {
            $crate::SERIC_PLUGIN_API_VERSION
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn seric_plugin_manifest() -> *mut std::ffi::c_char {
            let plugin = <$plugin_ty as Default>::default();
            let manifest = <$plugin_ty as $crate::SericPlugin>::manifest(&plugin);
            let json = $crate::serde_json::to_string(&manifest).unwrap_or_else(|_| "{}".to_string());
            $crate::into_c_string_ptr(json)
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn seric_plugin_execute(
            req_json: *const std::ffi::c_char,
        ) -> *mut std::ffi::c_char {
            let resp = match unsafe { $crate::from_c_str(req_json) } {
                Ok(text) => match $crate::serde_json::from_str::<$crate::PluginRequest>(&text) {
                    Ok(req) => {
                        let plugin = <$plugin_ty as Default>::default();
                        <$plugin_ty as $crate::SericPlugin>::execute(&plugin, &req)
                    }
                    Err(e) => $crate::PluginResponse::err(format!("解析插件请求失败: {e}")),
                },
                Err(e) => $crate::PluginResponse::err(e),
            };
            let out = $crate::serde_json::to_string(&resp).unwrap_or_else(|_| {
                "{\"ok\":false,\"message\":\"序列化插件结果失败\",\"updated_project_json\":null}"
                    .to_string()
            });
            $crate::into_c_string_ptr(out)
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn seric_plugin_free_str(ptr: *mut std::ffi::c_char) {
            unsafe {
                $crate::free_c_string_ptr(ptr);
            }
        }
    };
}
