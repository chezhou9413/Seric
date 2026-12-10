// 商业级真实 6.8~7 头身二次元动态立绘模板（像素级精准分件双臂、帧切自然眨眼、连续蒙皮物理发丝/披风、双皮肤与 2.5D 混合盘）

use super::{bone, build_chain_skinned_mesh, empty_anim, region_att, skin_tex_entry, tex_slot};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Animation, Attachment, BlendMode, BlendPad2D, BlendPadBoneDelta, BlendPadSample, BonePose,
    BoneTrack, BoundingBoxAttachment, Color, Constraint, Curve, DrawOrderGroup, DriverSource,
    KeyframeAttachment, KeyframeF32, KeyframeVec2, LinkedMeshRef, PhysicsConstraint,
    PointAttachment, PropertyDriverTarget, PropertyTargetKind, SkeletonData, Skin, SliderConstraint,
    SlotData, SlotTrack, Vec2, compile_skeleton,
};

// 二次元物理飘带立绘模板（星穹少女：独立双臂分件 + 自然眨眼帧切 + 连续 3 骨物理双马尾 + 三段动作）
pub fn build_physics_portrait(lang: Language) -> SkeletonData {
    // 骨骼索引：
    // 0 root | 1 body | 2 head
    // 3..5 ribbon_L1..3 | 6..8 ribbon_R1..3
    // 9 arm_L（画面左/近侧） | 10 arm_R（画面右/远侧）
    let bones = vec![
        bone("root", None, 28.0, 0.0, -135.0, 0.0),
        bone("body", Some(0), 115.0, 0.0, 75.0, 90.0),
        bone("head", Some(1), 68.0, 115.0, 0.0, 0.0),
        bone("ribbon_L1", Some(2), 62.0, 44.0, 27.0, 158.0),
        bone("ribbon_L2", Some(3), 62.0, 62.0, 0.0, 8.0),
        bone("ribbon_L3", Some(4), 60.0, 62.0, 0.0, 6.0),
        bone("ribbon_R1", Some(2), 62.0, 44.0, -27.0, -158.0),
        bone("ribbon_R2", Some(6), 62.0, 62.0, 0.0, -8.0),
        bone("ribbon_R3", Some(7), 60.0, 62.0, 0.0, -6.0),
        bone("arm_L", Some(1), 136.0, 93.48, 30.82, 180.0),
        bone("arm_R", Some(1), 136.0, 95.51, -31.18, 180.0),
    ];

    let mut constraints = Vec::new();
    for (i, &bi) in [3usize, 4, 5, 6, 7, 8].iter().enumerate() {
        let mut p = PhysicsConstraint::new_default(format!("Phy_{}", bones[bi].name), bi);
        p.wind = 0.34;
        p.wind_angle = 10.0;
        p.wind_turbulence = 0.36;
        p.gravity = 0.45;
        p.damping = 0.86 - (i % 3) as f32 * 0.04;
        p.strength = 30.0 - (i % 3) as f32 * 6.0;
        constraints.push(Constraint::Physics(p));
    }

    let mut s = SkeletonData {
        name: lang.text("二次元物理飘带模板", "Physics Portrait Template").to_string(),
        bones,
        slots: Vec::new(),
        skins: Vec::new(),
        constraints,
        animations: vec![
            luna_anim_sway(),
            luna_anim_happy_nod(),
            luna_anim_wave_hello(),
        ],
        textures: vec![
            ensure_texture_asset(1, BuiltinSprite::PortraitHead),
            ensure_texture_asset(2, BuiltinSprite::PortraitTorsoCore),
            ensure_texture_asset(3, BuiltinSprite::PortraitTwintail),
            ensure_texture_asset(4, BuiltinSprite::PortraitArmL),
            ensure_texture_asset(5, BuiltinSprite::PortraitArmR),
            ensure_texture_asset(6, BuiltinSprite::PortraitHeadBlink),
        ],
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        // 保留为空以便第 14 课教程引导学员亲手新建 2.5D 姿态混合盘
        blend_pads: Vec::new(),
        state_machine: None,
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);

    let tail_l = build_chain_skinned_mesh(&s, "twintail_L", &[3, 4, 5], 16.5, 6.0, 14.0, 12, 3, 3, true);
    let tail_r = build_chain_skinned_mesh(&s, "twintail_R", &[6, 7, 8], 16.5, 6.0, 14.0, 12, 3, 3, false);

    let full_uv = [0.0, 0.0, 1.0, 1.0];
    let mut head_slot = tex_slot("portrait_head", 2, 29.12, 0.0, -90.0, 77.5, 87.75, Color::WHITE, 1, full_uv, BlendMode::Normal);
    head_slot.extra_attachments.push(region_att(
        "portrait_head_blink",
        29.25,
        0.12,
        -90.0,
        77.75,
        87.5,
        6,
        full_uv,
    ));

    // 插槽 0..5：双马尾在最底层 -> 躯干与百褶裙 -> 泡泡袖双臂圆滑压住肩缝 -> 头部（含眨眼帧切）
    s.slots = vec![
        SlotData {
            name: "twintail_L".to_string(),
            bone_index: 3,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(tail_l)),
            extra_attachments: Vec::new(),
        },
        SlotData {
            name: "twintail_R".to_string(),
            bone_index: 6,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(tail_r)),
            extra_attachments: Vec::new(),
        },
        tex_slot("portrait_torso", 1, 30.0, 0.0, -90.0, 113.5, 210.0, Color::WHITE, 2, full_uv, BlendMode::Normal),
        tex_slot("arm_R_sleeve", 10, 65.76, 13.32, 90.0, 51.0, 160.0, Color::WHITE, 5, full_uv, BlendMode::Normal),
        tex_slot("arm_L_sleeve", 9, 64.73, -11.31, 90.0, 55.75, 158.5, Color::WHITE, 4, full_uv, BlendMode::Normal),
        head_slot,
    ];
    let _ = compile_skeleton(&mut s);
    s
}

