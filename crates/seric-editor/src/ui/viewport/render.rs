// 视口图形绘制：背景网格、核心渲染批次、洋葱皮、八面体骨骼、Gizmo 与网格/遮罩叠加层

use super::draw_util::{draw_dashed_line, draw_select_box};
use super::gl_batch::{GlBatchRenderer, GlFrameData, GlOverlayFrameData, GlSlotOverlayItem};
use super::interaction::compute_slot_screen_geom;
use super::world_to_screen;
use crate::app::{AxisConstraint, SelectMode, SericApp, TransformTool, WorkMode};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2};
use seric_core::{Constraint, Vec2 as CoreVec2};
use std::sync::Arc;

// 自适应背景亮度的视口主副网格与 X/Y 坐标轴
pub(super) fn draw_viewport_grid(painter: &egui::Painter, rect: Rect, pan: Vec2, zoom: f32, bg_gray: u8) {
    let minor = (25.0 * zoom).max(12.0);
    let major = minor * 4.0;
    let origin = rect.center() + pan;

    let draw_lines = |step: f32, stroke: Stroke| {
        let start_x = rect.left() + (origin.x - rect.left()).rem_euclid(step);
        let mut x = start_x;
        while x < rect.right() {
            painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], stroke);
            x += step;
        }
        let start_y = rect.top() + (origin.y - rect.top()).rem_euclid(step);
        let mut y = start_y;
        while y < rect.bottom() {
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], stroke);
            y += step;
        }
    };

    let (minor_g, major_g) = if bg_gray > 140 {
        (bg_gray.saturating_sub(14), bg_gray.saturating_sub(28))
    } else {
        (bg_gray.saturating_add(12), bg_gray.saturating_add(24))
    };
    draw_lines(minor, Stroke::new(1.0_f32, Color32::from_rgb(minor_g, minor_g, minor_g)));
    draw_lines(major, Stroke::new(1.0_f32, Color32::from_rgb(major_g, major_g, major_g)));

    painter.line_segment(
        [Pos2::new(rect.left(), origin.y), Pos2::new(rect.right(), origin.y)],
        Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(220, 82, 82, 165)),
    );
    painter.line_segment(
        [Pos2::new(origin.x, rect.top()), Pos2::new(origin.x, rect.bottom())],
        Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(112, 184, 76, 165)),
    );
}

// 通过 OpenGL 自定义着色器按 RenderCommand 批次渲染主骨架及全部可见场景附加骨架
pub(super) fn draw_core_batches(painter: &egui::Painter, rect: Rect, app: &SericApp) {
    if let Ok(renderer) = app.gl_renderer.lock() && let Some(error) = &renderer.error {
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, error, egui::FontId::proportional(14.0), crate::ui::theme::palette().text_primary);
        return;
    }

    // 先绘制场景中的附加对照骨架，按相对世界偏移定位，确保主编辑骨架始终居中对齐操纵杆
    for sec in &app.scene.secondary {
        if !sec.visible || sec.document.instance.commands.is_empty() || sec.document.instance.vertices.is_empty() {
            continue;
        }
        let rel = sec.offset - app.scene.active_offset;
        let sec_pan = app.view.pan + Vec2::new(rel.x * app.view.zoom, -rel.y * app.view.zoom);
        let frame = GlFrameData {
            revision: None,
            vertices: Arc::clone(&sec.document.instance.vertices),
            indices: sec.document.instance.indices.clone(),
            commands: sec.document.instance.commands.clone(),
            dark_colors: sec.document.instance.command_dark_colors.clone(),
            tex_gen: sec.document.textures.generation(),
            pma_textures: sec.document.textures.snapshot_pma(),
            rect,
            pan: sec_pan,
            zoom: app.view.zoom,
        };
        let cb = GlBatchRenderer::make_paint_callback(Arc::clone(&app.gl_renderer), frame);
        painter.add(Shape::Callback(cb));

        let anchor = world_to_screen(rect, sec_pan, app.view.zoom, 0.0, 0.0);
        painter.text(
            Pos2::new(anchor.x, anchor.y + 14.0),
            egui::Align2::CENTER_TOP,
            format!("● {}", sec.document.skeleton.name),
            egui::FontId::proportional(10.5),
            crate::ui::theme::palette().text_muted,
        );
    }

    if app.document.instance.commands.is_empty() || app.document.instance.vertices.is_empty() {
        return;
    }
    let has_secondary = app.scene.secondary.iter().any(|s| s.visible);
    let (revision, vertices, commands) = if app.view.overdraw_heatmap {
        // 过绘热力图模式：所有批次改用叠加混合与低透明度暖色，重叠层数越多越亮红
        let heat_verts: Vec<seric_core::RenderVertex> = app
            .document
            .instance
            .vertices
            .iter()
            .map(|&v| seric_core::RenderVertex {
                r: 0.48,
                g: 0.14,
                b: 0.04,
                a: 0.28,
                ..v
            })
            .collect();
        let heat_cmds: Vec<seric_core::RenderCommand> = app
            .document
            .instance
            .commands
            .iter()
            .map(|&c| seric_core::RenderCommand {
                blend_mode: seric_core::BlendMode::Additive as u32,
                ..c
            })
            .collect();
        (None, Arc::new(heat_verts), Arc::new(heat_cmds))
    } else {
        (
            if has_secondary { None } else { Some(app.document.instance.render_revision) },
            Arc::clone(&app.document.instance.vertices),
            app.document.instance.commands.clone(),
        )
    };
    let frame = GlFrameData {
        revision,
        vertices,
        indices: app.document.instance.indices.clone(),
        commands,
        dark_colors: app.document.instance.command_dark_colors.clone(),
        tex_gen: app.document.textures.generation(),
        pma_textures: app.document.textures.snapshot_pma(),
        rect,
        pan: app.view.pan,
        zoom: app.view.zoom,
    };
    let cb = GlBatchRenderer::make_paint_callback(Arc::clone(&app.gl_renderer), frame);
    painter.add(Shape::Callback(cb));
}

