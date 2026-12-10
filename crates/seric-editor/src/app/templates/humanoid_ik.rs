// 双足角色 2-Bone IK 模板（冒险家少年：双脚 IK 锁地 + 胯部衔接 + 双节物理围巾 + 待机/行走/奔跑三段动画）

use super::{bone, bone_ctrl, build_chain_skinned_mesh, empty_anim, tex_slot};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Animation, Attachment, BlendMode, BoneControl, BoneTrack, Color, Constraint, Curve,
    IkConstraint, KeyframeF32, KeyframeVec2, PhysicsConstraint, SkeletonData, SlotData,
    compile_skeleton,
};

// 构建 16 骨冒险家少年模板；bound=false 用于 IK 教学沙箱（保留围巾物理与完整动作，待学员亲手挂双脚 IK）
pub fn build_humanoid_ik(lang: Language, bound: bool) -> SkeletonData {
    // 骨骼索引（保留 thigh_L=8, shin_L=9, ik_foot_L=12 契约供第 5B 课教学）：
    // 0 root | 1 hip | 2 torso | 3 head | 4 arm_L | 5 forearm_L | 6 arm_R | 7 forearm_R
    // 8 thigh_L | 9 shin_L | 10 thigh_R | 11 shin_R | 12 ik_foot_L | 13 ik_foot_R
    // 14 scarf_1 | 15 scarf_2
    let bones = vec![
        bone("root", None, 30.0, 0.0, -110.0, 0.0),
        bone("hip", Some(0), 22.0, 0.0, 108.0, 90.0),
        bone("torso", Some(1), 60.0, 10.0, 0.0, 0.0),
        bone("head", Some(2), 48.0, 62.0, -1.0, 0.0),
        bone("arm_L", Some(2), 44.0, 53.0, 14.0, 170.0),
        bone("forearm_L", Some(4), 42.0, 42.0, 0.0, 12.0),
        bone("arm_R", Some(2), 44.0, 53.0, -13.0, -168.0),
        bone("forearm_R", Some(6), 42.0, 42.0, 0.0, 14.0),
        bone("thigh_L", Some(1), 54.0, -3.0, 10.0, -172.0),
        bone("shin_L", Some(8), 54.0, 54.0, 0.0, -10.0),
        bone("thigh_R", Some(1), 54.0, -3.0, -10.0, -172.0),
        bone("shin_R", Some(10), 54.0, 54.0, 0.0, -10.0),
        bone_ctrl("ik_foot_L", Some(0), 22.0, -13.0, -2.0, 0.0, BoneControl::ik_target()),
        bone_ctrl("ik_foot_R", Some(0), 22.0, 13.0, -2.0, 0.0, BoneControl::ik_target()),
        bone("scarf_1", Some(2), 36.0, 59.0, 4.0, 138.0),
        bone("scarf_2", Some(14), 36.0, 36.0, 0.0, 10.0),
    ];

    let mut scarf_phy1 = PhysicsConstraint::new_default("Phy_Scarf_Mid".to_string(), 14);
    scarf_phy1.wind = 0.42;
    scarf_phy1.wind_angle = 172.0;
    scarf_phy1.gravity = 0.38;
    scarf_phy1.strength = 36.0;
    scarf_phy1.damping = 0.82;

    let mut scarf_phy2 = PhysicsConstraint::new_default("Phy_Scarf_Tip".to_string(), 15);
    scarf_phy2.wind = 0.62;
    scarf_phy2.wind_angle = 170.0;
    scarf_phy2.gravity = 0.42;
    scarf_phy2.strength = 20.0;
    scarf_phy2.damping = 0.72;
    scarf_phy2.inertia = 0.9;

    let mut constraints = Vec::new();
    if bound {
        constraints.push(Constraint::Ik(IkConstraint {
            name: "IK_Foot_L".to_string(),
            bones: vec![8, 9],
            target_bone: 12,
            mix: 1.0,
            bend_positive: false,
            softness: 2.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }));
        constraints.push(Constraint::Ik(IkConstraint {
            name: "IK_Foot_R".to_string(),
            bones: vec![10, 11],
            target_bone: 13,
            mix: 1.0,
            bend_positive: false,
            softness: 2.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }));
    }
    constraints.push(Constraint::Physics(scarf_phy1));
    constraints.push(Constraint::Physics(scarf_phy2));

    let mut s = SkeletonData {
        name: lang.text("双足角色 IK 模板", "Humanoid IK Template").to_string(),
        bones,
        slots: Vec::new(),
        skins: Vec::new(),
        constraints,
        animations: vec![anim_idle(), anim_walk(), anim_run()],
        textures: vec![
            ensure_texture_asset(1, BuiltinSprite::IkHead),
            ensure_texture_asset(2, BuiltinSprite::IkTorso),
            ensure_texture_asset(3, BuiltinSprite::IkArmUp),
            ensure_texture_asset(4, BuiltinSprite::IkArmLo),
            ensure_texture_asset(5, BuiltinSprite::IkThigh),
            ensure_texture_asset(6, BuiltinSprite::IkShin),
            ensure_texture_asset(7, BuiltinSprite::IkPelvis),
            ensure_texture_asset(8, BuiltinSprite::IkScarfTail),
        ],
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

    // 沿双节围巾骨链构造连续蒙皮流苏围巾，贴合颈部背后随跑动迎风翻飞
    let scarf_mesh = build_chain_skinned_mesh(&s, "scarf_tail", &[14, 15], 12.0, 4.0, 8.0, 8, 2, 8, true);

    let back_tint = Color::new(0.86, 0.88, 0.94, 1.0);
    let full_uv = [0.0, 0.0, 1.0, 1.0];
    let mirror_x = [1.0, 0.0, 0.0, 1.0];
    s.slots = vec![
        SlotData {
            name: "scarf_tail".to_string(),
            bone_index: 14,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(scarf_mesh)),
            extra_attachments: Vec::new(),
        },
        tex_slot("arm_R_lo", 7, 22.0, 0.0, 90.0, 20.0, 56.0, back_tint, 4, mirror_x, BlendMode::Normal),
        tex_slot("arm_R_up", 6, 21.0, 0.0, 90.0, 24.0, 54.0, back_tint, 3, mirror_x, BlendMode::Normal),
        tex_slot("leg_R_shin", 11, 26.0, 6.5, 90.0, 31.0, 65.0, back_tint, 6, full_uv, BlendMode::Normal),
        tex_slot("leg_R_thigh", 10, 26.0, 0.0, 90.0, 25.0, 64.0, back_tint, 5, full_uv, BlendMode::Normal),
        tex_slot("leg_L_shin", 9, 26.0, 6.5, 90.0, 31.0, 65.0, Color::WHITE, 6, full_uv, BlendMode::Normal),
        tex_slot("leg_L_thigh", 8, 26.0, 0.0, 90.0, 25.0, 64.0, Color::WHITE, 5, full_uv, BlendMode::Normal),
        tex_slot("pelvis_hip", 1, 7.0, 0.0, -90.0, 42.0, 38.0, Color::WHITE, 7, full_uv, BlendMode::Normal),
        tex_slot("torso_body", 2, 33.0, 0.0, -90.0, 50.0, 82.0, Color::WHITE, 2, full_uv, BlendMode::Normal),
        tex_slot("head_block", 3, 30.0, -1.0, -90.0, 68.0, 68.0, Color::WHITE, 1, full_uv, BlendMode::Normal),
        tex_slot("arm_L_lo", 5, 22.0, 0.0, 90.0, 20.0, 56.0, Color::WHITE, 4, full_uv, BlendMode::Normal),
        tex_slot("arm_L_up", 4, 21.0, 0.0, 90.0, 24.0, 54.0, Color::WHITE, 3, full_uv, BlendMode::Normal),
    ];

    let _ = compile_skeleton(&mut s);
    s
}

