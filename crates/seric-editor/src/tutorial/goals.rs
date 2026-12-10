//按当前步骤比较练习状态，瞬时操作由对应的编辑命令确认。

use crate::app::{AppScreen, EditorMode, PropertyTab, SericApp, TransformTool, WorkMode};
use seric_core::{Attachment, Constraint};
use seric_plugin_api::{tutorial::{EffectCreationPreset, EffectKeyAction}, TutorialGoal};

// 每一步开始时采集的轻量编辑器状态基线
#[derive(Debug, Default)]
pub struct StepSnapshot {
    pub selected_bone: usize,
    pub bone_count: usize,
    pub keyframe_total: usize,
    pub history_revision: u64,
    pub playing: bool,
    pub animation: Option<usize>,
    pub pan: [f32; 2],
    pub zoom: f32,
    pub show_grid: bool,
    pub show_mesh_wireframe: bool,
    pub show_onion_skin: bool,
    pub ik_count: usize,
    pub physics_count: usize,
    pub path_count: usize,
    pub undo_len: usize,
    pub translate_sig: u64,
    pub rotate_sig: u64,
    pub scale_sig: u64,
    pub mesh_sig: u64,
    pub weight_sig: u64,
    pub blend_pad_xy_sig: u64,
    pub selected_rotation: f32,
}

impl StepSnapshot {
    //只计算本步骤实际比较的基线。
    pub fn capture(app: &SericApp, goal: &TutorialGoal) -> Self {
        let mut base = Self { history_revision: app.document.history.revision(), ..Self::default() };
        match goal {
            TutorialGoal::SelectDifferentBone => base.selected_bone = app.selection.selected_bone,
            TutorialGoal::BoneCountIncreased => base.bone_count = app.document.skeleton.bones.len(),
            TutorialGoal::BoneTransformed { .. } => {
                (base.translate_sig, base.rotate_sig, base.scale_sig) = compute_pose_sigs(app);
            }
            TutorialGoal::KeyframeCountIncreased => base.keyframe_total = count_all_keyframes(app),
            TutorialGoal::PlayCurrentClip => base.animation = app.document.instance.current_animation,
            TutorialGoal::TogglePlayback => base.playing = app.document.playing,
            TutorialGoal::CameraAdjusted => {
                base.pan = [app.view.pan.x, app.view.pan.y];
                base.zoom = app.view.zoom;
            }
            TutorialGoal::ToggleGridOrWireframe => {
                base.show_grid = app.active_page().show_grid;
                base.show_mesh_wireframe = app.mesh.show_mesh_wireframe;
            }
            TutorialGoal::MeshModified => base.mesh_sig = compute_mesh_sig(app),
            TutorialGoal::WeightPainted => base.weight_sig = compute_weight_sig(app),
            TutorialGoal::ConstraintCountIncreased { .. } => {
                (base.ik_count, base.physics_count, base.path_count) = constraint_counts(app);
            }
            TutorialGoal::ToggleOnionSkin => base.show_onion_skin = app.active_page().show_onion_skin,
            TutorialGoal::UndoTriggered => base.undo_len = app.document.history.undo_len(),
            TutorialGoal::ActionEvent { event } if event == "blend_pad_head_rotated" => {
                if let Some(pose) = app.document.instance.local_poses.get(app.selection.selected_bone) {
                    base.selected_rotation = pose.rotation;
                }
            }
            TutorialGoal::ActionEvent { event } if event == "blend_pad_moved" => {
                base.blend_pad_xy_sig = compute_blend_pad_xy_sig(app);
            }
            _ => {}
        }
        base
    }
}

//一次遍历统计教学目标支持的三类约束。
fn constraint_counts(app: &SericApp) -> (usize, usize, usize) {
    let mut counts = (0, 0, 0);
    for constraint in &app.document.skeleton.constraints {
        match constraint {
            Constraint::Ik(_) => counts.0 += 1,
            Constraint::Physics(_) => counts.1 += 1,
            Constraint::Path(_) => counts.2 += 1,
            _ => {}
        }
    }
    counts
}

//读取当前动作中选中发射器的关键帧。
pub(super) fn selected_particle_track(app: &SericApp) -> Option<&seric_core::ParticleTrack> {
    let slot = app.selection.selected_slot?;
    let anim = app.document.skeleton.animations.get(app.document.instance.current_animation?)?;
    anim.particle_tracks.iter().find(|track| track.slot_index == slot)
}