// 以 Spine 风格纤细轮廓与高对比暗边绘制骨骼与关节点（O(N) 预建角色表 + 视口剔除 + 选中/悬停置顶）
pub(super) fn draw_armature_bones(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hovered_bone: Option<usize>,
) {
    let bone_count = app.document.skeleton.bones.len();
    let eff_hidden = app.effective_hidden_bones();
    const FLAG_MULTI: u8 = 1 << 0;
    const FLAG_IK: u8 = 1 << 1;
    const FLAG_PHYS: u8 = 1 << 2;

    let mut flags = vec![0u8; bone_count];
    for &b in &app.selection.selected_bones {
        if b < bone_count {
            flags[b] |= FLAG_MULTI;
        }
    }
    for (ci, c) in app.document.skeleton.constraints.iter().enumerate() {
        match c {
            Constraint::Ik(ik) => {
                let (mix, _, _, _, _) = app.effective_ik_state(ci, ik);
                if mix > 0.01 {
                    for &cb in &ik.bones {
                        if cb < bone_count {
                            flags[cb] |= FLAG_IK;
                        }
                    }
                }
            }
            Constraint::Physics(p)
                if p.bone_index < bone_count => {
                    flags[p.bone_index] |= FLAG_PHYS;
                }
            _ => {}
        }
    }

    let cull = rect.expand(48.0);
    let mut visible: Vec<(u8, usize, super::BoneGlyph)> = Vec::with_capacity(bone_count.min(256));
    for (idx, bone) in app.document.skeleton.bones.iter().enumerate() {
        if eff_hidden.get(idx).copied().unwrap_or(false) {
            continue;
        }
        let Some(&world) = app.document.instance.world_transforms.get(idx) else {
            continue;
        };
        let glyph = super::BoneGlyph::new(app, rect, world, bone.length);
        let has_ctrl_shape = bone
            .control
            .as_ref()
            .is_some_and(|c| c.shape != seric_core::BoneControlShape::Bone);
        let ctrl_r = bone
            .control
            .as_ref()
            .filter(|c| c.shape != seric_core::BoneControlShape::Bone)
            .map(|c| super::control_bone_draw::control_screen_radius(app, c.size) + 18.0)
            .unwrap_or(0.0);
        // 视口外骨骼直接跳过，避免大骨架场景提交不可见图元
        if !cull.intersects(
            Rect::from_two_pos(glyph.head, glyph.tip)
                .expand(glyph.wing.max(glyph.head_r + 6.0).max(ctrl_r)),
        ) {
            continue;
        }
        let is_primary = idx == app.selection.selected_bone;
        let f = flags[idx];
        let is_multi = !is_primary && (f & FLAG_MULTI) != 0;
        let is_hovered = hovered_bone == Some(idx);
        let prio = if is_hovered {
            5
        } else if is_primary {
            4
        } else if is_multi {
            3
        } else if has_ctrl_shape {
            2
        } else if (f & (FLAG_IK | FLAG_PHYS)) != 0 {
            1
        } else {
            0
        };
        visible.push((prio, idx, glyph));
    }
    // 普通骨骼在下，IK/物理、多选、主选、悬停骨骼逐层置顶，防止活动骨骼被子骨或邻骨压盖
    visible.sort_by_key(|(prio, _, _)| *prio);

    let width_sqrt = app.config.bone_width_scale.sqrt();
    let fill_base = app.config.bone_fill_alpha;
    let contrast_rim = app.config.bone_contrast_outline;

    for (_, idx, glyph) in visible {
        let bone = &app.document.skeleton.bones[idx];
        let (head, tail) = (glyph.head, glyph.tip);
        let is_primary = idx == app.selection.selected_bone;
        let f = flags[idx];
        let is_multi = !is_primary && (f & FLAG_MULTI) != 0;
        let is_ik_driven = (f & FLAG_IK) != 0;
        let is_physics = (f & FLAG_PHYS) != 0;
        let is_dirty = app.document.dirty_bones.contains_key(&idx);
        let hovered = hovered_bone == Some(idx) && !is_primary && !is_multi;
        let hovered_any = hovered_bone == Some(idx);
        let alpha_scale = bone_editor_alpha_scale(app, idx, is_primary, is_multi, hovered_any);

        // 绘制父子分离骨骼之间的层级虚线
        if let Some(p_idx) = bone.parent
            && p_idx < bone_count
            && !eff_hidden[p_idx]
            && let Some(&p_world) = app.document.instance.world_transforms.get(p_idx)
        {
            let p_bone = &app.document.skeleton.bones[p_idx];
            let p_anchor_w = if p_bone.length > 1.0 {
                p_world.transform_point(CoreVec2::new(p_bone.length, 0.0))
            } else {
                CoreVec2::new(p_world.tx, p_world.ty)
            };
            let p_anchor = world_to_screen(rect, app.view.pan, app.view.zoom, p_anchor_w.x, p_anchor_w.y);
            let gap = p_anchor.distance(head);
            let rel_active = is_primary || is_multi || hovered_any || p_idx == app.selection.selected_bone;
            if gap > 5.0 && (rel_active || gap < 220.0) {
                let link_col = scale_alpha(
                    if rel_active {
                        Color32::from_rgba_unmultiplied(248, 194, 96, 190)
                    } else {
                        Color32::from_rgba_unmultiplied(166, 182, 206, 86)
                    },
                    alpha_scale,
                );
                draw_dashed_line(
                    painter,
                    p_anchor,
                    head,
                    Stroke::new(if rel_active { 1.15_f32 } else { 0.85_f32 }, link_col),
                    4.0,
                    3.5,
                );
                if rel_active {
                    painter.circle_filled(p_anchor, 2.0, link_col);
                }
            }
        }

        let custom_rgb = bone
            .control
            .as_ref()
            .and_then(|c| c.color)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b));
        let (stroke_rgb, fill_rgb, fill_mul, base_stroke_w) = if is_primary {
            let aw = theme::palette().accent_warm;
            (aw, Color32::from_rgb(246, 178, 74), 1.35_f32, 1.55_f32)
        } else if is_multi {
            (
                Color32::from_rgb(252, 212, 86),
                Color32::from_rgb(244, 196, 62),
                1.15_f32,
                1.35_f32,
            )
        } else if hovered {
            (
                Color32::from_rgb(112, 234, 255),
                Color32::from_rgb(76, 208, 255),
                1.25_f32,
                1.35_f32,
            )
        } else if let Some(col) = custom_rgb {
            (col, col, 0.95_f32, 1.25_f32)
        } else if is_ik_driven {
            (
                Color32::from_rgb(56, 228, 198),
                Color32::from_rgb(38, 198, 170),
                0.92_f32,
                1.15_f32,
            )
        } else if is_physics {
            (
                Color32::from_rgb(86, 174, 255),
                Color32::from_rgb(60, 142, 246),
                0.92_f32,
                1.15_f32,
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(216, 226, 240, 238),
                Color32::from_rgb(148, 164, 188),
                0.78_f32,
                1.0_f32,
            )
        };

        let stroke_color = scale_alpha(stroke_rgb, alpha_scale);
        let fill_a = ((fill_base * fill_mul).clamp(0.0, 0.85) * 255.0).round() as u8;
        let fill_color = scale_alpha(
            Color32::from_rgba_unmultiplied(fill_rgb.r(), fill_rgb.g(), fill_rgb.b(), fill_a),
            alpha_scale,
        );
        let rim_color = scale_alpha(Color32::from_rgba_unmultiplied(10, 14, 20, 218), alpha_scale);

        // 极微小未选中骨骼快速 LOD（仍保留暗边，避免在浅色图像上消失）
        if bone.length > 0.5 && glyph.screen_len < 4.0 && !is_primary && !is_multi && !hovered_any && !is_dirty {
            if contrast_rim {
                painter.circle_filled(head, 2.7, rim_color);
            }
            painter.circle_filled(head, 1.8, stroke_color);
            continue;
        }

        let stroke_w = (base_stroke_w * width_sqrt).clamp(0.85, 2.2);

        // 绘制控制骨的位移滑轨 / 2D 边界框 / 旋转限位扇形
        if let Some(ctrl) = &bone.control
            && ctrl.limits.is_active()
        {
            let parent_world = bone
                .parent
                .and_then(|p| app.document.instance.world_transforms.get(p).copied())
                .unwrap_or(seric_core::Affine2D::IDENTITY);
            super::control_bone_draw::draw_bone_limit_overlay(
                app,
                painter,
                rect,
                bone,
                ctrl,
                head,
                parent_world,
                stroke_rgb,
                is_primary || is_multi || hovered_any,
                alpha_scale,
            );
        }

        // 控制骨采用专属视口造型绘制（圆环 / 菱形 / 方框 / 十字靶 / 滑块）
        if let Some(ctrl) = &bone.control
            && ctrl.shape != seric_core::BoneControlShape::Bone
        {
            let world = app
                .document
                .instance
                .world_transforms
                .get(idx)
                .copied()
                .unwrap_or(seric_core::Affine2D::IDENTITY);
            super::control_bone_draw::draw_control_bone_shape(
                app,
                painter,
                head,
                world,
                ctrl,
                stroke_color,
                fill_color,
                rim_color,
                (stroke_w * 1.15).clamp(1.2, 2.6),
                contrast_rim,
                is_primary || is_multi || hovered_any,
                is_dirty,
                scale_alpha(theme::AUTO_KEY_RED, alpha_scale),
            );
            continue;
        }

        // Spine 风格纤细锥形骨身：先画暗色高对比外描边，再画半透明骨身与高亮内边
        if glyph.has_length {
            let dir = tail - head;
            let u = dir / glyph.screen_len;
            let perp = Vec2::new(-u.y, u.x);
            let shoulder = head + u * (glyph.screen_len * super::BoneGlyph::SHOULDER_T);
            let poly = vec![head, shoulder + perp * glyph.wing, tail, shoulder - perp * glyph.wing];
            if contrast_rim {
                painter.add(Shape::convex_polygon(
                    poly.clone(),
                    Color32::TRANSPARENT,
                    Stroke::new(stroke_w + 1.8, rim_color),
                ));
            }
            painter.add(Shape::convex_polygon(poly, fill_color, Stroke::new(stroke_w, stroke_color)));
        }

        let head_r = if is_primary {
            (glyph.head_r * 1.38).clamp(2.8, 7.0)
        } else if is_multi || hovered_any {
            (glyph.head_r * 1.22).clamp(2.4, 6.2)
        } else {
            glyph.head_r
        };

        // 零长度点状骨骼绘制 Spine 风格十字准星刻度，避免根骨/辅助点骨难以发现与点击
        if !glyph.has_length {
            let tick = head_r + 3.2;
            let h_seg = [Pos2::new(head.x - tick, head.y), Pos2::new(head.x + tick, head.y)];
            let v_seg = [Pos2::new(head.x, head.y - tick), Pos2::new(head.x, head.y + tick)];
            if contrast_rim {
                painter.line_segment(h_seg, Stroke::new(stroke_w + 1.6, rim_color));
                painter.line_segment(v_seg, Stroke::new(stroke_w + 1.6, rim_color));
            }
            painter.line_segment(h_seg, Stroke::new(stroke_w, stroke_color));
            painter.line_segment(v_seg, Stroke::new(stroke_w, stroke_color));
        }

        // 关节枢轴圆点（双层暗边 + 彩色外环 + 精细内芯，去掉末端多余圆环以免与子骨头部重叠）
        if contrast_rim {
            painter.circle_filled(head, head_r + 1.15, rim_color);
        }
        painter.circle_filled(head, head_r, stroke_color);
        if is_primary || is_multi || hovered_any || head_r >= 2.3 {
            let core_r = (head_r * 0.52).clamp(0.9, 3.2);
            painter.circle_filled(
                head,
                core_r,
                scale_alpha(Color32::from_rgba_unmultiplied(18, 22, 30, 235), alpha_scale),
            );
            if is_primary || is_multi || hovered_any {
                painter.circle_filled(
                    head,
                    (core_r * 0.5).clamp(0.55, 1.7),
                    scale_alpha(Color32::from_rgba_unmultiplied(255, 250, 240, 240), alpha_scale),
                );
            }
        }

        // 未写入关键帧的脏修改骨骼用醒目红环提醒
        if is_dirty {
            painter.circle_stroke(
                head,
                head_r + 2.8,
                Stroke::new(1.5_f32, scale_alpha(theme::AUTO_KEY_RED, alpha_scale)),
            );
        }
    }
}

