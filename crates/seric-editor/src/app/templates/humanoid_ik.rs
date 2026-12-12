//双脚 IK、围巾、斜挎包与纸飞机。

use super::motion::{blink, foot, run_stride, travel, turn};
use super::assembly::{far, fitted, layer, strip};
use super::{bone, bone_ctrl, empty_anim};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Animation, BoneControl, BoneTrack, Constraint, Curve,
    IkConstraint, KeyframeF32, KeyframeVec2, PhysicsConstraint, SkeletonData,
    compile_skeleton,
};

//教学沙箱保留完整动作和围巾物理，双脚的 IK 由学员挂接。
pub fn build_humanoid_ik(lang: Language, bound: bool) -> SkeletonData {
    // 骨骼索引（保留 thigh_L=8, shin_L=9, ik_foot_L=12 契约供第 5B 课教学）：
    // 0 root | 1 hip | 2 torso | 3 head | 4 arm_L | 5 forearm_L | 6 arm_R | 7 forearm_R
    // 8 thigh_L | 9 shin_L | 10 thigh_R | 11 shin_R | 12 ik_foot_L | 13 ik_foot_R
    // 14 scarf_1 | 15 scarf_2
    let bones = vec![
        bone("root", None, 30.0, 0.0, -108.0, 0.0),
        bone("hip", Some(0), 21.0, 0.0, 112.0, 90.0),
        bone("torso", Some(1), 61.0, 9.0, 0.0, -4.0),
        bone("head", Some(2), 37.0, 55.6, 2.0, 6.0),
        bone("arm_L", Some(2), 36.0, 44.0, 16.5, 169.0),
        bone("forearm_L", Some(4), 32.0, 36.0, 0.0, 35.0),
        bone("arm_R", Some(2), 36.0, 44.0, -11.0, -166.0),
        bone("forearm_R", Some(6), 32.0, 36.0, 0.0, 14.0),
        bone("thigh_L", Some(1), 59.0, 0.0, 10.0, -171.3),
        bone("shin_L", Some(8), 56.0, 59.0, 0.0, -25.3),
        bone("thigh_R", Some(1), 59.0, 0.0, -10.0, -163.4),
        bone("shin_R", Some(10), 56.0, 59.0, 0.0, -24.6),
        bone_ctrl("ik_foot_L", Some(0), 22.0, -17.0, 0.0, 0.0, BoneControl::ik_target()),
        bone_ctrl("ik_foot_R", Some(0), 22.0, 19.0, 0.0, 0.0, BoneControl::ik_target()),
        bone("scarf_1", Some(2), 41.0, 53.0, 8.0, 127.0),
        bone("scarf_2", Some(14), 42.0, 41.0, 0.0, 11.0),
        bone("wrist_L", Some(5), 11.0, 32.0, 0.0, 0.0),
        bone("wrist_R", Some(7), 11.0, 32.0, 0.0, 0.0),
        foot("foot_L", 9, 56.0),
        foot("foot_R", 11, 56.0),
        bone("satchel", Some(1), 23.0, 21.0, 21.0, 166.0),
        bone("feather", Some(20), 16.0, 20.0, -9.0, 0.0),
        bone("paper_plane", Some(0), 21.0, 74.0, 195.0, -4.0),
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
        name: lang.text("双足行走与奔跑", "Biped Walk and Run").to_string(),
        bones,
        slots: Vec::new(),
        skins: Vec::new(),
        constraints,
        animations: vec![anim_idle(), anim_walk(), anim_run()],
        textures: vec![
            ensure_texture_asset(1, BuiltinSprite::IkHead),
            ensure_texture_asset(2, BuiltinSprite::IkTorso),
            ensure_texture_asset(3, BuiltinSprite::IkSleeveL),
            ensure_texture_asset(4, BuiltinSprite::IkSleeveR),
            ensure_texture_asset(5, BuiltinSprite::IkLegL),
            ensure_texture_asset(6, BuiltinSprite::IkLegR),
            ensure_texture_asset(7, BuiltinSprite::IkPelvis),
            ensure_texture_asset(8, BuiltinSprite::IkScarfTail),
            ensure_texture_asset(9, BuiltinSprite::IkBlink),
            ensure_texture_asset(10, BuiltinSprite::IkHand),
            ensure_texture_asset(11, BuiltinSprite::IkShoe),
            ensure_texture_asset(12, BuiltinSprite::IkBag),
            ensure_texture_asset(13, BuiltinSprite::IkFeather),
            ensure_texture_asset(14, BuiltinSprite::IkPlane),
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
    let t = &s.textures;
    let mut head = layer(3, fitted(&t[0], "head_block", 40.0, -90.0, [0.51, 0.888]));
    head.extra_attachments.push(fitted(&t[8], "head_blink", 40.0, -90.0, [0.51, 0.888]));
    //裤腿和袖子沿关节连续蒙皮，手套和鞋各自绕腕、踝转动。
    s.slots = vec![
        layer(14, strip(&s, "scarf_tail", &[14, 15], &t[7], [4.0, 8.0])),
        far(layer(17, fitted(&t[9], "hand_R", 13.5, 90.0, [0.59, 0.22])), true),
        far(layer(6, strip(&s, "sleeve_R", &[6, 7], &t[3], [10.0, 4.0])), false),
        far(layer(10, strip(&s, "trousers_R", &[10, 11], &t[5], [11.0, 5.0])), false),
        far(layer(19, fitted(&t[10], "shoe_R", 21.0, 0.0, [0.312, 0.278])), false),
        layer(8, strip(&s, "trousers_L", &[8, 9], &t[4], [11.0, 5.0])),
        layer(18, fitted(&t[10], "shoe_L", 21.0, 0.0, [0.312, 0.278])),
        layer(2, fitted(&t[1], "torso_body", 67.0, -90.0, [0.486, 0.869])),
        layer(1, fitted(&t[6], "pelvis_hip", 27.0, -90.0, [0.5, 0.502])),
        layer(21, fitted(&t[12], "bag_charm", 19.0, 90.0, [0.5, 0.04])),
        layer(20, fitted(&t[11], "mailbag", 27.0, 90.0, [0.5, 0.087])),
        head,
        layer(16, fitted(&t[9], "hand_L", 13.5, 90.0, [0.504, 0.22])),
        layer(4, strip(&s, "sleeve_L", &[4, 5], &t[2], [10.0, 4.0])),
        layer(22, fitted(&t[13], "paper_plane", 16.0, 0.0, [0.5, 0.5])),
    ];
    compile_skeleton(&mut s).expect("双足模板的骨架引用无效");
    s
}

//待机时重心微沉，头部、前臂和围巾依次跟随。
fn anim_idle() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let mut a = empty_anim(
        "Idle",
        1.8,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.9, x: 0.0, y: -2.8, curve: ease },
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
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 0.9, x: 0.8, y: 0.0, curve: ease },
                    KeyframeVec2 { time: 1.8, x: 0.0, y: 0.0, curve: Curve::Linear },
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
    );
    a.bone_tracks.extend([
        turn(16, &[(0.0, 0.0), (0.32, -3.0), (1.17, 4.0), (1.8, 0.0)]),
        turn(17, &[(0.0, 0.0), (0.29, 3.0), (1.24, -4.0), (1.8, 0.0)]),
        turn(20, &[(0.0, -1.0), (0.67, 2.0), (1.53, -2.0), (1.8, -1.0)]),
        turn(21, &[(0.0, -5.0), (0.94, 6.5), (1.8, -5.0)]),
        BoneTrack {
            rotate: turn(22, &[(0.0, 2.0), (0.52, 9.0), (1.42, -5.0), (1.8, 2.0)]).rotate,
            ..travel(22, &[(0.0, -4.0, -5.0), (0.88, 4.0, 7.0), (1.8, -4.0, -5.0)])
        },
    ]);
    a.slot_tracks.push(blink(11, "head_block", "head_blink", 1.16));
    a
}