fn luna_anim_sway() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let mut a = empty_anim(
        "Sway",
        2.8,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.7, x: 0.0, y: 3.0, curve: ease },
                    KeyframeVec2 { time: 1.4, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 2.1, x: 0.0, y: 3.0, curve: ease },
                    KeyframeVec2 { time: 2.8, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -2.8, curve: ease },
                    KeyframeF32 { time: 1.4, value: 2.8, curve: ease },
                    KeyframeF32 { time: 2.8, value: -2.8, curve: Curve::Linear },
                ],
                scale: vec![
                    KeyframeVec2 { time: 0.0, x: 1.0, y: 1.0, curve: ease },
                    KeyframeVec2 { time: 0.7, x: 1.016, y: 0.992, curve: ease },
                    KeyframeVec2 { time: 1.4, x: 1.0, y: 1.0, curve: ease },
                    KeyframeVec2 { time: 2.1, x: 1.016, y: 0.992, curve: ease },
                    KeyframeVec2 { time: 2.8, x: 1.0, y: 1.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -3.2, curve: ease },
                    KeyframeF32 { time: 0.3, value: -5.2, curve: ease },
                    KeyframeF32 { time: 1.7, value: 5.2, curve: ease },
                    KeyframeF32 { time: 2.8, value: -3.2, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 9,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 2.0, curve: ease },
                    KeyframeF32 { time: 0.7, value: -4.5, curve: ease },
                    KeyframeF32 { time: 1.4, value: 3.5, curve: ease },
                    KeyframeF32 { time: 2.1, value: -3.5, curve: ease },
                    KeyframeF32 { time: 2.8, value: 2.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 10,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -2.0, curve: ease },
                    KeyframeF32 { time: 0.7, value: 4.5, curve: ease },
                    KeyframeF32 { time: 1.4, value: -3.5, curve: ease },
                    KeyframeF32 { time: 2.1, value: 3.5, curve: ease },
                    KeyframeF32 { time: 2.8, value: -2.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );
    // 自然 120ms 眨眼帧切（插槽 5）
    a.slot_tracks.push(SlotTrack {
        slot_index: 5,
        attachment: vec![
            KeyframeAttachment { time: 0.0, name: Some("portrait_head".to_string()) },
            KeyframeAttachment { time: 1.78, name: Some("portrait_head_blink".to_string()) },
            KeyframeAttachment { time: 1.90, name: Some("portrait_head".to_string()) },
        ],
        ..Default::default()
    });
    a
}

