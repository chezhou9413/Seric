// 工程集中诊断与一键修复引擎（检测缺图、断链网格、未归一化权重、退化三角、重名与冗余资源）

use crate::model::{Attachment, Constraint, SkeletonData};
use std::collections::{HashMap, HashSet};
use std::path::Path;

// 诊断条目严重等级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

// 诊断问题定位目标（便于编辑器点击一键跳转选中）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticTarget {
    Skeleton,
    Bone(usize),
    Slot(usize),
    Constraint(usize),
    Skin(usize),
    Animation(usize),
    Texture(u32),
}

// 可自动执行的一键修复动作
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticFix {
    NormalizeAllWeights,
    CleanDegenerateTriangles(usize),
    SyncLinkedMeshes,
    UnlinkBrokenMesh(usize),
    DeduplicateBoneNames,
    DeduplicateSlotNames,
    StripUnusedTextures,
    CleanDrawOrderGroups,
    FixClipEndSlot(usize),
}

// 单条工程诊断报告
#[derive(Debug, Clone)]
pub struct DiagnosticIssue {
    pub severity: DiagnosticSeverity,
    pub title: String,
    pub detail: String,
    pub target: DiagnosticTarget,
    pub fix: Option<DiagnosticFix>,
}

// 对骨架执行全量体检并按严重度排序返回问题清单
pub fn audit_skeleton(data: &SkeletonData) -> Vec<DiagnosticIssue> {
    let mut issues = Vec::new();
    let tex_ids: HashSet<u32> = data.textures.iter().map(|t| t.id).collect();
    let mut used_tex: HashSet<u32> = HashSet::new();

    // 1. 骨骼重名检测
    let mut bone_names: HashMap<&str, usize> = HashMap::new();
    for (bi, b) in data.bones.iter().enumerate() {
        if let Some(&first) = bone_names.get(b.name.as_str()) {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Warning,
                title: format!("重复骨骼名称：{}", b.name),
                detail: format!("骨骼 #{bi} 与 #{first} 同名，导出 Spine JSON 时会产生冲突。"),
                target: DiagnosticTarget::Bone(bi),
                fix: Some(DiagnosticFix::DeduplicateBoneNames),
            });
        } else {
            bone_names.insert(b.name.as_str(), bi);
        }
    }

    // 2. 插槽重名、缺图、权重归一化、退化三角、链接网格与遮罩范围检测
    let mut slot_names: HashMap<&str, usize> = HashMap::new();
    for (si, slot) in data.slots.iter().enumerate() {
        if let Some(&first) = slot_names.get(slot.name.as_str()) {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Warning,
                title: format!("重复插槽名称：{}", slot.name),
                detail: format!("插槽 #{si} 与 #{first} 同名，建议自动重命名以保证导入导出唯一性。"),
                target: DiagnosticTarget::Slot(si),
                fix: Some(DiagnosticFix::DeduplicateSlotNames),
            });
        } else {
            slot_names.insert(slot.name.as_str(), si);
        }

        for att in slot.attachment.iter().chain(&slot.extra_attachments) {
            inspect_attachment(data, si, att, &tex_ids, &mut used_tex, &mut issues);
        }
    }
    for (sk_i, skin) in data.skins.iter().enumerate() {
        for entry in &skin.entries {
            inspect_attachment(data, entry.slot_index, &entry.attachment, &tex_ids, &mut used_tex, &mut issues);
        }
        if skin.entries.is_empty() && skin.bones.is_empty() && skin.constraints.is_empty() && sk_i > 0 {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Info,
                title: format!("空皮肤：{}", skin.name),
                detail: "该皮肤未包含任何附件覆写、专属骨骼或约束。".to_string(),
                target: DiagnosticTarget::Skin(sk_i),
                fix: None,
            });
        }
    }

    // 3. 贴图缺失文件与闲置贴图检测
    for tex in &data.textures {
        if !tex.path.is_empty() && !Path::new(&tex.path).is_file() {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Error,
                title: format!("贴图文件缺失：{}", tex.name),
                detail: format!("路径 '{}' 在磁盘上不存在，请重新定位或替换贴图。", tex.path),
                target: DiagnosticTarget::Texture(tex.id),
                fix: None,
            });
        }
        if !used_tex.contains(&tex.id) {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Info,
                title: format!("未引用贴图：{}", tex.name),
                detail: format!("贴图 ID={} 未被任何插槽或皮肤附件引用。", tex.id),
                target: DiagnosticTarget::Texture(tex.id),
                fix: Some(DiagnosticFix::StripUnusedTextures),
            });
        }
    }

    // 4. 绘制顺序分组越界或重复检测
    let mut bad_group = false;
    for g in &data.draw_order_groups {
        let mut seen = HashSet::new();
        for &s in &g.slots {
            if s >= data.slots.len() || !seen.insert(s) {
                bad_group = true;
            }
        }
    }
    if bad_group {
        issues.push(DiagnosticIssue {
            severity: DiagnosticSeverity::Warning,
            title: "绘制顺序分组包含无效或重复插槽".to_string(),
            detail: "部分绘制顺序文件夹引用了越界或重复的插槽编号。".to_string(),
            target: DiagnosticTarget::Skeleton,
            fix: Some(DiagnosticFix::CleanDrawOrderGroups),
        });
    }

    // 5. 约束空链检测
    for (ci, c) in data.constraints.iter().enumerate() {
        match c {
            Constraint::Ik(ik) if ik.bones.is_empty() => issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Warning,
                title: format!("空 IK 约束：{}", ik.name),
                detail: "该 IK 约束未绑定受控骨骼。".to_string(),
                target: DiagnosticTarget::Constraint(ci),
                fix: None,
            }),
            Constraint::Path(pc) if pc.bones.is_empty() => issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Warning,
                title: format!("空路径约束：{}", pc.name),
                detail: "该路径约束未绑定跟随骨骼。".to_string(),
                target: DiagnosticTarget::Constraint(ci),
                fix: None,
            }),
            _ => {}
        }
    }

    // 6. 音频轨道缺失文件检测
    for clip in &data.audio_tracks {
        if !clip.path.is_empty() && !Path::new(&clip.path).is_file() {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Warning,
                title: format!("参考音频文件缺失：{}", clip.name),
                detail: format!("音频路径 '{}' 不存在。", clip.path),
                target: DiagnosticTarget::Skeleton,
                fix: None,
            });
        }
    }

    issues.sort_by_key(|i| i.severity);
    issues
}

