// .srb 紧凑压缩二进制运行资产编解码（20 字节头 + Zlib 索引元数据段 + Zlib 二进制主体段）

use crate::compiler::compile_skeleton;
use crate::model::{Constraint, SkeletonData};
use crate::srb_codec;
use crate::state_machine::StateParamKind;
use serde::Serialize;

const SRB_MAGIC: &[u8; 4] = b"SRB\0";
const SRB_HEADER: usize = 20;
const MAX_DECOMPRESS_BYTES: usize = 256 * 1024 * 1024;
const ZLIB_LEVEL: u8 = 6;

// 供各引擎导入器与网页宿主零拷贝解析的轻量骨架索引元数据
#[derive(Serialize)]
struct SrbMeta<'a> {
    name: &'a str,
    bones: Vec<SrbMetaBone<'a>>,
    slots: Vec<SrbMetaSlot<'a>>,
    animations: Vec<SrbMetaAnim<'a>>,
    skins: Vec<SrbMetaName<'a>>,
    textures: Vec<SrbMetaTex<'a>>,
    constraints: Vec<SrbMetaConstraint<'a>>,
    blend_pads: Vec<SrbMetaName<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_machine: Option<SrbMetaStateMachine<'a>>,
    update_order: &'a [usize],
}

#[derive(Serialize)]
struct SrbMetaConstraint<'a> {
    name: &'a str,
    kind: &'static str,
}

#[derive(Serialize)]
struct SrbMetaParam<'a> {
    name: &'a str,
    kind: &'static str,
}

#[derive(Serialize)]
struct SrbMetaStateMachine<'a> {
    name: &'a str,
    default_state: usize,
    states: Vec<&'a str>,
    parameters: Vec<SrbMetaParam<'a>>,
}

#[derive(Serialize)]
struct SrbMetaPose {
    x: f32,
    y: f32,
    rotation: f32,
    shear_x: f32,
}

#[derive(Serialize)]
struct SrbMetaBone<'a> {
    name: &'a str,
    parent: Option<usize>,
    length: f32,
    setup: SrbMetaPose,
}

#[derive(Serialize)]
struct SrbMetaSlot<'a> {
    name: &'a str,
    bone_index: usize,
}

#[derive(Serialize)]
struct SrbMetaAnim<'a> {
    name: &'a str,
    duration: f32,
}

#[derive(Serialize)]
struct SrbMetaName<'a> {
    name: &'a str,
}

#[derive(Serialize)]
struct SrbMetaTex<'a> {
    id: u32,
    name: &'a str,
    path: &'a str,
    width: u32,
    height: u32,
}

// 生成紧凑索引元数据 JSON（仅含名称、骨骼层级、动作时长与图集表，不含顶点和关键帧）
pub fn encode_srb_meta_json(data: &SkeletonData) -> Result<Vec<u8>, String> {
    let meta = SrbMeta {
        name: &data.name,
        bones: data
            .bones
            .iter()
            .map(|b| SrbMetaBone {
                name: &b.name,
                parent: b.parent,
                length: b.length,
                setup: SrbMetaPose {
                    x: b.setup.x,
                    y: b.setup.y,
                    rotation: b.setup.rotation,
                    shear_x: b.setup.shear_x,
                },
            })
            .collect(),
        slots: data
            .slots
            .iter()
            .map(|s| SrbMetaSlot {
                name: &s.name,
                bone_index: s.bone_index,
            })
            .collect(),
        animations: data
            .animations
            .iter()
            .map(|a| SrbMetaAnim {
                name: &a.name,
                duration: a.duration,
            })
            .collect(),
        skins: data
            .skins
            .iter()
            .map(|s| SrbMetaName { name: &s.name })
            .collect(),
        textures: data
            .textures
            .iter()
            .map(|t| SrbMetaTex {
                id: t.id,
                name: &t.name,
                path: &t.path,
                width: t.width,
                height: t.height,
            })
            .collect(),
        constraints: data
            .constraints
            .iter()
            .map(|c| SrbMetaConstraint {
                name: c.name(),
                kind: match c {
                    Constraint::Ik(_) => "ik",
                    Constraint::Transform(_) => "transform",
                    Constraint::Path(_) => "path",
                    Constraint::Physics(_) => "physics",
                    Constraint::Slider(_) => "slider",
                },
            })
            .collect(),
        blend_pads: data
            .blend_pads
            .iter()
            .map(|p| SrbMetaName { name: &p.name })
            .collect(),
        state_machine: data.state_machine.as_ref().map(|sm| SrbMetaStateMachine {
            name: &sm.name,
            default_state: sm.default_state,
            states: sm.states.iter().map(|s| s.name.as_str()).collect(),
            parameters: sm
                .parameters
                .iter()
                .map(|p| SrbMetaParam {
                    name: &p.name,
                    kind: match p.kind {
                        StateParamKind::Float { .. } => "float",
                        StateParamKind::Bool { .. } => "bool",
                        StateParamKind::Trigger => "trigger",
                    },
                })
                .collect(),
        }),
        update_order: &data.update_order,
    };
    serde_json::to_vec(&meta).map_err(|e| format!("编码 SRB 索引元数据失败: {e}"))
}

