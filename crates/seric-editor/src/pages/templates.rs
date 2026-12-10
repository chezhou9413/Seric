// 首页内置 5 套开箱即用模版工程卡片元数据

use crate::app::builtin_assets::BuiltinSprite;
use crate::ui::svg_icons::SvgIcon;
use seric_plugin_api::SandboxPreset;

// 首页模版卡片展示配置
#[derive(Debug, Clone, Copy)]
pub struct ProjectTemplate {
    pub preset: SandboxPreset,
    pub icon: SvgIcon,
    pub preview: BuiltinSprite,
    pub accent_rgb: [u8; 3],
    pub title_zh: &'static str,
    pub title_en: &'static str,
    pub tag_zh: &'static str,
    pub tag_en: &'static str,
    pub desc_zh: &'static str,
    pub desc_en: &'static str,
}

pub const STARTER_TEMPLATES: &[ProjectTemplate] = &[
    ProjectTemplate {
        preset: SandboxPreset::Blank,
        icon: SvgIcon::Plus,
        preview: BuiltinSprite::BlankMascot,
        accent_rgb: [130, 178, 245],
        title_zh: "空白自由画布",
        title_en: "Blank Canvas",
        tag_zh: "入门",
        tag_en: "Starter",
        desc_zh: "纯净根骨工程，适合从零搭骨或直接导入 PSD / PNG 散图。",
        desc_en: "Minimal root rig for building from scratch or importing PSD/PNG.",
    },
    ProjectTemplate {
        preset: SandboxPreset::HumanoidIk,
        icon: SvgIcon::Ik,
        preview: BuiltinSprite::IkHead,
        accent_rgb: [64, 212, 186],
        title_zh: "双足角色 2-Bone IK",
        title_en: "Humanoid 2-Bone IK",
        tag_zh: "角色动画",
        tag_en: "Character",
        desc_zh: "预置躯干、四肢与双脚 IK 目标骨，拖脚即走、开箱即演。",
        desc_en: "Full humanoid rig with dual foot 2-bone IK targets and idle breathe.",
    },
    ProjectTemplate {
        preset: SandboxPreset::PhysicsPortrait,
        icon: SvgIcon::Physics,
        preview: BuiltinSprite::PortraitHead,
        accent_rgb: [108, 186, 255],
        title_zh: "二次元物理飘带立绘",
        title_en: "Physics Ribbon Portrait",
        tag_zh: "动态立绘",
        tag_en: "Physics",
        desc_zh: "内置双侧三节弹簧物理链与微风摇曳，适合立绘发丝/飘带创作。",
        desc_en: "Dual 3-bone physics chains with wind & inertia for hair and ribbons.",
    },
    ProjectTemplate {
        preset: SandboxPreset::MeshPractice,
        icon: SvgIcon::MeshGrid,
        preview: BuiltinSprite::SoftRibbon,
        accent_rgb: [232, 114, 168],
        title_zh: "柔性网格与蒙皮练习",
        title_en: "Mesh & Weight Lab",
        tag_zh: "网格权重",
        tag_en: "Mesh/Wgt",
        desc_zh: "预置可细分软体网格与三节蒙皮骨链，专为细分/反细分与权重笔刷打造。",
        desc_en: "Subdivided soft ribbon mesh with auto-bound 3-bone skin weights.",
    },
    ProjectTemplate {
        preset: SandboxPreset::ProStudio,
        icon: SvgIcon::Layers,
        preview: BuiltinSprite::ProHead,
        accent_rgb: [152, 134, 246],
        title_zh: "进阶换装与属性驱动工坊",
        title_en: "Pro Skins & Drivers Studio",
        tag_zh: "进阶装配",
        tag_en: "Pro Rig",
        desc_zh: "内置双皮肤叠加、跨插槽链接网格、碰撞框、挂点、层次组与属性驱动器。",
        desc_en: "Multi-skin stack, linked mesh, bounding box, point socket, draw-order group & property driver.",
    },
    ProjectTemplate {
        preset: SandboxPreset::DemoFull,
        icon: SvgIcon::Animate,
        preview: BuiltinSprite::DemoHead,
        accent_rgb: [244, 176, 76],
        title_zh: "丝线灵偶 · 跃起挥斩",
        title_en: "Seric Sprite Full Demo",
        tag_zh: "完整范例",
        tag_en: "Showcase",
        desc_zh: "官方完整骨骼与多段动效演示工程，含完整动作与时间轴关键帧。",
        desc_en: "Official showcase rig with complete action animations and keyframes.",
    },
];
