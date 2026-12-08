// 内置程序化模版工程与教程沙箱骨架生成器（纯核心数据构建，不依赖任何界面模块）

use crate::config::i18n::Language;
use seric_core::demo::create_demo_skeleton;
use seric_core::{
    Animation, Attachment, BlendMode, BoneData, BonePose, BoneTrack, BoundingBoxAttachment, Color,
    Constraint, Curve, DrawOrderGroup, DriverSource, IkConstraint, InheritMode, KeyframeF32,
    KeyframeVec2, LinkedMeshRef, PhysicsConstraint, PointAttachment, PropertyDriverTarget,
    PropertyTargetKind, RegionAttachment, SkeletonData, SkeletonInstance, Skin, SkinEntry,
    SliderConstraint, SlotData, Vec2, auto_bind_mesh_weights_opts, compile_skeleton,
    region_to_mesh,
};
use seric_plugin_api::SandboxPreset;

// 根据预设类型构建可立即渲染与编辑的骨架工程（供首页模版与教程沙箱复用）
pub fn build_template_skeleton(preset: SandboxPreset, lang: Language) -> SkeletonData {
    match preset {
        SandboxPreset::Blank => build_blank(lang),
        SandboxPreset::HumanoidIk => build_humanoid_ik(lang, true),
        SandboxPreset::IkRigging => build_humanoid_ik(lang, false),
        SandboxPreset::PhysicsPortrait => build_physics_portrait(lang),
        SandboxPreset::RibbonRigging => {
            let mut ribbon = build_mesh_practice(lang, true);
            //只摆动固定端，后两节的拖尾由学员建立的约束产生。
            ribbon.animations[0].bone_tracks.retain(|track| track.bone_index == 1);
            ribbon
        }
        SandboxPreset::MeshPractice => build_mesh_practice(lang, true),
        SandboxPreset::SkinningPractice => build_mesh_practice(lang, false),
        SandboxPreset::ProStudio => build_pro_studio(lang),
        SandboxPreset::DemoFull | SandboxPreset::None => create_demo_skeleton(),
    }
}

fn bone(name: &str, parent: Option<usize>, len: f32, x: f32, y: f32, rot: f32) -> BoneData {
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

fn region_slot(name: &str, bone_index: usize, x: f32, y: f32, w: f32, h: f32, col: Color) -> SlotData {
    SlotData {
        name: name.to_string(),
        bone_index,
        color: Color::WHITE,
        dark_color: Color::BLACK_ZERO,
        blend_mode: BlendMode::Normal,
        visible: true,
        attachment: Some(Attachment::Region(RegionAttachment {
            name: name.to_string(),
            x,
            y,
            rotation: 0.0,
            width: w,
            height: h,
            color: col,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        })),
        extra_attachments: Vec::new(),
    }
}

fn empty_anim(name: &str, duration: f32, bone_tracks: Vec<BoneTrack>) -> Animation {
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
        draw_order: Vec::new(),
        events: Vec::new(),
    }
}

fn build_blank(lang: Language) -> SkeletonData {
    let mut s = SkeletonData {
        name: lang.text("空白工程", "Blank Project").to_string(),
        bones: vec![
            bone("root", None, 40.0, 0.0, 0.0, 0.0),
            bone("body", Some(0), 70.0, 0.0, 0.0, 90.0),
        ],
        slots: vec![region_slot("body_block", 1, 35.0, 0.0, 74.0, 32.0, Color::new(0.36, 0.62, 0.92, 1.0))],
        skins: Vec::new(),
        constraints: Vec::new(),
        animations: vec![empty_anim("Idle", 1.5, Vec::new())],
        textures: Vec::new(),
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);
    s
}

