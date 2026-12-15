//双脚 IK、围巾、小包与纸飞机。

use super::motion::{blink, foot, run_stride, travel, turn};
use super::assembly::{far, fitted, layer, strip};
use super::{bone, bone_ctrl, empty_anim};
use crate::app::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Animation, BoneControl, BoneTrack, Constraint, Curve,
    IkConstraint, InheritMode, KeyframeVec2, PhysicsConstraint, SkeletonData,
    compile_skeleton,
};

//教学沙箱保留完整动作和围巾物理，双脚的 IK 由学员挂接。
pub fn build_humanoid_ik(lang: Language, bound: bool) -> SkeletonData {
    // 骨骼索引（保留 thigh_L=8, shin_L=9, ik_foot_L=12 契约供第 5B 课教学）：
    // 0 root | 1 hip | 2 torso | 3 head | 4 arm_L | 5 forearm_L | 6 arm_R | 7 forearm_R
    // 8 thigh_L | 9 shin_L | 10 thigh_R | 11 shin_R | 12 ik_foot_L | 13 ik_foot_R
    // 14 scarf_1 | 15 scarf_2
    //头盔底座在胸甲原图的 (150, 54)，倾身时只让它跟随颈轴平移。
    let mut head = bone("head", Some(2), 31.0, 51.4, 0.0, 90.0);
    head.inherit = InheritMode::OnlyTranslation;
    let bones = vec![
        bone("root", None, 30.0, 0.0, -106.0, 0.0),
        bone("hip", Some(0), 16.0, 0.0, 110.0, 90.0),
        bone("torso", Some(1), 51.4, 7.0, 0.0, 0.0),
        head,
        bone("arm_L", Some(2), 36.0, 40.0, 17.5, 167.0),
        bone("forearm_L", Some(4), 32.0, 36.0, 0.0, 22.0),
        bone("arm_R", Some(2), 36.0, 40.0, -15.5, -171.0),
        bone("forearm_R", Some(6), 32.0, 36.0, 0.0, 18.0),
        //按两侧踝轴到髋轴的距离反求静止角度，未添加 IK 的教学案例也能站稳。
        bone("thigh_L", Some(1), 59.0, 0.0, 10.0, -168.142),
        bone("shin_L", Some(8), 56.0, 59.0, 0.0, -32.919),
        bone("thigh_R", Some(1), 59.0, 0.0, -10.0, -159.822),
        bone("shin_R", Some(10), 56.0, 59.0, 0.0, -32.919),
        bone_ctrl("ik_foot_L", Some(0), 22.0, -18.0, 0.0, 0.0, BoneControl::ik_target()),
        bone_ctrl("ik_foot_R", Some(0), 22.0, 18.0, 0.0, 0.0, BoneControl::ik_target()),
        bone("scarf_1", Some(2), 41.0, 48.5, 7.0, 132.0),
        bone("scarf_2", Some(14), 42.0, 41.0, 0.0, 8.0),
        bone("wrist_L", Some(5), 11.0, 32.0, 0.0, 0.0),
        bone("wrist_R", Some(7), 11.0, 32.0, 0.0, 0.0),
        foot("foot_L", 9, 56.0),
        foot("foot_R", 11, 56.0),
        bone("satchel", Some(1), 23.0, 17.0, 17.0, 169.0),
        bone("feather", Some(20), 16.0, 21.0, -9.0, 0.0),
        bone("paper_plane", Some(0), 21.0, 79.0, 188.0, -4.0),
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
    //眼灯开合时共用面罩正下方的中心点，手腕和脚踝落在贴图的转轴上。
    let visor = |tex, name| fitted(tex, name, 40.0, -90.0, [226.0 / 428.0, 331.0 / 378.0]);
    let mut head = layer(3, visor(&t[0], "head_block"));
    head.extra_attachments.push(visor(&t[8], "head_blink"));
    let ankle = [102.0 / 360.0, 70.0 / 283.0];
    let wrist_y = 43.0 / 254.0;
    //四肢沿关节连续蒙皮，手掌和脚掌分别绕手腕和脚踝转动。
    s.slots = vec![
        layer(14, strip(&s, "scarf_tail", &[14, 15], &t[7], [4.0, 8.0])),
        far(layer(17, fitted(&t[9], "hand_R", 13.5, 90.0, [0.51, wrist_y])), true),
        far(layer(6, strip(&s, "sleeve_R", &[6, 7], &t[3], [10.0, 4.0])), false),
        far(layer(10, strip(&s, "trousers_R", &[10, 11], &t[5], [11.0, 5.0])), false),
        far(layer(19, fitted(&t[10], "shoe_R", 21.0, 0.0, ankle)), false),
        layer(8, strip(&s, "trousers_L", &[8, 9], &t[4], [11.0, 5.0])),
        layer(18, fitted(&t[10], "shoe_L", 21.0, 0.0, ankle)),
        layer(2, fitted(&t[1], "torso_body", 65.0, -90.0, [150.0 / 315.0, 382.0 / 415.0])),
        layer(1, fitted(&t[6], "pelvis_hip", 27.0, -90.0, [0.5, 0.5])),
        layer(21, fitted(&t[12], "bag_charm", 19.0, 90.0, [0.5, 0.04])),
        layer(20, fitted(&t[11], "mailbag", 27.0, 90.0, [0.5, 0.087])),
        head,
        layer(16, fitted(&t[9], "hand_L", 13.5, 90.0, [0.49, wrist_y])),
        layer(4, strip(&s, "sleeve_L", &[4, 5], &t[2], [10.0, 4.0])),
        layer(22, fitted(&t[13], "paper_plane", 16.0, 0.0, [0.5, 0.5])),
    ];
    compile_skeleton(&mut s).expect("双足模板的骨架引用无效");
    s
}

//待机时腰部轻微起伏，面罩随纸飞机轻抬再回正。
fn anim_idle() -> Animation {
    let mut a = empty_anim("Idle", 1.8, vec![
        travel(1, &[(0.0, 0.0, 0.0), (0.72, 0.0, -2.0), (1.8, 0.0, 0.0)]),
        turn(2, &[(0.0, 0.0), (0.83, -1.8), (1.8, 0.0)]),
        turn(3, &[(0.0, 0.0), (0.6, 1.5), (1.22, 0.0), (1.8, 0.0)]),
        turn(4, &[(0.0, 0.0), (0.89, -3.0), (1.8, 0.0)]),
        turn(5, &[(0.0, 0.0), (1.03, 6.0), (1.8, 0.0)]),
        turn(6, &[(0.0, 0.0), (0.81, 3.0), (1.8, 0.0)]),
        turn(7, &[(0.0, 0.0), (1.08, -4.0), (1.8, 0.0)]),
        turn(14, &[(0.0, 0.0), (0.78, -6.0), (1.8, 0.0)]),
        turn(20, &[(0.0, 0.0), (0.86, 3.0), (1.8, 0.0)]),
        turn(21, &[(0.0, 0.0), (1.09, -6.0), (1.8, 0.0)]),
        BoneTrack {
            rotate: turn(22, &[(0.0, 0.0), (0.45, 9.0), (1.26, -4.0), (1.8, 0.0)]).rotate,
            ..travel(22, &[(0.0, 0.0, 0.0), (0.73, 6.0, 8.0), (1.8, 0.0, 0.0)])
        },
    ]);
    a.slot_tracks.push(blink(11, "head_block", "head_blink", 1.16));
    a
}

//先匀速向后蹬地，再屈膝收脚。两只脚使用同一轨迹，相差半个步态周期。
fn walk_step(target: usize, sole: usize, offset: f32, phase: usize) -> [BoneTrack; 2] {
    let keys = [
        (0.0, 26.0, 0.7, 5.0, Curve::Linear),
        (0.07, 19.0, 0.0, 0.0, Curve::Linear),
        (0.25, 1.0, 0.0, 0.0, Curve::Linear),
        (0.43, -17.0, 0.0, 0.0, Curve::Linear),
        (0.50, -24.0, 2.8, -11.0, Curve::EASE_OUT),
        (0.62, -25.0, 12.5, -24.0, Curve::EASE_IN_OUT),
        (0.76, -1.0, 17.0, -8.0, Curve::EASE_IN_OUT),
        (0.92, 23.0, 6.0, 10.0, Curve::Linear),
    ];
    let mut foot = BoneTrack { bone_index: target, ..Default::default() };
    let mut angles = Vec::new();
    for i in 0..=keys.len() {
        let j = i + phase;
        let (time, x, y, angle, curve) = keys[j % keys.len()];
        let time = time - keys[phase].0 + (j / keys.len()) as f32;
        foot.translate.push(KeyframeVec2 { time, x: x + offset, y, curve });
        angles.push((time, angle));
    }
    [foot, turn(sole, &angles)]
}

//行走时髋部在支撑腿正上方升高，手臂和对侧腿同向摆动。
fn anim_walk() -> Animation {
    let mut a = empty_anim("Walk", 1.0, vec![
        travel(1, &[(0.0, 0.0, -3.0), (0.09, 0.0, -5.0), (0.30, 0.0, 1.5),
            (0.50, 0.0, -3.0), (0.59, 0.0, -5.0), (0.80, 0.0, 1.5), (1.0, 0.0, -3.0)]),
        turn(2, &[(0.0, -4.0), (0.12, -5.5), (0.35, -2.0), (0.5, -4.0),
            (0.62, -5.5), (0.85, -2.0), (1.0, -4.0)]),
        turn(3, &[(0.0, 0.0), (0.15, -0.9), (0.4, 0.0), (0.65, -0.9), (1.0, 0.0)]),
        turn(4, &[(0.0, -12.0), (0.25, 6.0), (0.50, 35.0), (0.75, 9.0), (1.0, -12.0)]),
        turn(5, &[(0.0, -6.0), (0.24, 0.0), (0.56, 16.0), (0.86, 1.0), (1.0, -6.0)]),
        turn(6, &[(0.0, 13.0), (0.25, -13.0), (0.50, -34.0), (0.75, -16.0), (1.0, 13.0)]),
        turn(7, &[(0.0, 19.0), (0.32, 4.0), (0.50, -2.0), (0.74, 4.0), (1.0, 19.0)]),
        turn(14, &[(0.0, -6.0), (0.22, 3.0), (0.5, -6.0), (0.72, 3.0), (1.0, -6.0)]),
        turn(16, &[(0.0, -4.0), (0.12, -9.0), (0.62, 8.0), (1.0, -4.0)]),
        turn(17, &[(0.0, 5.0), (0.12, 8.0), (0.62, -9.0), (1.0, 5.0)]),
        turn(20, &[(0.0, -4.0), (0.12, -8.0), (0.62, 7.0), (1.0, -4.0)]),
        turn(21, &[(0.0, -6.0), (0.21, -14.0), (0.72, 11.0), (1.0, -6.0)]),
        travel(22, &[(0.0, -3.0, 1.0), (0.6, 5.0, 7.0), (1.0, -3.0, 1.0)]),
    ]);
    a.bone_tracks.extend(walk_step(12, 18, 13.0, 0));
    a.bone_tracks.extend(walk_step(13, 19, -13.0, 4));
    a
}

//落地压低重心，蹬伸后腾空。髋关节只作小幅旋转，主要前倾来自胸甲。
fn anim_run() -> Animation {
    let mut a = empty_anim("Run", 0.72, vec![
        BoneTrack {
            rotate: turn(1, &[(0.0, -3.0), (0.18, -1.0), (0.36, -3.0), (0.54, -1.0), (0.72, -3.0)]).rotate,
            ..travel(1, &[(0.0, 0.0, -6.5), (0.07, 0.0, -11.0), (0.18, 0.0, 0.5),
                (0.26, 0.0, 4.0), (0.36, 0.0, -6.5), (0.43, 0.0, -11.0),
                (0.54, 0.0, 0.5), (0.62, 0.0, 4.0), (0.72, 0.0, -6.5)])
        },
        turn(2, &[(0.0, -12.0), (0.10, -15.0), (0.27, -10.0), (0.36, -12.0),
            (0.46, -15.0), (0.63, -10.0), (0.72, -12.0)]),
        turn(3, &[(0.0, 0.0), (0.1, -1.6), (0.27, 0.4), (0.36, 0.0),
            (0.46, -1.6), (0.63, 0.4), (0.72, 0.0)]),
        turn(4, &[(0.0, -20.0), (0.18, 18.0), (0.36, 59.0), (0.54, 19.0), (0.72, -20.0)]),
        turn(5, &[(0.0, 28.0), (0.12, 19.0), (0.39, 44.0), (0.63, 36.0), (0.72, 28.0)]),
        turn(6, &[(0.0, 37.0), (0.18, -3.0), (0.36, -42.0), (0.54, -4.0), (0.72, 37.0)]),
        turn(7, &[(0.0, 48.0), (0.27, 40.0), (0.36, 32.0), (0.48, 23.0), (0.72, 48.0)]),
        turn(14, &[(0.0, -13.0), (0.18, -19.0), (0.36, -13.0), (0.54, -19.0), (0.72, -13.0)]),
        turn(16, &[(0.0, -4.0), (0.10, -10.0), (0.45, 6.0), (0.72, -4.0)]),
        turn(17, &[(0.0, 4.0), (0.09, 6.0), (0.46, -10.0), (0.72, 4.0)]),
        turn(20, &[(0.0, -5.0), (0.11, -15.0), (0.47, 6.0), (0.72, -5.0)]),
        turn(21, &[(0.0, -3.0), (0.18, -22.0), (0.53, 13.0), (0.72, -3.0)]),
        travel(22, &[(0.0, 8.0, 4.0), (0.34, 3.0, -4.0), (0.72, 8.0, 4.0)]),
    ]);
    a.bone_tracks.extend(run_stride(12, 18, 34.0, [13.0, -13.0]));
    a
}
