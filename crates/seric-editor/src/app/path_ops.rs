//三次贝塞尔路径附件的几何采样、折线/贝塞尔互转、切线联动拖拽与 De Casteljau 细分插点。
use super::{EditorMode, SericApp};
use seric_core::{Attachment, PathAttachment, Vec2};

//手柄拖拽联动模式：对齐保长（默认）、镜像等长（Shift）、自由折角（Alt）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathHandleDragMode {
    Aligned,
    Symmetric,
    Broken,
}

//评估标准三次贝塞尔曲线在参数 t ∈ [0, 1] 处的坐标。
pub fn eval_cubic_bezier(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let u = 1.0 - t;
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;
    Vec2::new(
        uuu * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + ttt * p3.x,
        uuu * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + ttt * p3.y,
    )
}

//判断路径附件是否符合每 3 点 [入柄, 锚点, 出柄] 的有效三次贝塞尔结构。
pub fn is_valid_bezier_path(path: &PathAttachment) -> bool {
    path.is_bezier && path.points.len() >= 6 && path.points.len() % 3 == 0
}

//根据锚点列自动生成平滑的三次贝塞尔 [入柄, 锚点, 出柄] 点列。
pub fn anchors_to_bezier_points(anchors: &[Vec2], closed: bool) -> Vec<Vec2> {
    let n = anchors.len();
    if n < 2 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n * 3);
    for i in 0..n {
        let cur = anchors[i];
        let (in_pt, out_pt) = if closed {
            let prev = anchors[(i + n - 1) % n];
            let next = anchors[(i + 1) % n];
            let t = Vec2::new((next.x - prev.x) / 6.0, (next.y - prev.y) / 6.0);
            (Vec2::new(cur.x - t.x, cur.y - t.y), Vec2::new(cur.x + t.x, cur.y + t.y))
        } else if i == 0 {
            let next = anchors[1];
            let t = Vec2::new((next.x - cur.x) / 3.0, (next.y - cur.y) / 3.0);
            (Vec2::new(cur.x - t.x, cur.y - t.y), Vec2::new(cur.x + t.x, cur.y + t.y))
        } else if i + 1 == n {
            let prev = anchors[n - 2];
            let t = Vec2::new((cur.x - prev.x) / 3.0, (cur.y - prev.y) / 3.0);
            (Vec2::new(cur.x - t.x, cur.y - t.y), Vec2::new(cur.x + t.x, cur.y + t.y))
        } else {
            let prev = anchors[i - 1];
            let next = anchors[i + 1];
            let t = Vec2::new((next.x - prev.x) / 6.0, (next.y - prev.y) / 6.0);
            (Vec2::new(cur.x - t.x, cur.y - t.y), Vec2::new(cur.x + t.x, cur.y + t.y))
        };
        out.push(in_pt);
        out.push(cur);
        out.push(out_pt);
    }
    out
}

//清理该插槽下长度已不匹配的 FFD 变形轨，避免增删路径节点后偏移越界。
fn prune_mismatched_slot_deforms(app: &mut SericApp, slot_idx: usize, expected_len: usize) {
    for anim in &mut app.document.skeleton.animations {
        for dt in &mut anim.deform_tracks {
            if dt.slot_index == slot_idx {
                for key in &mut dt.keys {
                    if key.offsets.len() != expected_len {
                        key.offsets.resize(expected_len, Vec2::ZERO);
                    }
                }
            }
        }
    }
}

//根据拖拽后的手柄新坐标与联动模式，计算对侧手柄的新坐标。
fn compute_opposite_handle(
    anchor: Vec2,
    new_handle: Vec2,
    old_opposite: Vec2,
    mode: PathHandleDragMode,
) -> Vec2 {
    if mode == PathHandleDragMode::Broken {
        return old_opposite;
    }
    let dx = new_handle.x - anchor.x;
    let dy = new_handle.y - anchor.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        return old_opposite;
    }
    if mode == PathHandleDragMode::Symmetric {
        return Vec2::new(anchor.x - dx, anchor.y - dy);
    }
    let opp_dx = old_opposite.x - anchor.x;
    let opp_dy = old_opposite.y - anchor.y;
    let opp_len = (opp_dx * opp_dx + opp_dy * opp_dy).sqrt();
    let target_len = if opp_len < 1.0 { len } else { opp_len };
    Vec2::new(
        anchor.x - (dx / len) * target_len,
        anchor.y - (dy / len) * target_len,
    )
}

