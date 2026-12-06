// 曲线编辑器交互状态、通道定义、切线模式与拖拽动作模型

use crate::config::i18n::Language;
use crate::ui::theme;
use eframe::egui::{Color32, Pos2};
use seric_core::{BonePose, Curve};
use std::collections::HashMap;

// 骨骼 F-Curve 可编辑的 7 条数值通道
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CurveChannel {
    PosX = 0,
    PosY = 1,
    Rotate = 2,
    ScaleX = 3,
    ScaleY = 4,
    ShearX = 5,
    ShearY = 6,
}

impl CurveChannel {
    pub const ALL: [Self; 7] = [
        Self::PosX,
        Self::PosY,
        Self::Rotate,
        Self::ScaleX,
        Self::ScaleY,
        Self::ShearX,
        Self::ShearY,
    ];

    //双轴共享同一个向量关键帧，在轨道编辑中使用同一个标识。
    pub fn track(self) -> Self {
        match self {
            Self::PosY => Self::PosX,
            Self::ScaleY => Self::ScaleX,
            Self::ShearY => Self::ShearX,
            other => other,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::PosX => lang.text("位置 X", "Pos X"),
            Self::PosY => lang.text("位置 Y", "Pos Y"),
            Self::Rotate => lang.text("旋转 °", "Rotate °"),
            Self::ScaleX => lang.text("缩放 X", "Scale X"),
            Self::ScaleY => lang.text("缩放 Y", "Scale Y"),
            Self::ShearX => lang.text("斜切 X", "Shear X"),
            Self::ShearY => lang.text("斜切 Y", "Shear Y"),
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Rotate | Self::ShearX | Self::ShearY => "°",
            Self::ScaleX | Self::ScaleY => "×",
            Self::PosX | Self::PosY => "px",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::PosX => theme::AXIS_X,
            Self::PosY => theme::AXIS_Y,
            Self::Rotate => theme::KEY_YELLOW,
            Self::ScaleX => theme::AXIS_ROT,
            Self::ScaleY => theme::palette().accent_primary,
            Self::ShearX => theme::palette().accent_warm,
            Self::ShearY => Color32::from_rgb(196, 146, 255),
        }
    }

    // 返回该通道在 Setup 姿态下的默认数值
    pub fn setup_value(self, setup: &BonePose) -> f32 {
        match self {
            Self::PosX => setup.x,
            Self::PosY => setup.y,
            Self::Rotate => setup.rotation,
            Self::ScaleX => setup.scale_x,
            Self::ScaleY => setup.scale_y,
            Self::ShearX => setup.shear_x,
            Self::ShearY => setup.shear_y,
        }
    }
}

// 控制点切线模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TangentMode {
    Auto,
    Aligned,
    Broken,
    Linear,
    Step,
}

impl TangentMode {
    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Auto => lang.text("自动平滑", "Auto"),
            Self::Aligned => lang.text("镜像对齐", "Aligned"),
            Self::Broken => lang.text("自由折角", "Broken"),
            Self::Linear => lang.text("线性", "Linear"),
            Self::Step => lang.text("阶梯", "Stepped"),
        }
    }
}

// 被选中的单个控制点定位
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectedKey {
    pub channel: CurveChannel,
    pub index: usize,
}

// 画布当前正在进行的拖拽操作
#[derive(Debug, Clone)]
pub enum DragAction {
    None,
    Pan {
        start_pos: Pos2,
        orig_t_min: f32,
        orig_t_max: f32,
        orig_v_min: f32,
        orig_v_max: f32,
    },
    ScrubRuler,
    BoxSelect {
        start: Pos2,
    },
    MoveKeys {
        start_pos: Pos2,
        // 记录拖拽起始时刻所有选中控制点的原始 (通道, 初始索引, 时间, 数值)
        snapshots: Vec<(CurveChannel, usize, f32, f32)>,
        // 当前跟踪中的最新索引，随时间排序变化动态同步
        live_indices: Vec<(CurveChannel, usize)>,
    },
    MoveHandle {
        channel: CurveChannel,
        key_index: usize,
        is_out: bool,
    },
    DragCurveBody {
        channel: CurveChannel,
        seg_index: usize,
        u_param: f32,
        prev_ptr: Pos2,
    },
}

// 右键菜单上下文目标
#[derive(Debug, Clone, Copy)]
pub struct ContextMenuState {
    pub screen_pos: Pos2,
    pub time: f32,
    pub value: f32,
    pub channel: CurveChannel,
    pub hit_key: Option<SelectedKey>,
}

