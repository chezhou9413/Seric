//立绘的网格沿原画分区。同一条接缝两侧使用相同的像素坐标和权重。
use super::assembly::{fitted, layer};
use seric_core::{
    Attachment, BlendMode, BoneData, BoneWeight, Color, LinkedMeshRef, MeshAttachment, SkeletonData,
    SkinEntry, SlotData, TextureAsset, Vec2, compute_setup_worlds, region_to_mesh,
};

const COLS: usize = 64;
const ROWS: usize = 96;
pub(super) const UNIT: f32 = 0.21875;

//原点在图像中央，原画向下的像素坐标换算为画布向上的坐标。
pub(super) fn canvas(x: f32, y: f32) -> Vec2 {
    Vec2::new((x - 512.0) * UNIT, (768.0 - y) * UNIT)
}

//每行记录原图上的起点和终点。投影到父骨的局部坐标后，骨骼末端仍落在原关节中心。
pub(super) fn plate_rig(joints: &[(&str, Option<usize>, [i32; 4])]) -> Vec<BoneData> {
    let axis = |[x, y, end_x, end_y]: [i32; 4]| {
        Vec2::new((end_x - x) as f32 * UNIT, (y - end_y) as f32 * UNIT)
    };
    joints.iter().map(|&(name, parent, points)| {
        let dir = axis(points);
        let p = canvas(points[0] as f32, points[1] as f32);
        let (x, y, angle) = if let Some(i) = parent {
            let base = joints[i].2;
            let origin = canvas(base[0] as f32, base[1] as f32);
            let v = axis(base);
            let angle = v.y.atan2(v.x);
            let (sin, cos) = angle.sin_cos();
            let (dx, dy) = (p.x - origin.x, p.y - origin.y);
            (dx * cos + dy * sin, dy * cos - dx * sin, angle)
        } else {
            (p.x, p.y, 0.0)
        };
        let rotation = (dir.y.atan2(dir.x) - angle).to_degrees();
        super::bone(name, parent, dir.length(), x, y, (rotation + 180.0).rem_euclid(360.0) - 180.0)
    }).collect()
}

//分区编号和骨骼权重。两条骨链交界处最多有四根骨骼共同影响顶点。
type Binding = (usize, [(usize, f32); 4]);

