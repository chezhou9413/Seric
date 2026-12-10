// 内置演示工程：丝线灵偶（含跃起挥斩、待机呼吸、流光旋舞三段动画）

use crate::compiler::compile_skeleton;
use crate::math::Color;
use crate::model::{
    Animation, Attachment, BlendMode, BoneData, BonePose, BoneTrack, Constraint, Curve,
    EventKeyframe, InheritMode, KeyframeColor, KeyframeF32, KeyframeVec2, PhysicsConstraint,
    RegionAttachment, SkeletonData, Skin, SkinEntry, SliderConstraint, SlotData, SlotTrack,
};

// 生成可直接预览、编辑与导出的演示动画工程
pub fn create_demo_skeleton() -> SkeletonData {
    // 13 根层级骨骼：0根 1躯干 2头 3光环 4后腿 5前腿 6~8三节丝带披风 9后臂 10持剑臂 11光剑 12剑气特效
    let bones = vec![
        bone("根骨骼", None, 32.0, 0.0, -70.0, 0.0),
        bone("躯干", Some(0), 50.0, 0.0, 56.0, 90.0),
        bone("头部", Some(1), 42.0, 52.0, 0.0, 0.0),
        bone("头顶光环", Some(2), 20.0, 50.0, 0.0, 45.0),
        bone("后腿", Some(0), 52.0, -11.0, 56.0, -104.0),
        bone("前腿", Some(0), 52.0, 11.0, 56.0, -76.0),
        bone("丝带披风_1", Some(1), 44.0, 44.0, 14.0, 118.0),
        bone("丝带披风_2", Some(6), 42.0, 44.0, 0.0, 16.0),
        bone("丝带披风_3", Some(7), 38.0, 42.0, 0.0, 18.0),
        bone("后臂", Some(1), 36.0, 42.0, 16.0, 146.0),
        bone("持剑臂", Some(1), 36.0, 42.0, -16.0, -128.0),
        bone("光剑", Some(10), 94.0, 36.0, 0.0, 52.0),
        bone("剑气弧光", Some(1), 64.0, 26.0, -36.0, -65.0),
    ];

    // 按由后到前的绘制层级排列插槽
    let slots = vec![
        // 三节飘动丝带披风（最底层）
        slot("披风节1", 6, 22.0, 0.0, 0.0, 48.0, 18.0, Color::new(0.20, 0.62, 0.96, 0.94), BlendMode::Normal),
        slot("披风节2", 7, 21.0, 0.0, 0.0, 46.0, 14.0, Color::new(0.36, 0.78, 1.0, 0.88), BlendMode::Normal),
        slot("披风尾光", 8, 19.0, 0.0, 0.0, 44.0, 10.0, Color::new(0.55, 0.92, 1.0, 0.78), BlendMode::Additive),
        // 后臂与双腿
        slot("后臂甲", 9, 18.0, 0.0, 0.0, 38.0, 12.0, Color::new(0.34, 0.40, 0.50, 1.0), BlendMode::Normal),
        slot("后腿甲", 4, 26.0, 0.0, 0.0, 50.0, 14.0, Color::new(0.25, 0.30, 0.38, 1.0), BlendMode::Normal),
        slot("前腿甲", 5, 26.0, 0.0, 0.0, 50.0, 14.0, Color::new(0.34, 0.40, 0.50, 1.0), BlendMode::Normal),
        // 躯干与胸口核心
        slot("躯干主体", 1, 25.0, 0.0, 0.0, 50.0, 32.0, Color::new(0.84, 0.88, 0.94, 1.0), BlendMode::Normal),
        slot("胸口护甲", 1, 30.0, -3.0, 0.0, 28.0, 26.0, Color::new(0.22, 0.27, 0.36, 1.0), BlendMode::Normal),
        slot("核心晶石", 1, 30.0, -5.0, 45.0, 12.0, 12.0, Color::new(0.32, 0.86, 1.0, 0.95), BlendMode::Additive),
        // 头部、面罩、双目与光环
        slot("头盔主体", 2, 21.0, 0.0, 0.0, 40.0, 44.0, Color::new(0.92, 0.94, 0.98, 1.0), BlendMode::Normal),
        slot("暗色面罩", 2, 21.0, -8.0, 0.0, 20.0, 30.0, Color::new(0.11, 0.14, 0.20, 1.0), BlendMode::Normal),
        slot("左发光眼", 2, 22.0, -3.0, 0.0, 9.0, 6.0, Color::new(0.38, 0.92, 1.0, 0.98), BlendMode::Additive),
        slot("右发光眼", 2, 22.0, -15.0, 0.0, 9.0, 6.0, Color::new(0.38, 0.92, 1.0, 0.98), BlendMode::Additive),
        slot("光环外焰", 3, 0.0, 0.0, 0.0, 22.0, 22.0, Color::new(1.0, 0.72, 0.22, 0.65), BlendMode::Additive),
        slot("光环内核", 3, 0.0, 0.0, 0.0, 11.0, 11.0, Color::new(1.0, 0.86, 0.42, 1.0), BlendMode::Normal),
        // 持剑臂与发光能量刃
        slot("前臂甲", 10, 18.0, 0.0, 0.0, 38.0, 13.0, Color::new(0.56, 0.63, 0.74, 1.0), BlendMode::Normal),
        slot("剑柄", 11, 4.0, 0.0, 0.0, 18.0, 8.0, Color::new(0.18, 0.21, 0.27, 1.0), BlendMode::Normal),
        slot("金护手", 11, 13.0, 0.0, 0.0, 6.0, 24.0, Color::new(0.95, 0.74, 0.28, 1.0), BlendMode::Normal),
        slot("光剑刃光晕", 11, 56.0, 0.0, 0.0, 96.0, 24.0, Color::new(0.24, 0.76, 1.0, 0.62), BlendMode::Additive),
        slot("光剑刃心", 11, 55.0, 0.0, 0.0, 88.0, 9.0, Color::new(0.92, 0.99, 1.0, 0.98), BlendMode::Normal),
        // 斩击瞬间爆发的剑气弧光（非斩击帧缩至极小）
        slot("剑气外焰", 12, 34.0, 0.0, 0.0, 118.0, 30.0, Color::new(0.32, 0.84, 1.0, 0.68), BlendMode::Additive),
        slot("剑气金芒", 12, 38.0, 0.0, 0.0, 96.0, 12.0, Color::new(1.0, 0.84, 0.36, 0.82), BlendMode::Additive),
    ];

    // 两套内置换装皮肤（苍蓝光刃 / 炽焰赤刃）与物理/滑块约束演示
    let skins = vec![
        Skin {
            name: "苍蓝光刃（默认）".to_string(),
            entries: vec![],
            bones: vec![],
            constraints: vec![],
        },
        Skin {
            name: "炽焰赤刃".to_string(),
            entries: vec![
                skin_region(0, "赤焰披风1", 22.0, 0.0, 48.0, 18.0, Color::new(0.95, 0.28, 0.18, 0.94)),
                skin_region(1, "赤焰披风2", 21.0, 0.0, 46.0, 14.0, Color::new(1.0, 0.50, 0.20, 0.90)),
                skin_region(2, "赤焰尾光", 19.0, 0.0, 44.0, 10.0, Color::new(1.0, 0.78, 0.30, 0.85)),
                skin_region(18, "赤焰剑光晕", 56.0, 0.0, 96.0, 24.0, Color::new(1.0, 0.35, 0.16, 0.70)),
                skin_region(19, "赤焰刃心", 55.0, 0.0, 88.0, 9.0, Color::new(1.0, 0.95, 0.82, 0.98)),
            ],
            bones: vec![],
            constraints: vec![],
        },
    ];

    let constraints = vec![
        Constraint::Physics(PhysicsConstraint {
            inertia: 0.75,
            strength: 26.0,
            damping: 0.86,
            gravity: 0.35,
            wind: 0.45,
            rotate_mix: 0.85,
            translate_mix: 0.2,
            ..PhysicsConstraint::new_default("披风尾物理飘动".to_string(), 8)
        }),
        Constraint::Slider(SliderConstraint {
            name: "旋舞混合滑块".to_string(),
            animation_index: 2,
            value: 0.0,
            mix: 0.0,
            driver_bone: None,
            driver_min_x: -60.0,
            driver_max_x: 60.0,
            driver_source: crate::DriverSource::Manual,
            drive_properties_only: false,
            targets: Vec::new(),
        }),
    ];

    let mut data = SkeletonData {
        name: "丝线灵偶 · 跃起挥斩".to_string(),
        bones,
        slots,
        animations: vec![build_jump_slash_anim(), build_idle_anim(), build_spin_anim()],
        skins,
        constraints,
        textures: Vec::new(),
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
    compile_skeleton(&mut data).expect("内置演示骨架编译失败");
    data
}

// 动画 1：蓄力下蹲 -> 腾空跃起挥斩爆发剑气 -> 落地弹性缓冲（1.8s 循环）
fn build_jump_slash_anim() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    let out = Curve::EASE_OUT;
    let bounce = Curve::OVERSHOOT;

    Animation {
        name: "跃起挥斩".to_string(),
        duration: 1.8,
        bone_tracks: vec![
            // 根骨骼：起跳高度曲线
            BoneTrack {
                bone_index: 0,
                translate: vec![
                    kv2(0.0, 0.0, 0.0, ease),
                    kv2(0.32, -6.0, -8.0, out),
                    kv2(0.68, 18.0, 56.0, ease),
                    kv2(1.08, 22.0, 6.0, bounce),
                    kv2(1.28, 12.0, -6.0, ease),
                    kv2(1.8, 0.0, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 躯干：前倾俯冲与挤压拉伸
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    kv2(0.0, 0.0, 0.0, ease),
                    kv2(0.32, 0.0, -10.0, out),
                    kv2(0.68, 0.0, 4.0, ease),
                    kv2(1.22, 0.0, -12.0, bounce),
                    kv2(1.8, 0.0, 0.0, Curve::Linear),
                ],
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.32, 16.0, out),
                    kf(0.62, -22.0, out),
                    kf(0.92, -30.0, ease),
                    kf(1.25, -10.0, bounce),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                scale: vec![
                    kv2(0.0, 1.0, 1.0, ease),
                    kv2(0.32, 0.90, 1.12, out),
                    kv2(0.60, 1.10, 0.92, ease),
                    kv2(1.22, 0.88, 1.14, bounce),
                    kv2(1.8, 1.0, 1.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 头部：注视斩击方向
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.32, -10.0, ease),
                    kf(0.65, 16.0, out),
                    kf(1.25, 6.0, ease),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 头顶光环：持续旋转与跃起脉冲
            BoneTrack {
                bone_index: 3,
                rotate: vec![kf(0.0, 0.0, Curve::Linear), kf(1.8, 360.0, Curve::Linear)],
                scale: vec![
                    kv2(0.0, 1.0, 1.0, ease),
                    kv2(0.66, 1.32, 1.32, out),
                    kv2(1.15, 0.96, 0.96, ease),
                    kv2(1.8, 1.0, 1.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 双腿：蓄力屈膝、空中蹬展、落地回位
            BoneTrack {
                bone_index: 4,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.32, -26.0, out),
                    kf(0.68, -42.0, ease),
                    kf(1.22, -18.0, bounce),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 5,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.32, 24.0, out),
                    kf(0.68, 34.0, ease),
                    kf(1.22, 20.0, bounce),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 三节丝带披风：逐节延迟甩动形成流畅波浪跟随
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.35, -24.0, ease),
                    kf(0.75, 42.0, out),
                    kf(1.28, -16.0, ease),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 7,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.45, -34.0, ease),
                    kf(0.88, 48.0, out),
                    kf(1.40, -24.0, ease),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 8,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.55, -42.0, ease),
                    kf(1.02, 56.0, out),
                    kf(1.52, -28.0, ease),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 后臂：配合重心前后摆动
            BoneTrack {
                bone_index: 9,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.32, -32.0, ease),
                    kf(0.72, 46.0, out),
                    kf(1.25, -14.0, ease),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 持剑臂：高举蓄力 -> 迅猛前劈
            BoneTrack {
                bone_index: 10,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.34, 138.0, out),
                    kf(0.54, 152.0, out),
                    kf(0.74, -44.0, bounce),
                    kf(1.18, -28.0, ease),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 光剑：手腕甩出大弧度并伴随剑刃瞬间拉长爆发
            BoneTrack {
                bone_index: 11,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.36, 48.0, out),
                    kf(0.54, 58.0, out),
                    kf(0.74, -52.0, bounce),
                    kf(1.18, -22.0, ease),
                    kf(1.8, 0.0, Curve::Linear),
                ],
                scale: vec![
                    kv2(0.0, 1.0, 1.0, ease),
                    kv2(0.54, 1.05, 1.0, out),
                    kv2(0.68, 1.32, 1.38, out),
                    kv2(0.96, 1.0, 1.0, ease),
                    kv2(1.8, 1.0, 1.0, Curve::Linear),
                ],
                ..Default::default()
            },
            // 剑气弧光：仅在 0.56s~0.94s 挥斩瞬间爆发扫过
            BoneTrack {
                bone_index: 12,
                rotate: vec![
                    kf(0.0, 95.0, Curve::Step),
                    kf(0.56, 95.0, out),
                    kf(0.84, -68.0, ease),
                    kf(1.8, -68.0, Curve::Linear),
                ],
                scale: vec![
                    kv2(0.0, 0.001, 0.001, Curve::Step),
                    kv2(0.55, 0.001, 0.001, out),
                    kv2(0.64, 1.25, 1.45, out),
                    kv2(0.82, 1.05, 0.70, ease),
                    kv2(0.95, 0.001, 0.001, Curve::Step),
                    kv2(1.8, 0.001, 0.001, Curve::Linear),
                ],
                ..Default::default()
            },
        ],
        // 剑气外焰/金芒平滑透明度渐显与消散
        slot_tracks: vec![
            SlotTrack {
                slot_index: 20,
                color: vec![
                    KeyframeColor { time: 0.54, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: out },
                    KeyframeColor { time: 0.64, color: Color::WHITE, curve: ease },
                    KeyframeColor { time: 0.94, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Linear },
                ],
                visible: vec![],
                attachment: vec![],
                dark_color: vec![],
            },
            SlotTrack {
                slot_index: 21,
                color: vec![
                    KeyframeColor { time: 0.54, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: out },
                    KeyframeColor { time: 0.64, color: Color::WHITE, curve: ease },
                    KeyframeColor { time: 0.94, color: Color::new(1.0, 1.0, 1.0, 0.0), curve: Curve::Linear },
                ],
                visible: vec![],
                attachment: vec![],
                dark_color: vec![],
            },
        ],
        deform_tracks: vec![],
        ik_tracks: vec![],
        transform_tracks: vec![],
        path_tracks: vec![],
        physics_tracks: vec![],
        particle_tracks: vec![],
        trail_tracks: vec![],
        blend_pad_tracks: vec![],
        draw_order: vec![],
        events: vec![
            EventKeyframe {
                time: 0.64,
                name: "slash_hit".to_string(),
                int_value: 1,
                float_value: 1.0,
                string_value: "剑气命中判定".to_string(),
            },
            EventKeyframe {
                time: 1.22,
                name: "land".to_string(),
                int_value: 0,
                float_value: 0.6,
                string_value: "落地尘埃".to_string(),
            },
        ],
    }
}

