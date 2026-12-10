// Blender 风格键盘模态变换（按一次 G/R/S 即跟随鼠标移动/旋转/缩放，支持 X/Y 锁轴、左键确认、右键或 Esc 取消）

use super::draw_util::{ROTATE_DEADZONE_PX, draw_dashed_line, shortest_angle_diff};
use super::world_to_screen;
use crate::app::{
    AxisConstraint, EditorMode, KeyChannels, MeshEditTool, ModalTarget, ModalTransformState,
    SericApp, TransformTool, WorkMode,
};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use seric_core::{
    Affine2D, Attachment, BonePose, Vec2 as CoreVec2, centroid, sync_vertex_weights_after_move,
};

// 启动模态移动/旋转/缩放会话（自动适配当前模式下的骨骼、物体图像或网格顶点）
pub(crate) fn begin_modal_transform(app: &mut SericApp, kind: TransformTool, ctx: &egui::Context) {
    if !matches!(kind, TransformTool::Move | TransformTool::Rotate | TransformTool::Scale) {
        return;
    }
    let wm = app.work_mode();
    if wm == WorkMode::WeightPaint {
        return;
    }
    if app.view.modal_transform.is_some() {
        cancel_modal_transform(app);
    }

    let start_pointer = ctx.pointer_latest_pos();

    let (target, pivot_world) = match (wm, app.is_mesh_viewport_active()) {
        (WorkMode::MeshEdit, _) | (WorkMode::Animate, true) => {
            let Some(slot_idx) = app.selection.selected_slot.filter(|&i| i < app.document.skeleton.slots.len()) else {
                return;
            };
            if app.view.mode == EditorMode::Animate && app.mesh.mesh_tool == MeshEditTool::LatticeDeform {
                if !app.ensure_lattice_ready(slot_idx) {
                    return;
                }
                let Some(cage) = app.mesh.lattice.as_ref() else {
                    return;
                };
                let indices: Vec<usize> = if app.mesh.lattice_selected.is_empty() {
                    (0..cage.points.len()).collect()
                } else {
                    app.mesh
                        .lattice_selected
                        .iter()
                        .copied()
                        .filter(|&i| i < cage.points.len())
                        .collect()
                };
                if indices.is_empty() {
                    return;
                }
                let Some(pivot_world) = centroid(indices.iter().map(|&ci| cage.points[ci])) else {
                    return;
                };
                let initial_cage_points = cage.points.clone();
                let Some((initial_local, initial_deform)) = app.capture_mesh_deform_baseline(slot_idx) else {
                    return;
                };
                app.mesh.drag_base_uv_affine = None;
                (
                    ModalTarget::LatticePoints {
                        slot_idx,
                        indices,
                        initial_cage_points,
                        initial_local,
                        initial_deform,
                    },
                    pivot_world,
                )
            } else if app.view.mode == EditorMode::Animate && app.mesh.mesh_tool == MeshEditTool::ControlPoints {
                let all_pin_indices = app.slot_control_pin_indices(slot_idx);
                if all_pin_indices.is_empty() {
                    app.status_message = "请先在网格上点击放置控制点，再按 G/R/S 变换".to_string();
                    return;
                }
                let selected_pins: Vec<usize> = if app.mesh.selected_control_pins.is_empty() {
                    all_pin_indices
                        .iter()
                        .copied()
                        .filter(|&pi| !app.document.skeleton.control_pins[pi].locked)
                        .collect()
                } else {
                    app.mesh
                        .selected_control_pins
                        .iter()
                        .copied()
                        .filter(|&pi| {
                            all_pin_indices.contains(&pi)
                                && !app.document.skeleton.control_pins[pi].locked
                        })
                        .collect()
                };
                if selected_pins.is_empty() {
                    app.status_message = "当前选中的控制点均已锁定，请先解锁再变换".to_string();
                    return;
                }
                let Some(initial_pin_world): Option<Vec<CoreVec2>> = all_pin_indices
                    .iter()
                    .map(|&pi| app.control_pin_world_pos(pi))
                    .collect()
                else {
                    return;
                };
                let initial_pin_rest: Vec<CoreVec2> = all_pin_indices
                    .iter()
                    .map(|&pi| app.document.skeleton.control_pins[pi].rest_pos)
                    .collect();
                let Some(initial_mesh_world) = app.mesh_world_vertices(slot_idx) else {
                    return;
                };
                let Some((initial_local, initial_deform)) = app.capture_mesh_deform_baseline(slot_idx) else {
                    return;
                };
                app.mesh.drag_base_uv_affine = None;
                let pivot_world = centroid(selected_pins.iter().filter_map(|&pi| {
                    all_pin_indices
                        .iter()
                        .position(|&x| x == pi)
                        .map(|pos| initial_pin_world[pos])
                }))
                .unwrap_or(initial_pin_world[0]);
                (
                    ModalTarget::ControlPins {
                        slot_idx,
                        all_pin_indices,
                        selected_pins,
                        initial_pin_world,
                        initial_pin_rest,
                        initial_mesh_world,
                        initial_local,
                        initial_deform,
                    },
                    pivot_world,
                )
            } else {
                let selected = app.selected_mesh_vertex_list(slot_idx);
                if selected.is_empty() {
                    app.status_message = "请先点选或框选至少一个网格顶点，再按 G/R/S 变换".to_string();
                    return;
                }
                let targets = app.collect_soft_selection_targets(slot_idx, &selected);
                if targets.is_empty() {
                    return;
                }
                let Some((initial_local, initial_deform)) = app.capture_mesh_deform_baseline(slot_idx) else {
                    return;
                };
                app.mesh.drag_base_uv_affine = None;
                let mut sum_w = CoreVec2::ZERO;
                let mut primary_n = 0.0_f32;
                let mut verts = Vec::with_capacity(targets.len());
                let mut weights = Vec::with_capacity(targets.len());
                let mut initial_world = Vec::with_capacity(targets.len());
                for (vi, w, wp) in targets {
                    if (w - 1.0).abs() < 1e-3 {
                        sum_w.x += wp.x;
                        sum_w.y += wp.y;
                        primary_n += 1.0;
                    }
                    verts.push(vi);
                    weights.push(w);
                    initial_world.push(wp);
                }
                let pivot_world = if primary_n > 0.0 {
                    CoreVec2::new(sum_w.x / primary_n, sum_w.y / primary_n)
                } else {
                    initial_world[0]
                };
                (
                    ModalTarget::MeshVertices {
                        slot_idx,
                        verts,
                        weights,
                        initial_world,
                        initial_local,
                        initial_deform,
                    },
                    pivot_world,
                )
            }
        }
        (WorkMode::Setup, _) if let Some(slot_idx) = app.selected_editable_image_slot() => {
            let bone_idx = app.document.skeleton.slots[slot_idx].bone_index;
            let Some(&bone_world) = app.document.instance.world_transforms.get(bone_idx) else {
                return;
            };
            let Some(att) = app.document.attachment(slot_idx) else {
                return;
            };
            let pivot_local = match att {
                Attachment::Region(r) => CoreVec2::new(r.x, r.y),
                Attachment::Mesh(m) => centroid(m.vertices.iter().copied()).unwrap_or(CoreVec2::ZERO),
                _ => return,
            };
            let pivot_world = bone_world.transform_point(pivot_local);
            (
                ModalTarget::ObjectImage {
                    slot_idx,
                    bone_world,
                    pivot_local,
                },
                pivot_world,
            )
        }
        (WorkMode::Setup | WorkMode::Animate, _) => {
            app.sanitize_bone_selection();
            if app.selection.selected_bones.is_empty() {
                return;
            }
            // Animate 模式下移动单根受 IK 驱动的链骨时，自动重定向驱动其 IK 目标骨
            let (targets, ik_redirect_from) = if kind == TransformTool::Move
                && app.view.mode == EditorMode::Animate
                && app.selection.selected_bones.len() == 1
                && let Some((_, tgt)) = app.find_active_ik_for_bone(app.selection.selected_bone)
            {
                (vec![tgt], Some(app.selection.selected_bone))
            } else if kind == TransformTool::Move {
                (app.top_level_selected_bones(), None)
            } else {
                (app.selection.selected_bones.clone(), None)
            };
            let primary = targets
                .iter()
                .copied()
                .find(|&b| b == app.selection.selected_bone)
                .unwrap_or(targets[0]);
            let Some(&pw) = app.document.instance.world_transforms.get(primary) else {
                return;
            };
            let initial_poses: Vec<(usize, BonePose)> = targets
                .iter()
                .map(|&bi| (bi, app.editable_pose(bi)))
                .collect();
            let parent_worlds: Vec<Option<Affine2D>> = targets
                .iter()
                .map(|&bi| {
                    app.document.skeleton.bones[bi]
                        .parent
                        .and_then(|p| app.document.instance.world_transforms.get(p).copied())
                })
                .collect();
            (
                ModalTarget::Bones {
                    targets,
                    initial_poses,
                    parent_worlds,
                    ik_redirect_from,
                },
                CoreVec2::new(pw.tx, pw.ty),
            )
        }
        (WorkMode::WeightPaint, _) => return,
    };

    app.document.playing = false;
    app.view.tool = kind;
    app.view.modal_transform = Some(ModalTransformState {
        kind,
        axis: AxisConstraint::None,
        start_pointer,
        prev_pointer: start_pointer,
        accum_screen_delta: egui::Vec2::ZERO,
        prev_rot_angle: None,
        accum_rot_deg: 0.0,
        pivot_world,
        initial_skeleton: app.document.skeleton.clone(),
        preview_key_animation: None,
        preview_values: None,
        initial_pending_manual: app.document.pending_manual_poses.clone(),
        initial_dirty_bones: app.document.dirty_bones.clone(),
        target,
        readout: String::new(),
        numeric_a: String::new(),
        numeric_b: String::new(),
        editing_second: false,
        scroll_accum: 0.0,
    });
    let label = modal_kind_name(kind);
    app.status_message = format!("模态{label}中：移动鼠标 / 滚轮 / 直接输入数值 · X/Y 锁轴 · 左键/Enter 确认 · 右键/Esc 取消");
}

