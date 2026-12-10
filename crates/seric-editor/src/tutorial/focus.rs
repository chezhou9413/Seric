// 教程焦点聚光灯与界面实景操作示范层（精准挖空聚焦、引导虚线、指向气泡与动态模拟指针）

use super::text::lesson_text;
use crate::app::{EditorMode, OutlinerTab, PropertyTab, SericApp, TransformTool, WorkMode};
use crate::ui::theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Id, LayerId, Order, Pos2, Rect, Shape, Stroke, StrokeKind,
    Vec2,
};
use seric_core::Vec2 as CoreVec2;
use seric_plugin_api::{tutorial::{EffectCreationPreset, EffectKeyAction}, TutorialDemo, TutorialGoal, TutorialStep};
use std::f32::consts::TAU;

// 界面实景手势示范类型
#[derive(Clone, Copy)]
enum LiveGesture {
    ClickButton,
    PanZoom,
    DragMove,
    DragRotate,
    DragScale,
    MeshEdit,
    PaintStroke,
    ScrubAndKey,
}

pub(super) struct ResolvedFocus {
    pub(super) rect: Rect,
    is_canvas: bool,
    in_open_menu: bool,
    callout: Option<&'static str>,
    gesture: LiveGesture,
    bone_anchor: Option<(Pos2, Pos2)>,
}

//卡片避让和聚光绘制使用同一次目标解析。
pub(super) fn current_focus(app: &SericApp) -> Option<ResolvedFocus> {
    app.tutorial_highlight_target()?;
    resolve_focus(app, app.tutorial.current_step()?)
}

//让卡片始终位于聚光层之上，遮罩本身不参与指针命中。
fn focus_painter(ctx: &egui::Context, card: LayerId) -> egui::Painter {
    let scrim = LayerId::new(Order::Foreground, Id::new("seric_tut_focus_scrim"));
    ctx.move_to_top(scrim);
    ctx.set_sublayer(scrim, card);
    ctx.layer_painter(scrim)
}

//绘制聚光遮罩和手势，并按卡片的实际位置连接指引线。
pub(super) fn paint_tutorial_focus(
    app: &mut SericApp, ctx: &egui::Context, dt: f32, card: LayerId, resolved: Option<ResolvedFocus>,
) {
    let target_alpha = if resolved.is_some() && app.tutorial.focus_mode {
        1.0
    } else {
        0.0
    };
    let k = 1.0 - (-12.0 * dt.clamp(0.001, 0.05)).exp();
    app.tutorial.spotlight_alpha += (target_alpha - app.tutorial.spotlight_alpha) * k;
    if (app.tutorial.spotlight_alpha - target_alpha).abs() < 0.01 {
        app.tutorial.spotlight_alpha = target_alpha;
    }

    let Some(focus) = resolved else {
        app.tutorial.spotlight_rect = None;
        return;
    };

    let show_gesture = app.tutorial.show_demo_anim && app.tutorial.current_step().is_some_and(|step|
        step.demo.is_some() || !matches!(step.goal, TutorialGoal::ClickNext));
    if !show_gesture && app.tutorial.spotlight_alpha == 0.0 && !app.tutorial.focus_mode {
        app.tutorial.spotlight_rect = None;
        return;
    }

    // 在步骤切换或子目标切换时平滑过渡聚光灯窗口
    let smooth_rect = match app.tutorial.spotlight_rect {
        Some(prev) => lerp_rect(prev, focus.rect, 1.0 - (-14.0 * dt.clamp(0.001, 0.05)).exp()),
        None => focus.rect,
    };
    app.tutorial.spotlight_rect = Some(smooth_rect);

    let screen = ctx.screen_rect();
    let pal = theme::palette();
    let t = ctx.input(|i| i.time) as f32;
    let menu_open = app.tutorial.any_menu_open
        || ctx.memory(|m| m.any_popup_open())
        || app.view.viewport_context_menu.is_some()
        || app.document.curve_editor.context_menu.is_some()
        || app.view.show_onion_popover
        || app.view.show_fade_popover;

    let tool_open = app.panels.show_lipsync_window || app.panels.show_state_machine_window
        || app.panels.show_retarget_window || app.panels.show_blend_pad_window
        || app.tutorial.frame_targets.contains_key("plugin_floating_window");
    //菜单展开时只标记菜单项，工具浮窗中也能看到指向主界面的下一步。
    if menu_open || tool_open {
        if !menu_open || focus.in_open_menu {
            let menu_painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("seric_tut_menu_ring")));
            let pulse = (t * 4.8).sin() * 0.5 + 0.5;
            let ring_col = with_alpha(pal.accent_warm, (185.0 + pulse * 70.0) as u8);
            let ring_rect = focus.rect.expand(2.0).intersect(screen);
            menu_painter.rect_stroke(
                ring_rect,
                CornerRadius::same(5),
                Stroke::new(2.2_f32, ring_col),
                StrokeKind::Outside,
            );
        }
        ctx.request_repaint();
        return;
    }
    let painter = focus_painter(ctx, card);

    let near_edge = smooth_rect.top() < screen.top() + 8.0
        || smooth_rect.left() < screen.left() + 8.0
        || smooth_rect.bottom() > screen.bottom() - 8.0
        || smooth_rect.right() > screen.right() - 8.0;
    let pad = if focus.is_canvas || smooth_rect.width() > 260.0 || near_edge {
        2.0
    } else {
        5.0
    };
    // 贴近屏幕边缘的目标（如顶栏「工具」菜单）保持四边对称留白，避免上边被裁切导致视觉下偏
    let safe_bounds = screen.shrink(2.0);
    let hole = smooth_rect.expand(pad).intersect(if safe_bounds.is_positive() { safe_bounds } else { screen });
    if !hole.is_positive() { return; }
    let scrim_mul = app.tutorial.spotlight_alpha;

    // 1. 四周柔和聚光灯暗幕（纯绘制层，不吞噬任何真实点击或快捷键）
    if scrim_mul > 0.02 {
        let base_a = if pal.is_light { 86.0 } else { 138.0 };
        let veil = if pal.is_light {
            Color32::from_rgba_unmultiplied(18, 24, 36, (base_a * scrim_mul) as u8)
        } else {
            Color32::from_rgba_unmultiplied(6, 8, 14, (base_a * scrim_mul) as u8)
        };
        if hole.top() > screen.top() {
            painter.rect_filled(
                Rect::from_min_max(screen.min, Pos2::new(screen.right(), hole.top())),
                0.0,
                veil,
            );
        }
        if hole.bottom() < screen.bottom() {
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(screen.left(), hole.bottom()), screen.max),
                0.0,
                veil,
            );
        }
        if hole.left() > screen.left() {
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(screen.left(), hole.top()),
                    Pos2::new(hole.left(), hole.bottom()),
                ),
                0.0,
                veil,
            );
        }
        if hole.right() < screen.right() {
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(hole.right(), hole.top()),
                    Pos2::new(screen.right(), hole.bottom()),
                ),
                0.0,
                veil,
            );
        }
    }

    // 2. 聚光灯高亮呼吸金框与双层扩散涟漪
    let accent = pal.accent_warm;
    let pulse = (t * 4.4).sin() * 0.5 + 0.5;
    let ring_col = with_alpha(accent, (165.0 + pulse * 85.0) as u8);
    let glow_col = with_alpha(accent, (36.0 + pulse * 48.0) as u8);
    painter.rect_stroke(
        hole.expand(3.0),
        CornerRadius::same(10),
        Stroke::new(4.5_f32, glow_col),
        StrokeKind::Outside,
    );
    painter.rect_stroke(
        hole,
        CornerRadius::same(8),
        Stroke::new(2.2_f32, ring_col),
        StrokeKind::Outside,
    );

    if app.tutorial.focus_mode && !focus.is_canvas {
        for phase_off in [0.0_f32, 0.5_f32] {
            let rp = (t * 0.68 + phase_off).fract();
            let ease = 1.0 - (1.0 - rp).powi(2);
            let a = ((1.0 - rp) * 140.0) as u8;
            painter.rect_stroke(
                hole.expand(2.0 + ease * 14.0),
                CornerRadius::same((8.0 + ease * 4.0) as u8),
                Stroke::new(1.5_f32, with_alpha(accent, a)),
                StrokeKind::Outside,
            );
        }
    }

    // 3. 焦点模式下绘制步骤卡片到目标区域的引导虚线与浮空指向标签
    if app.tutorial.focus_mode {
        if let Some(card_rect) = app.tutorial.step_card_rect {
            paint_leader_tether(&painter, card_rect, hole, accent, t);
        }
        if let Some(callout) = focus.callout {
            paint_callout_badge(&painter, screen, hole, &lesson_text(&app.config.keymap, callout), pal, t);
        }
    }

    // 4. 在目标位置播放实景手势示范动画（当用户鼠标靠近操作点时自动淡化避让）
    if show_gesture {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        paint_live_gesture(&painter, hole, &focus, pointer, pal, t);
    }

    ctx.request_repaint();
}

