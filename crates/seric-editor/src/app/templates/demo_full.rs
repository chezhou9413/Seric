//分件骨架、披风蒙皮与四段演示动作。

use super::motion::{blink, foot, turn};
use super::assembly::{far, fitted, layer, strip};
use super::{bone, bone_ctrl, empty_anim, tex_slot};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use seric_core::{
    Animation, Attachment, BlendMode, BoneControl, BoneTrack, Color, Constraint, Curve,
    EventKeyframe, IkConstraint, IkTrack, KeyframeColor, KeyframeF32, KeyframeIk, KeyframeVec2,
    ParticleAttachment, ParticleEmitterShape, ParticlePreset, ParticleSoftShape, ParticleTrack,
    PhysicsConstraint, SkeletonData, Skin, SkinEntry, SlotData, SlotTrack, TrailAttachment,
    TrailPreset, TrailTrack, Vec2, compile_skeleton,
};

//组装双足 IK、手腕、发羽和腰穗，保留教学用骨骼编号。
pub fn build_demo_full() -> SkeletonData {
    //左右对应邮差的 L、R 两侧，脚部控制骨排在脚掌之前供重定向匹配。
    // 0 根骨骼 | 1 骨盆 | 2 躯干 | 3 头部 | 4 头顶光环
    // 5 右大腿 | 6 右小腿 | 7 左大腿 | 8 左小腿
    // 9 丝带披风_1 | 10 丝带披风_2 | 11 丝带披风_3
    // 12 右上臂 | 13 右前臂 | 14 左上臂 | 15 左前臂 | 16 光剑 | 17 剑气弧光
    // 18 右脚_IK | 19 左脚_IK | 20–21 手腕 | 22–23 脚掌 | 24 发羽 | 25 腰穗
    let bones = vec![
        bone("根骨骼", None, 30.0, 0.0, -102.0, 0.0),
        bone("骨盆", Some(0), 20.0, 0.0, 105.0, 90.0),
        bone("躯干", Some(1), 54.0, 11.0, 0.0, -4.0),
        bone("头部", Some(2), 33.0, 51.5, 2.0, 3.0),
        bone("头顶光环", Some(3), 19.0, 15.0, 0.0, 0.0),
        bone("右大腿", Some(1), 55.0, 0.0, -10.0, -158.4),
        bone("右小腿", Some(5), 54.0, 55.0, 0.0, -17.7),
        bone("左大腿", Some(1), 55.0, 0.0, 10.0, -180.6),
        bone("左小腿", Some(7), 54.0, 55.0, 0.0, -21.5),
        bone("丝带披风_1", Some(2), 44.0, 48.0, 11.0, 138.0),
        bone("丝带披风_2", Some(9), 45.0, 44.0, 0.0, 5.0),
        bone("丝带披风_3", Some(10), 45.0, 45.0, 0.0, 5.0),
        bone("右上臂", Some(2), 32.0, 43.0, -11.0, -152.0),
        bone("右前臂", Some(12), 27.0, 32.0, 0.0, 21.0),
        bone("左上臂", Some(2), 32.0, 43.0, 14.0, 170.0),
        bone("左前臂", Some(14), 27.0, 32.0, 0.0, 81.0),
        bone("光剑", Some(21), 94.0, 6.0, 1.0, 56.0),
        bone("剑气弧光", Some(2), 64.0, 34.0, -38.0, -102.0),
        bone_ctrl("右脚_IK", Some(0), 20.0, 34.0, 0.0, 0.0, BoneControl::ik_target()),
        bone_ctrl("左脚_IK", Some(0), 20.0, -31.0, 0.0, 0.0, BoneControl::ik_target()),
        bone("右手腕", Some(13), 11.0, 27.0, 0.0, 0.0),
        bone("左手腕", Some(15), 11.0, 27.0, 0.0, 0.0),
        foot("右脚掌", 6, 54.0),
        foot("左脚掌", 8, 54.0),
        bone("发羽", Some(3), 31.0, 16.0, 14.0, 138.0),
        bone("腰穗", Some(1), 28.0, 10.0, -7.0, 167.0),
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
        ensure_texture_asset(15, BuiltinSprite::DemoBlink),
        ensure_texture_asset(16, BuiltinSprite::DemoHand),
        ensure_texture_asset(17, BuiltinSprite::DemoBoot),
        ensure_texture_asset(18, BuiltinSprite::DemoPlume),
        ensure_texture_asset(19, BuiltinSprite::DemoTassel),
        ensure_texture_asset(20, BuiltinSprite::DemoFarArm),
        ensure_texture_asset(21, BuiltinSprite::DemoFarThigh),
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

    // 约束索引：0 IK_右脚 | 1 IK_左脚 | 2 披风物理_中段 | 3 披风物理_梢端
    let constraints = vec![
        Constraint::Ik(IkConstraint {
            name: "IK_右脚".to_string(),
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
            name: "IK_左脚".to_string(),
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
        name: "跃起挥斩".to_string(),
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
    let t = &s.textures;
    let cape_crimson = strip(&s, "赤焰披风", &[9, 10, 11], &t[1], [5.0, 7.0]);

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

    let full_uv = [0.0, 0.0, 1.0, 1.0];
    let mut face = layer(3, fitted(&t[8], "头部主体", 39.5, -90.0, [0.553, 0.858]));
    face.extra_attachments.push(fitted(&t[14], "闭眼", 39.5, -90.0, [0.553, 0.858]));
    //先放远侧肢体，肘甲盖住上臂末端，靴口与胫甲在脚踝处重叠。
    s.slots = vec![
        layer(9, strip(&s, "流光披风", &[9, 10, 11], &t[0], [5.0, 7.0])),
        far(layer(20, fitted(&t[15], "后手", 16.0, 90.0, [0.5, 0.178])), true),
        far(layer(12, fitted(&t[19], "后上臂甲", 45.0, 90.0, [0.5, 0.187])), true),
        far(layer(13, fitted(&t[3], "后前臂甲", 36.0, 92.0, [0.5, 0.177])), false),
        far(layer(5, fitted(&t[20], "后大腿甲", 68.0, 90.0, [0.5, 0.112])), false),
        far(layer(6, fitted(&t[5], "后小腿甲", 65.5, 90.0, [0.51, 0.15])), false),
        far(layer(22, fitted(&t[16], "后短靴", 20.0, 0.0, [0.285, 0.245])), false),
        layer(7, fitted(&t[4], "前大腿甲", 68.0, 94.0, [0.52, 0.112])),
        layer(8, fitted(&t[5], "前小腿甲", 65.5, 90.0, [0.51, 0.15])),
        layer(23, fitted(&t[16], "前短靴", 20.0, 0.0, [0.285, 0.245])),
        layer(2, fitted(&t[7], "躯干主体", 64.0, -90.0, [0.47, 0.865])),
        layer(1, fitted(&t[6], "腰胯护甲", 47.0, -90.0, [0.48, 0.412])),
        layer(25, fitted(&t[18], "流苏", 26.0, 90.0, [0.5, 0.08])),
        tex_slot("圣环光晕", 4, 0.0, 0.0, 0.0, 59.7, 60.0, Color::new(0.62, 0.9, 1.0, 0.30), 10, full_uv, BlendMode::Additive),
        layer(24, fitted(&t[17], "发羽", 36.0, 90.0, [0.32, 0.1])),
        face,
        layer(16, fitted(&t[10], "苍蓝光剑", 42.0, 0.0, [0.157, 0.5])),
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
        layer(21, fitted(&t[15], "持剑手", 16.0, 90.0, [0.5, 0.165])),
        layer(14, fitted(&t[2], "持剑上臂甲", 46.0, 94.0, [0.636, 0.21])),
        layer(15, fitted(&t[3], "持剑前臂甲", 36.0, 92.0, [0.5, 0.177])),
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
                SkinEntry { slot_index: 0, attachment: cape_crimson },
                SkinEntry { slot_index: 16, attachment: fitted(&t[11], "炽焰赤刃", 31.1, 0.0, [0.157, 0.5]) },
                SkinEntry { slot_index: 17, attachment: Attachment::Trail(crimson_trail) },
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

    compile_skeleton(&mut s).expect("跃起挥斩模板的骨架引用无效");
    s
}

//屈膝蓄力、腾空收腿再落地，刀光和星芒对齐挥斩时刻。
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
                    KeyframeF32 { time: 0.56, value: 6.0, curve: ease },
                    KeyframeF32 { time: 0.78, value: -13.0, curve: ease },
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
                    KeyframeF32 { time: 0.54, value: 10.0, curve: out },
                    KeyframeF32 { time: 0.74, value: -16.0, curve: ease },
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
            //右脚在重心抬起后离地，先于左脚着地。
            BoneTrack {
                bone_index: 18,
                translate: vec![
                    KeyframeVec2 { time: 0.00, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.31, x: 0.0, y: 0.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: -5.0, y: 80.0, curve: ease },
                    KeyframeVec2 { time: 0.80, x: 10.0, y: 64.0, curve: inc },
                    KeyframeVec2 { time: 1.02, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.80, x: 0.0, y: 0.0, curve: ease },
                ],
                ..Default::default()
            },
            //左脚略早离地，腾空时收得更高。
            BoneTrack {
                bone_index: 19,
                translate: vec![
                    KeyframeVec2 { time: 0.00, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.30, x: 0.0, y: 0.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: -3.0, y: 89.0, curve: ease },
                    KeyframeVec2 { time: 0.80, x: -12.0, y: 74.0, curve: inc },
                    KeyframeVec2 { time: 1.04, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.80, x: 0.0, y: 0.0, curve: ease },
                ],
                ..Default::default()
            },
            // 后臂保持平衡张开
            BoneTrack {
                bone_index: 12,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: -16.0, curve: out },
                    KeyframeF32 { time: 0.56, value: 26.0, curve: ease },
                    KeyframeF32 { time: 0.78, value: -36.0, curve: ease },
                    KeyframeF32 { time: 1.08, value: -10.0, curve: ease },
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
            //上臂先抬起，前臂伸展后手腕完成下挥。
            BoneTrack {
                bone_index: 14,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: 8.0, curve: out },
                    KeyframeF32 { time: 0.50, value: 141.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.60, value: 99.0, curve: out },
                    KeyframeF32 { time: 0.72, value: 68.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: 22.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 15,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.28, value: -6.0, curve: out },
                    KeyframeF32 { time: 0.50, value: -46.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.60, value: -49.0, curve: out },
                    KeyframeF32 { time: 0.72, value: -51.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: -29.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 16,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.50, value: 3.0, curve: Curve::Linear },
                    KeyframeF32 { time: 0.60, value: -4.0, curve: out },
                    KeyframeF32 { time: 0.72, value: -37.0, curve: ease },
                    KeyframeF32 { time: 1.06, value: -15.0, curve: ease },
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

    // 剑气弧光显隐色轨（插槽 21）
    a.slot_tracks.push(SlotTrack {
        slot_index: 21,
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
        slot_index: 17,
        active: vec![
            KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step },
            KeyframeF32 { time: 0.48, value: 1.0, curve: Curve::Step },
            KeyframeF32 { time: 0.88, value: 0.0, curve: Curve::Step },
        ],
    });

    // 斩击命中瞬间爆发 24 颗苍蓝星芒粒子
    a.particle_tracks.push(ParticleTrack {
        slot_index: 22,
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
    //腕部晚于肩肘发力，触地时发羽和腰穗仍有惯性。
    a.bone_tracks.extend([
        turn(20, &[(0.0, 0.0), (0.32, 11.0), (0.59, -13.0), (0.86, 9.0), (1.2, -5.0), (1.8, 0.0)]),
        turn(21, &[(0.0, 0.0), (0.32, -11.0), (0.54, 9.0), (0.71, -14.0), (0.87, 4.0), (1.13, -4.0), (1.8, 0.0)]),
        turn(22, &[(0.0, 0.0), (0.31, 0.0), (0.48, -26.0), (0.84, 8.0), (1.02, 0.0), (1.8, 0.0)]),
        turn(23, &[(0.0, 0.0), (0.30, 0.0), (0.61, -43.0), (0.90, -19.0), (1.04, 0.0), (1.8, 0.0)]),
        turn(24, &[(0.0, 0.0), (0.32, -16.0), (0.51, 18.0), (0.83, -27.0), (1.1, 17.0), (1.35, -6.0), (1.8, 0.0)]),
        turn(25, &[(0.0, 0.0), (0.30, 15.0), (0.56, -24.0), (0.93, 31.0), (1.14, -16.0), (1.38, 7.0), (1.8, 0.0)]),
    ]);
    a.slot_tracks.push(blink(15, "头部主体", "闭眼", 1.03));
    a
}

//呼吸时双脚保持着地，胸口、头部和手腕依次跟随重心。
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
                    KeyframeVec2 { time: 1.0, x: 0.0, y: -2.8, curve: ease },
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
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.0, x: 0.8, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 2.0, x: 0.0, y: 0.0, curve: Curve::Linear },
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
        slot_index: 21,
        color: vec![KeyframeColor { time: 0.0, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Step }],
        ..Default::default()
    });
    a.trail_tracks.push(TrailTrack {
        slot_index: 17,
        active: vec![KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step }],
    });
    a.bone_tracks.extend([
        turn(20, &[(0.0, 1.0), (0.32, 2.5), (1.28, -3.0), (2.0, 1.0)]),
        turn(21, &[(0.0, -1.0), (0.38, -2.0), (1.36, 2.0), (2.0, -1.0)]),
        turn(24, &[(0.0, -5.0), (0.82, 7.0), (1.93, -5.0), (2.0, -5.0)]),
        turn(25, &[(0.0, 2.0), (0.45, 4.0), (1.54, -5.0), (2.0, 2.0)]),
    ]);
    a.slot_tracks.push(blink(15, "头部主体", "闭眼", 1.36));
    a
}

