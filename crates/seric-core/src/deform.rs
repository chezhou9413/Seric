//共用蒙皮和变形求值，确保绘制、命中和路径约束使用同一组世界坐标。
use crate::{Affine2D, BoneWeight, Vec2};

//前段是可编辑的逐顶点位移，后段可选，按权重顺序保存各骨骼独立的局部位移。
pub fn world_vertices<'a>(
    vertices: &'a [Vec2],
    weights: &'a [Vec<BoneWeight>],
    offsets: &'a [Vec2],
    transforms: &'a [Affine2D],
    slot_world: Affine2D,
) -> impl Iterator<Item = Vec2> + 'a {
    let mut extra = offsets.get(vertices.len()..).unwrap_or_default().iter();
    vertices.iter().enumerate().map(move |(i, p)| {
        let common = offsets.get(i).copied().unwrap_or(Vec2::ZERO);
        let influences = weights.get(i).map(Vec::as_slice).unwrap_or_default();
        if influences.is_empty() {
            return slot_world.transform_point(Vec2::new(p.x + common.x, p.y + common.y));
        }
        let mut world = Vec2::ZERO;
        for w in influences {
            let shift = extra.next().copied().unwrap_or(Vec2::ZERO);
            if let Some(bone) = transforms.get(w.bone_index) {
                let p = bone.transform_point(Vec2::new(
                    w.local_pos.x + common.x + shift.x,
                    w.local_pos.y + common.y + shift.y,
                ));
                world.x += p.x * w.weight;
                world.y += p.y * w.weight;
            }
        }
        world
    })
}

//将外部逐权重位移压缩成顶点公共位移，只给骨骼位移不一致的帧保留附加数组。
pub fn pack_influence_offsets(
    weights: &[Vec<BoneWeight>],
    values: Vec<Vec2>,
) -> Result<Vec<Vec2>, String> {
    if weights.iter().map(Vec::len).sum::<usize>() != values.len() {
        return Err("逐骨骼位移与绑定权重数量不一致".into());
    }
    let mut common = Vec::with_capacity(weights.len());
    let mut rows = values.as_slice();
    for w in weights {
        let (row, rest) = rows.split_at(w.len());
        let first = row.first().copied().unwrap_or(Vec2::ZERO);
        if row.iter().any(|v| *v != first) {
            let mut offsets = vec![Vec2::ZERO; weights.len()];
            offsets.extend(values);
            return Ok(offsets);
        }
        common.push(first);
        rows = rest;
    }
    Ok(common)
}

//还原外部格式中的逐权重骨骼空间位移。
pub fn influence_offsets<'a>(
    weights: &'a [Vec<BoneWeight>],
    offsets: &'a [Vec2],
) -> impl Iterator<Item = Vec2> + 'a {
    let mut index = weights.len();
    weights.iter().enumerate().flat_map(move |(i, row)| {
        let start = index;
        index += row.len();
        let common = offsets.get(i).copied().unwrap_or(Vec2::ZERO);
        (start..index).map(move |j| {
            let d = offsets.get(j).copied().unwrap_or(Vec2::ZERO);
            Vec2::new(common.x + d.x, common.y + d.y)
        })
    })
}

//在骨骼和插槽重排前，按原附件的绑定顺序移除对应的独立变形量。
pub(crate) fn remove_bone_offsets(data: &mut crate::SkeletonData, removed: usize) {
    use crate::Attachment;
    let mut animations = std::mem::take(&mut data.animations);
    for track in animations
        .iter_mut()
        .flat_map(|anim| &mut anim.deform_tracks)
    {
        let skin = track
            .skin_name
            .as_deref()
            .and_then(|name| data.skins.iter().position(|s| s.name == name));
        let target = track
            .attachment_name
            .as_ref()
            .map(|_| &track.attachment_name);
        let Some(location) = data.attachment_location(track.slot_index, skin, target) else {
            continue;
        };
        let (vertices, weights) = match location.get(data) {
            Attachment::Mesh(m) => (m.vertices.len(), &m.weights),
            Attachment::Clipping(c) => (c.polygon.len(), &c.weights),
            Attachment::BoundingBox(b) => (b.polygon.len(), &b.weights),
            Attachment::Path(p) => (p.points.len(), &p.weights),
            _ => continue,
        };
        for key in &mut track.keys {
            if key.offsets.len() <= vertices {
                continue;
            }
            let mut influences = weights.iter().flatten();
            let mut index = 0;
            key.offsets.retain(|_| {
                index += 1;
                index <= vertices || influences.next().is_some_and(|w| w.bone_index != removed)
            });
        }
    }
    data.animations = animations;
}