//读取当前动作中选中拖尾的关键帧。
pub(super) fn selected_trail_track(app: &SericApp) -> Option<&seric_core::TrailTrack> {
    let slot = app.selection.selected_slot?;
    let anim = app.document.skeleton.animations.get(app.document.instance.current_animation?)?;
    anim.trail_tracks.iter().find(|track| track.slot_index == slot)
}

//允许在目标附近落帧，兼容时间轴的帧吸附。
pub(super) fn near_lesson_time(app: &SericApp, target: f32) -> bool {
    let playhead = app.document.instance.time;
    (playhead - target).abs() <= 0.08 || (playhead - app.snap_timeline_time(target)).abs() < 0.001
}

//独立 X/Y 通道写在同一时间时只算一个位移帧。
pub(super) fn position_key_times(track: &seric_core::BoneTrack) -> impl Iterator<Item = f32> + '_ {
    track.translate.iter().map(|key| key.time)
        .chain(track.translate_x.iter().chain(&track.translate_y).map(|key| key.time))
}

//普通双轴轨道可直接检查长度，分轴轨道合并重复时间。
fn has_position_keys(track: &seric_core::BoneTrack, count: usize) -> bool {
    if track.translate.len() >= count { return true; }
    if track.translate_x.is_empty() && track.translate_y.is_empty() { return false; }
    let mut times: Vec<_> = position_key_times(track).collect();
    times.sort_unstable_by(f32::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 0.001);
    times.len() >= count
}

//只接受当前插槽在播放头写下的指定效果。
fn effect_key_written(app: &SericApp, action: EffectKeyAction, target: f32, events: &[String]) -> bool {
    let time = app.document.instance.time;
    if events.is_empty() || app.work_mode() != WorkMode::Animate || app.document.playing || !near_lesson_time(app, target) {
        return false;
    }
    let keyed = |keys: &[seric_core::KeyframeF32], enabled: bool| {
        keys.iter().any(|k| (k.time - time).abs() < 0.001 && (k.value > 0.0) == enabled)
    };
    match action {
        EffectKeyAction::StopEmission => events.iter().any(|e| e == "particle_stopped")
            && selected_particle_track(app).is_some_and(|t| keyed(&t.rate_scale, false)),
        EffectKeyAction::Burst => events.iter().any(|e| e == "particle_burst_keyed")
            && selected_particle_track(app).is_some_and(|t| keyed(&t.burst, true)),
        EffectKeyAction::StartTrail | EffectKeyAction::CutTrail => events.iter().any(|e| e == "trail_key_created")
            && selected_trail_track(app).is_some_and(|t| keyed(&t.active, action == EffectKeyAction::StartTrail)),
    }
}

