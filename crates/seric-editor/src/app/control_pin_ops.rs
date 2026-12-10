// 自由控制点（操控钉）管理、平滑拉伸变形求值与路径/裁剪/碰撞框/挂点控制点编辑

use super::{EditorMode, SericApp};
use seric_core::{
    Attachment, ControlPin, Vec2, evaluate_control_pins_deformation,
};

impl SericApp {
    // 返回绑定到指定插槽的全部自由控制点索引
    pub fn slot_control_pin_indices(&self, slot_idx: usize) -> Vec<usize> {
        self.document
            .skeleton
            .control_pins
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.slot_index == slot_idx).then_some(i))
            .collect()
    }

    // 计算某控制点在当前姿态与 FFD 变形下的精确世界位置（随网格形变实时贴合表面）
    pub fn control_pin_world_pos(&self, pin_idx: usize) -> Option<Vec2> {
        let pin = self.document.skeleton.control_pins.get(pin_idx)?;
        let slot_idx = pin.slot_index;
        let slot = self.document.skeleton.slots.get(slot_idx)?;
        let bone_world = *self.document.instance.world_transforms.get(slot.bone_index)?;

        if let Some(Attachment::Mesh(mesh)) = self.document.instance.resolve_attachment(&self.document.skeleton, slot_idx)
            && let Some(world_pts) = self.mesh_world_vertices(slot_idx)
            && world_pts.len() == mesh.vertices.len()
            && !mesh.vertices.is_empty()
        {
            // 1. 优先用包含 rest_pos 的网格三角形重心坐标随网格贴合
            if let Some((i0, i1, i2, bary)) = find_rest_tri_bary(&mesh.vertices, &mesh.indices, pin.rest_pos) {
                let p0 = world_pts[i0];
                let p1 = world_pts[i1];
                let p2 = world_pts[i2];
                return Some(Vec2::new(
                    p0.x * bary[0] + p1.x * bary[1] + p2.x * bary[2],
                    p0.y * bary[0] + p1.y * bary[1] + p2.y * bary[2],
                ));
            }
            // 2. 若落在网格边界外，则按最近顶点相对位移跟随
            if let Some((ni, _)) = mesh
                .vertices
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let dx = v.x - pin.rest_pos.x;
                    let dy = v.y - pin.rest_pos.y;
                    (i, dx * dx + dy * dy)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                let rest_w = bone_world.transform_point(mesh.vertices[ni]);
                let cur_w = world_pts[ni];
                let pin_w = bone_world.transform_point(pin.rest_pos);
                return Some(Vec2::new(
                    pin_w.x + (cur_w.x - rest_w.x),
                    pin_w.y + (cur_w.y - rest_w.y),
                ));
            }
        }
        Some(bone_world.transform_point(pin.rest_pos))
    }

    // 在指定网格插槽上新增一个自由控制点（支持世界坐标直接落点）
    pub fn add_control_pin_at_world(&mut self, slot_idx: usize, world_pos: Vec2) -> Option<usize> {
        if slot_idx >= self.document.skeleton.slots.len() {
            return None;
        }
        let bone_idx = self.document.skeleton.slots[slot_idx].bone_index;
        let bone_world = *self.document.instance.world_transforms.get(bone_idx)?;
        let inv = bone_world.inverse()?;

        // 若网格当前处于变形姿态，反算该世界点在静态网格上的贴合局部位置
        let rest_pos = if let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx)
            && let Some(world_pts) = self.mesh_world_vertices(slot_idx)
            && let Some((i0, i1, i2, bary)) = find_rest_tri_bary(&world_pts, &mesh.indices, world_pos)
        {
            let v0 = mesh.vertices[i0];
            let v1 = mesh.vertices[i1];
            let v2 = mesh.vertices[i2];
            Vec2::new(
                v0.x * bary[0] + v1.x * bary[1] + v2.x * bary[2],
                v0.y * bary[0] + v1.y * bary[1] + v2.y * bary[2],
            )
        } else {
            inv.transform_point(world_pos)
        };

        self.push_history_snapshot();
        let n = self.slot_control_pin_indices(slot_idx).len() + 1;
        let name = format!("控制点_{n}");
        self.document.skeleton.control_pins.push(ControlPin {
            name: name.clone(),
            slot_index: slot_idx,
            rest_pos,
            radius: 0.0,
            locked: false,
        });
        let idx = self.document.skeleton.control_pins.len() - 1;
        self.mesh.selected_control_pins = vec![idx];
        self.status_message = format!("已放置 '{name}'（拖动手柄或按 G/R/S 拉伸变形，多放控制点可锚定局部）");
        Some(idx)
    }

    // 删除当前选中的自由控制点
    pub fn delete_selected_control_pins(&mut self) -> bool {
        if self.mesh.selected_control_pins.is_empty() {
            return false;
        }
        let mut to_del: Vec<usize> = self
            .mesh
            .selected_control_pins
            .iter()
            .copied()
            .filter(|&i| i < self.document.skeleton.control_pins.len())
            .collect();
        if to_del.is_empty() {
            return false;
        }
        to_del.sort_unstable();
        to_del.dedup();
        self.push_history_snapshot();
        for &i in to_del.iter().rev() {
            self.document.skeleton.control_pins.remove(i);
        }
        self.mesh.selected_control_pins.clear();
        self.status_message = format!("已删除 {} 个控制点", to_del.len());
        true
    }

    // 切换当前选中控制点的锁定锚定状态
    pub fn toggle_selected_control_pins_lock(&mut self) {
        let valid: Vec<usize> = self
            .mesh
            .selected_control_pins
            .iter()
            .copied()
            .filter(|&i| i < self.document.skeleton.control_pins.len())
            .collect();
        if valid.is_empty() {
            return;
        }
        let any_unlocked = valid
            .iter()
            .any(|&i| !self.document.skeleton.control_pins[i].locked);
        self.push_history_snapshot();
        for i in valid {
            self.document.skeleton.control_pins[i].locked = any_unlocked;
        }
        self.status_message = if any_unlocked {
            "已锁定所选控制点为固定锚点".to_string()
        } else {
            "已解锁所选控制点".to_string()
        };
    }

    // 根据各控制点的世界位移，实时平滑变形网格并在 Setup 下同步更新控制点参考坐标
    #[allow(clippy::too_many_arguments)]
    pub fn apply_control_pin_world_deltas(
        &mut self,
        slot_idx: usize,
        all_pin_indices: &[usize],
        pin_base_world: &[Vec2],
        pin_base_rest: &[Vec2],
        pin_deltas: &[Vec2],
        mesh_base_world: &[Vec2],
        base_local: &[Vec2],
        base_deform: &[Vec2],
    ) {
        let radii: Vec<f32> = all_pin_indices
            .iter()
            .map(|&pi| {
                self.document
                    .skeleton
                    .control_pins
                    .get(pi)
                    .map(|p| p.radius)
                    .unwrap_or(0.0)
            })
            .collect();
        let vert_deltas = evaluate_control_pins_deformation(
            mesh_base_world,
            pin_base_world,
            pin_deltas,
            &radii,
        );
        // Setup 模式下静态网格与控制点参考位同步移动
        if self.view.mode == EditorMode::Setup
            && let Some(slot) = self.document.skeleton.slots.get(slot_idx)
            && let Some(inv) = self
                .document
                .instance
                .world_transforms
                .get(slot.bone_index)
                .and_then(|w| w.inverse())
        {
            for ((&pi, &r0), &dw) in all_pin_indices
                .iter()
                .zip(pin_base_rest.iter())
                .zip(pin_deltas.iter())
            {
                if let Some(pin) = self.document.skeleton.control_pins.get_mut(pi) {
                    let dl = inv.transform_vector(dw);
                    pin.rest_pos = Vec2::new(r0.x + dl.x, r0.y + dl.y);
                }
            }
        }
        self.apply_mesh_world_deltas(slot_idx, &vert_deltas, base_local, base_deform);
    }

    // 获取特殊附件（路径 / 裁剪遮罩 / 碰撞框 / 挂点）当前帧的世界坐标控制点列表（完整含 FFD 变形）
    pub fn special_attachment_world_points(&self, slot_idx: usize) -> Option<Vec<Vec2>> {
        let slot = self.document.skeleton.slots.get(slot_idx)?;
        let bone_world = *self.document.instance.world_transforms.get(slot.bone_index)?;
        let att = self.document.instance.resolve_attachment(&self.document.skeleton, slot_idx)?;
        let deforms = self
            .document
            .instance
            .slot_deforms
            .get(slot_idx)
            .map(Vec::as_slice)
            .unwrap_or_default();
        match att {
            Attachment::Path(p) => Some(
                seric_core::deform::world_vertices(
                    &p.points,
                    &p.weights,
                    deforms,
                    &self.document.instance.world_transforms,
                    bone_world,
                )
                .collect(),
            ),
            Attachment::Clipping(c) => Some(
                seric_core::deform::world_vertices(
                    &c.polygon,
                    &c.weights,
                    deforms,
                    &self.document.instance.world_transforms,
                    bone_world,
                )
                .collect(),
            ),
            Attachment::BoundingBox(b) => Some(
                seric_core::deform::world_vertices(
                    &b.polygon,
                    &b.weights,
                    deforms,
                    &self.document.instance.world_transforms,
                    bone_world,
                )
                .collect(),
            ),
            Attachment::Point(_) => {
                let (wp, wrot) = self
                    .document
                    .instance
                    .evaluate_point_world(&self.document.skeleton, slot_idx)?;
                let rad = wrot.to_radians();
                let tip = Vec2::new(wp.x + rad.cos() * 26.0, wp.y + rad.sin() * 26.0);
                Some(vec![wp, tip])
            }
            Attachment::Particle(ptl) => {
                let ew = ptl.emitter_world(bone_world);
                let wp = Vec2::new(ew.tx, ew.ty);
                let dir_rad = ptl.angle_deg.to_radians();
                let tip = ew.transform_point(Vec2::new(dir_rad.cos() * 34.0, dir_rad.sin() * 34.0));
                let edge_rad = (ptl.angle_deg + ptl.spread_deg.clamp(0.0, 360.0) * 0.5).to_radians();
                let spread_pt = ew.transform_point(Vec2::new(edge_rad.cos() * 42.0, edge_rad.sin() * 42.0));
                let mut pts = vec![wp, tip, spread_pt];
                match ptl.shape {
                    seric_core::ParticleEmitterShape::Point => {}
                    seric_core::ParticleEmitterShape::Circle { radius }
                    | seric_core::ParticleEmitterShape::Ring { radius } => {
                        pts.push(ew.transform_point(Vec2::new(radius.max(8.0), 0.0)));
                    }
                    seric_core::ParticleEmitterShape::Line { half_length } => {
                        pts.push(ew.transform_point(Vec2::new(half_length.max(8.0), 0.0)));
                    }
                    seric_core::ParticleEmitterShape::Box { half_width, half_height } => {
                        pts.push(ew.transform_point(Vec2::new(half_width.max(8.0), half_height.max(8.0))));
                    }
                }
                Some(pts)
            }
            Attachment::Trail(tr) => {
                let pa = bone_world.transform_point(tr.tip_a);
                if tr.dual_edge {
                    let pb = bone_world.transform_point(tr.tip_b);
                    Some(vec![pa, pb])
                } else {
                    Some(vec![pa])
                }
            }
            _ => None,
        }
    }

    // 视口直接拖动路径/裁剪/碰撞框/挂点控制点（Setup 改基础形状，Animate 录 FFD 关键帧）
    pub fn move_special_control_point(&mut self, slot_idx: usize, pt_idx: usize, target_world: Vec2) {
        let Some(slot) = self.document.skeleton.slots.get(slot_idx) else {
            return;
        };
        let slot_bone = slot.bone_index;
        let Some(&bone_world) = self.document.instance.world_transforms.get(slot_bone) else {
            return;
        };
        let Some(inv) = bone_world.inverse() else {
            return;
        };

        // 刀光与丝带拖尾端点手柄：点 0 拖柄端 A，点 1 拖刃尖 B
        if matches!(self.document.attachment(slot_idx), Some(Attachment::Trail(_))) {
            let local = inv.transform_point(target_world);
            if let Some(Attachment::Trail(tr)) = self.document.attachment_mut(slot_idx) {
                match pt_idx {
                    0 => tr.tip_a = local,
                    1 if tr.dual_edge => tr.tip_b = local,
                    _ => {}
                }
            }
            self.tutorial.push_event("trail_modified");
            self.refresh_pose();
            return;
        }

        // 粒子发射器控制柄：点 0 移位，点 1 改发射中心角，点 2 拖扇形张角，点 3 拖发射区尺寸
        if matches!(self.document.attachment(slot_idx), Some(Attachment::Particle(_))) {
            let local = inv.transform_point(target_world);
            let mut should_reset = false;
            if let Some(Attachment::Particle(ptl)) = self.document.attachment_mut(slot_idx) {
                let ew_inv = ptl.emitter_world(bone_world).inverse();
                match pt_idx {
                    0 => {
                        ptl.x = local.x;
                        ptl.y = local.y;
                    }
                    1 => {
                        let dx = local.x - ptl.x;
                        let dy = local.y - ptl.y;
                        if dx * dx + dy * dy > 1e-3 {
                            ptl.angle_deg = dy.atan2(dx).to_degrees() - ptl.rotation;
                        }
                    }
                    2 => {
                        let dx = local.x - ptl.x;
                        let dy = local.y - ptl.y;
                        if dx * dx + dy * dy > 1e-3 {
                            let cur_deg = dy.atan2(dx).to_degrees() - ptl.rotation;
                            let diff = (cur_deg - ptl.angle_deg + 180.0).rem_euclid(360.0) - 180.0;
                            ptl.spread_deg = (diff.abs() * 2.0).clamp(0.0, 360.0);
                        }
                    }
                    3 => {
                        if let Some(ei) = ew_inv {
                            let el = ei.transform_point(target_world);
                            match &mut ptl.shape {
                                seric_core::ParticleEmitterShape::Point => {}
                                seric_core::ParticleEmitterShape::Circle { radius }
                                | seric_core::ParticleEmitterShape::Ring { radius } => {
                                    *radius = el.x.hypot(el.y).clamp(0.0, 600.0);
                                }
                                seric_core::ParticleEmitterShape::Line { half_length } => {
                                    *half_length = el.x.abs().clamp(0.0, 600.0);
                                }
                                seric_core::ParticleEmitterShape::Box { half_width, half_height } => {
                                    *half_width = el.x.abs().clamp(0.0, 600.0);
                                    *half_height = el.y.abs().clamp(0.0, 600.0);
                                }
                            }
                        }
                    }
                    _ => {}
                }
                should_reset = ptl.world_space && ptl.prewarm && !self.document.playing && !self.view.particle_solo_preview;
            }
            self.tutorial.push_event("particle_modified");
            if should_reset {
                self.reset_particle_sim(slot_idx);
            } else {
                self.refresh_pose();
            }
            return;
        }

        // 挂点附件特殊处理：点 0 拖位置，点 1 拖朝向角
        if matches!(self.document.attachment(slot_idx), Some(Attachment::Point(_))) {
            let local = inv.transform_point(target_world);
            if let Some(Attachment::Point(pt)) = self.document.attachment_mut(slot_idx) {
                if pt_idx == 0 {
                    pt.x = local.x;
                    pt.y = local.y;
                } else {
                    let dx = local.x - pt.x;
                    let dy = local.y - pt.y;
                    if dx * dx + dy * dy > 1e-3 {
                        pt.rotation = dy.atan2(dx).to_degrees();
                    }
                }
            }
            self.refresh_pose();
            return;
        }

        // 三次贝塞尔路径默认使用对齐切线联动，保持锚点与双侧手柄协调运动
        if let Some(Attachment::Path(p)) = self.document.attachment(slot_idx)
            && super::path_ops::is_valid_bezier_path(p)
        {
            self.move_bezier_path_point(
                slot_idx,
                pt_idx,
                target_world,
                super::path_ops::PathHandleDragMode::Aligned,
            );
            return;
        }

        match self.view.mode {
            EditorMode::Setup => {
                let local = inv.transform_point(target_world);
                if let Some(att) = self.document.attachment_mut(slot_idx) {
                    let pts_opt = match att {
                        Attachment::Path(p) => Some(&mut p.points),
                        Attachment::Clipping(c) => Some(&mut c.polygon),
                        Attachment::BoundingBox(b) => Some(&mut b.polygon),
                        _ => None,
                    };
                    if let Some(pts) = pts_opt
                        && pt_idx < pts.len()
                    {
                        pts[pt_idx] = local;
                    }
                }
                self.refresh_pose();
            }
            EditorMode::Animate => {
                let Some(world_pts) = self.special_attachment_world_points(slot_idx) else {
                    return;
                };
                if pt_idx >= world_pts.len() {
                    return;
                }
                let dw = Vec2::new(target_world.x - world_pts[pt_idx].x, target_world.y - world_pts[pt_idx].y);
                let d_local = inv.transform_vector(dw);
                let mut offsets = self
                    .document
                    .instance
                    .slot_deforms
                    .get(slot_idx)
                    .cloned()
                    .unwrap_or_default();
                if offsets.len() < world_pts.len() {
                    offsets.resize(world_pts.len(), Vec2::ZERO);
                }
                offsets[pt_idx].x += d_local.x;
                offsets[pt_idx].y += d_local.y;
                self.upsert_mesh_deform_batch(slot_idx, offsets);
            }
        }
    }

    // 在路径/裁剪/碰撞框的指定边上插入新的控制点
    pub fn insert_special_control_point(&mut self, slot_idx: usize, insert_idx: usize, world_pos: Vec2) {
        let Some(slot) = self.document.skeleton.slots.get(slot_idx) else {
            return;
        };
        let Some(inv) = self
            .document
            .instance
            .world_transforms
            .get(slot.bone_index)
            .and_then(|w| w.inverse())
        else {
            return;
        };
        let local = inv.transform_point(world_pos);
        self.push_history_snapshot();
        let mut new_idx = None;
        if let Some(att) = self.document.attachment_mut(slot_idx) {
            let pts_opt = match att {
                Attachment::Path(p) => Some(&mut p.points),
                Attachment::Clipping(c) => Some(&mut c.polygon),
                Attachment::BoundingBox(b) => Some(&mut b.polygon),
                _ => None,
            };
            if let Some(pts) = pts_opt {
                let idx = insert_idx.min(pts.len());
                pts.insert(idx, local);
                new_idx = Some(idx);
            }
        }
        if let Some(ni) = new_idx {
            self.mesh.special_selected_point = Some((slot_idx, ni));
            self.refresh_pose();
            self.status_message = format!("已插入控制点 #{ni}");
        }
    }

    // 删除路径/裁剪/碰撞框中当前选中的控制点（保留最少有效点数）
    pub fn remove_special_control_point(&mut self, slot_idx: usize, pt_idx: usize) -> bool {
        if let Some(Attachment::Path(p)) = self.document.attachment(slot_idx)
            && super::path_ops::is_valid_bezier_path(p)
        {
            return self.remove_bezier_path_knot(slot_idx, pt_idx / 3);
        }
        let min_pts = match self.document.attachment(slot_idx) {
            Some(Attachment::Path(_)) => 2,
            Some(Attachment::Clipping(_) | Attachment::BoundingBox(_)) => 3,
            _ => return false,
        };
        let cur_len = match self.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => p.points.len(),
            Some(Attachment::Clipping(c)) => c.polygon.len(),
            Some(Attachment::BoundingBox(b)) => b.polygon.len(),
            _ => 0,
        };
        if cur_len <= min_pts || pt_idx >= cur_len {
            self.status_message = format!("至少需要保留 {min_pts} 个控制点");
            return false;
        }
        self.push_history_snapshot();
        if let Some(att) = self.document.attachment_mut(slot_idx) {
            match att {
                Attachment::Path(p) => {
                    p.points.remove(pt_idx);
                }
                Attachment::Clipping(c) => {
                    c.polygon.remove(pt_idx);
                }
                Attachment::BoundingBox(b) => {
                    b.polygon.remove(pt_idx);
                }
                _ => {}
            }
        }
        self.mesh.special_selected_point = Some((slot_idx, pt_idx.saturating_sub(1)));
        self.refresh_pose();
        self.status_message = format!("已删除控制点 #{pt_idx}");
        true
    }

    // 为路径/裁剪/碰撞框写入当前时间的 FFD 关键帧（或清零重置）
    pub fn key_special_attachment_deform(&mut self, slot_idx: usize, reset_zero: bool) {
        let count = match self.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => p.points.len(),
            Some(Attachment::Clipping(c)) => c.polygon.len(),
            Some(Attachment::BoundingBox(b)) => b.polygon.len(),
            _ => return,
        };
        if self.view.mode != EditorMode::Animate {
            self.view.mode = EditorMode::Animate;
        }
        if self.ensure_active_animation_for_deform().is_none() {
            return;
        }
        let offsets = if reset_zero {
            vec![Vec2::ZERO; count]
        } else {
            let mut cur = self
                .document
                .instance
                .slot_deforms
                .get(slot_idx)
                .cloned()
                .unwrap_or_default();
            cur.resize(count, Vec2::ZERO);
            cur
        };
        self.push_history_snapshot();
        self.upsert_mesh_deform_batch(slot_idx, offsets);
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        self.status_message = if reset_zero {
            format!("已重置当前帧 ({time:.2}s) 控制点变形")
        } else {
            format!("● 已写入控制点变形关键帧 @ {time:.2}s")
        };
    }
}

