//立绘的网格沿原画分区。同一条接缝两侧使用相同的像素坐标和权重。
use super::assembly::{fitted, layer};
use seric_core::{
    Attachment, BlendMode, BoneWeight, Color, LinkedMeshRef, MeshAttachment, SkeletonData,
    SkinEntry, SlotData, TextureAsset, Vec2, compute_setup_worlds, region_to_mesh,
};

const COLS: usize = 64;
const ROWS: usize = 96;
pub(super) const UNIT: f32 = 0.21875;

//原点在图像中央，原画向下的像素坐标换算为画布向上的坐标。
pub(super) fn canvas(x: f32, y: f32) -> Vec2 {
    Vec2::new((x - 512.0) * UNIT, (768.0 - y) * UNIT)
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

//发辫沿轮廓分出三段，托鱼的手掌和袖口分别跟随腕、肘。
pub(super) fn dancer(x: f32, y: f32) -> Binding {
    if x < 402.0 && (x < 240.0 || x + 0.64 * y < 590.0) && y < 787.0 {
        if y < 195.0 { return bind(0, 2, 3, y - 130.0, 118.0); }
        if y < 426.0 { return bind(0, 3, 4, y - 320.0, 210.0); }
        return bind(0, 4, 5, y - 549.0, 230.0);
    }
    if x > 569.0 && x < 711.0 && y < 354.0 && x > 462.0 + y * 0.53 {
        if y < 238.0 { return bind(1, 2, 6, y - 166.0, 128.0); }
        return bind(1, 6, 7, y - 319.0, 156.0);
    }
    if x > 712.0 && (376.0..714.0).contains(&y) {
        let cuff = bind(3, 1, 10, x - 661.0, 86.0);
        let hair = bind(1, 7, 8, y - 491.0, 192.0);
        return join(cuff, hair, blend(x - 756.0, 88.0));
    }
    if y < 238.0 && x < 706.0 { return bind(5, 2, 1, y - 218.0, 42.0); }
    if x > 643.0 && y < 589.0 {
        if y > 392.0 { return bind(3, 1, 10, x - 661.0, 86.0); }
        if y > 336.0 { return bind(3, 10, 13, 374.0 - y, 74.0); }
        return bind(3, 13, 14, x - 751.0, 72.0);
    }
    if x < 472.0 && x + 0.34 * y < 607.0 && y < 785.0 {
        if y < 385.0 { return bind(4, 1, 9, y - 302.0, 145.0); }
        if y < 595.0 { return bind(4, 9, 11, y - 490.0, 166.0); }
        return bind(4, 11, 12, y - 662.0, 104.0);
    }
    if y < 524.0 { return bind(2, 1, 0, y - 500.0, 130.0); }
    if x > 666.0 && y < 936.0 { return bind(8, 15, 18, x - 724.0, 130.0); }
    if y < 818.0 || (y < 930.0 && !(415.0..571.0).contains(&x)) {
        return bind(6, 0, 15, y - 644.0, 224.0);
    }
    bind(7, 15, if x < 474.0 { 19 } else { 20 }, y - 849.0, 168.0)
}

//星盘上方留出空间。披风末端单独绑定，手扶腰的一侧随躯干小幅移动。
pub(super) fn mage(x: f32, y: f32) -> Binding {
    if y < 241.0 { return bind(3, 2, 1, y - 220.0, 48.0); }
    if x < 332.0 && y < 516.0 {
        if x < 182.0 { return bind(1, 8, 9, 140.0 - x, 80.0); }
        if x >= 241.0 && y < 394.0 { return bind(1, 1, 5, y - 305.0, 150.0); }
        return bind(1, 5, 8, 233.0 - x, 96.0);
    }
    if x > 614.0 && y < 596.0 { return bind(0, 1, 3, x - 696.0, 164.0); }
    if x > 550.0 && y >= 596.0 {
        //披风内沿贴着裙摆向外展开，越过裙角后下垂的穗带可以独立摆动。
        let edge = 696.0 + 0.16 * (y - 596.0).min(414.0) - (y - 1010.0).clamp(0.0, 226.0);
        let skirt = bind(5, 0, 12, y - 637.0, 210.0);
        let cape = if y < 852.0 {
            bind(0, 3, 4, y - 716.0, 264.0)
        } else {
            bind(0, 4, 15, y - 981.0, 228.0)
        };
        return join(skirt, cape, blend(x - edge, 164.0));
    }
    if x > 482.0 && y < 596.0 {
        if y < 413.0 { return bind(4, 1, 6, y - 344.0, 120.0); }
        if y < 512.0 { return bind(4, 6, 10, y - 452.0, 90.0); }
        return bind(4, 10, 11, y - 540.0, 70.0);
    }
    if y < 534.0 { return bind(2, 1, 0, y - 493.0, 130.0); }
    if y < 831.0 || (y < 1056.0 && !(262.0..440.0).contains(&x)) {
        return bind(5, 0, 12, y - 637.0, 210.0);
    }
    bind(6, 12, if x < 333.0 { 16 } else { 17 }, y - 862.0, 156.0)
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

//鱼尾沿负 X 轴展开，鱼鳍附近平滑过渡到尾部权重。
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

//绯红礼装复用原网格的权重和变形，披风叠色层仍跟随第一层。
pub(super) fn crimson(s: &SkeletonData, slot_index: usize, name: &str, texture_id: u32) -> SkinEntry {
    let Some(Attachment::Mesh(base)) = &s.slots[slot_index].attachment else {
        unreachable!("礼装分件需要网格附件");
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
