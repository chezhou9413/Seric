// Live2D Cubism .moc3 纯 Rust 求值器（多维 Keyform 插值、Warp/Rotation 变形链与 BlendShape 叠加）

use super::moc3::{DeformerKind, Moc3Model, MocBlendShapeTarget};
use seric_core::{Affine2D, Vec2};
use std::collections::HashMap;

// 预计算求值上下文（拓扑顺序、BlendShape 反查表与活跃参数掩码）
pub struct MocEvalContext<'a> {
    pub model: &'a Moc3Model,
    pub topo_deformers: Vec<usize>,
    pub bs_warps: Vec<Vec<usize>>,
    pub bs_rots: Vec<Vec<usize>>,
    pub bs_meshes: Vec<Vec<usize>>,
    pub param_active: Vec<bool>,
    pub part_index_by_id: HashMap<String, usize>,
    pub param_index_by_id: HashMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct EvaluatedWarp {
    pub rows: usize,
    pub cols: usize,
    pub vertices: Vec<Vec2>,
    pub opacity: f32,
    pub mul_color: [f32; 3],
}

#[derive(Debug, Clone, Copy)]
pub struct EvaluatedRotation {
    pub world: Affine2D,
    pub opacity: f32,
    pub mul_color: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct EvaluatedArtMesh {
    pub world_vertices: Vec<Vec2>,
    pub opacity: f32,
    pub draw_order: f32,
    pub mul_color: [f32; 3],
}

#[derive(Debug, Clone)]
pub struct EvaluatedModel {
    pub rot_deformers: Vec<EvaluatedRotation>,
    pub art_meshes: Vec<EvaluatedArtMesh>,
}

impl<'a> MocEvalContext<'a> {
    pub fn new(model: &'a Moc3Model) -> Self {
        let topo_deformers = build_topo_deformers(model);
        let bs_warps = index_bs_targets(&model.bs_warp_deformers, model.warp_deformers.len());
        let bs_rots = index_bs_targets(&model.bs_rot_deformers, model.rotation_deformers.len());
        let bs_meshes = index_bs_targets(&model.bs_art_meshes, model.art_meshes.len());
        let param_active = compute_active_params(model);

        let part_index_by_id = model
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();
        let param_index_by_id = model
            .parameters
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();

        Self {
            model,
            topo_deformers,
            bs_warps,
            bs_rots,
            bs_meshes,
            param_active,
            part_index_by_id,
            param_index_by_id,
        }
    }

    pub fn default_params(&self) -> Vec<f32> {
        self.model.parameters.iter().map(|p| p.default).collect()
    }

    // 收集单个参数绑定的唯一关键键值（用于参数滑块精确采样）
    pub fn collect_param_keys(&self, param_idx: usize) -> Vec<f32> {
        let Some(p) = self.model.parameters.get(param_idx) else {
            return Vec::new();
        };
        let mut vals = vec![p.min, p.default, p.max];
        if p.pb_begin >= 0 && p.pb_count > 0 {
            let b0 = p.pb_begin as usize;
            let b1 = b0.saturating_add(p.pb_count as usize).min(self.model.param_bindings.len());
            for &(kb, kc) in &self.model.param_bindings[b0..b1] {
                if kb >= 0 && kc > 0 {
                    let k0 = kb as usize;
                    let k1 = k0.saturating_add(kc as usize).min(self.model.keys.len());
                    vals.extend_from_slice(&self.model.keys[k0..k1]);
                }
            }
        }
        if p.bs_pb_begin >= 0 && p.bs_pb_count > 0 {
            let b0 = p.bs_pb_begin as usize;
            let b1 = b0
                .saturating_add(p.bs_pb_count as usize)
                .min(self.model.bs_param_bindings.len());
            for bspb in &self.model.bs_param_bindings[b0..b1] {
                if bspb.keys_begin >= 0 && bspb.keys_count > 0 {
                    let k0 = bspb.keys_begin as usize;
                    let k1 = k0.saturating_add(bspb.keys_count as usize).min(self.model.keys.len());
                    vals.extend_from_slice(&self.model.keys[k0..k1]);
                }
            }
        }
        vals.retain(|v| v.is_finite() && *v >= p.min - 1e-4 && *v <= p.max + 1e-4);
        vals.sort_by(|a, b| a.total_cmp(b));
        let mut dedup: Vec<f32> = Vec::with_capacity(vals.len());
        for v in vals {
            if dedup.last().is_none_or(|&prev| (v - prev).abs() > 1e-4) {
                dedup.push(v.clamp(p.min, p.max));
            }
        }
        dedup
    }