fn inspect_attachment(
    data: &SkeletonData,
    slot_idx: usize,
    att: &Attachment,
    tex_ids: &HashSet<u32>,
    used_tex: &mut HashSet<u32>,
    issues: &mut Vec<DiagnosticIssue>,
) {
    match att {
        Attachment::Region(r) => {
            if r.texture_id > 0 {
                used_tex.insert(r.texture_id);
                if !tex_ids.contains(&r.texture_id) {
                    issues.push(DiagnosticIssue {
                        severity: DiagnosticSeverity::Error,
                        title: format!("附件 '{}' 引用了不存在的贴图 #{}", r.name, r.texture_id),
                        detail: "请检查贴图清单或重新导入对应图片。".to_string(),
                        target: DiagnosticTarget::Slot(slot_idx),
                        fix: None,
                    });
                }
            }
        }
        Attachment::Mesh(m) => {
            if m.texture_id > 0 {
                used_tex.insert(m.texture_id);
                if !tex_ids.contains(&m.texture_id) {
                    issues.push(DiagnosticIssue {
                        severity: DiagnosticSeverity::Error,
                        title: format!("网格 '{}' 引用了不存在的贴图 #{}", m.name, m.texture_id),
                        detail: "请重新指定贴图或导入图集。".to_string(),
                        target: DiagnosticTarget::Slot(slot_idx),
                        fix: None,
                    });
                }
            }
            if let Some(link) = &m.parent_mesh {
                match data.find_mesh_by_ref(link) {
                    None => issues.push(DiagnosticIssue {
                        severity: DiagnosticSeverity::Error,
                        title: format!("链接网格 '{}' 找不到源网格 '{}'", m.name, link.attachment_name),
                        detail: "源网格已被删除或改名，可一键解除链接保留当前几何。".to_string(),
                        target: DiagnosticTarget::Slot(slot_idx),
                        fix: Some(DiagnosticFix::UnlinkBrokenMesh(slot_idx)),
                    }),
                    Some(parent) if parent.vertices.len() != m.vertices.len() || parent.indices != m.indices => {
                        issues.push(DiagnosticIssue {
                            severity: DiagnosticSeverity::Warning,
                            title: format!("链接网格 '{}' 尚未与源网格同步", m.name),
                            detail: "源网格拓扑已更新，一键同步即可保持一致。".to_string(),
                            target: DiagnosticTarget::Slot(slot_idx),
                            fix: Some(DiagnosticFix::SyncLinkedMeshes),
                        });
                    }
                    _ => {}
                }
            }
            // 未归一化权重检测
            let bad_weight = m.weights.iter().any(|wl| {
                !wl.is_empty() && (wl.iter().map(|w| w.weight).sum::<f32>() - 1.0).abs() > 0.02
            });
            if bad_weight {
                issues.push(DiagnosticIssue {
                    severity: DiagnosticSeverity::Warning,
                    title: format!("网格 '{}' 存在未归一化蒙皮权重", m.name),
                    detail: "部分顶点的骨骼权重总和偏离 1.0，会导致缩放漂移。".to_string(),
                    target: DiagnosticTarget::Slot(slot_idx),
                    fix: Some(DiagnosticFix::NormalizeAllWeights),
                });
            }
            // 退化三角形检测
            let has_degen = m.indices.chunks_exact(3).any(|tri| {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                if i0 == i1 || i1 == i2 || i0 == i2 || i0 >= m.vertices.len() || i1 >= m.vertices.len() || i2 >= m.vertices.len() {
                    return true;
                }
                let (a, b, c) = (m.vertices[i0], m.vertices[i1], m.vertices[i2]);
                ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() < 1e-4
            });
            if has_degen {
                issues.push(DiagnosticIssue {
                    severity: DiagnosticSeverity::Warning,
                    title: format!("网格 '{}' 含零面积或重复索引退化三角形", m.name),
                    detail: "清理退化面可避免裁剪与导出时出现异常。".to_string(),
                    target: DiagnosticTarget::Slot(slot_idx),
                    fix: Some(DiagnosticFix::CleanDegenerateTriangles(slot_idx)),
                });
            }
        }
        Attachment::Particle(p) => {
            if p.texture_id > 0 {
                used_tex.insert(p.texture_id);
                if !tex_ids.contains(&p.texture_id) {
                    issues.push(DiagnosticIssue {
                        severity: DiagnosticSeverity::Error,
                        title: format!("粒子发射器 '{}' 引用了不存在的贴图 #{}", p.name, p.texture_id),
                        detail: "请重新指定粒子贴图或切回内置程序化形状。".to_string(),
                        target: DiagnosticTarget::Slot(slot_idx),
                        fix: None,
                    });
                }
            }
        }
        Attachment::Trail(tr) => {
            if tr.texture_id > 0 {
                used_tex.insert(tr.texture_id);
                if !tex_ids.contains(&tr.texture_id) {
                    issues.push(DiagnosticIssue {
                        severity: DiagnosticSeverity::Error,
                        title: format!("刀光拖尾 '{}' 引用了不存在的贴图 #{}", tr.name, tr.texture_id),
                        detail: "请重新指定拖尾贴图或切回内置柔边刀光。".to_string(),
                        target: DiagnosticTarget::Slot(slot_idx),
                        fix: None,
                    });
                }
            }
        }
        Attachment::Clipping(c) => {
            if c.polygon.len() < 3 {
                issues.push(DiagnosticIssue {
                    severity: DiagnosticSeverity::Warning,
                    title: format!("裁剪遮罩 '{}' 顶点数不足 3 个", c.name),
                    detail: "有效多边形遮罩至少需要 3 个顶点。".to_string(),
                    target: DiagnosticTarget::Slot(slot_idx),
                    fix: None,
                });
            }
            if c.end_slot.is_some_and(|e| e >= data.slots.len()) {
                issues.push(DiagnosticIssue {
                    severity: DiagnosticSeverity::Error,
                    title: format!("裁剪遮罩 '{}' 结束插槽越界", c.name),
                    detail: "可一键重置为裁切到末尾插槽。".to_string(),
                    target: DiagnosticTarget::Slot(slot_idx),
                    fix: Some(DiagnosticFix::FixClipEndSlot(slot_idx)),
                });
            }
        }
        Attachment::BoundingBox(b) if b.polygon.len() < 3 => {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Warning,
                title: format!("碰撞框 '{}' 顶点数不足 3 个", b.name),
                detail: "碰撞检测多边形至少需要 3 个顶点。".to_string(),
                target: DiagnosticTarget::Slot(slot_idx),
                fix: None,
            });
        }
        Attachment::Path(p) if p.points.len() < 2 => {
            issues.push(DiagnosticIssue {
                severity: DiagnosticSeverity::Warning,
                title: format!("路径 '{}' 控制点数不足", p.name),
                detail: "路径至少需要 2 个控制点才能驱动骨骼。".to_string(),
                target: DiagnosticTarget::Slot(slot_idx),
                fix: None,
            });
        }
        _ => {}
    }
}