// 动画 2：柔和待机呼吸与丝带波浪飘动（2.0s 循环）
fn build_idle_anim() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    Animation {
        name: "待机呼吸".to_string(),
        duration: 2.0,
        bone_tracks: vec![
            BoneTrack {
                bone_index: 1,
                translate: vec![
                    kv2(0.0, 0.0, 0.0, ease),
                    kv2(1.0, 0.0, 6.0, ease),
                    kv2(2.0, 0.0, 0.0, Curve::Linear),
                ],
                scale: vec![
                    kv2(0.0, 1.0, 1.0, ease),
                    kv2(1.0, 1.04, 0.98, ease),
                    kv2(2.0, 1.0, 1.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    kf(0.0, -3.0, ease),
                    kf(1.0, 4.0, ease),
                    kf(2.0, -3.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![kf(0.0, 0.0, Curve::Linear), kf(2.0, 180.0, Curve::Linear)],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 6,
                rotate: vec![
                    kf(0.0, -10.0, ease),
                    kf(1.0, 14.0, ease),
                    kf(2.0, -10.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 7,
                rotate: vec![
                    kf(0.0, 12.0, ease),
                    kf(0.5, -16.0, ease),
                    kf(1.5, 22.0, ease),
                    kf(2.0, 12.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 8,
                rotate: vec![
                    kf(0.0, 18.0, ease),
                    kf(0.75, -24.0, ease),
                    kf(1.75, 26.0, ease),
                    kf(2.0, 18.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 10,
                rotate: vec![
                    kf(0.0, -6.0, ease),
                    kf(1.0, 8.0, ease),
                    kf(2.0, -6.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 12,
                scale: vec![kv2(0.0, 0.001, 0.001, Curve::Step)],
                ..Default::default()
            },
        ],
        slot_tracks: vec![],
        deform_tracks: vec![],
        ik_tracks: vec![],
        transform_tracks: vec![],
        path_tracks: vec![],
        physics_tracks: vec![],
        particle_tracks: vec![],
        trail_tracks: vec![],
        blend_pad_tracks: vec![],
        draw_order: vec![],
        events: vec![],
    }
}

// 动画 3：空中 360° 流光回旋（1.5s 循环）
fn build_spin_anim() -> Animation {
    let ease = Curve::EASE_IN_OUT;
    Animation {
        name: "流光旋舞".to_string(),
        duration: 1.5,
        bone_tracks: vec![
            BoneTrack {
                bone_index: 0,
                translate: vec![
                    kv2(0.0, 0.0, 0.0, ease),
                    kv2(0.75, 0.0, 42.0, ease),
                    kv2(1.5, 0.0, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 1,
                rotate: vec![kf(0.0, 0.0, ease), kf(1.5, -360.0, Curve::Linear)],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 10,
                rotate: vec![
                    kf(0.0, 0.0, ease),
                    kf(0.75, 75.0, ease),
                    kf(1.5, 0.0, Curve::Linear),
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 12,
                rotate: vec![kf(0.0, 0.0, Curve::Linear), kf(1.5, -720.0, Curve::Linear)],
                scale: vec![
                    kv2(0.0, 0.001, 0.001, ease),
                    kv2(0.75, 1.15, 1.15, ease),
                    kv2(1.5, 0.001, 0.001, Curve::Linear),
                ],
                ..Default::default()
            },
        ],
        slot_tracks: vec![],
        deform_tracks: vec![],
        ik_tracks: vec![],
        transform_tracks: vec![],
        path_tracks: vec![],
        physics_tracks: vec![],
        particle_tracks: vec![],
        trail_tracks: vec![],
        blend_pad_tracks: vec![],
        draw_order: vec![],
        events: vec![EventKeyframe {
            time: 0.75,
            name: "spin_burst".to_string(),
            int_value: 1,
            float_value: 1.0,
            string_value: "旋舞爆发".to_string(),
        }],
    }
}

fn bone(name: &str, parent: Option<usize>, length: f32, x: f32, y: f32, rotation: f32) -> BoneData {
    BoneData {
        name: name.to_string(),
        parent,
        length,
        inherit: InheritMode::Normal,
        setup: BonePose {
            x,
            y,
            rotation,
            scale_x: 1.0,
            scale_y: 1.0,
            shear_x: 0.0,
            shear_y: 0.0,
        },
        control: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn slot(
    name: &str,
    bone_index: usize,
    x: f32,
    y: f32,
    rotation: f32,
    width: f32,
    height: f32,
    color: Color,
    blend_mode: BlendMode,
) -> SlotData {
    SlotData {
        name: name.to_string(),
        bone_index,
        color: Color::WHITE,
        dark_color: Color::BLACK_ZERO,
        blend_mode,
        visible: true,
        attachment: Some(Attachment::Region(RegionAttachment {
            name: name.to_string(),
            x,
            y,
            rotation,
            width,
            height,
            color,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        })),
        extra_attachments: Vec::new(),
    }
}

fn skin_region(
    slot_index: usize,
    name: &str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: Color,
) -> SkinEntry {
    SkinEntry {
        slot_index,
        attachment: Attachment::Region(RegionAttachment {
            name: name.to_string(),
            x,
            y,
            rotation: 0.0,
            width,
            height,
            color,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        }),
    }
}

fn kf(time: f32, value: f32, curve: Curve) -> KeyframeF32 {
    KeyframeF32 { time, value, curve }
}

fn kv2(time: f32, x: f32, y: f32, curve: Curve) -> KeyframeVec2 {
    KeyframeVec2 { time, x, y, curve }
}
