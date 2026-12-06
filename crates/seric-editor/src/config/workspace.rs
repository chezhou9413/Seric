// 自定义工作区页面布局配置（支持顶部多页面自由组合与持久化面板显隐）

use serde::{Deserialize, Serialize};

// 工作区基础编辑模式：装配修改默认姿态，动画编辑关键帧
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditorMode {
    Setup,
    Animate,
}

// 单个自定义页面的面板显隐与默认模式配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspacePage {
    pub name: String,
    pub mode: EditorMode,
    pub show_outliner: bool,
    pub show_properties: bool,
    pub show_timeline: bool,
    pub show_toolbar: bool,
    pub show_plugins: bool,
    pub show_bones: bool,
    pub show_grid: bool,
    #[serde(default)]
    pub show_onion_skin: bool,
}

impl WorkspacePage {
    // 默认的商业级多页面预设
    pub fn default_pages() -> Vec<Self> {
        vec![
            Self {
                name: "装配 Setup".to_string(),
                mode: EditorMode::Setup,
                show_outliner: true,
                show_properties: true,
                show_timeline: false,
                show_toolbar: true,
                show_plugins: false,
                show_bones: true,
                show_grid: true,
                show_onion_skin: false,
            },
            Self {
                name: "动画 Animate".to_string(),
                mode: EditorMode::Animate,
                show_outliner: true,
                show_properties: true,
                show_timeline: true,
                show_toolbar: true,
                show_plugins: false,
                show_bones: true,
                show_grid: true,
                show_onion_skin: false,
            },
            Self {
                name: "插件工作台".to_string(),
                mode: EditorMode::Animate,
                show_outliner: true,
                show_properties: false,
                show_timeline: true,
                show_toolbar: true,
                show_plugins: true,
                show_bones: true,
                show_grid: true,
                show_onion_skin: false,
            },
            Self {
                name: "纯净预览".to_string(),
                mode: EditorMode::Animate,
                show_outliner: false,
                show_properties: false,
                show_timeline: true,
                show_toolbar: false,
                show_plugins: false,
                show_bones: false,
                show_grid: false,
                show_onion_skin: false,
            },
        ]
    }

    //避开删除或排序后仍在使用的页面名称。
    pub fn next_custom(pages: &[Self]) -> Self {
        let mut number = pages.len() + 1;
        while pages.iter().any(|p| p.name == format!("自定义页面 {number}")) {
            number += 1;
        }
        Self::new_custom(number)
    }

    // 创建空白自定义页面
    pub fn new_custom(index: usize) -> Self {
        Self {
            name: format!("自定义页面 {index}"),
            mode: EditorMode::Animate,
            show_outliner: true,
            show_properties: true,
            show_timeline: true,
            show_toolbar: true,
            show_plugins: false,
            show_bones: true,
            show_grid: true,
            show_onion_skin: false,
        }
    }
}