// 将完整骨架编译并编码为紧凑压缩 SRB 二进制文件（含轻量 Zlib 元数据段与 Zlib 二进制主体段）
pub fn encode_srb(data: &SkeletonData) -> Result<Vec<u8>, String> {
    let mut compiled = data.clone();
    compile_skeleton(&mut compiled)?;

    let meta_raw = encode_srb_meta_json(&compiled)?;
    let meta_raw_len = u32::try_from(meta_raw.len())
        .map_err(|_| "SRB 元数据段超过 4GB 上限".to_string())?;
    let meta_z = miniz_oxide::deflate::compress_to_vec_zlib(&meta_raw, ZLIB_LEVEL);

    let body_raw = srb_codec::encode_body(&compiled);
    let body_z = miniz_oxide::deflate::compress_to_vec_zlib(&body_raw, ZLIB_LEVEL);

    let meta_len = u32::try_from(meta_z.len())
        .map_err(|_| "SRB 压缩元数据超过 4GB 上限".to_string())?;
    let body_len = u32::try_from(body_z.len())
        .map_err(|_| "SRB 压缩主体超过 4GB 上限".to_string())?;

    let mut crc = fnv1a_step(FNV1A_OFFSET, &meta_z);
    crc = fnv1a_step(crc, &body_z);

    let mut out = Vec::with_capacity(SRB_HEADER + meta_z.len() + body_z.len());
    out.extend_from_slice(SRB_MAGIC);
    out.extend_from_slice(&meta_len.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&meta_raw_len.to_le_bytes());
    out.extend_from_slice(&body_len.to_le_bytes());
    out.extend_from_slice(&meta_z);
    out.extend_from_slice(&body_z);
    Ok(out)
}

// 校验并解码紧凑压缩 SRB 二进制运行资产
pub fn decode_srb(bytes: &[u8]) -> Result<SkeletonData, String> {
    if bytes.len() < SRB_HEADER {
        return Err("SRB 文件头长度不足".to_string());
    }
    if &bytes[0..4] != SRB_MAGIC {
        return Err("无效的 SRB 文件头".to_string());
    }
    let meta_len = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let expected_crc = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let body_len = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as usize;
    let payload_end = SRB_HEADER
        .checked_add(meta_len)
        .and_then(|v| v.checked_add(body_len))
        .ok_or_else(|| "SRB 载荷长度溢出".to_string())?;
    if bytes.len() < payload_end {
        return Err("SRB 文件数据截断".to_string());
    }
    let payload = &bytes[SRB_HEADER..payload_end];
    if fnv1a_hash(payload) != expected_crc {
        return Err("SRB 文件校验和不匹配，数据可能已损坏".to_string());
    }
    let body_z = &bytes[SRB_HEADER + meta_len..payload_end];
    let body_raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(body_z, MAX_DECOMPRESS_BYTES)
        .map_err(|e| format!("解压 SRB 主体失败: {e:?}"))?;
    let mut data = srb_codec::decode_body(&body_raw)?;
    compile_skeleton(&mut data)?;
    Ok(data)
}

const FNV1A_OFFSET: u32 = 0x811c_9dc5_u32;