// 模态变换期间按 X/Y 切换轴向约束（再次按同键恢复自由变换）
pub(crate) fn toggle_modal_axis(app: &mut SericApp, axis: AxisConstraint) {
    let Some(m) = app.view.modal_transform.as_mut() else {
        return;
    };
    if m.kind == TransformTool::Rotate {
        return;
    }
    m.axis = if m.axis == axis { AxisConstraint::None } else { axis };
    if m.axis != AxisConstraint::None {
        m.editing_second = false;
        m.numeric_b.clear();
    }
    let axis_str = match m.axis {
        AxisConstraint::None => "自由",
        AxisConstraint::X => "水平 X",
        AxisConstraint::Y => "垂直 Y",
    };
    let kind_str = modal_kind_name(m.kind);
    app.status_message = format!("模态{kind_str} [{axis_str}] · 左键/Enter 确认 · 右键/Esc 取消");
}

// 模态变换期间按 G/R/S 直接无缝切换变换模式（恢复原状态并重新开始）
pub(crate) fn switch_modal_kind(app: &mut SericApp, kind: TransformTool, ctx: &egui::Context) {
    if app.view.modal_transform.as_ref().is_some_and(|m| m.kind == kind) {
        return;
    }
    cancel_modal_transform(app);
    begin_modal_transform(app, kind, ctx);
}