//腾空回旋时逐渐释放双脚 IK，落地前恢复。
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
                    KeyframeF32 { time: 0.24, value: 42.0, curve: ease },
                    KeyframeF32 { time: 1.16, value: 42.0, curve: ease },
                    KeyframeF32 { time: 1.50, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 15,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.24, value: -63.0, curve: ease },
                    KeyframeF32 { time: 1.16, value: -63.0, curve: ease },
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
        slot_index: 21,
        color: vec![KeyframeColor { time: 0.0, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Step }],
        ..Default::default()
    });
    a.trail_tracks.push(TrailTrack {
        slot_index: 17,
        active: vec![
            KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step },
            KeyframeF32 { time: 0.24, value: 1.0, curve: Curve::Step },
            KeyframeF32 { time: 1.14, value: 0.0, curve: Curve::Step },
        ],
    });
    //脚掌不继承小腿角度，腾空时与腰胯同步翻转。
    let flip = [(0.0, 0.0), (0.22, -12.0), (1.18, -360.0), (1.50, -360.0)];
    a.bone_tracks.extend([
        turn(20, &[(0.0, 0.0), (0.3, -15.0), (1.10, 11.0), (1.5, 0.0)]),
        turn(21, &[(0.0, 0.0), (0.32, -10.0), (0.95, 8.0), (1.26, -6.0), (1.5, 0.0)]),
        turn(22, &flip),
        turn(23, &flip),
        turn(24, &[(0.0, 0.0), (0.26, -14.0), (0.69, 23.0), (1.21, -18.0), (1.5, 0.0)]),
        turn(25, &[(0.0, 0.0), (0.27, 10.0), (0.79, 36.0), (1.28, -14.0), (1.5, 0.0)]),
    ]);
    a
}

