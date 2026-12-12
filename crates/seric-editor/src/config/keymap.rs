// 全局可自定义快捷键模型、预设方案、冲突检测与按键捕获

use crate::config::i18n::Language;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// 快捷键分类（用于偏好设置面板分组筛选）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutCategory {
    Viewport,
    Animation,
    Edit,
    FileNav,
}

impl ShortcutCategory {
    pub const ALL: &'static [Self] = &[
        Self::Viewport,
        Self::Animation,
        Self::Edit,
        Self::FileNav,
    ];

    // 返回分类本地化名称
    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Viewport => lang.text("视口与变换工具", "Viewport & Tools"),
            Self::Animation => lang.text("播放与时间轴", "Animation & Timeline"),
            Self::Edit => lang.text("编辑与骨骼姿态", "Edit & Rigging"),
            Self::FileNav => lang.text("文件与页面导航", "File & Navigation"),
        }
    }
}

// 内置快捷键预设方案
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeymapPreset {
    SericDefault,
    ClassicWerk,
}

// 支持自定义的编辑器动作清单
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ShortcutAction {
    // 视口与工具
    ToolSelect,
    ToolMove,
    ToolRotate,
    ToolScale,
    ResetCamera,
    ToggleMode,
    ToggleMeshEdit,
    ToggleWeightPaint,
    SubdivideMesh,
    AutoFitMesh,
    Unsubdivide,
    BrushSizeDown,
    BrushSizeUp,
    CycleSelectMode,
    ToggleBones,
    ToggleBoneCompensation,
    ToggleImageCompensation,
    ToggleGrid,
    ToggleMeshWireframe,
    ToggleOnionSkin,
    ToggleOnionSettings,
    // 播放与动画
    PlayPause,
    StepPrevFrame,
    StepNextFrame,
    JumpStart,
    JumpEnd,
    PrevAnimation,
    NextAnimation,
    ToggleLoop,
    ToggleAutoKey,
    InsertKeyframe,
    KeyAllChannels,
    DeleteKeyframe,
    ToggleGraphEditor,
    // 编辑与骨骼
    Undo,
    Redo,
    CopyPose,
    PastePose,
    ResetBonePose,
    AddChildBone,
    ExtrudeBone,
    DuplicateSelected,
    CreateBoneFromSlot,
    DeleteBone,
    SelectAllBones,
    SelectBoneChain,
    SelectParentBone,
    SelectChildBone,
    HideSelected,
    UnhideAll,
    IsolateSelected,
    // 文件与界面导航
    OpenImagePanel,
    OpenIkPanel,
    OpenPhysicsPanel,
    NewProject,
    OpenProject,
    SaveProject,
    SaveAs,
    ExportPackage,
    ExportSrb,
    OpenPreferences,
    SwitchStartPage,
    SwitchProjectsPage,
    SwitchEditorPage,
}