fn fnv1a_step(mut h: u32, data: &[u8]) -> u32 {
    for &b in data {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn fnv1a_hash(data: &[u8]) -> u32 {
    fnv1a_step(FNV1A_OFFSET, data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::create_demo_skeleton;
    use crate::math::{Color, Vec2};
    use crate::model::{
        AudioClipTrack, BoundingBoxAttachment, ClippingAttachment, Constraint, Curve, DeformTrack,
        DrawOrderGroup, DrawOrderKeyframe, DriverSource, KeyframeDeform, LinkedMeshRef,
        PointAttachment, PropertyDriverTarget, PropertyTargetKind, SliderConstraint, SlotData,
        TextureAsset,
    };
    use crate::mesh_ops::region_to_mesh;

    #[test]
    fn srb_roundtrip_lossless_and_compact() {
        let mut skel = create_demo_skeleton();
        skel.textures.push(TextureAsset {
            pick_alpha_edges: Some(vec![0, 16, 48, 512, 1024, 4096]),
            id: 1,
            name: "atlas".to_string(),
            path: "textures/atlas.png".to_string(),
            width: 512,
            height: 512,
        });
        if let Some(crate::model::Attachment::Region(reg)) = skel.slots[0].attachment.clone() {
            let mut mesh = region_to_mesh(&reg, 5, 4);
            mesh.parent_mesh = Some(LinkedMeshRef {
                slot_index: 0,
                skin: Some("default".to_string()),
                attachment_name: reg.name,
                inherit_deform: true,
            });
            skel.slots.push(SlotData {
                name: "linked_slot".to_string(),
                bone_index: 0,
                color: Color::new(128.0 / 255.0, 64.0 / 255.0, 255.0 / 255.0, 1.0),
                dark_color: Color::BLACK_ZERO,
                blend_mode: crate::model::BlendMode::Additive,
                visible: true,
                attachment: Some(crate::model::Attachment::Mesh(mesh)),
                extra_attachments: Vec::new(),
            });
        }
        skel.slots.push(SlotData {
            name: "clip_inv".to_string(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: crate::model::BlendMode::Normal,
            visible: true,
            attachment: Some(crate::model::Attachment::Clipping(ClippingAttachment {
                name: "clip_inv".to_string(),
                polygon: vec![Vec2::new(-10.0, -10.0), Vec2::new(10.0, -10.0), Vec2::new(0.0, 10.0)],
                end_slot: Some(1),
                weights: Vec::new(),
                inverted: true,
            })),
            extra_attachments: Vec::new(),
        });
        skel.slots.push(SlotData {
            name: "bbox_slot".to_string(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: crate::model::BlendMode::Normal,
            visible: true,
            attachment: Some(crate::model::Attachment::BoundingBox(BoundingBoxAttachment {
                name: "bbox_slot".to_string(),
                polygon: vec![Vec2::new(-5.0, -5.0), Vec2::new(5.0, -5.0), Vec2::new(5.0, 5.0)],
                weights: Vec::new(),
                color: Color::new(0.2, 0.8, 0.4, 1.0),
            })),
            extra_attachments: Vec::new(),
        });
        skel.slots.push(SlotData {
            name: "pt_slot".to_string(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: crate::model::BlendMode::Normal,
            visible: true,
            attachment: Some(crate::model::Attachment::Point(PointAttachment {
                name: "pt_slot".to_string(),
                x: 12.5,
                y: -3.25,
                rotation: 45.0,
                color: Color::new(1.0, 0.8, 0.2, 1.0),
            })),
            extra_attachments: Vec::new(),
        });
        skel.constraints.push(Constraint::Slider(SliderConstraint {
            name: "drv".to_string(),
            animation_index: 0,
            value: 0.4,
            mix: 0.9,
            driver_bone: Some(1),
            driver_min_x: -50.0,
            driver_max_x: 50.0,
            driver_source: DriverSource::BoneX,
            drive_properties_only: true,
            targets: vec![PropertyDriverTarget {
                kind: PropertyTargetKind::BoneRotation,
                target_index: 2,
                min_value: -20.0,
                max_value: 20.0,
                additive: true,
                curve: Curve::EASE_IN_OUT,
            }],
        }));
        skel.draw_order_groups.push(DrawOrderGroup {
            name: "front".to_string(),
            slots: vec![0, 1],
            color: [80, 160, 240],
            collapsed: false,
        });
        skel.audio_tracks.push(AudioClipTrack {
            name: "bgm".to_string(),
            path: "audio/bgm.wav".to_string(),
            start_time: 0.25,
            volume: 0.8,
            muted: false,
            bpm: 128.0,
        });
        skel.animations[0].deform_tracks.push(DeformTrack {
            slot_index: 0,
            attachment_name: Some("att".to_string()),
            skin_name: Some("default".to_string()),
            keys: vec![KeyframeDeform {
                time: 0.2,
                offsets: vec![Vec2::ZERO, Vec2::ZERO, Vec2::new(3.5, -2.0), Vec2::ZERO, Vec2::ZERO, Vec2::ZERO],
                curve: Curve::Linear,
            }],
        });
        skel.slots.push(SlotData {
            name: "fx_sparks".to_string(),
            bone_index: 1,
            attachment: Some(crate::model::Attachment::Particle(
                crate::particles::ParticleAttachment::from_preset(
                    "trail",
                    crate::particles::ParticlePreset::MagicTrail,
                ),
            )),
            extra_attachments: Vec::new(),
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: crate::model::BlendMode::Additive,
            visible: true,
        });
        let ptl_slot = skel.slots.len() - 1;
        skel.animations[0].particle_tracks.push(crate::model::ParticleTrack {
            slot_index: ptl_slot,
            rate_scale: vec![crate::model::KeyframeF32 { time: 0.0, value: 1.0, curve: Curve::Linear }],
            burst: vec![crate::model::KeyframeF32 { time: 0.4, value: 24.0, curve: Curve::Step }],
        });
        // 附带动态刀光、2.5D 混合盘与内置状态机，一并验证 SRB 无损往返
        skel.slots.push(SlotData {
            name: "fx_slash".to_string(),
            bone_index: 1,
            attachment: Some(crate::model::Attachment::Trail(
                crate::trails::TrailAttachment::from_preset("slash", crate::trails::TrailPreset::SwordSlash),
            )),
            extra_attachments: Vec::new(),
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: crate::model::BlendMode::Additive,
            visible: true,
        });
        let trail_slot = skel.slots.len() - 1;
        skel.animations[0].trail_tracks.push(crate::trails::TrailTrack {
            slot_index: trail_slot,
            active: vec![
                crate::model::KeyframeF32 { time: 0.0, value: 0.0, curve: Curve::Step },
                crate::model::KeyframeF32 { time: 0.25, value: 1.0, curve: Curve::Step },
            ],
        });
        skel.blend_pads.push(crate::blend_pad::BlendPad2D::preset_five_point("head_25d"));
        skel.animations[0].blend_pad_tracks.push(crate::blend_pad::BlendPadTrack {
            pad_index: 0,
            xy: vec![
                crate::model::KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: Curve::Linear },
                crate::model::KeyframeVec2 { time: 0.5, x: 0.8, y: -0.2, curve: Curve::EASE_IN_OUT },
            ],
        });
        skel.state_machine = Some(crate::state_machine::StateMachineData::auto_generate_from_skeleton(&skel));
        skel.animations[0].draw_order.push(DrawOrderKeyframe {
            time: 0.3,
            order: (0..skel.slots.len()).rev().collect(),
        });

        let mut expected = skel.clone();
        compile_skeleton(&mut expected).unwrap();
        let raw_json = serde_json::to_vec(&expected).unwrap();
        let srb = encode_srb(&skel).unwrap();
        assert!(srb.len() < raw_json.len(), "SRB ({}) 应明显小于 JSON ({})", srb.len(), raw_json.len());

        // 解码后与原始编译骨架完全一致
        let decoded = decode_srb(&srb).unwrap();
        assert_eq!(serde_json::to_string(&expected).unwrap(), serde_json::to_string(&decoded).unwrap());

        // 篡改单字节应触发校验失败
        let mut bad = srb;
        let last = bad.len() - 1;
        bad[last] ^= 0xff;
        assert!(decode_srb(&bad).is_err());
    }
}
