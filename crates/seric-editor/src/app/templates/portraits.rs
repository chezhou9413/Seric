//全身立绘沿原画标定关节，辅助道具和物理链使用各自的局部空间。
use super::assembly::{fitted, layer};
use super::portrait_motion::{cast_spell, happy_nod, showcase, sway, wave_hello};
use super::portrait_parts::{crimson, cut_layers, dancer, eyelids, flexible_end, mage};
use super::bone;
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Attachment, BlendMode, BlendPad2D, BlendPadBoneDelta, BlendPadSample, BonePose,
    BoundingBoxAttachment, Color, Constraint, Curve, DrawOrderGroup, DriverSource, LinkedMeshRef,
    PhysicsConstraint, PointAttachment, PropertyDriverTarget, PropertyTargetKind, SkeletonData,
    Skin, SkinEntry, SliderConstraint, SlotData, Vec2, compile_skeleton,
};

//以腰部为重心，头部旋转原点位于衣领，足底独立于上身的呼吸动作。
pub fn build_physics_portrait(lang: Language) -> SkeletonData {
    let bones = vec![
        bone("root", None, 29.0, 0.0, 49.438, 0.0),
        bone("body", Some(0), 65.0, 0.875, 5.906, 90.0),
        bone("head", Some(1), 41.0, 66.281, 0.875, 0.0),
        bone("ribbon_L1", Some(2), 55.0, 23.844, 29.531, -218.0),
        bone("ribbon_L2", Some(3), 52.0, 54.72, 7.774, 13.0),
        bone("ribbon_L3", Some(4), 52.0, 56.387, -6.532, 43.0),
        bone("ribbon_R1", Some(2), 49.0, 18.594, -19.688, -158.0),
        bone("ribbon_R2", Some(6), 49.0, 48.63, 1.822, 40.0),
        bone("ribbon_R3", Some(7), 48.0, 55.202, -0.379, -70.0),
        bone("arm_L", Some(1), 48.0, 50.969, 14.875, -197.0),
        bone("arm_R", Some(1), 32.0, 47.688, -19.25, -149.0),
        bone("forearm_L", Some(9), 40.0, 49.18, -0.748, -8.0),
        bone("wrist_L", Some(11), 29.0, 36.236, 0.967, 1.0),
        bone("forearm_R", Some(10), 32.0, 32.113, 0.355, 123.0),
        bone("wrist_R", Some(13), 28.0, 32.085, -0.414, -43.0),
        bone("skirt", Some(0), 68.0, 9.406, 4.594, -92.0),
        bone("koi", Some(0), 21.0, 65.406, 91.219, 0.0),
        bone("koi_tail", Some(16), 24.0, 3.0, 0.0, 180.0),
        bone("sash", Some(15), 60.0, 26.289, 30.686, 31.0),
        bone("leg_L", Some(0), 110.0, -11.813, -65.844, -104.0),
        bone("leg_R", Some(0), 125.0, -3.5, -62.781, -85.0),
    ];

    let mut constraints = Vec::new();
    for bi in 3..=8 {
        let mut p = PhysicsConstraint::new_default(format!("Phy_{}", bones[bi].name), bi);
        let segment = (bi - 3) % 3;
        p.wind = 0.16;
        p.wind_angle = 10.0;
        p.wind_turbulence = 0.15;
        p.gravity = 0.15;
        p.damping = 0.89 - segment as f32 * 0.04;
        p.strength = 42.0 - segment as f32 * 8.0;
        p.translate_mix = 0.0;
        p.max_angle = [1.2, 2.1, 3.4][segment];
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
    let fish = layer(16, fitted(&s.textures[2], "gold_koi", 18.0, 0.0, [0.5, 0.5]));
    slots.push(flexible_end(fish, &s, 17, 13.0));
    s.slots = slots;
    compile_skeleton(&mut s).expect("立绘物理与表情模板的骨架引用无效");
    s
}

//礼装的抬手位于画面左侧，掌心星盘和金冠按原画的手腕及发顶对齐。
pub fn build_pro_studio(lang: Language) -> SkeletonData {
    let bones = vec![
        bone("root", None, 29.0, -21.0, 50.969, 0.0),
        bone("body", Some(0), 60.0, 1.094, 10.281, 90.0),
        bone("head", Some(1), 43.0, 58.844, 11.375, 0.0),
        bone("cape_bone", Some(1), 99.0, 42.656, -14.437, -139.0),
        bone("cape_tip", Some(3), 72.0, 101.554, 0.124, -31.0),
        bone("arm_L", Some(1), 42.0, 43.094, 29.75, -200.0),
        bone("arm_R", Some(1), 36.0, 40.031, -18.812, -145.0),
        bone("ctrl_mood", Some(0), 20.0, 125.0, 83.125, 0.0),
        bone("forearm_L", Some(5), 39.0, 42.2, 0.461, 238.0),
        bone("wrist_L", Some(8), 27.0, 35.753, -4.337, 30.0),
        bone("forearm_R", Some(6), 30.0, 35.501, -2.693, -69.0),
        bone("wrist_R", Some(10), 15.0, 27.364, -0.277, 284.0),
        bone("skirt", Some(0), 75.0, -5.688, 6.125, -106.0),
        bone("star", Some(0), 16.0, -72.188, 87.5, 0.0),
        bone("orrery", Some(13), 23.0, 0.0, 0.0, 0.0),
        bone("cape_tassel", Some(4), 58.0, 66.923, -19.797, -17.0),
        bone("leg_L", Some(0), 110.0, -20.344, -68.031, -101.0),
        bone("leg_R", Some(0), 132.0, -9.844, -66.719, -83.0),
    ];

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
            driver_min_x: 80.0,
            driver_max_x: 170.0,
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
    //披风高光只叠加在布料上，基础色与绯红礼装共享同一套关节和轮廓。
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
    slots.push(eyelids(&s, &s.textures[1], [332.0, 143.5]));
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
    slots.push(layer(2, Attachment::Point(PointAttachment {
        name: "fx_crown_point".to_string(), x: 34.0, y: 9.0, rotation: 0.0,
        color: Color::new(0.98, 0.78, 0.26, 1.0),
    })));
    slots.push(layer(14, fitted(&s.textures[4], "star_orbit", 39.0, 0.0, [0.5, 0.5])));
    slots.push(layer(13, fitted(&s.textures[5], "heart_star", 19.0, 0.0, [0.5, 0.5])));
    s.slots = slots;
    let mut crown = fitted(&s.textures[3], "gold_hat", 21.0, -77.0, [0.5, 0.9]);
    if let Attachment::Region(region) = &mut crown {
        region.x += 34.0;
        region.y += 9.0;
    }
    s.skins = vec![
        Skin {
            name: lang.text("金冠礼帽", "Gold Crown").to_string(),
            entries: vec![SkinEntry { slot_index: 9, attachment: crown }],
            bones: Vec::new(),
            constraints: Vec::new(),
        },
        Skin {
            name: lang.text("绯红礼装", "Crimson Outfit").to_string(),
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

//拖动摇杆时只小幅移动肩颈，保持衣领和下颌的衔接。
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