// 计算骨骼在视口中的综合透明系数（结合常规不透明度、X-Ray 骨骼虚化与编辑/权重态自动淡化）
fn bone_editor_alpha_scale(
    app: &SericApp,
    bone_idx: usize,
    is_primary: bool,
    is_multi: bool,
    hovered: bool,
) -> f32 {
    if hovered {
        return 1.0;
    }
    let normal_alpha = app.config.bone_alpha;
    let mut scale = if is_primary {
        (normal_alpha + 0.15).min(1.0)
    } else if is_multi {
        (normal_alpha + 0.10).min(1.0)
    } else {
        normal_alpha
    };
    if app.view.bone_fade {
        let fade = app.view.bone_opacity.clamp(0.08, 1.0);
        let fade_eff = if is_primary || is_multi {
            (fade + 0.42).min(1.0)
        } else {
            fade
        };
        scale *= fade_eff;
    }
    if app.view.fade_inactive {
        match app.work_mode() {
            WorkMode::MeshEdit => {
                scale *= app.view.inactive_opacity.clamp(0.08, 0.85);
            }
            WorkMode::WeightPaint => {
                if bone_idx != app.mesh.weight_paint_bone && !is_multi {
                    scale *= app.view.inactive_opacity.clamp(0.08, 0.85);
                }
            }
            WorkMode::Setup | WorkMode::Animate => {}
        }
    }
    scale
}

// 按虚化系数缩放颜色透明度
#[inline]
fn scale_alpha(col: Color32, factor: f32) -> Color32 {
    if (factor - 1.0).abs() <= 1e-3 {
        return col;
    }
    let a = ((col.a() as f32) * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a)
}

