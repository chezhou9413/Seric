//首页模板和内置演示共用的封面与简介。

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
        title_zh: "基础变换",
        title_en: "Basic Transforms",
        tag_zh: "入门",
        tag_en: "Starter",
        desc_zh: "用位移、旋转和缩放，让小机器人上下悬浮。",
        desc_en: "Move, rotate and scale a small robot to make it hover.",
    },
    ProjectTemplate {
        preset: SandboxPreset::DemoFull,
        icon: SvgIcon::Animate,
        preview: BuiltinSprite::DemoHead,
        accent_rgb: [244, 176, 76],
        title_zh: "跃起挥斩",
        title_en: "Leaping Slash",
        tag_zh: "完整范例",
        tag_en: "Showcase",
        desc_zh: "拖动时间轴，看练习机器人挥斩时光刃和披风的轨迹。",
        desc_en: "Scrub through the training robot’s leap to follow the blade and cape.",
    },
    ProjectTemplate {
        preset: SandboxPreset::HumanoidIk,
        icon: SvgIcon::Ik,
        preview: BuiltinSprite::IkHead,
        accent_rgb: [64, 212, 186],
        title_zh: "双足行走与奔跑",
        title_en: "Biped Walk and Run",
        tag_zh: "角色动画",
        tag_en: "Character",
        desc_zh: "从行走切到奔跑，对比双脚 IK 的落点和围巾的摆幅。",
        desc_en: "Switch from walk to run to compare foot IK targets and scarf swing.",
    },
    ProjectTemplate {
        preset: SandboxPreset::PhysicsPortrait,
        icon: SvgIcon::Physics,
        preview: BuiltinSprite::PortraitHead,
        accent_rgb: [108, 186, 255],
        title_zh: "立绘物理与表情",
        title_en: "Portrait Physics and Expressions",
        tag_zh: "动态立绘",
        tag_en: "Physics",
        desc_zh: "点头时两侧线缆回摆，招手时掌上的小飞行器升起。",
        desc_en: "Watch the cables sway with a nod and the drone rise above the waving hand.",
    },
    ProjectTemplate {
        preset: SandboxPreset::ProStudio,
        icon: SvgIcon::Layers,
        preview: BuiltinSprite::ProHead,
        accent_rgb: [152, 134, 246],
        title_zh: "换装与属性驱动",
        title_en: "Outfits and Property Drivers",
        tag_zh: "进阶装配",
        tag_en: "Pro Rig",
        desc_zh: "装上天线，换成红色外壳。左右拖动控制骨，让机器人点头。",
        desc_en: "Add an antenna, swap in the red shell and drag the control bone to nod.",
    },
    ProjectTemplate {
        preset: SandboxPreset::MeshPractice,
        icon: SvgIcon::MeshGrid,
        preview: BuiltinSprite::SoftRibbon,
        accent_rgb: [232, 114, 168],
        title_zh: "风向袋蒙皮",
        title_en: "Windsock Skinning",
        tag_zh: "网格权重",
        tag_en: "Mesh/Wgt",
        desc_zh: "调整风向袋的网格权重，对比微风和阵风下的弯曲幅度。",
        desc_en: "Paint weights for three bones and compare the bend in a breeze and a gust.",
    },
];