// 动画 1：分层呼吸待机（重心微沉 + 胸腔微扩 + 头部/前臂/围巾延迟跟随）
fn anim_idle() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    empty_anim(
        "Idle",
        1.8,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.9, x: 0.0, y: -4.5, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: -2.5, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                scale: vec![
                    KeyframeVec2 { time: 0.0, x: 1.0, y: 1.0, curve: ease },
                    KeyframeVec2 { time: 0.9, x: 1.02, y: 0.985, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 1.0, y: 1.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 1.0, curve: ease },
                    KeyframeF32 { time: 0.25, value: 2.2, curve: ease },
                    KeyframeF32 { time: 1.15, value: -2.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 1.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: 5.5, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.2, value: -2.0, curve: ease },
                    KeyframeF32 { time: 1.1, value: 5.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: -5.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 7,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.2, value: 2.0, curve: ease },
                    KeyframeF32 { time: 1.1, value: -4.5, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -4.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: 6.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: -4.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    )
}

// 动画 2：标准 IK 步态循环（双脚弧线迈步 + 重心双峰起伏 + 对侧摆臂与肘部跟随）
fn anim_walk() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;
    empty_anim(
        "Walk",
        1.0,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: -5.0, curve: out },
                    KeyframeVec2 { time: 0.25, x: 0.0, y: 2.5, curve: ease },
                    KeyframeVec2 { time: 0.5, x: 0.0, y: -5.0, curve: out },
                    KeyframeVec2 { time: 0.75, x: 0.0, y: 2.5, curve: ease },
                    KeyframeVec2 { time: 1.0, x: 0.0, y: -5.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -5.0, curve: ease },
                    KeyframeF32 { time: 0.25, value: -3.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: -5.0, curve: ease },
                    KeyframeF32 { time: 0.75, value: -3.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: -5.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 4.5, curve: ease },
                    KeyframeF32 { time: 0.25, value: 2.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: 4.5, curve: ease },
                    KeyframeF32 { time: 0.75, value: 2.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 4.5, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 12,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 24.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.25, x: 0.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.5, x: -24.0, y: 1.0, curve: out },
                    KeyframeVec2 { time: 0.75, x: 2.0, y: 18.0, curve: ease },
                    KeyframeVec2 { time: 1.0, x: 24.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 13,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: -24.0, y: 1.0, curve: out },
                    KeyframeVec2 { time: 0.25, x: 2.0, y: 18.0, curve: ease },
                    KeyframeVec2 { time: 0.5, x: 24.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.75, x: 0.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 1.0, x: -24.0, y: 1.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -18.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: 22.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: -18.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 4.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: 22.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 4.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 22.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: -18.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 22.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 7,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 22.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: 4.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 22.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 12.0, curve: ease },
                    KeyframeF32 { time: 0.25, value: 18.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: 12.0, curve: ease },
                    KeyframeF32 { time: 0.75, value: 18.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 12.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    )
}

