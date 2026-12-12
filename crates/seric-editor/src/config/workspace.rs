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
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct WorkspaceLayout {
    active_page: usize,
    pages: Vec<WorkspacePage>,
}

impl WorkspaceLayout {
    //只接受含有可选页面的布局。
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, String> {
        let layout: Self = serde_json::from_slice(bytes).map_err(|e| format!("无法读取工程布局：{e}"))?;
        if layout.active_page >= layout.pages.len() {
            return Err("工程布局中的当前页面无效".into());
        }
        Ok(layout)
    }
}

impl super::settings::EditorConfig {
    //交换布局，便于返回本机工作区。
    pub(crate) fn swap_workspace(&mut self, layout: &mut WorkspaceLayout) {
        std::mem::swap(&mut self.pages, &mut layout.pages);
        std::mem::swap(&mut self.active_page, &mut layout.active_page);
    }

    //为另存或后台导出建立与全局偏好独立的布局快照。
    pub(crate) fn workspace_layout(&self) -> WorkspaceLayout {
        WorkspaceLayout { active_page: self.active_page, pages: self.pages.clone() }
    }
}

impl WorkspacePage {
    // 默认编辑器布局配置
    pub fn default_pages() -> Vec<Self> {
        vec![Self {
            name: "默认布局".to_string(),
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
        }]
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

    // 按当前是否处于动画模式应用排版预设，并同步辅助线与工具栏显隐
    pub fn apply_dock_preset_for_mode(&mut self, preset: DockPreset, is_animate: bool) {
        match preset {
            DockPreset::CleanPreview => {
                self.dock_layout = Some(DockNode::from_preset(DockPreset::CleanPreview, true));
                self.show_toolbar = false;
                self.show_bones = false;
                self.show_grid = false;
            }
            DockPreset::PluginWorkbench => {
                self.dock_layout = Some(DockNode::from_preset(
                    DockPreset::PluginWorkbench,
                    is_animate,
                ));
                self.show_toolbar = true;
                self.show_bones = true;
                self.show_grid = true;
            }
            _ => {
                self.dock_layout = Some(DockNode::from_preset(preset, is_animate));
                self.show_toolbar = true;
                self.show_bones = true;
                self.show_grid = true;
            }
        }
        self.sync_flags_from_dock();
    }

    // 按页面既有时间轴状态重排当前页面停靠布局
    pub fn apply_dock_preset(&mut self, preset: DockPreset) {
        let include_tl = self.show_timeline || self.mode == EditorMode::Animate;
        self.apply_dock_preset_for_mode(preset, include_tl);
    }

    // 判断当前是否处于纯净预览状态（隐藏全部侧栏与视口辅助线）
    pub fn is_clean_preview(&self) -> bool {
        !self.show_outliner
            && !self.show_properties
            && !self.show_plugins
            && !self.show_toolbar
            && !self.show_bones
            && !self.show_grid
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
}