#[cfg(test)]
mod tests {
    use super::*;

    //删除骨骼后，后续顶点和其他骨骼的独立位移仍对应原来的绑定。
    #[test]
    fn deleting_bone_keeps_other_influence_offsets() {
        use crate::{Attachment, BoundingBoxAttachment, Color, Curve, DeformTrack, KeyframeDeform};
        let mut data = crate::demo::create_demo_skeleton();
        let weight = |bone_index, weight| BoneWeight {
            bone_index,
            weight,
            local_pos: Vec2::ZERO,
        };
        let slots = &mut data.slots;
        slots[0].attachment = Some(Attachment::BoundingBox(BoundingBoxAttachment {
            name: "轮廓".into(),
            polygon: vec![Vec2::ZERO, Vec2::ONE, Vec2::new(0.0, 1.0)],
            weights: vec![
                vec![weight(0, 0.5), weight(1, 0.5)],
                vec![weight(2, 1.0)],
                vec![weight(0, 1.0)],
            ],
            color: Color::new(1.0, 1.0, 1.0, 1.0),
        }));
        let offsets: Vec<_> = (0..7).map(|i| Vec2::new(i as f32, 0.0)).collect();
        data.animations[0].deform_tracks = vec![DeformTrack {
            slot_index: 0,
            attachment_name: Some("轮廓".into()),
            skin_name: Some("default".into()),
            keys: vec![KeyframeDeform {
                time: 0.0,
                offsets: offsets.clone(),
                curve: Curve::Linear,
            }],
        }];
        crate::remove_bone(&mut data, 1).unwrap();
        assert_eq!(
            data.animations[0].deform_tracks[0].keys[0].offsets,
            [
                offsets[0], offsets[1], offsets[2], offsets[3], offsets[5], offsets[6]
            ]
        );
    }

    //独立位移分别经过所属骨骼的变换，插值与保存后仍能还原。
    #[test]
    fn per_influence_deform_preserves_nonuniform_bindings() {
        let weights = vec![vec![
            BoneWeight {
                bone_index: 0,
                weight: 0.25,
                local_pos: Vec2::ZERO,
            },
            BoneWeight {
                bone_index: 1,
                weight: 0.75,
                local_pos: Vec2::ZERO,
            },
        ]];
        let shifts = vec![Vec2::new(4.0, 0.0), Vec2::new(0.0, 2.0)];
        let packed = pack_influence_offsets(&weights, shifts.clone()).unwrap();
        let worlds = [
            Affine2D::from_trs(0.0, 0.0, 0.0, 1.0, 1.0),
            Affine2D::from_trs(2.0, 0.0, 90.0, 1.0, 1.0),
        ];
        let p = world_vertices(&[Vec2::ZERO], &weights, &packed, &worlds, worlds[0])
            .next()
            .unwrap();
        assert!((p.x - 1.0).abs() < 1e-5 && p.y.abs() < 1e-5);
        assert_eq!(
            influence_offsets(&weights, &packed).collect::<Vec<_>>(),
            shifts
        );
        assert_eq!(
            pack_influence_offsets(&weights, vec![Vec2::ONE; 2]).unwrap(),
            vec![Vec2::ONE]
        );
    }
}