// 确认模态变换并写入单步撤销历史
pub(crate) fn confirm_modal_transform(app: &mut SericApp) {
    let Some(m) = app.view.modal_transform.take() else {
        return;
    };
    app.mesh.drag_base_uv_affine = None;
    if m.preview_values.is_some() {
        if app.view.mode == EditorMode::Setup {
            app.document.skeleton.sync_linked_meshes();
        }
        app.document.history.record(m.initial_skeleton);
        app.refresh_pose();
    }
    app.status_message = if m.readout.is_empty() {
        format!("已确认{}", modal_kind_name(m.kind))
    } else {
        format!("已确认{} ({})", modal_kind_name(m.kind), m.readout)
    };
}

// 取消模态变换并完整还原进入前的骨架与姿态状态
pub(crate) fn cancel_modal_transform(app: &mut SericApp) {
    let Some(m) = app.view.modal_transform.take() else {
        return;
    };
    app.tutorial.discard_preview_keys();
    app.document.skeleton = m.initial_skeleton;
    app.document.pending_manual_poses = m.initial_pending_manual;
    app.document.dirty_bones = m.initial_dirty_bones;
    restore_preview_cage(app, &m.target);
    app.mesh.drag_base_uv_affine = None;
    app.refresh_pose();
    app.status_message = format!("已取消{}", modal_kind_name(m.kind));
}

//晶格控制点属于编辑工具，单独恢复其起点。
fn restore_preview_cage(app: &mut SericApp, target: &ModalTarget) {
    if let ModalTarget::LatticePoints { initial_cage_points, .. } = target
        && let Some(cage) = app.mesh.lattice.as_mut()
        && cage.points.len() == initial_cage_points.len()
    {
        cage.points.copy_from_slice(initial_cage_points);
    }
}

//按本次变换实际能改动的数据恢复预览起点。完整工程快照只用于确认和取消。
fn restore_preview_inputs(app: &mut SericApp, state: &ModalTransformState) {
    let initial = &state.initial_skeleton;
    if app.view.mode == EditorMode::Animate {
        if let Some(ai) = state.preview_key_animation
            && let Some((anim, original)) = app.document.skeleton.animations.get_mut(ai).zip(initial.animations.get(ai))
        {
            if matches!(state.target, ModalTarget::Bones { .. }) {
                anim.bone_tracks.clone_from(&original.bone_tracks);
            } else {
                anim.deform_tracks.clone_from(&original.deform_tracks);
            }
        }
        if matches!(state.target, ModalTarget::Bones { .. }) {
            app.document.pending_manual_poses.clone_from(&state.initial_pending_manual);
            app.document.dirty_bones.clone_from(&state.initial_dirty_bones);
        }
        return;
    }
    match &state.target {
        ModalTarget::Bones { targets, .. } => {
            let skeleton = &mut app.document.skeleton;
            if app.view.compensate_bones {
                skeleton.bones.clone_from(&initial.bones);
            } else {
                for &bi in targets {
                    skeleton.bones[bi].clone_from(&initial.bones[bi]);
                }
            }
            for (constraint, original) in skeleton.constraints.iter_mut().zip(&initial.constraints) {
                if let (seric_core::Constraint::Slider(current), seric_core::Constraint::Slider(start)) = (constraint, original) {
                    current.driver_min_x = start.driver_min_x;
                    current.driver_max_x = start.driver_max_x;
                }
            }
            if app.view.compensate_images {
                skeleton.slots.clone_from(&initial.slots);
                skeleton.skins.clone_from(&initial.skins);
            }
        }
        ModalTarget::ObjectImage { slot_idx, .. } | ModalTarget::MeshVertices { slot_idx, .. } | ModalTarget::LatticePoints { slot_idx, .. }
        | ModalTarget::ControlPins { slot_idx, .. } => {
            if let Some(location) = app.document.attachment_location(*slot_idx) {
                location.get_mut(&mut app.document.skeleton).clone_from(location.get(initial));
            }
        }
    }
}