impl SericApp {
    //在折线路径与三次贝塞尔曲线路径之间互转，同步迁移控制点权重。
    pub fn set_path_bezier_mode(&mut self, slot_idx: usize, enable_bezier: bool) {
        let Some(Attachment::Path(cur)) = self.document.attachment(slot_idx) else {
            return;
        };
        if cur.is_bezier == enable_bezier {
            return;
        }
        self.push_history_snapshot();
        let mut new_len = 0usize;
        if let Some(Attachment::Path(path)) = self.document.attachment_mut(slot_idx) {
            if enable_bezier {
                let anchors = if path.points.len() >= 2 {
                    path.points.clone()
                } else {
                    vec![Vec2::new(-80.0, 0.0), Vec2::new(80.0, 0.0)]
                };
                let old_weights = std::mem::take(&mut path.weights);
                path.points = anchors_to_bezier_points(&anchors, path.closed);
                if !old_weights.is_empty() {
                    let mut mapped = Vec::with_capacity(path.points.len());
                    for i in 0..anchors.len() {
                        let w = old_weights.get(i).cloned().unwrap_or_default();
                        mapped.push(w.clone());
                        mapped.push(w.clone());
                        mapped.push(w);
                    }
                    path.weights = mapped;
                }
                path.is_bezier = true;
            } else {
                if path.points.len() >= 6 && path.points.len() % 3 == 0 {
                    let knots = path.points.len() / 3;
                    let old_weights = std::mem::take(&mut path.weights);
                    path.points = (0..knots).map(|k| path.points[k * 3 + 1]).collect();
                    if !old_weights.is_empty() {
                        path.weights = (0..knots)
                            .map(|k| old_weights.get(k * 3 + 1).cloned().unwrap_or_default())
                            .collect();
                    }
                }
                path.is_bezier = false;
            }
            new_len = path.points.len();
        }
        prune_mismatched_slot_deforms(self, slot_idx, new_len);
        self.mesh.special_selected_point = None;
        self.refresh_pose();
        self.status_message = if enable_bezier {
            "已转换为三次贝塞尔曲线路径".to_string()
        } else {
            "已转换为折线路径".to_string()
        };
    }

    //按当前锚点自动重算平滑切线手柄。
    pub fn smooth_path_bezier_handles(&mut self, slot_idx: usize) {
        let Some(Attachment::Path(path)) = self.document.attachment(slot_idx) else {
            return;
        };
        if !is_valid_bezier_path(path) {
            return;
        }
        self.push_history_snapshot();
        if let Some(Attachment::Path(path)) = self.document.attachment_mut(slot_idx) {
            let knots = path.points.len() / 3;
            let anchors: Vec<Vec2> = (0..knots).map(|k| path.points[k * 3 + 1]).collect();
            path.points = anchors_to_bezier_points(&anchors, path.closed);
        }
        self.refresh_pose();
        self.status_message = "已自动平滑路径贝塞尔切线".to_string();
    }

