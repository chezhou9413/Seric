//分件骨架、披风蒙皮与四段演示动作。

use super::motion::{blink, foot, travel, turn};
use super::assembly::{far, fitted, layer, strip};
use super::{bone, bone_ctrl, empty_anim, tex_slot};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use seric_core::{
    Animation, Attachment, BlendMode, BoneControl, BoneTrack, Color, Constraint, Curve,
    EventKeyframe, IkConstraint, IkTrack, InheritMode, KeyframeColor, KeyframeF32, KeyframeIk, KeyframeVec2,
    ParticleAttachment, ParticleEmitterShape, ParticlePreset, ParticleSoftShape, ParticleTrack,
    PhysicsConstraint, SkeletonData, Skin, SkinEntry, SlotData, SlotTrack, TrailAttachment,
    TextureAsset, TrailPreset, TrailTrack, Vec2, compile_skeleton,
};

//将原画两端轴承的像素中心对齐骨骼起止点，保留各块装甲的长宽比。
fn limb(tex: &TextureAsset, name: &str, length: f32, start: [f32; 2], end: [f32; 2]) -> Attachment {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let height = tex.height as f32;
    fitted(tex, name, length * height / dx.hypot(dy), dy.atan2(dx).to_degrees(),
        [start[0] / tex.width as f32, start[1] / height])
}

