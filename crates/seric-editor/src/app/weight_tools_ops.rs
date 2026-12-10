// 权重进阶编辑业务命令：单点权重复制粘贴、修剪碎权重、对称镜像与接缝权重缝合

use super::SericApp;
use seric_core::{
    Attachment, BoneWeight, Vec2, compute_setup_worlds, flip_lr_name, mirror_mesh_weights,
    mirror_weights_between_meshes, prune_mesh_weights, weld_seam_weights,
};

impl SericApp {
    // 复制当前主选顶点的完整骨骼权重列表到编辑器剪贴板
    pub fn copy_selected_vertex_weights(&mut self, slot_idx: usize) {
        let Some(vi) = self
            .mesh
            .selected_mesh_vertex
            .or_else(|| self.mesh.mesh_selected_vertices.first().copied())
        else {
            self.status_message = "请先在视口选中至少一个网格顶点".to_string();
            return;
        };
        let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx) else {
            return;
        };
        let Some(ws) = mesh.weights.get(vi) else {
            return;
        };
        if ws.is_empty() {
            self.status_message = format!("顶点 #{vi} 尚未绑定任何骨骼权重");
            return;
        }
        self.mesh.copied_vertex_weights = ws.clone();
        self.status_message = format!(
            "已复制顶点 #{vi} 的权重（{} 根骨骼）",
            self.mesh.copied_vertex_weights.len()
        );
    }

    // 将剪贴板中的骨骼权重粘贴到当前全部选中顶点，并按各自世界坐标重算局部偏移
    pub fn paste_vertex_weights_to_selected(&mut self, slot_idx: usize) {
        if self.mesh.copied_vertex_weights.is_empty() {
            self.status_message = "尚未复制任何顶点权重".to_string();
            return;
        }
        let targets = if !self.mesh.mesh_selected_vertices.is_empty() {
            self.mesh.mesh_selected_vertices.clone()
        } else if let Some(v) = self.mesh.selected_mesh_vertex {
            vec![v]
        } else {
            Vec::new()
        };
        if targets.is_empty() {
            self.status_message = "请先选中待粘贴的目标顶点".to_string();
            return;
        }
        let Some(slot_bone) = self.document.skeleton.slots.get(slot_idx).map(|s| s.bone_index) else {
            return;
        };
        let setup_worlds = compute_setup_worlds(&self.document.skeleton.bones);
        let slot_world = setup_worlds.get(slot_bone).copied().unwrap_or_default();
        let src = self.mesh.copied_vertex_weights.clone();

        self.push_history_snapshot();
        let mut applied = 0usize;
        if let Some(Attachment::Mesh(mesh)) = self.document.attachment_mut(slot_idx) {
            if mesh.weights.len() < mesh.vertices.len() {
                mesh.weights.resize_with(mesh.vertices.len(), Vec::new);
            }
            for vi in targets {
                let Some(&v) = mesh.vertices.get(vi) else {
                    continue;
                };
                let wp = slot_world.transform_point(v);
                let mut rebuilt = Vec::with_capacity(src.len());
                for w in &src {
                    if w.bone_index >= setup_worlds.len() {
                        continue;
                    }
                    let local = setup_worlds[w.bone_index]
                        .inverse()
                        .unwrap_or_default()
                        .transform_point(wp);
                    rebuilt.push(BoneWeight {
                        bone_index: w.bone_index,
                        weight: w.weight,
                        local_pos: local,
                    });
                }
                if !rebuilt.is_empty() {
                    mesh.weights[vi] = rebuilt;
                    applied += 1;
                }
            }
        }
        if applied > 0 {
            self.document.skeleton.sync_linked_meshes();
            self.refresh_pose();
            self.status_message = format!("已将复制权重粘贴到 {applied} 个顶点");
        }
    }

    // 修剪指定插槽网格中小于阈值的微小影响骨并限制最大影响骨数量
    pub fn prune_selected_mesh_weights(&mut self, slot_idx: usize) {
        let min_w = self.mesh.weight_prune_threshold.clamp(0.001, 0.25);
        let max_b = self.mesh.weight_prune_max_bones.clamp(1, 8);
        self.push_history_snapshot();
        let pruned = self
            .document
            .attachment_mut(slot_idx)
            .and_then(|a| match a {
                Attachment::Mesh(m) => Some(prune_mesh_weights(m, min_w, max_b)),
                _ => None,
            })
            .unwrap_or(0);
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        self.status_message = if pruned > 0 {
            format!("已修剪 {pruned} 条碎权重（阈值 {:.1}%，上限 {max_b} 骨）", min_w * 100.0)
        } else {
            "当前网格权重已足够精简，无需修剪".to_string()
        };
    }

    // 查找指定网格插槽在 X = 0 对称轴对侧的配对网格插槽（先匹配左右名称，再按世界重心对称回退）
    pub fn find_symmetric_mesh_slot(&self, slot_idx: usize) -> Option<usize> {
        let slot = self.document.skeleton.slots.get(slot_idx)?;
        if let Some(flipped) = flip_lr_name(&slot.name) {
            let flipped_lc = flipped.to_lowercase();
            for (i, other) in self.document.skeleton.slots.iter().enumerate() {
                if i != slot_idx
                    && other.name.to_lowercase() == flipped_lc
                    && matches!(self.document.attachment(i), Some(Attachment::Mesh(_)))
                {
                    return Some(i);
                }
            }
        }
        let setup_worlds = compute_setup_worlds(&self.document.skeleton.bones);
        let centroid_of = |si: usize| -> Option<Vec2> {
            let Attachment::Mesh(m) = self.document.attachment(si)? else {
                return None;
            };
            if m.vertices.is_empty() {
                return None;
            }
            let sb = self.document.skeleton.slots.get(si)?.bone_index;
            let sw = setup_worlds.get(sb).copied().unwrap_or_default();
            let mut sum = Vec2::ZERO;
            for &v in &m.vertices {
                let wp = sw.transform_point(v);
                sum.x += wp.x;
                sum.y += wp.y;
            }
            let n = m.vertices.len() as f32;
            Some(Vec2::new(sum.x / n, sum.y / n))
        };
        let src_c = centroid_of(slot_idx)?;
        if src_c.x.abs() <= 4.0 {
            return None;
        }
        let target = Vec2::new(-src_c.x, src_c.y);
        self.document
            .skeleton
            .slots
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != slot_idx)
            .filter_map(|(i, _)| {
                let c = centroid_of(i)?;
                if c.x * src_c.x >= 0.0 {
                    return None;
                }
                let dist = (c.x - target.x).hypot(c.y - target.y);
                (dist <= 64.0).then_some((i, dist))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    // 将当前网格插槽的权重跨插槽镜像复制到其对称网格（例如 arm_L -> arm_R）
    pub fn mirror_selected_mesh_weights_to_partner(&mut self, slot_idx: usize) {
        let Some(partner_idx) = self.find_symmetric_mesh_slot(slot_idx) else {
            self.status_message = "未找到对应的对称网格插槽（请按 _L/_R、左/右 命名或对称摆放）".to_string();
            return;
        };
        let Some(src_bone) = self.document.skeleton.slots.get(slot_idx).map(|s| s.bone_index) else {
            return;
        };
        let Some(dst_bone) = self.document.skeleton.slots.get(partner_idx).map(|s| s.bone_index) else {
            return;
        };
        let Some(Attachment::Mesh(src_mesh)) = self.document.attachment(slot_idx).cloned() else {
            return;
        };
        if matches!(
            self.document.attachment(partner_idx),
            Some(Attachment::Mesh(m)) if m.parent_mesh.is_some()
        ) {
            let dst_name = &self.document.skeleton.slots[partner_idx].name;
            self.status_message = format!("对称目标网格 '{dst_name}' 为链接网格（权重跟随源网格），请先解除链接后再跨网格镜像");
            return;
        }
        let bones = self.document.skeleton.bones.clone();
        self.push_history_snapshot();
        let mirrored = self
            .document
            .attachment_mut(partner_idx)
            .and_then(|a| match a {
                Attachment::Mesh(dst_mesh) => Some(mirror_weights_between_meshes(
                    &src_mesh,
                    src_bone,
                    dst_mesh,
                    dst_bone,
                    &bones,
                    0.0,
                )),
                _ => None,
            })
            .unwrap_or(0);
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        let src_name = &self.document.skeleton.slots[slot_idx].name;
        let dst_name = &self.document.skeleton.slots[partner_idx].name;
        self.status_message = format!("已跨网格镜像权重（'{src_name}' → '{dst_name}'）：更新 {mirrored} 个顶点");
    }

    // 按 X = 0 对称轴镜像指定插槽的蒙皮权重；若当前网格全在一侧，自动回退镜像到对称网格插槽
    pub fn mirror_selected_mesh_weights(&mut self, slot_idx: usize, left_to_right: bool) {
        let Some(slot_bone) = self.document.skeleton.slots.get(slot_idx).map(|s| s.bone_index) else {
            return;
        };
        if matches!(
            self.document.attachment(slot_idx),
            Some(Attachment::Mesh(m)) if m.parent_mesh.is_some()
        ) {
            self.status_message = "当前网格为链接网格（权重跟随源网格），请先解除链接或在源网格上执行镜像权重".to_string();
            return;
        }
        let bones = self.document.skeleton.bones.clone();
        let before = self.document.skeleton.clone();
        let mirrored = self
            .document
            .attachment_mut(slot_idx)
            .and_then(|a| match a {
                Attachment::Mesh(m) => Some(mirror_mesh_weights(m, slot_bone, &bones, 0.0, left_to_right)),
                _ => None,
            })
            .unwrap_or(0);
        if mirrored > 0 {
            self.document.history.record(before);
            self.document.skeleton.sync_linked_meshes();
            self.refresh_pose();
            let dir = if left_to_right { "左 → 右" } else { "右 → 左" };
            self.status_message = format!("已执行权重镜像 ({dir})：更新 {mirrored} 个对称顶点");
            return;
        }
        // 单侧独立网格（如左臂/右臂）自动查找对侧对称网格并按方向镜像
        if let Some(partner_idx) = self.find_symmetric_mesh_slot(slot_idx) {
            let setup_worlds = compute_setup_worlds(&bones);
            let mean_x = |si: usize| -> f32 {
                let Some(Attachment::Mesh(m)) = self.document.attachment(si) else {
                    return 0.0;
                };
                if m.vertices.is_empty() {
                    return 0.0;
                }
                let sw = setup_worlds
                    .get(self.document.skeleton.slots[si].bone_index)
                    .copied()
                    .unwrap_or_default();
                m.vertices.iter().map(|v| sw.transform_point(*v).x).sum::<f32>() / m.vertices.len() as f32
            };
            let cur_x = mean_x(slot_idx);
            let par_x = mean_x(partner_idx);
            let (src_si, dst_si) = if (left_to_right && cur_x <= par_x) || (!left_to_right && cur_x >= par_x) {
                (slot_idx, partner_idx)
            } else {
                (partner_idx, slot_idx)
            };
            let Some(Attachment::Mesh(src_mesh)) = self.document.attachment(src_si).cloned() else {
                return;
            };
            if matches!(
                self.document.attachment(dst_si),
                Some(Attachment::Mesh(m)) if m.parent_mesh.is_some()
            ) {
                let dst_name = &self.document.skeleton.slots[dst_si].name;
                self.status_message = format!("对称目标网格 '{dst_name}' 为链接网格（权重跟随源网格），请先解除链接后再镜像权重");
                return;
            }
            let src_bone = self.document.skeleton.slots[src_si].bone_index;
            let dst_bone = self.document.skeleton.slots[dst_si].bone_index;
            let cross = self
                .document
                .attachment_mut(dst_si)
                .and_then(|a| match a {
                    Attachment::Mesh(dst_mesh) => Some(mirror_weights_between_meshes(
                        &src_mesh,
                        src_bone,
                        dst_mesh,
                        dst_bone,
                        &bones,
                        0.0,
                    )),
                    _ => None,
                })
                .unwrap_or(0);
            if cross > 0 {
                self.document.history.record(before);
                self.document.skeleton.sync_linked_meshes();
                self.refresh_pose();
                let src_name = &self.document.skeleton.slots[src_si].name;
                let dst_name = &self.document.skeleton.slots[dst_si].name;
                self.status_message = format!("已跨网格镜像权重（'{src_name}' → '{dst_name}'）：更新 {cross} 个顶点");
                return;
            }
        }
        let dir = if left_to_right { "左 → 右" } else { "右 → 左" };
        self.status_message = format!("权重镜像 ({dir}) 未找到目标侧对称顶点（请确认网格跨越 X = 0 或存在对称网格）");
    }

    // 缝合当前插槽边界顶点权重到相邻贴合网格的蒙皮权重，消除接缝撕裂
    pub fn weld_selected_mesh_seam_weights(&mut self, slot_idx: usize) {
        let Some(slot_bone) = self.document.skeleton.slots.get(slot_idx).map(|s| s.bone_index) else {
            return;
        };
        let snapshot = self.document.skeleton.clone();
        let sources: Vec<(usize, &seric_core::MeshAttachment)> = snapshot
            .slots
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != slot_idx)
            .filter_map(|(_, s)| match &s.attachment {
                Some(Attachment::Mesh(m)) => Some((s.bone_index, m)),
                _ => None,
            })
            .collect();
        if sources.is_empty() {
            self.status_message = "工程中没有其他网格可供接缝缝合".to_string();
            return;
        }
        self.push_history_snapshot();
        let welded = self
            .document
            .attachment_mut(slot_idx)
            .and_then(|a| match a {
                Attachment::Mesh(m) => Some(weld_seam_weights(m, slot_bone, &sources, &snapshot.bones, 4.0)),
                _ => None,
            })
            .unwrap_or(0);
        self.document.skeleton.sync_linked_meshes();
        self.refresh_pose();
        self.status_message = if welded > 0 {
            format!("已缝合 {welded} 个相邻边界顶点的权重")
        } else {
            "4px 容差内未发现与相邻网格贴合的边界顶点".to_string()
        };
    }
}