// 视口每帧驱动实时模态变换（无需按住鼠标，支持键盘直输数值、滚轮精准步进、X/Y 锁轴、左键确认、右键取消）
pub(super) fn handle_modal_transform_input(app: &mut SericApp, rect: Rect, ui: &egui::Ui) {
    let (
        lmb_pressed,
        rmb_pressed,
        cur_pos,
        shift,
        ctrl,
        tab_pressed,
        backspace,
        typed_chars,
        wheel_lines,
        wheel_points,
    ) = ui.input(|i| {
        let mut chars: Vec<char> = Vec::new();
        let mut lines = 0i32;
        let mut points = 0.0f32;
        for ev in &i.events {
            match ev {
                egui::Event::MouseWheel { unit, delta: d, .. } if d.y.abs() > 1e-4 => match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        lines += if d.y > 0.0 { 1 } else { -1 };
                    }
                    egui::MouseWheelUnit::Point => points += d.y,
                },
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.ctrl && !modifiers.command && !modifiers.alt => {
                    let ch = match key {
                        egui::Key::Num0 => Some('0'),
                        egui::Key::Num1 => Some('1'),
                        egui::Key::Num2 => Some('2'),
                        egui::Key::Num3 => Some('3'),
                        egui::Key::Num4 => Some('4'),
                        egui::Key::Num5 => Some('5'),
                        egui::Key::Num6 => Some('6'),
                        egui::Key::Num7 => Some('7'),
                        egui::Key::Num8 => Some('8'),
                        egui::Key::Num9 => Some('9'),
                        egui::Key::Period => Some('.'),
                        egui::Key::Minus => Some('-'),
                        _ => None,
                    };
                    if let Some(c) = ch {
                        chars.push(c);
                    }
                }
                _ => {}
            }
        }
        (
            i.pointer.primary_pressed(),
            i.pointer.secondary_pressed(),
            i.pointer.latest_pos(),
            i.modifiers.shift,
            i.modifiers.ctrl || i.modifiers.command,
            i.key_pressed(egui::Key::Tab),
            i.key_pressed(egui::Key::Backspace),
            chars,
            lines,
            points,
        )
    });

    if rmb_pressed {
        cancel_modal_transform(app);
        return;
    }
    if lmb_pressed {
        confirm_modal_transform(app);
        return;
    }

    let Some(mut state) = app.view.modal_transform.take() else { return };
    let inv_zoom = 1.0 / app.view.zoom.max(1e-4);
    let (
        kind,
        axis,
        start_screen,
        accum_delta,
        pivot_world,
        rot_deg,
        editing_second,
    ) = {
        let m = &mut state;
        let cur_screen = cur_pos.or(m.prev_pointer).unwrap_or(rect.center());
        let start = *m.start_pointer.get_or_insert(cur_screen);
        let prev = *m.prev_pointer.get_or_insert(cur_screen);
        let sens = if shift { 0.2 } else { 1.0 };
        if m.numeric_a.is_empty() && m.numeric_b.is_empty() {
            m.accum_screen_delta += (cur_screen - prev) * sens;
        }
        m.prev_pointer = Some(cur_screen);

        let pivot_screen = world_to_screen(rect, app.view.pan, app.view.zoom, m.pivot_world.x, m.pivot_world.y);
        let mut rot_deg = m.accum_rot_deg;
        if m.kind == TransformTool::Rotate && m.numeric_a.is_empty() {
            let v = cur_screen - pivot_screen;
            if v.length_sq() >= ROTATE_DEADZONE_PX * ROTATE_DEADZONE_PX {
                let cur_angle = (-v.y).atan2(v.x).to_degrees();
                if let Some(prev_a) = m.prev_rot_angle {
                    m.accum_rot_deg += shortest_angle_diff(prev_a, cur_angle) * sens;
                }
                m.prev_rot_angle = Some(cur_angle);
                rot_deg = m.accum_rot_deg;
            }
        }

        // Tab 在自由移动时切换输入 X / Y 数值
        if tab_pressed && m.kind == TransformTool::Move && m.axis == AxisConstraint::None {
            if m.numeric_a.is_empty() {
                m.numeric_a = format!("{:.1}", m.accum_screen_delta.x * inv_zoom);
            }
            m.editing_second = !m.editing_second;
        }
        // 处理键盘数字 / 小数点 / 负号 / 退格
        for ch in typed_chars {
            let buf = if m.editing_second { &mut m.numeric_b } else { &mut m.numeric_a };
            apply_numeric_char(buf, ch);
        }
        if backspace {
            let buf = if m.editing_second { &mut m.numeric_b } else { &mut m.numeric_a };
            buf.pop();
            if m.editing_second && m.numeric_b.is_empty() {
                m.editing_second = false;
            }
        }

        // 鼠标滚轮精准步进（首次滚轮以当前鼠标值为起点进入数值步进，1 格滚轮 = 1 步）
        let mut wheel_step = wheel_lines;
        if wheel_points.abs() > 1e-4 {
            m.scroll_accum += wheel_points;
            while m.scroll_accum >= 24.0 {
                wheel_step += 1;
                m.scroll_accum -= 24.0;
            }
            while m.scroll_accum <= -24.0 {
                wheel_step -= 1;
                m.scroll_accum += 24.0;
            }
        }
        if wheel_step != 0 {
            let step = match m.kind {
                TransformTool::Move => if shift { 1.0 } else { 5.0 },
                TransformTool::Rotate => if shift { 1.0 } else { 5.0 },
                TransformTool::Scale => if shift { 0.02 } else { 0.1 },
                TransformTool::Select | TransformTool::Shear | TransformTool::Pose => 0.0,
            };
            let cur_val = if m.editing_second {
                parse_numeric_opt(&m.numeric_b).unwrap_or(-m.accum_screen_delta.y * inv_zoom)
            } else if let Some(v) = parse_numeric_opt(&m.numeric_a) {
                v
            } else {
                match m.kind {
                    TransformTool::Move => match m.axis {
                        AxisConstraint::Y => -m.accum_screen_delta.y * inv_zoom,
                        _ => m.accum_screen_delta.x * inv_zoom,
                    },
                    TransformTool::Rotate => rot_deg,
                    TransformTool::Scale => {
                        let start_dist = start.distance(pivot_screen);
                        if start_dist >= 24.0 {
                            (start + m.accum_screen_delta).distance(pivot_screen) / start_dist
                        } else {
                            1.0 + m.accum_screen_delta.x * 0.008
                        }
                    }
                    TransformTool::Select | TransformTool::Shear | TransformTool::Pose => 0.0,
                }
            };
            let next_val = match m.kind {
                TransformTool::Scale => (cur_val + wheel_step as f32 * step).clamp(0.05, 10.0),
                _ => ((cur_val / step).round() + wheel_step as f32) * step,
            };
            let formatted = match m.kind {
                TransformTool::Scale => format!("{next_val:.2}"),
                _ => format!("{next_val:.1}"),
            };
            if m.editing_second {
                m.numeric_b = formatted;
            } else {
                m.numeric_a = formatted;
            }
        }

        (
            m.kind,
            m.axis,
            start,
            m.accum_screen_delta,
            m.pivot_world,
            rot_deg,
            m.editing_second,
        )
    };

    let numeric_a = state.numeric_a.as_str();
    let numeric_b = state.numeric_b.as_str();

    let pivot_screen = world_to_screen(rect, app.view.pan, app.view.zoom, pivot_world.x, pivot_world.y);
    let has_numeric = !numeric_a.is_empty() || !numeric_b.is_empty();

    let mut values = [0.0, 0.0];
    let readout = match kind {
        TransformTool::Move => {
            let (mut dx, mut dy) = if has_numeric {
                let va = parse_numeric_opt(numeric_a).unwrap_or(0.0);
                let vb = parse_numeric_opt(numeric_b).unwrap_or(0.0);
                match axis {
                    AxisConstraint::X => (va, 0.0),
                    AxisConstraint::Y => (0.0, va),
                    AxisConstraint::None => (va, vb),
                }
            } else {
                let mut dx = accum_delta.x * inv_zoom;
                let mut dy = -accum_delta.y * inv_zoom;
                match axis {
                    AxisConstraint::X => dy = 0.0,
                    AxisConstraint::Y => dx = 0.0,
                    AxisConstraint::None => {}
                }
                if ctrl {
                    dx = (dx / 5.0).round() * 5.0;
                    dy = (dy / 5.0).round() * 5.0;
                }
                (dx, dy)
            };
            if !dx.is_finite() { dx = 0.0; }
            if !dy.is_finite() { dy = 0.0; }
            values = [dx, dy];
            if has_numeric {
                match axis {
                    AxisConstraint::X => format!("ΔX [{}px]", display_num(numeric_a, dx)),
                    AxisConstraint::Y => format!("ΔY [{}px]", display_num(numeric_a, dy)),
                    AxisConstraint::None => {
                        let ax = if !editing_second { format!("[{}]", display_num(numeric_a, dx)) } else { format!("{dx:.1}") };
                        let ay = if editing_second { format!("[{}]", display_num(numeric_b, dy)) } else { format!("{dy:.1}") };
                        format!("Δ({ax}, {ay})px · Tab 切轴")
                    }
                }
            } else {
                match axis {
                    AxisConstraint::X => format!("ΔX {dx:+.1}px"),
                    AxisConstraint::Y => format!("ΔY {dy:+.1}px"),
                    AxisConstraint::None => format!("Δ({dx:+.1}, {dy:+.1})px"),
                }
            }
        }
        TransformTool::Rotate => {
            let deg = if !numeric_a.is_empty() {
                parse_numeric_opt(numeric_a).unwrap_or(0.0)
            } else if ctrl {
                (rot_deg / 5.0).round() * 5.0
            } else {
                rot_deg
            };
            values = [deg, 0.0];
            if !numeric_a.is_empty() {
                format!("[{}°]", display_num(numeric_a, deg))
            } else {
                format!("{deg:+.1}°")
            }
        }
        TransformTool::Scale => {
            let factor = if !numeric_a.is_empty() {
                parse_numeric_opt(numeric_a).unwrap_or(1.0).clamp(0.05, 10.0)
            } else {
                let eff_screen = start_screen + accum_delta;
                let start_dist = start_screen.distance(pivot_screen);
                let mut f = if start_dist >= 24.0 {
                    eff_screen.distance(pivot_screen) / start_dist
                } else {
                    let delta_px = match axis {
                        AxisConstraint::Y => -accum_delta.y,
                        _ => accum_delta.x,
                    };
                    1.0 + delta_px * 0.008
                };
                if ctrl {
                    f = (f * 10.0).round() / 10.0;
                }
                f.clamp(0.05, 10.0)
            };
            let (sx, sy) = match axis {
                AxisConstraint::X => (factor, 1.0),
                AxisConstraint::Y => (1.0, factor),
                AxisConstraint::None => (factor, factor),
            };
            values = [sx, sy];
            if !numeric_a.is_empty() {
                match axis {
                    AxisConstraint::X => format!("SX [{}×]", display_num(numeric_a, sx)),
                    AxisConstraint::Y => format!("SY [{}×]", display_num(numeric_a, sy)),
                    AxisConstraint::None => format!("[{}×]", display_num(numeric_a, sx)),
                }
            } else {
                match axis {
                    AxisConstraint::X => format!("SX {sx:.2}×"),
                    AxisConstraint::Y => format!("SY {sy:.2}×"),
                    AxisConstraint::None => format!("{sx:.2}×"),
                }
            }
        }
        TransformTool::Select | TransformTool::Shear | TransformTool::Pose => String::new(),
    };

    let identity = if kind == TransformTool::Scale { [1.0, 1.0] } else { [0.0, 0.0] };
    let preview = (values != identity).then_some(values);
    if preview != state.preview_values {
        if state.preview_values.is_some() {
            restore_preview_inputs(app, &state);
        }
        if let Some([x, y]) = preview {
            match kind {
                TransformTool::Move => apply_modal_move(app, &state.target, x, y),
                TransformTool::Rotate => apply_modal_rotate(app, &state.target, pivot_world, x),
                TransformTool::Scale => apply_modal_scale(app, &state.target, pivot_world, x, y),
                _ => {}
            }
            state.preview_key_animation = if app.view.mode == EditorMode::Animate
                && (app.document.auto_key || !matches!(state.target, ModalTarget::Bones { .. }))
            {
                app.document.instance.current_animation
            } else { None };
        } else {
            restore_preview_cage(app, &state.target);
            if let ModalTarget::ControlPins { all_pin_indices, initial_pin_rest, .. } = &state.target {
                for (&index, &position) in all_pin_indices.iter().zip(initial_pin_rest) {
                    app.document.skeleton.control_pins[index].rest_pos = position;
                }
            }
            app.tutorial.discard_preview_keys();
            state.preview_key_animation = None;
            app.refresh_pose();
        }
        state.preview_values = preview;
    }
    state.readout = readout;
    app.view.modal_transform = Some(state);
    ui.ctx().set_cursor_icon(match kind {
        TransformTool::Move => egui::CursorIcon::Move,
        TransformTool::Rotate => egui::CursorIcon::Grabbing,
        TransformTool::Scale => match axis {
            AxisConstraint::X => egui::CursorIcon::ResizeHorizontal,
            AxisConstraint::Y => egui::CursorIcon::ResizeVertical,
            AxisConstraint::None => egui::CursorIcon::ResizeNwSe,
        },
        TransformTool::Select | TransformTool::Shear | TransformTool::Pose => egui::CursorIcon::Default,
    });
}

