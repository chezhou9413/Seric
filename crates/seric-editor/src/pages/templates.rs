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
        desc_zh: "练习位移、旋转和缩放，观察小锦鲤浮沉时的轻微伸缩。",
        desc_en: "Practice moving, turning and scaling a bobbing koi.",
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
        desc_zh: "逐帧查看蓄力、腾空与落地，观察披风、刀光和星芒的时机。",
        desc_en: "Scrub through the leap and landing to study cape, trail and spark timing.",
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
        desc_zh: "切换待机、行走和奔跑，观察双脚 IK、围巾和邮包的节奏。",
        desc_en: "Compare foot IK, scarf motion and satchel swing across idle, walk and run.",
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
        desc_zh: "点头、轻抬手掌，观察发梢、衣袖和掌上游鱼的动作。",
        desc_en: "Watch the hair, sleeves and floating koi follow a nod and a gentle wave.",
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
        desc_zh: "抬手唤起星盘，叠加金冠与绯红礼装，拖动控制骨调整神态。",
        desc_en: "Raise the orrery, combine the crown and crimson skins, and pose the head.",
    },
    ProjectTemplate {
        preset: SandboxPreset::MeshPractice,
        icon: SvgIcon::MeshGrid,
        preview: BuiltinSprite::SoftRibbon,
        accent_rgb: [232, 114, 168],
        title_zh: "鲤鱼旗蒙皮",
        title_en: "Koi Flag Skinning",
        tag_zh: "网格权重",
        tag_en: "Mesh/Wgt",
        desc_zh: "切换微风和阵风，沿三节骨链调整鱼尾的网格权重。",
        desc_en: "Switch between a breeze and a gust, then paint the tail weights.",
    },
];