//过渡带两端的斜率为零，带外的线稿随骨骼刚性移动。
fn blend(d: f32, span: f32) -> f32 {
    let t = (0.5 + d / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

//沿关节两侧分配同一条骨链的权重。
fn bind(part: usize, a: usize, b: usize, d: f32, span: f32) -> Binding {
    let t = blend(d, span);
    (part, [(a, 1.0 - t), (b, t), (0, 0.0), (0, 0.0)])
}

//两条骨链交叠时只混合权重，每个网格单元仍只绘制一次。
fn join(left: Binding, right: Binding, t: f32) -> Binding {
    let mut weights = [left.1[0], left.1[1], right.1[0], right.1[1]];
    for (i, (_, weight)) in weights.iter_mut().enumerate() {
        *weight *= if i < 2 { 1.0 - t } else { t };
    }
    (if t < 0.5 { left.0 } else { right.0 }, weights)
}

//线缆从耳侧伸出，第三节一直带到插头。面罩下方的颈座单独吸收点头位移。
pub(super) fn dancer(x: f32, y: f32) -> Binding {
    if y < 752.0 && x < (432.0 - 0.46 * y).clamp(168.0, 381.0) {
        if x > 313.0 { return bind(0, 2, 3, 358.0 - x, 54.0); }
        if y < 362.0 { return bind(0, 3, 4, 0.68 * (231.0 - x) + 0.73 * (y - 220.0), 156.0); }
        return bind(0, 4, 5, y - 509.0, 142.0);
    }
    if x > 625.0 && y < 688.0 {
        //右前臂从 (679,400) 指向 (760,257)。线缆在 (710,346) 附近从下方穿过。
        let along = 0.493 * (x - 679.0) - 0.870 * (y - 400.0);
        let across = 0.870 * (x - 679.0) + 0.493 * (y - 400.0);
        let arm = if along > 96.0 {
            bind(3, 13, 14, along - 164.0, 54.0)
        } else if x > 665.0 {
            bind(3, 10, 13, x - 679.0 - 0.13 * (y - 400.0), 60.0)
        } else {
            bind(3, 1, 10, x - 646.0, 40.0)
        };
        if y < 338.0 && across < -20.0 {
            let cable = if y < 240.0 {
                bind(1, 2, 6, y - 182.0, 56.0)
            } else {
                bind(1, 6, 7, y - 362.0, 170.0)
            };
            let edge = blend(-across - 46.0, 42.0) * blend(333.0 - y, 54.0)
                * blend(x - 587.0 - y * 0.21, 25.0);
            return join(arm, cable, edge);
        }
        if x > 707.0 && y > 336.0 {
            let cable = if x < 803.0 {
                bind(1, 6, 7, x - 717.0, 152.0)
            } else {
                bind(1, 7, 8, 0.58 * (x - 893.0) + 0.82 * (y - 484.0), 130.0)
            };
            return join(arm, cable, blend(across - 55.0, 52.0) * blend(x - 738.0, 58.0));
        }
        if y < 454.0 { return arm; }
    }
    if y < 270.0 { return bind(5, 2, 1, y - 247.0, 44.0); }
    let left_edge = if y < 430.0 { 488.0 - 0.18 * y } else { (406.0 - 0.42 * (y - 430.0)).max(320.0) };
    if y < 798.0 && x < left_edge {
        if y < 414.0 { return bind(4, 1, 9, y - 345.0, 108.0); }
        if y < 571.0 { return bind(4, 9, 11, y - 489.0, 82.0); }
        return bind(4, 11, 12, y - 652.0, 60.0);
    }
    if y < 524.0 { return bind(2, 1, 15, y - 492.0, 64.0); }
    if x > 642.0 && (580.0..892.0).contains(&y) {
        return bind(8, 15, 18, x - 695.0, 82.0);
    }
    let leg = if x < 507.0 { 19 } else { 20 };
    bind(if y < 678.0 { 6 } else { 7 }, 15, leg, y - 676.0, 72.0)
}

//投影人偶左掌与面罩分开绑定，右手扶腰。披风只在肩后随躯干运动，末端独立回摆。
pub(super) fn mage(x: f32, y: f32) -> Binding {
    if y < 272.0 && x > 171.0 { return bind(3, 2, 1, y - 253.0, 38.0); }
    if x < 314.0 && y < 510.0 {
        //腕到肘的轴向单位向量为 (101,116) / 154。
        let forearm = 0.657 * (x - 100.0) + 0.754 * (y - 326.0);
        if x < 165.0 { return bind(1, 9, 8, forearm, 54.0); }
        if y < 372.0 { return bind(1, 1, 5, y - 330.0, 82.0); }
        return bind(1, 5, 8, 201.0 - x, 70.0);
    }
    if x > 520.0 && y > 275.0 {
        let edge = if y < 414.0 { 547.0 + 0.54 * (y - 300.0) } else { 611.0 };
        if x > edge {
            if y < 506.0 { return bind(0, 1, 3, x - 645.0, 140.0); }
            if y < 756.0 {
                let fabric = bind(0, 3, 4, y - 608.0, 288.0);
                let waist = bind(5, 1, 12, y - 504.0, 72.0);
                return join(waist, fabric, blend(x - 652.0, 112.0));
            }
            return bind(0, 4, 15, y - 948.0, 270.0);
        }
    }
    if x > 462.0 && y < 638.0 {
        if y < 393.0 { return bind(4, 1, 6, y - 355.0, 84.0); }
        if y < 507.0 { return bind(4, 6, 10, y - 458.0, 64.0); }
        return bind(4, 10, 11, y - 557.0, 56.0);
    }
    if y < 524.0 { return bind(2, 1, 12, y - 492.0, 64.0); }
    let leg = if x < 379.0 { 16 } else { 17 };
    bind(if y < 678.0 { 5 } else { 6 }, 12, leg, y - 676.0, 72.0)
}

//每个分件有独立插槽，接缝顶点按同一个原画网格计算。空白格在构建资源时已经剔除。
pub(super) fn cut_layers(
    s: &SkeletonData, parts: &[(&str, usize)], masks: &[&[u8]], binding: fn(f32, f32) -> Binding,
) -> Vec<SlotData> {
    let local: Vec<_> = compute_setup_worlds(&s.bones).iter()
        .map(|w| w.inverse().expect("立绘装配矩阵不可逆")).collect();
    let mut meshes: Vec<_> = parts.iter().map(|&(name, _)| MeshAttachment {
        name: name.to_string(), texture_id: 1, color: Color::WHITE, parent_mesh: None,
        vertices: Vec::new(), uvs: Vec::new(), indices: Vec::new(), weights: Vec::new(),
    }).collect();
    let mut lookup = vec![vec![u32::MAX; (COLS + 1) * (ROWS + 1)]; parts.len()];
    for cell in 0..COLS * ROWS {
        if !masks.iter().any(|mask| mask[cell] != 0) { continue; }
        let (col, row) = (cell % COLS, cell / COLS);
        let id = binding((col * 16 + 8) as f32, (row * 16 + 8) as f32).0;
        let mesh = &mut meshes[id];
        let mut corners = [0; 4];
        for (n, (x, y)) in [(col, row), (col + 1, row), (col, row + 1), (col + 1, row + 1)].into_iter().enumerate() {
            let key = &mut lookup[id][y * (COLS + 1) + x];
            if *key == u32::MAX {
                *key = mesh.vertices.len() as u32;
                let (px, py) = ((x * 16) as f32, (y * 16) as f32);
                let p = canvas(px, py);
                let (_, influences) = binding(px, py);
                mesh.vertices.push(local[parts[id].1].transform_point(p));
                mesh.uvs.push(Vec2::new(px / 1024.0, py / 1536.0));
                let mut weights = Vec::with_capacity(2);
                for (bone_index, weight) in influences {
                    if weight > 0.0 {
                        weights.push(BoneWeight { bone_index, weight, local_pos: local[bone_index].transform_point(p) });
                    }
                }
                mesh.weights.push(weights);
            }
            corners[n] = *key;
        }
        let [a, b, c, d] = corners;
        mesh.indices.extend_from_slice(&[a, c, d, a, d, b]);
    }
    meshes.into_iter().zip(parts).map(|(mesh, &(_, bone))| layer(bone, Attachment::Mesh(mesh))).collect()
}

//闭眼帧只覆盖眼睛，跟随头部骨骼，睁眼时不绘制覆盖层。
pub(super) fn eyelids(s: &SkeletonData, tex: &TextureAsset, center: [f32; 2]) -> SlotData {
    let head = compute_setup_worlds(&s.bones)[2];
    let p = head.inverse().expect("头部装配矩阵不可逆").transform_point(canvas(center[0], center[1]));
    let mut closed = fitted(tex, "闭眼", tex.height as f32 * UNIT, -90.0, [0.5, 0.5]);
    if let Attachment::Region(region) = &mut closed {
        region.x = p.x;
        region.y = p.y;
    }
    SlotData {
        name: "眼睑".to_string(), bone_index: 2, color: Color::WHITE, dark_color: Color::BLACK_ZERO,
        blend_mode: BlendMode::Normal, visible: true, attachment: None, extra_attachments: vec![closed],
    }
}

//飞行器尾部沿负 X 轴展开，权重从机身平滑过渡到尾部。
pub(super) fn flexible_end(mut slot: SlotData, s: &SkeletonData, tip: usize, span: f32) -> SlotData {
    let Some(Attachment::Region(region)) = &slot.attachment else {
        unreachable!("摆动分件需要区域附件");
    };
    let mut mesh = region_to_mesh(region, 12, 16);
    let pivot = s.bones[tip].setup.x;
    mesh.weights = mesh.vertices.iter().map(|&v| {
        let offset = pivot - v.x;
        let t = (offset / span).clamp(0.0, 1.0);
        let mix = t * t * (3.0 - 2.0 * t);
        let mut weights = Vec::with_capacity(2);
        if mix < 1.0 {
            weights.push(BoneWeight { bone_index: slot.bone_index, weight: 1.0 - mix, local_pos: v });
        }
        if mix > 0.0 {
            weights.push(BoneWeight { bone_index: tip, weight: mix, local_pos: Vec2::new(offset, -v.y) });
        }
        weights
    }).collect();
    slot.attachment = Some(Attachment::Mesh(mesh));
    slot
}

//红色外壳沿用原网格的权重和变形，高光仍跟随第一层。
pub(super) fn crimson(s: &SkeletonData, slot_index: usize, name: &str, texture_id: u32) -> SkinEntry {
    let Some(Attachment::Mesh(base)) = &s.slots[slot_index].attachment else {
        unreachable!("外壳分件需要网格附件");
    };
    let mut mesh = base.clone();
    mesh.name = name.to_owned();
    mesh.texture_id = texture_id;
    if mesh.parent_mesh.is_none() {
        mesh.parent_mesh = Some(LinkedMeshRef {
            skin: None, slot_index, attachment_name: base.name.clone(), inherit_deform: true,
        });
    }
    SkinEntry { slot_index, attachment: Attachment::Mesh(mesh) }
}
