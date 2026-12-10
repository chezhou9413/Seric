// 钢笔描边构网、钢笔折线细分、软选权重、晶格控制笼与批量 FFD 变形帧写入

use super::{EditorMode, MeshEditTool, SericApp};
use seric_core::{
    Attachment, ContourUvSource, DeformTrack, KeyframeDeform, LatticeCage, MeshAttachment, Vec2,
    build_mesh_from_contour, fit_mesh_uv_affine, region_to_mesh, slice_mesh_along_polyline,
    sync_vertex_weights_after_move,
};

impl SericApp {
    // 清理钢笔描边、切线与晶格临时缓存（切换模式、撤销或切帧时调用）
    pub fn clear_mesh_interactive_drafts(&mut self) {
        self.mesh.pen_trace_contour.clear();
        self.mesh.pen_trace_interior.clear();
        self.mesh.pen_trace_slot = None;
        self.mesh.pen_cut_points.clear();
        self.mesh.pen_cut_dragging = false;
        self.mesh.vertex_drag_targets.clear();
        self.mesh.vertex_drag_base_local = Default::default();
        self.mesh.vertex_drag_base_deform = Default::default();
        self.mesh.vertex_drag_start_world = None;
        self.mesh.lattice = None;
        self.mesh.lattice_selected.clear();
        self.mesh.lattice_box_start = None;
        self.mesh.lattice_drag_base_points.clear();
        self.mesh.lattice_drag_base_local = Default::default();
        self.mesh.lattice_drag_base_deform = Default::default();
        self.mesh.lattice_drag_start_world = None;
        self.mesh.pin_box_start = None;
        self.mesh.pin_drag_start_world = None;
        self.mesh.pin_drag_all_indices.clear();
        self.mesh.pin_drag_base_world.clear();
        self.mesh.pin_drag_base_rest.clear();
        self.mesh.pin_drag_mesh_world = Default::default();
        self.mesh.pin_drag_base_local = Default::default();
        self.mesh.pin_drag_base_deform = Default::default();
        self.mesh.drag_base_uv_affine = None;
        self.mesh.special_dragging = false;
    }

    // 仅重置晶格缓存，下次绘制或操作时按最新顶点位置重新贴合
    pub fn invalidate_mesh_lattice(&mut self) {
        self.mesh.lattice = None;
        self.mesh.lattice_selected.clear();
        self.mesh.lattice_box_start = None;
    }

    // 计算当前插槽网格各顶点的精确世界坐标（含权重蒙皮与 FFD 变形）
    pub fn mesh_world_vertices(&self, slot_idx: usize) -> Option<Vec<Vec2>> {
        let slot = self.document.skeleton.slots.get(slot_idx)?;
        let bone_world = *self.document.instance.world_transforms.get(slot.bone_index)?;
        let Attachment::Mesh(mesh) = self.document.instance.resolve_attachment(&self.document.skeleton, slot_idx)? else {
            return None;
        };
        let deforms = self.document.instance.mesh_deforms(mesh, slot_idx);
        Some(
            seric_core::deform::world_vertices(
                &mesh.vertices,
                &mesh.weights,
                deforms,
                &self.document.instance.world_transforms,
                bone_world,
            )
            .collect(),
        )
    }

    // 计算某顶点在当前姿态下 FFD 公共偏移到世界位移的 2×2 雅可比逆映射，确保蒙皮旋转后拖点依然跟手
    pub fn world_delta_to_deform_delta(
        &self,
        mesh: &MeshAttachment,
        slot_bone: usize,
        vi: usize,
        world_delta: Vec2,
    ) -> Vec2 {
        let transforms = &self.document.instance.world_transforms;
        let influences = mesh.weights.get(vi).map(Vec::as_slice).unwrap_or_default();
        let (a, b, c, d) = if influences.is_empty() {
            let bw = transforms.get(slot_bone).copied().unwrap_or(seric_core::Affine2D::IDENTITY);
            (bw.a, bw.b, bw.c, bw.d)
        } else {
            let (mut sa, mut sb, mut sc, mut sd) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            for w in influences {
                if let Some(bw) = transforms.get(w.bone_index) {
                    sa += bw.a * w.weight;
                    sb += bw.b * w.weight;
                    sc += bw.c * w.weight;
                    sd += bw.d * w.weight;
                }
            }
            (sa, sb, sc, sd)
        };
        let det = a * d - b * c;
        if det.abs() < 1e-6 {
            return world_delta;
        }
        let inv = 1.0 / det;
        Vec2::new(
            (d * world_delta.x - b * world_delta.y) * inv,
            (-c * world_delta.x + a * world_delta.y) * inv,
        )
    }