// 绘制模态变换辅助参考线（X 红线 / Y 绿线 / 旋转缩放牵引虚线与顶部实时数值胶囊）
pub(super) fn draw_modal_transform_overlay(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    cursor_pos: Option<Pos2>,
) {
    let Some(m) = &app.view.modal_transform else {
        return;
    };
    let pivot = world_to_screen(rect, app.view.pan, app.view.zoom, m.pivot_world.x, m.pivot_world.y);

    // X / Y 轴向锁定无限引导线
    match m.axis {
        AxisConstraint::X => {
            painter.line_segment(
                [Pos2::new(rect.left(), pivot.y), Pos2::new(rect.right(), pivot.y)],
                Stroke::new(1.5_f32, theme::AXIS_X),
            );
        }
        AxisConstraint::Y => {
            painter.line_segment(
                [Pos2::new(pivot.x, rect.top()), Pos2::new(pivot.x, rect.bottom())],
                Stroke::new(1.5_f32, theme::AXIS_Y),
            );
        }
        AxisConstraint::None => {}
    }

    // 旋转/缩放枢轴到鼠标的牵引虚线
    if let Some(cur) = cursor_pos
        && matches!(m.kind, TransformTool::Rotate | TransformTool::Scale)
    {
        let col = if m.kind == TransformTool::Rotate {
            theme::AXIS_ROT
        } else {
            Color32::from_rgb(245, 206, 98)
        };
        draw_dashed_line(painter, pivot, cur, Stroke::new(1.3_f32, col), 5.0, 4.0);
        painter.circle_filled(pivot, 4.0, col);
        painter.circle_stroke(cur, 4.0, Stroke::new(1.4_f32, col));
    }

    // 顶部居中实时数值与快捷键提示胶囊
    let axis_tag = match m.axis {
        AxisConstraint::X => " [X 水平]",
        AxisConstraint::Y => " [Y 垂直]",
        AxisConstraint::None => "",
    };
    let text = format!(
        "{}{}  {}   ·   滚轮/输数字 · X/Y 锁轴 · 左键/Enter 确认 · 右键/Esc 取消",
        modal_kind_name(m.kind),
        axis_tag,
        m.readout
    );
    let accent = match m.axis {
        AxisConstraint::X => theme::AXIS_X,
        AxisConstraint::Y => theme::AXIS_Y,
        AxisConstraint::None => match m.kind {
            TransformTool::Move => theme::palette().accent_warm,
            TransformTool::Rotate => theme::AXIS_ROT,
            _ => Color32::from_rgb(104, 224, 152),
        },
    };
    let g = painter.layout_no_wrap(text, egui::FontId::proportional(11.5), Color32::WHITE);
    let pill = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 50.0),
        Vec2::new(g.size().x + 22.0, 24.0),
    );
    painter.rect_filled(pill, CornerRadius::same(12), Color32::from_rgba_unmultiplied(18, 22, 30, 236));
    painter.rect_stroke(pill, CornerRadius::same(12), Stroke::new(1.3_f32, accent), egui::StrokeKind::Inside);
    painter.galley(
        Pos2::new(pill.left() + 11.0, pill.center().y - g.size().y * 0.5),
        g,
        Color32::WHITE,
    );
}

