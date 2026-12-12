// 内置商业级模版工程与教程沙箱骨架生成器入口及共享构网/装配工具

mod assembly;
mod demo_full;
mod humanoid_ik;
mod motion;
mod portrait_motion;
mod portrait_parts;
mod portraits;

pub use demo_full::build_demo_full;

use super::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Animation, Attachment, BlendMode, BoneControl, BoneData, BonePose, BoneTrack, Color,
    Curve, InheritMode, KeyframeF32, KeyframeVec2, RegionAttachment, SkeletonData,
    SkeletonInstance, SlotData, auto_bind_mesh_weights_opts, compile_skeleton,
    region_to_mesh,
};
use seric_plugin_api::SandboxPreset;

// 根据预设类型构建可立即渲染与编辑的骨架工程（供首页模版与教程沙箱复用）
pub fn build_template_skeleton(preset: SandboxPreset, lang: Language) -> SkeletonData {
    match preset {
        SandboxPreset::Blank => build_blank(lang),
        SandboxPreset::HumanoidIk | SandboxPreset::RetargetLab => humanoid_ik::build_humanoid_ik(lang, true),
        SandboxPreset::IkRigging => humanoid_ik::build_humanoid_ik(lang, false),
        SandboxPreset::PhysicsPortrait => portraits::build_physics_portrait(lang),
        SandboxPreset::RibbonRigging => {
            let mut ribbon = build_mesh_practice(lang, true);
            // 只摆动固定端，后两节的拖尾由学员建立的物理约束驱动
            ribbon.animations.truncate(1);
            ribbon.animations[0].bone_tracks.retain(|track| track.bone_index == 1);
            ribbon
        }
        SandboxPreset::MeshPractice => build_mesh_practice(lang, true),
        SandboxPreset::SkinningPractice => build_mesh_practice(lang, false),
        SandboxPreset::ProStudio => portraits::build_pro_studio(lang),
        SandboxPreset::SwordEffects => {
            let mut skeleton = demo_full::build_demo_full();
            for slot in &mut skeleton.slots {
                if matches!(slot.attachment, Some(Attachment::Particle(_) | Attachment::Trail(_))) || slot.name == "剑气弧光" {
                    slot.visible = false;
                }
            }
            skeleton
        }
        SandboxPreset::DemoFull | SandboxPreset::None => demo_full::build_demo_full(),
    }
}

//为特效和起步画布建立区域附件。
#[allow(clippy::too_many_arguments)]
pub(super) fn tex_slot(
    name: &str,
    bone_index: usize,
    x: f32,
    y: f32,
    rotation: f32,
    w: f32,
    h: f32,
    col: Color,
    texture_id: u32,
    uv: [f32; 4],
    blend_mode: BlendMode,
) -> SlotData {
    SlotData {
        name: name.to_string(),
        bone_index,
        color: Color::WHITE,
        dark_color: Color::BLACK_ZERO,
        blend_mode,
        visible: true,
        attachment: Some(Attachment::Region(RegionAttachment {
            name: name.to_string(),
            x,
            y,
            rotation,
            width: w,
            height: h,
            color: col,
            texture_id,
            uv,
            sequence: None,
        })),
        extra_attachments: Vec::new(),
    }
}

//创建指定装配姿势的骨骼。
pub(super) fn bone(name: &str, parent: Option<usize>, len: f32, x: f32, y: f32, rot: f32) -> BoneData {
    BoneData {
        name: name.to_string(),
        parent,
        length: len,
        inherit: InheritMode::Normal,
        setup: BonePose {
            x,
            y,
            rotation: rot,
            scale_x: 1.0,
            scale_y: 1.0,
            shear_x: 0.0,
            shear_y: 0.0,
        },
        control: None,
    }
}