// 根据当前编辑器实时状态与步骤基线判断教程目标是否已达成
pub fn evaluate_goal(
    app: &SericApp,
    goal: &TutorialGoal,
    base: &StepSnapshot,
    events: &[String],
) -> bool {
    match goal {
        TutorialGoal::ClickNext => false,
        TutorialGoal::EffectKey { action, time } => effect_key_written(app, *action, *time, events),
        TutorialGoal::EffectCreated { bone, preset } => {
            let prefix = match preset {
                EffectCreationPreset::Sparks => "sparks_created:",
                EffectCreationPreset::SwordSlash => "sword_slash_created:",
            };
            events.iter().filter_map(|event| event.strip_prefix(prefix)?.parse::<usize>().ok()).any(|i| {
                app.document.skeleton.slots.get(i).is_some_and(|slot| {
                    app.document.skeleton.bones.get(slot.bone_index).is_some_and(|b| b.name == *bone)
                        && matches!((preset, &slot.attachment),
                            (EffectCreationPreset::Sparks, Some(Attachment::Particle(_)))
                            | (EffectCreationPreset::SwordSlash, Some(Attachment::Trail(_))))
                })
            })
        }
        TutorialGoal::PlayCurrentClip => base.animation.is_some() && app.document.instance.current_animation == base.animation && app.document.playing,
        TutorialGoal::BonePoseKeyed => app.work_mode() == WorkMode::Animate && !app.document.playing
            && events.iter().any(|event| event == "bone_pose_keyed"),
        TutorialGoal::PathPositionKey { time, min, max } => {
            app.work_mode() == WorkMode::Animate && !app.document.playing && near_lesson_time(app, *time)
                && app.document.instance.current_animation.and_then(|i| app.document.skeleton.animations.get(i))
                    .is_some_and(|anim| events.iter().filter_map(|e| e.strip_prefix("path_key:")?.parse::<usize>().ok())
                        .any(|index| anim.path_tracks.iter().find(|t| t.constraint_index == index)
                            .is_some_and(|t| t.position.iter().any(|k| (k.time - app.document.instance.time).abs() < 0.02
                                && (*min..=*max).contains(&k.value)))))
        }
        TutorialGoal::BoneSelected { bone } => (app.selection.selected_slot.is_none() || app.work_mode() == WorkMode::WeightPaint)
            && app.document.skeleton.bones.get(app.selection.selected_bone).is_some_and(|b| &b.name == bone),
        TutorialGoal::BrushBone { bone } => app.document.skeleton.bones.get(app.mesh.weight_paint_bone).is_some_and(|b| &b.name == bone),
        TutorialGoal::PhysicsOnBone { bone } => app.document.skeleton.constraints.iter().any(|c| {
            matches!(c, Constraint::Physics(p) if app.document.skeleton.bones.get(p.bone_index).is_some_and(|b| &b.name == bone))
        }),
        TutorialGoal::PhysicsParameter { bone, field, min, max } => {
            app.document
                .skeleton
                .constraints
                .iter()
                .enumerate()
                .any(|(ci, c)| {
                    let Constraint::Physics(p) = c else {
                        return false;
                    };
                    if !app
                        .document
                        .skeleton
                        .bones
                        .get(p.bone_index)
                        .is_some_and(|b| &b.name == bone)
                    {
                        return false;
                    }
                    let eff = app.effective_physics_state(ci, p);
                    let value = match field.as_str() {
                        "strength" => eff.strength,
                        "damping" => eff.damping,
                        "inertia" => eff.inertia,
                        "mix" => eff.mix,
                        "mass" => eff.mass,
                        "wind" => eff.wind,
                        "gravity" => eff.gravity,
                        "wind_turbulence" => p.wind_turbulence,
                        _ => return false,
                    };
                    (*min..=*max).contains(&value)
                })
        }
        TutorialGoal::IkBound { first, second, target } => {
            let bones = &app.document.skeleton.bones;
            let name = |index: usize| bones.get(index).map(|b| b.name.as_str());
            app.document.skeleton.constraints.iter().any(|c| matches!(c, Constraint::Ik(ik)
                if ik.enabled && ik.bones.len() == 2 && name(ik.bones[0]) == Some(first.as_str())
                    && name(ik.bones[1]) == Some(second.as_str()) && name(ik.target_bone) == Some(target.as_str())))
        }
        TutorialGoal::BonePositionKeys { bone, count, time } => {
            if time.is_some_and(|t| app.document.playing || !near_lesson_time(app, t) || events.is_empty()) {
                return false;
            }
            let animation = app.document.instance.current_animation.and_then(|i| app.document.skeleton.animations.get(i));
            animation.is_some_and(|a| a.bone_tracks.iter().any(|track| {
                app.document.skeleton.bones.get(track.bone_index).is_some_and(|b| &b.name == bone)
                    && has_position_keys(track, *count)
                    && (time.is_none() || (events.iter().any(|e| e.strip_prefix("position_keyed:").and_then(|s| s.parse().ok()) == Some(track.bone_index))
                        && position_key_times(track).any(|t| (t - app.document.instance.time).abs() < 0.02)))
            }))
        }
        TutorialGoal::EnterEditor => app.panels.screen == AppScreen::Editor,
        TutorialGoal::SelectTool { tool } => match tool.to_ascii_lowercase().as_str() {
            "select" => app.view.tool == TransformTool::Select,
            "move" => app.view.tool == TransformTool::Move,
            "rotate" => app.view.tool == TransformTool::Rotate,
            "scale" => app.view.tool == TransformTool::Scale,
            _ => false,
        },
        TutorialGoal::SwitchWorkMode { mode } => match mode.to_ascii_lowercase().as_str() {
            "setup" => app.work_mode() == WorkMode::Setup,
            "animate" => app.work_mode() == WorkMode::Animate,
            "mesh" | "mesh_edit" => app.work_mode() == WorkMode::MeshEdit,
            "weight" | "weight_paint" => app.work_mode() == WorkMode::WeightPaint,
            _ => false,
        },
        TutorialGoal::OpenPropertyTab { tab } => {
            if !app.active_page().show_properties {
                return false;
            }
            match tab.to_ascii_lowercase().as_str() {
                "bone" => app.panels.prop_tab == PropertyTab::Bone,
                "slot" | "image" | "mesh" => app.panels.prop_tab == PropertyTab::Slot,
                "ik" => app.panels.prop_tab == PropertyTab::Ik,
                "physics" => app.panels.prop_tab == PropertyTab::Physics,
                "rig" => app.panels.prop_tab == PropertyTab::Rig,
                "curve" => app.panels.prop_tab == PropertyTab::Curve,
                _ => false,
            }
        }
        TutorialGoal::SelectDifferentBone => app.selection.selected_bone != base.selected_bone,
        TutorialGoal::BoneCountIncreased => app.document.skeleton.bones.len() > base.bone_count,
        TutorialGoal::BoneTransformed { channel } => {
            if app.document.playing || app.view.viewport_drag_dirty || app.view.modal_transform.is_some()
            {
                return false;
            }
            let (tr, ro, sc) = compute_pose_sigs(app);
            match channel.as_deref().map(str::to_ascii_lowercase).as_deref() {
                Some("translate" | "move") => tr != base.translate_sig,
                Some("rotate") => ro != base.rotate_sig,
                Some("scale") => sc != base.scale_sig,
                _ => tr != base.translate_sig || ro != base.rotate_sig || sc != base.scale_sig,
            }
        }
        TutorialGoal::KeyframeCountIncreased => count_all_keyframes(app) > base.keyframe_total,
        TutorialGoal::TogglePlayback => app.document.playing != base.playing,
        TutorialGoal::OpenCurveEditor => app.document.curve_editor.open_window,
        TutorialGoal::CameraAdjusted => {
            (app.view.pan.x - base.pan[0]).abs() > 6.0
                || (app.view.pan.y - base.pan[1]).abs() > 6.0
                || (app.view.zoom - base.zoom).abs() > 0.04
                || events.iter().any(|e| e == "fit_camera")
        }
        TutorialGoal::ToggleGridOrWireframe => {
            app.active_page().show_grid != base.show_grid
                || app.mesh.show_mesh_wireframe != base.show_mesh_wireframe
        }
        TutorialGoal::MeshModified => compute_mesh_sig(app) != base.mesh_sig,
        TutorialGoal::WeightPainted => compute_weight_sig(app) != base.weight_sig,
        TutorialGoal::ConstraintCountIncreased { kind } => {
            let (ik, phy, path) = constraint_counts(app);
            match kind.as_deref().map(str::to_ascii_lowercase).as_deref() {
                Some("ik") => ik > base.ik_count,
                Some("physics") => phy > base.physics_count,
                Some("path") => path > base.path_count,
                _ => ik > base.ik_count || phy > base.physics_count || path > base.path_count,
            }
        }
        TutorialGoal::OpenPopup { popup } => match popup.to_ascii_lowercase().as_str() {
            "export" => app.panels.show_export_window,
            "preferences" | "settings" => app.panels.show_preferences_window,
            "projects" => app.panels.show_projects_window,
            "texture_tool" | "packer" => app.panels.show_texture_tool_window,
            "diagnostics" => app.panels.show_diagnostics_window,
            "lipsync" | "lip_sync" => app.panels.show_lipsync_window,
            "blend_pad" | "blendpad" => app.panels.show_blend_pad_window,
            "state_machine" | "fsm" => app.panels.show_state_machine_window,
            "retarget" => app.panels.show_retarget_window,
            "curve" => app.document.curve_editor.open_window,
            _ => false,
        },
        TutorialGoal::ToggleOnionSkin => {
            app.active_page().show_onion_skin != base.show_onion_skin
        }
        TutorialGoal::UndoTriggered => {
            app.document.history.undo_len() < base.undo_len || events.iter().any(|e| e == "undo")
        }
        TutorialGoal::ActionEvent { event } => match event.as_str() {
            "deform_key_animated" => events.iter().any(|e| e == "deform_key_created")
                && app.document.instance.current_animation.and_then(|i| app.document.skeleton.animations.get(i))
                    .is_some_and(|a| a.deform_tracks.iter().any(|t| {
                        Some(t.slot_index) == app.selection.selected_slot && t.keys.first().is_some_and(|first|
                            t.keys.iter().any(|k| (k.time - first.time).abs() >= 0.08 && k.offsets != first.offsets))
                    })),
            "particle_key_animated" => events.iter().any(|e| e == "particle_key_created")
                && selected_particle_track(app).is_some_and(|track| {
                    let mut times = track.rate_scale.iter().chain(&track.burst).map(|key| key.time);
                    let Some(first) = times.next() else { return false };
                    let (min, max) = times.fold((first, first), |(min, max), time| (min.min(time), max.max(time)));
                    max - min >= 0.08
                }),
            "trail_key_animated" => events.iter().any(|e| e == "trail_key_created")
                && selected_trail_track(app).is_some_and(|track| {
                    track.active.first().zip(track.active.last())
                        .is_some_and(|(first, last)| last.time - first.time >= 0.08)
                }),
            "blend_pad_pose_editing" => app.work_mode() == WorkMode::Animate && !app.document.playing && !app.document.auto_key,
            "blend_pad_head_rotated" => {
                let i = app.selection.selected_bone;
                app.view.modal_transform.is_none() && app.document.skeleton.bones.get(i).is_some_and(|b| b.name == "head")
                    && app.document.dirty_bones.get(&i).is_some_and(|channels| channels.rotate)
                    && app.document.pending_manual_poses.get(&i).is_some_and(|p| (p.rotation - base.selected_rotation).abs() > 0.1)
            }
            "blend_pad_right_captured" => events.iter().any(|e| e == "blend_pad_multi_samples")
                && app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad).is_some_and(|pad| {
                    let Some(head) = app.document.skeleton.bones.iter().position(|bone| bone.name == "head") else { return false };
                    let rotation = |x: f32| pad.samples.iter().find(|s| (s.x - x).hypot(s.y) <= 0.1)
                        .map(|s| s.bone_deltas.iter().find(|d| d.bone_index == head).map_or(0.0, |d| d.pose_delta.rotation));
                    (pad.x - 1.0).hypot(pad.y) <= 0.1 && rotation(1.0).zip(rotation(0.0))
                        .is_some_and(|(right, center)| (right - center).abs() > 0.1)
                }),
            "retarget_first_clip_applied" => app.panels.retarget.only_first_clip_selected()
                && events.iter().any(|event| event == "retarget_applied"),
            "blend_pad_at_right" | "blend_pad_at_center" => {
                let x = if event == "blend_pad_at_right" { 1.0 } else { 0.0 };
                app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad)
                    .is_some_and(|pad| !pad.follow_cursor && (pad.x - x).hypot(pad.y) <= 0.1)
            }
            "retarget_first_clip_selected" => app.panels.show_retarget_window && app.panels.retarget.only_first_clip_selected(),
            "blend_pad_moved" => {
                compute_blend_pad_xy_sig(app) != base.blend_pad_xy_sig
            }
            "animation_playing" => app.document.playing,
            "mesh_wireframe_hidden" => app.is_mesh_viewport_active() && !app.mesh.show_mesh_wireframe,
            "onion_skin_visible" => app.active_page().show_onion_skin,
            "blend_pad_manual_xy_keyed" => events.iter().any(|event| event == "blend_pad_keyed")
                && app.document.skeleton.blend_pads.get(app.panels.selected_blend_pad).is_some_and(|pad| !pad.follow_cursor),
            "sm_playtest_started" => app.panels.state_machine_playtest,
            "sm_playtest_stopped" => !app.panels.state_machine_playtest,
            _ => events.iter().any(|e| e == event),
        },
    }
}