impl ShortcutAction {
    pub const ALL: &'static [Self] = &[
        Self::ToolSelect,
        Self::ToolMove,
        Self::ToolRotate,
        Self::ToolScale,
        Self::ResetCamera,
        Self::ToggleMode,
        Self::ToggleMeshEdit,
        Self::ToggleWeightPaint,
        Self::SubdivideMesh,
        Self::AutoFitMesh,
        Self::Unsubdivide,
        Self::BrushSizeDown,
        Self::BrushSizeUp,
        Self::CycleSelectMode,
        Self::ToggleBones,
        Self::ToggleBoneCompensation,
        Self::ToggleImageCompensation,
        Self::ToggleGrid,
        Self::ToggleMeshWireframe,
        Self::ToggleOnionSkin,
        Self::ToggleOnionSettings,
        Self::PlayPause,
        Self::StepPrevFrame,
        Self::StepNextFrame,
        Self::JumpStart,
        Self::JumpEnd,
        Self::PrevAnimation,
        Self::NextAnimation,
        Self::ToggleLoop,
        Self::ToggleAutoKey,
        Self::InsertKeyframe,
        Self::KeyAllChannels,
        Self::DeleteKeyframe,
        Self::ToggleGraphEditor,
        Self::Undo,
        Self::Redo,
        Self::CopyPose,
        Self::PastePose,
        Self::ResetBonePose,
        Self::AddChildBone,
        Self::ExtrudeBone,
        Self::DuplicateSelected,
        Self::CreateBoneFromSlot,
        Self::DeleteBone,
        Self::SelectAllBones,
        Self::SelectBoneChain,
        Self::SelectParentBone,
        Self::SelectChildBone,
        Self::HideSelected,
        Self::UnhideAll,
        Self::IsolateSelected,
        Self::OpenImagePanel,
        Self::OpenIkPanel,
        Self::OpenPhysicsPanel,
        Self::NewProject,
        Self::OpenProject,
        Self::SaveProject,
        Self::SaveAs,
        Self::ExportPackage,
        Self::ExportSrb,
        Self::OpenPreferences,
        Self::SwitchStartPage,
        Self::SwitchProjectsPage,
        Self::SwitchEditorPage,
    ];

    // 返回所属分类
    pub fn category(self) -> ShortcutCategory {
        match self {
            Self::ToolSelect
            | Self::ToolMove
            | Self::ToolRotate
            | Self::ToolScale
            | Self::ResetCamera
            | Self::ToggleMode
            | Self::ToggleMeshEdit
            | Self::ToggleWeightPaint
            | Self::SubdivideMesh
            | Self::AutoFitMesh
            | Self::Unsubdivide
            | Self::BrushSizeDown
            | Self::BrushSizeUp
            | Self::CycleSelectMode
            | Self::ToggleBones
            | Self::ToggleBoneCompensation
            | Self::ToggleImageCompensation
            | Self::ToggleGrid
            | Self::ToggleMeshWireframe
            | Self::ToggleOnionSkin
            | Self::ToggleOnionSettings => ShortcutCategory::Viewport,
            Self::PlayPause
            | Self::StepPrevFrame
            | Self::StepNextFrame
            | Self::JumpStart
            | Self::JumpEnd
            | Self::PrevAnimation
            | Self::NextAnimation
            | Self::ToggleLoop
            | Self::ToggleAutoKey
            | Self::InsertKeyframe
            | Self::KeyAllChannels
            | Self::DeleteKeyframe
            | Self::ToggleGraphEditor => ShortcutCategory::Animation,
            Self::Undo
            | Self::Redo
            | Self::CopyPose
            | Self::PastePose
            | Self::ResetBonePose
            | Self::AddChildBone
            | Self::ExtrudeBone
            | Self::DuplicateSelected
            | Self::CreateBoneFromSlot
            | Self::DeleteBone
            | Self::SelectAllBones
            | Self::SelectBoneChain
            | Self::SelectParentBone
            | Self::SelectChildBone
            | Self::HideSelected
            | Self::UnhideAll
            | Self::IsolateSelected => ShortcutCategory::Edit,
            Self::OpenImagePanel
            | Self::OpenIkPanel
            | Self::OpenPhysicsPanel
            | Self::NewProject
            | Self::OpenProject
            | Self::SaveProject
            | Self::SaveAs
            | Self::ExportPackage
            | Self::ExportSrb
            | Self::OpenPreferences
            | Self::SwitchStartPage
            | Self::SwitchProjectsPage
            | Self::SwitchEditorPage => ShortcutCategory::FileNav,
        }
    }

    // 导航与全局文件操作在开始页/工程管理页同样响应
    pub fn is_global_screen(self) -> bool {
        matches!(
            self,
            Self::NewProject
                | Self::OpenProject
                | Self::OpenPreferences
                | Self::SwitchStartPage
                | Self::SwitchProjectsPage
                | Self::SwitchEditorPage
        )
    }

    // 逐帧步进与笔刷缩放允许按住连发
    pub fn allow_repeat(self) -> bool {
        matches!(
            self,
            Self::StepPrevFrame | Self::StepNextFrame | Self::BrushSizeDown | Self::BrushSizeUp
        )
    }

    // 返回动作本地化名称
    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::ToolSelect => lang.text("选择工具", "Select Tool"),
            Self::ToolMove => lang.text("移动骨骼工具", "Move Bone Tool"),
            Self::ToolRotate => lang.text("旋转骨骼工具", "Rotate Bone Tool"),
            Self::ToolScale => lang.text("缩放骨骼工具", "Scale Bone Tool"),
            Self::ResetCamera => lang.text("视口居中复位", "Reset Viewport Camera"),
            Self::ToggleMode => lang.text("切换装配 / 动画模式", "Toggle Setup / Animate"),
            Self::ToggleMeshEdit => lang.text("切换网格顶点变形编辑 (FFD)", "Toggle Mesh FFD Edit"),
            Self::ToggleWeightPaint => lang.text("进入 / 退出蒙皮权重笔刷", "Toggle Weight Paint Brush"),
            Self::SubdivideMesh => lang.text("细分（网格 / 骨骼）", "Subdivide (Mesh / Bone)"),
            Self::AutoFitMesh => lang.text("自动网格（直接应用上次参数）", "Auto Mesh (Apply Last Settings)"),
            Self::Unsubdivide => lang.text("反细分 / 溶解（网格 / 骨骼）", "Unsubdivide / Dissolve"),
            Self::BrushSizeDown => lang.text("缩小权重笔刷半径", "Decrease Brush Radius"),
            Self::BrushSizeUp => lang.text("放大权重笔刷半径", "Increase Brush Radius"),
            Self::CycleSelectMode => lang.text("切换选骨 / 选图过滤模式", "Cycle Select Mode (Both/Bones/Images)"),
            Self::ToggleBones => lang.text("显示 / 隐藏骨骼与操纵杆", "Toggle Bones & Gizmos"),
            Self::ToggleBoneCompensation => lang.text("开关骨骼补偿（调骨不带子骨）", "Toggle Bone Compensation"),
            Self::ToggleImageCompensation => lang.text("开关图像补偿（调骨不带图）", "Toggle Image Compensation"),
            Self::ToggleGrid => lang.text("显示 / 隐藏背景网格", "Toggle Viewport Grid"),
            Self::ToggleMeshWireframe => lang.text("显示 / 隐藏网格线框与顶点", "Toggle Mesh Wireframe"),
            Self::ToggleOnionSkin => lang.text("开关洋葱皮残影", "Toggle Onion Skin"),
            Self::ToggleOnionSettings => lang.text("打开 / 关闭洋葱皮参数设置", "Toggle Onion Skin Settings"),
            Self::PlayPause => lang.text("播放 / 暂停动画", "Play / Pause"),
            Self::StepPrevFrame => lang.text("上一帧", "Previous Frame"),
            Self::StepNextFrame => lang.text("下一帧", "Next Frame"),
            Self::JumpStart => lang.text("跳至动画起点", "Jump to Start"),
            Self::JumpEnd => lang.text("跳至动画终点", "Jump to End"),
            Self::PrevAnimation => lang.text("切换到上一个动画", "Previous Animation"),
            Self::NextAnimation => lang.text("切换到下一个动画", "Next Animation"),
            Self::ToggleLoop => lang.text("开关循环播放", "Toggle Loop Playback"),
            Self::ToggleAutoKey => lang.text("开关自动关键帧", "Toggle Auto Key"),
            Self::InsertKeyframe => lang.text("插入当前对象关键帧（骨骼/变形/粒子）", "Insert Keyframe (Bone / Deform / Particle)"),
            Self::KeyAllChannels => lang.text("写入全通道 / 粒子爆发关键帧", "Key All Channels / Particle Burst"),
            Self::DeleteKeyframe => lang.text("删除当前位置关键帧", "Delete Keyframe Near Now"),
            Self::ToggleGraphEditor => lang.text("弹出 / 关闭曲线编辑器窗口", "Toggle Curve Editor Window"),
            Self::Undo => lang.text("撤销", "Undo"),
            Self::Redo => lang.text("重做", "Redo"),
            Self::CopyPose => lang.text("复制选中骨骼姿态", "Copy Bone Pose"),
            Self::PastePose => lang.text("粘贴骨骼姿态", "Paste Bone Pose"),
            Self::ResetBonePose => lang.text("重置选中骨骼为装配默认姿态", "Reset Bone Pose to Setup"),
            Self::AddChildBone => lang.text("新建子骨骼", "Add Child Bone"),
            Self::ExtrudeBone => lang.text("交互挤出子骨骼", "Extrude Bone"),
            Self::DuplicateSelected => lang.text("复制选中项副本（骨骼 / 图像）", "Duplicate Selected"),
            Self::CreateBoneFromSlot => lang.text("为选中图像一键建骨", "Create Bone from Image"),
            Self::DeleteBone => lang.text("删除选中骨骼 / 图像", "Delete Selected Bone / Image"),
            Self::SelectAllBones => lang.text("全选可见骨骼", "Select All Visible Bones"),
            Self::SelectBoneChain => lang.text("选中当前骨骼及全部子链", "Select Bone Chain"),
            Self::SelectParentBone => lang.text("选中父级骨骼", "Select Parent Bone"),
            Self::SelectChildBone => lang.text("选中首个子骨骼", "Select Child Bone"),
            Self::HideSelected => lang.text("隐藏选中的骨骼 / 图像", "Hide Selected Bones / Images"),
            Self::UnhideAll => lang.text("全部显影（恢复隐藏项）", "Reveal All Hidden"),
            Self::IsolateSelected => lang.text("孤立显示选中项（隐藏其余）", "Isolate Selected"),
            Self::OpenImagePanel => lang.text("打开图像 / 网格 / 权重编辑面板", "Open Image / Mesh / Weight Panel"),
            Self::OpenIkPanel => lang.text("打开 IK 约束编辑面板", "Open IK Constraints Panel"),
            Self::OpenPhysicsPanel => lang.text("打开物理编辑面板", "Open Physics Editor Panel"),
            Self::NewProject => lang.text("新建空白骨骼工程", "New Blank Project"),
            Self::OpenProject => lang.text("打开 .seric 工程", "Open .seric Project"),
            Self::SaveAs => lang.text("工程另存为", "Save Project As"),
            Self::SaveProject => lang.text("保存 .seric 工程", "Save .seric Project"),
            Self::ExportPackage => lang.text("导出完整工程包", "Export Project Package"),
            Self::ExportSrb => lang.text("导出 .srb 二进制", "Export .srb Binary"),
            Self::OpenPreferences => lang.text("打开偏好设置", "Open Preferences"),
            Self::SwitchStartPage => lang.text("切换到开始欢迎页", "Go to Start Page"),
            Self::SwitchProjectsPage => lang.text("切换到工程管理页", "Go to Project Manager"),
            Self::SwitchEditorPage => lang.text("切换到编辑器工作区", "Go to Editor Workspace"),
        }
    }

    // 返回指定预设下的默认按键
    pub fn default_binding(self, preset: KeymapPreset) -> Option<KeyBinding> {
        use egui::Key;
        let k = KeyBinding::new;
        match preset {
            KeymapPreset::SericDefault => match self {
                Self::ToolSelect => Some(k(Key::Q, false, false, false)),
                Self::ToolMove => Some(k(Key::G, false, false, false)),
                Self::ToolRotate => Some(k(Key::R, false, false, false)),
                Self::ToolScale => Some(k(Key::S, false, false, false)),
                Self::ResetCamera => Some(k(Key::Home, false, false, false)),
                Self::ToggleMode => Some(k(Key::Tab, false, false, false)),
                Self::ToggleMeshEdit => Some(k(Key::M, false, false, false)),
                Self::ToggleWeightPaint => Some(k(Key::W, false, false, false)),
                Self::SubdivideMesh => Some(k(Key::D, true, false, false)),
                Self::AutoFitMesh => Some(k(Key::D, true, false, true)),
                Self::Unsubdivide => Some(k(Key::D, true, true, false)),
                Self::BrushSizeDown => Some(k(Key::OpenBracket, false, false, false)),
                Self::BrushSizeUp => Some(k(Key::CloseBracket, false, false, false)),
                Self::CycleSelectMode => Some(k(Key::X, false, false, false)),
                Self::ToggleBones => Some(k(Key::B, false, false, false)),
                Self::ToggleBoneCompensation => Some(k(Key::B, false, true, false)),
                Self::ToggleImageCompensation => Some(k(Key::C, false, true, false)),
                Self::ToggleGrid => Some(k(Key::G, false, true, false)),
                Self::ToggleMeshWireframe => Some(k(Key::M, false, true, false)),
                Self::ToggleOnionSkin => Some(k(Key::O, false, false, false)),
                Self::ToggleOnionSettings => Some(k(Key::O, false, true, false)),
                Self::PlayPause => Some(k(Key::Space, false, false, false)),
                Self::StepPrevFrame => Some(k(Key::ArrowLeft, false, false, false)),
                Self::StepNextFrame => Some(k(Key::ArrowRight, false, false, false)),
                Self::JumpStart => Some(k(Key::ArrowLeft, false, true, false)),
                Self::JumpEnd => Some(k(Key::ArrowRight, false, true, false)),
                Self::PrevAnimation => Some(k(Key::PageUp, false, false, false)),
                Self::NextAnimation => Some(k(Key::PageDown, false, false, false)),
                Self::ToggleLoop => Some(k(Key::L, false, false, false)),
                Self::ToggleAutoKey => Some(k(Key::A, false, false, false)),
                Self::InsertKeyframe => Some(k(Key::I, false, false, false)),
                Self::KeyAllChannels => Some(k(Key::I, false, true, false)),
                Self::DeleteKeyframe => Some(k(Key::I, false, false, true)),
                Self::ToggleGraphEditor => Some(k(Key::F, false, false, false)),
                Self::Undo => Some(k(Key::Z, true, false, false)),
                Self::Redo => Some(k(Key::Y, true, false, false)),
                Self::CopyPose => Some(k(Key::C, true, false, false)),
                Self::PastePose => Some(k(Key::V, true, false, false)),
                Self::ResetBonePose => Some(k(Key::R, false, false, true)),
                Self::AddChildBone => Some(k(Key::A, false, true, false)),
                Self::ExtrudeBone => Some(k(Key::E, false, false, false)),
                Self::DuplicateSelected => Some(k(Key::D, false, true, false)),
                Self::CreateBoneFromSlot => Some(k(Key::B, false, false, true)),
                Self::DeleteBone => Some(k(Key::Delete, false, false, false)),
                Self::SelectAllBones => Some(k(Key::A, true, false, false)),
                Self::SelectBoneChain => Some(k(Key::C, false, false, false)),
                Self::SelectParentBone => Some(k(Key::ArrowUp, false, false, false)),
                Self::SelectChildBone => Some(k(Key::ArrowDown, false, false, false)),
                Self::HideSelected => Some(k(Key::H, false, false, false)),
                Self::UnhideAll => Some(k(Key::H, false, false, true)),
                Self::IsolateSelected => Some(k(Key::H, false, true, false)),
                Self::OpenImagePanel => Some(k(Key::F2, false, false, false)),
                Self::OpenIkPanel => Some(k(Key::F3, false, false, false)),
                Self::OpenPhysicsPanel => Some(k(Key::F4, false, false, false)),
                Self::NewProject => Some(k(Key::N, true, false, false)),
                Self::OpenProject => Some(k(Key::O, true, false, false)),
                Self::SaveAs => Some(k(Key::S, true, true, false)),
                Self::SaveProject => Some(k(Key::S, true, false, false)),
                Self::ExportPackage => Some(k(Key::E, true, true, false)),
                Self::ExportSrb => Some(k(Key::E, true, false, false)),
                Self::OpenPreferences => Some(k(Key::Comma, true, false, false)),
                Self::SwitchStartPage => Some(k(Key::Num1, false, false, true)),
                Self::SwitchProjectsPage => Some(k(Key::Num2, false, false, true)),
                Self::SwitchEditorPage => Some(k(Key::Num3, false, false, true)),
            },
            KeymapPreset::ClassicWerk => match self {
                Self::ToolSelect => Some(k(Key::Q, false, false, false)),
                Self::ToolMove => Some(k(Key::W, false, false, false)),
                Self::ToolRotate => Some(k(Key::E, false, false, false)),
                Self::ToolScale => Some(k(Key::R, false, false, false)),
                Self::ToggleWeightPaint => Some(k(Key::W, false, true, false)),
                Self::ToggleMode => Some(k(Key::Tab, false, false, false)),
                Self::InsertKeyframe => Some(k(Key::K, false, false, false)),
                Self::DeleteKeyframe => Some(k(Key::K, false, true, false)),
                Self::AddChildBone => Some(k(Key::N, false, false, false)),
                Self::ExtrudeBone => Some(k(Key::E, false, true, false)),
                Self::StepPrevFrame => Some(k(Key::A, false, false, false)),
                Self::StepNextFrame => Some(k(Key::D, false, false, false)),
                Self::ToggleAutoKey => Some(k(Key::A, false, true, false)),
                Self::Redo => Some(k(Key::Z, true, true, false)),
                _ => self.default_binding(KeymapPreset::SericDefault),
            },
        }
    }
}

