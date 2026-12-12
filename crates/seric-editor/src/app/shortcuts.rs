// 全局可自定义快捷键动作分发

use super::{
    AppScreen, AxisConstraint, EditorMode, MeshEditTool, PropertyTab, SelectMode, SericApp,
    TransformTool, WeightPaintTool, WorkMode,
};
use crate::config::keymap::ShortcutAction;
use crate::ui::viewport::modal_transform;
use eframe::egui;
use seric_core::Attachment;

impl SericApp {
    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // 打开自动口型窗口时允许按空格随时启停试听语音（文本框输入期间除外）
        if self.panels.show_lipsync_window {
            let text_editing = ctx.output(|o| o.ime.is_some());
            if !text_editing && !ctx.memory(|m| m.any_popup_open()) {
                let triggered = self.config.keymap.collect_triggered(ctx, true);
                if triggered.contains(&ShortcutAction::PlayPause) {
                    ctx.memory_mut(|m| {
                        if let Some(id) = m.focused() {
                            m.surrender_focus(id);
                        }
                    });
                    self.toggle_preview_play_lipsync();
                }
            }
            return;
        }
        if self.capturing_shortcut.is_some()
            || self.tutorial.show_hub || self.tutorial.show_onboarding_modal
            || self.panels.show_export_window || self.panels.show_texture_tool_window
            || self.panels.show_projects_window || self.panels.state_machine_playtest
            || self.view.path_draw.is_some()
            || self.view.bone_extrude.is_some() || self.view.bone_subdivide.is_some()
            || self.view.mesh_subdivide.is_some() || self.view.auto_mesh.is_some()
            || self.view.viewport_context_menu.is_some()
            || self.document.curve_editor.context_menu.is_some()
            || ctx.memory(|m| m.any_popup_open())
        {
            return;
        }
        let in_editor = self.panels.screen == AppScreen::Editor;
        // 非文本框控件（如菜单按钮、工具栏按钮、勾选框或系统文件弹窗返还焦点）残留焦点时，不阻断撤销/重做热键
        if ctx.wants_keyboard_input() {
            let editing_text = ctx.output(|o| o.ime.is_some());
            if !editing_text && in_editor && self.view.modal_transform.is_none() {
                let triggered = self.config.keymap.collect_triggered(ctx, true);
                for action in triggered {
                    if matches!(action, ShortcutAction::Undo | ShortcutAction::Redo) {
                        ctx.memory_mut(|m| {
                            if let Some(id) = m.focused() {
                                m.surrender_focus(id);
                            }
                        });
                        self.execute_shortcut(action, ctx);
                    }
                }
            }
            return;
        }
        if in_editor {
            // 活跃模态变换期间拦截全部热键：X/Y 锁轴、G/R/S 切换模式、Enter/Space 确认、Esc 取消
            if self.view.modal_transform.is_some() {
                let (esc, confirm, key_x, key_y, key_g, key_r, key_s) = ctx.input(|i| {
                    let plain = !i.modifiers.ctrl && !i.modifiers.alt;
                    (
                        i.key_pressed(egui::Key::Escape),
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space),
                        plain && i.key_pressed(egui::Key::X),
                        plain && i.key_pressed(egui::Key::Y),
                        plain && i.key_pressed(egui::Key::G),
                        plain && i.key_pressed(egui::Key::R),
                        plain && i.key_pressed(egui::Key::S),
                    )
                });
                if esc {
                    modal_transform::cancel_modal_transform(self);
                } else if confirm {
                    modal_transform::confirm_modal_transform(self);
                } else if key_x {
                    modal_transform::toggle_modal_axis(self, AxisConstraint::X);
                } else if key_y {
                    modal_transform::toggle_modal_axis(self, AxisConstraint::Y);
                } else if key_g {
                    modal_transform::switch_modal_kind(self, TransformTool::Move, ctx);
                } else if key_r {
                    modal_transform::switch_modal_kind(self, TransformTool::Rotate, ctx);
                } else if key_s {
                    modal_transform::switch_modal_kind(self, TransformTool::Scale, ctx);
                }
                return;
            }
            // Alt+Z 快捷切换图像虚化（透视 X-Ray，方便观察下方骨骼与参考线）
            if ctx.input(|i| i.modifiers.alt && !i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z)) {
                self.view.image_fade = !self.view.image_fade;
                self.rebuild_render_data();
                let lang = self.config.language;
                self.status_message = if self.view.image_fade {
                    format!(
                        "{} ({:.0}%)",
                        lang.text("已开启图像虚化 (Alt+Z)", "Image X-Ray Fade On (Alt+Z)"),
                        self.view.image_opacity * 100.0
                    )
                } else {
                    lang.text("已关闭图像虚化", "Image X-Ray Fade Off").to_string()
                };
                return;
            }
            // 模式隔离热键：Esc 先取消钢笔草稿，再退出编辑/权重模式；编辑模式 V/P/K/L/O 与 Enter/Backspace
            let wm = self.work_mode();
            if self.is_animate_deform_active() {
                let (esc, key_v, key_l, key_c, key_o) = ctx.input(|i| {
                    let plain = !i.modifiers.ctrl && !i.modifiers.alt;
                    (
                        i.key_pressed(egui::Key::Escape),
                        plain && i.key_pressed(egui::Key::V),
                        plain && i.key_pressed(egui::Key::L),
                        plain && i.key_pressed(egui::Key::C),
                        plain && i.key_pressed(egui::Key::O),
                    )
                });
                if esc {
                    self.exit_animate_deform_mode();
                    return;
                } else if key_v {
                    self.mesh.mesh_tool = MeshEditTool::MoveVertex;
                    return;
                } else if key_l {
                    self.activate_lattice_tool();
                    return;
                } else if key_c {
                    self.mesh.mesh_tool = MeshEditTool::ControlPoints;
                    return;
                } else if key_o {
                    self.mesh.soft_select = !self.mesh.soft_select;
                    self.status_message = if self.mesh.soft_select {
                        format!("软选衰减已开启（半径 {:.0}px，[ / ] 调半径）", self.mesh.soft_select_radius)
                    } else {
                        "软选衰减已关闭".to_string()
                    };
                    return;
                }
            }
            if wm == WorkMode::MeshEdit {
                let (esc, enter, back, key_v, key_p, key_k, key_o) = ctx.input(|i| {
                    let plain = !i.modifiers.ctrl && !i.modifiers.alt;
                    (
                        i.key_pressed(egui::Key::Escape),
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Backspace),
                        plain && i.key_pressed(egui::Key::V),
                        plain && i.key_pressed(egui::Key::P),
                        plain && i.key_pressed(egui::Key::K),
                        plain && i.key_pressed(egui::Key::O),
                    )
                });
                if esc {
                    if !self.mesh.pen_trace_contour.is_empty() || !self.mesh.pen_trace_interior.is_empty() {
                        self.mesh.pen_trace_contour.clear();
                        self.mesh.pen_trace_interior.clear();
                        self.status_message = "已取消当前钢笔描边草稿".to_string();
                        return;
                    }
                    if !self.mesh.pen_cut_points.is_empty() {
                        self.mesh.pen_cut_points.clear();
                        self.mesh.pen_cut_dragging = false;
                        self.status_message = "已取消当前钢笔切分折线".to_string();
                        return;
                    }
                } else if enter {
                    if let Some(si) = self.selection.selected_slot {
                        if self.mesh.mesh_tool == MeshEditTool::PenTrace && self.mesh.pen_trace_contour.len() >= 3 {
                            self.commit_pen_contour_mesh(si);
                            return;
                        }
                        if self.mesh.mesh_tool == MeshEditTool::Subdivide && self.mesh.pen_cut_points.len() >= 2 {
                            self.commit_pen_cut_polyline(si);
                            return;
                        }
                    }
                } else if back {
                    if self.mesh.mesh_tool == MeshEditTool::PenTrace {
                        if self.mesh.pen_trace_interior.pop().is_some()
                            || self.mesh.pen_trace_contour.pop().is_some()
                        {
                            self.status_message = format!(
                                "已撤销上一点（当前轮廓 {} 点 / 内点 {} 点）",
                                self.mesh.pen_trace_contour.len(),
                                self.mesh.pen_trace_interior.len()
                            );
                            return;
                        }
                    } else if self.mesh.mesh_tool == MeshEditTool::Subdivide
                        && self.mesh.pen_cut_points.pop().is_some()
                    {
                        self.status_message = format!("已撤销上一刀点（剩余 {} 点）", self.mesh.pen_cut_points.len());
                        return;
                    }
                } else if key_v {
                    self.mesh.mesh_tool = MeshEditTool::MoveVertex;
                    return;
                } else if key_p {
                    self.mesh.mesh_tool = MeshEditTool::PenTrace;
                    return;
                } else if key_k {
                    self.mesh.mesh_tool = MeshEditTool::Subdivide;
                    return;
                } else if key_o {
                    self.mesh.soft_select = !self.mesh.soft_select;
                    self.status_message = if self.mesh.soft_select {
                        format!("软选衰减已开启（半径 {:.0}px，[ / ] 调半径）", self.mesh.soft_select_radius)
                    } else {
                        "软选衰减已关闭".to_string()
                    };
                    return;
                }
            }
            if (wm == WorkMode::MeshEdit || wm == WorkMode::WeightPaint)
                && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                let back = if self.view.mode == EditorMode::Setup {
                    WorkMode::Setup
                } else {
                    WorkMode::Animate
                };
                self.set_work_mode(back);
                return;
            }
            if wm == WorkMode::WeightPaint {
                let tool_pick = ctx.input(|i| {
                    if i.modifiers.ctrl || i.modifiers.alt {
                        return None;
                    }
                    if i.key_pressed(egui::Key::V) || i.key_pressed(egui::Key::Q) {
                        Some(WeightPaintTool::Select)
                    } else if i.key_pressed(egui::Key::D) {
                        Some(WeightPaintTool::HardBind)
                    } else if i.key_pressed(egui::Key::E) {
                        Some(WeightPaintTool::Erase)
                    } else if i.key_pressed(egui::Key::K) {
                        Some(WeightPaintTool::Knife)
                    } else if i.key_pressed(egui::Key::Num1) {
                        Some(WeightPaintTool::Add)
                    } else if i.key_pressed(egui::Key::Num2) {
                        Some(WeightPaintTool::Subtract)
                    } else if i.key_pressed(egui::Key::Num3) {
                        Some(WeightPaintTool::Replace)
                    } else if i.key_pressed(egui::Key::Num4) {
                        Some(WeightPaintTool::Smooth)
                    } else if i.key_pressed(egui::Key::Num5) {
                        Some(WeightPaintTool::Sharpen)
                    } else if i.key_pressed(egui::Key::Num6) {
                        Some(WeightPaintTool::Gradient)
                    } else if i.key_pressed(egui::Key::Num7) {
                        Some(WeightPaintTool::Decay)
                    } else {
                        None
                    }
                });
                if let Some(bt) = tool_pick {
                    self.mesh.weight_tool = bt;
                    return;
                }
            }
        }
        let triggered = self.config.keymap.collect_triggered(ctx, in_editor);
        for action in triggered {
            self.execute_shortcut(action, ctx);
        }
    }

    // 执行单条已触发的自定义快捷键动作
    fn execute_shortcut(&mut self, action: ShortcutAction, ctx: &egui::Context) {
        let lang = self.config.language;
        match action {
            ShortcutAction::ToolSelect => self.view.tool = TransformTool::Select,
            ShortcutAction::ToolMove => {
                self.view.tool = TransformTool::Move;
                modal_transform::begin_modal_transform(self, TransformTool::Move, ctx);
            }
            ShortcutAction::ToolRotate => {
                self.view.tool = TransformTool::Rotate;
                modal_transform::begin_modal_transform(self, TransformTool::Rotate, ctx);
            }
            ShortcutAction::ToolScale => {
                self.view.tool = TransformTool::Scale;
                modal_transform::begin_modal_transform(self, TransformTool::Scale, ctx);
            }
            ShortcutAction::ResetCamera => self.fit_camera_to_skeleton(),
            ShortcutAction::ToggleMode => {
                let next = match self.work_mode() {
                    WorkMode::Setup => WorkMode::Animate,
                    _ => WorkMode::Setup,
                };
                self.set_work_mode(next);
            }
            ShortcutAction::ToggleMeshEdit => {
                // 动画模式下按 M 原地切换变形帧 FFD 子模式，不跳出到编辑模式
                if self.work_mode() == WorkMode::Animate {
                    if self.is_animate_deform_active() {
                        self.exit_animate_deform_mode();
                    } else {
                        self.enter_animate_deform(MeshEditTool::MoveVertex);
                    }
                } else if self.work_mode() == WorkMode::MeshEdit {
                    self.set_work_mode(WorkMode::Setup);
                } else {
                    self.set_work_mode(WorkMode::MeshEdit);
                }
            }
            ShortcutAction::ToggleWeightPaint => self.toggle_weight_paint_mode(),
            ShortcutAction::SubdivideMesh => {
                if self.work_mode() == WorkMode::MeshEdit || self.is_slot_focused_in_setup() {
                    self.begin_mesh_subdivide(false);
                } else if self.view.mode == EditorMode::Setup {
                    self.begin_bone_subdivide();
                } else {
                    self.begin_mesh_subdivide(false);
                }
            }
            ShortcutAction::AutoFitMesh => {
                // 快捷键直接按当前工程上次保存的自动网格参数立即细分，不弹设置窗
                self.autofit_selected_mesh();
            }
            ShortcutAction::Unsubdivide => {
                if self.work_mode() == WorkMode::MeshEdit || self.is_slot_focused_in_setup() {
                    self.unsubdivide_selected_mesh();
                } else if self.view.mode == EditorMode::Setup {
                    self.dissolve_selected_bones();
                } else {
                    self.unsubdivide_selected_mesh();
                }
            }
            ShortcutAction::BrushSizeDown => {
                if (self.work_mode() == WorkMode::MeshEdit || self.is_animate_deform_active())
                    && self.mesh.soft_select
                {
                    self.mesh.soft_select_radius = (self.mesh.soft_select_radius - 10.0).clamp(16.0, 260.0);
                    self.status_message = format!("软选衰减半径: {:.0}px", self.mesh.soft_select_radius);
                } else {
                    self.mesh.weight_brush_radius = (self.mesh.weight_brush_radius - 6.0).clamp(10.0, 180.0);
                    self.status_message = format!("权重笔刷半径: {:.0}px", self.mesh.weight_brush_radius);
                }
            }
            ShortcutAction::BrushSizeUp => {
                if (self.work_mode() == WorkMode::MeshEdit || self.is_animate_deform_active())
                    && self.mesh.soft_select
                {
                    self.mesh.soft_select_radius = (self.mesh.soft_select_radius + 10.0).clamp(16.0, 260.0);
                    self.status_message = format!("软选衰减半径: {:.0}px", self.mesh.soft_select_radius);
                } else {
                    self.mesh.weight_brush_radius = (self.mesh.weight_brush_radius + 6.0).clamp(10.0, 180.0);
                    self.status_message = format!("权重笔刷半径: {:.0}px", self.mesh.weight_brush_radius);
                }
            }
            ShortcutAction::CycleSelectMode => {
                self.selection.select_mode = match self.selection.select_mode {
                    SelectMode::Both => SelectMode::BonesOnly,
                    SelectMode::BonesOnly => SelectMode::ImagesOnly,
                    SelectMode::ImagesOnly => SelectMode::Both,
                };
                self.status_message = match self.selection.select_mode {
                    SelectMode::Both => "视口选择模式：骨骼 + 图像".to_string(),
                    SelectMode::BonesOnly => "视口选择模式：仅骨骼".to_string(),
                    SelectMode::ImagesOnly => "视口选择模式：仅图像（可直接拖框选图）".to_string(),
                };
            }
            ShortcutAction::ToggleBones => {
                let v = !self.active_page().show_bones;
                self.active_page_mut().show_bones = v;
                self.save_config();
            }
            ShortcutAction::ToggleBoneCompensation => {
                self.view.compensate_bones = !self.view.compensate_bones;
                self.status_message = if self.view.compensate_bones {
                    lang.text(
                        "已开启「骨骼补偿」：移动/旋转父骨时子骨骼原地不动",
                        "Bone Compensation ON: child bones stay fixed in world space",
                    )
                    .to_string()
                } else {
                    lang.text(
                        "已关闭「骨骼补偿」：子骨骼随父骨联动",
                        "Bone Compensation OFF: child bones follow parent",
                    )
                    .to_string()
                };
            }
            ShortcutAction::ToggleImageCompensation => {
                self.view.compensate_images = !self.view.compensate_images;
                self.status_message = if self.view.compensate_images {
                    lang.text(
                        "已开启「调骨不带图」：物体模式调整骨骼时图像原地不动",
                        "Image Compensation ON: bones move independently of images",
                    )
                    .to_string()
                } else {
                    lang.text(
                        "已关闭「调骨不带图」：物体模式调整骨骼时图像随骨移动",
                        "Image Compensation OFF: images move with bones",
                    )
                    .to_string()
                };
            }
            ShortcutAction::ToggleGrid => {
                let v = !self.active_page().show_grid;
                self.active_page_mut().show_grid = v;
                self.save_config();
            }
            ShortcutAction::ToggleMeshWireframe => {
                self.mesh.show_mesh_wireframe = !self.mesh.show_mesh_wireframe;
                self.status_message = if self.mesh.show_mesh_wireframe {
                    lang.text("已显示网格线框与顶点", "Mesh wireframe shown").to_string()
                } else {
                    lang.text("已隐藏网格线框与顶点（可按 Shift+M 恢复）", "Mesh wireframe hidden (Shift+M to show)").to_string()
                };
            }
            ShortcutAction::ToggleOnionSkin => {
                let v = !self.active_page().show_onion_skin;
                self.active_page_mut().show_onion_skin = v;
                self.save_config();
            }
            ShortcutAction::ToggleOnionSettings => {
                self.view.show_onion_popover = !self.view.show_onion_popover;
            }
            ShortcutAction::PlayPause => {
                if self.work_mode() != WorkMode::Animate {
                    self.set_work_mode(WorkMode::Animate);
                }
                self.toggle_playback();
                if self.document.playing {
                    self.clear_pending_manual_edits();
                }
            }
            ShortcutAction::StepPrevFrame | ShortcutAction::StepNextFrame => {
                let step = 1.0 / self.config.default_fps.max(1) as f32;
                let dur = self.current_duration().max(step);
                let delta = if action == ShortcutAction::StepNextFrame { step } else { -step };
                let now = self.document.instance.time;
                let frame = (now / step).round();
                let next_t = if (frame * step - now).abs() <= crate::app::KEY_EPS {
                    (frame + delta.signum()) * step
                } else {
                    now + delta
                }.clamp(0.0, dur);
                self.seek_to_time(next_t);
            }
            ShortcutAction::JumpStart => {
                self.seek_to_time(0.0);
            }
            ShortcutAction::JumpEnd => {
                let dur = self.current_duration();
                self.seek_to_time(dur);
            }
            ShortcutAction::PrevAnimation => self.cycle_animation(-1),
            ShortcutAction::NextAnimation => self.cycle_animation(1),
            ShortcutAction::ToggleLoop => self.document.instance.looping = !self.document.instance.looping,
            ShortcutAction::ToggleAutoKey => {
                self.document.auto_key = !self.document.auto_key;
                let key_lbl = self.config.keymap.label(ShortcutAction::InsertKeyframe);
                self.status_message = if self.document.auto_key {
                    "已开启自动关键帧（仅写入当前修改的通道）".to_string()
                } else {
                    format!("已关闭自动关键帧（修改将暂存并标红提醒，按 {key_lbl} 写入）")
                };
            }
            ShortcutAction::InsertKeyframe => {
                if self.is_animate_deform_active()
                    && let Some(si) = self.selection.selected_slot
                {
                    self.key_current_mesh_deform(si);
                } else if self.view.mode == EditorMode::Animate
                    && self.document.dirty_bones.is_empty()
                    && let Some(si) = self.selection.selected_slot
                    && matches!(self.document.attachment(si), Some(Attachment::Particle(_)))
                {
                    let cur_rate = self
                        .document
                        .instance
                        .slot_states
                        .get(si)
                        .map_or(1.0, |s| s.particle_rate_scale);
                    let next_rate = if cur_rate > 0.5 { 0.0 } else { 1.0 };
                    self.key_particle_rate_at_playhead(si, next_rate);
                } else if self.view.mode == EditorMode::Animate
                    && self.document.dirty_bones.is_empty()
                    && let Some(si) = self.selection.selected_slot
                    && matches!(self.document.attachment(si), Some(Attachment::Trail(_)))
                {
                    let cur_on = self
                        .document
                        .instance
                        .slot_states
                        .get(si)
                        .map_or(true, |s| s.trail_active);
                    self.key_trail_active_at_playhead(si, !cur_on);
                } else if self.view.mode == EditorMode::Animate
                    && self.document.dirty_bones.is_empty()
                    && let Some((si, _)) = self.mesh.special_selected_point
                    && self.selection.selected_slot == Some(si)
                    && matches!(
                        self.document.attachment(si),
                        Some(Attachment::Path(_) | Attachment::Clipping(_) | Attachment::BoundingBox(_))
                    )
                {
                    self.key_special_attachment_deform(si, false);
                } else {
                    self.insert_keyframe_smart();
                }
            }
            ShortcutAction::KeyAllChannels => {
                if self.view.mode == EditorMode::Animate
                    && self.document.dirty_bones.is_empty()
                    && let Some(si) = self.selection.selected_slot
                    && matches!(self.document.attachment(si), Some(Attachment::Particle(_)))
                {
                    self.key_particle_burst_at_playhead(si, self.view.particle_quick_burst);
                } else {
                    self.insert_keyframe_all_channels();
                }
            }
            ShortcutAction::DeleteKeyframe => {
                if self.view.mode == EditorMode::Animate {
                    self.delete_keyframe_near_now();
                }
            }
            ShortcutAction::ToggleGraphEditor => {
                self.toggle_curve_window();
            }
            ShortcutAction::Undo => self.undo(),
            ShortcutAction::Redo => self.redo(),
            ShortcutAction::CopyPose => {
                if self.view.mode == EditorMode::Setup {
                    if self.is_slot_focused_in_setup() {
                        self.copy_selected_slots();
                    } else {
                        self.copy_selected_bones();
                    }
                } else if let Some(&pose) = self.document.instance.local_poses.get(self.selection.selected_bone) {
                    self.document.copied_pose = Some(pose);
                    self.status_message = lang.text("已复制当前骨骼姿态", "Copied bone pose").to_string();
                }
            }
            ShortcutAction::PastePose => {
                if self.view.mode == EditorMode::Setup {
                    if self.is_slot_focused_in_setup() && !self.document.slot_clipboard.slots.is_empty() {
                        self.paste_copied_slots();
                    } else if !self.document.bone_clipboard.nodes.is_empty() {
                        self.paste_copied_bones();
                    } else if !self.document.slot_clipboard.slots.is_empty() {
                        self.paste_copied_slots();
                    } else {
                        self.paste_copied_bones();
                    }
                } else if let Some(pose) = self.document.copied_pose {
                    self.push_history_snapshot();
                    self.apply_edited_pose(self.selection.selected_bone, pose);
                    self.status_message = lang.text("已粘贴骨骼姿态", "Pasted bone pose").to_string();
                }
            }
            ShortcutAction::ResetBonePose => self.reset_selected_bones_pose(),
            ShortcutAction::AddChildBone => self.add_child_bone(),
            ShortcutAction::ExtrudeBone => {
                self.begin_bone_extrude();
            }
            ShortcutAction::DuplicateSelected => {
                if self.view.mode == EditorMode::Setup {
                    if self.is_slot_focused_in_setup() {
                        if self.duplicate_selected_slots_in_place() > 0 {
                            modal_transform::begin_modal_transform(self, TransformTool::Move, ctx);
                        }
                    } else if self.duplicate_selected_bones_in_place() > 0 {
                        modal_transform::begin_modal_transform(self, TransformTool::Move, ctx);
                    }
                }
            }
            ShortcutAction::CreateBoneFromSlot => {
                self.create_bones_for_selected_slots();
            }
            ShortcutAction::DeleteBone => {
                if self.is_animate_deform_active() {
                    if self.mesh.mesh_tool == MeshEditTool::ControlPoints {
                        self.delete_selected_control_pins();
                    }
                } else if self.work_mode() == WorkMode::MeshEdit {
                    if self.mesh.mesh_tool == MeshEditTool::ControlPoints {
                        self.delete_selected_control_pins();
                    } else {
                        self.remove_selected_mesh_vertex();
                    }
                } else if self.work_mode() != WorkMode::WeightPaint {
                    if let Some((si, pi)) = self.mesh.special_selected_point
                        && self.selection.selected_slot == Some(si)
                        && self.remove_special_control_point(si, pi)
                    {
                        return;
                    }
                    if self.view.mode == EditorMode::Setup && self.is_slot_focused_in_setup() {
                        self.delete_selected_slots();
                    } else {
                        self.delete_selected_bone();
                    }
                }
            }
            ShortcutAction::SelectAllBones => self.select_all_visible_bones(),
            ShortcutAction::SelectBoneChain => self.select_bone_chain(self.selection.selected_bone),
            ShortcutAction::SelectParentBone => self.select_parent_bone(),
            ShortcutAction::SelectChildBone => self.select_child_bone(),
            ShortcutAction::HideSelected => self.hide_selected(),
            ShortcutAction::UnhideAll => self.unhide_all(),
            ShortcutAction::IsolateSelected => self.isolate_selected(),
            ShortcutAction::OpenImagePanel => self.open_property_tab(PropertyTab::Slot),
            ShortcutAction::OpenIkPanel => self.open_property_tab(PropertyTab::Ik),
            ShortcutAction::OpenPhysicsPanel => self.open_property_tab(PropertyTab::Physics),
            ShortcutAction::NewProject => self.create_blank_project(ctx),
            ShortcutAction::OpenProject => self.open_seric_dialog(ctx),
            ShortcutAction::SaveProject => self.save_seric_dialog(),
            ShortcutAction::SaveAs => self.save_as_dialog(),
            ShortcutAction::ExportPackage => self.export_project_package_dialog(),
            ShortcutAction::ExportSrb => self.export_srb_dialog(),
            ShortcutAction::OpenPreferences => {
                self.panels.show_preferences_window = !self.panels.show_preferences_window;
            }
            ShortcutAction::SwitchStartPage => self.panels.screen = AppScreen::Start,
            ShortcutAction::SwitchProjectsPage => {
                if self.panels.show_projects_window {
                    self.panels.show_projects_window = false;
                } else {
                    self.open_projects_window();
                }
            }
            ShortcutAction::SwitchEditorPage => self.panels.screen = AppScreen::Editor,
        }
    }
}