fn fnv_mix(mut h: u64, v: u64) -> u64 {
    h ^= v;
    h.wrapping_mul(0x0000_0100_0000_01B3)
}

fn quant(f: f32) -> u64 {
    (f * 20.0).round() as i64 as u64
}

fn compute_pose_sigs(app: &SericApp) -> (u64, u64, u64) {
    let mut tr = 0xcbf2_9ce4_8422_2325_u64;
    let mut ro = 0xcbf2_9ce4_8422_2325_u64;
    let mut sc = 0xcbf2_9ce4_8422_2325_u64;
    for (i, b) in app.document.skeleton.bones.iter().enumerate() {
        let p = match app.view.mode {
            EditorMode::Setup => b.setup,
            EditorMode::Animate => app
                .document.pending_manual_poses
                .get(&i)
                .copied()
                .or_else(|| app.document.instance.local_poses.get(i).copied())
                .unwrap_or(b.setup),
        };
        tr = fnv_mix(fnv_mix(tr, quant(p.x)), quant(p.y));
        ro = fnv_mix(ro, quant(p.rotation));
        sc = fnv_mix(fnv_mix(sc, quant(p.scale_x * 10.0)), quant(p.scale_y * 10.0));
    }
    (tr, ro, sc)
}

//比较顶点、三角形拓扑与正在编辑的变形。
fn compute_mesh_sig(app: &SericApp) -> u64 {
    let mut mh = 0xcbf2_9ce4_8422_2325_u64;
    for si in 0..app.document.skeleton.slots.len() {
        if let Some(Attachment::Mesh(m)) = app.document.attachment(si) {
            mh = fnv_mix(mh, m.vertices.len() as u64);
            for &index in &m.indices {
                mh = fnv_mix(mh, index as u64);
            }
            for v in &m.vertices {
                mh = fnv_mix(fnv_mix(mh, quant(v.x)), quant(v.y));
            }
        }
        if let Some(defs) = app.document.instance.slot_deforms.get(si) {
            for d in defs {
                mh = fnv_mix(fnv_mix(mh, quant(d.x)), quant(d.y));
            }
        }
    }
    mh
}

