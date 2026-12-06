// 丝线跨语言插件 UI 声明式协议（统一支持 Rust DLL / JavaScript / Python / 内置 Lua 5.4）

use serde::{Deserialize, Serialize};
use serde_json::Value;

// 插件 UI 面板在编辑器中的挂载位置
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginUiMount {
    // 独立可拖动悬浮工具窗口
    FloatingWindow,
    // 左侧「插件面板」中该插件卡片下方
    PluginPanel,
    // 右侧「属性 → 骨骼编辑」底部追加区
    PropertiesBone,
    // 右侧「属性 → 图像与网格」底部追加区
    PropertiesSlot,
    // 右侧「属性 → IK 约束」底部追加区
    PropertiesIk,
    // 右侧「属性 → 物理编辑」底部追加区
    PropertiesPhysics,
    // 中央 2D 视口右下角轻量化悬浮 HUD
    ViewportHud,
    // 顶部「插件」菜单快捷入口
    TopbarMenu,
}

fn default_true() -> bool {
    true
}

fn default_spacer() -> f32 {
    6.0
}

// 单个可组合插件 UI 控件节点（支持任意嵌套排版与双向状态同步）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PluginUiNode {
    Row {
        #[serde(default)]
        spacing: Option<f32>,
        #[serde(default)]
        children: Vec<PluginUiNode>,
    },
    Column {
        #[serde(default)]
        spacing: Option<f32>,
        #[serde(default)]
        children: Vec<PluginUiNode>,
    },
    Section {
        title: String,
        #[serde(default = "default_true")]
        default_open: bool,
        #[serde(default)]
        children: Vec<PluginUiNode>,
    },
    Separator,
    Spacer {
        #[serde(default = "default_spacer")]
        size: f32,
    },
    Label {
        text: String,
        #[serde(default)]
        muted: bool,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        size: Option<f32>,
        #[serde(default)]
        color: Option<[u8; 3]>,
    },
    Badge {
        text: String,
        #[serde(default)]
        color: Option<[u8; 3]>,
    },
    Progress {
        value: f32,
        #[serde(default)]
        text: Option<String>,
    },
    Button {
        action_id: String,
        label: String,
        #[serde(default)]
        icon: Option<String>,
        #[serde(default)]
        accent: Option<[u8; 3]>,
        #[serde(default)]
        tooltip: Option<String>,
        #[serde(default)]
        fill_width: bool,
    },
    Checkbox {
        key: String,
        label: String,
        #[serde(default)]
        default: bool,
        #[serde(default)]
        action_id: Option<String>,
    },
    Slider {
        key: String,
        label: String,
        min: f32,
        max: f32,
        #[serde(default)]
        default: f32,
        #[serde(default)]
        suffix: Option<String>,
        #[serde(default)]
        action_id: Option<String>,
    },
    DragFloat {
        key: String,
        label: String,
        #[serde(default)]
        min: Option<f32>,
        #[serde(default)]
        max: Option<f32>,
        #[serde(default)]
        speed: Option<f32>,
        #[serde(default)]
        default: f32,
        #[serde(default)]
        suffix: Option<String>,
        #[serde(default)]
        action_id: Option<String>,
    },
    TextInput {
        key: String,
        label: String,
        #[serde(default)]
        placeholder: Option<String>,
        #[serde(default)]
        default: String,
        #[serde(default)]
        action_id: Option<String>,
    },
    Select {
        key: String,
        label: String,
        #[serde(default)]
        options: Vec<String>,
        #[serde(default)]
        default: String,
        #[serde(default)]
        action_id: Option<String>,
    },
    ColorPicker {
        key: String,
        label: String,
        #[serde(default)]
        default_rgb: [u8; 3],
        #[serde(default)]
        action_id: Option<String>,
    },
}

impl PluginUiNode {
    pub fn label(text: impl Into<String>) -> Self {
        Self::Label {
            text: text.into(),
            muted: false,
            bold: false,
            size: None,
            color: None,
        }
    }

    pub fn muted_label(text: impl Into<String>) -> Self {
        Self::Label {
            text: text.into(),
            muted: true,
            bold: false,
            size: Some(11.0),
            color: None,
        }
    }

    pub fn button(action_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Button {
            action_id: action_id.into(),
            label: label.into(),
            icon: None,
            accent: None,
            tooltip: None,
            fill_width: false,
        }
    }

    pub fn icon_button(
        action_id: impl Into<String>,
        label: impl Into<String>,
        icon: impl Into<String>,
    ) -> Self {
        Self::Button {
            action_id: action_id.into(),
            label: label.into(),
            icon: Some(icon.into()),
            accent: None,
            tooltip: None,
            fill_width: false,
        }
    }

    pub fn slider(
        key: impl Into<String>,
        label: impl Into<String>,
        min: f32,
        max: f32,
        default: f32,
    ) -> Self {
        Self::Slider {
            key: key.into(),
            label: label.into(),
            min,
            max,
            default,
            suffix: None,
            action_id: None,
        }
    }

    pub fn checkbox(key: impl Into<String>, label: impl Into<String>, default: bool) -> Self {
        Self::Checkbox {
            key: key.into(),
            label: label.into(),
            default,
            action_id: None,
        }
    }

    pub fn row(children: Vec<PluginUiNode>) -> Self {
        Self::Row { spacing: None, children }
    }
}

// 单个插件注册的窗口或面板描述符
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginUiPanel {
    pub id: String,
    pub title: String,
    pub mount: PluginUiMount,
    #[serde(default = "default_true")]
    pub open: bool,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub widgets: Vec<PluginUiNode>,
}

// 插件在执行响应中返回的动态 UI 操作指令
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PluginUiOp {
    // 创建或覆盖指定 ID 的窗口或追加面板
    UpsertPanel { panel: PluginUiPanel },
    // 向已有插件面板末尾追加一批控件
    AppendWidgets { panel_id: String, widgets: Vec<PluginUiNode> },
    // 移除指定面板或窗口
    RemovePanel { panel_id: String },
    // 控制指定窗口的打开或关闭状态
    SetOpen { panel_id: String, open: bool },
    // 从插件逻辑反向设置界面控件的当前值
    SetValue { key: String, value: Value },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_ui_protocol_roundtrip() {
        let panel = PluginUiPanel {
            id: "demo_win".to_string(),
            title: "Demo Tool".to_string(),
            mount: PluginUiMount::FloatingWindow,
            open: true,
            width: Some(320.0),
            height: Some(240.0),
            widgets: vec![
                PluginUiNode::label("Hello"),
                PluginUiNode::slider("angle", "Angle", -180.0, 180.0, 15.0),
                PluginUiNode::row(vec![
                    PluginUiNode::icon_button("apply", "Apply", "check"),
                    PluginUiNode::checkbox("mirror", "Mirror", true),
                ]),
            ],
        };
        let op = PluginUiOp::UpsertPanel { panel };
        let json = serde_json::to_string(&op).unwrap();
        let parsed: PluginUiOp = serde_json::from_str(&json).unwrap();
        match parsed {
            PluginUiOp::UpsertPanel { panel } => {
                assert_eq!(panel.id, "demo_win");
                assert_eq!(panel.mount, PluginUiMount::FloatingWindow);
                assert_eq!(panel.widgets.len(), 3);
            }
            _ => panic!("unexpected op variant"),
        }
    }
}