pub(super) fn bone_ctrl(
    name: &str,
    parent: Option<usize>,
    len: f32,
    x: f32,
    y: f32,
    rot: f32,
    control: BoneControl,
) -> BoneData {
    let mut b = bone(name, parent, len, x, y, rot);
    b.control = Some(control);
    b
}

pub(super) fn empty_anim(name: &str, duration: f32, bone_tracks: Vec<BoneTrack>) -> Animation {
    Animation {
        name: name.to_string(),
        duration,
        bone_tracks,
        slot_tracks: Vec::new(),
        deform_tracks: Vec::new(),
        ik_tracks: Vec::new(),
        transform_tracks: Vec::new(),
        path_tracks: Vec::new(),
        physics_tracks: Vec::new(),
        particle_tracks: Vec::new(),
        trail_tracks: Vec::new(),
        blend_pad_tracks: Vec::new(),
        draw_order: Vec::new(),
        events: Vec::new(),
    }
}

//小锦鲤的起步画布用于练习平移、旋转和缩放。
fn build_blank(lang: Language) -> SkeletonData {
    let ease = Curve::EASE_IN_OUT;
    let idle = empty_anim(
        "Idle",
        1.6,
        vec![BoneTrack {
            bone_index: 1,
            translate: vec![
                KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                KeyframeVec2 { time: 0.4, x: 0.0, y: -3.0, curve: ease },
                KeyframeVec2 { time: 0.9, x: 0.0, y: 6.5, curve: ease },
                KeyframeVec2 { time: 1.6, x: 0.0, y: 0.0, curve: Curve::Linear },
            ],
            rotate: vec![
                KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                KeyframeF32 { time: 0.4, value: -3.5, curve: ease },
                KeyframeF32 { time: 1.0, value: 3.5, curve: ease },
                KeyframeF32 { time: 1.6, value: 0.0, curve: Curve::Linear },
            ],
            scale: vec![
                KeyframeVec2 { time: 0.0, x: 1.0, y: 1.0, curve: ease },
                KeyframeVec2 { time: 0.4, x: 0.96, y: 1.045, curve: ease },
                KeyframeVec2 { time: 0.9, x: 1.045, y: 0.965, curve: ease },
                KeyframeVec2 { time: 1.6, x: 1.0, y: 1.0, curve: Curve::Linear },
            ],
            ..Default::default()
        }],
    );

    let texture = ensure_texture_asset(1, BuiltinSprite::BlankMascot);
    let mut s = SkeletonData {
        name: lang.text("基础变换", "Basic Transforms").to_string(),
        bones: vec![
            bone("root", None, 40.0, 0.0, -40.0, 0.0),
            bone("body", Some(0), 70.0, 0.0, 0.0, 90.0),
        ],
        slots: vec![tex_slot(
            "body_block",
            1,
            46.0,
            0.0,
            -90.0,
            100.0 * texture.width as f32 / texture.height as f32,
            100.0,
            Color::WHITE,
            1,
            [0.0, 0.0, 1.0, 1.0],
            BlendMode::Normal,
        )],
        skins: Vec::new(),
        constraints: Vec::new(),
        animations: vec![idle],
        textures: vec![texture],
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        blend_pads: Vec::new(),
        state_machine: None,
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);
    s
}