// 以 Spine 风格绘制选中图像的非透明像素高亮与悬停非透明轮廓描边（不显示透明留白外框）
pub(super) fn draw_selected_slots_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hovered_slot: Option<usize>,
) {
    let ppp = painter.ctx().pixels_per_point().max(1.0);
    let slot_ranges = app.document.instance.slot_ranges();
    let vertices = &app.document.instance.vertices;
    let indices = &app.document.instance.indices;
    let mut overlay_items: Vec<GlSlotOverlayItem> = Vec::new();

    // 构造单个插槽的 GPU 非透明轮廓高亮项（自动计算该槽 UV 边界防图集邻图串色）
    let mut push_slot_overlay = |slot_idx: usize, fill_color: [f32; 4], outline_color: [f32; 4], outline_pt: f32| {
        let Some(&[offset, count]) = slot_ranges.get(slot_idx) else {
            return;
        };
        if count == 0 {
            return;
        }
        let texture_id = match app.document.instance.resolve_attachment(&app.document.skeleton, slot_idx) {
            Some(seric_core::Attachment::Region(r)) => r.texture_id,
            Some(seric_core::Attachment::Mesh(m)) => m.texture_id,
            _ => return,
        };
        let end = (offset as usize + count as usize).min(indices.len());
        let mut min_u = f32::INFINITY;
        let mut min_v = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for &vi in &indices[offset as usize..end] {
            if let Some(v) = vertices.get(vi as usize) {
                min_u = min_u.min(v.u);
                min_v = min_v.min(v.v);
                max_u = max_u.max(v.u);
                max_v = max_v.max(v.v);
            }
        }
        if !min_u.is_finite() {
            return;
        }
        // 外延扩补网格可能含越界 UV，将轮廓采样范围收口在有效贴图 [0,1] 内防止边缘拖影
        let uv_bounds = [
            min_u.clamp(0.0, 1.0),
            min_v.clamp(0.0, 1.0),
            max_u.clamp(0.0, 1.0),
            max_v.clamp(0.0, 1.0),
        ];
        overlay_items.push(GlSlotOverlayItem {
            index_offset: offset,
            index_count: count,
            texture_id,
            uv_bounds,
            fill_color,
            outline_color,
            outline_px: outline_pt * ppp,
        });
    };

    // 1. 选中图像：非透明像素整体 Spine 风格高亮 + 轮廓描边（编辑/权重/动画变形模式下不遮挡线框原色）
    if !app.is_mesh_viewport_active() {
        for &si in &app.selection.selected_slots {
            let is_primary = app.selection.selected_slot == Some(si);
            let is_also_hovered = hovered_slot == Some(si);
            let (fill, outline, width) = if is_primary {
                (
                    [0.36, 0.94, 0.86, 0.28],
                    if is_also_hovered { [0.76, 1.0, 0.96, 1.0] } else { [0.28, 0.96, 0.86, 0.96] },
                    if is_also_hovered { 2.3 } else { 2.0 },
                )
            } else {
                (
                    [0.42, 0.78, 0.98, 0.20],
                    if is_also_hovered { [0.78, 0.94, 1.0, 1.0] } else { [0.42, 0.78, 0.98, 0.92] },
                    if is_also_hovered { 2.1 } else { 1.7 },
                )
            };
            push_slot_overlay(si, fill, outline, width);
        }
    }

    // 2. 鼠标悬停未选中图像：紧贴非透明像素轮廓绘制清晰描边 + 轻微提亮
    if let Some(hsi) = hovered_slot
        && !app.selection.selected_slots.contains(&hsi)
    {
        push_slot_overlay(
            hsi,
            [0.86, 0.98, 1.0, 0.08],
            [0.52, 0.94, 1.0, 0.95],
            1.85,
        );
    }

    if !overlay_items.is_empty() {
        let has_secondary = app.scene.secondary.iter().any(|s| s.visible);
        let frame = GlOverlayFrameData {
            revision: if has_secondary { None } else { Some(app.document.instance.render_revision) },
            vertices: Arc::clone(&app.document.instance.vertices),
            indices: Arc::clone(&app.document.instance.indices),
            items: overlay_items,
            tex_gen: app.document.textures.generation(),
            pma_textures: app.document.textures.snapshot_pma(),
            rect,
            pan: app.view.pan,
            zoom: app.view.zoom,
        };
        let cb = GlBatchRenderer::make_overlay_callback(Arc::clone(&app.gl_renderer), frame);
        painter.add(Shape::Callback(cb));
    }

    // 3. 主选图像到所属骨骼枢轴的细虚线连接（锚定在非透明可见画面中心，不落在透明留白上）
    if !app.is_mesh_viewport_active()
        && let Some(si) = app.selection.selected_slot
        && let Some(geom) = compute_slot_screen_geom(app, rect, si)
        && let Some(slot) = app.document.skeleton.slots.get(si)
        && let Some(&bw) = app.document.instance.world_transforms.get(slot.bone_index)
    {
        let accent = Color32::from_rgb(76, 232, 208);
        let bone_pos = world_to_screen(rect, app.view.pan, app.view.zoom, bw.tx, bw.ty);
        let center = geom.opaque_aabb.center();
        if bone_pos.distance(center) > 6.0 {
            draw_dashed_line(
                painter,
                bone_pos,
                center,
                Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(76, 232, 208, 165)),
                4.0,
                3.0,
            );
        }
        painter.circle_filled(bone_pos, 3.0, accent);
        painter.circle_filled(center, 2.5, accent);
    }
}

// 绘制 IK 目标靶标与牵引虚线、物理弹簧偏移可视化
pub(super) fn draw_constraints_overlay(painter: &egui::Painter, rect: Rect, app: &SericApp) {
    let eff_hidden = app.effective_hidden_bones();
    let mut phys_idx = 0usize;
    for (ci, c) in app.document.skeleton.constraints.iter().enumerate() {
        match c {
            Constraint::Ik(ik) => {
                if eff_hidden.get(ik.target_bone).copied().unwrap_or(false) {
                    continue;
                }
                let Some(&tgt_w) = app.document.instance.world_transforms.get(ik.target_bone) else {
                    continue;
                };
                let (eff_mix, _, _, _, _) = app.effective_ik_state(ci, ik);
                let tgt_pos = world_to_screen(rect, app.view.pan, app.view.zoom, tgt_w.tx, tgt_w.ty);
                let related = app.is_bone_selected(ik.target_bone)
                    || ik.bones.iter().any(|&b| app.is_bone_selected(b))
                    || app.view.active_ik_redirect.is_some_and(|(_, _, rci)| rci == ci);
                let col = if !ik.enabled {
                    Color32::from_rgba_unmultiplied(128, 134, 146, 95)
                } else if related {
                    Color32::from_rgb(76, 236, 206)
                } else if eff_mix > 0.01 {
                    Color32::from_rgba_unmultiplied(76, 220, 198, 175)
                } else {
                    Color32::from_rgba_unmultiplied(150, 158, 170, 110)
                };

                // 绘制末端骨骼尖端到目标骨的牵引虚线
                if let Some(&end_b) = ik.bones.last()
                    && let Some(&end_w) = app.document.instance.world_transforms.get(end_b)
                {
                    let len = app.document.skeleton.bones.get(end_b).map(|b| b.length).unwrap_or(16.0);
                    let tip_w = end_w.transform_point(CoreVec2::new(len.max(12.0), 0.0));
                    let tip_pos = world_to_screen(rect, app.view.pan, app.view.zoom, tip_w.x, tip_w.y);
                    draw_dashed_line(
                        painter,
                        tip_pos,
                        tgt_pos,
                        Stroke::new(if related { 1.8_f32 } else { 1.1_f32 }, col),
                        6.0,
                        4.0,
                    );
                }

                // 绘制 IK 目标骨专属十字菱形准星靶标
                let r = if related { 9.5 } else { 7.2 };
                let diamond = vec![
                    Pos2::new(tgt_pos.x, tgt_pos.y - r),
                    Pos2::new(tgt_pos.x + r, tgt_pos.y),
                    Pos2::new(tgt_pos.x, tgt_pos.y + r),
                    Pos2::new(tgt_pos.x - r, tgt_pos.y),
                ];
                painter.add(Shape::closed_line(diamond, Stroke::new(if related { 1.9_f32 } else { 1.3_f32 }, col)));
                let arm = r + 3.5;
                painter.line_segment(
                    [Pos2::new(tgt_pos.x - arm, tgt_pos.y), Pos2::new(tgt_pos.x + arm, tgt_pos.y)],
                    Stroke::new(1.1_f32, col),
                );
                painter.line_segment(
                    [Pos2::new(tgt_pos.x, tgt_pos.y - arm), Pos2::new(tgt_pos.x, tgt_pos.y + arm)],
                    Stroke::new(1.1_f32, col),
                );
                if related {
                    painter.text(
                        Pos2::new(tgt_pos.x + 12.0, tgt_pos.y - 12.0),
                        egui::Align2::LEFT_CENTER,
                        format!("IK · {} ({:.0}%)", ik.name, eff_mix * 100.0),
                        egui::FontId::proportional(10.5),
                        col,
                    );
                }
            }
            Constraint::Physics(phy) => {
                let st = app.document.instance.physics_states.get(phys_idx).copied();
                phys_idx += 1;
                if eff_hidden.get(phy.bone_index).copied().unwrap_or(false) {
                    continue;
                }
                let Some(&w) = app.document.instance.world_transforms.get(phy.bone_index) else {
                    continue;
                };
                let eff_phy = app.effective_physics_state(ci, phy);
                if !app.document.instance.physics_enabled || !phy.enabled || eff_phy.mix <= 1e-4 {
                    continue;
                }
                let len = app.document.skeleton.bones.get(phy.bone_index).map(|b| b.length).unwrap_or(24.0);
                let tip_w = w.transform_point(CoreVec2::new(len.max(14.0), 0.0));
                let tip_pos = world_to_screen(rect, app.view.pan, app.view.zoom, tip_w.x, tip_w.y);
                let active_sel = app.is_bone_selected(phy.bone_index);
                let col = if active_sel {
                    Color32::from_rgb(122, 194, 255)
                } else {
                    Color32::from_rgba_unmultiplied(122, 184, 255, 145)
                };
                painter.circle_stroke(tip_pos, if active_sel { 5.8 } else { 4.2 }, Stroke::new(1.3_f32, col));
                if let Some(st) = st
                    && (st.last_applied_rot.abs() > 0.4 || st.last_applied_dx.abs() > 0.4 || st.last_applied_dy.abs() > 0.4)
                {
                    let rest_rad = (w.world_rotation_deg() - st.last_applied_rot).to_radians();
                    let rest_tip_w = CoreVec2::new(
                        w.tx - st.last_applied_dx + rest_rad.cos() * len.max(14.0),
                        w.ty - st.last_applied_dy + rest_rad.sin() * len.max(14.0),
                    );
                    let rest_pos = world_to_screen(rect, app.view.pan, app.view.zoom, rest_tip_w.x, rest_tip_w.y);
                    draw_dashed_line(painter, rest_pos, tip_pos, Stroke::new(1.2_f32, col), 3.0, 3.0);
                }
                // 选中物理骨骼时实时绘制合成风向矢量箭头，便于调风向罗盘时在视口直观确认吹向
                if active_sel {
                    let wr = eff_phy.wind_angle.to_radians();
                    let gwr = app.document.instance.physics_wind_angle_deg.to_radians();
                    let wx = eff_phy.wind * wr.cos() + app.document.instance.physics_wind_offset * gwr.cos();
                    let wy = eff_phy.wind * wr.sin() + app.document.instance.physics_wind_offset * gwr.sin();
                    let wmag = (wx * wx + wy * wy).sqrt();
                    if wmag > 0.04 {
                        let base = world_to_screen(rect, app.view.pan, app.view.zoom, w.tx, w.ty);
                        let dir = Vec2::new(wx / wmag, -wy / wmag);
                        let arrow_len = (16.0 + wmag * 14.0).clamp(18.0, 56.0);
                        let start = base + Vec2::new(0.0, -14.0);
                        let end = start + dir * arrow_len;
                        let wcol = Color32::from_rgba_unmultiplied(92, 224, 248, 220);
                        painter.line_segment([start, end], Stroke::new(1.8_f32, wcol));
                        let perp = Vec2::new(-dir.y, dir.x);
                        painter.line_segment([end, end - dir * 6.5 + perp * 3.8], Stroke::new(1.6_f32, wcol));
                        painter.line_segment([end, end - dir * 6.5 - perp * 3.8], Stroke::new(1.6_f32, wcol));
                    }
                }
            }
            _ => {}
        }
    }
}