    //联动拖动三次贝塞尔路径的锚点或入/出切线手柄（Setup 改原路径，Animate 录 FFD 关键帧）。
    pub fn move_bezier_path_point(
        &mut self,
        slot_idx: usize,
        pt_idx: usize,
        target_world: Vec2,
        mode: PathHandleDragMode,
    ) {
        let Some(slot) = self.document.skeleton.slots.get(slot_idx) else {
            return;
        };
        let Some(&bone_world) = self.document.instance.world_transforms.get(slot.bone_index) else {
            return;
        };
        let Some(inv) = bone_world.inverse() else {
            return;
        };
        let Some(world_pts) = self.special_attachment_world_points(slot_idx) else {
            return;
        };
        if pt_idx >= world_pts.len() || world_pts.len() < 6 || world_pts.len() % 3 != 0 {
            return;
        }

        let knot = pt_idx / 3;
        let sub = pt_idx % 3;
        let in_i = knot * 3;
        let anchor_i = knot * 3 + 1;
        let out_i = knot * 3 + 2;

        //在世界空间求各联动点增量，再换算到插槽骨骼局部空间。
        let mut world_deltas: Vec<(usize, Vec2)> = Vec::with_capacity(3);
        if sub == 1 {
            let d = Vec2::new(target_world.x - world_pts[anchor_i].x, target_world.y - world_pts[anchor_i].y);
            world_deltas.push((in_i, d));
            world_deltas.push((anchor_i, d));
            world_deltas.push((out_i, d));
        } else {
            let opp_i = if sub == 0 { out_i } else { in_i };
            let anchor_w = world_pts[anchor_i];
            let new_opp = compute_opposite_handle(anchor_w, target_world, world_pts[opp_i], mode);
            world_deltas.push((
                pt_idx,
                Vec2::new(target_world.x - world_pts[pt_idx].x, target_world.y - world_pts[pt_idx].y),
            ));
            if mode != PathHandleDragMode::Broken {
                world_deltas.push((
                    opp_i,
                    Vec2::new(new_opp.x - world_pts[opp_i].x, new_opp.y - world_pts[opp_i].y),
                ));
            }
        }

        match self.view.mode {
            EditorMode::Setup => {
                if let Some(Attachment::Path(path)) = self.document.attachment_mut(slot_idx) {
                    for (idx, dw) in world_deltas {
                        let dl = inv.transform_vector(dw);
                        if let Some(pt) = path.points.get_mut(idx) {
                            pt.x += dl.x;
                            pt.y += dl.y;
                        }
                    }
                }
                self.refresh_pose();
            }
            EditorMode::Animate => {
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
                for (idx, dw) in world_deltas {
                    let dl = inv.transform_vector(dw);
                    offsets[idx].x += dl.x;
                    offsets[idx].y += dl.y;
                }
                self.upsert_mesh_deform_batch(slot_idx, offsets);
            }
        }
    }

    //在贝塞尔路径指定曲线段上按 De Casteljau 细分插入节点（保持原曲率不变），或追加到路径末尾。
    pub fn insert_bezier_path_knot(
        &mut self,
        slot_idx: usize,
        segment_split: Option<(usize, f32)>,
        world_pos: Vec2,
    ) {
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

        let mut selected_anchor = None;
        let mut new_len = 0usize;
        if let Some(Attachment::Path(path)) = self.document.attachment_mut(slot_idx)
            && is_valid_bezier_path(path)
        {
            let knots = path.points.len() / 3;
            let seg_count = if path.closed { knots } else { knots - 1 };
            let lerp = |a: Vec2, b: Vec2, t: f32| Vec2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);

            if let Some((seg_k, raw_t)) = segment_split
                && seg_k < seg_count
            {
                let t = raw_t.clamp(0.05, 0.95);
                let next_k = (seg_k + 1) % knots;
                let p0 = path.points[seg_k * 3 + 1];
                let p1 = path.points[seg_k * 3 + 2];
                let p2 = path.points[next_k * 3];
                let p3 = path.points[next_k * 3 + 1];

                let q0 = lerp(p0, p1, t);
                let q1 = lerp(p1, p2, t);
                let q2 = lerp(p2, p3, t);
                let r0 = lerp(q0, q1, t);
                let r1 = lerp(q1, q2, t);
                let s = lerp(r0, r1, t);

                path.points[seg_k * 3 + 2] = q0;
                path.points[next_k * 3] = q2;
                let insert_at = (seg_k + 1) * 3;
                path.points.splice(insert_at..insert_at, [r0, s, r1]);
                if !path.weights.is_empty() {
                    let w = path.weights.get(seg_k * 3 + 1).cloned().unwrap_or_default();
                    path.weights.splice(insert_at..insert_at, [w.clone(), w.clone(), w]);
                }
                selected_anchor = Some(insert_at + 1);
            } else {
                let prev_a = path.points[(knots - 1) * 3 + 1];
                let t = Vec2::new((local.x - prev_a.x) / 3.0, (local.y - prev_a.y) / 3.0);
                path.points[(knots - 1) * 3 + 2] = Vec2::new(prev_a.x + t.x, prev_a.y + t.y);
                let base = path.points.len();
                path.points.extend_from_slice(&[
                    Vec2::new(local.x - t.x, local.y - t.y),
                    local,
                    Vec2::new(local.x + t.x, local.y + t.y),
                ]);
                if !path.weights.is_empty() {
                    let w = path.weights.last().cloned().unwrap_or_default();
                    path.weights.extend([w.clone(), w.clone(), w]);
                }
                selected_anchor = Some(base + 1);
            }
            new_len = path.points.len();
        }