//按初始世界坐标计算本次平移。
fn apply_modal_move(app: &mut SericApp, target: &ModalTarget, world_dx: f32, world_dy: f32) {
    match target {
        ModalTarget::Bones {
            targets,
            initial_poses,
            parent_worlds,
            ik_redirect_from,
        } => {
            let world_delta = CoreVec2::new(world_dx, world_dy);
            let mut edits = Vec::with_capacity(targets.len());
            for (i, &bi) in targets.iter().enumerate() {
                let mut pose = initial_poses[i].1;
                let local_delta = parent_worlds[i]
                    .and_then(|pw| pw.inverse())
                    .map_or(world_delta, |inv| inv.transform_vector(world_delta));
                pose.x += local_delta.x;
                pose.y += local_delta.y;
                edits.push((bi, pose));
            }
            app.apply_edited_poses(&edits, KeyChannels::TRANSLATE, *ik_redirect_from);
        }
        ModalTarget::ObjectImage {
            slot_idx,
            bone_world,
            ..
        } => {
            let Some(inv) = bone_world.inverse() else {
                return;
            };
            let dl = inv.transform_vector(CoreVec2::new(world_dx, world_dy));
            let bone_idx = app.document.skeleton.slots[*slot_idx].bone_index;
            let setup_worlds = app.compute_setup_worlds();
            if let Some(att) = app.document.attachment_mut(*slot_idx) {
                match att {
                    Attachment::Region(r) => {
                        r.x += dl.x;
                        r.y += dl.y;
                    }
                    Attachment::Mesh(m) => {
                        for vi in 0..m.vertices.len() {
                            m.vertices[vi].x += dl.x;
                            m.vertices[vi].y += dl.y;
                            if !m.weights.is_empty() {
                                sync_vertex_weights_after_move(m, vi, bone_idx, &setup_worlds);
                            }
                        }
                    }
                    _ => {}
                }
            }
            app.refresh_pose();
        }
        ModalTarget::MeshVertices {
            slot_idx,
            verts,
            weights,
            initial_local,
            initial_deform,
            ..
        } => {
            let deltas: Vec<(usize, CoreVec2)> = verts
                .iter()
                .zip(weights.iter())
                .map(|(&vi, &w)| (vi, CoreVec2::new(world_dx * w, world_dy * w)))
                .collect();
            app.apply_mesh_world_deltas(*slot_idx, &deltas, initial_local, initial_deform);
        }
        ModalTarget::LatticePoints {
            slot_idx,
            indices,
            initial_cage_points,
            initial_local,
            initial_deform,
        } => {
            if let Some(cage) = app.mesh.lattice.as_mut()
                && cage.points.len() == initial_cage_points.len()
            {
                cage.points.copy_from_slice(initial_cage_points);
                for &ci in indices {
                    if let Some(pt) = cage.points.get_mut(ci) {
                        pt.x += world_dx;
                        pt.y += world_dy;
                    }
                }
            }
            app.apply_current_lattice_to_mesh(*slot_idx, initial_cage_points, initial_local, initial_deform);
        }
        ModalTarget::ControlPins {
            slot_idx,
            all_pin_indices,
            selected_pins,
            initial_pin_world,
            initial_pin_rest,
            initial_mesh_world,
            initial_local,
            initial_deform,
        } => {
            let deltas: Vec<CoreVec2> = all_pin_indices
                .iter()
                .map(|pi| {
                    if selected_pins.contains(pi) {
                        CoreVec2::new(world_dx, world_dy)
                    } else {
                        CoreVec2::ZERO
                    }
                })
                .collect();
            app.apply_control_pin_world_deltas(
                *slot_idx,
                all_pin_indices,
                initial_pin_world,
                initial_pin_rest,
                &deltas,
                initial_mesh_world,
                initial_local,
                initial_deform,
            );
        }
    }
}