// 绘制多选框选矩形（按骨骼/图像过滤模式区分主题色并附模式标签）
pub(super) fn draw_box_select_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    ui: &egui::Ui,
) {
    if let Some(start) = app.view.box_select_start
        && let Some(cur) = ui.input(|i| i.pointer.hover_pos())
    {
        let r = Rect::from_two_pos(start, cur);
        let (fill_col, border_col, tag) = match app.selection.select_mode {
            SelectMode::Both => (
                Color32::from_rgba_unmultiplied(82, 152, 240, 38),
                Color32::from_rgb(104, 178, 255),
                app.config.language.text("框选 · 骨+图", "Box · Both"),
            ),
            SelectMode::BonesOnly => (
                Color32::from_rgba_unmultiplied(240, 168, 72, 36),
                theme::palette().accent_warm,
                app.config.language.text("框选 · 仅骨骼", "Box · Bones"),
            ),
            SelectMode::ImagesOnly => (
                Color32::from_rgba_unmultiplied(68, 212, 190, 36),
                Color32::from_rgb(76, 232, 208),
                app.config.language.text("框选 · 仅图像", "Box · Images"),
            ),
        };
        draw_select_box(painter, r, fill_col, border_col);
        if r.width() > 28.0 && r.height() > 16.0 {
            let g = painter.layout_no_wrap(tag.to_string(), egui::FontId::proportional(10.5), Color32::WHITE);
            let badge = Rect::from_min_size(
                Pos2::new(r.left() + 4.0, (r.top() - 20.0).max(rect.top() + 4.0)),
                Vec2::new(g.size().x + 10.0, 17.0),
            );
            painter.rect_filled(badge, CornerRadius::same(3), Color32::from_rgba_unmultiplied(20, 24, 32, 224));
            painter.rect_stroke(badge, CornerRadius::same(3), Stroke::new(1.0_f32, border_col), egui::StrokeKind::Inside);
            painter.galley(
                Pos2::new(badge.left() + 5.0, badge.center().y - g.size().y * 0.5),
                g,
                Color32::WHITE,
            );
        }
    }
}

// 计算当前活动 Gizmo 的屏幕枢轴坐标与参考朝向角度
pub(super) fn active_gizmo_origin(app: &SericApp, rect: Rect) -> Option<(Pos2, f32)> {
    let image_target = (app.view.mode == crate::app::EditorMode::Setup)
        .then(|| app.selected_editable_image_slot())
        .flatten();
    if let Some(si) = image_target
        && let Some(geom) = compute_slot_screen_geom(app, rect, si)
    {
        let rot = match app.document.attachment(si) {
            Some(seric_core::Attachment::Region(r)) => {
                let bw = app
                    .document
                    .instance
                    .world_transforms
                    .get(app.document.skeleton.slots[si].bone_index)
                    .copied()
                    .unwrap_or(seric_core::Affine2D::IDENTITY);
                bw.world_rotation_deg() + r.rotation
            }
            _ => 0.0,
        };
        Some((geom.pivot, rot))
    } else {
        if !app.active_page().show_bones || app.selection.select_mode == SelectMode::ImagesOnly {
            return None;
        }
        let eff_hidden = app.effective_hidden_bones();
        if eff_hidden.get(app.selection.selected_bone).copied().unwrap_or(false) {
            return None;
        }
        let &world = app.document.instance.world_transforms.get(app.selection.selected_bone)?;
        Some((
            world_to_screen(rect, app.view.pan, app.view.zoom, world.tx, world.ty),
            world.world_rotation_deg(),
        ))
    }
}

