// Blender 风格递归分栏与页签合并停靠树模型（支持自由拆分、合并、拖拽停靠与预设切换）

use crate::config::i18n::Language;
use serde::{Deserialize, Serialize};

// 可自由停靠、拆分或合并的编辑器区域类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EditorAreaKind {
    Viewport,
    Outliner,
    Properties,
    Constraints,
    Timeline,
    CurveEditor,
    Plugins,
}

impl EditorAreaKind {
    pub const ALL: [Self; 7] = [
        Self::Viewport,
        Self::Outliner,
        Self::Properties,
        Self::Constraints,
        Self::Timeline,
        Self::CurveEditor,
        Self::Plugins,
    ];

    // 返回区域在面板标题栏和菜单中的显示名称
    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Viewport => lang.text("2D 视口", "Viewport"),
            Self::Outliner => lang.text("层级树", "Outliner"),
            Self::Properties => lang.text("属性", "Properties"),
            Self::Constraints => lang.text("约束", "Constraints"),
            Self::Timeline => lang.text("时间轴", "Timeline"),
            Self::CurveEditor => lang.text("曲线", "Curves"),
            Self::Plugins => lang.text("插件", "Plugins"),
        }
    }
}

// 分栏方向：Horizontal 为左右并列，Vertical 为上下堆叠
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

// 拖拽页签停靠落点：Center 合并为同区页签，其余四向拆分新区域
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockDropZone {
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

// 内置 Blender 风格布局预设
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockPreset {
    ClassicRight,
    LeftOutlinerRightProps,
    MergedRightTabs,
    RiggingSplitConstraints,
    AnimationDualTrack,
    PluginWorkbench,
    CleanPreview,
}

impl DockPreset {
    pub const ALL: [Self; 5] = [
        Self::ClassicRight,
        Self::LeftOutlinerRightProps,
        Self::MergedRightTabs,
        Self::RiggingSplitConstraints,
        Self::AnimationDualTrack,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::ClassicRight => lang.text("经典右侧（层级树 / 属性上下分栏）", "Classic Right (Outliner / Props)"),
            Self::LeftOutlinerRightProps => lang.text("左右分离（左层级树 · 中视口 · 右属性）", "Left Outliner · Right Props"),
            Self::MergedRightTabs => lang.text("页签合一（层级树 + 属性 + 约束合并）", "Merged Tabs (Outliner + Props + Rig)"),
            Self::RiggingSplitConstraints => lang.text("绑定三栏（左层级树 · 右属性与约束分开）", "Rigging 3-Col (Split Constraints)"),
            Self::AnimationDualTrack => lang.text("动画双轨（底部时间轴 + 曲线并排）", "Animation Dual (Timeline | Curves)"),
            Self::PluginWorkbench => lang.text("插件工作台（左插件栏 · 中视口 · 右层级树）", "Plugin Workbench (Plugins · Viewport · Outliner)"),
            Self::CleanPreview => lang.text("纯净预览（仅视口与时间轴）", "Clean Preview (Viewport & Timeline)"),
        }
    }
}

// 递归二叉区域布局树
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DockNode {
    Pane {
        id: u32,
        tabs: Vec<EditorAreaKind>,
        #[serde(default)]
        active: usize,
    },
    Split {
        id: u32,
        axis: SplitAxis,
        fraction: f32,
        first: Box<DockNode>,
        second: Box<DockNode>,
    },
}

impl DockNode {
    // 构造单页签叶节点
    pub fn pane(id: u32, kind: EditorAreaKind) -> Self {
        Self::Pane {
            id,
            tabs: vec![kind],
            active: 0,
        }
    }

    // 构造多页签合并叶节点
    pub fn tabbed_pane(id: u32, tabs: Vec<EditorAreaKind>, active: usize) -> Self {
        let act = if tabs.is_empty() { 0 } else { active.min(tabs.len() - 1) };
        Self::Pane { id, tabs, active: act }
    }