// 动画 2：标准 IK 步态循环（双脚弧线迈步 + 重心双峰起伏 + 对侧摆臂与肘部跟随）
fn anim_walk() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;
    let mut a = empty_anim(
        "Walk",
        1.0,
        vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.0, x: 0.0, y: -6.0, curve: out },
                    KeyframeVec2 { time: 0.25, x: 0.0, y: -1.0, curve: ease },
                    KeyframeVec2 { time: 0.5, x: 0.0, y: -6.0, curve: out },
                    KeyframeVec2 { time: 0.75, x: 0.0, y: -1.0, curve: ease },
                    KeyframeVec2 { time: 1.0, x: 0.0, y: -6.0, curve: Curve::Linear },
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
                    KeyframeVec2 { time: 0.00, x: 37.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.47, x: -8.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.55, x: -14.0, y: 5.0, curve: out },
                    KeyframeVec2 { time: 0.73, x: 10.0, y: 17.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.92, x: 38.0, y: 6.0, curve: ease },
                    KeyframeVec2 { time: 1.00, x: 37.0, y: 0.0, curve: ease },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 13,
                translate: vec![
                    KeyframeVec2 { time: 0.00, x: -38.3, y: 1.9, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.05, x: -42.0, y: 5.0, curve: out },
                    KeyframeVec2 { time: 0.23, x: -18.0, y: 17.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.42, x: 10.0, y: 6.0, curve: ease },
                    KeyframeVec2 { time: 0.50, x: 9.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.97, x: -36.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 1.00, x: -38.3, y: 1.9, curve: ease },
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
    );
    //脚跟轻触后踩平，脚尖在支撑期末离开地面。
    a.bone_tracks.extend([
        turn(16, &[(0.0, -4.0), (0.1, -8.0), (0.60, 9.0), (1.0, -4.0)]),
        turn(17, &[(0.0, 5.0), (0.1, 9.0), (0.60, -8.0), (1.0, 5.0)]),
        turn(18, &[(0.0, 5.0), (0.07, 0.0), (0.42, 0.0), (0.57, -19.0), (0.71, -11.0), (0.92, 10.0), (1.0, 5.0)]),
        turn(19, &[(0.0, -10.0), (0.07, -19.0), (0.21, -11.0), (0.42, 10.0), (0.50, 5.0), (0.57, 0.0), (0.92, 0.0), (1.0, -10.0)]),
        turn(20, &[(0.0, -6.0), (0.13, -9.0), (0.63, 6.0), (1.0, -6.0)]),
        turn(21, &[(0.0, -4.0), (0.24, -15.0), (0.76, 12.0), (1.0, -4.0)]),
        travel(22, &[(0.0, -2.0, -5.0), (0.58, 6.0, 6.0), (1.0, -2.0, -5.0)]),
    ]);
    a
}