//绕选区轴心旋转当前目标。
fn apply_modal_rotate(app: &mut SericApp, target: &ModalTarget, pivot_world: CoreVec2, deg: f32) {
    match target {
        ModalTarget::Bones {
            targets,
            initial_poses,
            ..
        } => {
            let edits: Vec<(usize, BonePose)> = targets
                .iter()
                .enumerate()
                .map(|(i, &bi)| {
                    let mut pose = initial_poses[i].1;
                    pose.rotation += deg;
                    (bi, pose)
                })
                .collect();
            app.apply_edited_poses(&edits, KeyChannels::ROTATE, None);
        }
        ModalTarget::ObjectImage {
            slot_idx,
            pivot_local,
            ..
        } => {
            let rad = deg.to_radians();
            let (s, c) = rad.sin_cos();
            let bone_idx = app.document.skeleton.slots[*slot_idx].bone_index;
            let setup_worlds = app.compute_setup_worlds();
            if let Some(att) = app.document.attachment_mut(*slot_idx) {
                match att {
                    Attachment::Region(r) => r.rotation += deg,
                    Attachment::Mesh(m) => {
                        for vi in 0..m.vertices.len() {
                            let rx = m.vertices[vi].x - pivot_local.x;
                            let ry = m.vertices[vi].y - pivot_local.y;
                            m.vertices[vi] = CoreVec2::new(
                                pivot_local.x + rx * c - ry * s,
                                pivot_local.y + rx * s + ry * c,
                            );
                            if !m.weights.is_empty() {
                                sync_vertex_weights_after_move(m, vi, bone_idx, &setup_worlds);
                            }
                        }
                    }
                    _ => {}
                }
            }
            app.refresh_pose();
        }
        ModalTarget::MeshVertices {
            slot_idx,
            verts,
            weights,
            initial_world,
            initial_local,
            initial_deform,
        } => {
            let deltas: Vec<(usize, CoreVec2)> = verts
                .iter()
                .zip(weights.iter())
                .zip(initial_world.iter())
                .map(|((&vi, &w), &wp)| {
                    let rad = (deg * w).to_radians();
                    let (s, c) = rad.sin_cos();
                    let rx = wp.x - pivot_world.x;
                    let ry = wp.y - pivot_world.y;
                    let nx = pivot_world.x + rx * c - ry * s;
                    let ny = pivot_world.y + rx * s + ry * c;
                    (vi, CoreVec2::new(nx - wp.x, ny - wp.y))
                })
                .collect();
            app.apply_mesh_world_deltas(*slot_idx, &deltas, initial_local, initial_deform);
        }
        ModalTarget::LatticePoints {
            slot_idx,
            indices,
            initial_cage_points,
            initial_local,
            initial_deform,
        } => {
            let rad = deg.to_radians();
            let (s, c) = rad.sin_cos();
            if let Some(cage) = app.mesh.lattice.as_mut()
                && cage.points.len() == initial_cage_points.len()
            {
                cage.points.copy_from_slice(initial_cage_points);
                for &ci in indices {
                    if let Some(pt) = cage.points.get_mut(ci) {
                        let rx = pt.x - pivot_world.x;
                        let ry = pt.y - pivot_world.y;
                        *pt = CoreVec2::new(
                            pivot_world.x + rx * c - ry * s,
                            pivot_world.y + rx * s + ry * c,
                        );
                    }
                }
            }
            app.apply_current_lattice_to_mesh(*slot_idx, initial_cage_points, initial_local, initial_deform);
        }
        ModalTarget::ControlPins {
            slot_idx,
            all_pin_indices,
            selected_pins,
            initial_pin_world,
            initial_pin_rest,
            initial_mesh_world,
            initial_local,
            initial_deform,
        } => {
            let rad = deg.to_radians();
            let (s, c) = rad.sin_cos();
            let deltas: Vec<CoreVec2> = all_pin_indices
                .iter()
                .zip(initial_pin_world.iter())
                .map(|(pi, &wp)| {
                    if selected_pins.contains(pi) {
                        let rx = wp.x - pivot_world.x;
                        let ry = wp.y - pivot_world.y;
                        let nx = pivot_world.x + rx * c - ry * s;
                        let ny = pivot_world.y + rx * s + ry * c;
                        CoreVec2::new(nx - wp.x, ny - wp.y)
                    } else {
                        CoreVec2::ZERO
                    }
                })
                .collect();
            app.apply_control_pin_world_deltas(
                *slot_idx,
                all_pin_indices,
                initial_pin_world,
                initial_pin_rest,
                &deltas,
                initial_mesh_world,
                initial_local,
                initial_deform,
            );
        }
    }
}