    // 捕获网格在拖拽/晶格变形前的基线状态（静态局部坐标 + 当前动画变形偏移）
    pub fn capture_mesh_deform_baseline(
        &self,
        slot_idx: usize,
    ) -> Option<(Vec<Vec2>, Vec<Vec2>)> {
        let Attachment::Mesh(mesh) = self.document.attachment(slot_idx)? else {
            return None;
        };
        let base_local = mesh.vertices.clone();
        let mut base_deform = self
            .document
            .instance
            .slot_deforms
            .get(slot_idx)
            .cloned()
            .unwrap_or_default();
        if base_deform.len() < mesh.vertices.len() {
            base_deform.resize(mesh.vertices.len(), Vec2::ZERO);
        }
        Some((base_local, base_deform))
    }

    // 计算软选影响列表：(vert_idx, weight, initial_world)，选中点权重 1.0，半径内邻近点平滑衰减
    pub fn collect_soft_selection_targets(
        &self,
        slot_idx: usize,
        selected: &[usize],
    ) -> Vec<(usize, f32, Vec2)> {
        let Some(world_pts) = self.mesh_world_vertices(slot_idx) else {
            return Vec::new();
        };
        if !self.mesh.soft_select {
            return selected
                .iter()
                .filter_map(|&vi| world_pts.get(vi).map(|&wp| (vi, 1.0, wp)))
                .collect();
        }
        let radius_world = (self.mesh.soft_select_radius / self.view.zoom.max(0.05)).max(4.0);
        let radius_sq = radius_world * radius_world;
        let mut selected_mask = vec![false; world_pts.len()];
        let mut sel_pts = Vec::with_capacity(selected.len());
        for &vi in selected {
            if vi < world_pts.len() && !selected_mask[vi] {
                selected_mask[vi] = true;
                sel_pts.push(world_pts[vi]);
            }
        }
        //按 X 排序后只需测量影响半径内的候选点，选中点可直接返回满权重。
        sel_pts.sort_unstable_by(|a, b| a.x.total_cmp(&b.x));
        let mut out = Vec::with_capacity(sel_pts.len());
        for (vi, &wp) in world_pts.iter().enumerate() {
            if selected_mask[vi] {
                out.push((vi, 1.0, wp));
                continue;
            }
            let left = sel_pts.partition_point(|p| p.x < wp.x - radius_world);
            let mut min_sq = radius_sq;
            for sp in sel_pts[left..].iter().take_while(|p| p.x <= wp.x + radius_world) {
                let dx = wp.x - sp.x;
                let dy = wp.y - sp.y;
                min_sq = min_sq.min(dx * dx + dy * dy);
            }
            if min_sq < radius_sq {
                let t = (min_sq.sqrt() / radius_world).clamp(0.0, 1.0);
                // 平滑二次衰减：(1 - t^2)^2，边缘零斜率无折痕
                let k = 1.0 - t * t;
                let w = k * k;
                if w > 1e-3 {
                    out.push((vi, w, wp));
                }
            }
        }
        out
    }