    // 在给定参数值与部件透明度下，完整求值全部变形器与 ArtMesh 世界坐标
    pub fn evaluate(
        &self,
        params: &[f32],
        part_opacities: Option<&[f32]>,
    ) -> EvaluatedModel {
        let m = self.model;

        // 1. 部件继承透明度
        let part_eff_opacity = compute_part_opacities(m, part_opacities);

        // 2. 按拓扑序求值全部 WarpDeformer 与 RotationDeformer
        let mut warps: Vec<Option<EvaluatedWarp>> = vec![None; m.warp_deformers.len()];
        let mut rots = vec![
            EvaluatedRotation {
                world: Affine2D::IDENTITY,
                opacity: 1.0,
                mul_color: [1.0, 1.0, 1.0],
            };
            m.rotation_deformers.len()
        ];
        let mut def_opacity = vec![1.0f32; m.deformers.len()];
        let mut def_mul_color = vec![[1.0f32; 3]; m.deformers.len()];
        let mut weights_buf = Vec::with_capacity(16);
        let mut bs_buf = Vec::with_capacity(8);

        for &d_idx in &self.topo_deformers {
            let def = &m.deformers[d_idx];
            let (par_op, par_col) = if def.parent_deformer_idx >= 0
                && (def.parent_deformer_idx as usize) < m.deformers.len()
            {
                let p = def.parent_deformer_idx as usize;
                (def_opacity[p], def_mul_color[p])
            } else {
                (1.0, [1.0, 1.0, 1.0])
            };
            let vis_mul = if def.is_visible { 1.0 } else { 0.0 };

            match def.kind {
                DeformerKind::Warp => {
                    let wi = def.specific_idx as usize;
                    if def.specific_idx < 0 || wi >= m.warp_deformers.len() {
                        continue;
                    }
                    let wd = &m.warp_deformers[wi];
                    let kfb = if wd.kf_binding_idx >= 0 { wd.kf_binding_idx } else { def.kf_binding_idx };
                    let w_eval = eval_warp_deformer(
                        m,
                        wd,
                        kfb,
                        &self.bs_warps[wi],
                        params,
                        &mut weights_buf,
                        &mut bs_buf,
                    );
                    def_opacity[d_idx] = (par_op * vis_mul * w_eval.opacity).clamp(0.0, 1.0);
                    def_mul_color[d_idx] = mul_rgb(par_col, w_eval.mul_color);
                    warps[wi] = Some(w_eval);
                }
                DeformerKind::Rotation => {
                    let ri = def.specific_idx as usize;
                    if def.specific_idx < 0 || ri >= m.rotation_deformers.len() {
                        continue;
                    }
                    let rd = &m.rotation_deformers[ri];
                    let kfb = if rd.kf_binding_idx >= 0 { rd.kf_binding_idx } else { def.kf_binding_idx };
                    let (ox, oy, ang_deg, scale, rx, ry, op, col) = eval_rot_deformer(
                        m,
                        rd,
                        kfb,
                        &self.bs_rots[ri],
                        params,
                        &mut weights_buf,
                        &mut bs_buf,
                    );
                    // Live2D 默认 Y 向下坐标系下正角度即顺时针（Y 向上 reverse_y 时取反）
                    let sx = if rx { -scale } else { scale };
                    let sy = if ry { -scale } else { scale };
                    let local_rot_deg = if m.canvas.reverse_y { -ang_deg } else { ang_deg };

                    let world = compute_rot_world(
                        m,
                        def.parent_deformer_idx,
                        Vec2::new(ox, oy),
                        local_rot_deg,
                        sx,
                        sy,
                        &warps,
                        &rots,
                    );
                    let eff_op = (par_op * vis_mul * op).clamp(0.0, 1.0);
                    let eff_col = mul_rgb(par_col, col);
                    def_opacity[d_idx] = eff_op;
                    def_mul_color[d_idx] = eff_col;
                    rots[ri] = EvaluatedRotation {
                        world,
                        opacity: eff_op,
                        mul_color: eff_col,
                    };
                }
            }
        }

        // 3. 求值全部 ArtMesh 顶点、透明度、绘制顺序与正片叠底染色
        let mut art_meshes = Vec::with_capacity(m.art_meshes.len());
        for (mi, am) in m.art_meshes.iter().enumerate() {
            let vcnt = am.vertex_count.max(0) as usize;
            let mut verts = vec![Vec2::ZERO; vcnt];
            let mut opacity = 1.0f32;
            let mut draw_order = 500.0f32;
            let mut mul_color = [1.0f32; 3];

            if am.kf_begin >= 0 && am.kf_count > 0 {
                let kfb0 = am.kf_begin as usize;
                let kfc = (am.kf_count as usize).min(m.art_mesh_keyforms.len().saturating_sub(kfb0));
                if kfc > 0 {
                    fill_keyform_weights(m, am.kf_binding_idx, kfc, params, &mut weights_buf);
                    opacity = 0.0;
                    draw_order = 0.0;
                    let mut col_acc = [0.0f32; 3];
                    let mut has_col = false;
                    for &(local_k, w) in &weights_buf {
                        let kf = m.art_mesh_keyforms[kfb0 + local_k];
                        opacity += kf.opacity * w;
                        draw_order += kf.draw_order * w;
                        add_kf_positions(&m.keyform_positions, kf.pos_begin, w, &mut verts);
                        if let Some(c) = resolve_mul_color(m, kf.mul_color_idx, am.color_kf_begin, local_k) {
                            col_acc[0] += c[0] * w;
                            col_acc[1] += c[1] * w;
                            col_acc[2] += c[2] * w;
                            has_col = true;
                        }
                    }
                    if has_col {
                        mul_color = col_acc;
                    }

                    // 叠加 BlendShape 增量
                    fill_bs_deltas_from_slice(m, &m.bs_art_meshes, &self.bs_meshes[mi], params, &mut bs_buf);
                    for &(kf_k, kf_base, w) in &bs_buf {
                        if kf_k < m.art_mesh_keyforms.len() && kf_base < m.art_mesh_keyforms.len() {
                            let a = m.art_mesh_keyforms[kf_k];
                            let b = m.art_mesh_keyforms[kf_base];
                            opacity += (a.opacity - b.opacity) * w;
                            draw_order += (a.draw_order - b.draw_order) * w;
                            add_kf_positions(&m.keyform_positions, a.pos_begin, w, &mut verts);
                            add_kf_positions(&m.keyform_positions, b.pos_begin, -w, &mut verts);
                        }
                    }
                }
            }

            // 沿父级 WarpDeformer 链逐层变形，命中首个 RotationDeformer 后一次仿射变换到世界空间
            transform_points_through_deformers(m, am.parent_deformer_idx, &mut verts, &warps, &rots);

            let (par_op, par_col) = if am.parent_deformer_idx >= 0
                && (am.parent_deformer_idx as usize) < m.deformers.len()
            {
                let p = am.parent_deformer_idx as usize;
                (def_opacity[p], def_mul_color[p])
            } else {
                (1.0, [1.0, 1.0, 1.0])
            };
            let part_op = if am.parent_part_idx >= 0
                && (am.parent_part_idx as usize) < part_eff_opacity.len()
            {
                part_eff_opacity[am.parent_part_idx as usize]
            } else {
                1.0
            };
            let vis_mul = if am.is_visible { 1.0 } else { 0.0 };

            art_meshes.push(EvaluatedArtMesh {
                world_vertices: verts,
                opacity: (opacity * par_op * part_op * vis_mul).clamp(0.0, 1.0),
                draw_order,
                mul_color: mul_rgb(mul_color, par_col),
            });
        }

        EvaluatedModel {
            rot_deformers: rots,
            art_meshes,
        }
    }
}

fn build_topo_deformers(m: &Moc3Model) -> Vec<usize> {
    let n = m.deformers.len();
    let mut visited = vec![0u8; n]; // 0=未访问, 1=访问中, 2=已完成
    let mut order = Vec::with_capacity(n);

    fn dfs(i: usize, m: &Moc3Model, visited: &mut [u8], order: &mut Vec<usize>) {
        if visited[i] != 0 {
            return;
        }
        visited[i] = 1;
        let par = m.deformers[i].parent_deformer_idx;
        if par >= 0 && (par as usize) < m.deformers.len() {
            dfs(par as usize, m, visited, order);
        }
        visited[i] = 2;
        order.push(i);
    }

    for i in 0..n {
        dfs(i, m, &mut visited, &mut order);
    }
    order
}

fn index_bs_targets(list: &[MocBlendShapeTarget], count: usize) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); count];
    for (idx, item) in list.iter().enumerate() {
        if item.target_idx >= 0 && (item.target_idx as usize) < count {
            out[item.target_idx as usize].push(idx);
        }
    }
    out
}