// 单个快捷键组合（主键 + Ctrl/Shift/Alt 修饰键）
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyBinding {
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl KeyBinding {
    pub fn new(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Self {
        Self {
            key: key.name().to_string(),
            ctrl,
            shift,
            alt,
        }
    }

    pub fn from_egui(key: egui::Key, modifiers: egui::Modifiers) -> Self {
        Self::new(
            key,
            modifiers.ctrl || modifiers.command,
            modifiers.shift,
            modifiers.alt,
        )
    }

    pub fn egui_key(&self) -> Option<egui::Key> {
        egui::Key::from_name(&self.key)
    }

    // 判断本次按键事件是否严格匹配该组合键
    pub fn matches(&self, key: egui::Key, modifiers: egui::Modifiers) -> bool {
        let ctrl = modifiers.ctrl || modifiers.command;
        self.egui_key() == Some(key)
            && self.ctrl == ctrl
            && self.shift == modifiers.shift
            && self.alt == modifiers.alt
    }

    // 格式化为直观快捷键文案（如 Ctrl+Shift+E、←、Ctrl+,）
    pub fn display(&self) -> String {
        let mut parts: Vec<&str> = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        let key_str = match self.egui_key() {
            Some(egui::Key::ArrowLeft) => "←",
            Some(egui::Key::ArrowRight) => "→",
            Some(egui::Key::ArrowUp) => "↑",
            Some(egui::Key::ArrowDown) => "↓",
            Some(egui::Key::Comma) => ",",
            Some(egui::Key::Period) => ".",
            Some(egui::Key::Slash) => "/",
            Some(egui::Key::Minus) => "-",
            Some(egui::Key::Equals) => "=",
            Some(egui::Key::OpenBracket) => "[",
            Some(egui::Key::CloseBracket) => "]",
            Some(egui::Key::Delete) => "Del",
            Some(egui::Key::PageUp) => "PgUp",
            Some(egui::Key::PageDown) => "PgDn",
            Some(k) => k.name(),
            None => self.key.as_str(),
        };
        parts.push(key_str);
        parts.join("+")
    }
}

// 快捷键捕获结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureResult {
    Waiting,
    Cancelled,
    Captured(KeyBinding),
}

// 完整快捷键映射表（持久化在 EditorConfig 中）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeymapConfig {
    pub bindings: BTreeMap<ShortcutAction, Option<KeyBinding>>,
}