// 动画 3：元气奔跑循环（大幅摆臂屈肘 + 前倾冲刺 + 围巾高扬）
fn anim_run() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;
    let mut a = empty_anim(
        "Run",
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
                bone_index: 4,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -32.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 42.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: -32.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 22.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 32.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 22.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 43.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: -34.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 43.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 7,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 45.0, curve: ease },
                    KeyframeF32 { time: 0.36, value: 28.0, curve: ease },
                    KeyframeF32 { time: 0.72, value: 45.0, curve: Curve::Linear },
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
    );
    a.bone_tracks.extend(run_stride(12, 18, 32.0, [12.0, -14.0]));
    a.bone_tracks.extend([
        turn(16, &[(0.0, -9.0), (0.08, -13.0), (0.45, 9.0), (0.72, -9.0)]),
        turn(17, &[(0.0, 7.0), (0.09, 9.0), (0.44, -13.0), (0.72, 7.0)]),
        turn(20, &[(0.0, -7.0), (0.12, -17.0), (0.46, 9.0), (0.72, -7.0)]),
        turn(21, &[(0.0, -3.0), (0.19, -24.0), (0.54, 15.0), (0.72, -3.0)]),
        travel(22, &[(0.0, 8.0, 4.0), (0.34, 3.0, -4.0), (0.72, 8.0, 4.0)]),
    ]);
    a
}
