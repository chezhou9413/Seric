// 内置商业级模版工程与教程沙箱骨架生成器入口及共享构网/装配工具

mod demo_full;
mod humanoid_ik;
mod portraits;

pub use demo_full::build_demo_full;

use super::builtin_assets::{BuiltinSprite, ensure_texture_asset};
use crate::config::i18n::Language;
use seric_core::{
    Affine2D, Animation, Attachment, BlendMode, BoneControl, BoneData, BonePose, BoneTrack, Color,
    Curve, InheritMode, KeyframeF32, KeyframeVec2, MeshAttachment, RegionAttachment, SkeletonData,
    SkeletonInstance, SkinEntry, SlotData, Vec2, auto_bind_mesh_weights_opts, compile_skeleton,
    region_to_mesh,
};
use seric_plugin_api::SandboxPreset;

// 根据预设类型构建可立即渲染与编辑的骨架工程（供首页模版与教程沙箱复用）
pub fn build_template_skeleton(preset: SandboxPreset, lang: Language) -> SkeletonData {
    match preset {
        SandboxPreset::Blank => build_blank(lang),
        SandboxPreset::HumanoidIk | SandboxPreset::RetargetLab => humanoid_ik::build_humanoid_ik(lang, true),
        SandboxPreset::IkRigging => humanoid_ik::build_humanoid_ik(lang, false),
        SandboxPreset::PhysicsPortrait => portraits::build_physics_portrait(lang),
        SandboxPreset::RibbonRigging => {
            let mut ribbon = build_mesh_practice(lang, true);
            // 只摆动固定端，后两节的拖尾由学员建立的物理约束驱动
            ribbon.animations[0].bone_tracks.retain(|track| track.bone_index == 1);
            ribbon
        }
        SandboxPreset::MeshPractice => build_mesh_practice(lang, true),
        SandboxPreset::SkinningPractice => build_mesh_practice(lang, false),
        SandboxPreset::ProStudio => portraits::build_pro_studio(lang),
        SandboxPreset::SwordEffects => {
            let mut skeleton = demo_full::build_demo_full();
            for slot in &mut skeleton.slots {
                if matches!(slot.attachment, Some(Attachment::Particle(_) | Attachment::Trail(_))) || slot.name == "剑气弧光" {
                    slot.visible = false;
                }
            }
            skeleton
        }
        SandboxPreset::DemoFull | SandboxPreset::None => demo_full::build_demo_full(),
    }
}