// 检测光标是否命中当前活动 Gizmo 的中心或单轴手柄（X / Y / 自由）
pub(super) fn hit_test_active_gizmo(app: &SericApp, rect: Rect, pos: Pos2) -> Option<AxisConstraint> {
    if app.is_mesh_viewport_active() || app.view.tool == TransformTool::Select {
        return None;
    }
    let (origin, _) = active_gizmo_origin(app, rect)?;
    match app.view.tool {
        TransformTool::Select => None,
        TransformTool::Move | TransformTool::Scale | TransformTool::Shear => {
            if pos.distance(origin) <= 9.5 {
                return Some(AxisConstraint::None);
            }
            let reach = if app.view.tool == TransformTool::Move { 56.0 } else { 49.0 };
            let dx = pos.x - origin.x;
            let dy = origin.y - pos.y;
            let on_x = (9.0..=reach).contains(&dx) && dy.abs() <= 7.5;
            let on_y = (9.0..=reach).contains(&dy) && dx.abs() <= 7.5;
            if on_x && (!on_y || dy.abs() <= dx.abs()) {
                Some(AxisConstraint::X)
            } else if on_y {
                Some(AxisConstraint::Y)
            } else {
                None
            }
        }
        TransformTool::Rotate => {
            let d = pos.distance(origin);
            ((d - 46.0).abs() <= 7.0 || d <= 8.5).then_some(AxisConstraint::None)
        }
        TransformTool::Pose => {
            (pos.distance(origin) <= 22.0).then_some(AxisConstraint::None)
        }
    }
}

// 为当前选中对象（物体模式下的选中图像，或活动骨骼）绘制交互式移动/旋转/缩放 Gizmo
pub(super) fn draw_active_gizmo(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    highlight_axis: Option<AxisConstraint>,
) {
    let Some((origin, rot_deg)) = active_gizmo_origin(app, rect) else {
        return;
    };
    let hi_x = highlight_axis == Some(AxisConstraint::X);
    let hi_y = highlight_axis == Some(AxisConstraint::Y);
    let hi_free = highlight_axis == Some(AxisConstraint::None);
    let x_col = if hi_x { Color32::from_rgb(255, 168, 128) } else { theme::AXIS_X };
    let y_col = if hi_y { Color32::from_rgb(168, 248, 142) } else { theme::AXIS_Y };
    let center_col = if hi_free { Color32::from_rgb(255, 232, 126) } else { Color32::WHITE };

    match app.view.tool {
        TransformTool::Select => {}
        TransformTool::Move => {
            let x_end = origin + Vec2::new(48.0, 0.0);
            let y_end = origin + Vec2::new(0.0, -48.0);
            painter.line_segment([origin, x_end], Stroke::new(if hi_x { 3.0_f32 } else { 2.2_f32 }, x_col));
            painter.line_segment([origin, y_end], Stroke::new(if hi_y { 3.0_f32 } else { 2.2_f32 }, y_col));
            painter.add(Shape::convex_polygon(
                vec![x_end + Vec2::new(8.5, 0.0), x_end + Vec2::new(-2.0, -4.8), x_end + Vec2::new(-2.0, 4.8)],
                x_col,
                Stroke::NONE,
            ));
            painter.add(Shape::convex_polygon(
                vec![y_end + Vec2::new(0.0, -8.5), y_end + Vec2::new(-4.8, 2.0), y_end + Vec2::new(4.8, 2.0)],
                y_col,
                Stroke::NONE,
            ));
            painter.circle_stroke(origin, 7.0, Stroke::new(if hi_free { 2.1_f32 } else { 1.5_f32 }, center_col));
        }
        TransformTool::Rotate => {
            let ring_col = if hi_free {
                Color32::from_rgb(142, 206, 255)
            } else {
                Color32::from_rgba_unmultiplied(82, 148, 235, 210)
            };
            painter.circle_stroke(origin, 46.0, Stroke::new(if hi_free { 2.5_f32 } else { 1.8_f32 }, ring_col));
            let rad = rot_deg.to_radians();
            let arm = origin + Vec2::new(rad.cos() * 46.0, -rad.sin() * 46.0);
            painter.line_segment([origin, arm], Stroke::new(1.6_f32, theme::palette().accent_warm));
            painter.circle_filled(arm, 4.0, theme::AXIS_ROT);
        }
        TransformTool::Scale => {
            let x_end = origin + Vec2::new(44.0, 0.0);
            let y_end = origin + Vec2::new(0.0, -44.0);
            painter.line_segment([origin, x_end], Stroke::new(if hi_x { 2.8_f32 } else { 2.0_f32 }, x_col));
            painter.line_segment([origin, y_end], Stroke::new(if hi_y { 2.8_f32 } else { 2.0_f32 }, y_col));
            painter.rect_filled(Rect::from_center_size(x_end, Vec2::splat(if hi_x { 8.5 } else { 7.0 })), 1.0, x_col);
            painter.rect_filled(Rect::from_center_size(y_end, Vec2::splat(if hi_y { 8.5 } else { 7.0 })), 1.0, y_col);
            painter.rect_stroke(
                Rect::from_center_size(origin, Vec2::splat(10.0)),
                1.5,
                Stroke::new(if hi_free { 2.0_f32 } else { 1.4_f32 }, center_col),
                egui::StrokeKind::Inside,
            );
        }
        TransformTool::Shear => {
            let x_end = origin + Vec2::new(46.0, 0.0);
            let y_end = origin + Vec2::new(0.0, -46.0);
            painter.line_segment([origin, x_end], Stroke::new(if hi_x { 2.8_f32 } else { 2.0_f32 }, x_col));
            painter.line_segment([origin, y_end], Stroke::new(if hi_y { 2.8_f32 } else { 2.0_f32 }, y_col));
            let dx = if hi_x { 6.5 } else { 5.2 };
            let dy = if hi_y { 6.5 } else { 5.2 };
            painter.add(Shape::convex_polygon(
                vec![
                    x_end + Vec2::new(-dx, -dx * 0.6),
                    x_end + Vec2::new(dx * 1.3, -dx * 0.6),
                    x_end + Vec2::new(dx * 0.7, dx * 0.6),
                    x_end + Vec2::new(-dx * 1.3, dx * 0.6),
                ],
                x_col,
                Stroke::NONE,
            ));
            painter.add(Shape::convex_polygon(
                vec![
                    y_end + Vec2::new(-dy * 0.6, -dy * 1.3),
                    y_end + Vec2::new(dy * 0.6, -dy * 0.7),
                    y_end + Vec2::new(dy * 0.6, dy * 1.3),
                    y_end + Vec2::new(-dy * 0.6, dy * 0.7),
                ],
                y_col,
                Stroke::NONE,
            ));
            painter.circle_stroke(origin, 6.5, Stroke::new(1.5_f32, theme::KEY_YELLOW));
        }
        TransformTool::Pose => {
            let col = theme::palette().accent_warm;
            painter.circle_stroke(origin, 14.0, Stroke::new(if hi_free { 2.4_f32 } else { 1.8_f32 }, col));
            painter.circle_stroke(origin, 22.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110)));
            painter.line_segment([origin - Vec2::new(8.0, 0.0), origin + Vec2::new(8.0, 0.0)], Stroke::new(1.4_f32, col));
            painter.line_segment([origin - Vec2::new(0.0, 8.0), origin + Vec2::new(0.0, 8.0)], Stroke::new(1.4_f32, col));
        }
    }
}