fn build_humanoid_ik(lang: Language, bound: bool) -> SkeletonData {
    let bones = vec![
        bone("root", None, 32.0, 0.0, -110.0, 0.0),
        bone("hip", Some(0), 28.0, 0.0, 110.0, 90.0),
        bone("torso", Some(1), 68.0, 22.0, 0.0, 0.0),
        bone("head", Some(2), 48.0, 68.0, 0.0, 0.0),
        bone("arm_L", Some(2), 52.0, 56.0, 22.0, 145.0),
        bone("forearm_L", Some(4), 48.0, 52.0, 0.0, -24.0),
        bone("arm_R", Some(2), 52.0, 56.0, -22.0, -145.0),
        bone("forearm_R", Some(6), 48.0, 52.0, 0.0, 24.0),
        bone("thigh_L", Some(1), 58.0, 0.0, 16.0, 174.0),
        bone("shin_L", Some(8), 58.0, 58.0, 0.0, 12.0),
        bone("thigh_R", Some(1), 58.0, 0.0, -16.0, -174.0),
        bone("shin_R", Some(10), 58.0, 58.0, 0.0, -12.0),
        bone("ik_foot_L", Some(0), 22.0, -24.0, 2.0, 0.0),
        bone("ik_foot_R", Some(0), 22.0, 24.0, 2.0, 0.0),
    ];

    let slots = vec![
        region_slot("leg_R_thigh", 10, 29.0, 0.0, 62.0, 18.0, Color::new(0.24, 0.44, 0.68, 1.0)),
        region_slot("leg_R_shin", 11, 29.0, 0.0, 62.0, 15.0, Color::new(0.30, 0.56, 0.82, 1.0)),
        region_slot("arm_R_up", 6, 26.0, 0.0, 54.0, 14.0, Color::new(0.28, 0.50, 0.76, 1.0)),
        region_slot("arm_R_lo", 7, 24.0, 0.0, 50.0, 12.0, Color::new(0.38, 0.66, 0.92, 1.0)),
        region_slot("torso_body", 2, 34.0, 0.0, 74.0, 44.0, Color::new(0.22, 0.68, 0.64, 1.0)),
        region_slot("head_block", 3, 24.0, 0.0, 46.0, 46.0, Color::new(0.95, 0.72, 0.34, 1.0)),
        region_slot("leg_L_thigh", 8, 29.0, 0.0, 62.0, 18.0, Color::new(0.28, 0.52, 0.78, 1.0)),
        region_slot("leg_L_shin", 9, 29.0, 0.0, 62.0, 15.0, Color::new(0.36, 0.66, 0.92, 1.0)),
        region_slot("arm_L_up", 4, 26.0, 0.0, 54.0, 14.0, Color::new(0.32, 0.76, 0.70, 1.0)),
        region_slot("arm_L_lo", 5, 24.0, 0.0, 50.0, 12.0, Color::new(0.45, 0.86, 0.78, 1.0)),
    ];

    let constraints = vec![
        Constraint::Ik(IkConstraint {
            name: "IK_Foot_L".to_string(),
            bones: vec![8, 9],
            target_bone: 12,
            mix: 1.0,
            bend_positive: true,
            softness: 0.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }),
        Constraint::Ik(IkConstraint {
            name: "IK_Foot_R".to_string(),
            bones: vec![10, 11],
            target_bone: 13,
            mix: 1.0,
            bend_positive: false,
            softness: 0.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }),
    ];

    let ease = Curve::EASE_IN_OUT;
    let idle = empty_anim(
        "Idle",
        1.6,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.8, x: 0.0, y: -6.0, curve: ease },
                    KeyframeVec2 { time: 1.6, x: 0.0, y: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.8, value: 6.0, curve: ease },
                    KeyframeF32 { time: 1.6, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                    KeyframeF32 { time: 0.8, value: -6.0, curve: ease },
                    KeyframeF32 { time: 1.6, value: 0.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );

    let mut s = SkeletonData {
        name: lang.text("双足角色 IK 模板", "Humanoid IK Template").to_string(),
        bones,
        slots,
        skins: Vec::new(),
        constraints: if bound { constraints } else { Vec::new() },
        animations: vec![idle],
        textures: Vec::new(),
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);
    s
}

fn build_physics_portrait(lang: Language) -> SkeletonData {
    let bones = vec![
        bone("root", None, 30.0, 0.0, -90.0, 0.0),
        bone("body", Some(0), 84.0, 0.0, 20.0, 90.0),
        bone("head", Some(1), 60.0, 84.0, 0.0, 0.0),
        bone("ribbon_L1", Some(2), 46.0, 38.0, 28.0, 155.0),
        bone("ribbon_L2", Some(3), 46.0, 46.0, 0.0, 10.0),
        bone("ribbon_L3", Some(4), 44.0, 46.0, 0.0, 10.0),
        bone("ribbon_R1", Some(2), 46.0, 38.0, -28.0, -155.0),
        bone("ribbon_R2", Some(6), 46.0, 46.0, 0.0, -10.0),
        bone("ribbon_R3", Some(7), 44.0, 46.0, 0.0, -10.0),
    ];
    let slots = vec![
        region_slot("ribbon_L_1", 3, 23.0, 0.0, 50.0, 18.0, Color::new(0.92, 0.44, 0.62, 1.0)),
        region_slot("ribbon_L_2", 4, 23.0, 0.0, 50.0, 15.0, Color::new(0.95, 0.56, 0.72, 1.0)),
        region_slot("ribbon_L_3", 5, 22.0, 0.0, 48.0, 12.0, Color::new(0.98, 0.70, 0.82, 1.0)),
        region_slot("ribbon_R_1", 6, 23.0, 0.0, 50.0, 18.0, Color::new(0.38, 0.74, 0.96, 1.0)),
        region_slot("ribbon_R_2", 7, 23.0, 0.0, 50.0, 15.0, Color::new(0.50, 0.82, 0.98, 1.0)),
        region_slot("ribbon_R_3", 8, 22.0, 0.0, 48.0, 12.0, Color::new(0.68, 0.90, 1.0, 1.0)),
        region_slot("portrait_body", 1, 42.0, 0.0, 88.0, 58.0, Color::new(0.28, 0.34, 0.48, 1.0)),
        region_slot("portrait_head", 2, 30.0, 0.0, 62.0, 62.0, Color::new(0.96, 0.84, 0.72, 1.0)),
    ];

    let mut constraints = Vec::new();
    for (i, &bi) in [3usize, 4, 5, 6, 7, 8].iter().enumerate() {
        let mut p = PhysicsConstraint::new_default(format!("Phy_{}", bones[bi].name), bi);
        p.wind = 0.55;
        p.wind_angle = 12.0;
        p.wind_turbulence = 0.45;
        p.damping = 0.84 - (i % 3) as f32 * 0.04;
        p.strength = 36.0 - (i % 3) as f32 * 5.0;
        constraints.push(Constraint::Physics(p));
    }

    let ease = Curve::EASE_IN_OUT;
    let sway = empty_anim(
        "Sway",
        2.0,
        vec![
            BoneTrack {
                bone_index: 1,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -6.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 6.0, curve: ease },
                    KeyframeF32 { time: 2.0, value: -6.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -8.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 8.0, curve: ease },
                    KeyframeF32 { time: 2.0, value: -8.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );

    let mut s = SkeletonData {
        name: lang.text("二次元物理飘带模板", "Physics Portrait Template").to_string(),
        bones,
        slots,
        skins: Vec::new(),
        constraints,
        animations: vec![sway],
        textures: Vec::new(),
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);
    s
}

fn build_mesh_practice(lang: Language, bound: bool) -> SkeletonData {
    let bones = vec![
        bone("root", None, 28.0, -105.0, 0.0, 0.0),
        bone("seg_1", Some(0), 70.0, 0.0, 0.0, 0.0),
        bone("seg_2", Some(1), 70.0, 70.0, 0.0, 0.0),
        bone("seg_3", Some(2), 70.0, 70.0, 0.0, 0.0),
    ];
    let reg = RegionAttachment {
        name: "soft_ribbon".to_string(),
        x: 105.0,
        y: 0.0,
        rotation: 0.0,
        width: 220.0,
        height: 68.0,
        color: Color::new(0.32, 0.82, 0.78, 1.0),
        texture_id: 0,
        uv: [0.0, 0.0, 1.0, 1.0],
        sequence: None,
    };
    let mut mesh = region_to_mesh(&reg, 6, 3);

    let ease = Curve::EASE_IN_OUT;
    let wave = empty_anim(
        "Wave",
        1.8,
        vec![
            BoneTrack {
                bone_index: 1,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -14.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: 14.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: -14.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 18.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: -18.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 18.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -20.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: 20.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: -20.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );

    let mut s = SkeletonData {
        name: lang.text("柔性网格与权重练习", "Mesh & Weight Practice").to_string(),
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
        textures: Vec::new(),
        draw_order_groups: Vec::new(),
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);

    // 基于装配态世界坐标自动生成多骨平滑权重，打开即可直接演示柔体弯曲与权重热力图
    let mut inst = SkeletonInstance::new(&s);
    inst.set_animation(&s, None, false);
    inst.evaluate_at(&s, 0.0);
    let bone_lengths: Vec<f32> = s.bones.iter().map(|b| b.length).collect();
    if bound {
        auto_bind_mesh_weights_opts(&mut mesh, 1, &[1, 2, 3], &bone_lengths, &inst.world_transforms, 3, 2.2);
    }
    s.slots[0].attachment = Some(Attachment::Mesh(mesh));
    s
}

// 进阶综合工程模板：包含双皮肤叠加、跨插槽链接网格、碰撞框、挂点、绘制顺序组与属性驱动器
fn build_pro_studio(lang: Language) -> SkeletonData {
    let bones = vec![
        bone("root", None, 28.0, 0.0, -90.0, 0.0),
        bone("body", Some(0), 76.0, 0.0, 20.0, 90.0),
        bone("head", Some(1), 52.0, 76.0, 0.0, 0.0),
        bone("cape_bone", Some(1), 64.0, 58.0, -14.0, -155.0),
        bone("ctrl_mood", Some(0), 22.0, 125.0, 60.0, 0.0),
    ];

    let cape_reg = RegionAttachment {
        name: "cape_main".to_string(),
        x: 32.0,
        y: 0.0,
        rotation: 0.0,
        width: 82.0,
        height: 44.0,
        color: Color::new(0.28, 0.56, 0.86, 0.96),
        texture_id: 0,
        uv: [0.0, 0.0, 1.0, 1.0],
        sequence: None,
    };
    let cape_mesh = region_to_mesh(&cape_reg, 4, 2);
    let mut cape_linked = cape_mesh.clone();
    cape_linked.name = "cape_glow_linked".to_string();
    cape_linked.color = Color::new(0.46, 0.88, 0.84, 0.55);
    cape_linked.parent_mesh = Some(LinkedMeshRef {
        skin: None,
        slot_index: 0,
        attachment_name: "cape_main".to_string(),
        inherit_deform: true,
    });

    let slots = vec![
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
        region_slot("torso", 1, 38.0, 0.0, 78.0, 48.0, Color::new(0.26, 0.34, 0.52, 1.0)),
        region_slot("head_base", 2, 26.0, 0.0, 56.0, 56.0, Color::new(0.96, 0.84, 0.72, 1.0)),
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
                    Vec2::new(0.0, -28.0),
                    Vec2::new(82.0, -28.0),
                    Vec2::new(82.0, 28.0),
                    Vec2::new(0.0, 28.0),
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
                x: 56.0,
                y: 0.0,
                rotation: 0.0,
                color: Color::new(0.98, 0.78, 0.26, 1.0),
            })),
            extra_attachments: Vec::new(),
        },
    ];

    let skins = vec![
        Skin {
            name: lang.text("金冠礼帽", "Gold Crown").to_string(),
            entries: vec![SkinEntry {
                slot_index: 4,
                attachment: Attachment::Region(RegionAttachment {
                    name: "gold_hat".to_string(),
                    x: 56.0,
                    y: 0.0,
                    rotation: 0.0,
                    width: 22.0,
                    height: 54.0,
                    color: Color::new(0.96, 0.76, 0.26, 1.0),
                    texture_id: 0,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    sequence: None,
                }),
            }],
            bones: Vec::new(),
            constraints: Vec::new(),
        },
        Skin {
            name: lang.text("绯红披风", "Crimson Cloak").to_string(),
            entries: vec![SkinEntry {
                slot_index: 2,
                attachment: Attachment::Region(RegionAttachment {
                    name: "crimson_torso".to_string(),
                    x: 38.0,
                    y: 0.0,
                    rotation: 0.0,
                    width: 82.0,
                    height: 52.0,
                    color: Color::new(0.78, 0.24, 0.36, 1.0),
                    texture_id: 0,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    sequence: None,
                }),
            }],
            bones: Vec::new(),
            constraints: Vec::new(),
        },
    ];

    let constraints = vec![Constraint::Slider(SliderConstraint {
        name: lang.text("属性驱动_点头", "Driver_HeadNod").to_string(),
        animation_index: 0,
        value: 0.5,
        mix: 1.0,
        driver_bone: Some(4),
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
    })];

    let ease = Curve::EASE_IN_OUT;
    let idle = empty_anim(
        "Showcase",
        2.0,
        vec![
            BoneTrack {
                bone_index: 1,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -4.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 4.0, curve: ease },
                    KeyframeF32 { time: 2.0, value: -4.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -8.0, curve: ease },
                    KeyframeF32 { time: 1.0, value: 12.0, curve: ease },
                    KeyframeF32 { time: 2.0, value: -8.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
        ],
    );

    let mut s = SkeletonData {
        name: lang.text("进阶换装与属性驱动工坊", "Pro Skins & Drivers Studio").to_string(),
        bones,
        slots,
        skins,
        constraints,
        animations: vec![idle],
        textures: Vec::new(),
        draw_order_groups: vec![DrawOrderGroup {
            name: lang.text("披风层次组", "Cape Layer Group").to_string(),
            slots: vec![0, 1],
            color: [96, 178, 236],
            collapsed: false,
        }],
        hierarchy_groups: Vec::new(),
        control_pins: Vec::new(),
        audio_tracks: Vec::new(),
        auto_mesh_settings: Default::default(),
        update_order: Vec::new(),
        topology_revision: 0,
    };
    let _ = compile_skeleton(&mut s);
    s.sync_linked_meshes();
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
            SandboxPreset::PhysicsPortrait,
            SandboxPreset::MeshPractice,
            SandboxPreset::ProStudio,
            SandboxPreset::DemoFull,
        ];
        for preset in presets {
            let skel = build_template_skeleton(preset, Language::ZhCn);
            assert!(!skel.bones.is_empty(), "模版 {:?} 缺少骨骼", preset);
            let mut inst = SkeletonInstance::new(&skel);
            inst.evaluate_at(&skel, 0.2);
        }
    }
}