// 曲线编辑器持久交互状态（挂在 SericApp 上）
#[derive(Clone)]
pub struct CurveEditorState {
    pub open_window: bool,
    pub visible_channels: [bool; 7],
    pub active_channel: CurveChannel,
    pub selected_keys: Vec<SelectedKey>,
    // 记录每个 (bone_index, channel, quantized_time) 的切线联动模式（默认 Aligned）
    pub tangent_modes: HashMap<(usize, CurveChannel, i64), TangentMode>,
    pub view_t_min: f32,
    pub view_t_max: f32,
    pub view_v_min: f32,
    pub view_v_max: f32,
    pub needs_auto_fit: bool,
    pub last_bone: usize,
    pub last_anim: Option<usize>,
    pub drag: DragAction,
    pub drag_dirty: bool,
    pub context_menu: Option<ContextMenuState>,
}

impl Default for CurveEditorState {
    fn default() -> Self {
        Self {
            open_window: false,
            visible_channels: [true, true, true, true, false, false, false],
            active_channel: CurveChannel::Rotate,
            selected_keys: Vec::new(),
            tangent_modes: HashMap::new(),
            view_t_min: -0.05,
            view_t_max: 2.05,
            view_v_min: -90.0,
            view_v_max: 90.0,
            needs_auto_fit: true,
            last_bone: usize::MAX,
            last_anim: None,
            drag: DragAction::None,
            drag_dirty: false,
            context_menu: None,
        }
    }
}

impl CurveEditorState {
    pub fn reset_for_new_skeleton(&mut self) {
        self.selected_keys.clear();
        self.tangent_modes.clear();
        self.drag = DragAction::None;
        self.drag_dirty = false;
        self.context_menu = None;
        self.needs_auto_fit = true;
        self.last_bone = usize::MAX;
        self.last_anim = None;
    }

    pub fn is_channel_visible(&self, ch: CurveChannel) -> bool {
        self.visible_channels[ch.index()]
    }

    pub fn set_channel_visible(&mut self, ch: CurveChannel, vis: bool) {
        self.visible_channels[ch.index()] = vis;
    }

    pub fn primary_selected(&self) -> Option<SelectedKey> {
        self.selected_keys.last().copied()
    }

    pub fn is_selected(&self, ch: CurveChannel, idx: usize) -> bool {
        self.selected_keys
            .iter()
            .any(|k| k.channel == ch && k.index == idx)
    }

    #[inline]
    pub fn quantize_time(time: f32) -> i64 {
        (time * 10_000.0).round() as i64
    }

    pub fn tangent_mode_for(
        &self,
        bone: usize,
        ch: CurveChannel,
        time: f32,
        curve: Curve,
    ) -> TangentMode {
        if let Some(&m) = self.tangent_modes.get(&(bone, ch, Self::quantize_time(time))) {
            return m;
        }
        match curve {
            Curve::Linear => TangentMode::Linear,
            Curve::Step => TangentMode::Step,
            Curve::Bezier { .. } => TangentMode::Aligned,
        }
    }

    pub fn set_tangent_mode(&mut self, bone: usize, ch: CurveChannel, time: f32, mode: TangentMode) {
        self.tangent_modes.insert((bone, ch, Self::quantize_time(time)), mode);
    }

    pub fn move_tangent_mode(&mut self, bone: usize, ch: CurveChannel, old_time: f32, new_time: f32) {
        let old_key = (bone, ch, Self::quantize_time(old_time));
        let new_key = (bone, ch, Self::quantize_time(new_time));
        if old_key != new_key
            && let Some(mode) = self.tangent_modes.remove(&old_key)
        {
            self.tangent_modes.insert(new_key, mode);
        }
    }

    pub fn remove_tangent_mode(&mut self, bone: usize, ch: CurveChannel, time: f32) {
        self.tangent_modes.remove(&(bone, ch, Self::quantize_time(time)));
    }
}

// 快捷曲线预设条目
pub struct CurvePreset {
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub curve: Curve,
}

pub const CURVE_PRESETS: &[CurvePreset] = &[
    CurvePreset {
        name_zh: "线性",
        name_en: "Linear",
        curve: Curve::Linear,
    },
    CurvePreset {
        name_zh: "缓入",
        name_en: "Ease In",
        curve: Curve::Bezier { cx1: 0.42, cy1: 0.0, cx2: 1.0, cy2: 1.0 },
    },
    CurvePreset {
        name_zh: "缓出",
        name_en: "Ease Out",
        curve: Curve::EASE_OUT,
    },
    CurvePreset {
        name_zh: "缓入缓出",
        name_en: "Ease InOut",
        curve: Curve::EASE_IN_OUT,
    },
    CurvePreset {
        name_zh: "急停S型",
        name_en: "Smooth S",
        curve: Curve::Bezier { cx1: 0.65, cy1: 0.0, cx2: 0.35, cy2: 1.0 },
    },
    CurvePreset {
        name_zh: "弹性回弹",
        name_en: "Overshoot",
        curve: Curve::OVERSHOOT,
    },
    CurvePreset {
        name_zh: "阶梯",
        name_en: "Constant",
        curve: Curve::Step,
    },
];