//仅比较权重笔刷修改的绑定数据。
fn compute_weight_sig(app: &SericApp) -> u64 {
    let mut wh = 0xcbf2_9ce4_8422_2325_u64;
    for si in 0..app.document.skeleton.slots.len() {
        if let Some(Attachment::Mesh(m)) = app.document.attachment(si) {
            for wlist in &m.weights {
                wh = fnv_mix(wh, wlist.len() as u64);
                for bw in wlist {
                    wh = fnv_mix(fnv_mix(wh, bw.bone_index as u64), quant(bw.weight * 100.0));
                }
            }
        }
    }
    wh
}

fn compute_blend_pad_xy_sig(app: &SericApp) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for (pi, p) in app.document.skeleton.blend_pads.iter().enumerate() {
        h = fnv_mix(h, pi as u64);
        h = fnv_mix(h, quant(p.x * 10.0));
        h = fnv_mix(h, quant(p.y * 10.0));
        h = fnv_mix(h, u64::from(p.follow_cursor));
    }
    h
}

fn count_all_keyframes(app: &SericApp) -> usize {
    app.document.skeleton
        .animations
        .iter()
        .map(|a| {
            let bt: usize = a
                .bone_tracks
                .iter()
                .map(|t| t.translate.len() + t.translate_x.len() + t.translate_y.len() + t.rotate.len()
                    + t.scale.len() + t.scale_x.len() + t.scale_y.len()
                    + t.shear.len() + t.shear_x.len() + t.shear_y.len())
                .sum();
            let ik: usize = a.ik_tracks.iter().map(|t| t.keys.len()).sum();
            let phy: usize = a.physics_tracks.iter().map(|t| t.keys.len()).sum();
            let path: usize = a
                .path_tracks
                .iter()
                .map(|t| t.position.len() + t.spacing.len() + t.mix.len())
                .sum();
            let tr: usize = a.transform_tracks.iter().map(|t| t.keys.len()).sum();
            let slot: usize = a
                .slot_tracks
                .iter()
                .map(|t| t.color.len() + t.dark_color.len() + t.visible.len() + t.attachment.len())
                .sum();
            let def: usize = a.deform_tracks.iter().map(|t| t.keys.len()).sum();
            let ptl: usize = a
                .particle_tracks
                .iter()
                .map(|t| t.rate_scale.len() + t.burst.len())
                .sum();
            let trl: usize = a.trail_tracks.iter().map(|t| t.active.len()).sum();
            let bp: usize = a.blend_pad_tracks.iter().map(|t| t.xy.len()).sum();
            bt + ik + phy + path + tr + slot + def + ptl + trl + bp + a.draw_order.len() + a.events.len()
        })
        .sum()
}