//按选区轴心和两个轴的倍率缩放。
fn apply_modal_scale(
    app: &mut SericApp,
    target: &ModalTarget,
    pivot_world: CoreVec2,
    sx: f32,
    sy: f32,
) {
    match target {
        ModalTarget::Bones {
            targets,
            initial_poses,
            ..
        } => {
            let edits: Vec<(usize, BonePose)> = targets
                .iter()
                .enumerate()
                .map(|(i, &bi)| {
                    let mut pose = initial_poses[i].1;
                    pose.scale_x = (pose.scale_x * sx).clamp(0.05, 10.0);
                    pose.scale_y = (pose.scale_y * sy).clamp(0.05, 10.0);
                    (bi, pose)
                })
                .collect();
            app.apply_edited_poses(&edits, KeyChannels::SCALE, None);
        }
        ModalTarget::ObjectImage {
            slot_idx,
            pivot_local,
            ..
        } => {
            let bone_idx = app.document.skeleton.slots[*slot_idx].bone_index;
            let setup_worlds = app.compute_setup_worlds();
            if let Some(att) = app.document.attachment_mut(*slot_idx) {
                match att {
                    Attachment::Region(r) => {
                        r.width = (r.width * sx).clamp(2.0, 4096.0);
                        r.height = (r.height * sy).clamp(2.0, 4096.0);
                    }
                    Attachment::Mesh(m) => {
                        for vi in 0..m.vertices.len() {
                            m.vertices[vi] = CoreVec2::new(
                                pivot_local.x + (m.vertices[vi].x - pivot_local.x) * sx,
                                pivot_local.y + (m.vertices[vi].y - pivot_local.y) * sy,
                            );
                            if !m.weights.is_empty() {
                                sync_vertex_weights_after_move(m, vi, bone_idx, &setup_worlds);
                            }
                        }
                    }
                    _ => {}
                }
            }
            app.refresh_pose();
        }
        ModalTarget::MeshVertices {
            slot_idx,
            verts,
            weights,
            initial_world,
            initial_local,
            initial_deform,
        } => {
            let deltas: Vec<(usize, CoreVec2)> = verts
                .iter()
                .zip(weights.iter())
                .zip(initial_world.iter())
                .map(|((&vi, &w), &wp)| {
                    let eff_sx = 1.0 + (sx - 1.0) * w;
                    let eff_sy = 1.0 + (sy - 1.0) * w;
                    let nx = pivot_world.x + (wp.x - pivot_world.x) * eff_sx;
                    let ny = pivot_world.y + (wp.y - pivot_world.y) * eff_sy;
                    (vi, CoreVec2::new(nx - wp.x, ny - wp.y))
                })
                .collect();
            app.apply_mesh_world_deltas(*slot_idx, &deltas, initial_local, initial_deform);
        }
        ModalTarget::LatticePoints {
            slot_idx,
            indices,
            initial_cage_points,
            initial_local,
            initial_deform,
        } => {
            if let Some(cage) = app.mesh.lattice.as_mut()
                && cage.points.len() == initial_cage_points.len()
            {
                cage.points.copy_from_slice(initial_cage_points);
                for &ci in indices {
                    if let Some(pt) = cage.points.get_mut(ci) {
                        *pt = CoreVec2::new(
                            pivot_world.x + (pt.x - pivot_world.x) * sx,
                            pivot_world.y + (pt.y - pivot_world.y) * sy,
                        );
                    }
                }
            }
            app.apply_current_lattice_to_mesh(*slot_idx, initial_cage_points, initial_local, initial_deform);
        }
        ModalTarget::ControlPins {
            slot_idx,
            all_pin_indices,
            selected_pins,
            initial_pin_world,
            initial_pin_rest,
            initial_mesh_world,
            initial_local,
            initial_deform,
        } => {
            let deltas: Vec<CoreVec2> = all_pin_indices
                .iter()
                .zip(initial_pin_world.iter())
                .map(|(pi, &wp)| {
                    if selected_pins.contains(pi) {
                        let nx = pivot_world.x + (wp.x - pivot_world.x) * sx;
                        let ny = pivot_world.y + (wp.y - pivot_world.y) * sy;
                        CoreVec2::new(nx - wp.x, ny - wp.y)
                    } else {
                        CoreVec2::ZERO
                    }
                })
                .collect();
            app.apply_control_pin_world_deltas(
                *slot_idx,
                all_pin_indices,
                initial_pin_world,
                initial_pin_rest,
                &deltas,
                initial_mesh_world,
                initial_local,
                initial_deform,
            );
        }
    }
}

fn modal_kind_name(kind: TransformTool) -> &'static str {
    match kind {
        TransformTool::Move => "移动",
        TransformTool::Rotate => "旋转",
        TransformTool::Scale => "缩放",
        TransformTool::Select => "选择",
        TransformTool::Shear => "斜切",
        TransformTool::Pose => "姿势链",
    }
}

// 追加键盘直输数值字符（'-' 切换正负号，'.' 仅允许一个小数点）
fn apply_numeric_char(buf: &mut String, ch: char) {
    match ch {
        '-' => {
            if buf.starts_with('-') {
                buf.remove(0);
            } else {
                buf.insert(0, '-');
            }
        }
        '.' => {
            if !buf.contains('.') {
                if buf.is_empty() || buf == "-" {
                    buf.push('0');
                }
                buf.push('.');
            }
        }
        '0'..='9' => {
            if buf.len() < 9 {
                buf.push(ch);
            }
        }
        _ => {}
    }
}

fn parse_numeric_opt(buf: &str) -> Option<f32> {
    if buf.is_empty() || buf == "-" || buf == "." || buf == "-." {
        return None;
    }
    buf.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn display_num(buf: &str, fallback: f32) -> String {
    if buf.is_empty() {
        format!("{fallback:.1}")
    } else {
        buf.to_string()
    }
}