// 沿多骨链装配态中心曲线构造连续蒙皮网格，消除分节贴图折痕与断缝
#[allow(clippy::too_many_arguments)]
pub(super) fn build_chain_skinned_mesh(
    skel: &SkeletonData,
    name: &str,
    chain: &[usize],
    half_width: f32,
    pad_start: f32,
    pad_end: f32,
    cols: usize,
    rows: usize,
    texture_id: u32,
    flip_v: bool,
) -> MeshAttachment {
    let mut inst = SkeletonInstance::new(skel);
    inst.set_animation(skel, None, false);
    inst.evaluate_at(skel, 0.0);
    let worlds = &inst.world_transforms;
    let bone_lengths: Vec<f32> = skel.bones.iter().map(|b| b.length).collect();

    let seg_lens: Vec<f32> = chain
        .iter()
        .map(|&bi| skel.bones[bi].length.max(4.0))
        .collect();
    let total_len: f32 = seg_lens.iter().sum::<f32>().max(8.0);
    let full_span = total_len + pad_start + pad_end;

    // 预采样各分段骨的世界起点与单位切向量
    let mut seg_starts = Vec::with_capacity(chain.len());
    let mut seg_dirs = Vec::with_capacity(chain.len());
    for &bi in chain {
        let w = worlds[bi];
        seg_starts.push(Vec2::new(w.tx, w.ty));
        let dv = w.transform_vector(Vec2::new(1.0, 0.0));
        let dl = dv.length().max(1e-4);
        seg_dirs.push(Vec2::new(dv.x / dl, dv.y / dl));
    }

    // 沿骨链累计弧长采样平滑中心点与法线
    let sample_spine = |arc: f32| -> (Vec2, Vec2) {
        let mut acc = 0.0_f32;
        for i in 0..chain.len() {
            let sl = seg_lens[i];
            let next_acc = acc + sl;
            if arc <= next_acc || i + 1 == chain.len() {
                let local_d = arc - acc;
                let dir = seg_dirs[i];
                let p = Vec2::new(
                    seg_starts[i].x + dir.x * local_d,
                    seg_starts[i].y + dir.y * local_d,
                );
                let blend_zone = (sl * 0.42).min(20.0);
                let mut smooth_dir = dir;
                if i + 1 < chain.len() && (next_acc - arc) < blend_zone && arc <= next_acc {
                    let t = 0.5 * (1.0 - (next_acc - arc) / blend_zone);
                    let nd = seg_dirs[i + 1];
                    smooth_dir = Vec2::new(dir.x * (1.0 - t) + nd.x * t, dir.y * (1.0 - t) + nd.y * t);
                } else if i > 0 && (arc - acc) < blend_zone && arc >= acc {
                    let t = 0.5 * (1.0 - (arc - acc) / blend_zone);
                    let pd = seg_dirs[i - 1];
                    smooth_dir = Vec2::new(dir.x * (1.0 - t) + pd.x * t, dir.y * (1.0 - t) + pd.y * t);
                }
                let sdl = smooth_dir.length().max(1e-4);
                let tx = smooth_dir.x / sdl;
                let ty = smooth_dir.y / sdl;
                return (p, Vec2::new(-ty, tx));
            }
            acc = next_acc;
        }
        (seg_starts[0], Vec2::new(-seg_dirs[0].y, seg_dirs[0].x))
    };

    let owner_inv = worlds[chain[0]].inverse().unwrap_or(Affine2D::IDENTITY);
    let cols = cols.clamp(2, 24);
    let rows = rows.clamp(1, 8);
    let mut vertices = Vec::with_capacity((cols + 1) * (rows + 1));
    let mut uvs = Vec::with_capacity((cols + 1) * (rows + 1));

    for r in 0..=rows {
        let fy = r as f32 / rows as f32;
        let off = (0.5 - fy) * 2.0 * half_width;
        let v = if flip_v { 1.0 - fy } else { fy };
        for c in 0..=cols {
            let fx = c as f32 / cols as f32;
            let arc = -pad_start + fx * full_span;
            let (center, norm) = sample_spine(arc);
            let wp = Vec2::new(center.x + norm.x * off, center.y + norm.y * off);
            vertices.push(owner_inv.transform_point(wp));
            uvs.push(Vec2::new(fx, v));
        }
    }

    let mut indices = Vec::with_capacity(cols * rows * 6);
    let stride = (cols + 1) as u32;
    for r in 0..rows as u32 {
        for c in 0..cols as u32 {
            let tl = r * stride + c;
            let tr = tl + 1;
            let bl = (r + 1) * stride + c;
            let br = bl + 1;
            indices.extend_from_slice(&[tl, bl, br, tl, br, tr]);
        }
    }

    let mut mesh = MeshAttachment {
        name: name.to_string(),
        vertices,
        uvs,
        indices,
        weights: Vec::new(),
        color: Color::WHITE,
        texture_id,
        parent_mesh: None,
    };
    auto_bind_mesh_weights_opts(&mut mesh, chain[0], chain, &bone_lengths, worlds, 3, 2.0);
    mesh
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tex_slot(
    name: &str,
    bone_index: usize,
    x: f32,
    y: f32,
    rotation: f32,
    w: f32,
    h: f32,
    col: Color,
    texture_id: u32,
    uv: [f32; 4],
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
            width: w,
            height: h,
            color: col,
            texture_id,
            uv,
            sequence: None,
        })),
        extra_attachments: Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn region_att(
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
    w: f32,
    h: f32,
    texture_id: u32,
    uv: [f32; 4],
) -> Attachment {
    Attachment::Region(RegionAttachment {
        name: name.to_string(),
        x,
        y,
        rotation,
        width: w,
        height: h,
        color: Color::WHITE,
        texture_id,
        uv,
        sequence: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn skin_tex_entry(
    slot_index: usize,
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
    w: f32,
    h: f32,
    texture_id: u32,
    uv: [f32; 4],
) -> SkinEntry {
    SkinEntry {
        slot_index,
        attachment: region_att(name, x, y, rotation, w, h, texture_id, uv),
    }
}

pub(super) fn bone(name: &str, parent: Option<usize>, len: f32, x: f32, y: f32, rot: f32) -> BoneData {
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

pub(super) fn bone_ctrl(
    name: &str,
    parent: Option<usize>,
    len: f32,
    x: f32,
    y: f32,
    rot: f32,
    control: BoneControl,
) -> BoneData {
    let mut b = bone(name, parent, len, x, y, rot);
    b.control = Some(control);
    b
}

pub(super) fn empty_anim(name: &str, duration: f32, bone_tracks: Vec<BoneTrack>) -> Animation {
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
        particle_tracks: Vec::new(),
        trail_tracks: Vec::new(),
        blend_pad_tracks: Vec::new(),
        draw_order: Vec::new(),
        events: Vec::new(),
    }
}

// 空白自由画布模版（附带轻快挤压拉伸呼吸待机，便于初学体验播放与改帧）
fn build_blank(lang: Language) -> SkeletonData {
    let ease = Curve::EASE_IN_OUT;
    let idle = empty_anim(
        "Idle",
        1.6,
        vec![BoneTrack {
            bone_index: 1,
            translate: vec![
                KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                KeyframeVec2 { time: 0.4, x: 0.0, y: -3.0, curve: ease },
                KeyframeVec2 { time: 0.9, x: 0.0, y: 6.5, curve: ease },
                KeyframeVec2 { time: 1.6, x: 0.0, y: 0.0, curve: Curve::Linear },
            ],
            rotate: vec![
                KeyframeF32 { time: 0.0, value: 0.0, curve: ease },
                KeyframeF32 { time: 0.4, value: -3.5, curve: ease },
                KeyframeF32 { time: 1.0, value: 3.5, curve: ease },
                KeyframeF32 { time: 1.6, value: 0.0, curve: Curve::Linear },
            ],
            scale: vec![
                KeyframeVec2 { time: 0.0, x: 1.0, y: 1.0, curve: ease },
                KeyframeVec2 { time: 0.4, x: 0.96, y: 1.045, curve: ease },
                KeyframeVec2 { time: 0.9, x: 1.045, y: 0.965, curve: ease },
                KeyframeVec2 { time: 1.6, x: 1.0, y: 1.0, curve: Curve::Linear },
            ],
            ..Default::default()
        }],
    );

    let mut s = SkeletonData {
        name: lang.text("空白工程", "Blank Project").to_string(),
        bones: vec![
            bone("root", None, 40.0, 0.0, -40.0, 0.0),
            bone("body", Some(0), 70.0, 0.0, 0.0, 90.0),
        ],
        slots: vec![tex_slot(
            "body_block",
            1,
            46.0,
            0.0,
            -90.0,
            88.0,
            100.0,
            Color::WHITE,
            1,
            [0.0, 0.0, 1.0, 1.0],
            BlendMode::Normal,
        )],
        skins: Vec::new(),
        constraints: Vec::new(),
        animations: vec![idle],
        textures: vec![ensure_texture_asset(1, BuiltinSprite::BlankMascot)],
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
    s
}

// 柔性网格与三骨权重练习模版（含丝绸分段相位波浪与可选自动蒙皮权重）
fn build_mesh_practice(lang: Language, bound: bool) -> SkeletonData {
    let bones = vec![
        bone("root", None, 28.0, -108.0, 0.0, 0.0),
        bone("seg_1", Some(0), 72.0, 0.0, 0.0, 0.0),
        bone("seg_2", Some(1), 72.0, 72.0, 0.0, 0.0),
        bone("seg_3", Some(2), 72.0, 72.0, 0.0, 0.0),
    ];
    let reg = RegionAttachment {
        name: "soft_ribbon".to_string(),
        x: 112.0,
        y: 0.0,
        rotation: 0.0,
        width: 248.0,
        height: 58.0,
        color: Color::WHITE,
        texture_id: 1,
        uv: [0.0, 0.0, 1.0, 1.0],
        sequence: None,
    };
    let mut mesh = region_to_mesh(&reg, 8, 3);

    let ease = Curve::EASE_IN_OUT;
    let wave = empty_anim(
        "Wave",
        1.8,
        vec![
            BoneTrack {
                bone_index: 1,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -13.0, curve: ease },
                    KeyframeF32 { time: 0.9, value: 13.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: -13.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 2,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: 10.0, curve: ease },
                    KeyframeF32 { time: 0.3, value: 18.0, curve: ease },
                    KeyframeF32 { time: 1.2, value: -18.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: 10.0, curve: Curve::Linear },
                ],
                ..Default::default()
            },
            BoneTrack {
                bone_index: 3,
                rotate: vec![
                    KeyframeF32 { time: 0.0, value: -12.0, curve: ease },
                    KeyframeF32 { time: 0.5, value: -22.0, curve: ease },
                    KeyframeF32 { time: 1.4, value: 22.0, curve: ease },
                    KeyframeF32 { time: 1.8, value: -12.0, curve: Curve::Linear },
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
        textures: vec![ensure_texture_asset(1, BuiltinSprite::SoftRibbon)],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_starter_templates_build_cleanly() {
        let presets = [
            SandboxPreset::Blank,
            SandboxPreset::HumanoidIk,
            SandboxPreset::IkRigging,
            SandboxPreset::PhysicsPortrait,
            SandboxPreset::RibbonRigging,
            SandboxPreset::MeshPractice,
            SandboxPreset::SkinningPractice,
            SandboxPreset::ProStudio,
            SandboxPreset::RetargetLab,
            SandboxPreset::DemoFull,
        ];
        for preset in presets {
            let s = build_template_skeleton(preset, Language::ZhCn);
            assert!(!s.bones.is_empty(), "{preset:?} 缺少骨骼");
            assert!(!s.slots.is_empty(), "{preset:?} 缺少插槽");
            assert!(!s.textures.is_empty(), "{preset:?} 缺少内置贴图");
            assert!(!s.animations.is_empty(), "{preset:?} 缺少内置动画");
            // 校验所有动画在首中尾三帧都能安全求值且无越界
            let mut inst = SkeletonInstance::new(&s);
            for (ai, anim) in s.animations.iter().enumerate() {
                inst.set_animation(&s, Some(ai), true);
                for frac in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
                    inst.evaluate_at(&s, anim.duration * frac);
                }
            }
        }
    }
}