// 解析当前步骤应聚焦的精准目标矩形与实时示范动作（按真实界面层级自动分阶段引导）
fn resolve_focus(app: &SericApp, step: &TutorialStep) -> Option<ResolvedFocus> {
    let demo = step.demo.unwrap_or_else(|| TutorialDemo::infer(&step.goal));
    let selected_bone_name = app
        .document
        .skeleton
        .bones
        .get(app.selection.selected_bone)
        .map(|b| b.name.as_str())
        .unwrap_or("");

    let play_goal = matches!(&step.goal, TutorialGoal::TogglePlayback | TutorialGoal::PlayCurrentClip)
        || matches!(&step.goal, TutorialGoal::ActionEvent { event } if event == "animation_playing");
    let wireframe_goal = matches!(&step.goal, TutorialGoal::ToggleGridOrWireframe)
        || matches!(&step.goal, TutorialGoal::ActionEvent { event } if event == "mesh_wireframe_hidden");
    let (target_id, gesture, callout) = match &step.goal {
        TutorialGoal::BoneTransformed { .. }
            if matches!(app.work_mode(), WorkMode::MeshEdit | WorkMode::WeightPaint) =>
        {
            (
                "mode_setup",
                LiveGesture::ClickButton,
                "先切回「物体」或「动画」模式",
            )
        }
        TutorialGoal::BoneTransformed { .. } if app.is_slot_focused_in_setup() => (
            "outliner_panel", LiveGesture::ClickButton, "先在大纲层级树选中目标骨骼",
        ),
        TutorialGoal::BoneTransformed { .. } if app.view.modal_transform.is_some() => (
            "viewport_canvas",
            LiveGesture::DragMove,
            "移动鼠标或输入数值，左键 / Enter 确认变换",
        ),
        TutorialGoal::BoneTransformed { channel } => match channel.as_deref() {
            Some("translate" | "move") if app.view.tool != TransformTool::Move => (
                "tool_move",
                LiveGesture::ClickButton,
                "先点移动工具（或按 {ToolMove}）",
            ),
            Some("translate" | "move") => (
                "viewport_canvas",
                LiveGesture::DragMove,
                "拖动或按 {ToolMove} 移动骨骼",
            ),
            Some("rotate") if app.view.tool != TransformTool::Rotate => (
                "tool_rotate",
                LiveGesture::ClickButton,
                "先点旋转工具（或按 {ToolRotate}）",
            ),
            Some("rotate") => (
                "viewport_canvas",
                LiveGesture::DragRotate,
                "拖动旋转环或按 {ToolRotate} 转动",
            ),
            Some("scale") if app.view.tool != TransformTool::Scale => (
                "tool_scale",
                LiveGesture::ClickButton,
                "先点缩放工具（或按 {ToolScale}）",
            ),
            Some("scale") => (
                "viewport_canvas",
                LiveGesture::DragScale,
                "拖动或按 {ToolScale} 缩放骨骼",
            ),
            _ => (
                "viewport_canvas",
                LiveGesture::DragMove,
                "在画布拖动调整骨骼",
            ),
        },
        TutorialGoal::BoneSelected { .. } => (
            "outliner_goal_bone", LiveGesture::ClickButton, "在大纲层级树选中步骤指定的骨骼",
        ),
        TutorialGoal::ConstraintCountIncreased { kind }
            if kind.as_deref() == Some("ik")
                && step.highlight_target.as_deref() == Some("manual_ik") =>
        {
            (
                "manual_ik",
                LiveGesture::ClickButton,
                "点大纲底部「+ 新建...」→ IK 约束（手动绑定）",
            )
        }
        TutorialGoal::ConstraintCountIncreased { kind } if kind.as_deref() == Some("ik") => (
            "btn_create_ik",
            LiveGesture::ClickButton,
            "点大纲底部「+ 新建...」→ IK 约束",
        ),
        TutorialGoal::ConstraintCountIncreased { kind } if kind.as_deref() == Some("path") => {
            if app.view.path_draw.is_some() {
                (
                    "viewport_canvas",
                    LiveGesture::MeshEdit,
                    "画布点击 2 个以上锚点，Enter 或右键完成路径",
                )
            } else {
                (
                    "btn_add_path_constraint",
                    LiveGesture::ClickButton,
                    "点大纲底部「+ 新建...」→ 路径约束（画路径并绑定）",
                )
            }
        }
        TutorialGoal::PhysicsOnBone { bone } if selected_bone_name != bone.as_str() => (
            "outliner_goal_bone",
            LiveGesture::ClickButton,
            "先在大纲层级树选中目标骨骼",
        ),
        TutorialGoal::PhysicsOnBone { .. } => (
            "single_physics",
            LiveGesture::ClickButton,
            "点大纲底部「+ 新建...」→ 物理约束（单骨）",
        ),
        TutorialGoal::PhysicsParameter { .. } if app.panels.prop_tab != PropertyTab::Physics => (
            "prop_tab_physics",
            LiveGesture::ClickButton,
            "先切到右侧「物理」页签",
        ),
        TutorialGoal::PhysicsParameter { bone, .. }
            if app.physics.rig_filter_selected_only && selected_bone_name != bone.as_str() =>
        {
            (
                "outliner_goal_bone",
                LiveGesture::ClickButton,
                "先在大纲层级树选中目标骨骼",
            )
        }
        TutorialGoal::PhysicsParameter { .. } => (
            "physics_parameter", LiveGesture::ClickButton, "调整步骤中指定骨骼的物理参数",
        ),
        TutorialGoal::BonePositionKeys { bone, count, time } => {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if selected_bone_name != bone.as_str() {
                (
                    "outliner_goal_bone",
                    LiveGesture::ClickButton,
                    "先在大纲层级树选中目标骨骼",
                )
            } else if time.is_some() && app.document.playing {
                ("timeline_play", LiveGesture::ClickButton, "暂停播放")
            } else if time.is_some_and(|t| !super::goals::near_lesson_time(app, t)) {
                lesson_ruler_focus(app)
            } else {
                let now = app.document.instance.time;
                let bone_idx = app.selection.selected_bone;
                let has_other_time = app
                    .document
                    .instance
                    .current_animation
                    .and_then(|i| app.document.skeleton.animations.get(i))
                    .is_some_and(|a| {
                        a.bone_tracks.iter().any(|t| {
                            t.bone_index == bone_idx
                                && super::goals::position_key_times(t).any(|time| (time - now).abs() >= 0.08)
                        })
                    });
                if time.is_none() && *count > 1 && !has_other_time {
                    (
                        "timeline_bar",
                        LiveGesture::ScrubAndKey,
                        "在底部标尺选择卡片指定的时间",
                    )
                } else {
                    (
                        "viewport_canvas",
                        LiveGesture::DragMove,
                        "拖动目标骨骼再按 {InsertKeyframe} 写入位移帧",
                    )
                }
            }
        }
        TutorialGoal::IkBound { .. } if app.panels.prop_tab != PropertyTab::Ik => (
            "prop_tab_ik",
            LiveGesture::ClickButton,
            "先切到右侧「IK」页签",
        ),
        TutorialGoal::BrushBone { .. } if app.work_mode() != WorkMode::WeightPaint => (
            "mode_weight",
            LiveGesture::ClickButton,
            "先切到「权重」模式 ({ToggleWeightPaint})",
        ),
        TutorialGoal::BrushBone { .. } => (
            "hud_weight_bone",
            LiveGesture::ClickButton,
            "在底部下拉框切换刷权重的目标骨",
        ),
        TutorialGoal::WeightPainted if app.work_mode() != WorkMode::WeightPaint => (
            "mode_weight",
            LiveGesture::ClickButton,
            "先切到「权重」模式 ({ToggleWeightPaint})",
        ),
        TutorialGoal::SwitchWorkMode { mode }
            if mode.eq_ignore_ascii_case("mesh_edit") && !app.can_enter_edit_mode() =>
        {
            (
                "outliner_panel",
                LiveGesture::ClickButton,
                "先在大纲点选一张图像/网格插槽",
            )
        }
        TutorialGoal::MeshModified if app.view.anim_deform_mode => (
            "viewport_canvas",
            LiveGesture::MeshEdit,
            "拖动晶格角点、操控钉或网格顶点做变形",
        ),
        TutorialGoal::ActionEvent { event }
            if event == "deform_key_created" && app.work_mode() != WorkMode::Animate =>
        {
            (
                "mode_animate",
                LiveGesture::ClickButton,
                "先切到「动画」模式 ({ToggleMode})",
            )
        }
        TutorialGoal::ActionEvent { event } if event == "deform_key_created" && !app.view.anim_deform_mode => {
            if !app.can_enter_edit_mode() {
                (
                    "outliner_panel",
                    LiveGesture::ClickButton,
                    "先在大纲点选一张图像/网格插槽",
                )
            } else {
                (
                    "btn_hud_ffd_lattice",
                    LiveGesture::ClickButton,
                    "先点底部「晶格/控制点/顶点变形 (FFD)」进入变形模式",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "deform_key_created" => (
            "viewport_canvas", LiveGesture::MeshEdit, "拖动晶格角点、操控钉或网格顶点做变形",
        ),
        TutorialGoal::MeshModified if app.work_mode() != WorkMode::MeshEdit => {
            if !app.can_enter_edit_mode() {
                (
                    "outliner_panel",
                    LiveGesture::ClickButton,
                    "先在大纲点选一张图像/网格插槽",
                )
            } else {
                (
                    "mode_mesh",
                    LiveGesture::ClickButton,
                    "先切到「编辑」模式 ({ToggleMeshEdit})",
                )
            }
        }
        _ if wireframe_goal && step.highlight_target.as_deref() == Some("btn_wireframe")
                && !app.is_mesh_viewport_active() =>
        {
            if app.can_enter_edit_mode() {
                (
                    "mode_mesh",
                    LiveGesture::ClickButton,
                    "先切到「编辑」模式 ({ToggleMeshEdit})",
                )
            } else {
                (
                    "outliner_panel",
                    LiveGesture::ClickButton,
                    "先在大纲点选一张图像/网格插槽",
                )
            }
        }
        TutorialGoal::ActionEvent { event }
            if event == "toggle_multi_skin" && app.panels.prop_tab != PropertyTab::Rig =>
        {
            (
                "prop_tab_rig",
                LiveGesture::ClickButton,
                "先切到右侧「约束」页签",
            )
        }
        TutorialGoal::ActionEvent { event } if event == "add_secondary_skeleton" => {
            if app.tutorial.frame_targets.contains_key("btn_scene_dup") {
                ("btn_scene_dup", LiveGesture::ClickButton, "点击「+ 复制对照」")
            } else {
                (
                    "outliner_scene_header",
                    LiveGesture::ClickButton,
                    "先点这里展开「多骨架场景」",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "key_draw_order" => {
            if app.view.mode != EditorMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if app.selection.outliner_tab != OutlinerTab::DrawOrder {
                (
                    "outliner_tab_draw_order",
                    LiveGesture::ClickButton,
                    "先切到大纲「绘制顺序」页签",
                )
            } else {
                (
                    "btn_key_draw_order",
                    LiveGesture::ClickButton,
                    "点「记录绘制顺序」写入当前帧",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "enter_animate_deform" => {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if !app.can_enter_edit_mode() {
                (
                    "outliner_panel",
                    LiveGesture::ClickButton,
                    "先在大纲点选一张图像/网格插槽",
                )
            } else {
                (
                    "btn_hud_ffd_lattice",
                    LiveGesture::ClickButton,
                    "点底部「晶格/控制点/顶点变形 (FFD)」进入变形模式",
                )
            }
        }
        TutorialGoal::PathPositionKey { time, min, max } => {
            if app.work_mode() != WorkMode::Animate {
                ("mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})")
            } else if app.document.playing {
                ("timeline_play", LiveGesture::ClickButton, "暂停播放")
            } else if !super::goals::near_lesson_time(app, *time) {
                lesson_ruler_focus(app)
            } else if app.panels.prop_tab != PropertyTab::Rig {
                ("prop_tab_rig", LiveGesture::ClickButton, "先切到右侧「约束」页签")
            } else if app.document.skeleton.constraints.iter().enumerate().any(|(i, c)| {
                matches!(c, seric_core::Constraint::Path(path) if (*min..=*max).contains(&app.effective_path_state(i, path).0))
            }) {
                ("btn_key_path", LiveGesture::ClickButton, "记录路径帧")
            } else {
                ("slider_path_position", LiveGesture::DragMove, "把路径进度调到卡片指定的范围")
            }
        }
        TutorialGoal::ActionEvent { event } if event == "path_key_start" => {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if app.panels.prop_tab != PropertyTab::Rig {
                (
                    "prop_tab_rig",
                    LiveGesture::ClickButton,
                    "先切到右侧「约束」页签",
                )
            } else {
                (
                    "btn_key_path",
                    LiveGesture::ClickButton,
                    "先在当前起点点「记录路径帧」记下第 1 帧",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "path_key_animated" => {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if app.panels.prop_tab != PropertyTab::Rig {
                (
                    "prop_tab_rig",
                    LiveGesture::ClickButton,
                    "先切到右侧「约束」页签",
                )
            } else {
                let now = app.document.instance.time;
                let anim = app
                    .document
                    .instance
                    .current_animation
                    .and_then(|i| app.document.skeleton.animations.get(i));
                let has_any_key = anim.is_some_and(|a| {
                    a.path_tracks.iter().any(|t| !t.position.is_empty())
                });
                let has_other_time = anim.is_some_and(|a| {
                    a.path_tracks
                        .iter()
                        .any(|t| t.position.iter().any(|k| (k.time - now).abs() >= 0.08))
                });
                if !has_any_key {
                    (
                        "btn_key_path",
                        LiveGesture::ClickButton,
                        "先在当前起点点「记录路径帧」记下第 1 帧",
                    )
                } else if !has_other_time {
                    (
                        "timeline_bar",
                        LiveGesture::ScrubAndKey,
                        "先在底部时间轴把播放头拖到另一个时间点（如 0.9s）",
                    )
                } else {
                    (
                        "slider_path_position",
                        LiveGesture::DragMove,
                        "拖动这里的「路径进度」滑条到 0.7～1.0（自动写第 2 帧）",
                    )
                }
            }
        }
        TutorialGoal::ActionEvent { event } if event == "deform_key_animated" => {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if !app.view.anim_deform_mode {
                (
                    "btn_hud_ffd_lattice",
                    LiveGesture::ClickButton,
                    "先点底部「晶格/控制点/顶点变形 (FFD)」进入变形模式",
                )
            } else {
                let now = app.document.instance.time;
                let anim = app
                    .document
                    .instance
                    .current_animation
                    .and_then(|i| app.document.skeleton.animations.get(i));
                let has_other_time = anim.is_some_and(|a| {
                    a.deform_tracks.iter().any(|t| Some(t.slot_index) == app.selection.selected_slot
                        && t.keys.iter().any(|k| (k.time - now).abs() >= 0.08))
                });
                if !has_other_time {
                    (
                        "timeline_bar",
                        LiveGesture::ScrubAndKey,
                        "先在底部时间轴把播放头拖到另一个时间点（如 0.9s）",
                    )
                } else {
                    (
                        "viewport_canvas",
                        LiveGesture::MeshEdit,
                        "现在在画布拖动变形，或点底部「重置变形」记第 2 帧",
                    )
                }
            }
        }
        TutorialGoal::ActionEvent { event } if event.starts_with("plugin_action:") => {
            let target = step.highlight_target.as_deref()?;
            if target == "plugin_panel_bone" && app.panels.prop_tab != PropertyTab::Bone {
                ("prop_tab_bone", LiveGesture::ClickButton, "先切到右侧「骨骼」页签")
            } else if target == "plugin_floating_window" && !app.tutorial.frame_targets.contains_key(target) {
                ("topbar_plugins", LiveGesture::ClickButton, "从「插件」菜单打开本课的工具窗口")
            } else if target == "plugin_panel_bone" && !app.tutorial.frame_targets.contains_key(target) {
                ("properties_rail", LiveGesture::ClickButton, "向下滚动右侧属性栏，找到本课的插件面板")
            } else {
                (target, LiveGesture::ClickButton, "")
            }
        }
        TutorialGoal::ActionEvent { event } if event == "key_mesh_deform" => {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if !app.view.anim_deform_mode {
                (
                    "btn_hud_ffd_lattice",
                    LiveGesture::ClickButton,
                    "先点底部「晶格/控制点/顶点变形 (FFD)」进入变形模式",
                )
            } else {
                (
                    "btn_hud_key_deform",
                    LiveGesture::ClickButton,
                    "点底部「插入变形帧」或按 {InsertKeyframe} 写入变形帧",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "audio_loaded" => {
            if !app.panels.show_lipsync_window {
                (
                    "btn_lipsync",
                    LiveGesture::ClickButton,
                    "先点时间轴「自动口型」打开口型面板",
                )
            } else {
                (
                    "btn_lipsync_demo_audio",
                    LiveGesture::ClickButton,
                    "点「载入内置测试音频」或「+ 导入 WAV 音频」",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "lipsync_generated" => {
            if !app.panels.show_lipsync_window {
                (
                    "btn_lipsync",
                    LiveGesture::ClickButton,
                    "先点时间轴「自动口型」打开口型面板",
                )
            } else if app.document.skeleton.audio_tracks.is_empty() {
                (
                    "btn_lipsync_demo_audio",
                    LiveGesture::ClickButton,
                    "先点「载入内置测试音频」准备一段测试语音",
                )
            } else {
                (
                    "btn_lipsync_generate",
                    LiveGesture::ClickButton,
                    "点「生成口型关键帧」把自动口型写入时间轴",
                )
            }
        }
        TutorialGoal::PlayCurrentClip if app.tutorial.active.as_ref().is_some_and(|active|
            active.baseline.animation != app.document.instance.current_animation) => (
            "timeline_clip", LiveGesture::ClickButton, "在动作列表选回刚编辑的动作",
        ),
        _ if play_goal && step.highlight_target.as_deref() == Some("btn_lipsync_play") =>
        {
            if app.panels.show_lipsync_window {
                (
                    "btn_lipsync_play",
                    LiveGesture::ClickButton,
                    "点「▶ 试听播放」听内置语音（再点「⏹ 停止试听」或关窗即停）",
                )
            } else {
                (
                    "timeline_play",
                    LiveGesture::ClickButton,
                    "点播放或按 {PlayPause}",
                )
            }
        }
        _ if play_goal && app.work_mode() != WorkMode::Animate
            && !app.tutorial.frame_targets.contains_key("timeline_play") => (
            "mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})",
        ),
        TutorialGoal::KeyframeCountIncreased | TutorialGoal::BonePoseKeyed
            if step.highlight_target.as_deref() != Some("btn_key_path") =>
        {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if app.document.instance.time < 0.05 {
                (
                    "timeline_bar",
                    LiveGesture::ScrubAndKey,
                    "先在底部时间轴点或拖到一个新时间点（如 0.5s）",
                )
            } else {
                (
                    "viewport_canvas",
                    LiveGesture::DragRotate,
                    "拖动骨骼摆个新姿势，再按 {InsertKeyframe} 写入关键帧",
                )
            }
        }
        TutorialGoal::KeyframeCountIncreased
            if step.highlight_target.as_deref() == Some("btn_key_path") =>
        {
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if app.panels.prop_tab != PropertyTab::Rig {
                (
                    "prop_tab_rig",
                    LiveGesture::ClickButton,
                    "先切到右侧「约束」页签",
                )
            } else {
                (
                    "btn_key_path",
                    LiveGesture::ClickButton,
                    "调「路径进度」后点「记录路径帧」记录沿轨关键帧",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "add_bounding_box" => (
            "btn_add_bbox",
            LiveGesture::ClickButton,
            "点大纲底部「+ 新建...」→ 碰撞框",
        ),
        TutorialGoal::ActionEvent { event } if event == "add_point_attachment" => (
            "btn_add_point",
            LiveGesture::ClickButton,
            "点大纲底部「+ 新建...」→ 挂点",
        ),
        TutorialGoal::EffectKey { action, time } => {
            let (hud, properties, label, particle) = match action {
                EffectKeyAction::StopEmission => ("hud_particle_stop", "property_particle_stop", "停止发射", true),
                EffectKeyAction::Burst => ("hud_particle_burst", "property_particle_burst", "瞬时爆发", true),
                EffectKeyAction::StartTrail => ("hud_trail_start", "property_trail_start", "开启拖尾", false),
                EffectKeyAction::CutTrail => ("hud_trail_cut", "property_trail_cut", "断开拖尾", false),
            };
            let slot = app.selection.selected_slot.and_then(|i| app.document.attachment(i));
            if app.work_mode() != WorkMode::Animate {
                ("mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})")
            } else if app.document.playing {
                ("timeline_play", LiveGesture::ClickButton, "暂停播放")
            } else if particle && !matches!(slot, Some(seric_core::Attachment::Particle(_))) {
                ("outliner_panel", LiveGesture::ClickButton, "先在大纲层级树点选刚才创建的粒子插槽")
            } else if !particle && !matches!(slot, Some(seric_core::Attachment::Trail(_))) {
                ("outliner_panel", LiveGesture::ClickButton, "先在大纲层级树选中刀光拖尾插槽")
            } else if !super::goals::near_lesson_time(app, *time) {
                lesson_ruler_focus(app)
            } else if app.tutorial.frame_targets.contains_key(hud) {
                (hud, LiveGesture::ClickButton, label)
            } else if app.panels.prop_tab != PropertyTab::Slot {
                ("prop_tab_slot", LiveGesture::ClickButton, "先切到右侧「图像」页签找到「时间轴关键帧」按钮")
            } else {
                (properties, LiveGesture::ClickButton, label)
            }
        }
        TutorialGoal::EffectCreated { bone, .. } if selected_bone_name != bone => (
            "outliner_goal_bone", LiveGesture::ClickButton, "先在大纲层级树选中目标骨骼",
        ),
        TutorialGoal::EffectCreated { preset, .. } => match preset {
            EffectCreationPreset::Sparks if app.tutorial.frame_targets.contains_key("menu_sparks") =>
                ("menu_sparks", LiveGesture::ClickButton, "火星 / 火花 (Sparks)"),
            EffectCreationPreset::Sparks =>
                ("btn_add_particle", LiveGesture::ClickButton, "点大纲底部「+ 新建...」→ 粒子发射器"),
            EffectCreationPreset::SwordSlash if app.tutorial.frame_targets.contains_key("menu_sword_slash") =>
                ("menu_sword_slash", LiveGesture::ClickButton, "弯月刀光 (Sword Slash)"),
            EffectCreationPreset::SwordSlash =>
                ("btn_add_trail", LiveGesture::ClickButton, "点大纲底部「+ 新建...」→ 刀光与丝带拖尾"),
        },
        TutorialGoal::ActionEvent { event } if event == "particle_created" && step.highlight_target.as_deref() == Some("menu_sparks") && app.tutorial.frame_targets.contains_key("menu_sparks") => (
            "menu_sparks", LiveGesture::ClickButton, "火星 / 火花 (Sparks)",
        ),
        TutorialGoal::ActionEvent { event } if event == "particle_created" => (
            "btn_add_particle",
            LiveGesture::ClickButton,
            "点大纲底部「+ 新建...」→ 粒子发射器",
        ),
        TutorialGoal::ActionEvent { event } if matches!(event.as_str(), "particle_modified" | "particle_glow_dust_applied") => {
            let has_ptl_sel = app
                .selection
                .selected_slot
                .and_then(|si| app.document.attachment(si))
                .is_some_and(|a| matches!(a, seric_core::Attachment::Particle(_)));
            if !has_ptl_sel {
                (
                    "outliner_panel",
                    LiveGesture::ClickButton,
                    "先在大纲层级树点选刚才创建的粒子插槽",
                )
            } else if app.panels.prop_tab != PropertyTab::Slot {
                (
                    "prop_tab_slot",
                    LiveGesture::ClickButton,
                    "先切到右侧「图像」页签展开粒子面板",
                )
            } else if event == "particle_glow_dust_applied" && app.tutorial.frame_targets.contains_key("preset_glow_dust") {
                ("preset_glow_dust", LiveGesture::ClickButton, "光尘")
            } else if app.tutorial.frame_targets.contains_key("panel_particle_presets") {
                (
                    "panel_particle_presets",
                    LiveGesture::ClickButton,
                    "点一个其他预设按钮，或切换发射形状 / 世界空间（拖尾）",
                )
            } else {
                (
                    "properties_rail",
                    LiveGesture::ClickButton,
                    "向下滚动右侧「图像」面板，点选粒子预设或调整发射参数",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "particle_key_created" => {
            let has_ptl_sel = app
                .selection
                .selected_slot
                .and_then(|si| app.document.attachment(si))
                .is_some_and(|a| matches!(a, seric_core::Attachment::Particle(_)));
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if !has_ptl_sel {
                (
                    "outliner_panel",
                    LiveGesture::ClickButton,
                    "先在大纲层级树选中粒子插槽",
                )
            } else if app.tutorial.frame_targets.contains_key("btn_hud_particle_key") {
                (
                    "btn_hud_particle_key",
                    LiveGesture::ClickButton,
                    "点这里（或右侧粒子面板）的「停止发射 / 瞬时爆发」插入第 1 帧",
                )
            } else if app.panels.prop_tab != PropertyTab::Slot {
                (
                    "prop_tab_slot",
                    LiveGesture::ClickButton,
                    "先切到右侧「图像」页签找到「时间轴关键帧」按钮",
                )
            } else if app.tutorial.frame_targets.contains_key("btn_particle_keys") {
                (
                    "btn_particle_keys",
                    LiveGesture::ClickButton,
                    "点「停止发射 (0%)」或「插入瞬时爆发」写入第 1 帧",
                )
            } else {
                (
                    "properties_rail",
                    LiveGesture::ClickButton,
                    "向下滚动右侧面板点「时间轴关键帧」按钮",
                )
            }
        }
        TutorialGoal::ActionEvent { event } if event == "particle_key_animated" => {
            let has_ptl_sel = app
                .selection
                .selected_slot
                .and_then(|si| app.document.attachment(si))
                .is_some_and(|a| matches!(a, seric_core::Attachment::Particle(_)));
            if app.work_mode() != WorkMode::Animate {
                (
                    "mode_animate",
                    LiveGesture::ClickButton,
                    "先切到「动画」模式 ({ToggleMode})",
                )
            } else if !has_ptl_sel {
                (
                    "outliner_panel",
                    LiveGesture::ClickButton,
                    "先在大纲层级树选中粒子插槽",
                )
            } else {
                let now = app.document.instance.time;
                let track = super::goals::selected_particle_track(app);
                let has_any = track.is_some_and(|t| !t.rate_scale.is_empty() || !t.burst.is_empty());
                let has_other_time = track.is_some_and(|t| t.rate_scale.iter().chain(&t.burst)
                    .any(|k| (k.time - now).abs() >= 0.08));
                if has_any && !has_other_time {
                    (
                        "timeline_bar",
                        LiveGesture::ScrubAndKey,
                        "先在底部时间轴把播放头拖到另一个时间点（如 0.5s 挥斩瞬间）",
                    )
                } else if app.tutorial.frame_targets.contains_key("btn_hud_particle_key") {
                    (
                        "btn_hud_particle_key",
                        LiveGesture::ClickButton,
                        "点「开启发射 / 停止发射 / 瞬时爆发」写入第 2 个粒子关键帧",
                    )
                } else if app.tutorial.frame_targets.contains_key("btn_particle_keys") {
                    (
                        "btn_particle_keys",
                        LiveGesture::ClickButton,
                        "点这里的「时间轴关键帧」按钮写入第 2 帧",
                    )
                } else {
                    (
                        "properties_rail",
                        LiveGesture::ClickButton,
                        "点右侧「时间轴关键帧」按钮写入第 2 帧",
                    )
                }
            }
        }
        TutorialGoal::ActionEvent { event } if event == "trail_created" && step.highlight_target.as_deref() == Some("menu_sword_slash") && app.tutorial.frame_targets.contains_key("menu_sword_slash") => (
            "menu_sword_slash", LiveGesture::ClickButton, "弯月刀光 (Sword Slash)",
        ),
        TutorialGoal::ActionEvent { event } if event == "trail_created" => (
            "btn_add_trail",
            LiveGesture::ClickButton,
            "点大纲底部「+ 新建...」→ 刀光与丝带拖尾",
        ),
        TutorialGoal::ActionEvent { event } if matches!(event.as_str(), "trail_modified" | "trail_energy_arc_applied") => {
            let has_tr_sel = app
                .selection
                .selected_slot
                .and_then(|si| app.document.attachment(si))
                .is_some_and(|a| matches!(a, seric_core::Attachment::Trail(_)));
            if !has_tr_sel {
                ("outliner_panel", LiveGesture::ClickButton, "先在大纲层级树选中刀光拖尾插槽")
            } else if app.panels.prop_tab != PropertyTab::Slot {
                ("prop_tab_slot", LiveGesture::ClickButton, "切到右侧「图像」页签展开刀光面板")
            } else if event == "trail_energy_arc_applied" && app.tutorial.frame_targets.contains_key("preset_energy_arc") {
                ("preset_energy_arc", LiveGesture::ClickButton, "奥术弧光")
            } else if app.tutorial.frame_targets.contains_key("panel_trail_presets") {
                ("panel_trail_presets", LiveGesture::ClickButton, "切换预设、颜色、宽度或绑定贴图")
            } else {
                ("properties_rail", LiveGesture::ClickButton, "滚动右侧「图像」面板调整刀光参数")
            }
        }
        TutorialGoal::ActionEvent { event } if event == "trail_key_created" => {
            let has_tr_sel = app
                .selection
                .selected_slot
                .and_then(|si| app.document.attachment(si))
                .is_some_and(|a| matches!(a, seric_core::Attachment::Trail(_)));
            if app.work_mode() != WorkMode::Animate {
                ("mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})")
            } else if !has_tr_sel {
                ("outliner_panel", LiveGesture::ClickButton, "先在大纲层级树选中刀光拖尾插槽")
            } else if app.tutorial.frame_targets.contains_key("btn_hud_trail_key") {
                ("btn_hud_trail_key", LiveGesture::ClickButton, "点「开启拖尾 / 断开拖尾」写入第 1 帧")
            } else if app.tutorial.frame_targets.contains_key("btn_trail_keys") {
                ("btn_trail_keys", LiveGesture::ClickButton, "点右侧「开启拖尾 / 断开拖尾」写入第 1 帧")
            } else {
                ("properties_rail", LiveGesture::ClickButton, "切到右侧「图像」面板写入拖尾关键帧")
            }
        }
        TutorialGoal::ActionEvent { event } if event == "trail_key_animated" => {
            let has_tr_sel = app
                .selection
                .selected_slot
                .and_then(|si| app.document.attachment(si))
                .is_some_and(|a| matches!(a, seric_core::Attachment::Trail(_)));
            if app.work_mode() != WorkMode::Animate {
                ("mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})")
            } else if !has_tr_sel {
                ("outliner_panel", LiveGesture::ClickButton, "先在大纲层级树选中刀光拖尾插槽")
            } else {
                let now = app.document.instance.time;
                let track = super::goals::selected_trail_track(app);
                let has_any = track.is_some_and(|t| !t.active.is_empty());
                let has_other = track.is_some_and(|t| t.active.iter().any(|k| (k.time - now).abs() >= 0.08));
                if has_any && !has_other {
                    ("timeline_bar", LiveGesture::ScrubAndKey, "先把底部播放头拖到另一个时间点（如 0.55s）")
                } else if app.tutorial.frame_targets.contains_key("btn_hud_trail_key") {
                    ("btn_hud_trail_key", LiveGesture::ClickButton, "点「开启拖尾 / 断开拖尾」写入第 2 帧")
                } else {
                    ("btn_trail_keys", LiveGesture::ClickButton, "点「开启拖尾 / 断开拖尾」写入第 2 帧")
                }
            }
        }
        TutorialGoal::ActionEvent { event } if event == "blend_pad_pose_editing" => {
            if app.work_mode() != WorkMode::Animate {
                ("mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})")
            } else if app.document.playing {
                ("timeline_play", LiveGesture::ClickButton, "暂停播放")
            } else {
                ("timeline_auto_key", LiveGesture::ClickButton, "关闭自动关键帧")
            }
        }
        TutorialGoal::ActionEvent { event } if event == "blend_pad_head_rotated" => (
            "viewport_canvas", LiveGesture::DragRotate, "拖动旋转环或按 {ToolRotate} 转动",
        ),
        TutorialGoal::ActionEvent { event } if matches!(event.as_str(),
            "blend_pad_at_right" | "blend_pad_at_center" | "blend_pad_right_captured" | "blend_pad_gaze_previewed"
        ) => {
            if !app.panels.show_blend_pad_window && app.panels.prop_tab != PropertyTab::Rig {
                ("btn_open_blend_pad", LiveGesture::ClickButton, "点顶栏「工具 → 2.5D 姿态混合盘...」")
            } else {
                match event.as_str() {
                    "blend_pad_right_captured" => ("btn_blend_pad_capture", LiveGesture::ClickButton, "录制姿态到此点"),
                    "blend_pad_gaze_previewed" if app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad).is_some_and(|pad| pad.follow_cursor) => (
                        "viewport_canvas", LiveGesture::DragMove, "把鼠标移向画布右侧",
                    ),
                    "blend_pad_gaze_previewed" => ("blend_pad_gaze", LiveGesture::ClickButton, "鼠标视线跟随"),
                    "blend_pad_at_right" => ("panel_blend_pad", LiveGesture::DragMove, "把摇杆拖到最右侧的点"),
                    _ => ("panel_blend_pad", LiveGesture::DragMove, "先把摇杆移回中心 (0, 0)"),
                }
            }
        }
        TutorialGoal::ActionEvent { event } if event == "blend_pad_multi_samples" && app.work_mode() != WorkMode::Animate => (
            "mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})",
        ),
        TutorialGoal::ActionEvent { event } if event == "blend_pad_created" => {
            if app.panels.prop_tab != PropertyTab::Rig && !app.panels.show_blend_pad_window {
                ("prop_tab_rig", LiveGesture::ClickButton, "先切到右侧「约束与换装」页签")
            } else {
                ("btn_add_blend_pad", LiveGesture::ClickButton, "+ 5点转向盘")
            }
        }
        TutorialGoal::ActionEvent { event }
            if matches!(event.as_str(), "blend_pad_sample_added" | "blend_pad_center_captured" | "blend_pad_multi_samples") =>
        {
            if app.panels.prop_tab != PropertyTab::Rig && !app.panels.show_blend_pad_window {
                ("prop_tab_rig", LiveGesture::ClickButton, "先切到右侧「约束与换装」页签")
            } else if let Some(pad) = app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad)
                && event == "blend_pad_multi_samples" && pad.x.abs().max(pad.y.abs()) <= 0.1
            {
                ("panel_blend_pad", LiveGesture::DragMove, "先把摇杆拖到侧面，再调整头部骨骼")
            } else if let Some(pad) = app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad)
                && event == "blend_pad_center_captured" && pad.x.abs().max(pad.y.abs()) > 0.1
            {
                ("panel_blend_pad", LiveGesture::DragMove, "先把摇杆移回中心 (0, 0)")
            } else {
                ("btn_blend_pad_capture", LiveGesture::ClickButton, "点「录制姿态到此点」记录当前骨骼姿态")
            }
        }
        TutorialGoal::ActionEvent { event } if event == "blend_pad_moved" => {
            if app.panels.prop_tab != PropertyTab::Rig && !app.panels.show_blend_pad_window {
                ("prop_tab_rig", LiveGesture::ClickButton, "切到右侧「约束与换装」页签操作混合盘")
            } else {
                ("panel_blend_pad", LiveGesture::DragMove, "在 2D 摇杆盘内拖动，或勾选「鼠标视线跟随」")
            }
        }
        TutorialGoal::ActionEvent { event } if matches!(event.as_str(), "blend_pad_keyed" | "blend_pad_manual_xy_keyed") => {
            if app.work_mode() != WorkMode::Animate {
                ("mode_animate", LiveGesture::ClickButton, "先切到「动画」模式 ({ToggleMode})")
            } else if app.panels.prop_tab != PropertyTab::Rig && !app.panels.show_blend_pad_window {
                ("prop_tab_rig", LiveGesture::ClickButton, "切到右侧「约束与换装」页签找到混合盘")
            } else if event == "blend_pad_manual_xy_keyed" && app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad).is_some_and(|pad| pad.follow_cursor) {
                ("blend_pad_gaze", LiveGesture::ClickButton, "关闭鼠标视线跟随")
            } else {
                ("btn_blend_pad_key", LiveGesture::ClickButton, "点「写入混合盘关键帧」把当前 XY 写入时间轴")
            }
        }
        TutorialGoal::ActionEvent { event } if event.starts_with("sm_") && !app.panels.show_state_machine_window => (
            "btn_open_state_machine", LiveGesture::ClickButton, "点顶栏「工具 → 动画状态机与试玩台...」",
        ),
        TutorialGoal::ActionEvent { event } if event.starts_with("retarget_") && !app.panels.show_retarget_window => (
            "btn_open_retarget", LiveGesture::ClickButton, "点「跨骨架动作重定向...」打开工具",
        ),
        TutorialGoal::ActionEvent { event } if event == "animation_playing" => (
            "timeline_play", LiveGesture::ClickButton, "点播放或按 {PlayPause}",
        ),
        TutorialGoal::ActionEvent { event } if event == "sm_initialized" => (
            "btn_sm_autogen",
            LiveGesture::ClickButton,
            "点浮窗顶部的「智能生成状态机」",
        ),
        TutorialGoal::ActionEvent { event } if event == "sm_entry_inspected" => (
            "sm_entry", LiveGesture::ClickButton, "点带 ★ 的入口节点",
        ),
        TutorialGoal::ActionEvent { event } if event == "sm_attack_played" => {
            if app.panels.state_machine_playtest {
                ("sm_fire_trigger", LiveGesture::ClickButton, "按 J 或点击 attack")
            } else {
                ("btn_sm_playtest", LiveGesture::ClickButton, "点浮窗顶部的「开启键盘试玩」")
            }
        }
        TutorialGoal::ActionEvent { event } if event == "sm_inspected" => (
            "sm_canvas",
            LiveGesture::ClickButton,
            "在节点画布点选或拖拽任意状态节点或过渡箭头",
        ),
        TutorialGoal::ActionEvent { event } if event == "sm_playtest_stopped" => (
            "btn_sm_playtest", LiveGesture::ClickButton, "停止试玩",
        ),
        TutorialGoal::ActionEvent { event } if event == "sm_playtest_started" => (
            "btn_sm_playtest",
            LiveGesture::ClickButton,
            "点浮窗顶部的「开启键盘试玩」",
        ),
        TutorialGoal::ActionEvent { event } if event == "retarget_first_clip_selected"
            || (event == "retarget_first_clip_applied" && !app.panels.retarget.only_first_clip_selected()) => (
            "retarget_choose_clip", LiveGesture::ClickButton, "",
        ),
        TutorialGoal::ActionEvent { event } if matches!(event.as_str(), "retarget_applied" | "retarget_first_clip_applied") => (
            "btn_retarget_exec",
            LiveGesture::ClickButton,
            "点弹窗底部的「迁移选中动画到当前骨架」",
        ),
        TutorialGoal::OpenPopup { popup } if popup.eq_ignore_ascii_case("retarget") => {
            if app.tutorial.frame_targets.contains_key("btn_open_retarget") {
                ("btn_open_retarget", LiveGesture::ClickButton, "点「跨骨架动作重定向...」打开工具")
            } else {
                ("topbar_tools", LiveGesture::ClickButton, "点顶栏「工具 → 跨骨架动作重定向...」")
            }
        }
        TutorialGoal::OpenPopup { popup } if popup.eq_ignore_ascii_case("blend_pad") => (
            "btn_open_blend_pad", LiveGesture::ClickButton, "点顶栏「工具 → 2.5D 姿态混合盘...」",
        ),
        TutorialGoal::OpenPopup { popup } if popup.eq_ignore_ascii_case("state_machine") => (
            "btn_open_state_machine",
            LiveGesture::ClickButton,
            "点顶栏「工具 → 动画状态机与试玩台...」",
        ),
        TutorialGoal::BoneCountIncreased => (
            "btn_add_bone",
            LiveGesture::ClickButton,
            "点「+ 新建...」→ 子骨骼，或按 {AddChildBone}",
        ),
        TutorialGoal::ClickNext => {
            let tid = step.highlight_target.as_deref()?;
            let txt = if tid == "viewport_canvas" {
                ""
            } else if matches!(tid, "properties_rail" | "timeline_bar" | "outliner_panel") {
                "在此区域自由体验后，点卡片「知道了，下一步」"
            } else {
                "可点这里查看，或直接点卡片「知道了，下一步」"
            };
            (tid, LiveGesture::ClickButton, txt)
        }
        _ => {
            let tid = step.highlight_target.as_deref()?;
            let (g, txt) = match demo {
                TutorialDemo::PanZoom => (LiveGesture::PanZoom, "滚轮缩放或拖动平移"),
                TutorialDemo::SelectBone => (LiveGesture::ClickButton, "点击切换选中骨骼"),
                TutorialDemo::AddBone => (LiveGesture::ClickButton, "点「+ 新建...」→ 子骨骼"),
                TutorialDemo::Undo => (LiveGesture::ClickButton, "点「编辑 → 撤销」或按 {Undo}"),
                TutorialDemo::DragMove => (LiveGesture::DragMove, "拖动移动骨骼"),
                TutorialDemo::DragRotate => (LiveGesture::DragRotate, "拖动旋转骨骼"),
                TutorialDemo::DragScale => (LiveGesture::DragScale, "拖动缩放骨骼"),
                TutorialDemo::ScrubAndKey => (LiveGesture::ScrubAndKey, "拖动时间轴并按 {InsertKeyframe} 打帧"),
                TutorialDemo::PlayAnim => (LiveGesture::ClickButton, "点播放或按 {PlayPause}"),
                TutorialDemo::OnionSkin => (LiveGesture::ClickButton, "点这里开启洋葱皮"),
                TutorialDemo::MeshEdit => (LiveGesture::MeshEdit, "拖动顶点或细分网格"),
                TutorialDemo::WireframeToggle => (LiveGesture::ClickButton, "点这里切换线框显隐"),
                TutorialDemo::WeightPaint => (LiveGesture::PaintStroke, "按住左键涂抹权重"),
                TutorialDemo::PhysicsWind => (LiveGesture::ClickButton, "点这里打开物理面板"),
                TutorialDemo::CreateIk => (LiveGesture::ClickButton, "点「+ 新建...」新建 IK"),
                TutorialDemo::ClickTarget => (LiveGesture::ClickButton, "点击这里"),
            };
            (tid, g, txt)
        }
    };

    let (target_id, callout) = if target_id == "outliner_goal_bone" && !app.tutorial.frame_targets.contains_key(target_id) {
        if app.selection.outliner_tab != OutlinerTab::Hierarchy {
            ("outliner_tab_hierarchy", "先打开大纲的层级树")
        } else {
            ("outliner_search", "在大纲搜索框输入卡片里的骨骼名，再点选结果")
        }
    } else {
        (target_id, callout)
    };
    let in_open_menu = app.tutorial.menu_item_targets.contains(target_id);
    let rect = lookup_target_with_fallback(app, target_id)?;
    let is_canvas = target_id == "viewport_canvas";
    // 绝不对整块空白画布绘制指向空气的「点击这里」气泡
    let callout = if callout.is_empty() || (is_canvas && callout == "点击这里") {
        None
    } else {
        Some(callout)
    };
    let bone_anchor = if is_canvas {
        selected_bone_screen_segment(app, rect)
    } else {
        None
    };

    Some(ResolvedFocus {
        rect,
        is_canvas,
        in_open_menu,
        callout,
        gesture,
        bone_anchor,
    })
}

//目标时间移出当前视野时，先引导用户平移或缩放标尺。
fn lesson_ruler_focus(app: &SericApp) -> (&'static str, LiveGesture, &'static str) {
    if app.tutorial.frame_targets.contains_key("lesson_ruler_offscreen") {
        ("lesson_ruler_offscreen", LiveGesture::PanZoom, "在标尺上用 Shift 加滚轮平移，或用 Ctrl 加滚轮缩小，找到目标时间")
    } else {
        ("lesson_key_time", LiveGesture::ClickButton, "在标尺上点亮框的位置")
    }
}

fn lookup_target_with_fallback(app: &SericApp, id: &str) -> Option<Rect> {
    if let Some(&r) = app.tutorial.frame_targets.get(id) {
        return Some(r);
    }
    let fallback = match id {
        "mode_setup" | "mode_animate" | "mode_mesh" | "mode_weight" => "topbar_modes",
        "btn_projects" | "btn_curve" | "btn_texture_tool" | "btn_diagnostics"
        | "btn_export" | "btn_preferences" => {
            "topbar_utils"
        }
        "btn_open_state_machine" | "btn_open_blend_pad" | "btn_open_retarget" => "topbar_tools",
        "tool_select" | "tool_move" | "tool_rotate" | "tool_scale" | "btn_tpanel_ffd" => {
            "viewport_t_panel"
        }
        "btn_grid" | "btn_wireframe" | "btn_onion_skin" => "viewport_overlays",
        "lesson_key_time" | "lesson_ruler_offscreen" | "timeline_auto_key" => "timeline_bar",
        "property_particle_stop" | "property_particle_burst" | "property_trail_start" | "property_trail_cut" => "properties_rail",
        "sm_entry" | "sm_fire_trigger" => "sm_canvas",
        "outliner_goal_bone" | "outliner_search" => "outliner_panel",
        "btn_scene_dup" => "outliner_scene_header",
        "outliner_scene_header" | "btn_key_draw_order" | "outliner_tab_hierarchy"
        | "outliner_tab_draw_order" | "btn_new_menu" => "outliner_panel",
        "btn_add_bone" | "btn_create_ik" | "manual_ik" | "single_physics"
        | "btn_add_path_constraint" | "btn_add_bbox" | "btn_add_point" | "btn_add_particle"
        | "btn_add_trail" => "btn_new_menu",
        "hud_weight_bone" | "btn_hud_ffd_lattice" | "btn_hud_ffd_pins"
        | "btn_hud_ffd_vertex" | "btn_hud_key_deform" | "btn_hud_particle_key"
        | "btn_hud_trail_key" => "viewport_canvas",
        "prop_tab_bone" | "prop_tab_slot" | "prop_tab_ik" | "prop_tab_physics"
        | "prop_tab_rig" | "prop_tab_curve" | "btn_key_path" | "slider_path_position"
        | "panel_particle_presets" | "btn_particle_keys" | "panel_trail_presets"
        | "btn_trail_keys" | "btn_add_blend_pad" | "panel_blend_pad"
        | "btn_blend_pad_capture" | "btn_blend_pad_key" | "plugin_panel_bone" | "physics_parameter" => "properties_rail",
        "timeline_clip" | "timeline_play" | "btn_add_audio" | "btn_lipsync" => "timeline_bar",
        _ => return None,
    };
    app.tutorial.frame_targets.get(fallback).copied()
}

fn selected_bone_screen_segment(app: &SericApp, canvas_rect: Rect) -> Option<(Pos2, Pos2)> {
    let idx = app
        .selection.selected_bone
        .min(app.document.skeleton.bones.len().saturating_sub(1));
    let world = *app.document.instance.world_transforms.get(idx)?;
    let bone = app.document.skeleton.bones.get(idx)?;
    let center = canvas_rect.center() + app.view.pan;
    let to_scr = |wx: f32, wy: f32| Pos2::new(center.x + wx * app.view.zoom, center.y - wy * app.view.zoom);
    let head = to_scr(world.tx, world.ty);
    let tail_w = world.transform_point(CoreVec2::new(bone.length.max(24.0), 0.0));
    let tail = to_scr(tail_w.x, tail_w.y);
    let safe = canvas_rect.shrink(48.0);
    if safe.contains(head) {
        Some((head, tail))
    } else {
        None
    }
}

// 绘制步骤卡到聚焦区域之间的柔和流动虚线
fn paint_leader_tether(
    painter: &egui::Painter,
    card: Rect,
    hole: Rect,
    accent: Color32,
    t: f32,
) {
    if card.intersects(hole.expand(12.0)) {
        return;
    }
    let start = closest_border_point(card, hole.center());
    let end = closest_border_point(hole, card.center());
    let delta = end - start;
    let dist = delta.length();
    if dist < 36.0 {
        return;
    }
    let dir = delta / dist;
    let step = 12.0;
    let offset = (t * 28.0) % step;
    let mut d = offset;
    while d < dist - 6.0 {
        let p = start + dir * d;
        let alpha = (115.0 * (1.0 - (d / dist - 0.5).abs() * 0.8)) as u8;
        painter.circle_filled(p, 2.0, with_alpha(accent, alpha));
        d += step;
    }
    painter.circle_filled(end, 3.6, accent);
}

// 在聚焦框最充裕的一侧绘制带弹跳箭头的简洁指向标签
fn paint_callout_badge(
    painter: &egui::Painter,
    screen: Rect,
    hole: Rect,
    text: &str,
    pal: theme::LivePalette,
    t: f32,
) {
    let font = FontId::proportional(12.0);
    let fg = if pal.is_light {
        Color32::WHITE
    } else {
        Color32::from_rgb(18, 22, 28)
    };
    let galley = painter.layout(text.to_string(), font, fg, (screen.width() - 40.0).max(1.0));
    let badge_sz = galley.size() + Vec2::new(18.0, 10.0);
    if badge_sz.x + 20.0 > screen.width() || badge_sz.y + 20.0 > screen.height() { return; }
    let bob = (t * 5.2).sin() * 3.5;

    // 根据聚焦框周边剩余空间自动选择不遮挡且不越界的摆放方位
    let space_below = screen.bottom() - hole.bottom();
    let space_above = hole.top() - screen.top();
    let space_right = screen.right() - hole.right();
    let space_left = hole.left() - screen.left();

    let (pill_center, tip, base_a, base_b) = if hole.height() > screen.height() * 0.45
        && hole.width() > screen.width() * 0.4
    {
        // 大画布场景：把标签放在画布顶部偏中，不挡中央角色
        let c = Pos2::new(hole.center().x, hole.top() + 34.0 + bob * 0.5);
        (
            c,
            Pos2::new(c.x, c.y + badge_sz.y * 0.5 + 6.0),
            Pos2::new(c.x - 5.5, c.y + badge_sz.y * 0.5),
            Pos2::new(c.x + 5.5, c.y + badge_sz.y * 0.5),
        )
    } else if space_below >= badge_sz.y + 22.0 && hole.top() < screen.center().y {
        let y = hole.bottom() + 14.0 + badge_sz.y * 0.5 + bob.max(0.0);
        let x = hole.center().x.clamp(
            screen.left() + badge_sz.x * 0.5 + 10.0,
            screen.right() - badge_sz.x * 0.5 - 10.0,
        );
        let ax = hole.center().x.clamp(x - badge_sz.x * 0.35, x + badge_sz.x * 0.35);
        (
            Pos2::new(x, y),
            Pos2::new(ax, y - badge_sz.y * 0.5 - 7.0),
            Pos2::new(ax - 6.0, y - badge_sz.y * 0.5 + 0.5),
            Pos2::new(ax + 6.0, y - badge_sz.y * 0.5 + 0.5),
        )
    } else if space_left >= badge_sz.x + 24.0 && hole.center().x > screen.center().x {
        let x = hole.left() - 14.0 - badge_sz.x * 0.5 - bob.max(0.0);
        let y = hole.center().y.clamp(
            screen.top() + badge_sz.y * 0.5 + 10.0,
            screen.bottom() - badge_sz.y * 0.5 - 10.0,
        );
        (
            Pos2::new(x, y),
            Pos2::new(x + badge_sz.x * 0.5 + 7.0, y),
            Pos2::new(x + badge_sz.x * 0.5 - 0.5, y - 6.0),
            Pos2::new(x + badge_sz.x * 0.5 - 0.5, y + 6.0),
        )
    } else if space_right >= badge_sz.x + 24.0 && hole.center().x <= screen.center().x {
        let x = hole.right() + 14.0 + badge_sz.x * 0.5 + bob.max(0.0);
        let y = hole.center().y.clamp(
            screen.top() + badge_sz.y * 0.5 + 10.0,
            screen.bottom() - badge_sz.y * 0.5 - 10.0,
        );
        (
            Pos2::new(x, y),
            Pos2::new(x - badge_sz.x * 0.5 - 7.0, y),
            Pos2::new(x - badge_sz.x * 0.5 + 0.5, y - 6.0),
            Pos2::new(x - badge_sz.x * 0.5 + 0.5, y + 6.0),
        )
    } else if space_above >= badge_sz.y + 22.0 {
        let y = hole.top() - 14.0 - badge_sz.y * 0.5 - bob.max(0.0);
        let x = hole.center().x.clamp(
            screen.left() + badge_sz.x * 0.5 + 10.0,
            screen.right() - badge_sz.x * 0.5 - 10.0,
        );
        let ax = hole.center().x.clamp(x - badge_sz.x * 0.35, x + badge_sz.x * 0.35);
        (
            Pos2::new(x, y),
            Pos2::new(ax, y + badge_sz.y * 0.5 + 7.0),
            Pos2::new(ax - 6.0, y + badge_sz.y * 0.5 - 0.5),
            Pos2::new(ax + 6.0, y + badge_sz.y * 0.5 - 0.5),
        )
    } else {
        let c = Pos2::new(hole.center().x, hole.top() + 26.0);
        (
            c,
            Pos2::new(c.x, c.y + badge_sz.y * 0.5 + 5.0),
            Pos2::new(c.x - 5.0, c.y + badge_sz.y * 0.5),
            Pos2::new(c.x + 5.0, c.y + badge_sz.y * 0.5),
        )
    };

    let pill = Rect::from_center_size(pill_center, badge_sz);
    let fill = pal.accent_warm;
    painter.rect_filled(
        pill.translate(Vec2::new(0.0, 2.0)),
        CornerRadius::same(12),
        Color32::from_rgba_unmultiplied(0, 0, 0, 72),
    );
    painter.add(Shape::convex_polygon(vec![tip, base_a, base_b], fill, Stroke::NONE));
    painter.rect_filled(pill, CornerRadius::same(12), fill);
    painter.galley(pill.min + Vec2::new(9.0, 5.0), galley, fg);
}

// 在实景界面目标上播放动态模拟指针与操作轨迹
fn paint_live_gesture(
    painter: &egui::Painter,
    hole: Rect,
    focus: &ResolvedFocus,
    real_pointer: Option<Pos2>,
    pal: theme::LivePalette,
    t: f32,
) {
    let anchor = focus
        .bone_anchor
        .map(|(h, _)| h)
        .unwrap_or_else(|| hole.center());
    // 用户鼠标移近操作点时主动淡化模拟指针，不干扰视线
    let fade = match real_pointer {
        Some(p) if p.distance(anchor) < 92.0 => 0.28,
        Some(p) if hole.expand(12.0).contains(p) && !focus.is_canvas => 0.25,
        _ => 1.0,
    };
    let accent = pal.accent_warm;
    let cyan = Color32::from_rgb(76, 224, 210);

    match focus.gesture {
        LiveGesture::ClickButton => {
            let p = (t * 0.72).fract();
            let target = hole.center();
            let start = target + Vec2::new(34.0, 28.0);
            let move_t = ease_out((p / 0.48).clamp(0.0, 1.0));
            let pos = start.lerp(target, move_t);
            let clicking = (0.48..0.68).contains(&p);
            if p >= 0.48 {
                let rp = ((p - 0.48) / 0.42).clamp(0.0, 1.0);
                let a = ((1.0 - rp) * 210.0 * fade) as u8;
                painter.circle_stroke(target, 4.0 + rp * 20.0, Stroke::new(2.0_f32, with_alpha(accent, a)));
                painter.circle_filled(target, 3.0 + (1.0 - rp) * 4.0, with_alpha(accent, a / 2));
            }
            let vis = if p > 0.86 { (1.0 - p) / 0.14 } else { 1.0 };
            draw_ghost_cursor(painter, pos, clicking, fade * vis);
        }
        LiveGesture::PanZoom => {
            let cyc = (t * 0.42).fract();
            let c = hole.center();
            if cyc < 0.5 {
                // 前半拍：演示滚轮缩放取景框
                let p = cyc * 2.0;
                let s = 1.0 + (p * TAU).sin() * 0.24;
                let box_r = Rect::from_center_size(c, Vec2::new(92.0 * s, 64.0 * s));
                draw_corner_brackets(painter, box_r, with_alpha(cyan, (180.0 * fade) as u8));
                draw_mouse_wheel_badge(painter, c, (p * TAU).cos(), accent, fade);
            } else {
                // 后半拍：演示按住拖动画布
                let p = (cyc - 0.5) * 2.0;
                let a = p * TAU;
                let cur = c + Vec2::new(a.sin() * 52.0, (a * 0.5).sin() * 24.0);
                for i in 1..=8 {
                    let pa = ((p - i as f32 * 0.03).rem_euclid(1.0)) * TAU;
                    let tp = c + Vec2::new(pa.sin() * 52.0, (pa * 0.5).sin() * 24.0);
                    painter.circle_filled(tp, 2.2, with_alpha(accent, ((9 - i) as f32 * 18.0 * fade) as u8));
                }
                draw_ghost_cursor(painter, cur, true, fade);
            }
        }
        LiveGesture::DragMove => {
            let p = (t * 0.55).fract();
            let base = focus.bone_anchor.map(|(h, _)| h).unwrap_or_else(|| hole.center());
            let dst = base + Vec2::new(76.0, -34.0);
            let drag = ease_in_out(((p - 0.12) / 0.56).clamp(0.0, 1.0));
            let cur = base.lerp(dst, drag);
            draw_dashed_line(painter, base, dst, with_alpha(accent, (170.0 * fade) as u8));
            painter.circle_stroke(base, 5.0, Stroke::new(1.5_f32, with_alpha(accent, (120.0 * fade) as u8)));
            painter.circle_filled(cur, 5.5, with_alpha(accent, (200.0 * fade) as u8));
            draw_ghost_cursor(painter, cur + Vec2::new(4.0, 4.0), p > 0.12 && p < 0.72, fade);
        }
        LiveGesture::DragRotate => {
            let p = (t * 0.52).fract();
            let (pivot, base_ang) = focus
                .bone_anchor
                .map(|(h, tl)| (h, (tl.y - h.y).atan2(tl.x - h.x)))
                .unwrap_or((hole.center(), -0.7));
            let radius = 64.0;
            let sweep = ease_in_out(((p - 0.1) / 0.6).clamp(0.0, 1.0)) * 1.05;
            let ring_col = with_alpha(cyan, (175.0 * fade) as u8);
            painter.circle_stroke(pivot, radius, Stroke::new(1.5_f32, with_alpha(cyan, (75.0 * fade) as u8)));
            // 绘制扫过弧线与虚拟骨骼臂
            let segs = 14;
            let mut prev = pivot + Vec2::angled(base_ang) * radius;
            for i in 1..=segs {
                let a = base_ang - sweep * (i as f32 / segs as f32);
                let next = pivot + Vec2::angled(a) * radius;
                painter.line_segment([prev, next], Stroke::new(2.6_f32, ring_col));
                prev = next;
            }
            let tip = pivot + Vec2::angled(base_ang - sweep) * (radius - 10.0);
            painter.line_segment([pivot, tip], Stroke::new(3.0_f32, with_alpha(accent, (195.0 * fade) as u8)));
            painter.circle_filled(pivot, 4.0, with_alpha(accent, (210.0 * fade) as u8));
            let handle = pivot + Vec2::angled(base_ang - sweep) * radius;
            painter.circle_filled(handle, 4.5, ring_col);
            draw_ghost_cursor(painter, handle + Vec2::new(3.0, 3.0), p > 0.1 && p < 0.75, fade);
        }
        LiveGesture::DragScale => {
            let p = (t * 0.55).fract();
            let pivot = focus.bone_anchor.map(|(h, _)| h).unwrap_or_else(|| hole.center());
            let drag = ease_in_out(((p - 0.1) / 0.58).clamp(0.0, 1.0));
            let len = 46.0 + drag * 44.0;
            let end = pivot + Vec2::new(len, -len * 0.35);
            painter.line_segment([pivot, end], Stroke::new(3.2_f32, with_alpha(accent, (195.0 * fade) as u8)));
            painter.rect_filled(
                Rect::from_center_size(end, Vec2::splat(9.0)),
                CornerRadius::same(2),
                with_alpha(cyan, (215.0 * fade) as u8),
            );
            draw_ghost_cursor(painter, end + Vec2::new(4.0, 4.0), p > 0.1 && p < 0.72, fade);
        }
        LiveGesture::MeshEdit => {
            let p = (t * 0.55).fract();
            let c = hole.center();
            let pull = ease_in_out(((p - 0.12) / 0.56).clamp(0.0, 1.0));
            let v0 = c + Vec2::new(-38.0, -28.0);
            let v1 = c + Vec2::new(38.0 + pull * 26.0, -26.0 - pull * 16.0);
            let v2 = c + Vec2::new(34.0, 32.0);
            let v3 = c + Vec2::new(-36.0, 28.0);
            let col = with_alpha(cyan, (175.0 * fade) as u8);
            for (a, b) in [(v0, v1), (v1, v2), (v2, v3), (v3, v0), (v0, v2)] {
                painter.line_segment([a, b], Stroke::new(1.6_f32, col));
            }
            for v in [v0, v2, v3] {
                painter.circle_filled(v, 3.5, col);
            }
            painter.circle_filled(v1, 5.2, with_alpha(accent, (220.0 * fade) as u8));
            draw_ghost_cursor(painter, v1 + Vec2::new(4.0, 4.0), p > 0.12 && p < 0.72, fade);
        }
        LiveGesture::PaintStroke => {
            let p = (t * 0.62).fract();
            let c = hole.center();
            let pink = Color32::from_rgb(236, 98, 162);
            let pt_at = |u: f32| {
                c + Vec2::new((u - 0.5) * 116.0, (u * TAU).sin() * 24.0)
            };
            for i in 0..10 {
                let u = (p - i as f32 * 0.045).clamp(0.0, 1.0);
                let a = ((10 - i) as f32 * 14.0 * fade) as u8;
                painter.circle_filled(pt_at(u), 16.0 - i as f32 * 0.7, with_alpha(pink, a));
            }
            let cur = pt_at(p);
            painter.circle_stroke(cur, 18.0, Stroke::new(1.8_f32, with_alpha(pink, (220.0 * fade) as u8)));
            draw_ghost_cursor(painter, cur, true, fade);
        }
        LiveGesture::ScrubAndKey => {
            let p = (t * 0.55).fract();
            let left = (hole.left() + 180.0).min(hole.center().x - 40.0);
            let right = (hole.right() - 48.0).max(left + 90.0);
            let y = hole.top() + 44.0;
            let drag = ease_in_out((p / 0.52).clamp(0.0, 1.0));
            let x = left + (right - left) * drag;
            let head = Pos2::new(x, y);
            painter.line_segment(
                [Pos2::new(x, hole.top() + 26.0), Pos2::new(x, hole.bottom() - 10.0)],
                Stroke::new(2.0_f32, with_alpha(accent, (190.0 * fade) as u8)),
            );
            if p > 0.55 {
                let kp = ((p - 0.55) / 0.35).clamp(0.0, 1.0);
                let r = 6.0 + (1.0 - kp) * 4.0;
                let pts = vec![
                    Pos2::new(x, y + 18.0 - r),
                    Pos2::new(x + r, y + 18.0),
                    Pos2::new(x, y + 18.0 + r),
                    Pos2::new(x - r, y + 18.0),
                ];
                painter.add(Shape::convex_polygon(pts, with_alpha(accent, (220.0 * fade) as u8), Stroke::NONE));
            }
            draw_ghost_cursor(painter, head + Vec2::new(4.0, 6.0), p < 0.52, fade);
        }
    }
}

// 绘制清晰高对比度矢量演示鼠标指针
pub fn draw_ghost_cursor(painter: &egui::Painter, tip: Pos2, pressed: bool, opacity: f32) {
    let sc = if pressed { 0.88 } else { 1.0 };
    let pts = [
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, 17.0),
        Vec2::new(4.4, 13.0),
        Vec2::new(7.8, 19.5),
        Vec2::new(10.6, 18.0),
        Vec2::new(7.2, 11.6),
        Vec2::new(12.6, 11.6),
    ];
    let shadow: Vec<Pos2> = pts.iter().map(|v| tip + *v * sc + Vec2::new(1.5, 2.0)).collect();
    let poly: Vec<Pos2> = pts.iter().map(|v| tip + *v * sc).collect();
    let sh_col = Color32::from_rgba_unmultiplied(0, 0, 0, (95.0 * opacity) as u8);
    painter.add(Shape::convex_polygon(
        vec![shadow[0], shadow[1], shadow[2], shadow[5], shadow[6]],
        sh_col,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![shadow[2], shadow[3], shadow[4], shadow[5]],
        sh_col,
        Stroke::NONE,
    ));
    let fill = if pressed {
        Color32::from_rgba_unmultiplied(255, 214, 96, (245.0 * opacity) as u8)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, (245.0 * opacity) as u8)
    };
    let border = Color32::from_rgba_unmultiplied(22, 26, 36, (235.0 * opacity) as u8);
    // 分为箭头本体与尾柄两个凸多边形，保证 egui 填充无折角失真
    painter.add(Shape::convex_polygon(
        vec![poly[0], poly[1], poly[2], poly[5], poly[6]],
        fill,
        Stroke::new(1.4_f32, border),
    ));
    painter.add(Shape::convex_polygon(
        vec![poly[2], poly[3], poly[4], poly[5]],
        fill,
        Stroke::new(1.4_f32, border),
    ));
}

fn draw_mouse_wheel_badge(
    painter: &egui::Painter,
    center: Pos2,
    wheel_dir: f32,
    accent: Color32,
    opacity: f32,
) {
    let body = Rect::from_center_size(center, Vec2::new(22.0, 32.0));
    painter.rect_filled(
        body,
        CornerRadius::same(11),
        Color32::from_rgba_unmultiplied(24, 28, 38, (205.0 * opacity) as u8),
    );
    painter.rect_stroke(
        body,
        CornerRadius::same(11),
        Stroke::new(1.6_f32, Color32::from_rgba_unmultiplied(235, 240, 248, (220.0 * opacity) as u8)),
        StrokeKind::Inside,
    );
    let wheel = Rect::from_center_size(
        Pos2::new(center.x, body.top() + 9.5 + wheel_dir * 2.5),
        Vec2::new(4.2, 7.5),
    );
    painter.rect_filled(wheel, CornerRadius::same(2), with_alpha(accent, (235.0 * opacity) as u8));
}

fn draw_corner_brackets(painter: &egui::Painter, r: Rect, col: Color32) {
    let s = Stroke::new(2.0_f32, col);
    let l = 12.0;
    for (p, dx, dy) in [
        (r.left_top(), l, l),
        (r.right_top(), -l, l),
        (r.left_bottom(), l, -l),
        (r.right_bottom(), -l, -l),
    ] {
        painter.line_segment([p, p + Vec2::new(dx, 0.0)], s);
        painter.line_segment([p, p + Vec2::new(0.0, dy)], s);
    }
}

fn draw_dashed_line(painter: &egui::Painter, a: Pos2, b: Pos2, col: Color32) {
    let d = b - a;
    let len = d.length();
    if len < 2.0 {
        return;
    }
    let dir = d / len;
    let mut cur = 0.0;
    while cur < len {
        let p0 = a + dir * cur;
        let p1 = a + dir * (cur + 6.0).min(len);
        painter.line_segment([p0, p1], Stroke::new(1.8_f32, col));
        cur += 11.0;
    }
}

fn closest_border_point(r: Rect, towards: Pos2) -> Pos2 {
    Pos2::new(
        towards.x.clamp(r.left(), r.right()),
        towards.y.clamp(r.top(), r.bottom()),
    )
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t))
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    //卡片先绘制或抢占焦点时，遮罩仍在下面，卡片内外分别命中对应控件。
    #[test]
    fn spotlight_stays_under_the_interactive_card() {
        let ctx = egui::Context::default();
        let card = LayerId::new(Order::Foreground, Id::new("card"));
        let rect = Rect::from_min_size(Pos2::new(40.0, 40.0), Vec2::splat(80.0));
        let card_color = Color32::from_rgb(19, 147, 35);
        let veil_color = Color32::from_rgb(61, 19, 73);
        for _ in 0..3 {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.allocate_rect(ui.max_rect(), egui::Sense::click());
                });
                egui::Area::new(card.id).order(card.order).fade_in(false).fixed_pos(rect.min).show(ctx, |ui| {
                    let (bounds, _) = ui.allocate_exact_size(rect.size(), egui::Sense::click());
                    ui.painter().rect_filled(bounds, 0.0, card_color);
                });
                ctx.move_to_top(card);
                focus_painter(ctx, card).rect_filled(ctx.screen_rect(), 0.0, veil_color);
            });
            let fills: Vec<_> = output.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Rect(shape) => Some(shape.fill),
                _ => None,
            }).collect();
            //浮动窗口首帧测量尺寸，从第二帧开始检查实际绘制结果。
            if fills.contains(&card_color) {
                assert!(fills.iter().position(|c| *c == veil_color).unwrap() <
                        fills.iter().position(|c| *c == card_color).unwrap());
                assert_eq!(ctx.layer_id_at(rect.center()), Some(card));
                assert_ne!(ctx.layer_id_at(Pos2::new(8.0, 8.0)), Some(card));
                return;
            }
        }
        panic!("教程卡片未绘制");
    }
}