fn luna_anim_happy_nod() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let mut a = empty_anim(
        "HappyNod",
        1.4,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.35, x: 0.0, y: -4.5, curve: ease },
                    KeyframeVec2 { time: 0.72, x: 0.0, y: 6.0, curve: ease },
                    KeyframeVec2 { time: 1.08, x: 0.0, y: -2.0, curve: ease },
                    KeyframeVec2 { time: 1.4, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.32, value: -8.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 7.0, curve: ease },
                    KeyframeF32 { time: 1.08, value: -3.5, curve: ease },
                    KeyframeF32 { time: 1.4, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 9,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.40, value: -14.0, curve: ease },
                    KeyframeF32 { time: 0.85, value: -8.0, curve: ease },
                    KeyframeF32 { time: 1.4, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 10,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.40, value: 14.0, curve: ease },
                    KeyframeF32 { time: 0.85, value: 8.0, curve: ease },
                    KeyframeF32 { time: 1.4, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );
    a.slot_tracks.push(SlotTrack {
        slot_index: 5,
        attachment: vec![
            KeyframeAttachment { time: 0.0, name: Some("portrait_head".to_string()) },
            KeyframeAttachment { time: 0.30, name: Some("portrait_head_blink".to_string()) },
            KeyframeAttachment { time: 0.52, name: Some("portrait_head".to_string()) },
        ],
        ..Default::default()
    });
    a
}

