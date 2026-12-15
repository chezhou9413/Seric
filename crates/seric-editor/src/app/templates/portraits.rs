//全身立绘沿原画标定关节，辅助道具和物理链使用各自的局部空间。
use super::assembly::{fitted, layer};
use super::portrait_motion::{cast_spell, happy_nod, showcase, sway, wave_hello};
use super::portrait_parts::{UNIT, crimson, cut_layers, dancer, eyelids, flexible_end, mage, plate_rig};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Attachment, BlendMode, BlendPad2D, BlendPadBoneDelta, BlendPadSample, BonePose,
    BoundingBoxAttachment, Color, Constraint, Curve, DrawOrderGroup, DriverSource, LinkedMeshRef,
    PhysicsConstraint, PointAttachment, PropertyDriverTarget, PropertyTargetKind, SkeletonData,
    Skin, SkinEntry, SliderConstraint, SlotData, Vec2, compile_skeleton,
};

//头部绕颈部转动，上身起伏时双脚保持不动。
pub fn build_physics_portrait(lang: Language) -> SkeletonData {
    //坐标取自 1024 × 1536 原图。头部竖轴过面罩中心 (505,130)，两侧线缆沿中线分段。
    let bones = plate_rig(&[
        ("root", None, [507, 595, 635, 595]),
        ("body", Some(0), [511, 524, 511, 262]),
        ("head", Some(1), [505, 224, 505, 35]),
        ("ribbon_L1", Some(2), [378, 126, 231, 220]),
        ("ribbon_L2", Some(3), [231, 220, 106, 509]),
        ("ribbon_L3", Some(4), [106, 509, 104, 629]),
        ("ribbon_R1", Some(2), [632, 154, 717, 362]),
        ("ribbon_R2", Some(6), [717, 362, 893, 484]),
        ("ribbon_R3", Some(7), [893, 484, 899, 587]),
        ("arm_L", Some(1), [408, 294, 345, 489]),
        ("arm_R", Some(1), [611, 315, 679, 400]),
        ("forearm_L", Some(9), [345, 489, 273, 652]),
        ("wrist_L", Some(11), [273, 652, 244, 760]),
        ("forearm_R", Some(10), [679, 400, 760, 257]),
        ("wrist_R", Some(13), [760, 257, 859, 209]),
        ("skirt", Some(0), [507, 524, 507, 678]),
        ("koi", Some(14), [817, 109, 881, 109]),
        ("koi_tail", Some(16), [802, 109, 748, 109]),
        ("sash", Some(15), [633, 641, 803, 842]),
        ("leg_L", Some(0), [441, 632, 366, 1381]),
        ("leg_R", Some(0), [573, 632, 648, 1397]),
    ]);

    let mut constraints = Vec::new();
    for bi in 3..=8 {
        let mut p = PhysicsConstraint::new_default(format!("Phy_{}", bones[bi].name), bi);
        let segment = (bi - 3) % 3;
        p.wind = 0.07;
        p.wind_angle = 10.0;
        p.wind_turbulence = 0.15;
        p.gravity = 0.15;
        p.damping = 0.89 - segment as f32 * 0.04;
        p.strength = 42.0 - segment as f32 * 8.0;
        p.translate_mix = 0.0;
        p.max_angle = [0.7, 1.6, 2.8][segment];
        constraints.push(Constraint::Physics(p));
    }

    let mut s = SkeletonData {
        name: lang.text("立绘物理与表情", "Portrait Physics and Expressions").to_string(),
        bones,
        slots: Vec::new(),
        skins: Vec::new(),
        constraints,
        animations: vec![sway(), happy_nod(), wave_hello()],
        textures: vec![
            ensure_texture_asset(1, BuiltinSprite::PortraitArt),
            ensure_texture_asset(2, BuiltinSprite::PortraitBlink),
            ensure_texture_asset(3, BuiltinSprite::PortraitKoi),
        ],
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        //第 14 课由学员建立姿态混合盘。
        blend_pads: Vec::new(),
        state_machine: None,
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };

    let mut slots = cut_layers(&s, &[
        ("twintail_L", 3), ("twintail_R", 6), ("body", 1), ("sleeve_R", 10),
        ("sleeve_L", 9), ("head", 2), ("skirt", 15), ("legs", 0), ("sash", 18),
    ], &[include_bytes!(concat!(env!("OUT_DIR"), "/portrait_art.mask"))], dancer);
    slots.push(eyelids(&s, &s.textures[1], [504.5, 130.5]));
    let drone = layer(16, fitted(&s.textures[2], "gold_koi", 78.0 * UNIT, 0.0, [0.5, 0.5]));
    slots.push(flexible_end(drone, &s, 17, 32.0 * UNIT));
    s.slots = slots;
    compile_skeleton(&mut s).expect("立绘物理与表情模板的骨架引用无效");
    s
}

