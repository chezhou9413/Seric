// 自定义工作区页面布局配置（支持顶部多页面自由组合与 Blender 风格可拆分/合并区域树）

use crate::config::dock::{DockNode, DockPreset, EditorAreaKind};
use serde::{Deserialize, Serialize};

// 工作区基础编辑模式：装配修改默认姿态，动画编辑关键帧
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditorMode {
    Setup,
    Animate,
}

// 单个自定义页面的面板显隐、默认模式与可定制区域停靠树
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
    // 自定义停靠分栏树（为空时自动由上面的面板开关生成默认树）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock_layout: Option<DockNode>,
}

//工程可携带的布局只包含页面及其停靠树。
#[derive(Serialize)]
pub(crate) struct WorkspaceLayout {
    active_page: usize,
    pages: Vec<WorkspacePage>,
}

impl super::settings::EditorConfig {
    //为另存或后台导出建立与全局偏好独立的布局快照。
    pub(crate) fn workspace_layout(&self) -> WorkspaceLayout {
        WorkspaceLayout { active_page: self.active_page, pages: self.pages.clone() }
    }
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
                dock_layout: Some(DockNode::from_preset(DockPreset::ClassicRight, false)),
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
                dock_layout: Some(DockNode::from_preset(DockPreset::ClassicRight, true)),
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
                dock_layout: Some(DockNode::from_flags(true, false, true, true)),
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
                dock_layout: Some(DockNode::from_flags(false, false, true, false)),
            },
        ]
    }

    // 确保页面具备有效的停靠布局树并返回可变引用
    pub fn ensure_dock_layout(&mut self) -> &mut DockNode {
        if self.dock_layout.is_none() {
            self.dock_layout = Some(DockNode::from_flags(
                self.show_outliner,
                self.show_properties,
                self.show_timeline,
                self.show_plugins,
            ));
        }
        self.dock_layout.as_mut().unwrap()
    }

    // 按预设重排当前页面停靠布局并同步面板开关标志
    pub fn apply_dock_preset(&mut self, preset: DockPreset) {
        let include_tl = self.show_timeline || self.mode == EditorMode::Animate;
        self.dock_layout = Some(DockNode::from_preset(preset, include_tl));
        self.sync_flags_from_dock();
    }

    // 将停靠树内实际存在的区域同步回传统显隐布尔位（供菜单与教程查询）
    pub fn sync_flags_from_dock(&mut self) {
        let Some(root) = &self.dock_layout else {
            return;
        };
        self.show_outliner = root.contains_kind(EditorAreaKind::Outliner);
        self.show_properties = root.contains_kind(EditorAreaKind::Properties);
        self.show_timeline = root.contains_kind(EditorAreaKind::Timeline);
        self.show_plugins = root.contains_kind(EditorAreaKind::Plugins);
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
            dock_layout: Some(DockNode::from_preset(DockPreset::ClassicRight, true)),
        }
    }
}