impl Default for KeymapConfig {
    fn default() -> Self {
        Self::from_preset(KeymapPreset::SericDefault)
    }
}

impl KeymapConfig {
    pub fn from_preset(preset: KeymapPreset) -> Self {
        let mut bindings = BTreeMap::new();
        for &action in ShortcutAction::ALL {
            bindings.insert(action, action.default_binding(preset));
        }
        Self { bindings }
    }

    //为尚未设置的动作加入默认按键，保留用户指定的映射。
    pub fn ensure_complete(&mut self) {
        for &action in ShortcutAction::ALL {
            self.bindings
                .entry(action)
                .or_insert_with(|| action.default_binding(KeymapPreset::SericDefault));
        }
    }

    pub fn get(&self, action: ShortcutAction) -> Option<&KeyBinding> {
        self.bindings.get(&action).and_then(|b| b.as_ref())
    }

    pub fn set(&mut self, action: ShortcutAction, binding: Option<KeyBinding>) {
        self.bindings.insert(action, binding);
    }

    pub fn reset_action(&mut self, action: ShortcutAction) {
        self.bindings.insert(
            action,
            action.default_binding(KeymapPreset::SericDefault),
        );
    }

    pub fn label(&self, action: ShortcutAction) -> String {
        self.get(action).map(KeyBinding::display).unwrap_or_default()
    }