//全息球对准画面左侧的手掌，天线随头部转动。
pub fn build_pro_studio(lang: Language) -> SkeletonData {
    //面罩中心 (375,143) 与颈座同轴。左右腕关节分别位于 (100,326) 和 (493,557)。
    let bones = plate_rig(&[
        ("root", None, [379, 595, 507, 595]),
        ("body", Some(0), [375, 524, 375, 270]),
        ("head", Some(1), [375, 233, 375, 52]),
        ("cape_bone", Some(1), [498, 317, 793, 608]),
        ("cape_tip", Some(3), [793, 608, 807, 948]),
        ("arm_L", Some(1), [265, 291, 201, 442]),
        ("arm_R", Some(1), [469, 313, 567, 458]),
        ("ctrl_mood", Some(0), [950, 215, 1022, 215]),
        ("forearm_L", Some(5), [201, 442, 100, 326]),
        ("wrist_L", Some(8), [100, 326, 32, 253]),
        ("forearm_R", Some(6), [567, 458, 493, 557]),
        ("wrist_R", Some(10), [493, 557, 427, 607]),
        ("skirt", Some(0), [379, 524, 379, 678]),
        ("star", Some(9), [95, 141, 153, 141]),
        ("orrery", Some(13), [95, 141, 165, 141]),
        ("cape_tassel", Some(4), [807, 948, 702, 1198]),
        ("leg_L", Some(0), [313, 632, 238, 1381]),
        ("leg_R", Some(0), [445, 632, 520, 1397]),
    ]);

    let mut cape_phy = PhysicsConstraint::new_default("Phy_Cape_Tip".to_string(), 4);
    cape_phy.wind = 0.18;
    cape_phy.translate_mix = 0.0;
    cape_phy.max_angle = 2.5;
    cape_phy.wind_angle = 195.0;
    cape_phy.gravity = 0.15;
    cape_phy.strength = 26.0;
    cape_phy.damping = 0.84;

    let constraints = vec![
        Constraint::Slider(SliderConstraint {
            name: lang.text("属性驱动_点头", "Driver_HeadNod").to_string(),
            animation_index: 0,
            value: 0.5,
            mix: 1.0,
            driver_bone: Some(7),
            driver_min_x: bones[7].setup.x - 45.0,
            driver_max_x: bones[7].setup.x + 45.0,
            driver_source: DriverSource::BoneX,
            drive_properties_only: true,
            targets: vec![PropertyDriverTarget {
                kind: PropertyTargetKind::BoneRotation,
                target_index: 2,
                min_value: -5.0,
                max_value: 5.0,
                additive: true,
                curve: Curve::Linear,
            }],
        }),
        Constraint::Physics(cape_phy),
    ];

    //朝向混合盘可由摇杆或鼠标视线控制。
    let blend_pad = build_pro_blend_pad(lang);

    let mut s = SkeletonData {
        name: lang.text("换装与属性驱动", "Outfits and Property Drivers").to_string(),
        bones,
        slots: Vec::new(),
        skins: Vec::new(),
        constraints,
        animations: vec![showcase(), cast_spell()],
        textures: vec![
            ensure_texture_asset(1, BuiltinSprite::ProArt),
            ensure_texture_asset(2, BuiltinSprite::ProBlink),
            ensure_texture_asset(3, BuiltinSprite::ProCrimson),
            ensure_texture_asset(4, BuiltinSprite::ProCrownHat),
            ensure_texture_asset(5, BuiltinSprite::ProOrrery),
            ensure_texture_asset(6, BuiltinSprite::ProStar),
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

    let mut slots = cut_layers(&s, &[
        ("cape_main", 3), ("arm_L", 5), ("bodice", 1), ("head", 2),
        ("arm_R", 6), ("skirt", 12), ("legs", 0),
    ], &[
        include_bytes!(concat!(env!("OUT_DIR"), "/pro_art.mask")),
        include_bytes!(concat!(env!("OUT_DIR"), "/pro_crimson.mask")),
    ], mage);
    //高光沿用源网格的权重，蓝白和红白两套外壳共用关节和轮廓。
    let Some(Attachment::Mesh(cape)) = &slots[0].attachment else {
        unreachable!("披风分件需要网格");
    };
    let mut linked = cape.clone();
    linked.name = "cape_glow_linked".to_owned();
    linked.color = Color::new(0.54, 0.36, 0.62, 0.16);
    linked.parent_mesh = Some(LinkedMeshRef {
        slot_index: 0, skin: None, attachment_name: cape.name.clone(), inherit_deform: true,
    });
    let mut glow = layer(3, Attachment::Mesh(linked));
    glow.blend_mode = BlendMode::Additive;
    slots.insert(1, glow);
    slots.push(eyelids(&s, &s.textures[1], [375.0, 143.5]));
    slots.push(SlotData {
        name: "hat_slot".to_string(), bone_index: 2, color: Color::WHITE, dark_color: Color::BLACK_ZERO,
        blend_mode: BlendMode::Normal, visible: true, attachment: None, extra_attachments: Vec::new(),
    });
    slots.push(layer(1, Attachment::BoundingBox(BoundingBoxAttachment {
        name: "hit_body".to_string(),
        polygon: vec![
            Vec2::new(-64.0, -33.0), Vec2::new(53.0, -33.0),
            Vec2::new(53.0, 35.0), Vec2::new(-64.0, 35.0),
        ],
        weights: Vec::new(),
        color: Color::new(0.32, 0.90, 0.48, 0.9),
    })));
    //天线底座与挂点都在 (375,48)，沿头部局部 X 轴从颈座向上量。
    let antenna_x = (233.0 - 48.0) * UNIT;
    slots.push(layer(2, Attachment::Point(PointAttachment {
        name: "fx_crown_point".to_string(), x: antenna_x, y: 0.0, rotation: 0.0,
        color: Color::new(0.98, 0.78, 0.26, 1.0),
    })));
    slots.push(layer(14, fitted(&s.textures[4], "star_orbit", 154.0 * UNIT, 0.0, [0.5, 0.5])));
    slots.push(layer(13, fitted(&s.textures[5], "heart_star", 101.0 * UNIT, 0.0, [171.0 / 343.0, 226.0 / 453.0])));
    s.slots = slots;
    let mut antenna = fitted(&s.textures[3], "gold_hat", 96.0 * UNIT, -90.0, [156.0 / 313.0, 171.0 / 208.0]);
    if let Attachment::Region(region) = &mut antenna {
        region.x += antenna_x;
    }
    s.skins = vec![
        Skin {
            name: lang.text("天线", "Antenna").to_string(),
            entries: vec![SkinEntry { slot_index: 9, attachment: antenna }],
            bones: Vec::new(),
            constraints: Vec::new(),
        },
        Skin {
            name: lang.text("红色外壳", "Red shell").to_string(),
            entries: (0..8).map(|i| crimson(&s, i, &format!("crimson_{}", s.slots[i].name), 3)).collect(),
            bones: Vec::new(),
            constraints: Vec::new(),
        },
    ];
    compile_skeleton(&mut s).expect("换装与属性驱动模板的骨架引用无效");
    s
}

//记录混合盘采样点相对装配姿势的增量。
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

//拖动摇杆时小幅移动肩颈，保持头部与躯干衔接。
fn build_pro_blend_pad(lang: Language) -> BlendPad2D {
    let mut pad = BlendPad2D::new(lang.text("立绘 2.5D 朝向盘", "Arcane 2.5D Gaze Pad"));
    pad.samples.extend([
        BlendPadSample {
            name: lang.text("左看", "Look Left").to_string(),
            x: -1.0,
            y: 0.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(-1.0, 0.0, 1.3) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(0.0, 1.3, 3.9) },
                BlendPadBoneDelta { bone_index: 5, pose_delta: delta_pose(0.0, 0.0, -2.1) },
                BlendPadBoneDelta { bone_index: 6, pose_delta: delta_pose(0.0, 0.0, 1.7) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
        BlendPadSample {
            name: lang.text("右看", "Look Right").to_string(),
            x: 1.0,
            y: 0.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(1.0, 0.0, -1.3) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(0.0, -1.3, -3.9) },
                BlendPadBoneDelta { bone_index: 5, pose_delta: delta_pose(0.0, 0.0, 2.1) },
                BlendPadBoneDelta { bone_index: 6, pose_delta: delta_pose(0.0, 0.0, -2.1) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
        BlendPadSample {
            name: lang.text("抬头", "Look Up").to_string(),
            x: 0.0,
            y: 1.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(0.0, 1.0, 0.0) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(1.0, 0.0, 2.1) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
        BlendPadSample {
            name: lang.text("低头", "Look Down").to_string(),
            x: 0.0,
            y: -1.0,
            bone_deltas: vec![
                BlendPadBoneDelta { bone_index: 1, pose_delta: delta_pose(0.0, -1.0, 0.0) },
                BlendPadBoneDelta { bone_index: 2, pose_delta: delta_pose(-1.0, 0.0, -2.6) },
            ],
            slot_deforms: Vec::new(),
            draw_order: None,
        },
    ]);
    pad
}