fn luna_anim_wave_hello() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let mut a = empty_anim(
        "WaveHello",
        2.2,
        vec![
            BoneTrack {
                bone_index: 1,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.45, value: -4.0, curve: ease },
                    KeyframeF32 { time: 1.75, value: -3.0, curve: ease },
                    KeyframeF32 { time: 2.2, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.50, value: 8.0, curve: ease },
                    KeyframeF32 { time: 1.70, value: 6.0, curve: ease },
                    KeyframeF32 { time: 2.2, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 画面左侧手臂优雅抬起挥手致意
            BoneTrack {
                bone_index: 9,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.45, value: -34.0, curve: ease },
                    KeyframeF32 { time: 0.85, value: -18.0, curve: ease },
                    KeyframeF32 { time: 1.25, value: -34.0, curve: ease },
                    KeyframeF32 { time: 1.65, value: -20.0, curve: ease },
                    KeyframeF32 { time: 2.2, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 10,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.50, value: 8.0, curve: ease },
                    KeyframeF32 { time: 1.70, value: 6.0, curve: ease },
                    KeyframeF32 { time: 2.2, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );
    a.slot_tracks.push(SlotTrack {
        slot_index: 5,
        attachment: vec![
            KeyframeAttachment { time: 0.0, name: Some("portrait_head".to_string()) },
            KeyframeAttachment { time: 1.00, name: Some("portrait_head_blink".to_string()) },
            KeyframeAttachment { time: 1.14, name: Some("portrait_head".to_string()) },
        ],
        ..Default::default()
    });
    a
}

// 进阶综合工程模板（星辉魔导：独立双臂分件 + 眨眼 + 2 骨连续蒙皮物理星空披风与符文链接网格 + 像素对齐双皮肤 + 2.5D 混合盘 + 属性驱动）
pub fn build_pro_studio(lang: Language) -> SkeletonData {
    // 骨骼索引（保留 cape_bone=3 与 cape_tip=4 连续两骨链供蒙皮测试与物理飘动）：
    // 0 root | 1 body | 2 head | 3 cape_bone | 4 cape_tip | 5 arm_L | 6 arm_R | 7 ctrl_mood
    let bones = vec![
        bone("root", None, 28.0, 0.0, -135.0, 0.0),
        bone("body", Some(0), 120.0, 0.0, 75.0, 90.0),
        bone("head", Some(1), 50.0, 120.0, 0.4, 0.0),
        bone("cape_bone", Some(1), 68.0, 103.0, 14.0, 152.0),
        bone("cape_tip", Some(3), 66.0, 68.0, 0.0, 8.0),
        bone("arm_L", Some(1), 148.0, 95.51, 31.23, 180.0),
        bone("arm_R", Some(1), 140.0, 93.91, -24.53, 180.0),
        bone("ctrl_mood", Some(0), 22.0, 148.0, 130.0, 0.0),
    ];

    let mut cape_phy = PhysicsConstraint::new_default("Phy_Cape_Tip".to_string(), 4);
    cape_phy.wind = 0.28;
    cape_phy.wind_angle = 195.0;
    cape_phy.gravity = 0.35;
    cape_phy.strength = 26.0;
    cape_phy.damping = 0.84;

    let constraints = vec![
        Constraint::Slider(SliderConstraint {
            name: lang.text("属性驱动_点头", "Driver_HeadNod").to_string(),
            animation_index: 0,
            value: 0.5,
            mix: 1.0,
            driver_bone: Some(7),
            driver_min_x: 80.0,
            driver_max_x: 170.0,
            driver_source: DriverSource::BoneX,
            drive_properties_only: true,
            targets: vec![PropertyDriverTarget {
                kind: PropertyTargetKind::BoneRotation,
                target_index: 2,
                min_value: -18.0,
                max_value: 18.0,
                additive: true,
                curve: Curve::Linear,
            }],
        }),
        Constraint::Physics(cape_phy),
    ];

    // 预置 5 点 2.5D 朝向混合盘（可直接拖摇杆或勾选鼠标视线跟随）
    let blend_pad = build_pro_blend_pad(lang);

    let mut s = SkeletonData {
        name: lang.text("进阶换装与属性驱动工坊", "Pro Skins & Drivers Studio").to_string(),
        bones,
        slots: Vec::new(),
        skins: Vec::new(),
        constraints,
        animations: vec![vera_anim_showcase(), vera_anim_cast_spell()],
        textures: vec![
            ensure_texture_asset(1, BuiltinSprite::ProHead),
            ensure_texture_asset(2, BuiltinSprite::ProTorsoCore),
            ensure_texture_asset(3, BuiltinSprite::ProTorsoCrimsonCore),
            ensure_texture_asset(4, BuiltinSprite::ProCrownHat),
            ensure_texture_asset(5, BuiltinSprite::ProCape),
            ensure_texture_asset(6, BuiltinSprite::ProCapeGlow),
            ensure_texture_asset(7, BuiltinSprite::ProArmL),
            ensure_texture_asset(8, BuiltinSprite::ProArmR),
            ensure_texture_asset(9, BuiltinSprite::ProArmLCrimson),
            ensure_texture_asset(10, BuiltinSprite::ProArmRCrimson),
            ensure_texture_asset(11, BuiltinSprite::ProHeadBlink),
        ],
        draw_order_groups: vec![DrawOrderGroup {
            name: lang.text("披风层次组", "Cape Layer Group").to_string(),
            slots: vec![0, 1],
            color: [96, 178, 236],
            collapsed: false,
        }],
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        blend_pads: vec![blend_pad],
        state_machine: None,
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);

    // 插槽 0：连续两骨蒙皮星空披风；插槽 1：共享几何与权重的符文叠加链接网格（保留插槽 0/1 测试契约）
    let cape_mesh = build_chain_skinned_mesh(&s, "cape_main", &[3, 4], 44.0, 8.0, 14.0, 10, 3, 5, true);
    let mut cape_linked = cape_mesh.clone();
    cape_linked.name = "cape_glow_linked".to_string();
    cape_linked.color = Color::new(0.86, 0.96, 1.0, 0.84);
    cape_linked.texture_id = 6;
    cape_linked.parent_mesh = Some(LinkedMeshRef {
        skin: None,
        slot_index: 0,
        attachment_name: "cape_main".to_string(),
        inherit_deform: true,
    });

    let full_uv = [0.0, 0.0, 1.0, 1.0];
    let mut head_slot = tex_slot("head_base", 2, 27.26, 3.12, -90.0, 80.16, 79.44, Color::WHITE, 1, full_uv, BlendMode::Normal);
    head_slot.extra_attachments.push(region_att(
        "pro_head_blink",
        27.62,
        3.00,
        -90.0,
        79.92,
        78.72,
        11,
        full_uv,
    ));

    // 插槽 0..8：0 cape_main | 1 cape_glow_linked | 2 arm_R_sleeve | 3 torso | 4 arm_L_sleeve
    //           5 head_base | 6 hat_slot | 7 hit_body | 8 fx_crown_point
    s.slots = vec![
        SlotData {
            name: "cape_main".to_string(),
            bone_index: 3,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(cape_mesh)),
            extra_attachments: Vec::new(),
        },
        SlotData {
            name: "cape_glow_linked".to_string(),
            bone_index: 3,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Additive,
            visible: true,
            attachment: Some(Attachment::Mesh(cape_linked)),
            extra_attachments: Vec::new(),
        },
        tex_slot("arm_R_sleeve", 6, 66.17, 18.31, 90.0, 66.96, 161.04, Color::WHITE, 8, full_uv, BlendMode::Normal),
        tex_slot("torso", 1, 31.7, 0.24, -90.0, 132.96, 213.12, Color::WHITE, 2, full_uv, BlendMode::Normal),
        tex_slot("arm_L_sleeve", 5, 71.49, -13.17, 90.0, 63.36, 174.24, Color::WHITE, 7, full_uv, BlendMode::Normal),
        head_slot,
        SlotData {
            name: "hat_slot".to_string(),
            bone_index: 2,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: None,
            extra_attachments: Vec::new(),
        },
        SlotData {
            name: "hit_body".to_string(),
            bone_index: 1,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::BoundingBox(BoundingBoxAttachment {
                name: "hit_body".to_string(),
                polygon: vec![
                    Vec2::new(-70.0, -56.0),
                    Vec2::new(124.0, -56.0),
                    Vec2::new(124.0, 56.0),
                    Vec2::new(-70.0, 56.0),
                ],
                weights: Vec::new(),
                color: Color::new(0.32, 0.90, 0.48, 0.9),
            })),
            extra_attachments: Vec::new(),
        },
        SlotData {
            name: "fx_crown_point".to_string(),
            bone_index: 2,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Point(PointAttachment {
                name: "fx_crown_point".to_string(),
                x: 59.5,
                y: -10.0,
                rotation: 0.0,
                color: Color::new(0.98, 0.78, 0.26, 1.0),
            })),
            extra_attachments: Vec::new(),
        },
    ];

    s.skins = vec![
        Skin {
            name: lang.text("金冠礼帽", "Gold Crown").to_string(),
            entries: vec![skin_tex_entry(6, "gold_hat", 48.74, -0.12, -90.0, 126.96, 71.52, 4, full_uv)],
            bones: Vec::new(),
            constraints: Vec::new(),
        },
        Skin {
            name: lang.text("绯红披风", "Crimson Cloak").to_string(),
            entries: vec![
                skin_tex_entry(2, "crimson_arm_R", 66.53, 17.95, 90.0, 67.68, 161.76, 10, full_uv),
                skin_tex_entry(3, "crimson_torso", 31.82, 0.36, -90.0, 133.20, 213.36, 3, full_uv),
                skin_tex_entry(4, "crimson_arm_L", 71.50, -14.26, 90.0, 61.20, 174.72, 9, full_uv),
            ],
            bones: Vec::new(),
            constraints: Vec::new(),
        },
    ];

    let _ = compile_skeleton(&mut s);
    s.sync_linked_meshes();
    s
}