    // 批量将目标世界位移应用到指定网格（自动区分装配静态改形与动画 FFD 变形帧，单次刷新）
    pub fn apply_mesh_world_deltas(
        &mut self,
        slot_idx: usize,
        world_deltas: &[(usize, Vec2)],
        base_local: &[Vec2],
        base_deform: &[Vec2],
    ) {
        if world_deltas.is_empty() || slot_idx >= self.document.skeleton.slots.len() {
            return;
        }
        let slot_bone = self.document.skeleton.slots[slot_idx].bone_index;
        match self.view.mode {
            EditorMode::Setup => {
                let Some(&bone_world) = self.document.instance.world_transforms.get(slot_bone) else {
                    return;
                };
                let Some(inv) = bone_world.inverse() else {
                    return;
                };
                let setup_worlds = self.compute_setup_worlds();
                // 图像编辑模式下始终按原图平面仿射同步外延 UV，不裁剪到 [0,1]，保证修边与扩补均不拉伸原图
                if self.mesh.drag_base_uv_affine.is_none()
                    && let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx)
                {
                    self.mesh.drag_base_uv_affine = fit_mesh_uv_affine(mesh);
                }
                let uv_affine = self.mesh.drag_base_uv_affine;
                if let Some(Attachment::Mesh(mesh)) = self.document.attachment_mut(slot_idx) {
                    for &(vi, dw) in world_deltas {
                        if let Some(&p0) = base_local.get(vi)
                            && vi < mesh.vertices.len()
                        {
                            let dl = inv.transform_vector(dw);
                            let new_pos = Vec2::new(p0.x + dl.x, p0.y + dl.y);
                            mesh.vertices[vi] = new_pos;
                            if let Some((au, av)) = uv_affine
                                && vi < mesh.uvs.len()
                            {
                                mesh.uvs[vi] = Vec2::new(
                                    au[0] * new_pos.x + au[1] * new_pos.y + au[2],
                                    av[0] * new_pos.x + av[1] * new_pos.y + av[2],
                                );
                            }
                            if !mesh.weights.is_empty() {
                                sync_vertex_weights_after_move(mesh, vi, slot_bone, &setup_worlds);
                            }
                        }
                    }
                }
                self.refresh_pose();
            }
            EditorMode::Animate => {
                if self.ensure_active_animation_for_deform().is_none() {
                    return;
                }
                let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx) else {
                    return;
                };
                let vlen = mesh.vertices.len();
                let mut offsets = base_deform.to_vec();
                if offsets.len() < vlen {
                    offsets.resize(vlen, Vec2::ZERO);
                }
                for &(vi, dw) in world_deltas {
                    if vi < vlen {
                        let d_off = self.world_delta_to_deform_delta(mesh, slot_bone, vi, dw);
                        offsets[vi] = Vec2::new(offsets[vi].x + d_off.x, offsets[vi].y + d_off.y);
                    }
                }
                self.upsert_mesh_deform_batch(slot_idx, offsets);
            }
        }
    }

    // 确保动画变形时已有激活的动画片段（若未选中则自动选中首个动画）
    pub fn ensure_active_animation_for_deform(&mut self) -> Option<usize> {
        if let Some(idx) = self.document.instance.current_animation
            && idx < self.document.skeleton.animations.len()
        {
            return Some(idx);
        }
        if !self.document.skeleton.animations.is_empty() {
            self.document
                .instance
                .set_animation(&self.document.skeleton, Some(0), true);
            return Some(0);
        }
        None
    }

    // 在当前播放时间批量写入整张网格的 FFD 变形关键帧（单次刷新姿态）
    pub fn upsert_mesh_deform_batch(&mut self, slot_idx: usize, offsets: Vec<Vec2>) {
        let Some(anim_idx) = self.ensure_active_animation_for_deform() else {
            return;
        };
        let Some(location) = self.document.attachment_location(slot_idx) else {
            return;
        };
        let active_name = Some(location.get(&self.document.skeleton).name().to_owned());
        let skin = location.skin_name(&self.document.skeleton).to_owned();
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        let curve = self.document.active_curve;
        let anim = &mut self.document.skeleton.animations[anim_idx];
        let track = match anim.deform_tracks.iter_mut().find(|t| {
            t.slot_index == slot_idx
                && t.attachment_name == active_name
                && t.skin_name.as_ref().is_none_or(|s| s == &skin)
        }) {
            Some(t) => t,
            None => {
                anim.deform_tracks.push(DeformTrack {
                    slot_index: slot_idx,
                    attachment_name: active_name,
                    skin_name: Some(skin),
                    keys: Vec::new(),
                });
                anim.deform_tracks.last_mut().unwrap()
            }
        };
        if let Some(existing) = track.keys.iter_mut().find(|k| (k.time - time).abs() < 0.015) {
            existing.offsets = offsets;
            existing.curve = curve;
        } else {
            track.keys.push(KeyframeDeform { time, offsets, curve });
            track.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.tutorial.push_event("deform_key_created");
        self.refresh_pose();
    }

    // 显式在当前时间点为指定网格打下 FFD 变形关键帧（含零变形锚定帧，便于做起止缓动）
    pub fn key_current_mesh_deform(&mut self, slot_idx: usize) {
        let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx) else {
            self.status_message = "当前插槽不是网格，无法写入 FFD 变形帧".to_string();
            return;
        };
        let vlen = mesh.vertices.len();
        if self.view.mode != EditorMode::Animate {
            self.view.mode = EditorMode::Animate;
        }
        if self.ensure_active_animation_for_deform().is_none() {
            self.status_message = "当前没有激活的动画片段".to_string();
            return;
        }
        let mut offsets = self
            .document
            .instance
            .slot_deforms
            .get(slot_idx)
            .cloned()
            .unwrap_or_default();
        if offsets.len() < vlen {
            offsets.resize(vlen, Vec2::ZERO);
        }
        self.push_history_snapshot();
        self.upsert_mesh_deform_batch(slot_idx, offsets);
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        let sname = self.document.skeleton.slots[slot_idx].name.clone();
        let msg = format!("● 已写入网格 FFD 变形帧 @ {time:.2}s → {sname}");
        self.document.auto_key_feedback = Some((msg.clone(), 2.0));
        self.status_message = msg;
        self.tutorial.push_event("key_mesh_deform");
    }

    // 将当前时间点的网格 FFD 变形归零（一键复原拉伸/弯曲状态并记录关键帧）
    pub fn reset_mesh_deform_at_now(&mut self, slot_idx: usize) {
        let Some(Attachment::Mesh(mesh)) = self.document.attachment(slot_idx) else {
            return;
        };
        let vlen = mesh.vertices.len();
        if self.view.mode != EditorMode::Animate || self.ensure_active_animation_for_deform().is_none() {
            return;
        }
        self.push_history_snapshot();
        self.upsert_mesh_deform_batch(slot_idx, vec![Vec2::ZERO; vlen]);
        self.invalidate_mesh_lattice();
        let time = (self.document.instance.time * 100.0).round() / 100.0;
        self.status_message = format!("已重置当前帧 ({time:.2}s) 网格 FFD 变形偏移");
    }

    // 若目标插槽为未细分矩形，自动转为 1×1 网格以支持钢笔直接切分或晶格拉伸
    pub fn ensure_slot_mesh_for_edit(&mut self, slot_idx: usize, cols: usize, rows: usize) -> bool {
        if slot_idx >= self.document.skeleton.slots.len() {
            return false;
        }
        if matches!(self.document.attachment(slot_idx), Some(Attachment::Mesh(_))) {
            return true;
        }
        let Some(Attachment::Region(region)) = self.document.attachment(slot_idx).cloned() else {
            return false;
        };
        let mesh = region_to_mesh(&region, cols, rows);
        if let Some(att) = self.document.attachment_mut(slot_idx) {
            *att = Attachment::Mesh(mesh);
            self.refresh_pose();
            return true;
        }
        false
    }

    // 按当前钢笔轮廓与内部点生成预览网格（不改动文档状态，供描边过程实时线框预览与最终提交复用）
    pub fn preview_pen_contour_mesh(
        &self,
        slot_idx: usize,
        contour: &[Vec2],
        interior: &[Vec2],
    ) -> Result<MeshAttachment, String> {
        if contour.len() < 3 {
            return Err("请至少点击 3 个轮廓点围成区域，再生成网格".to_string());
        }
        let Some(att) = self.document.attachment(slot_idx) else {
            return Err("当前插槽无可用图像附件".to_string());
        };
        match att {
            Attachment::Region(r) => build_mesh_from_contour(
                contour,
                interior,
                self.mesh.pen_trace_density,
                ContourUvSource::Region(r),
                r.name.clone(),
                r.color,
                r.texture_id,
            ),
            Attachment::Mesh(m) => build_mesh_from_contour(
                contour,
                interior,
                self.mesh.pen_trace_density,
                ContourUvSource::Mesh(m),
                m.name.clone(),
                m.color,
                m.texture_id,
            ),
            _ => Err("仅支持对图像或网格附件执行钢笔描边构网".to_string()),
        }
    }

    // 确认当前钢笔描边草稿并自动生成三角网格（保留原网格权重与 FFD 变形轨道）
    pub fn commit_pen_contour_mesh(&mut self, slot_idx: usize) -> bool {
        if self.mesh.pen_trace_contour.len() < 3 {
            self.status_message = "请至少点击 3 个轮廓点围成区域，再生成网格".to_string();
            return false;
        }
        let result = self.preview_pen_contour_mesh(
            slot_idx,
            &self.mesh.pen_trace_contour,
            &self.mesh.pen_trace_interior,
        );

        match result {
            Ok(new_mesh) => {
                let vc = new_mesh.vertices.len();
                let tc = new_mesh.indices.len() / 3;
                let before = self.document.skeleton.clone();
                if let Some(att) = self.document.attachment_mut(slot_idx) {
                    *att = Attachment::Mesh(new_mesh);
                }
                self.finish_mesh_edit(slot_idx, before);
                self.mesh.pen_trace_contour.clear();
                self.mesh.pen_trace_interior.clear();
                self.mesh.pen_trace_slot = None;
                self.mesh.selected_mesh_vertex = None;
                self.mesh.mesh_selected_vertices.clear();
                self.invalidate_mesh_lattice();
                self.refresh_pose();
                self.status_message = format!("钢笔构网完成：{vc} 顶点 / {tc} 三角面");
                true
            }
            Err(err) => {
                self.status_message = format!("钢笔构网失败：{err}");
                false
            }
        }
    }

    // 应用当前钢笔折线切分草稿到目标网格
    pub fn commit_pen_cut_polyline(&mut self, slot_idx: usize) -> bool {
        if self.mesh.pen_cut_points.len() < 2 {
            self.mesh.pen_cut_points.clear();
            self.mesh.pen_cut_dragging = false;
            return false;
        }
        let before = self.document.skeleton.clone();
        if !self.ensure_slot_mesh_for_edit(slot_idx, 1, 1) {
            self.mesh.pen_cut_points.clear();
            self.mesh.pen_cut_dragging = false;
            return false;
        }
        let Some(world_pts) = self.mesh_world_vertices(slot_idx) else {
            self.mesh.pen_cut_points.clear();
            self.mesh.pen_cut_dragging = false;
            return false;
        };
        let stroke = std::mem::take(&mut self.mesh.pen_cut_points);
        self.mesh.pen_cut_dragging = false;

        let mut result = (Vec::new(), 0usize);
        if let Some(Attachment::Mesh(mesh)) = self.document.attachment_mut(slot_idx) {
            result = slice_mesh_along_polyline(mesh, &world_pts, &stroke);
        }
        let (added, splits) = result;
        if splits > 0 {
            self.mesh.mesh_selected_vertices = added.clone();
            self.mesh.selected_mesh_vertex = added.last().copied();
            let (vc, tc) = match self.document.attachment(slot_idx) {
                Some(Attachment::Mesh(m)) => (m.vertices.len(), m.indices.len() / 3),
                _ => (0, 0),
            };
            self.finish_mesh_edit(slot_idx, before);
            self.invalidate_mesh_lattice();
            self.refresh_pose();
            self.status_message = format!("钢笔切分完成：新增 {splits} 个细分顶点（当前 {vc} 点 / {tc} 面）");
            true
        } else {
            self.document.skeleton = before;
            self.refresh_pose();
            self.status_message = "切线未穿过有效网格边或三角形内部".to_string();
            false
        }
    }

    // 为当前网格重建正交控制点晶格（use_selection=true 且选点>=3 时仅包覆选定顶点）
    pub fn rebuild_lattice_for_slot(&mut self, slot_idx: usize, use_selection: bool) -> bool {
        let Some(world_pts) = self.mesh_world_vertices(slot_idx) else {
            self.mesh.lattice = None;
            return false;
        };
        let verts: Vec<usize> = if use_selection && self.mesh.mesh_selected_vertices.len() >= 3 {
            self.mesh
                .mesh_selected_vertices
                .iter()
                .copied()
                .filter(|&v| v < world_pts.len())
                .collect()
        } else {
            (0..world_pts.len()).collect()
        };
        let cols = self.mesh.lattice_cols.clamp(1, 5);
        let rows = self.mesh.lattice_rows.clamp(1, 5);
        self.mesh.lattice = LatticeCage::from_world_points(slot_idx, cols, rows, &verts, &world_pts);
        self.mesh.lattice_selected.clear();
        self.mesh.lattice.is_some()
    }

    // 确保处于晶格模式且当前网格已有可用晶格
    pub fn ensure_lattice_ready(&mut self, slot_idx: usize) -> bool {
        let valid = self.mesh.lattice.as_ref().is_some_and(|c| {
            c.slot_idx == slot_idx
                && c.cols == self.mesh.lattice_cols
                && c.rows == self.mesh.lattice_rows
        });
        if valid {
            return true;
        }
        self.rebuild_lattice_for_slot(slot_idx, false)
    }

    // 按当前晶格控制点位置计算目标顶点位移并应用到网格
    pub fn apply_current_lattice_to_mesh(
        &mut self,
        slot_idx: usize,
        initial_cage_points: &[Vec2],
        base_local: &[Vec2],
        base_deform: &[Vec2],
    ) {
        let Some(cage) = self.mesh.lattice.as_ref() else {
            return;
        };
        if cage.slot_idx != slot_idx || initial_cage_points.len() != cage.points.len() {
            return;
        }
        //参考笼只参与插值，顶点绑定表由当前笼遍历一次。
        let init_cage = seric_core::LatticeCage {
            slot_idx, cols: cage.cols, rows: cage.rows,
            points: initial_cage_points.to_vec(), bindings: Vec::new(),
        };
        let deltas: Vec<(usize, Vec2)> = cage
            .bindings
            .iter()
            .map(|&(vi, u, v)| {
                let p0 = init_cage.eval_uv(u, v);
                let p1 = cage.eval_uv(u, v);
                (vi, Vec2::new(p1.x - p0.x, p1.y - p0.y))
            })
            .collect();
        self.apply_mesh_world_deltas(slot_idx, &deltas, base_local, base_deform);
    }

    // 切换到晶格变形工具并初始化当前选中网格的晶格控制笼
    pub fn activate_lattice_tool(&mut self) {
        self.mesh.mesh_tool = MeshEditTool::LatticeDeform;
        self.invalidate_mesh_lattice();
        if let Some(si) = self.selection.selected_slot {
            self.ensure_lattice_ready(si);
        }
    }

    // 在动画模式内进入独立的变形帧子模式（不跳去编辑模式，可随时与骨骼姿态互切 K 帧）
    pub fn enter_animate_deform(&mut self, tool: MeshEditTool) {
        if self.view.modal_transform.is_some() {
            crate::ui::viewport::modal_transform::cancel_modal_transform(self);
        }
        let target_slot = self.selected_editable_image_slot().or_else(|| {
            (0..self.document.skeleton.slots.len()).find(|&si| {
                matches!(
                    self.document.attachment(si),
                    Some(Attachment::Mesh(_) | Attachment::Region(_))
                )
            })
        });
        let Some(slot_idx) = target_slot else {
            self.status_message = "当前工程没有可变形的图像或网格插槽".to_string();
            return;
        };
        self.selection.selected_slot = Some(slot_idx);
        if !self.selection.selected_slots.contains(&slot_idx) {
            self.selection.selected_slots = vec![slot_idx];
        }
        if let Some(Attachment::Region(reg)) = self.document.attachment(slot_idx).cloned() {
            let before = self.document.skeleton.clone();
            let mesh = self.build_traced_or_grid_mesh(
                &reg,
                self.mesh.mesh_subdiv_cols,
                self.mesh.mesh_subdiv_rows,
            );
            if let Some(att) = self.document.attachment_mut(slot_idx) {
                *att = Attachment::Mesh(mesh);
            }
            self.finish_mesh_edit(slot_idx, before);
        }
        self.view.mode = EditorMode::Animate;
        self.mesh.mesh_edit_mode = false;
        self.view.anim_deform_mode = true;
        self.mesh.show_mesh_wireframe = true;
        self.document.playing = false;
        self.clear_mesh_interactive_drafts();
        self.ensure_active_animation_for_deform();
        let deform_tool = match tool {
            MeshEditTool::LatticeDeform | MeshEditTool::ControlPoints | MeshEditTool::MoveVertex => tool,
            _ => MeshEditTool::MoveVertex,
        };
        if deform_tool == MeshEditTool::LatticeDeform {
            self.activate_lattice_tool();
        } else {
            self.mesh.mesh_tool = deform_tool;
            self.invalidate_mesh_lattice();
        }
        self.rebuild_render_data();
        self.refresh_pose();
        let sname = self.document.skeleton.slots[slot_idx].name.clone();
        self.status_message = format!("动画 · 变形帧模式 · '{sname}'（V 顶点 / L 晶格 / C 控制点 · 按 I 写变形帧 · Esc 回骨骼）");
        self.tutorial.push_event("enter_animate_deform");
    }

    // 在动画模式内退出变形帧子模式，立即切回骨骼姿态 K 帧
    pub fn exit_animate_deform_mode(&mut self) {
        if !self.view.anim_deform_mode {
            return;
        }
        if self.view.modal_transform.is_some() {
            crate::ui::viewport::modal_transform::cancel_modal_transform(self);
        }
        self.view.anim_deform_mode = false;
        self.clear_mesh_interactive_drafts();
        self.rebuild_render_data();
        self.refresh_pose();
        self.status_message = "动画 · 骨骼姿态模式（点击左侧变形图标可随时切回变形帧）".to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::WorkMode;

    #[test]
    fn pen_contour_and_lattice_ffd_animation_record_deform_keys() {
        let mut app = SericApp::new();
        let slot_idx = app
            .document
            .skeleton
            .slots
            .iter()
            .position(|s| matches!(s.attachment, Some(Attachment::Region(ref r)) if r.uv == [0.0, 0.0, 1.0, 1.0]))
            .expect("演示工程应含全幅 UV 可编辑图像插槽");

        // 1. 钢笔描边实时预览与自动构网（预览与提交拓扑完全一致且不提前改动附件）
        app.mesh.pen_trace_contour = vec![
            Vec2::new(-30.0, -30.0),
            Vec2::new(30.0, -30.0),
            Vec2::new(35.0, 25.0),
            Vec2::new(-25.0, 30.0),
        ];
        app.mesh.pen_trace_density = 1.0;
        let preview = app
            .preview_pen_contour_mesh(slot_idx, &app.mesh.pen_trace_contour, &app.mesh.pen_trace_interior)
            .expect("钢笔轮廓预览应成功生成三角网格");
        assert!(app.commit_pen_contour_mesh(slot_idx));
        let (vert_count, idx_count) = match app.document.attachment(slot_idx) {
            Some(Attachment::Mesh(m)) => (m.vertices.len(), m.indices.len()),
            _ => panic!("钢笔构网后应为 MeshAttachment"),
        };
        assert_eq!(vert_count, preview.vertices.len());
        assert_eq!(idx_count, preview.indices.len());
        assert!(vert_count >= 5);

        // 2. 切入动画模式并拉动晶格顶行录制 FFD 关键帧
        app.seek_to_time(0.5);
        assert!(app.rebuild_lattice_for_slot(slot_idx, false));
        let init_pts = app.mesh.lattice.as_ref().unwrap().points.clone();
        let (base_local, base_deform) = app.capture_mesh_deform_baseline(slot_idx).unwrap();
        let before_world = app.mesh_world_vertices(slot_idx).unwrap();
        if let Some(cage) = app.mesh.lattice.as_mut() {
            let stride = cage.cols + 1;
            for c in 0..=cage.cols {
                cage.points[cage.rows * stride + c].y += 24.0;
            }
        }
        app.apply_current_lattice_to_mesh(slot_idx, &init_pts, &base_local, &base_deform);
        let after_world = app.mesh_world_vertices(slot_idx).unwrap();
        let max_shift = before_world
            .iter()
            .zip(after_world.iter())
            .map(|(a, b)| (b.y - a.y).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_shift > 10.0, "晶格拉伸应产生显著 FFD 位移，实际 max_shift={max_shift}");

        let anim_idx = app.document.instance.current_animation.unwrap();
        assert!(
            app.document.skeleton.animations[anim_idx]
                .deform_tracks
                .iter()
                .any(|t| t.slot_index == slot_idx && !t.keys.is_empty()),
            "晶格拉伸后应在当前动画生成 DeformTrack 关键帧"
        );
    }

    #[test]
    fn setup_mesh_edit_always_syncs_unclamped_uv_without_deform() {
        let mut app = SericApp::new();
        let slot_idx = app
            .document
            .skeleton
            .slots
            .iter()
            .position(|s| matches!(s.attachment, Some(Attachment::Region(ref r)) if r.uv == [0.0, 0.0, 1.0, 1.0]))
            .expect("演示工程应含全幅 UV 可编辑图像插槽");
        app.selection.selected_slot = Some(slot_idx);
        app.convert_selected_slot_to_mesh(4, 4);
        app.set_work_mode(WorkMode::MeshEdit);
        assert_eq!(app.view.mode, EditorMode::Setup);

        let (inner_vi, corner_vi, orig_affine, orig_inner_uv) = match app.document.attachment(slot_idx) {
            Some(Attachment::Mesh(m)) => {
                let affine = fit_mesh_uv_affine(m).expect("4×4 网格应可拟合平面 UV");
                let inner = m
                    .uvs
                    .iter()
                    .position(|uv| uv.x > 0.2 && uv.x < 0.8 && uv.y > 0.2 && uv.y < 0.8)
                    .expect("4×4 网格应含内部顶点");
                let corner = m
                    .uvs
                    .iter()
                    .position(|uv| (uv.x - 1.0).abs() < 1e-4 && (uv.y - 1.0).abs() < 1e-4)
                    .expect("4×4 网格应含右下边界角点");
                (inner, corner, affine, m.uvs[inner])
            }
            _ => panic!("应为 MeshAttachment"),
        };

        // 1. 拖动边界角点大幅向外扩出原图范围：UV 应按原平面严格外延不钳制，避免边缘拉伸变形
        let (base_local, base_deform) = app.capture_mesh_deform_baseline(slot_idx).unwrap();
        app.apply_mesh_world_deltas(slot_idx, &[(corner_vi, Vec2::new(60.0, -48.0))], &base_local, &base_deform);
        app.mesh.drag_base_uv_affine = None;
        let (corner_pos, corner_uv) = match app.document.attachment(slot_idx) {
            Some(Attachment::Mesh(m)) => (m.vertices[corner_vi], m.uvs[corner_vi]),
            _ => unreachable!(),
        };
        let exp_cu = orig_affine.0[0] * corner_pos.x + orig_affine.0[1] * corner_pos.y + orig_affine.0[2];
        let exp_cv = orig_affine.1[0] * corner_pos.x + orig_affine.1[1] * corner_pos.y + orig_affine.1[2];
        assert!(
            corner_uv.x > 1.01 || corner_uv.x < -0.01 || corner_uv.y > 1.01 || corner_uv.y < -0.01,
            "边界角点外拖后 UV 应外延超出 [0,1]，实际 {:?}",
            corner_uv
        );
        assert!(
            (corner_uv.x - exp_cu).abs() < 1e-4 && (corner_uv.y - exp_cv).abs() < 1e-4,
            "外延 UV 必须严格落在原平面仿射映射上"
        );

        // 2. 自动绑定多骨权重后再移动内部顶点：刷过权重的网格在编辑模式下也必须同步更新 UV，不变形原图
        app.auto_bind_selected_mesh_weights();
        assert!(
            matches!(app.document.attachment(slot_idx), Some(Attachment::Mesh(m)) if !m.weights.is_empty()),
            "测试前置条件：网格应已绑定蒙皮权重"
        );
        let (base_local2, base_deform2) = app.capture_mesh_deform_baseline(slot_idx).unwrap();
        app.apply_mesh_world_deltas(slot_idx, &[(inner_vi, Vec2::new(8.0, -6.0))], &base_local2, &base_deform2);
        app.mesh.drag_base_uv_affine = None;
        let (moved_pos, moved_uv) = match app.document.attachment(slot_idx) {
            Some(Attachment::Mesh(m)) => (m.vertices[inner_vi], m.uvs[inner_vi]),
            _ => unreachable!(),
        };
        let expected_u = orig_affine.0[0] * moved_pos.x + orig_affine.0[1] * moved_pos.y + orig_affine.0[2];
        let expected_v = orig_affine.1[0] * moved_pos.x + orig_affine.1[1] * moved_pos.y + orig_affine.1[2];
        assert!(
            (moved_uv.x - orig_inner_uv.x).abs() > 1e-3 || (moved_uv.y - orig_inner_uv.y).abs() > 1e-3,
            "图像编辑模式下移动带权重顶点必须同步更新 UV"
        );
        assert!(
            (moved_uv.x - expected_u).abs() < 1e-4 && (moved_uv.y - expected_v).abs() < 1e-4,
            "外扩边界并刷权重后继续移动顶点，UV 仍应严格保持原平面无畸变"
        );

        // 3. 切至动画变形帧子模式后拖动顶点与细分：始终留在动画模式内，且锁定 UV 仅写入 FFD 偏移
        app.enter_animate_deform(MeshEditTool::MoveVertex);
        app.subdivide_selected_mesh();
        assert_eq!(app.work_mode(), WorkMode::Animate, "动画模式细分后不应跳去编辑模式");
        assert!(app.is_animate_deform_active());
        app.seek_to_time(0.25);
        let uv_before_anim = match app.document.attachment(slot_idx) {
            Some(Attachment::Mesh(m)) => m.uvs[inner_vi],
            _ => unreachable!(),
        };
        let (base_local3, base_deform3) = app.capture_mesh_deform_baseline(slot_idx).unwrap();
        app.apply_mesh_world_deltas(slot_idx, &[(inner_vi, Vec2::new(14.0, 12.0))], &base_local3, &base_deform3);
        let uv_after_anim = match app.document.attachment(slot_idx) {
            Some(Attachment::Mesh(m)) => m.uvs[inner_vi],
            _ => unreachable!(),
        };
        assert!(
            (uv_after_anim.x - uv_before_anim.x).abs() < 1e-6 && (uv_after_anim.y - uv_before_anim.y).abs() < 1e-6,
            "动画模式变形必须锁定 UV，通过 FFD 偏移驱动图像变形"
        );
    }

    #[test]
    fn animate_deform_submode_stays_in_animate_and_keys_ffd() {
        let mut app = SericApp::new();
        let slot_idx = app
            .document
            .skeleton
            .slots
            .iter()
            .position(|s| matches!(s.attachment, Some(Attachment::Region(_))))
            .expect("演示工程应含矩形图像插槽");
        app.set_work_mode(WorkMode::Animate);
        app.selection.selected_slot = Some(slot_idx);
        assert!(!app.is_animate_deform_active());
        assert!(!app.is_mesh_viewport_active());

        // 1. 切入动画模式内的独立变形帧子模式
        app.enter_animate_deform(MeshEditTool::MoveVertex);
        assert_eq!(app.work_mode(), WorkMode::Animate);
        assert_eq!(app.view.mode, EditorMode::Animate);
        assert!(!app.mesh.mesh_edit_mode);
        assert!(app.is_animate_deform_active());
        assert!(app.is_mesh_viewport_active());
        assert!(
            matches!(app.document.attachment(slot_idx), Some(Attachment::Mesh(_))),
            "进入变形帧动画子模式时矩形图像应自动转为可变形网格"
        );

        // 2. 直接在动画模式内拖动顶点并写入 FFD 关键帧
        app.seek_to_time(0.4);
        let (base_local, base_deform) = app.capture_mesh_deform_baseline(slot_idx).unwrap();
        app.apply_mesh_world_deltas(slot_idx, &[(0, Vec2::new(12.0, -8.0))], &base_local, &base_deform);
        let anim_idx = app.document.instance.current_animation.unwrap();
        assert!(
            app.document.skeleton.animations[anim_idx]
                .deform_tracks
                .iter()
                .any(|t| t.slot_index == slot_idx && !t.keys.is_empty()),
            "在动画变形帧子模式下移动顶点应直接写入当前动画 DeformTrack"
        );

        // 3. 一键切回骨骼姿态仍停留在动画模式内
        app.exit_animate_deform_mode();
        assert_eq!(app.work_mode(), WorkMode::Animate);
        assert!(!app.is_animate_deform_active());
        assert!(!app.is_mesh_viewport_active());
    }
}