// 动画 3：元气奔跑循环（大幅摆臂屈肘 + 前倾冲刺 + 围巾高扬）
fn anim_run() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;
    empty_anim(
        "Run",
        0.72,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: -10.0, curve: out },
                    KeyframeVec2 { time: 0.18, x: 0.0, y: 6.0, curve: ease },
                    KeyframeVec2 { time: 0.36, x: 0.0, y: -10.0, curve: out },
                    KeyframeVec2 { time: 0.54, x: 0.0, y: 6.0, curve: ease },
                    KeyframeVec2 { time: 0.72, x: 0.0, y: -10.0, curve: Curve::Linear },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -10.0, curve: ease },
                    KeyframeF32 { time: 0.18, value: -7.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -10.0, curve: ease },
                    KeyframeF32 { time: 0.54, value: -7.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -10.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -7.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -4.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -7.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 14.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 10.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 14.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 12,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 34.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.18, x: -2.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.36, x: -36.0, y: 12.0, curve: out },
                    KeyframeVec2 { time: 0.54, x: 4.0, y: 30.0, curve: ease },
                    KeyframeVec2 { time: 0.72, x: 34.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 13,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: -36.0, y: 12.0, curve: out },
                    KeyframeVec2 { time: 0.18, x: 4.0, y: 30.0, curve: ease },
                    KeyframeVec2 { time: 0.36, x: 34.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.54, x: -2.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.72, x: -36.0, y: 12.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -38.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 44.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -38.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 38.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 52.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 38.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 44.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -38.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 44.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 7,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 52.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 38.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 52.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 26.0, curve: ease },
                    KeyframeF32 { time: 0.18, value: 34.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 26.0, curve: ease },
                    KeyframeF32 { time: 0.54, value: 34.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 26.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    )
}