//跑动时重心略向前倾，披风和流苏滞后回摆。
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
                    KeyframeVec2 { time: 0.00, x: 0.0, y: -7.0, curve: ease },
                    KeyframeVec2 { time: 0.07, x: 0.0, y: -11.0, curve: ease },
                    KeyframeVec2 { time: 0.18, x: 0.0, y: -3.0, curve: out },
                    KeyframeVec2 { time: 0.27, x: 0.0, y: 3.0, curve: ease },
                    KeyframeVec2 { time: 0.36, x: 0.0, y: -7.0, curve: ease },
                    KeyframeVec2 { time: 0.43, x: 0.0, y: -11.0, curve: ease },
                    KeyframeVec2 { time: 0.54, x: 0.0, y: -3.0, curve: out },
                    KeyframeVec2 { time: 0.63, x: 0.0, y: 3.0, curve: ease },
                    KeyframeVec2 { time: 0.72, x: 0.0, y: -7.0, curve: ease },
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
        slot_index: 21,
        color: vec![KeyframeColor { time: 0.0, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Step }],
        ..Default::default()
    });
    a.trail_tracks.push(TrailTrack {
        slot_index: 17,
        active: vec![KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step }],
    });
    a.bone_tracks.extend(super::motion::run_stride(18, 22, 29.0, [-29.0, 26.0]));
    a.bone_tracks.extend([
        turn(20, &[(0.0, -7.0), (0.08, -10.0), (0.44, 12.0), (0.72, -7.0)]),
        turn(21, &[(0.0, 3.0), (0.08, 5.0), (0.44, -6.0), (0.72, 3.0)]),
        turn(24, &[(0.0, -11.0), (0.13, -22.0), (0.31, -9.0), (0.49, -22.0), (0.67, -9.0), (0.72, -11.0)]),
        turn(25, &[(0.0, -24.0), (0.15, -14.0), (0.33, -25.0), (0.51, -14.0), (0.69, -25.0), (0.72, -24.0)]),
    ]);
    a
}