    // 构造分栏节点
    pub fn split(id: u32, axis: SplitAxis, fraction: f32, first: Self, second: Self) -> Self {
        Self::Split {
            id,
            axis,
            fraction: fraction.clamp(0.12, 0.88),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    // 由显隐标志组装默认停靠树（用于初始化各工作区页面）
    pub fn from_flags(
        show_outliner: bool,
        show_properties: bool,
        show_timeline: bool,
        show_plugins: bool,
    ) -> Self {
        let mut center = Self::pane(1, EditorAreaKind::Viewport);
        if show_plugins {
            center = Self::split(2, SplitAxis::Horizontal, 0.20, Self::pane(3, EditorAreaKind::Plugins), center);
        }
        let right = match (show_outliner, show_properties) {
            (true, true) => Some(Self::split(
                4,
                SplitAxis::Vertical,
                0.42,
                Self::pane(5, EditorAreaKind::Outliner),
                Self::pane(6, EditorAreaKind::Properties),
            )),
            (true, false) => Some(Self::pane(5, EditorAreaKind::Outliner)),
            (false, true) => Some(Self::pane(6, EditorAreaKind::Properties)),
            (false, false) => None,
        };
        let mut root = match right {
            Some(r) => Self::split(7, SplitAxis::Horizontal, 0.74, center, r),
            None => center,
        };
        if show_timeline {
            root = Self::split(8, SplitAxis::Vertical, 0.74, root, Self::pane(9, EditorAreaKind::Timeline));
        }
        root
    }

    // 按指定预设构建整套布局树
    pub fn from_preset(preset: DockPreset, include_timeline: bool) -> Self {
        let top = match preset {
            DockPreset::ClassicRight => Self::split(
                10,
                SplitAxis::Horizontal,
                0.74,
                Self::pane(1, EditorAreaKind::Viewport),
                Self::split(
                    11,
                    SplitAxis::Vertical,
                    0.42,
                    Self::pane(2, EditorAreaKind::Outliner),
                    Self::pane(3, EditorAreaKind::Properties),
                ),
            ),
            DockPreset::LeftOutlinerRightProps => Self::split(
                10,
                SplitAxis::Horizontal,
                0.19,
                Self::pane(2, EditorAreaKind::Outliner),
                Self::split(
                    11,
                    SplitAxis::Horizontal,
                    0.74,
                    Self::pane(1, EditorAreaKind::Viewport),
                    Self::pane(3, EditorAreaKind::Properties),
                ),
            ),
            DockPreset::MergedRightTabs => Self::split(
                10,
                SplitAxis::Horizontal,
                0.74,
                Self::pane(1, EditorAreaKind::Viewport),
                Self::tabbed_pane(
                    2,
                    vec![
                        EditorAreaKind::Outliner,
                        EditorAreaKind::Properties,
                        EditorAreaKind::Constraints,
                    ],
                    0,
                ),
            ),
            DockPreset::RiggingSplitConstraints => Self::split(
                10,
                SplitAxis::Horizontal,
                0.18,
                Self::pane(2, EditorAreaKind::Outliner),
                Self::split(
                    11,
                    SplitAxis::Horizontal,
                    0.69,
                    Self::pane(1, EditorAreaKind::Viewport),
                    Self::split(
                        12,
                        SplitAxis::Vertical,
                        0.50,
                        Self::pane(3, EditorAreaKind::Properties),
                        Self::pane(4, EditorAreaKind::Constraints),
                    ),
                ),
            ),
            DockPreset::AnimationDualTrack => {
                let upper = Self::split(
                    10,
                    SplitAxis::Horizontal,
                    0.75,
                    Self::pane(1, EditorAreaKind::Viewport),
                    Self::tabbed_pane(
                        2,
                        vec![EditorAreaKind::Outliner, EditorAreaKind::Properties],
                        0,
                    ),
                );
                let lower = Self::split(
                    11,
                    SplitAxis::Horizontal,
                    0.58,
                    Self::pane(5, EditorAreaKind::Timeline),
                    Self::pane(6, EditorAreaKind::CurveEditor),
                );
                return Self::split(12, SplitAxis::Vertical, 0.68, upper, lower);
            }
            DockPreset::PluginWorkbench => Self::split(
                10,
                SplitAxis::Horizontal,
                0.76,
                Self::split(
                    11,
                    SplitAxis::Horizontal,
                    0.24,
                    Self::pane(3, EditorAreaKind::Plugins),
                    Self::pane(1, EditorAreaKind::Viewport),
                ),
                Self::pane(2, EditorAreaKind::Outliner),
            ),
            DockPreset::CleanPreview => {
                return Self::split(
                    20,
                    SplitAxis::Vertical,
                    0.78,
                    Self::pane(1, EditorAreaKind::Viewport),
                    Self::pane(5, EditorAreaKind::Timeline),
                );
            }
        };
        if include_timeline {
            Self::split(20, SplitAxis::Vertical, 0.74, top, Self::pane(5, EditorAreaKind::Timeline))
        } else {
            top
        }
    }

    // 分配树内唯一的新节点 ID
    pub fn next_id(&self) -> u32 {
        fn max_id(node: &DockNode) -> u32 {
            match node {
                DockNode::Pane { id, .. } => *id,
                DockNode::Split { id, first, second, .. } => {
                    (*id).max(max_id(first)).max(max_id(second))
                }
            }
        }
        max_id(self).saturating_add(1)
    }

    // 统计树中指定区域类型的出现次数
    pub fn count_kind(&self, kind: EditorAreaKind) -> usize {
        match self {
            Self::Pane { tabs, .. } => tabs.iter().filter(|&&k| k == kind).count(),
            Self::Split { first, second, .. } => first.count_kind(kind) + second.count_kind(kind),
        }
    }

    pub fn contains_kind(&self, kind: EditorAreaKind) -> bool {
        self.count_kind(kind) > 0
    }

    // 调整指定分栏节点的切分比例
    pub fn set_split_fraction(&mut self, split_id: u32, fraction: f32) -> bool {
        match self {
            Self::Pane { .. } => false,
            Self::Split { id, fraction: f, first, second, .. } => {
                if *id == split_id {
                    *f = fraction.clamp(0.12, 0.88);
                    true
                } else {
                    first.set_split_fraction(split_id, fraction)
                        || second.set_split_fraction(split_id, fraction)
                }
            }
        }
    }

    // 切换指定叶节点的激活页签
    pub fn switch_tab(&mut self, pane_id: u32, tab_idx: usize) -> bool {
        match self {
            Self::Pane { id, tabs, active } if *id == pane_id => {
                if tab_idx < tabs.len() {
                    *active = tab_idx;
                    true
                } else {
                    false
                }
            }
            Self::Pane { .. } => false,
            Self::Split { first, second, .. } => {
                first.switch_tab(pane_id, tab_idx) || second.switch_tab(pane_id, tab_idx)
            }
        }
    }

    // 切换当前叶节点的区域类型（Blender 左上角编辑器类型切换风格；保护最后一个 2D 视口）
    pub fn replace_active_tab(&mut self, pane_id: u32, new_kind: EditorAreaKind) -> bool {
        let viewport_count = self.count_kind(EditorAreaKind::Viewport);
        fn inner(node: &mut DockNode, pane_id: u32, new_kind: EditorAreaKind, vp_cnt: usize) -> bool {
            match node {
                DockNode::Pane { id, tabs, active } if *id == pane_id => {
                    if let Some(cur) = tabs.get(*active).copied() {
                        if cur == EditorAreaKind::Viewport && new_kind != EditorAreaKind::Viewport && vp_cnt <= 1 {
                            return false;
                        }
                        if let Some(existing) = tabs.iter().position(|&k| k == new_kind) {
                            *active = existing;
                        } else {
                            tabs[*active] = new_kind;
                        }
                        true
                    } else {
                        false
                    }
                }
                DockNode::Pane { .. } => false,
                DockNode::Split { first, second, .. } => {
                    inner(first, pane_id, new_kind, vp_cnt) || inner(second, pane_id, new_kind, vp_cnt)
                }
            }
        }
        inner(self, pane_id, new_kind, viewport_count)
    }

    // 向指定叶节点合并追加一个页签并立即激活
    pub fn add_tab(&mut self, pane_id: u32, kind: EditorAreaKind) -> bool {
        match self {
            Self::Pane { id, tabs, active } if *id == pane_id => {
                if let Some(pos) = tabs.iter().position(|&k| k == kind) {
                    *active = pos;
                } else {
                    tabs.push(kind);
                    *active = tabs.len() - 1;
                }
                true
            }
            Self::Pane { .. } => false,
            Self::Split { first, second, .. } => {
                first.add_tab(pane_id, kind) || second.add_tab(pane_id, kind)
            }
        }
    }

    // 在指定叶节点处执行左右或上下分栏，放入新的区域类型
    pub fn split_pane(
        &mut self,
        pane_id: u32,
        axis: SplitAxis,
        new_kind: EditorAreaKind,
        put_first: bool,
    ) -> bool {
        let new_split_id = self.next_id();
        let new_pane_id = new_split_id + 1;
        fn inner(
            node: &mut DockNode,
            pane_id: u32,
            axis: SplitAxis,
            new_kind: EditorAreaKind,
            put_first: bool,
            new_split_id: u32,
            new_pane_id: u32,
        ) -> bool {
            match node {
                DockNode::Pane { id, .. } if *id == pane_id => {
                    let old = node.clone();
                    let fresh = DockNode::pane(new_pane_id, new_kind);
                    let (a, b) = if put_first { (fresh, old) } else { (old, fresh) };
                    *node = DockNode::split(new_split_id, axis, 0.5, a, b);
                    true
                }
                DockNode::Pane { .. } => false,
                DockNode::Split { first, second, .. } => {
                    inner(first, pane_id, axis, new_kind, put_first, new_split_id, new_pane_id)
                        || inner(second, pane_id, axis, new_kind, put_first, new_split_id, new_pane_id)
                }
            }
        }
        inner(self, pane_id, axis, new_kind, put_first, new_split_id, new_pane_id)
    }

    // 将同一区域内已合并的指定页签拆分为独立相邻分栏
    pub fn detach_tab_to_split(&mut self, pane_id: u32, tab_idx: usize, axis: SplitAxis) -> bool {
        let Some(kind) = self.peek_tab(pane_id, tab_idx) else {
            return false;
        };
        if self.pane_tab_count(pane_id) <= 1 {
            return false;
        }
        if !self.remove_tab_raw(pane_id, tab_idx) {
            return false;
        }
        self.split_pane(pane_id, axis, kind, false)
    }

    // 关闭指定叶节点的某个页签；若区域变空则自动折叠分栏并把空间还给相邻区域
    pub fn close_tab(&mut self, pane_id: u32, tab_idx: usize) -> bool {
        let Some(kind) = self.peek_tab(pane_id, tab_idx) else {
            return false;
        };
        // 保护最后一个 2D 视口不被误关
        if kind == EditorAreaKind::Viewport && self.count_kind(EditorAreaKind::Viewport) <= 1 {
            return false;
        }
        self.remove_tab_raw(pane_id, tab_idx)
    }

    // 拖拽页签停靠到目标区域的中央（合并）或四边（拆分停靠）
    pub fn move_tab_to(
        &mut self,
        src_pane: u32,
        src_tab: usize,
        dst_pane: u32,
        zone: DockDropZone,
    ) -> bool {
        let Some(kind) = self.peek_tab(src_pane, src_tab) else {
            return false;
        };
        if src_pane == dst_pane {
            if zone == DockDropZone::Center || self.pane_tab_count(src_pane) <= 1 {
                return false;
            }
            let (axis, put_first) = zone_to_split(zone);
            if !self.remove_tab_raw(src_pane, src_tab) {
                return false;
            }
            return self.split_pane(dst_pane, axis, kind, put_first);
        }
        if !self.remove_tab_raw(src_pane, src_tab) {
            return false;
        }
        match zone {
            DockDropZone::Center => self.add_tab(dst_pane, kind),
            _ => {
                let (axis, put_first) = zone_to_split(zone);
                self.split_pane(dst_pane, axis, kind, put_first)
            }
        }
    }

    // 聚焦或按默认方位打开指定区域类型（用于菜单勾选与快捷切换）
    pub fn focus_or_open_kind(&mut self, kind: EditorAreaKind) {
        if self.activate_first_kind(kind) {
            return;
        }
        let split_id = self.next_id();
        let pane_id = split_id + 1;
        let old = self.clone();
        *self = match kind {
            EditorAreaKind::Timeline | EditorAreaKind::CurveEditor => {
                Self::split(split_id, SplitAxis::Vertical, 0.74, old, Self::pane(pane_id, kind))
            }
            EditorAreaKind::Plugins => {
                Self::split(split_id, SplitAxis::Horizontal, 0.20, Self::pane(pane_id, kind), old)
            }
            _ => Self::split(split_id, SplitAxis::Horizontal, 0.74, old, Self::pane(pane_id, kind)),
        };
    }

    // 打开或关闭树中全部指定区域类型
    pub fn toggle_kind(&mut self, kind: EditorAreaKind, show: bool) {
        if show {
            self.focus_or_open_kind(kind);
        } else if kind != EditorAreaKind::Viewport {
            while let Some((pid, tidx)) = self.find_first_kind(kind) {
                if !self.close_tab(pid, tidx) {
                    break;
                }
            }
        }
    }

    // 激活首个包含指定类型的页签，返回是否已存在
    pub fn activate_first_kind(&mut self, kind: EditorAreaKind) -> bool {
        match self {
            Self::Pane { tabs, active, .. } => {
                if let Some(pos) = tabs.iter().position(|&k| k == kind) {
                    *active = pos;
                    true
                } else {
                    false
                }
            }
            Self::Split { first, second, .. } => {
                first.activate_first_kind(kind) || second.activate_first_kind(kind)
            }
        }
    }

    fn find_first_kind(&self, kind: EditorAreaKind) -> Option<(u32, usize)> {
        match self {
            Self::Pane { id, tabs, .. } => tabs.iter().position(|&k| k == kind).map(|i| (*id, i)),
            Self::Split { first, second, .. } => {
                first.find_first_kind(kind).or_else(|| second.find_first_kind(kind))
            }
        }
    }

    fn peek_tab(&self, pane_id: u32, tab_idx: usize) -> Option<EditorAreaKind> {
        match self {
            Self::Pane { id, tabs, .. } if *id == pane_id => tabs.get(tab_idx).copied(),
            Self::Pane { .. } => None,
            Self::Split { first, second, .. } => {
                first.peek_tab(pane_id, tab_idx).or_else(|| second.peek_tab(pane_id, tab_idx))
            }
        }
    }

    fn pane_tab_count(&self, pane_id: u32) -> usize {
        match self {
            Self::Pane { id, tabs, .. } if *id == pane_id => tabs.len(),
            Self::Pane { .. } => 0,
            Self::Split { first, second, .. } => {
                first.pane_tab_count(pane_id).max(second.pane_tab_count(pane_id))
            }
        }
    }

    fn remove_tab_raw(&mut self, pane_id: u32, tab_idx: usize) -> bool {
        // 返回 (是否找到并移除, 当前节点是否已空需要被父分栏折叠)
        fn inner(node: &mut DockNode, pane_id: u32, tab_idx: usize) -> (bool, bool) {
            match node {
                DockNode::Pane { id, tabs, active } if *id == pane_id => {
                    if tab_idx >= tabs.len() {
                        return (false, false);
                    }
                    tabs.remove(tab_idx);
                    if tabs.is_empty() {
                        return (true, true);
                    }
                    if *active >= tabs.len() {
                        *active = tabs.len() - 1;
                    }
                    (true, false)
                }
                DockNode::Pane { .. } => (false, false),
                DockNode::Split { first, second, .. } => {
                    let (hit_a, empty_a) = inner(first, pane_id, tab_idx);
                    if hit_a {
                        if empty_a {
                            let keep = (**second).clone();
                            *node = keep;
                        }
                        return (true, false);
                    }
                    let (hit_b, empty_b) = inner(second, pane_id, tab_idx);
                    if hit_b {
                        if empty_b {
                            let keep = (**first).clone();
                            *node = keep;
                        }
                        return (true, false);
                    }
                    (false, false)
                }
            }
        }
        // 根节点仅剩唯一页签时不允许删成空树
        if let Self::Pane { id, tabs, .. } = self
            && *id == pane_id
            && tabs.len() <= 1
        {
            return false;
        }
        inner(self, pane_id, tab_idx).0
    }
}

fn zone_to_split(zone: DockDropZone) -> (SplitAxis, bool) {
    match zone {
        DockDropZone::Left => (SplitAxis::Horizontal, true),
        DockDropZone::Right => (SplitAxis::Horizontal, false),
        DockDropZone::Top => (SplitAxis::Vertical, true),
        DockDropZone::Bottom => (SplitAxis::Vertical, false),
        DockDropZone::Center => (SplitAxis::Horizontal, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_tree_supports_split_merge_drag_move_detach_and_viewport_guard() {
        let mut root = DockNode::from_preset(DockPreset::ClassicRight, true);
        assert!(root.contains_kind(EditorAreaKind::Viewport));
        assert!(root.contains_kind(EditorAreaKind::Outliner));
        assert!(root.contains_kind(EditorAreaKind::Properties));
        assert!(root.contains_kind(EditorAreaKind::Timeline));

        // 1. 不能关闭最后一个 2D 视口
        let (vp_id, vp_tab) = root.find_first_kind(EditorAreaKind::Viewport).unwrap();
        assert!(!root.close_tab(vp_id, vp_tab));

        // 2. 将「属性」拖入「层级树」中央合并为同一面板的两个页签
        let (out_id, _) = root.find_first_kind(EditorAreaKind::Outliner).unwrap();
        let (prop_id, prop_tab) = root.find_first_kind(EditorAreaKind::Properties).unwrap();
        assert!(root.move_tab_to(prop_id, prop_tab, out_id, DockDropZone::Center));
        assert_eq!(root.pane_tab_count(out_id), 2);
        assert!(root.contains_kind(EditorAreaKind::Outliner));
        assert!(root.contains_kind(EditorAreaKind::Properties));

        // 3. 在合并面板中再加入「约束」并把「属性」拆出为独立分栏
        assert!(root.add_tab(out_id, EditorAreaKind::Constraints));
        assert_eq!(root.pane_tab_count(out_id), 3);
        let (_, prop_tab2) = root.find_first_kind(EditorAreaKind::Properties).unwrap();
        assert!(root.detach_tab_to_split(out_id, prop_tab2, SplitAxis::Horizontal));
        assert_eq!(root.pane_tab_count(out_id), 2);
        assert!(root.contains_kind(EditorAreaKind::Properties));
        assert!(root.contains_kind(EditorAreaKind::Constraints));

        // 4. 关闭「约束」后树结构保持有效且能恢复其他预设
        root.toggle_kind(EditorAreaKind::Constraints, false);
        assert!(!root.contains_kind(EditorAreaKind::Constraints));
        let rig = DockNode::from_preset(DockPreset::RiggingSplitConstraints, true);
        assert!(rig.contains_kind(EditorAreaKind::Constraints));
        assert!(rig.contains_kind(EditorAreaKind::Outliner));
        assert!(rig.contains_kind(EditorAreaKind::Properties));

        // 5. 插件工作台与纯净预览预设应生成预期区域组合
        let plg = DockNode::from_preset(DockPreset::PluginWorkbench, false);
        assert!(plg.contains_kind(EditorAreaKind::Plugins));
        assert!(plg.contains_kind(EditorAreaKind::Viewport));
        assert!(plg.contains_kind(EditorAreaKind::Outliner));
        assert!(!plg.contains_kind(EditorAreaKind::Timeline));

        let preview = DockNode::from_preset(DockPreset::CleanPreview, true);
        assert!(preview.contains_kind(EditorAreaKind::Viewport));
        assert!(preview.contains_kind(EditorAreaKind::Timeline));
        assert!(!preview.contains_kind(EditorAreaKind::Outliner));
        assert!(!preview.contains_kind(EditorAreaKind::Properties));
    }
}
