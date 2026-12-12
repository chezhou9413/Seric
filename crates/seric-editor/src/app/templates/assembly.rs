//分件以原画上标注的关节位置装配，所有长度均使用骨架单位。
use seric_core::{
    Attachment, BlendMode, BoneWeight, Color, MeshAttachment, RegionAttachment, SkeletonData,
    SlotData, TextureAsset, Vec2, compute_setup_worlds,
};

//插槽和默认附件同名，方便在层级树中定位。
pub(super) fn layer(bone_index: usize, attachment: Attachment) -> SlotData {
    SlotData {
        name: attachment.name().to_string(),
        bone_index,
        color: Color::WHITE,
        dark_color: Color::BLACK_ZERO,
        blend_mode: BlendMode::Normal,
        visible: true,
        attachment: Some(attachment),
        extra_attachments: Vec::new(),
    }
}

//枢轴从贴图左上角按比例标注，宽度只由原图长宽比和目标高度决定。
pub(super) fn fitted(
    tex: &TextureAsset, name: &str, height: f32, rotation: f32, pivot: [f32; 2],
) -> Attachment {
    let width = height * tex.width as f32 / tex.height as f32;
    let (sin, cos) = rotation.to_radians().sin_cos();
    let dx = (0.5 - pivot[0]) * width;
    let dy = (pivot[1] - 0.5) * height;
    Attachment::Region(RegionAttachment {
        name: name.to_string(),
        x: dx * cos - dy * sin,
        y: dx * sin + dy * cos,
        rotation,
        width,
        height,
        color: Color::WHITE,
        texture_id: tex.id,
        uv: [0.0, 0.0, 1.0, 1.0],
        sequence: None,
    })
}

//远侧肢体略暗，翻转只影响纹理，不改变骨骼朝向。
pub(super) fn far(mut slot: SlotData, mirror: bool) -> SlotData {
    slot.color = Color::new(0.83, 0.86, 0.93, 1.0);
    if mirror && let Some(Attachment::Region(region)) = &mut slot.attachment {
        region.uv = [1.0, 0.0, 0.0, 1.0];
    }
    slot
}

//用平滑的关节过渡连接整片袖子、裤腿或披风，避免关节转动时露出断面。
pub(super) fn strip(
    s: &SkeletonData, name: &str, chain: &[usize], tex: &TextureAsset, padding: [f32; 2],
) -> Attachment {
    let worlds = compute_setup_worlds(&s.bones);
    let inverse = worlds[chain[0]].inverse().expect("装配骨骼的矩阵不可逆");
    let lengths: Vec<_> = chain.iter().map(|&i| s.bones[i].length).collect();
    let height = lengths.iter().sum::<f32>() + padding[0] + padding[1];
    let width = height * tex.width as f32 / tex.height as f32;
    let cols = 6;
    let rows = 24;
    let mut vertices = Vec::with_capacity((cols + 1) * (rows + 1));
    let mut weights = Vec::with_capacity(vertices.capacity());
    let mut uvs = Vec::with_capacity(vertices.capacity());
    let mut indices = Vec::with_capacity(cols * rows * 6);

    for row in 0..=rows {
        let v = row as f32 / rows as f32;
        let mut d = v * height - padding[0];
        let mut i = 0;
        while i + 1 < chain.len() && d > lengths[i] {
            d -= lengths[i];
            i += 1;
        }
        //同一横排只受相邻关节影响，远离关节的花纹跟随整节移动。
        let (other, distance, offset) = if d < lengths[i] * 0.5 {
            let prev = i.saturating_sub(1);
            (prev, d, lengths[prev])
        } else {
            ((i + 1).min(chain.len() - 1), lengths[i] - d, -lengths[i])
        };
        let radius = (lengths[i].min(lengths[other]) * 0.48).min(26.0);
        let t = if i == other { 0.0 } else { 0.5 * (1.0 - distance / radius).max(0.0) };
        let mix = t * t * (3.0 - 2.0 * t);

        for col in 0..=cols {
            let u = col as f32 / cols as f32;
            let y = (u - 0.5) * width;
            let mut influences = Vec::with_capacity(2);
            influences.push(BoneWeight { bone_index: chain[i], local_pos: Vec2::new(d, y), weight: 1.0 - mix });
            if mix > 0.0 {
                influences.push(BoneWeight { bone_index: chain[other], local_pos: Vec2::new(d + offset, y), weight: mix });
            }
            let mut p = Vec2::ZERO;
            for w in &influences {
                let wp = worlds[w.bone_index].transform_point(w.local_pos);
                p.x += wp.x * w.weight;
                p.y += wp.y * w.weight;
            }
            vertices.push(inverse.transform_point(p));
            weights.push(influences);
            uvs.push(Vec2::new(u, v));
            if row < rows && col < cols {
                let a = (row * (cols + 1) + col) as u32;
                let b = a + (cols + 1) as u32;
                indices.extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
            }
        }
    }
    Attachment::Mesh(MeshAttachment {
        name: name.to_string(), vertices, weights, uvs, indices, texture_id: tex.id,
        color: Color::WHITE, parent_mesh: None,
    })
}