fn find_rest_tri_bary(verts: &[Vec2], indices: &[u32], p: Vec2) -> Option<(usize, usize, usize, [f32; 3])> {
    let vlen = verts.len();
    for tri in indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= vlen || i1 >= vlen || i2 >= vlen {
            continue;
        }
        let (a, b, c) = (verts[i0], verts[i1], verts[i2]);
        let v0 = Vec2::new(b.x - a.x, b.y - a.y);
        let v1 = Vec2::new(c.x - a.x, c.y - a.y);
        let v2 = Vec2::new(p.x - a.x, p.y - a.y);
        let denom = v0.x * v1.y - v1.x * v0.y;
        if denom.abs() < 1e-5 {
            continue;
        }
        let inv = 1.0 / denom;
        let w1 = (v2.x * v1.y - v1.x * v2.y) * inv;
        let w2 = (v0.x * v2.y - v2.x * v0.y) * inv;
        let w0 = 1.0 - w1 - w2;
        if w0 >= -1e-3 && w1 >= -1e-3 && w2 >= -1e-3 {
            let s = (w0.max(0.0) + w1.max(0.0) + w2.max(0.0)).max(1e-6);
            return Some((i0, i1, i2, [w0.max(0.0) / s, w1.max(0.0) / s, w2.max(0.0) / s]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_pins_deform_mesh_in_animate_and_path_handle_drags() {
        let mut app = SericApp::new();
        let slot_idx = app
            .document
            .skeleton
            .slots
            .iter()
            .position(|s| matches!(s.attachment, Some(Attachment::Region(_) | Attachment::Mesh(_))))
            .unwrap();
        assert!(app.ensure_slot_mesh_for_edit(slot_idx, 3, 3));
        let wpts = app.mesh_world_vertices(slot_idx).unwrap();
        let p0 = app.add_control_pin_at_world(slot_idx, wpts[0]).unwrap();
        let p1 = app.add_control_pin_at_world(slot_idx, *wpts.last().unwrap()).unwrap();
        assert_eq!(app.slot_control_pin_indices(slot_idx), vec![p0, p1]);

        // 动画模式下锚定 p0、拉动 p1 应录制 FFD 关键帧并改变网格世界坐标
        app.seek_to_time(0.45);
        let all = vec![p0, p1];
        let base_w = vec![
            app.control_pin_world_pos(p0).unwrap(),
            app.control_pin_world_pos(p1).unwrap(),
        ];
        let base_r = vec![
            app.document.skeleton.control_pins[p0].rest_pos,
            app.document.skeleton.control_pins[p1].rest_pos,
        ];
        let mesh_w = app.mesh_world_vertices(slot_idx).unwrap();
        let (base_l, base_d) = app.capture_mesh_deform_baseline(slot_idx).unwrap();
        app.apply_control_pin_world_deltas(
            slot_idx,
            &all,
            &base_w,
            &base_r,
            &[Vec2::ZERO, Vec2::new(22.0, 18.0)],
            &mesh_w,
            &base_l,
            &base_d,
        );
        let after_w = app.mesh_world_vertices(slot_idx).unwrap();
        let shift_end = (after_w.last().unwrap().x - mesh_w.last().unwrap().x).abs();
        assert!(shift_end > 8.0, "控制点拖动应明显拉伸末端顶点，实际 {shift_end}");

        // 路径附件控制点在动画模式下拖动应直接写入 FFD 并更新世界控制点
        app.add_path_slot_to_selected_bone();
        let path_slot = app.selection.selected_slot.unwrap();
        let before_path = app.special_attachment_world_points(path_slot).unwrap();
        let target = Vec2::new(before_path[1].x + 25.0, before_path[1].y - 15.0);
        app.move_special_control_point(path_slot, 1, target);
        let after_path = app.special_attachment_world_points(path_slot).unwrap();
        assert!((after_path[1].x - target.x).abs() < 1.0);
        assert!((after_path[1].y - target.y).abs() < 1.0);
    }
}