fn delta_pose(x: f32, y: f32, rotation: f32) -> BonePose {
    BonePose {
        x,
        y,
        rotation,
        scale_x: 0.0,
        scale_y: 0.0,
        shear_x: 0.0,
        shear_y: 0.0,
    }
}

fn build_pro_blend_pad(lang: Language) -> BlendPad2D {
    let mut pad = BlendPad2D::new(lang.text("星辉 2.5D 朝向盘", "Arcane 2.5D Gaze Pad"));
    pad.samples.extend([
        BlendPadSample {
            name: lang.text("左看", "Look Left").to_string(),
            x: -1.0,
            y: 0.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(-3.0, 0.0, 3.0) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(0.0, 4.0, 9.0) },
                BlendPadBoneDelta { bone_index: 5, pose_delta: delta_pose(0.0, 0.0, -5.0) },
                BlendPadBoneDelta { bone_index: 6, pose_delta: delta_pose(0.0, 0.0, 4.0) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
        BlendPadSample {
            name: lang.text("右看", "Look Right").to_string(),
            x: 1.0,
            y: 0.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(3.0, 0.0, -3.0) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(0.0, -4.0, -9.0) },
                BlendPadBoneDelta { bone_index: 5, pose_delta: delta_pose(0.0, 0.0, 5.0) },
                BlendPadBoneDelta { bone_index: 6, pose_delta: delta_pose(0.0, 0.0, -5.0) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
        BlendPadSample {
            name: lang.text("抬头", "Look Up").to_string(),
            x: 0.0,
            y: 1.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(0.0, 3.0, 0.0) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(3.0, 0.0, 5.0) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
        BlendPadSample {
            name: lang.text("低头", "Look Down").to_string(),
            x: 0.0,
            y: -1.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(0.0, -3.0, 0.0) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(-3.0, 0.0, -6.0) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
    ]);
    pad
}

fn vera_anim_showcase() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let mut a = empty_anim(
        "Showcase",
        2.6,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.3, x: 0.0, y: 3.5, curve: ease },
                    KeyframeVec2 { time: 2.6, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -2.4, curve: ease },
                    KeyframeF32 { time: 1.3, value: 2.4, curve: ease },
                    KeyframeF32 { time: 2.6, value: -2.4, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -1.8, curve: ease },
                    KeyframeF32 { time: 0.35, value: -4.2, curve: ease },
                    KeyframeF32 { time: 1.65, value: 4.2, curve: ease },
                    KeyframeF32 { time: 2.6, value: -1.8, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -4.5, curve: ease },
                    KeyframeF32 { time: 0.4, value: -8.5, curve: ease },
                    KeyframeF32 { time: 1.7, value: 7.5, curve: ease },
                    KeyframeF32 { time: 2.6, value: -4.5, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 1.5, curve: ease },
                    KeyframeF32 { time: 1.3, value: -5.5, curve: ease },
                    KeyframeF32 { time: 2.6, value: 1.5, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -1.5, curve: ease },
                    KeyframeF32 { time: 1.3, value: 5.0, curve: ease },
                    KeyframeF32 { time: 2.6, value: -1.5, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );
    // 优雅 120ms 眨眼帧切（插槽 5）
    a.slot_tracks.push(SlotTrack {
        slot_index: 5,
        attachment: vec![
            KeyframeAttachment { time: 0.0, name: Some("head_base".to_string()) },
            KeyframeAttachment { time: 1.55, name: Some("pro_head_blink".to_string()) },
            KeyframeAttachment { time: 1.68, name: Some("head_base".to_string()) },
        ],
        ..Default::default()
    });
    a
}

fn vera_anim_cast_spell() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;
    let mut a = empty_anim(
        "CastSpell",
        1.8,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.55, x: 0.0, y: 6.0, curve: out },
                    KeyframeVec2 { time: 1.15, x: 0.0, y: 4.0, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.55, value: -4.5, curve: ease },
                    KeyframeF32 { time: 1.15, value: 3.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.55, value: 6.0, curve: ease },
                    KeyframeF32 { time: 1.15, value: -3.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.55, value: -16.0, curve: out },
                    KeyframeF32 { time: 1.25, value: 10.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            // 双袖施法舒展动作
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.55, value: -26.0, curve: out },
                    KeyframeF32 { time: 1.15, value: -16.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.55, value: 22.0, curve: out },
                    KeyframeF32 { time: 1.15, value: 14.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );
    a.slot_tracks.push(SlotTrack {
        slot_index: 5,
        attachment: vec![
            KeyframeAttachment { time: 0.0, name: Some("head_base".to_string()) },
            KeyframeAttachment { time: 0.42, name: Some("pro_head_blink".to_string()) },
            KeyframeAttachment { time: 0.62, name: Some("head_base".to_string()) },
        ],
        ..Default::default()
    });
    a
}