// 执行单条修复动作，返回是否产生改动
pub fn repair_issue(data: &mut SkeletonData, fix: &DiagnosticFix) -> bool {
    match fix {
        DiagnosticFix::NormalizeAllWeights => {
            let mut changed = false;
            for att in data.attachments_mut() {
                let weights = match att {
                    Attachment::Mesh(m) => &mut m.weights,
                    Attachment::Clipping(c) => &mut c.weights,
                    Attachment::BoundingBox(b) => &mut b.weights,
                    Attachment::Path(p) => &mut p.weights,
                    _ => continue,
                };
                for wl in weights {
                    if wl.is_empty() {
                        continue;
                    }
                    let sum: f32 = wl.iter().map(|w| w.weight).sum();
                    if sum > 1e-6 && (sum - 1.0).abs() > 1e-4 {
                        for w in wl.iter_mut() {
                            w.weight /= sum;
                        }
                        changed = true;
                    }
                }
            }
            changed
        }
        DiagnosticFix::CleanDegenerateTriangles(slot_idx) => {
            let mut changed = false;
            if let Some(slot) = data.slots.get_mut(*slot_idx) {
                for att in slot.attachment.iter_mut().chain(&mut slot.extra_attachments) {
                    if let Attachment::Mesh(m) = att {
                        let old_len = m.indices.len();
                        let mut kept = Vec::with_capacity(old_len);
                        for tri in m.indices.chunks_exact(3) {
                            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                            if i0 == i1 || i1 == i2 || i0 == i2 || i0 >= m.vertices.len() || i1 >= m.vertices.len() || i2 >= m.vertices.len() {
                                continue;
                            }
                            let (a, b, c) = (m.vertices[i0], m.vertices[i1], m.vertices[i2]);
                            if ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() >= 1e-4 {
                                kept.extend_from_slice(tri);
                            }
                        }
                        if kept.len() != old_len {
                            m.indices = kept;
                            changed = true;
                        }
                    }
                }
            }
            changed
        }
        DiagnosticFix::SyncLinkedMeshes => data.sync_linked_meshes() > 0,
        DiagnosticFix::UnlinkBrokenMesh(slot_idx) => {
            let mut changed = false;
            if let Some(slot) = data.slots.get_mut(*slot_idx) {
                for att in slot.attachment.iter_mut().chain(&mut slot.extra_attachments) {
                    if let Attachment::Mesh(m) = att
                        && m.parent_mesh.is_some()
                    {
                        m.parent_mesh = None;
                        changed = true;
                    }
                }
            }
            changed
        }
        DiagnosticFix::DeduplicateBoneNames => {
            let mut seen: HashSet<String> = HashSet::new();
            let mut changed = false;
            for b in &mut data.bones {
                if !seen.insert(b.name.clone()) {
                    let base = b.name.clone();
                    let mut n = 2usize;
                    while seen.contains(&format!("{base}_{n}")) {
                        n += 1;
                    }
                    b.name = format!("{base}_{n}");
                    seen.insert(b.name.clone());
                    changed = true;
                }
            }
            changed
        }
        DiagnosticFix::DeduplicateSlotNames => {
            let mut seen: HashSet<String> = HashSet::new();
            let mut changed = false;
            for s in &mut data.slots {
                if !seen.insert(s.name.clone()) {
                    let base = s.name.clone();
                    let mut n = 2usize;
                    while seen.contains(&format!("{base}_{n}")) {
                        n += 1;
                    }
                    s.name = format!("{base}_{n}");
                    seen.insert(s.name.clone());
                    changed = true;
                }
            }
            changed
        }
        DiagnosticFix::StripUnusedTextures => {
            let used: HashSet<u32> = data
                .attachments()
                .filter_map(|att| match att {
                    Attachment::Region(r) => Some(r.texture_id),
                    Attachment::Mesh(m) => Some(m.texture_id),
                    Attachment::Particle(p) if p.texture_id > 0 => Some(p.texture_id),
                    Attachment::Trail(tr) if tr.texture_id > 0 => Some(tr.texture_id),
                    _ => None,
                })
                .collect();
            let old = data.textures.len();
            data.textures.retain(|t| used.contains(&t.id));
            data.textures.len() != old
        }
        DiagnosticFix::CleanDrawOrderGroups => {
            let sc = data.slots.len();
            let mut changed = false;
            for g in &mut data.draw_order_groups {
                let old = g.slots.len();
                let mut seen = HashSet::new();
                g.slots.retain(|&s| s < sc && seen.insert(s));
                if g.slots.len() != old {
                    changed = true;
                }
            }
            changed
        }
        DiagnosticFix::FixClipEndSlot(slot_idx) => {
            let mut changed = false;
            if let Some(slot) = data.slots.get_mut(*slot_idx) {
                for att in slot.attachment.iter_mut().chain(&mut slot.extra_attachments) {
                    if let Attachment::Clipping(c) = att
                        && c.end_slot.is_some()
                    {
                        c.end_slot = None;
                        changed = true;
                    }
                }
            }
            changed
        }
    }
}