//鲤鱼旗的三节骨链从旗口连到旗尾，刷权重课程从未绑定状态开始。
fn build_mesh_practice(lang: Language, bound: bool) -> SkeletonData {
    let bones = vec![
        bone("root", None, 28.0, -108.0, 0.0, 0.0),
        bone("seg_1", Some(0), 72.0, 0.0, 0.0, 0.0),
        bone("seg_2", Some(1), 72.0, 72.0, 0.0, 0.0),
        bone("seg_3", Some(2), 72.0, 72.0, 0.0, 0.0),
    ];
    let texture = ensure_texture_asset(1, BuiltinSprite::SoftRibbon);
    let reg = RegionAttachment {
        name: "soft_ribbon".to_string(),
        x: 112.0,
        y: 0.0,
        rotation: 0.0,
        width: 248.0,
        height: 248.0 * texture.height as f32 / texture.width as f32,
        color: Color::WHITE,
        texture_id: 1,
        uv: [0.0, 0.0, 1.0, 1.0],
        sequence: None,
    };
    let mut mesh = region_to_mesh(&reg, 8, 3);

    let ease = Curve::EASE_IN_OUT;
    let wave = empty_anim(
        "Wave",
        1.8,
        vec![
            BoneTrack {
                bone_index: 1,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -13.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: 13.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: -13.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 10.0, curve: ease },
                    KeyframeF32 { time: 0.3, value: 18.0, curve: ease },
                    KeyframeF32 { time: 1.2, value: -18.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 10.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -12.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: -22.0, curve: ease },
                    KeyframeF32 { time: 1.4, value: 22.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: -12.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );

    let mut s = SkeletonData {
        name: lang.text("鲤鱼旗蒙皮", "Koi Flag Skinning").to_string(),
        bones,
        slots: vec![SlotData {
            name: "soft_ribbon".to_string(),
            bone_index: 1,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(mesh.clone())),
            extra_attachments: Vec::new(),
        }],
        skins: Vec::new(),
        constraints: Vec::new(),
        animations: vec![wave],
        textures: vec![texture],
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        blend_pads: Vec::new(),
        state_machine: None,
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);

    let mut inst = SkeletonInstance::new(&s);
    inst.set_animation(&s, None, false);
    inst.evaluate_at(&s, 0.0);
    let bone_lengths: Vec<f32> = s.bones.iter().map(|b| b.length).collect();
    if bound {
        //阵风先吹动旗口，尾部晚半拍反向回弹。
        s.animations.push(empty_anim("Gust", 2.4, vec![
            motion::turn(1, &[(0.0, -6.0), (0.38, 11.0), (0.92, -5.0), (1.32, 4.0), (2.4, -6.0)]),
            motion::turn(2, &[(0.0, 4.0), (0.20, -13.0), (0.64, 16.0), (1.16, -12.0), (1.67, 8.0), (2.4, 4.0)]),
            motion::turn(3, &[(0.0, -3.0), (0.46, -19.0), (0.90, 24.0), (1.40, -17.0), (1.94, 11.0), (2.4, -3.0)]),
        ]));
        auto_bind_mesh_weights_opts(&mut mesh, 1, &[1, 2, 3], &bone_lengths, &inst.world_transforms, 3, 2.2);
    }
    s.slots[0].attachment = Some(Attachment::Mesh(mesh));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_starter_templates_build_cleanly() {
        let presets = [
            SandboxPreset::Blank,
            SandboxPreset::HumanoidIk,
            SandboxPreset::IkRigging,
            SandboxPreset::PhysicsPortrait,
            SandboxPreset::RibbonRigging,
            SandboxPreset::MeshPractice,
            SandboxPreset::SkinningPractice,
            SandboxPreset::ProStudio,
            SandboxPreset::RetargetLab,
            SandboxPreset::DemoFull,
        ];
        for preset in presets {
            let s = build_template_skeleton(preset, Language::ZhCn);
            assert!(!s.bones.is_empty(), "{preset:?} 缺少骨骼");
            assert!(!s.slots.is_empty(), "{preset:?} 缺少插槽");
            assert!(!s.textures.is_empty(), "{preset:?} 缺少内置贴图");
            assert!(!s.animations.is_empty(), "{preset:?} 缺少内置动画");
            // 校验所有动画在首中尾三帧都能安全求值且无越界
            let mut inst = SkeletonInstance::new(&s);
            for (ai, anim) in s.animations.iter().enumerate() {
                inst.set_animation(&s, Some(ai), true);
                for frac in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
                    inst.evaluate_at(&s, anim.duration * frac);
                }
            }
        }
    }
}
