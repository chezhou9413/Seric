// 官方默认演示工程「丝线灵偶 · 跃起挥斩」：20 骨关节机甲骑士、双脚 2-Bone IK、连续蒙皮物理披风、内置光剑刀光与星芒粒子及四段动作

use super::{bone, bone_ctrl, build_chain_skinned_mesh, empty_anim, skin_tex_entry, tex_slot};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use seric_core::{
    Animation, Attachment, BlendMode, BoneControl, BoneTrack, Color, Constraint, Curve,
    EventKeyframe, IkConstraint, IkTrack, KeyframeColor, KeyframeF32, KeyframeIk, KeyframeVec2,
    ParticleAttachment, ParticleEmitterShape, ParticlePreset, ParticleSoftShape, ParticleTrack,
    PhysicsConstraint, SkeletonData, Skin, SkinEntry, SlotData, SlotTrack, TrailAttachment,
    TrailPreset, TrailTrack, Vec2, compile_skeleton,
};

// 构建 20 骨关节机甲剑士，彻底消除旧版躯干/腿部分离问题
pub fn build_demo_full() -> SkeletonData {
    // 骨骼索引：
    // 0 根骨骼 | 1 腰胯 | 2 躯干 | 3 头部 | 4 头顶光环
    // 5 后腿 | 6 后小腿 | 7 前腿 | 8 前小腿
    // 9 丝带披风_1 | 10 丝带披风_2 | 11 丝带披风_3
    // 12 后臂 | 13 后前臂 | 14 持剑臂 | 15 持剑前臂 | 16 光剑 | 17 剑气弧光
    // 18 后脚_IK | 19 前脚_IK
    let bones = vec![
        bone("根骨骼", None, 30.0, 0.0, -102.0, 0.0),
        bone("腰胯", Some(0), 20.0, 0.0, 88.0, 90.0),
        bone("躯干", Some(1), 54.0, 12.0, 0.0, 0.0),
        bone("头部", Some(2), 44.0, 52.0, 0.0, 0.0),
        bone("头顶光环", Some(3), 24.0, 54.0, 0.0, 0.0),
        bone("后腿", Some(1), 45.0, -3.0, -10.0, -172.0),
        bone("后小腿", Some(5), 45.0, 45.0, 0.0, -10.0),
        bone("前腿", Some(1), 45.0, -3.0, 10.0, -172.0),
        bone("前小腿", Some(7), 45.0, 45.0, 0.0, -10.0),
        bone("丝带披风_1", Some(2), 46.0, 46.0, 12.0, 125.0),
        bone("丝带披风_2", Some(9), 44.0, 46.0, 0.0, 12.0),
        bone("丝带披风_3", Some(10), 42.0, 44.0, 0.0, 12.0),
        bone("后臂", Some(2), 32.0, 44.0, -15.0, -156.0),
        bone("后前臂", Some(12), 30.0, 32.0, 0.0, 28.0),
        bone("持剑臂", Some(2), 32.0, 44.0, 15.0, 168.0),
        bone("持剑前臂", Some(14), 30.0, 32.0, 0.0, 46.0),
        bone("光剑", Some(15), 98.0, 28.0, 1.0, 24.0),
        bone("剑气弧光", Some(2), 64.0, 34.0, -38.0, -102.0),
        bone_ctrl("后脚_IK", Some(0), 20.0, 16.0, -2.0, 0.0, BoneControl::ik_target()),
        bone_ctrl("前脚_IK", Some(0), 20.0, -14.0, -2.0, 0.0, BoneControl::ik_target()),
    ];

    let textures = vec![
        ensure_texture_asset(1, BuiltinSprite::DemoCape),
        ensure_texture_asset(2, BuiltinSprite::DemoCapeCrimson),
        ensure_texture_asset(3, BuiltinSprite::DemoArmUp),
        ensure_texture_asset(4, BuiltinSprite::DemoArmLo),
        ensure_texture_asset(5, BuiltinSprite::DemoThigh),
        ensure_texture_asset(6, BuiltinSprite::DemoShin),
        ensure_texture_asset(7, BuiltinSprite::DemoPelvis),
        ensure_texture_asset(8, BuiltinSprite::DemoTorso),
        ensure_texture_asset(9, BuiltinSprite::DemoHead),
        ensure_texture_asset(10, BuiltinSprite::DemoHalo),
        ensure_texture_asset(11, BuiltinSprite::DemoSword),
        ensure_texture_asset(12, BuiltinSprite::DemoSwordCrimson),
        ensure_texture_asset(13, BuiltinSprite::DemoSlashArc),
        ensure_texture_asset(14, BuiltinSprite::TrailSlashTex),
    ];

    let mut cape_phy_mid = PhysicsConstraint::new_default("披风物理_中段".to_string(), 10);
    cape_phy_mid.wind = 0.42;
    cape_phy_mid.wind_angle = 175.0;
    cape_phy_mid.gravity = 0.35;
    cape_phy_mid.strength = 32.0;
    cape_phy_mid.damping = 0.80;

    let mut cape_phy_tip = PhysicsConstraint::new_default("披风物理_梢端".to_string(), 11);
    cape_phy_tip.wind = 0.58;
    cape_phy_tip.wind_angle = 172.0;
    cape_phy_tip.gravity = 0.40;
    cape_phy_tip.strength = 18.0;
    cape_phy_tip.damping = 0.72;
    cape_phy_tip.inertia = 0.9;

    // 约束索引：0 IK_后脚 | 1 IK_前脚 | 2 披风物理_中段 | 3 披风物理_梢端
    let constraints = vec![
        Constraint::Ik(IkConstraint {
            name: "IK_后脚".to_string(),
            bones: vec![5, 6],
            target_bone: 18,
            mix: 1.0,
            bend_positive: false,
            softness: 2.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }),
        Constraint::Ik(IkConstraint {
            name: "IK_前脚".to_string(),
            bones: vec![7, 8],
            target_bone: 19,
            mix: 1.0,
            bend_positive: false,
            softness: 2.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }),
        Constraint::Physics(cape_phy_mid),
        Constraint::Physics(cape_phy_tip),
    ];

    let mut s = SkeletonData {
        name: "丝线灵偶 · 跃起挥斩".to_string(),
        bones,
        slots: Vec::new(),
        skins: Vec::new(),
        constraints,
        animations: Vec::new(),
        textures,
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

    // 沿三节披风骨链生成无折痕连续蒙皮披风
    let cape_mesh = build_chain_skinned_mesh(&s, "流光披风", &[9, 10, 11], 20.0, 5.0, 12.0, 12, 3, 1, true);
    let mut cape_crimson = cape_mesh.clone();
    cape_crimson.name = "赤焰披风".to_string();
    cape_crimson.texture_id = 2;

    // 光剑双挂点动态刀光（全局启用，由各动画的 TrailTrack 精确控制起刀开启与收剑截尾）
    let mut sword_trail = TrailAttachment::from_preset("光剑刀光", TrailPreset::SwordSlash);
    sword_trail.tip_a = Vec2::new(16.0, 0.0);
    sword_trail.tip_b = Vec2::new(92.0, 0.0);
    sword_trail.lifetime = 0.28;
    sword_trail.min_step = 1.5;
    sword_trail.subdivisions = 6;
    sword_trail.texture_id = 14;
    sword_trail.enabled = true;

    let mut crimson_trail = sword_trail.clone();
    crimson_trail.name = "赤焰刀光".to_string();
    crimson_trail.color_start = Color::new(1.0, 0.96, 0.78, 1.0);
    crimson_trail.color_mid = Color::new(1.0, 0.42, 0.16, 0.90);
    crimson_trail.color_end = Color::new(0.82, 0.10, 0.14, 0.0);

    // 光剑星芒粒子（沿剑身轻微飘散 + 斩击瞬间爆发 24 颗星火）
    let mut sword_sparks = ParticleAttachment::from_preset("光剑星芒", ParticlePreset::Sparks);
    sword_sparks.x = 62.0;
    sword_sparks.y = 0.0;
    sword_sparks.shape = ParticleEmitterShape::Line { half_length: 30.0 };
    sword_sparks.soft_shape = ParticleSoftShape::Sparkle;
    sword_sparks.world_space = true;
    sword_sparks.max_particles = 96;
    sword_sparks.emit_rate = 6.0;
    sword_sparks.emit_over_distance = 0.12;
    sword_sparks.burst_count = 0;
    sword_sparks.lifetime = 0.55;
    sword_sparks.speed = 65.0;
    sword_sparks.gravity_y = -45.0;
    sword_sparks.size_start = 10.0;
    sword_sparks.size_end = 1.5;
    sword_sparks.color_start = Color::new(0.88, 0.99, 1.0, 1.0);
    sword_sparks.color_mid = Color::new(0.28, 0.80, 1.0, 0.88);
    sword_sparks.color_end = Color::new(0.14, 0.36, 1.0, 0.0);

    let back_tint = Color::new(0.84, 0.87, 0.94, 1.0);
    let full_uv = [0.0, 0.0, 1.0, 1.0];
    let mirror_x = [1.0, 0.0, 0.0, 1.0];

    // 插槽顺序严格按远景 -> 主体 -> 武器 -> 近臂 -> 叠加特效分层
    // 0 流光披风 | 1 后前臂甲 | 2 后上臂甲 | 3 后小腿甲 | 4 后大腿甲 | 5 前小腿甲 | 6 前大腿甲
    // 7 腰胯护甲 | 8 躯干主体 | 9 圣环光晕 | 10 头盔主体
    // 11 苍蓝光剑 | 12 光剑刀光 | 13 持剑前臂甲 | 14 持剑上臂甲 | 15 剑气弧光 | 16 光剑星芒
    s.slots = vec![
        SlotData {
            name: "流光披风".to_string(),
            bone_index: 9,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(cape_mesh)),
            extra_attachments: Vec::new(),
        },
        tex_slot("后前臂甲", 13, 15.0, 0.0, 90.0, 22.0, 42.0, back_tint, 4, mirror_x, BlendMode::Normal),
        tex_slot("后上臂甲", 12, 15.0, 0.0, 90.0, 24.0, 42.0, back_tint, 3, mirror_x, BlendMode::Normal),
        tex_slot("后小腿甲", 6, 23.5, 4.5, 90.0, 31.0, 55.0, back_tint, 6, full_uv, BlendMode::Normal),
        tex_slot("后大腿甲", 5, 22.0, 0.0, 90.0, 29.0, 52.0, back_tint, 5, full_uv, BlendMode::Normal),
        tex_slot("前小腿甲", 8, 23.5, 4.5, 90.0, 31.0, 55.0, Color::WHITE, 6, full_uv, BlendMode::Normal),
        tex_slot("前大腿甲", 7, 22.0, 0.0, 90.0, 29.0, 52.0, Color::WHITE, 5, full_uv, BlendMode::Normal),
        tex_slot("腰胯护甲", 1, 4.0, 0.0, -90.0, 46.0, 38.0, Color::WHITE, 7, full_uv, BlendMode::Normal),
        tex_slot("躯干主体", 2, 28.0, 0.0, -90.0, 50.0, 70.0, Color::WHITE, 8, full_uv, BlendMode::Normal),
        tex_slot("圣环光晕", 4, 4.0, 2.0, 0.0, 52.0, 52.0, Color::WHITE, 10, full_uv, BlendMode::Additive),
        tex_slot("头盔主体", 3, 26.0, 0.0, -90.0, 60.0, 60.0, Color::WHITE, 9, full_uv, BlendMode::Normal),
        tex_slot("苍蓝光剑", 16, 36.0, 0.0, 0.0, 114.0, 41.0, Color::WHITE, 11, full_uv, BlendMode::Normal),
        SlotData {
            name: "光剑刀光".to_string(),
            bone_index: 16,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Additive,
            visible: true,
            attachment: Some(Attachment::Trail(sword_trail)),
            extra_attachments: Vec::new(),
        },
        tex_slot("持剑前臂甲", 15, 15.0, 0.0, 90.0, 22.0, 42.0, Color::WHITE, 4, full_uv, BlendMode::Normal),
        tex_slot("持剑上臂甲", 14, 15.0, 0.0, 90.0, 24.0, 42.0, Color::WHITE, 3, full_uv, BlendMode::Normal),
        {
            let mut slash = tex_slot("剑气弧光", 17, 24.0, 0.0, 0.0, 142.0, 102.0, Color::WHITE, 13, full_uv, BlendMode::Additive);
            slash.color = Color::new(1.0, 1.0, 1.0, 0.0);
            slash
        },
        SlotData {
            name: "光剑星芒".to_string(),
            bone_index: 16,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Additive,
            visible: true,
            attachment: Some(Attachment::Particle(sword_sparks)),
            extra_attachments: Vec::new(),
        },
    ];

    s.skins = vec![
        Skin {
            name: "苍蓝光刃（默认）".to_string(),
            entries: Vec::new(),
            bones: Vec::new(),
            constraints: Vec::new(),
        },
        Skin {
            name: "炽焰赤刃".to_string(),
            entries: vec![
                SkinEntry { slot_index: 0, attachment: Attachment::Mesh(cape_crimson) },
                skin_tex_entry(11, "炽焰赤刃", 36.0, 0.0, 0.0, 116.0, 34.0, 12, full_uv),
                SkinEntry { slot_index: 12, attachment: Attachment::Trail(crimson_trail) },
            ],
            bones: Vec::new(),
            constraints: Vec::new(),
        },
    ];

    s.animations = vec![
        anim_jump_slash(),
        anim_idle(),
        anim_spin_dance(),
        anim_run(),
    ];

    let _ = compile_skeleton(&mut s);
    s
}