fn compute_active_params(m: &Moc3Model) -> Vec<bool> {
    let mut active = vec![false; m.parameters.len()];
    let mut mark_kb = |kb_idx: i32| {
        if kb_idx < 0 || (kb_idx as usize) >= m.keyform_bindings.len() {
            return;
        }
        let (b, c) = m.keyform_bindings[kb_idx as usize];
        if b < 0 || c <= 0 {
            return;
        }
        let b0 = b as usize;
        let b1 = b0.saturating_add(c as usize).min(m.param_binding_indices.len());
        for &pb_idx in &m.param_binding_indices[b0..b1] {
            if pb_idx >= 0
                && let Some(Some(p_idx)) = m.pb_to_param.get(pb_idx as usize)
            {
                active[*p_idx] = true;
            }
        }
    };

    for d in &m.deformers {
        mark_kb(d.kf_binding_idx);
    }
    for wd in &m.warp_deformers {
        mark_kb(wd.kf_binding_idx);
    }
    for rd in &m.rotation_deformers {
        mark_kb(rd.kf_binding_idx);
    }
    for am in &m.art_meshes {
        mark_kb(am.kf_binding_idx);
    }
    for bskb in &m.bs_keyform_bindings {
        if bskb.param_binding_idx >= 0
            && let Some(Some(p_idx)) = m.bs_pb_to_param.get(bskb.param_binding_idx as usize)
        {
            active[*p_idx] = true;
        }
    }
    active
}