    // 生成带快捷键括号的悬停提示
    pub fn tooltip(&self, title: &str, action: ShortcutAction) -> String {
        match self.get(action) {
            Some(b) => format!("{title} ({})", b.display()),
            None => title.to_string(),
        }
    }

    // 查询与当前动作存在相同绑定的冲突动作列表
    pub fn conflicts_for(&self, action: ShortcutAction) -> Vec<ShortcutAction> {
        let Some(target) = self.get(action) else {
            return Vec::new();
        };
        ShortcutAction::ALL
            .iter()
            .copied()
            .filter(|&other| other != action && self.get(other) == Some(target))
            .collect()
    }

    // 统计存在冲突的动作总数
    pub fn conflict_action_count(&self) -> usize {
        ShortcutAction::ALL
            .iter()
            .filter(|&&a| !self.conflicts_for(a).is_empty())
            .count()
    }

    // 读取本帧键盘事件，返回所有被触发的动作
    pub fn collect_triggered(
        &self,
        ctx: &egui::Context,
        in_editor: bool,
    ) -> Vec<ShortcutAction> {
        let mut fired = Vec::new();
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } = *ev
                {
                    for &action in ShortcutAction::ALL {
                        if !in_editor && !action.is_global_screen() {
                            continue;
                        }
                        if repeat && !action.allow_repeat() {
                            continue;
                        }
                        if self
                            .get(action)
                            .is_some_and(|b| b.matches(key, modifiers))
                        {
                            fired.push(action);
                        }
                    }
                }
            }
        });
        fired
    }

    // 录制新快捷键时捕获下一次真实按键组合（单按 Esc 取消）
    pub fn capture_next_binding(ctx: &egui::Context) -> CaptureResult {
        let mut res = CaptureResult::Waiting;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = *ev
                {
                    let no_mod = !modifiers.ctrl
                        && !modifiers.command
                        && !modifiers.shift
                        && !modifiers.alt;
                    if key == egui::Key::Escape && no_mod {
                        res = CaptureResult::Cancelled;
                    } else {
                        res = CaptureResult::Captured(KeyBinding::from_egui(key, modifiers));
                    }
                    break;
                }
            }
        });
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 校验两套内置快捷键预设零键位冲突
    #[test]
    fn builtin_keymap_presets_have_no_conflicts() {
        for preset in [KeymapPreset::SericDefault, KeymapPreset::ClassicWerk] {
            let map = KeymapConfig::from_preset(preset);
            assert_eq!(map.conflict_action_count(), 0, "预设 {preset:?} 存在快捷键冲突");
        }
    }
}