// 动作 1：跃起挥斩（IK 深蹲蓄力 -> 腾空收腿 -> 举剑下劈 + 刀光/剑气/星芒爆发 -> 弹性屈膝落地）
fn anim_jump_slash() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;
    let inc = Curve::Bezier { cx1: 0.42, cy1: 0.0, cx2: 1.0, cy2: 1.0 };

    let mut a = empty_anim(
        "跃起挥斩",
        1.8,
        vec![
            // 腰胯：全程统领上半身与双腿，绝不脱离
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.28, x: -4.0, y: -18.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: 6.0, y: 62.0, curve: ease },
                    KeyframeVec2 { time: 0.80, x: 10.0, y: 50.0, curve: inc },
                    KeyframeVec2 { time: 1.06, x: 4.0, y: -16.0, curve: ease },
                    KeyframeVec2 { time: 1.38, x: 0.0, y: 2.0, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: -10.0, curve: out },
                    KeyframeF32 { time: 0.56, value: 8.0, curve: ease },
                    KeyframeF32 { time: 0.78, value: -16.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: -10.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 躯干前倾发力与收招回正
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: -10.0, curve: out },
                    KeyframeF32 { time: 0.54, value: 14.0, curve: out },
                    KeyframeF32 { time: 0.74, value: -20.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: -8.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 头部紧盯前方斩击落点
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: 12.0, curve: ease },
                    KeyframeF32 { time: 0.56, value: -10.0, curve: ease },
                    KeyframeF32 { time: 0.76, value: 16.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: 8.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 头顶光环呼吸自旋
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Linear },
                    KeyframeF32 { time: 1.8, value: 360.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 后脚 IK：蓄力稳踏 -> 空中后收屈膝 -> 落地撑住
            BoneTrack {
                bone_index: 18,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.28, x: 4.0, y: 0.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: 14.0, y: 54.0, curve: ease },
                    KeyframeVec2 { time: 0.80, x: 18.0, y: 40.0, curve: inc },
                    KeyframeVec2 { time: 1.04, x: 6.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 前脚 IK：蓄力稳踏 -> 空中前收提膝 -> 稳健落地
            BoneTrack {
                bone_index: 19,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.28, x: -4.0, y: 0.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: -12.0, y: 44.0, curve: ease },
                    KeyframeVec2 { time: 0.80, x: -6.0, y: 34.0, curve: inc },
                    KeyframeVec2 { time: 1.04, x: -4.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 后臂保持平衡张开
            BoneTrack {
                bone_index: 12,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: -26.0, curve: out },
                    KeyframeF32 { time: 0.56, value: 48.0, curve: ease },
                    KeyframeF32 { time: 0.78, value: -42.0, curve: ease },
                    KeyframeF32 { time: 1.08, value: -18.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 13,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.56, value: 24.0, curve: ease },
                    KeyframeF32 { time: 0.78, value: 12.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 持剑上臂 + 前臂 + 光剑三段鞭打挥斩（高举过顶蓄力 -> 过顶饱满大弧 -> 凌厉正前方下劈 -> 落地缓冲收剑）
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: 42.0, curve: out },
                    KeyframeF32 { time: 0.50, value: 210.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.60, value: 130.0, curve: out },
                    KeyframeF32 { time: 0.72, value: 46.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: 18.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 15,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: 14.0, curve: out },
                    KeyframeF32 { time: 0.50, value: 18.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.60, value: -8.0, curve: out },
                    KeyframeF32 { time: 0.72, value: -34.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: -10.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 16,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.50, value: 22.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.60, value: 4.0, curve: out },
                    KeyframeF32 { time: 0.72, value: -18.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: -6.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 披风根部随跳跃与挥斩飞扬
            BoneTrack {
                bone_index: 9,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: -12.0, curve: out },
                    KeyframeF32 { time: 0.60, value: 28.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: -16.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 剑气弧光随挥斩瞬间放大扫过
            BoneTrack {
                bone_index: 17,
                rotate: vec![
                    KeyframeF32 { time: 0.56, value: 38.0, curve: out },
                    KeyframeF32 { time: 0.88, value: -28.0, curve: Curve::Linear },
                ],
                scale: vec![
                    KeyframeVec2 { time: 0.56, x: 0.72, y: 0.72, curve: out },
                    KeyframeVec2 { time: 0.68, x: 1.18, y: 1.18, curve: ease },
                    KeyframeVec2 { time: 0.92, x: 1.02, y: 0.86, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );

    // 剑气弧光显隐色轨（插槽 15）
    a.slot_tracks.push(SlotTrack {
        slot_index: 15,
        color: vec![
            KeyframeColor { time: 0.0, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Step },
            KeyframeColor { time: 0.56, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: out },
            KeyframeColor { time: 0.64, color: Color::new(1.0, 1.0, 1.0, 0.95), curve: ease },
            KeyframeColor { time: 0.90, color: Color::new(0.45, 0.85, 1.0, 0.0), curve: Curve::Linear },
        ],
        ..Default::default()
    });

    // 动态刀光精准在出剑起刀 0.48s 开启、收剑 0.88s 切断（杜绝回摆拉丝）
    a.trail_tracks.push(TrailTrack {
        slot_index: 12,
        active: vec![
            KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step },
            KeyframeF32 { time: 0.48, value: 1.0, curve: Curve::Step },
            KeyframeF32 { time: 0.88, value: 0.0, curve: Curve::Step },
        ],
    });

    // 斩击命中瞬间爆发 24 颗苍蓝星芒粒子
    a.particle_tracks.push(ParticleTrack {
        slot_index: 16,
        rate_scale: vec![
            KeyframeF32 { time: 0.0, value: 0.6, curve: Curve::Step },
            KeyframeF32 { time: 0.50, value: 2.2, curve: ease },
            KeyframeF32 { time: 0.95, value: 0.6, curve: Curve::Linear },
        ],
        burst: vec![KeyframeF32 { time: 0.65, value: 24.0, curve: Curve::Step }],
    });

    a.events = vec![
        EventKeyframe {
            time: 0.65,
            name: "slash_hit".to_string(),
            int_value: 1,
            float_value: 1.0,
            string_value: "heavy".to_string(),
        },
        EventKeyframe {
            time: 1.04,
            name: "land".to_string(),
            int_value: 0,
            float_value: 0.8,
            string_value: "dust".to_string(),
        },
    ];
    a
}

// 动作 2：待机呼吸（双脚 IK 稳踏地面，腰胯随呼吸微沉屈膝，胸/头/持剑手逐层错拍呼吸）
fn anim_idle() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let mut a = empty_anim(
        "待机呼吸",
        2.0,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.0, x: 0.0, y: -4.5, curve: ease },
                    KeyframeVec2 { time: 2.0, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: -2.6, curve: ease },
                    KeyframeF32 { time: 2.0, value: 0.0, curve: Curve::Linear },
                ],
                scale: vec![
                    KeyframeVec2 { time: 0.0, x: 1.0, y: 1.0, curve: ease },
                    KeyframeVec2 { time: 1.0, x: 1.022, y: 0.985, curve: ease },
                    KeyframeVec2 { time: 2.0, x: 1.0, y: 1.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 1.2, curve: ease },
                    KeyframeF32 { time: 0.25, value: 2.5, curve: ease },
                    KeyframeF32 { time: 1.25, value: -2.2, curve: ease },
                    KeyframeF32 { time: 2.0, value: 1.2, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Linear },
                    KeyframeF32 { time: 2.0, value: 360.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 9,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -4.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 6.0, curve: ease },
                    KeyframeF32 { time: 2.0, value: -4.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 12,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: -5.5, curve: ease },
                    KeyframeF32 { time: 2.0, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 6.0, curve: ease },
                    KeyframeF32 { time: 2.0, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 15,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.2, value: -2.0, curve: ease },
                    KeyframeF32 { time: 1.2, value: 5.0, curve: ease },
                    KeyframeF32 { time: 2.0, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 16,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: -4.5, curve: ease },
                    KeyframeF32 { time: 2.0, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );
    a.slot_tracks.push(SlotTrack {
        slot_index: 15,
        color: vec![KeyframeColor { time: 0.0, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Step }],
        ..Default::default()
    });
    a.trail_tracks.push(TrailTrack {
        slot_index: 12,
        active: vec![KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step }],
    });
    a
}

// 动作 3：流光旋舞（腰胯整体 360° 腾空回旋，空中通过 IkTrack 平滑释放双脚 IK，全身一体回旋绝不散架）
fn anim_spin_dance() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;

    let mut a = empty_anim(
        "流光旋舞",
        1.5,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.20, x: 0.0, y: -14.0, curve: out },
                    KeyframeVec2 { time: 0.72, x: 0.0, y: 50.0, curve: ease },
                    KeyframeVec2 { time: 1.22, x: 0.0, y: -12.0, curve: ease },
                    KeyframeVec2 { time: 1.50, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.22, value: -12.0, curve: ease },
                    KeyframeF32 { time: 1.18, value: -360.0, curve: ease },
                    KeyframeF32 { time: 1.50, value: -360.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 空中双膝微收，与腰胯同步旋转呈漂亮凌空卷身姿态
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    KeyframeF32 { time: 0.20, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 26.0, curve: ease },
                    KeyframeF32 { time: 1.22, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.20, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -44.0, curve: ease },
                    KeyframeF32 { time: 1.22, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 7,
                rotate: vec![
                    KeyframeF32 { time: 0.20, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 18.0, curve: ease },
                    KeyframeF32 { time: 1.22, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 8,
                rotate: vec![
                    KeyframeF32 { time: 0.20, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -38.0, curve: ease },
                    KeyframeF32 { time: 1.22, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 持剑臂展平划出完整 360° 光环刀光
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.24, value: 78.0, curve: ease },
                    KeyframeF32 { time: 1.16, value: 78.0, curve: ease },
                    KeyframeF32 { time: 1.50, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 15,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.24, value: -38.0, curve: ease },
                    KeyframeF32 { time: 1.16, value: -38.0, curve: ease },
                    KeyframeF32 { time: 1.50, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 12,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.24, value: -55.0, curve: ease },
                    KeyframeF32 { time: 1.16, value: -55.0, curve: ease },
                    KeyframeF32 { time: 1.50, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Linear },
                    KeyframeF32 { time: 1.50, value: 360.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );

    // 凌空回旋阶段平滑释放双脚 IK，落地前平滑恢复踩地锁脚
    for ci in [0usize, 1usize] {
        a.ik_tracks.push(IkTrack {
            constraint_index: ci,
            keys: vec![
                KeyframeIk { time: 0.0, mix: 1.0, softness: 2.0, bend_positive: false, compress: false, stretch: false, curve: Curve::Linear },
                KeyframeIk { time: 0.20, mix: 1.0, softness: 2.0, bend_positive: false, compress: false, stretch: false, curve: ease },
                KeyframeIk { time: 0.28, mix: 0.0, softness: 2.0, bend_positive: false, compress: false, stretch: false, curve: Curve::Linear },
                KeyframeIk { time: 1.12, mix: 0.0, softness: 2.0, bend_positive: false, compress: false, stretch: false, curve: ease },
                KeyframeIk { time: 1.22, mix: 1.0, softness: 2.0, bend_positive: false, compress: false, stretch: false, curve: Curve::Linear },
            ],
        });
    }

    a.slot_tracks.push(SlotTrack {
        slot_index: 15,
        color: vec![KeyframeColor { time: 0.0, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Step }],
        ..Default::default()
    });
    a.trail_tracks.push(TrailTrack {
        slot_index: 12,
        active: vec![
            KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step },
            KeyframeF32 { time: 0.24, value: 1.0, curve: Curve::Step },
            KeyframeF32 { time: 1.14, value: 0.0, curve: Curve::Step },
        ],
    });
    a
}

// 动作 4：疾风奔跑（前倾凌厉奔跑步态 + 剑刃后曳 + 披风迎风飞扬）
fn anim_run() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;

    let mut a = empty_anim(
        "疾风奔跑",
        0.72,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: -9.0, curve: out },
                    KeyframeVec2 { time: 0.18, x: 0.0, y: 5.0, curve: ease },
                    KeyframeVec2 { time: 0.36, x: 0.0, y: -9.0, curve: out },
                    KeyframeVec2 { time: 0.54, x: 0.0, y: 5.0, curve: ease },
                    KeyframeVec2 { time: 0.72, x: 0.0, y: -9.0, curve: Curve::Linear },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -12.0, curve: ease },
                    KeyframeF32 { time: 0.18, value: -9.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -12.0, curve: ease },
                    KeyframeF32 { time: 0.54, value: -9.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -12.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -8.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -5.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -8.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 14.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 11.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 14.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 后脚 IK 步态弧线
            BoneTrack {
                bone_index: 18,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 24.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.18, x: -4.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.36, x: -34.0, y: 8.0, curve: out },
                    KeyframeVec2 { time: 0.54, x: -2.0, y: 24.0, curve: ease },
                    KeyframeVec2 { time: 0.72, x: 24.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 前脚 IK 半周期反相
            BoneTrack {
                bone_index: 19,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: -26.0, y: 8.0, curve: out },
                    KeyframeVec2 { time: 0.18, x: 4.0, y: 24.0, curve: ease },
                    KeyframeVec2 { time: 0.36, x: 30.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.54, x: 2.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.72, x: -26.0, y: 8.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 后臂前后有力摆动
            BoneTrack {
                bone_index: 12,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 30.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -34.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 30.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 13,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 26.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 12.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 26.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 持剑臂向后微压曳剑冲刺
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -34.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -18.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -34.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 15,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -16.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -6.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -16.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 16,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -12.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -6.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -12.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 9,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 22.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 32.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 22.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );
    a.slot_tracks.push(SlotTrack {
        slot_index: 15,
        color: vec![KeyframeColor { time: 0.0, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Step }],
        ..Default::default()
    });
    a.trail_tracks.push(TrailTrack {
        slot_index: 12,
        active: vec![KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step }],
    });
    a
}