// 一键修复所有可自动修复的问题，返回实际修复项数
pub fn repair_skeleton(data: &mut SkeletonData) -> usize {
    let issues = audit_skeleton(data);
    let mut fixed = 0usize;
    for issue in issues {
        if let Some(fix) = issue.fix
            && repair_issue(data, &fix)
        {
            fixed += 1;
        }
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BoneWeight, BoundingBoxAttachment, DriverSource, IkConstraint, LinkedMeshRef,
        MeshAttachment, PointAttachment, PropertyDriverTarget, PropertyTargetKind,
        RegionAttachment, Skin, SkinEntry, SkeletonInstance, SliderConstraint, SlotData, Vec2,
        build_render_data, compile_skeleton, region_to_mesh,
    };

    // 验证碰撞框、挂点、链接网格同步、多皮肤叠加+皮肤专属约束、通用属性驱动及一键诊断修复
    #[test]
    fn pro_features_core_end_to_end() {
        let mut data = crate::demo::create_demo_skeleton();
        let base_bone = data.bones.len().min(2) - 1;

        // 1. 碰撞框与挂点世界求值 + 命中测试
        let bbox_slot = data.slots.len();
        data.slots.push(SlotData {
            name: "hitbox".into(),
            bone_index: 0,
            color: crate::Color::WHITE,
            dark_color: crate::Color::BLACK_ZERO,
            blend_mode: crate::BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::BoundingBox(BoundingBoxAttachment {
                name: "hitbox".into(),
                polygon: vec![
                    Vec2::new(-10.0, -10.0),
                    Vec2::new(10.0, -10.0),
                    Vec2::new(10.0, 10.0),
                    Vec2::new(-10.0, 10.0),
                ],
                weights: Vec::new(),
                color: crate::Color::WHITE,
            })),
            extra_attachments: Vec::new(),
        });
        let pt_slot = data.slots.len();
        data.slots.push(SlotData {
            name: "muzzle".into(),
            bone_index: 0,
            color: crate::Color::WHITE,
            dark_color: crate::Color::BLACK_ZERO,
            blend_mode: crate::BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Point(PointAttachment {
                name: "muzzle".into(),
                x: 24.0,
                y: 8.0,
                rotation: 15.0,
                color: crate::Color::WHITE,
            })),
            extra_attachments: Vec::new(),
        });

        // 2. 源网格 + 跨插槽链接网格同步
        let region = RegionAttachment {
            name: "cape_src".into(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 40.0,
            height: 40.0,
            color: crate::Color::WHITE,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        };
        let src_mesh = region_to_mesh(&region, 1, 1);
        let src_slot = data.slots.len();
        data.slots.push(SlotData {
            name: "mesh_src".into(),
            bone_index: 0,
            color: crate::Color::WHITE,
            dark_color: crate::Color::BLACK_ZERO,
            blend_mode: crate::BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(src_mesh.clone())),
            extra_attachments: Vec::new(),
        });
        let linked_slot = data.slots.len();
        data.slots.push(SlotData {
            name: "mesh_linked".into(),
            bone_index: 0,
            color: crate::Color::WHITE,
            dark_color: crate::Color::BLACK_ZERO,
            blend_mode: crate::BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(MeshAttachment {
                name: "cape_alt".into(),
                vertices: src_mesh.vertices.clone(),
                uvs: vec![Vec2::new(0.5, 0.5); src_mesh.uvs.len()],
                indices: src_mesh.indices,
                weights: Vec::new(),
                color: crate::Color::WHITE,
                texture_id: 0,
                parent_mesh: Some(LinkedMeshRef {
                    skin: None,
                    slot_index: src_slot,
                    attachment_name: "cape_src".into(),
                    inherit_deform: true,
                }),
            })),
            extra_attachments: Vec::new(),
        });
        if let Some(Attachment::Mesh(m)) = &mut data.slots[src_slot].attachment {
            m.vertices[0].x += 12.0;
        }
        assert_eq!(data.sync_linked_meshes(), 1);
        if let Some(Attachment::Mesh(lm)) = &data.slots[linked_slot].attachment {
            assert!((lm.vertices[0].x - (-8.0)).abs() < 1e-3);
        }

        // 3. 多皮肤叠加 + 皮肤专属约束 + 通用属性驱动
        let ik_idx = data.constraints.len();
        data.constraints.push(Constraint::Ik(IkConstraint {
            name: "skin_ik".into(),
            bones: vec![base_bone],
            target_bone: 0,
            mix: 1.0,
            bend_positive: true,
            softness: 0.0,
            compress: false,
            stretch: false,
            uniform: false,
            enabled: true,
        }));
        data.constraints.push(Constraint::Slider(SliderConstraint {
            name: "alpha_driver".into(),
            animation_index: 0,
            value: 0.5,
            mix: 1.0,
            driver_bone: None,
            driver_min_x: 0.0,
            driver_max_x: 100.0,
            driver_source: DriverSource::Manual,
            drive_properties_only: true,
            targets: vec![PropertyDriverTarget {
                kind: PropertyTargetKind::SlotAlpha,
                target_index: src_slot,
                min_value: 0.2,
                max_value: 0.8,
                additive: false,
                curve: crate::Curve::Linear,
            }],
        }));
        let armor_skin = data.skins.len();
        data.skins.push(Skin {
            name: "战甲叠加".into(),
            entries: vec![SkinEntry {
                slot_index: pt_slot,
                attachment: Attachment::Point(PointAttachment {
                    name: "muzzle_armor".into(),
                    x: 40.0,
                    y: 0.0,
                    rotation: 0.0,
                    color: crate::Color::WHITE,
                }),
            }],
            bones: vec![base_bone],
            constraints: vec![ik_idx],
        });

        compile_skeleton(&mut data).unwrap();
        let mut inst = SkeletonInstance::new(&data);
        inst.set_skin(&data, Some(0));
        assert!(!inst.is_constraint_active(&data, ik_idx));
        inst.set_skins(&data, &[0, armor_skin]);
        assert!(inst.is_constraint_active(&data, ik_idx));
        inst.evaluate_at(&data, 0.0);
        build_render_data(&data, &mut inst);

        // 皮肤叠加后挂点取新坐标，碰撞框随根骨世界位置同步移动，属性驱动将 src_slot 透明度设为 0.5
        let root_w = inst.world_transforms[0];
        let (pt_pos, _) = inst.evaluate_point_world(&data, pt_slot).unwrap();
        let expected_pt = root_w.transform_point(Vec2::new(40.0, 0.0));
        assert!((pt_pos.x - expected_pt.x).abs() < 1e-2 && (pt_pos.y - expected_pt.y).abs() < 1e-2);
        assert!(inst.hit_test_bounding_box(&data, bbox_slot, Vec2::new(root_w.tx, root_w.ty)));
        assert!(!inst.hit_test_bounding_box(&data, bbox_slot, Vec2::new(root_w.tx + 50.0, root_w.ty + 50.0)));
        assert!((inst.slot_states[src_slot].color.a - 0.5).abs() < 1e-2);

        // 4. 工程诊断与一键修复（未归一化权重 + 骨骼重名）
        let dup_bone = data.bones[1].clone();
        data.bones.push(dup_bone);
        if let Some(Attachment::Mesh(m)) = &mut data.slots[src_slot].attachment {
            m.weights = vec![vec![BoneWeight { bone_index: 0, weight: 2.0, local_pos: Vec2::ZERO }]; m.vertices.len()];
        }
        let issues = audit_skeleton(&data);
        assert!(issues.len() >= 2);
        assert!(repair_skeleton(&mut data) >= 2);
        compile_skeleton(&mut data).unwrap();
    }

    #[test]
    fn particle_texture_preserved_by_strip_unused_textures() {
        let mut data = crate::demo::create_demo_skeleton();
        data.slots.clear();
        data.skins.clear();
        data.textures = vec![
            crate::TextureAsset {
                pick_alpha_edges: None,
                id: 10,
                name: "spark".into(),
                path: "spark.png".into(),
                width: 32,
                height: 32,
            },
            crate::TextureAsset {
                pick_alpha_edges: None,
                id: 11,
                name: "unused".into(),
                path: "unused.png".into(),
                width: 32,
                height: 32,
            },
        ];
        let mut ptl = crate::ParticleAttachment::from_preset("fx", crate::ParticlePreset::Sparks);
        ptl.texture_id = 10;
        data.slots.push(SlotData {
            name: "fx".into(),
            bone_index: 0,
            color: crate::Color::WHITE,
            dark_color: crate::Color::BLACK_ZERO,
            blend_mode: crate::BlendMode::Additive,
            visible: true,
            attachment: Some(Attachment::Particle(ptl)),
            extra_attachments: Vec::new(),
        });

        assert!(repair_issue(&mut data, &DiagnosticFix::StripUnusedTextures));
        assert_eq!(data.textures.len(), 1);
        assert_eq!(data.textures[0].id, 10);

        // 粒子引用不存在贴图时应报 Error
        if let Some(Attachment::Particle(p)) = &mut data.slots[0].attachment {
            p.texture_id = 999;
        }
        let issues = audit_skeleton(&data);
        assert!(issues.iter().any(|i| i.severity == DiagnosticSeverity::Error && i.title.contains("999")));
    }
}