        if let Some(ai) = selected_anchor {
            prune_mismatched_slot_deforms(self, slot_idx, new_len);
            self.mesh.special_selected_point = Some((slot_idx, ai));
            self.refresh_pose();
            self.status_message = format!("已插入贝塞尔路径节点 K{}", ai / 3);
        }
    }

    //删除三次贝塞尔路径的整组节点 [入柄, 锚点, 出柄]，至少保留 2 个锚点。
    pub fn remove_bezier_path_knot(&mut self, slot_idx: usize, knot_idx: usize) -> bool {
        let Some(Attachment::Path(path)) = self.document.attachment(slot_idx) else {
            return false;
        };
        if !is_valid_bezier_path(path) {
            return false;
        }
        let knots = path.points.len() / 3;
        if knots <= 2 || knot_idx >= knots {
            self.status_message = "贝塞尔路径至少需要保留 2 个锚点".to_string();
            return false;
        }
        self.push_history_snapshot();
        let mut new_len = 0usize;
        if let Some(Attachment::Path(path)) = self.document.attachment_mut(slot_idx) {
            let start = knot_idx * 3;
            path.points.drain(start..start + 3);
            if path.weights.len() >= start + 3 {
                path.weights.drain(start..start + 3);
            }
            new_len = path.points.len();
        }
        prune_mismatched_slot_deforms(self, slot_idx, new_len);
        let next_k = knot_idx.saturating_sub(1);
        self.mesh.special_selected_point = Some((slot_idx, next_k * 3 + 1));
        self.refresh_pose();
        self.status_message = format!("已删除贝塞尔路径节点 K{knot_idx}");
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: Vec2, b: Vec2, eps: f32) -> bool {
        (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps
    }

    #[test]
    fn bezier_path_creation_conversion_and_handle_coupling() {
        let mut app = SericApp::new();
        app.switch_editor_mode(EditorMode::Setup);
        app.add_path_slot_to_selected_bone();
        let slot_idx = app.selection.selected_slot.unwrap();
        let init_pts = match app.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => {
                assert!(is_valid_bezier_path(p));
                assert_eq!(p.points.len(), 9);
                p.points.clone()
            }
            _ => panic!("应创建三次贝塞尔路径附件"),
        };

        // 拖动中间锚点 K1（索引 4）时，入柄 3、锚点 4 与出柄 5 同步平移
        let wpts = app.special_attachment_world_points(slot_idx).unwrap();
        let target_a1 = Vec2::new(wpts[4].x + 24.0, wpts[4].y - 16.0);
        app.move_bezier_path_point(slot_idx, 4, target_a1, PathHandleDragMode::Aligned);
        let after_anchor = app.special_attachment_world_points(slot_idx).unwrap();
        assert!(approx(after_anchor[3], Vec2::new(wpts[3].x + 24.0, wpts[3].y - 16.0), 1e-2));
        assert!(approx(after_anchor[4], target_a1, 1e-2));
        assert!(approx(after_anchor[5], Vec2::new(wpts[5].x + 24.0, wpts[5].y - 16.0), 1e-2));

        // 拖动出柄 5（Aligned 模式保持对侧入柄 3 原臂长且共线反向）
        let old_in_len = {
            let dx = after_anchor[3].x - after_anchor[4].x;
            let dy = after_anchor[3].y - after_anchor[4].y;
            (dx * dx + dy * dy).sqrt()
        };
        let new_out = Vec2::new(after_anchor[4].x + 60.0, after_anchor[4].y + 80.0);
        app.move_bezier_path_point(slot_idx, 5, new_out, PathHandleDragMode::Aligned);
        let after_aligned = app.special_attachment_world_points(slot_idx).unwrap();
        let in_vec = Vec2::new(after_aligned[3].x - after_aligned[4].x, after_aligned[3].y - after_aligned[4].y);
        let new_in_len = (in_vec.x * in_vec.x + in_vec.y * in_vec.y).sqrt();
        assert!((new_in_len - old_in_len).abs() < 1e-2);
        assert!(approx(in_vec, Vec2::new(-0.6 * old_in_len, -0.8 * old_in_len), 1e-2));

        // Symmetric 模式使对侧入柄与出柄完全镜像等长
        let sym_out = Vec2::new(after_aligned[4].x + 40.0, after_aligned[4].y - 30.0);
        app.move_bezier_path_point(slot_idx, 5, sym_out, PathHandleDragMode::Symmetric);
        let after_sym = app.special_attachment_world_points(slot_idx).unwrap();
        assert!(approx(after_sym[3], Vec2::new(after_sym[4].x - 40.0, after_sym[4].y + 30.0), 1e-2));

        // Broken 模式只移动当前手柄，对侧保持不动
        let broken_out = Vec2::new(after_sym[4].x + 15.0, after_sym[4].y + 50.0);
        app.move_bezier_path_point(slot_idx, 5, broken_out, PathHandleDragMode::Broken);
        let after_broken = app.special_attachment_world_points(slot_idx).unwrap();
        assert!(approx(after_broken[3], after_sym[3], 1e-2));
        assert!(approx(after_broken[5], broken_out, 1e-2));

        // 贝塞尔 <-> 折线互转保留所有锚点
        let anchors_before: Vec<Vec2> = match app.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => (0..3).map(|k| p.points[k * 3 + 1]).collect(),
            _ => unreachable!(),
        };
        assert_ne!(anchors_before[1], init_pts[4]);
        app.set_path_bezier_mode(slot_idx, false);
        match app.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => {
                assert!(!p.is_bezier);
                assert_eq!(p.points, anchors_before);
            }
            _ => panic!("应转换为折线路径"),
        }
        app.set_path_bezier_mode(slot_idx, true);
        match app.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => {
                assert!(is_valid_bezier_path(p));
                assert_eq!(p.points.len(), 9);
                for (k, &a) in anchors_before.iter().enumerate() {
                    assert!(approx(p.points[k * 3 + 1], a, 1e-3));
                }
            }
            _ => panic!("应还原为三次贝塞尔路径"),
        }
    }

    #[test]
    fn bezier_path_de_casteljau_split_and_remove_knot() {
        let mut app = SericApp::new();
        app.switch_editor_mode(EditorMode::Setup);
        app.add_path_slot_to_selected_bone();
        let slot_idx = app.selection.selected_slot.unwrap();
        let (p0, p1, p2, p3) = match app.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => (p.points[1], p.points[2], p.points[3], p.points[4]),
            _ => unreachable!(),
        };
        let expected_mid = eval_cubic_bezier(p0, p1, p2, p3, 0.5);
        let expected_q1 = eval_cubic_bezier(p0, p1, p2, p3, 0.25);
        let expected_q3 = eval_cubic_bezier(p0, p1, p2, p3, 0.75);

        app.insert_bezier_path_knot(slot_idx, Some((0, 0.5)), Vec2::ZERO);
        match app.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => {
                assert_eq!(p.points.len(), 12);
                assert!(approx(p.points[4], expected_mid, 1e-3));
                let left_mid = eval_cubic_bezier(p.points[1], p.points[2], p.points[3], p.points[4], 0.5);
                let right_mid = eval_cubic_bezier(p.points[4], p.points[5], p.points[6], p.points[7], 0.5);
                assert!(approx(left_mid, expected_q1, 1e-3));
                assert!(approx(right_mid, expected_q3, 1e-3));
            }
            _ => panic!("细分后应保持三次贝塞尔路径"),
        }

        assert!(app.remove_bezier_path_knot(slot_idx, 1));
        match app.document.attachment(slot_idx) {
            Some(Attachment::Path(p)) => assert_eq!(p.points.len(), 9),
            _ => unreachable!(),
        }
    }
}