fn compute_part_opacities(m: &Moc3Model, overrides: Option<&[f32]>) -> Vec<f32> {
    let n = m.parts.len();
    let mut memo = vec![f32::NAN; n];

    fn resolve(
        i: usize,
        m: &Moc3Model,
        overrides: Option<&[f32]>,
        memo: &mut [f32],
        depth: usize,
    ) -> f32 {
        if !memo[i].is_nan() {
            return memo[i];
        }
        if depth > 64 {
            return 1.0;
        }
        let p = &m.parts[i];
        let own = if !p.is_visible {
            0.0
        } else {
            overrides.and_then(|o| o.get(i).copied()).unwrap_or(1.0).clamp(0.0, 1.0)
        };
        let par = if p.parent_part_idx >= 0 && (p.parent_part_idx as usize) < m.parts.len() {
            resolve(p.parent_part_idx as usize, m, overrides, memo, depth + 1)
        } else {
            1.0
        };
        let eff = own * par;
        memo[i] = eff;
        eff
    }

    for i in 0..n {
        resolve(i, m, overrides, &mut memo, 0);
    }
    memo
}

fn resolve_mul_color(
    m: &Moc3Model,
    v5_kf_idx: i32,
    v42_begin: i32,
    local_k: usize,
) -> Option<[f32; 3]> {
    if m.mul_colors.is_empty() {
        return None;
    }
    let idx = if v5_kf_idx >= 0 {
        v5_kf_idx as usize
    } else if v42_begin >= 0 {
        (v42_begin as usize).saturating_add(local_k)
    } else {
        return None;
    };
    m.mul_colors.get(idx).copied()
}