// 绘制裁剪遮罩、路径附件、碰撞框与挂点标记叠加层（完整包含 FFD 实时形变与可拖拽控制点手柄）
pub(super) fn draw_special_overlays(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    hover_pos: Option<Pos2>,
) {
    let eff_hidden_bones = app.effective_hidden_bones();
    for (slot_idx, slot) in app.document.skeleton.slots.iter().enumerate() {
        if !slot.visible || app.is_slot_editor_hidden(slot_idx, &eff_hidden_bones) {
            continue;
        }
        let Some(att) = app.document.instance.resolve_attachment(&app.document.skeleton, slot_idx) else {
            continue;
        };
        let is_selected = app.selection.selected_slot == Some(slot_idx)
            || app.selection.selected_slots.contains(&slot_idx);
        let handles_active = !app.is_mesh_viewport_active()
            && app.view.modal_transform.is_none()
            && app.selection.selected_slot == Some(slot_idx);

        match att {
            seric_core::Attachment::Clipping(clip) if is_selected => {
                let Some(world_pts) = app.special_attachment_world_points(slot_idx) else {
                    continue;
                };
                let pts: Vec<Pos2> = world_pts
                    .iter()
                    .map(|&wp| world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y))
                    .collect();
                if pts.len() >= 3 {
                    let col = if clip.inverted {
                        Color32::from_rgb(245, 96, 178)
                    } else {
                        Color32::from_rgb(205, 110, 255)
                    };
                    if clip.inverted {
                        for wi in 0..pts.len() {
                            draw_dashed_line(painter, pts[wi], pts[(wi + 1) % pts.len()], Stroke::new(1.9_f32, col), 6.0, 4.0);
                        }
                        if let Some(&p0) = pts.first() {
                            painter.text(
                                Pos2::new(p0.x + 6.0, p0.y - 10.0),
                                egui::Align2::LEFT_BOTTOM,
                                "反向裁剪(挖空)",
                                egui::FontId::proportional(10.5),
                                col,
                            );
                        }
                    } else {
                        painter.add(Shape::closed_line(pts.clone(), Stroke::new(1.8_f32, col)));
                    }
                    if handles_active {
                        super::special_points_ui::draw_special_interactive_handles(
                            painter, app, slot_idx, &pts, col, hover_pos,
                        );
                    }
                }
            }
            seric_core::Attachment::Path(path) if is_selected => {
                let Some(world_pts) = app.special_attachment_world_points(slot_idx) else {
                    continue;
                };
                let pts: Vec<Pos2> = world_pts
                    .iter()
                    .map(|&wp| world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y))
                    .collect();
                let col = Color32::from_rgb(80, 225, 175);
                if crate::app::path_ops::is_valid_bezier_path(path) {
                    let knots = world_pts.len() / 3;
                    let seg_count = if path.closed { knots } else { knots - 1 };
                    let steps = 24usize;
                    let mut curve_pts = Vec::with_capacity(seg_count * steps + 1);
                    for k in 0..seg_count {
                        let next_k = (k + 1) % knots;
                        let p0 = world_pts[k * 3 + 1];
                        let p1 = world_pts[k * 3 + 2];
                        let p2 = world_pts[next_k * 3];
                        let p3 = world_pts[next_k * 3 + 1];
                        for s in 0..steps {
                            let wp = crate::app::path_ops::eval_cubic_bezier(
                                p0,
                                p1,
                                p2,
                                p3,
                                s as f32 / steps as f32,
                            );
                            curve_pts.push(world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y));
                        }
                    }
                    let end_wp = if path.closed { world_pts[1] } else { world_pts[(knots - 1) * 3 + 1] };
                    curve_pts.push(world_to_screen(rect, app.view.pan, app.view.zoom, end_wp.x, end_wp.y));
                    painter.add(Shape::line(curve_pts, Stroke::new(2.2_f32, col)));
                    if handles_active {
                        super::special_points_ui::draw_bezier_path_handles(
                            painter, app, slot_idx, &pts, path.closed, col, hover_pos,
                        );
                    }
                } else if pts.len() >= 2 {
                    let stroke = Stroke::new(2.0_f32, col);
                    if path.closed {
                        painter.add(Shape::closed_line(pts.clone(), stroke));
                    } else {
                        painter.add(Shape::line(pts.clone(), stroke));
                    }
                    if handles_active {
                        super::special_points_ui::draw_special_interactive_handles(
                            painter, app, slot_idx, &pts, col, hover_pos,
                        );
                    }
                }
            }
            seric_core::Attachment::BoundingBox(bbox) => {
                let Some(world_pts) = app.special_attachment_world_points(slot_idx) else {
                    continue;
                };
                let pts: Vec<Pos2> = world_pts
                    .iter()
                    .map(|&wp| world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y))
                    .collect();
                if pts.len() >= 3 {
                    let base = Color32::from_rgb(
                        (bbox.color.r.clamp(0.0, 1.0) * 255.0) as u8,
                        (bbox.color.g.clamp(0.0, 1.0) * 255.0) as u8,
                        (bbox.color.b.clamp(0.0, 1.0) * 255.0) as u8,
                    );
                    let stroke_col = if is_selected {
                        base
                    } else {
                        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 155)
                    };
                    let fill_col = Color32::from_rgba_unmultiplied(
                        base.r(),
                        base.g(),
                        base.b(),
                        if is_selected { 38 } else { 16 },
                    );
                    painter.add(Shape::convex_polygon(
                        pts.clone(),
                        fill_col,
                        Stroke::new(if is_selected { 1.9_f32 } else { 1.2_f32 }, stroke_col),
                    ));
                    if is_selected {
                        if handles_active {
                            super::special_points_ui::draw_special_interactive_handles(
                                painter, app, slot_idx, &pts, base, hover_pos,
                            );
                        }
                        if let Some(&p0) = pts.first() {
                            painter.text(
                                Pos2::new(p0.x + 6.0, p0.y - 8.0),
                                egui::Align2::LEFT_BOTTOM,
                                format!("碰撞框 · {}", bbox.name),
                                egui::FontId::proportional(10.5),
                                base,
                            );
                        }
                    }
                }
            }
            seric_core::Attachment::Point(pt) => {
                let Some(world_pts) = app.special_attachment_world_points(slot_idx) else {
                    continue;
                };
                if world_pts.len() < 2 {
                    continue;
                }
                let sp = world_to_screen(rect, app.view.pan, app.view.zoom, world_pts[0].x, world_pts[0].y);
                let tip = world_to_screen(rect, app.view.pan, app.view.zoom, world_pts[1].x, world_pts[1].y);
                let col = Color32::from_rgb(
                    (pt.color.r.clamp(0.0, 1.0) * 255.0) as u8,
                    (pt.color.g.clamp(0.0, 1.0) * 255.0) as u8,
                    (pt.color.b.clamp(0.0, 1.0) * 255.0) as u8,
                );
                let r = if is_selected { 8.5 } else { 6.5 };
                let st = Stroke::new(if is_selected { 1.8_f32 } else { 1.3_f32 }, col);
                painter.circle_stroke(sp, r, st);
                painter.line_segment([Pos2::new(sp.x - r - 3.0, sp.y), Pos2::new(sp.x + r + 3.0, sp.y)], st);
                painter.line_segment([Pos2::new(sp.x, sp.y - r - 3.0), Pos2::new(sp.x, sp.y + r + 3.0)], st);
                painter.line_segment([sp, tip], Stroke::new(1.8_f32, col));
                painter.circle_filled(tip, if is_selected { 4.2 } else { 2.5 }, col);
                if handles_active {
                    super::special_points_ui::draw_special_interactive_handles(
                        painter,
                        app,
                        slot_idx,
                        &[sp, tip],
                        col,
                        hover_pos,
                    );
                }
                let pt_ic = Rect::from_min_size(Pos2::new(sp.x + 8.0, sp.y - 21.0), Vec2::splat(11.0));
                crate::ui::svg_icons::paint_svg(painter, pt_ic, crate::ui::svg_icons::SvgIcon::Crosshair, col);
                painter.text(
                    Pos2::new(sp.x + 22.0, sp.y - 10.0),
                    egui::Align2::LEFT_BOTTOM,
                    &pt.name,
                    egui::FontId::proportional(10.5),
                    col,
                );
            }
            seric_core::Attachment::Particle(ptl) => {
                let Some(world_pts) = app.special_attachment_world_points(slot_idx) else {
                    continue;
                };
                if world_pts.len() < 2 {
                    continue;
                }
                let Some(&bone_world) = app.document.instance.world_transforms.get(slot.bone_index) else {
                    continue;
                };
                let ew = ptl.emitter_world(bone_world);
                let sp = world_to_screen(rect, app.view.pan, app.view.zoom, world_pts[0].x, world_pts[0].y);
                let tip = world_to_screen(rect, app.view.pan, app.view.zoom, world_pts[1].x, world_pts[1].y);
                let col = Color32::from_rgb(255, 162, 72);
                let soft_col = Color32::from_rgba_unmultiplied(255, 162, 72, if is_selected { 190 } else { 110 });
                let st = Stroke::new(if is_selected { 1.6_f32 } else { 1.1_f32 }, soft_col);

                // 绘制发射器区域轮廓（点/圆/圆环/线段/矩形）
                match ptl.shape {
                    seric_core::ParticleEmitterShape::Point => {
                        painter.circle_stroke(sp, if is_selected { 7.5 } else { 5.5 }, st);
                    }
                    seric_core::ParticleEmitterShape::Circle { radius }
                    | seric_core::ParticleEmitterShape::Ring { radius } => {
                        let scale = ew.a.hypot(ew.c).max(0.05);
                        let sr = (radius * scale * app.view.zoom).max(5.0);
                        painter.circle_stroke(sp, sr, st);
                    }
                    seric_core::ParticleEmitterShape::Line { half_length } => {
                        let a = ew.transform_point(seric_core::Vec2::new(-half_length, 0.0));
                        let b = ew.transform_point(seric_core::Vec2::new(half_length, 0.0));
                        let pa = world_to_screen(rect, app.view.pan, app.view.zoom, a.x, a.y);
                        let pb = world_to_screen(rect, app.view.pan, app.view.zoom, b.x, b.y);
                        painter.line_segment([pa, pb], st);
                    }
                    seric_core::ParticleEmitterShape::Box { half_width, half_height } => {
                        let corners = [
                            ew.transform_point(seric_core::Vec2::new(-half_width, -half_height)),
                            ew.transform_point(seric_core::Vec2::new(half_width, -half_height)),
                            ew.transform_point(seric_core::Vec2::new(half_width, half_height)),
                            ew.transform_point(seric_core::Vec2::new(-half_width, half_height)),
                        ]
                        .map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y));
                        for i in 0..4 {
                            painter.line_segment([corners[i], corners[(i + 1) % 4]], st);
                        }
                    }
                }

                // 选中时绘制发射扇形张角边界与弧线，以及全部可拖控制柄
                let screen_pts: Vec<Pos2> = world_pts
                    .iter()
                    .map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y))
                    .collect();
                if is_selected {
                    let (a0, a1) = seric_core::emitter_cone_angles(ptl);
                    let cone_len = 42.0;
                    let cone_col = Color32::from_rgba_unmultiplied(255, 204, 112, 165);
                    for ang in [a0, a1] {
                        let wp = ew.transform_point(seric_core::Vec2::new(ang.cos() * cone_len, ang.sin() * cone_len));
                        let ep = world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y);
                        painter.line_segment([sp, ep], Stroke::new(1.1_f32, cone_col));
                    }
                    let arc_steps = 14usize;
                    let mut prev_arc: Option<Pos2> = None;
                    for s in 0..=arc_steps {
                        let ang = a0 + (a1 - a0) * (s as f32 / arc_steps as f32);
                        let wp = ew.transform_point(seric_core::Vec2::new(ang.cos() * cone_len, ang.sin() * cone_len));
                        let ep = world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y);
                        if let Some(pa) = prev_arc {
                            painter.line_segment(
                                [pa, ep],
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 204, 112, 125)),
                            );
                        }
                        prev_arc = Some(ep);
                    }
                }
                painter.line_segment([sp, tip], Stroke::new(1.6_f32, col));
                painter.circle_filled(tip, if is_selected { 4.0 } else { 2.5 }, col);
                if handles_active {
                    super::special_points_ui::draw_special_interactive_handles(
                        painter,
                        app,
                        slot_idx,
                        &screen_pts,
                        col,
                        hover_pos,
                    );
                }
                if is_selected {
                    let ptl_ic = Rect::from_min_size(Pos2::new(sp.x + 8.0, sp.y - 21.0), Vec2::splat(11.0));
                    crate::ui::svg_icons::paint_svg(painter, ptl_ic, crate::ui::svg_icons::SvgIcon::Particle, col);
                    painter.text(
                        Pos2::new(sp.x + 22.0, sp.y - 10.0),
                        egui::Align2::LEFT_BOTTOM,
                        &ptl.name,
                        egui::FontId::proportional(10.5),
                        col,
                    );
                }
            }
            seric_core::Attachment::Trail(tr) => {
                let Some(world_pts) = app.special_attachment_world_points(slot_idx) else {
                    continue;
                };
                if world_pts.is_empty() {
                    continue;
                }
                let screen_pts: Vec<Pos2> = world_pts
                    .iter()
                    .map(|p| world_to_screen(rect, app.view.pan, app.view.zoom, p.x, p.y))
                    .collect();
                let col = Color32::from_rgb(86, 206, 255);
                let soft_col = Color32::from_rgba_unmultiplied(86, 206, 255, if is_selected { 210 } else { 120 });
                let p0 = screen_pts[0];
                if screen_pts.len() >= 2 {
                    let p1 = screen_pts[1];
                    painter.line_segment([p0, p1], Stroke::new(if is_selected { 2.2_f32 } else { 1.3_f32 }, soft_col));
                    painter.circle_stroke(p0, if is_selected { 5.0 } else { 3.2 }, Stroke::new(1.5_f32, col));
                    painter.circle_filled(p1, if is_selected { 4.8 } else { 3.0 }, col);
                } else {
                    painter.circle_stroke(p0, if is_selected { 6.0 } else { 4.0 }, Stroke::new(1.5_f32, col));
                    painter.circle_filled(p0, 2.5, col);
                }
                if handles_active {
                    super::special_points_ui::draw_special_interactive_handles(
                        painter,
                        app,
                        slot_idx,
                        &screen_pts,
                        col,
                        hover_pos,
                    );
                }
                if is_selected {
                    let ic_r = Rect::from_min_size(Pos2::new(p0.x + 8.0, p0.y - 21.0), Vec2::splat(11.0));
                    crate::ui::svg_icons::paint_svg(painter, ic_r, crate::ui::svg_icons::SvgIcon::Trail, col);
                    painter.text(
                        Pos2::new(p0.x + 22.0, p0.y - 10.0),
                        egui::Align2::LEFT_BOTTOM,
                        &tr.name,
                        egui::FontId::proportional(10.5),
                        col,
                    );
                }
            }
            _ => {}
        }
    }
}
