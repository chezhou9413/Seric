// 声明式教程目标实时评估器（通过前后状态快照对比实现与编辑器交互零耦合的自动通关检测）

use crate::app::{AppScreen, EditorMode, PropertyTab, SericApp, TransformTool, WorkMode};
use seric_core::{Attachment, Constraint};
use seric_plugin_api::TutorialGoal;

// 每一步开始时采集的轻量编辑器状态基线
#[derive(Debug, Clone)]
pub struct StepSnapshot {
    pub selected_bone: usize,
    pub bone_count: usize,
    pub keyframe_total: usize,
    pub playing: bool,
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
}

impl StepSnapshot {
    pub fn capture(app: &SericApp) -> Self {
        let (tr, ro, sc) = compute_pose_sigs(app);
        let (mesh_sig, weight_sig) = compute_mesh_weight_sigs(app);
        let ik_count = app
            .document.skeleton
            .constraints
            .iter()
            .filter(|c| matches!(c, Constraint::Ik(_)))
            .count();
        let physics_count = app
            .document.skeleton
            .constraints
            .iter()
            .filter(|c| matches!(c, Constraint::Physics(_)))
            .count();
        let path_count = app
            .document.skeleton
            .constraints
            .iter()
            .filter(|c| matches!(c, Constraint::Path(_)))
            .count();
        Self {
            selected_bone: app.selection.selected_bone,
            bone_count: app.document.skeleton.bones.len(),
            keyframe_total: count_all_keyframes(app),
            playing: app.document.playing,
            pan: [app.view.pan.x, app.view.pan.y],
            zoom: app.view.zoom,
            show_grid: app.active_page().show_grid,
            show_mesh_wireframe: app.mesh.show_mesh_wireframe,
            show_onion_skin: app.active_page().show_onion_skin,
            ik_count,
            physics_count,
            path_count,
            undo_len: app.document.history.undo_len(),
            translate_sig: tr,
            rotate_sig: ro,
            scale_sig: sc,
            mesh_sig,
            weight_sig,
        }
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
        TutorialGoal::BoneSelected { bone } => app.document.skeleton.bones.get(app.selection.selected_bone).is_some_and(|b| &b.name == bone),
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
                    let (setup_val, eff_val) = match field.as_str() {
                        "strength" => (p.strength, eff.strength),
                        "damping" => (p.damping, eff.damping),
                        "inertia" => (p.inertia, eff.inertia),
                        "mix" => (p.mix, eff.mix),
                        "mass" => (p.mass, eff.mass),
                        "wind" => (p.wind, eff.wind),
                        "gravity" => (p.gravity, eff.gravity),
                        "wind_turbulence" => (p.wind_turbulence, p.wind_turbulence),
                        _ => return false,
                    };
                    (*min..=*max).contains(&setup_val) || (*min..=*max).contains(&eff_val)
                })
        }
        TutorialGoal::IkBound { first, second, target } => {
            let bones = &app.document.skeleton.bones;
            let name = |index: usize| bones.get(index).map(|b| b.name.as_str());
            app.document.skeleton.constraints.iter().any(|c| matches!(c, Constraint::Ik(ik)
                if ik.enabled && ik.bones.len() == 2 && name(ik.bones[0]) == Some(first.as_str())
                    && name(ik.bones[1]) == Some(second.as_str()) && name(ik.target_bone) == Some(target.as_str())))
        }
        TutorialGoal::BonePositionKeys { bone, count } => app.document.instance.current_animation.and_then(|i| app.document.skeleton.animations.get(i))
            .is_some_and(|a| a.bone_tracks.iter().any(|t| app.document.skeleton.bones.get(t.bone_index).is_some_and(|b| &b.name == bone)
                && t.translate.len() >= *count)),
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
        TutorialGoal::MeshModified => {
            let (ms, _) = compute_mesh_weight_sigs(app);
            ms != base.mesh_sig
        }
        TutorialGoal::WeightPainted => {
            let (_, ws) = compute_mesh_weight_sigs(app);
            ws != base.weight_sig
        }
        TutorialGoal::ConstraintCountIncreased { kind } => {
            let ik = app
                .document.skeleton
                .constraints
                .iter()
                .filter(|c| matches!(c, Constraint::Ik(_)))
                .count();
            let phy = app
                .document.skeleton
                .constraints
                .iter()
                .filter(|c| matches!(c, Constraint::Physics(_)))
                .count();
            let path = app
                .document.skeleton
                .constraints
                .iter()
                .filter(|c| matches!(c, Constraint::Path(_)))
                .count();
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
            "path_key_start" => app
                .document
                .instance
                .current_animation
                .and_then(|i| app.document.skeleton.animations.get(i))
                .is_some_and(|a| a.path_tracks.iter().any(|t| !t.position.is_empty())),
            "path_key_animated" => app
                .document
                .instance
                .current_animation
                .and_then(|i| app.document.skeleton.animations.get(i))
                .is_some_and(|a| {
                    a.path_tracks.iter().any(|t| {
                        if t.position.len() < 2 {
                            return false;
                        }
                        let (mut min_t, mut max_t) = (f32::INFINITY, f32::NEG_INFINITY);
                        let (mut min_p, mut max_p) = (f32::INFINITY, f32::NEG_INFINITY);
                        for k in &t.position {
                            min_t = min_t.min(k.time);
                            max_t = max_t.max(k.time);
                            min_p = min_p.min(k.value);
                            max_p = max_p.max(k.value);
                        }
                        (max_t - min_t) >= 0.08 && (max_p - min_p) >= 0.08
                    })
                }),
            "deform_key_animated" => app
                .document
                .instance
                .current_animation
                .and_then(|i| app.document.skeleton.animations.get(i))
                .is_some_and(|a| {
                    a.deform_tracks.iter().any(|t| {
                        if t.keys.len() < 2 {
                            return false;
                        }
                        let (mut min_t, mut max_t) = (f32::INFINITY, f32::NEG_INFINITY);
                        for k in &t.keys {
                            min_t = min_t.min(k.time);
                            max_t = max_t.max(k.time);
                        }
                        (max_t - min_t) >= 0.08
                    })
                }),
            "audio_loaded" => {
                !app.document.skeleton.audio_tracks.is_empty()
                    || events.iter().any(|e| e == "audio_loaded")
            }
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

fn compute_mesh_weight_sigs(app: &SericApp) -> (u64, u64) {
    let mut mh = 0xcbf2_9ce4_8422_2325_u64;
    let mut wh = 0xcbf2_9ce4_8422_2325_u64;
    for si in 0..app.document.skeleton.slots.len() {
        if let Some(Attachment::Mesh(m)) = app.document.attachment(si) {
            mh = fnv_mix(mh, m.vertices.len() as u64);
            mh = fnv_mix(mh, m.indices.len() as u64);
            for v in &m.vertices {
                mh = fnv_mix(fnv_mix(mh, quant(v.x)), quant(v.y));
            }
            for wlist in &m.weights {
                wh = fnv_mix(wh, wlist.len() as u64);
                for bw in wlist {
                    wh = fnv_mix(fnv_mix(wh, bw.bone_index as u64), quant(bw.weight * 100.0));
                }
            }
        }
        if let Some(defs) = app.document.instance.slot_deforms.get(si) {
            for d in defs {
                mh = fnv_mix(fnv_mix(mh, quant(d.x)), quant(d.y));
            }
        }
    }
    (mh, wh)
}

fn count_all_keyframes(app: &SericApp) -> usize {
    app.document.skeleton
        .animations
        .iter()
        .map(|a| {
            let bt: usize = a
                .bone_tracks
                .iter()
                .map(|t| t.translate.len() + t.rotate.len() + t.scale.len() + t.shear.len())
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
            bt + ik + phy + path + tr + slot + def + a.draw_order.len()
        })
        .sum()
}