//组装练习机器人的双足 IK 和手腕，保留教学用骨骼编号。
pub fn build_demo_full() -> SkeletonData {
    //头盔随颈环移动，视线单独控制。翻身时由旋舞动画同步转动。
    let mut head = bone("头部", Some(2), 36.0, 55.0, -0.3, 90.0);
    head.inherit = InheritMode::OnlyTranslation;
    //左右对应双足模板的 L、R 两侧，脚部控制骨排在脚掌之前供重定向匹配。
    // 0 根骨骼 | 1 骨盆 | 2 躯干 | 3 头部 | 4 头顶光环
    // 5 右大腿 | 6 右小腿 | 7 左大腿 | 8 左小腿
    // 9 丝带披风_1 | 10 丝带披风_2 | 11 丝带披风_3
    // 12 右上臂 | 13 右前臂 | 14 左上臂 | 15 左前臂 | 16 光剑 | 17 剑气弧光
    // 18 右脚_IK | 19 左脚_IK | 20–21 手腕 | 22–23 脚掌 | 24 发羽 | 25 腰穗
    let bones = vec![
        bone("根骨骼", None, 30.0, 0.0, -97.0, 0.0),
        bone("骨盆", Some(0), 17.0, 0.0, 95.0, 90.0),
        bone("躯干", Some(1), 55.0, 7.0, 0.0, 0.0),
        head,
        bone("头顶光环", Some(3), 19.0, 17.0, 0.0, 0.0),
        bone("右大腿", Some(1), 51.0, 0.0, -13.5, -154.88),
        bone("右小腿", Some(5), 49.0, 51.0, 0.0, -29.98),
        bone("左大腿", Some(1), 51.0, 0.0, 13.5, -174.79),
        bone("左小腿", Some(7), 49.0, 51.0, 0.0, -30.75),
        bone("丝带披风_1", Some(2), 41.0, 46.0, 12.0, 137.0),
        bone("丝带披风_2", Some(9), 41.0, 41.0, 0.0, 6.0),
        bone("丝带披风_3", Some(10), 42.0, 41.0, 0.0, 5.0),
        bone("右上臂", Some(2), 36.0, 41.5, -17.0, -158.0),
        bone("右前臂", Some(12), 34.0, 36.0, 0.0, 33.0),
        bone("左上臂", Some(2), 36.0, 41.5, 17.0, 164.0),
        bone("左前臂", Some(14), 34.0, 36.0, 0.0, 86.0),
        bone("光剑", Some(21), 94.0, 8.0, 0.0, 53.0),
        bone("剑气弧光", Some(2), 64.0, 34.0, -51.0, -102.0),
        bone_ctrl("右脚_IK", Some(0), 20.0, 31.0, 0.0, 0.0, BoneControl::ik_target()),
        bone_ctrl("左脚_IK", Some(0), 20.0, -30.0, 0.0, 0.0, BoneControl::ik_target()),
        bone("右手腕", Some(13), 17.0, 34.0, 0.0, 0.0),
        bone("左手腕", Some(15), 17.0, 34.0, 0.0, 0.0),
        foot("右脚掌", 6, 49.0),
        foot("左脚掌", 8, 49.0),
        bone("发羽", Some(3), 30.0, 15.0, 21.0, 128.0),
        bone("腰穗", Some(1), 24.0, 5.0, -10.0, 173.0),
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
    //面罩与闭眼帧共用下颌中心，头盔底边压入颈环，避免转身露缝。
    let neck = [229.0 / 431.0, 303.0 / 352.0];
    let mut face = layer(3, fitted(&t[8], "头部主体", 45.76, -90.0, neck));
    face.extra_attachments.push(fitted(&t[14], "闭眼", 45.76, -90.0, neck));
    let ankle = [92.0 / 311.0, 63.0 / 264.0];
    let thigh = |tex: &TextureAsset, name: &str| {
        let w = tex.width as f32;
        limb(tex, name, 51.0, [w * 0.51, 55.0], [w * 0.46, 420.0])
    };
    let shin = |name: &str| limb(&t[5], name, 49.0, [88.0, 77.0], [88.0, 461.0]);
    let forearm = |name: &str| limb(&t[3], name, 34.0, [70.0, 78.0], [65.0, 423.0]);
    //先放远侧肢体，肘甲盖住上臂末端，靴口与胫甲在脚踝处重叠。
    s.slots = vec![
        layer(9, strip(&s, "流光披风", &[9, 10, 11], &t[0], [5.0, 7.0])),
        far(layer(20, fitted(&t[15], "后手", 22.8, 90.0, [0.51, 43.0 / 268.0])), true),
        far(layer(12, limb(&t[19], "后上臂甲", 36.0, [71.0, 85.0], [71.0, 392.0])), false),
        far(layer(13, forearm("后前臂甲")), false),
        far(layer(5, thigh(&t[20], "后大腿甲")), false),
        far(layer(6, shin("后小腿甲")), false),
        far(layer(22, fitted(&t[16], "后短靴", 22.8, 0.0, ankle)), false),
        layer(7, thigh(&t[4], "前大腿甲")),
        layer(8, shin("前小腿甲")),
        layer(23, fitted(&t[16], "前短靴", 22.8, 0.0, ankle)),
        layer(2, fitted(&t[7], "躯干主体", 68.85, -90.0, [134.0 / 282.0, 419.0 / 459.0])),
        layer(1, fitted(&t[6], "腰胯护甲", 48.3, -90.0, [0.49, 0.4])),
        layer(25, fitted(&t[18], "流苏", 24.0, 90.0, [0.5, 0.01])),
        tex_slot("圣环光晕", 4, 0.0, 0.0, 0.0, 59.7, 60.0, Color::new(0.62, 0.9, 1.0, 0.30), 10, full_uv, BlendMode::Additive),
        layer(24, fitted(&t[17], "发羽", 31.0, 90.0, [0.955, 0.01])),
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
        layer(21, fitted(&t[15], "持剑手", 22.8, 90.0, [0.49, 43.0 / 268.0])),
        layer(14, limb(&t[2], "持剑上臂甲", 36.0, [161.0, 91.0], [138.0, 400.0])),
        layer(15, forearm("持剑前臂甲")),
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

//光环随每个循环匀速转一圈。
fn halo(duration: f32) -> BoneTrack {
    BoneTrack {
        bone_index: 4,
        rotate: vec![
            KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Linear },
            KeyframeF32 { time: duration, value: 360.0, curve: Curve::Linear },
        ],
        ..Default::default()
    }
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
            //脚底先抵住地面，起跳后收膝，落地时由髋部缓冲。
            BoneTrack {
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.28, x: -5.0, y: -17.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: 5.0, y: 59.0, curve: out },
                    KeyframeVec2 { time: 0.64, x: 7.0, y: 62.0, curve: inc },
                    KeyframeVec2 { time: 1.06, x: 5.0, y: -14.0, curve: ease },
                    KeyframeVec2 { time: 1.37, x: 0.0, y: 1.4, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 0.0, y: 0.0, curve: ease },
                ],
                ..turn(1, &[(0.0, 0.0), (0.28, -4.0), (0.53, 3.0), (0.77, -6.0), (1.06, -4.0), (1.42, 0.0)])
            },
            turn(2, &[(0.0, 0.0), (0.28, -8.0), (0.51, 3.0), (0.75, -11.0), (1.06, -7.0), (1.44, 1.0), (1.8, 0.0)]),
            turn(3, &[(0.0, 0.0), (0.28, -1.5), (0.53, 1.0), (0.77, -2.0), (1.06, -1.5), (1.36, 0.0)]),
            halo(1.8),
            BoneTrack {
                bone_index: 18,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.31, x: 0.0, y: 0.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: 6.0, y: 80.0, curve: ease },
                    KeyframeVec2 { time: 0.80, x: 13.0, y: 63.0, curve: inc },
                    KeyframeVec2 { time: 1.02, x: 0.0, y: 0.0, curve: ease },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 19,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.30, x: 0.0, y: 0.0, curve: out },
                    KeyframeVec2 { time: 0.56, x: -12.0, y: 94.0, curve: ease },
                    KeyframeVec2 { time: 0.80, x: -13.0, y: 76.0, curve: inc },
                    KeyframeVec2 { time: 1.04, x: 0.0, y: 0.0, curve: ease },
                ],
                ..Default::default()
            },
            //后臂展开保持平衡，前臂在高点伸直后再转腕。
            turn(12, &[(0.0, 0.0), (0.28, 4.0), (0.54, -54.0), (0.79, -43.0), (1.08, 10.0), (1.8, 0.0)]),
            turn(13, &[(0.0, 0.0), (0.28, 18.0), (0.53, -13.0), (0.78, -7.0), (1.06, 11.0), (1.8, 0.0)]),
            turn(14, &[(0.0, 0.0), (0.28, 16.0), (0.50, 112.0), (0.58, 108.0), (0.75, 74.0), (1.06, 35.0), (1.8, 0.0)]),
            turn(15, &[(0.0, 0.0), (0.28, -11.0), (0.50, -61.0), (0.59, -69.0), (0.75, -61.0), (1.06, -26.0), (1.8, 0.0)]),
            turn(16, &[(0.0, 0.0), (0.28, -22.0), (0.51, 32.0), (0.59, 24.0), (0.75, -63.0), (1.06, -27.0), (1.8, 0.0)]),
            turn(9, &[(0.0, 0.0), (0.28, 12.0), (0.50, 7.0), (0.80, -24.0), (1.04, -28.0), (1.37, 6.0), (1.8, 0.0)]),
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
    //手腕晚于肩肘转动，落地后配件继续摆动。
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
    let mut a = empty_anim(
        "待机呼吸",
        2.0,
        vec![
            travel(1, &[(0.0, 0.0, 0.0), (0.95, -0.6, -2.3), (2.0, 0.0, 0.0)]),
            BoneTrack {
                translate: travel(2, &[(0.0, 0.0, 0.0), (1.07, -0.8, 0.0), (2.0, 0.0, 0.0)]).translate,
                ..turn(2, &[(0.0, 0.0), (1.04, -1.8), (2.0, 0.0)])
            },
            turn(3, &[(0.0, 0.0), (0.31, 0.4), (1.23, -0.7), (2.0, 0.0)]),
            halo(2.0),
            turn(9, &[(0.0, -2.0), (1.11, 4.0), (2.0, -2.0)]),
            turn(12, &[(0.0, 0.0), (1.1, -3.0), (2.0, 0.0)]),
            turn(13, &[(0.0, 0.0), (1.23, 5.0), (2.0, 0.0)]),
            turn(14, &[(0.0, 0.0), (1.08, 4.0), (2.0, 0.0)]),
            turn(15, &[(0.0, 0.0), (0.22, 1.0), (1.24, -4.0), (2.0, 0.0)]),
            turn(16, &[(0.0, 0.0), (1.32, -2.5), (2.0, 0.0)]),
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
    //头盔和脚掌只继承位移，使用与骨盆相同的翻转曲线。
    let flip = [(0.0, 0.0), (0.22, -5.0), (1.18, -360.0), (1.50, -360.0)];
    let mut a = empty_anim(
        "流光旋舞",
        1.5,
        vec![
            BoneTrack {
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.20, x: -3.0, y: -15.0, curve: Curve::EASE_OUT },
                    KeyframeVec2 { time: 0.70, x: 4.0, y: 58.0, curve: Curve::Bezier { cx1: 0.42, cy1: 0.0, cx2: 1.0, cy2: 1.0 } },
                    KeyframeVec2 { time: 1.22, x: 2.0, y: -12.0, curve: ease },
                    KeyframeVec2 { time: 1.50, x: 0.0, y: 0.0, curve: ease },
                ],
                ..turn(1, &flip)
            },
            turn(2, &[(0.0, 0.0), (0.2, -6.0), (0.51, 0.0), (1.12, 0.0), (1.23, -7.0), (1.5, 0.0)]),
            turn(3, &flip),
            halo(1.5),
            //两膝错开收拢，落地前伸展。
            turn(5, &[(0.2, 0.0), (0.61, 39.0), (0.87, 34.0), (1.2, 0.0)]),
            turn(6, &[(0.2, 0.0), (0.66, -58.0), (0.91, -49.0), (1.2, 0.0)]),
            turn(7, &[(0.2, 0.0), (0.58, 24.0), (0.85, 17.0), (1.2, 0.0)]),
            turn(8, &[(0.2, 0.0), (0.64, -45.0), (0.92, -39.0), (1.2, 0.0)]),
            turn(9, &[(0.0, 0.0), (0.25, -16.0), (0.72, -40.0), (1.11, -25.0), (1.29, 8.0), (1.5, 0.0)]),
            turn(12, &[(0.0, 0.0), (0.33, -75.0), (1.08, -70.0), (1.5, 0.0)]),
            turn(13, &[(0.0, 0.0), (0.36, -17.0), (1.08, -18.0), (1.5, 0.0)]),
            turn(14, &[(0.0, 0.0), (0.32, 103.0), (1.04, 103.0), (1.5, 0.0)]),
            turn(15, &[(0.0, 0.0), (0.33, -79.0), (1.07, -79.0), (1.5, 0.0)]),
            turn(16, &[(0.0, 0.0), (0.35, -56.0), (1.09, -56.0), (1.5, 0.0)]),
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
    let mut a = empty_anim(
        "疾风奔跑",
        0.72,
        vec![
            BoneTrack {
                translate: travel(1, &[
                    (0.0, 0.0, -5.0), (0.07, 0.0, -9.0), (0.18, 0.0, -3.0), (0.27, 0.0, 2.5),
                    (0.36, 0.0, -5.0), (0.43, 0.0, -9.0), (0.54, 0.0, -3.0), (0.63, 0.0, 2.5),
                    (0.72, 0.0, -5.0),
                ]).translate,
                ..turn(1, &[(0.0, -6.0), (0.18, -3.0), (0.36, -6.0), (0.54, -3.0), (0.72, -6.0)])
            },
            turn(2, &[(0.0, -10.0), (0.18, -9.0), (0.36, -10.0), (0.54, -9.0), (0.72, -10.0)]),
            turn(3, &[(0.0, -1.0), (0.08, -2.0), (0.27, -0.5), (0.44, -2.0), (0.63, -0.5), (0.72, -1.0)]),
            //后臂与同侧腿反向摆动，近侧手腕收在腰部附近。
            turn(12, &[(0.0, -43.0), (0.36, 39.0), (0.72, -43.0)]),
            turn(13, &[(0.0, 7.0), (0.39, 43.0), (0.72, 7.0)]),
            turn(14, &[(0.0, 45.0), (0.36, -10.0), (0.72, 45.0)]),
            turn(15, &[(0.0, -15.0), (0.36, 19.0), (0.72, -15.0)]),
            turn(16, &[(0.0, -38.0), (0.36, -12.0), (0.72, -38.0)]),
            turn(9, &[(0.0, -24.0), (0.18, -33.0), (0.36, -24.0), (0.54, -33.0), (0.72, -24.0)]),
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
    a.bone_tracks.extend(super::motion::run_stride(18, 22, 28.0, [-25.0, 24.0]));
    a.bone_tracks.extend([
        turn(20, &[(0.0, -7.0), (0.08, -10.0), (0.44, 12.0), (0.72, -7.0)]),
        turn(21, &[(0.0, 3.0), (0.08, 5.0), (0.44, -6.0), (0.72, 3.0)]),
        turn(24, &[(0.0, -11.0), (0.13, -22.0), (0.31, -9.0), (0.49, -22.0), (0.67, -9.0), (0.72, -11.0)]),
        turn(25, &[(0.0, -24.0), (0.15, -14.0), (0.33, -25.0), (0.51, -14.0), (0.69, -25.0), (0.72, -24.0)]),
    ]);
    a
}