fn mul_rgb(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn wrap_param_value(val: f32, min: f32, max: f32, is_repeat: bool) -> f32 {
    if !is_repeat || (max - min).abs() < 1e-6 {
        return val.clamp(min, max);
    }
    let span = max - min;
    let shifted = (val - min).rem_euclid(span);
    min + shifted
}

fn find_key_interval(keys: &[f32], val: f32) -> (usize, usize, f32) {
    if keys.len() <= 1 || val <= keys[0] {
        return (0, 0, 0.0);
    }
    let last = keys.len() - 1;
    if val >= keys[last] {
        return (last, last, 0.0);
    }
    for i in 0..last {
        if val <= keys[i + 1] {
            let span = keys[i + 1] - keys[i];
            if span.abs() < 1e-6 {
                return (i + 1, i + 1, 0.0);
            }
            return (i, i + 1, ((val - keys[i]) / span).clamp(0.0, 1.0));
        }
    }
    (last, last, 0.0)
}

// 计算多维参数绑定的线性插值权重列表（axis-0 步长为 1）
fn fill_keyform_weights(
    m: &Moc3Model,
    kb_idx: i32,
    kf_count: usize,
    params: &[f32],
    out: &mut Vec<(usize, f32)>,
) {
    out.clear();
    if kf_count == 0 {
        return;
    }
    if kb_idx < 0 || kf_count == 1 || (kb_idx as usize) >= m.keyform_bindings.len() {
        out.push((0, 1.0));
        return;
    }
    let (pbi_beg, pbi_cnt) = m.keyform_bindings[kb_idx as usize];
    if pbi_beg < 0 || pbi_cnt <= 0 {
        out.push((0, 1.0));
        return;
    }

    out.push((0, 1.0));
    let mut stride = 1usize;
    let pbi_start = pbi_beg as usize;
    let pbi_end = pbi_start.saturating_add(pbi_cnt as usize).min(m.param_binding_indices.len());

    for &pb_idx_i in &m.param_binding_indices[pbi_start..pbi_end] {
        if pb_idx_i < 0 || (pb_idx_i as usize) >= m.param_bindings.len() {
            continue;
        }
        let pb_idx = pb_idx_i as usize;
        let (k_beg, k_cnt) = m.param_bindings[pb_idx];
        if k_beg < 0 || k_cnt <= 0 {
            continue;
        }
        let ks = k_beg as usize;
        let ke = ks.saturating_add(k_cnt as usize).min(m.keys.len());
        let axis_keys = &m.keys[ks..ke];
        if axis_keys.is_empty() {
            continue;
        }

        let val = m
            .pb_to_param
            .get(pb_idx)
            .and_then(|&p| p)
            .map(|p_idx| {
                let p = &m.parameters[p_idx];
                let raw = params.get(p_idx).copied().unwrap_or(p.default);
                wrap_param_value(raw, p.min, p.max, p.is_repeat)
            })
            .unwrap_or(axis_keys[0]);

        let (i0, i1, t) = find_key_interval(axis_keys, val);
        if i0 == i1 || t <= 1e-6 {
            let add = i0 * stride;
            for entry in out.iter_mut() {
                entry.0 += add;
            }
        } else if t >= 1.0 - 1e-6 {
            let add = i1 * stride;
            for entry in out.iter_mut() {
                entry.0 += add;
            }
        } else {
            let cur_len = out.len();
            let w0 = 1.0 - t;
            let w1 = t;
            let add0 = i0 * stride;
            let add1 = i1 * stride;
            for idx in 0..cur_len {
                let (off, w) = out[idx];
                out[idx] = (off + add0, w * w0);
                out.push((off + add1, w * w1));
            }
        }
        stride = stride.saturating_mul(axis_keys.len());
    }

    out.retain(|&(k, w)| k < kf_count && w > 1e-7);
    if out.is_empty() {
        out.push((0, 1.0));
    }
}

// 计算 V4.2+/V5.0+ BlendShape 增量权重：(target_kf, base_kf, weight)
fn fill_bs_deltas_from_slice(
    m: &Moc3Model,
    targets: &[MocBlendShapeTarget],
    target_idxs: &[usize],
    params: &[f32],
    out: &mut Vec<(usize, usize, f32)>,
) {
    out.clear();
    for &t_idx in target_idxs {
        let Some(target) = targets.get(t_idx) else { continue };
        if target.binding_begin < 0 || target.binding_count <= 0 {
            continue;
        }
        let b0 = target.binding_begin as usize;
        let b1 = b0
            .saturating_add(target.binding_count as usize)
            .min(m.bs_keyform_bindings.len());
        for bskb in &m.bs_keyform_bindings[b0..b1] {
            if bskb.param_binding_idx < 0 || bskb.kf_begin < 0 || bskb.kf_count <= 0 {
                continue;
            }
            let pb_idx = bskb.param_binding_idx as usize;
            let Some(bspb) = m.bs_param_bindings.get(pb_idx) else { continue };
            if bspb.keys_begin < 0 || bspb.keys_count <= 0 || bspb.base_key_idx < 0 {
                continue;
            }
            let ks = bspb.keys_begin as usize;
            let ke = ks.saturating_add(bspb.keys_count as usize).min(m.keys.len());
            let axis_keys = &m.keys[ks..ke];
            if axis_keys.is_empty() {
                continue;
            }
            let val = m
                .bs_pb_to_param
                .get(pb_idx)
                .and_then(|&p| p)
                .map(|p_idx| {
                    let p = &m.parameters[p_idx];
                    let raw = params.get(p_idx).copied().unwrap_or(p.default);
                    wrap_param_value(raw, p.min, p.max, p.is_repeat)
                })
                .unwrap_or(axis_keys[0]);

            // 乘以 BlendShapeConstraint 权重系数
            let mut c_scale = 1.0f32;
            if bskb.constraint_idx_begin >= 0 && bskb.constraint_idx_count > 0 {
                let c0 = bskb.constraint_idx_begin as usize;
                let c1 = c0
                    .saturating_add(bskb.constraint_idx_count as usize)
                    .min(m.bs_constraint_indices.len());
                for &ci in &m.bs_constraint_indices[c0..c1] {
                    if ci >= 0
                        && let Some(c) = m.bs_constraints.get(ci as usize)
                    {
                        c_scale *= eval_bs_constraint(m, c, params);
                    }
                }
            }
            if c_scale.abs() < 1e-6 {
                continue;
            }

            let base_k = bspb.base_key_idx as usize;
            let kf_beg = bskb.kf_begin as usize;
            let kf_cnt = bskb.kf_count as usize;
            if base_k >= kf_cnt {
                continue;
            }
            let (i0, i1, t) = find_key_interval(axis_keys, val);
            if i0 < kf_cnt && i0 != base_k {
                let w = (1.0 - t) * c_scale;
                if w.abs() > 1e-6 {
                    out.push((kf_beg + i0, kf_beg + base_k, w));
                }
            }
            if i1 != i0 && i1 < kf_cnt && i1 != base_k {
                let w = t * c_scale;
                if w.abs() > 1e-6 {
                    out.push((kf_beg + i1, kf_beg + base_k, w));
                }
            }
        }
    }
}

fn eval_bs_constraint(
    m: &Moc3Model,
    c: &super::moc3::MocBlendShapeConstraint,
    params: &[f32],
) -> f32 {
    if c.param_idx < 0 || c.value_begin < 0 || c.value_count <= 0 {
        return 1.0;
    }
    let p_idx = c.param_idx as usize;
    let val = params
        .get(p_idx)
        .copied()
        .or_else(|| m.parameters.get(p_idx).map(|p| p.default))
        .unwrap_or(0.0);
    let v0 = c.value_begin as usize;
    let v1 = v0.saturating_add(c.value_count as usize).min(m.bs_constraint_values.len());
    let slice = &m.bs_constraint_values[v0..v1];
    if slice.is_empty() {
        return 1.0;
    }
    if val <= slice[0].0 {
        return slice[0].1;
    }
    let last = slice.len() - 1;
    if val >= slice[last].0 {
        return slice[last].1;
    }
    for i in 0..last {
        if val <= slice[i + 1].0 {
            let span = slice[i + 1].0 - slice[i].0;
            if span.abs() < 1e-6 {
                return slice[i + 1].1;
            }
            let t = ((val - slice[i].0) / span).clamp(0.0, 1.0);
            return slice[i].1 + (slice[i + 1].1 - slice[i].1) * t;
        }
    }
    slice[last].1
}

fn add_kf_positions(pool: &[f32], pos_begin: i32, weight: f32, dst: &mut [Vec2]) {
    if pos_begin < 0 || weight.abs() < 1e-7 {
        return;
    }
    let start = pos_begin as usize;
    let needed = dst.len().saturating_mul(2);
    if start.saturating_add(needed) > pool.len() {
        return;
    }
    for (i, v) in dst.iter_mut().enumerate() {
        v.x += pool[start + i * 2] * weight;
        v.y += pool[start + i * 2 + 1] * weight;
    }
}

fn eval_warp_deformer(
    m: &Moc3Model,
    wd: &super::moc3::MocWarpDeformer,
    kf_binding_idx: i32,
    bs_indices: &[usize],
    params: &[f32],
    weights_buf: &mut Vec<(usize, f32)>,
    bs_buf: &mut Vec<(usize, usize, f32)>,
) -> EvaluatedWarp {
    let vcnt = wd.vertex_count.max(0) as usize;
    let mut verts = vec![Vec2::ZERO; vcnt];
    let mut opacity = 1.0f32;
    let mut mul_color = [1.0f32; 3];

    if wd.kf_begin >= 0 && wd.kf_count > 0 {
        let kfb0 = wd.kf_begin as usize;
        let kfc = (wd.kf_count as usize).min(m.warp_keyforms.len().saturating_sub(kfb0));
        if kfc > 0 {
            fill_keyform_weights(m, kf_binding_idx, kfc, params, weights_buf);
            opacity = 0.0;
            let mut col_acc = [0.0f32; 3];
            let mut has_col = false;
            for &(local_k, w) in weights_buf.iter() {
                let kf = m.warp_keyforms[kfb0 + local_k];
                opacity += kf.opacity * w;
                add_kf_positions(&m.keyform_positions, kf.pos_begin, w, &mut verts);
                if let Some(c) = resolve_mul_color(m, kf.mul_color_idx, wd.color_kf_begin, local_k) {
                    col_acc[0] += c[0] * w;
                    col_acc[1] += c[1] * w;
                    col_acc[2] += c[2] * w;
                    has_col = true;
                }
            }
            if has_col {
                mul_color = col_acc;
            }

            fill_bs_deltas_from_slice(m, &m.bs_warp_deformers, bs_indices, params, bs_buf);
            for &(kf_k, kf_base, w) in bs_buf.iter() {
                if kf_k < m.warp_keyforms.len() && kf_base < m.warp_keyforms.len() {
                    let a = m.warp_keyforms[kf_k];
                    let b = m.warp_keyforms[kf_base];
                    opacity += (a.opacity - b.opacity) * w;
                    add_kf_positions(&m.keyform_positions, a.pos_begin, w, &mut verts);
                    add_kf_positions(&m.keyform_positions, b.pos_begin, -w, &mut verts);
                }
            }
        }
    }

    EvaluatedWarp {
        rows: wd.rows as usize,
        cols: wd.columns as usize,
        vertices: verts,
        opacity: opacity.clamp(0.0, 1.0),
        mul_color,
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_rot_deformer(
    m: &Moc3Model,
    rd: &super::moc3::MocRotationDeformer,
    kf_binding_idx: i32,
    bs_indices: &[usize],
    params: &[f32],
    weights_buf: &mut Vec<(usize, f32)>,
    bs_buf: &mut Vec<(usize, usize, f32)>,
) -> (f32, f32, f32, f32, bool, bool, f32, [f32; 3]) {
    let mut ox = 0.0f32;
    let mut oy = 0.0f32;
    let mut angle = 0.0f32;
    let mut scale = 1.0f32;
    let mut opacity = 1.0f32;
    let mut rx = false;
    let mut ry = false;
    let mut mul_color = [1.0f32; 3];

    if rd.kf_begin >= 0 && rd.kf_count > 0 {
        let kfb0 = rd.kf_begin as usize;
        let kfc = (rd.kf_count as usize).min(m.rot_keyforms.len().saturating_sub(kfb0));
        if kfc > 0 {
            fill_keyform_weights(m, kf_binding_idx, kfc, params, weights_buf);
            scale = 0.0;
            opacity = 0.0;
            let mut best_w = -1.0f32;
            let mut col_acc = [0.0f32; 3];
            let mut has_col = false;
            for &(local_k, w) in weights_buf.iter() {
                let kf = m.rot_keyforms[kfb0 + local_k];
                ox += kf.origin_x * w;
                oy += kf.origin_y * w;
                angle += kf.angle * w;
                scale += kf.scale * w;
                opacity += kf.opacity * w;
                if w > best_w {
                    best_w = w;
                    rx = kf.reflect_x;
                    ry = kf.reflect_y;
                }
                if let Some(c) = resolve_mul_color(m, kf.mul_color_idx, rd.color_kf_begin, local_k) {
                    col_acc[0] += c[0] * w;
                    col_acc[1] += c[1] * w;
                    col_acc[2] += c[2] * w;
                    has_col = true;
                }
            }
            if has_col {
                mul_color = col_acc;
            }

            fill_bs_deltas_from_slice(m, &m.bs_rot_deformers, bs_indices, params, bs_buf);
            for &(kf_k, kf_base, w) in bs_buf.iter() {
                if kf_k < m.rot_keyforms.len() && kf_base < m.rot_keyforms.len() {
                    let a = m.rot_keyforms[kf_k];
                    let b = m.rot_keyforms[kf_base];
                    ox += (a.origin_x - b.origin_x) * w;
                    oy += (a.origin_y - b.origin_y) * w;
                    angle += (a.angle - b.angle) * w;
                    scale += (a.scale - b.scale) * w;
                    opacity += (a.opacity - b.opacity) * w;
                }
            }
        }
    }

    (ox, oy, angle, scale, rx, ry, opacity.clamp(0.0, 1.0), mul_color)
}

#[allow(clippy::too_many_arguments)]
fn compute_rot_world(
    m: &Moc3Model,
    parent_deformer_idx: i32,
    origin: Vec2,
    local_rot_deg: f32,
    sx: f32,
    sy: f32,
    warps: &[Option<EvaluatedWarp>],
    rots: &[EvaluatedRotation],
) -> Affine2D {
    if parent_deformer_idx < 0 || (parent_deformer_idx as usize) >= m.deformers.len() {
        return Affine2D::from_trs(origin.x, origin.y, local_rot_deg, sx, sy);
    }

    // 沿连续父级 WarpDeformer 链变换原点及局部上方向，停在首个祖先 RotationDeformer 或根空间
    let mut cur = parent_deformer_idx;
    let mut p0 = origin;
    let mut p_up = Vec2::new(origin.x, origin.y + 0.01);
    let mut passed_warp = false;
    let mut anc_world = Affine2D::IDENTITY;
    let mut guard = 0usize;

    while cur >= 0 && (cur as usize) < m.deformers.len() && guard < 64 {
        guard += 1;
        let def = &m.deformers[cur as usize];
        match def.kind {
            DeformerKind::Warp => {
                if def.specific_idx >= 0
                    && let Some(Some(w)) = warps.get(def.specific_idx as usize)
                {
                    p0 = eval_warp_point(w, p0);
                    p_up = eval_warp_point(w, p_up);
                    passed_warp = true;
                }
                cur = def.parent_deformer_idx;
            }
            DeformerKind::Rotation => {
                if def.specific_idx >= 0
                    && let Some(r) = rots.get(def.specific_idx as usize)
                {
                    anc_world = r.world;
                }
                break;
            }
        }
    }

    let warp_tilt_deg = if passed_warp {
        let du = Vec2::new(p_up.x - p0.x, p_up.y - p0.y);
        if du.length() > 1e-6 {
            du.y.atan2(du.x).to_degrees() - 90.0
        } else {
            0.0
        }
    } else {
        0.0
    };

    let local = Affine2D::from_trs(p0.x, p0.y, warp_tilt_deg + local_rot_deg, sx, sy);
    anc_world.mul(local)
}

fn transform_points_through_deformers(
    m: &Moc3Model,
    parent_deformer_idx: i32,
    verts: &mut [Vec2],
    warps: &[Option<EvaluatedWarp>],
    rots: &[EvaluatedRotation],
) {
    let mut cur = parent_deformer_idx;
    let mut guard = 0usize;
    while cur >= 0 && (cur as usize) < m.deformers.len() && guard < 64 {
        guard += 1;
        let def = &m.deformers[cur as usize];
        match def.kind {
            DeformerKind::Warp => {
                if def.specific_idx >= 0
                    && let Some(Some(w)) = warps.get(def.specific_idx as usize)
                {
                    for p in verts.iter_mut() {
                        *p = eval_warp_point(w, *p);
                    }
                }
                cur = def.parent_deformer_idx;
            }
            DeformerKind::Rotation => {
                if def.specific_idx >= 0
                    && let Some(r) = rots.get(def.specific_idx as usize)
                {
                    for p in verts.iter_mut() {
                        *p = r.world.transform_point(*p);
                    }
                }
                break;
            }
        }
    }
}

// 对单点求值 WarpDeformer 网格变形（支持 Cubism 3.3+ 双线性网格与 3.0 三次贝塞尔面片）
fn eval_warp_point(w: &EvaluatedWarp, uv: Vec2) -> Vec2 {
    if w.rows == 0 || w.cols == 0 || w.vertices.is_empty() {
        return uv;
    }
    let fx = uv.x * w.cols as f32;
    let fy = uv.y * w.rows as f32;
    let c = (fx.floor() as isize).clamp(0, w.cols as isize - 1) as usize;
    let r = (fy.floor() as isize).clamp(0, w.rows as isize - 1) as usize;
    let tx = fx - c as f32;
    let ty = fy - r as f32;

    let quad_len = (w.rows + 1) * (w.cols + 1);
    if w.vertices.len() == quad_len {
        let stride = w.cols + 1;
        let p00 = w.vertices[r * stride + c];
        let p10 = w.vertices[r * stride + c + 1];
        let p01 = w.vertices[(r + 1) * stride + c];
        let p11 = w.vertices[(r + 1) * stride + c + 1];
        let top = p00.lerp(p10, tx);
        let bot = p01.lerp(p11, tx);
        return top.lerp(bot, ty);
    }

    let bezier_cols = 3 * w.cols + 1;
    let bezier_rows = 3 * w.rows + 1;
    if w.vertices.len() == bezier_rows * bezier_cols {
        let bx = bernstein3(tx);
        let by = bernstein3(ty);
        let mut acc = Vec2::ZERO;
        for j in 0..4 {
            let row_off = (3 * r + j) * bezier_cols + 3 * c;
            for i in 0..4 {
                let p = w.vertices[row_off + i];
                let k = bx[i] * by[j];
                acc.x += p.x * k;
                acc.y += p.y * k;
            }
        }
        return acc;
    }

    uv
}

fn bernstein3(t: f32) -> [f32; 4] {
    let inv = 1.0 - t;
    let inv2 = inv * inv;
    let t2 = t * t;
    [inv2 * inv, 3.0 * inv2 * t, 3.0 * inv * t2, t2 * t]
}
