//同一场景内的骨架共用视口，每个骨架保留自己的编辑历史和运行实例。

use super::session::DocumentState;
use super::{EditorConfig, SericApp};
use eframe::egui;
use seric_core::{SkeletonData, build_render_data, compile_skeleton};

//附加角色的位置与编辑会话。
#[derive(Clone)]
pub struct SecondarySkeleton {
    pub document: DocumentState,
    pub offset: egui::Vec2,
    pub visible: bool,
    pub locked: bool,
}

//主角色以外的场景内容。
#[derive(Clone, Default)]
pub struct SceneState {
    pub secondary: Vec<SecondarySkeleton>,
    pub active_offset: egui::Vec2,
}

impl SecondarySkeleton {
    //从已编译的骨架建立对照角色，并保留资源读取错误的上下文。
    pub(super) fn from_data(
        skeleton: SkeletonData,
        offset: egui::Vec2,
        config: &EditorConfig,
    ) -> Result<Self, String> {
        let mut document = DocumentState::new(skeleton, config);
        if let Some(err) = document
            .textures
            .sync_from_skeleton(&document.skeleton.textures)
            .into_iter()
            .next()
        {
            return Err(format!(
                "加载附加骨架「{}」的贴图失败：{err}",
                document.skeleton.name
            ));
        }
        Ok(Self {
            document,
            offset,
            visible: true,
            locked: false,
        })
    }
}

impl SericApp {
    //加入角色前先验证骨架和贴图，失败时保留原场景。
    pub fn add_secondary_skeleton(&mut self, mut skeleton: SkeletonData, offset: egui::Vec2) {
        match compile_skeleton(&mut skeleton)
            .and_then(|()| SecondarySkeleton::from_data(skeleton, offset, &self.config))
        {
            Ok(entry) => {
                self.status_message = format!("已添加场景骨架「{}」", entry.document.skeleton.name);
                self.scene.secondary.push(entry);
                self.tutorial.push_event("add_secondary_skeleton");
            }
            Err(err) => self.status_message = format!("添加附加骨架失败：{err}"),
        }
    }

    //在当前骨架右侧创建独立副本。
    pub fn duplicate_active_as_secondary(&mut self) {
        let mut copy = self.document.skeleton.clone();
        let idx = self.scene.secondary.len() + 2;
        copy.name = format!("{}_{idx}", copy.name);
        let offset = self.scene.active_offset + egui::vec2(180.0 * (idx - 1) as f32, 0.0);
        self.add_secondary_skeleton(copy, offset);
    }

    //从单文件 .seric 工程导入附加角色（自动解包内嵌贴图）
    pub fn import_secondary_skeleton_dialog(&mut self, ctx: &eframe::egui::Context) {
        let picked = rfd::FileDialog::new()
            .add_filter("Seric 骨架工程", &["seric", "json"])
            .pick_file();
        Self::reset_focus_after_dialog(ctx);
        let Some(path) = picked else {
            return;
        };
        match self.read_document(&path) {
            Ok((skeleton, _)) => {
                let offset = self.scene.active_offset
                    + egui::vec2(180.0 * (self.scene.secondary.len() + 1) as f32, 0.0);
                self.add_secondary_skeleton(skeleton, offset);
            }
            Err(err) => self.status_message = format!("导入附加骨架失败：{err}"),
        }
    }

    //交换完整文档，使来回切换时可以继续撤销和编辑关键帧。
    pub fn switch_active_skeleton(&mut self, ctx: Option<&egui::Context>, index: usize) {
        if self.scene.secondary.get(index).is_none_or(|entry| entry.locked) {
            return;
        }
        if self.panels.state_machine_playtest {
            crate::ui::state_machine_window::stop_state_machine_playtest(self);
        }
        self.panels.retarget = Default::default();
        self.asset_watch.reset();
        let entry = &mut self.scene.secondary[index];
        std::mem::swap(&mut self.document, &mut entry.document);
        std::mem::swap(&mut self.scene.active_offset, &mut entry.offset);
        self.stop_audio_playback();
        let export = &mut self.panels.export_state;
        export.anim_index = self.document.instance.current_animation.unwrap_or(0);
        export.use_time_range = false;
        export.sample_time = 0.0;
        export.use_crop_bounds = false;
        self.selection = super::session::EditorSelection::new();
        self.mesh = super::session::MeshTools::new();
        self.physics = super::session::PhysicsTools::new();
        self.view.active_ik_redirect = None;
        self.view.box_select_start = None;
        self.view.rotate_drag_prev_angle = None;
        self.select_slot_of_bone(0);
        self.refresh_pose();
        if let Some(ctx) = ctx {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
                "丝线 · Seric — {}",
                self.document.skeleton.name
            )));
        }
        self.status_message = format!("已切换编辑骨架：{}", self.document.skeleton.name);
    }

    //移除指定的附加角色。
    pub fn remove_secondary_skeleton(&mut self, index: usize) {
        if index < self.scene.secondary.len() {
            let removed = self.scene.secondary.remove(index);
            self.panels.retarget = Default::default();
            self.status_message = format!("已从场景移除骨架「{}」", removed.document.skeleton.name);
            self.document.history.record_removal(index, removed);
        }
    }

    //仅在播放或时间轴位置变化时重建附加角色的几何。
    pub fn tick_secondary_skeletons(&mut self, dt: f32) {
        if self.view.mode != super::EditorMode::Animate {
            return;
        }
        let master_time = self.document.instance.time;
        for sec in self.scene.secondary.iter_mut().filter(|sec| sec.visible) {
            let doc = &mut sec.document;
            if self.document.playing {
                doc.instance.update(&doc.skeleton, dt);
            } else {
                let duration = doc
                    .instance
                    .current_animation
                    .and_then(|i| doc.skeleton.animations.get(i))
                    .map_or(0.0, |a| a.duration);
                let time = if duration > 0.0 {
                    master_time.rem_euclid(duration)
                } else {
                    0.0
                };
                if doc.instance.time == time {
                    continue;
                }
                doc.instance.evaluate_at(&doc.skeleton, time);
            }
            build_render_data(&doc.skeleton, &mut doc.instance);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::templates::build_template_skeleton;
    use crate::config::i18n::Language;
    use seric_plugin_api::SandboxPreset;

    #[test]
    fn multi_skeleton_scene_switch_and_roundtrip() {
        let mut app = SericApp::new();
        app.document.history.record(app.document.skeleton.clone());
        let primary_name = app.document.skeleton.name.clone();
        let extra = build_template_skeleton(SandboxPreset::ProStudio, Language::ZhCn);
        let extra_name = extra.name.clone();

        app.add_secondary_skeleton(extra, egui::Vec2::new(220.0, 15.0));
        assert_eq!(app.scene.secondary.len(), 1);
        assert_eq!(app.scene.secondary[0].document.skeleton.name, extra_name);

        // 切换编辑骨架后，原主骨架应无损移入 secondary，目标骨架成为主骨架
        app.switch_active_skeleton(None, 0);
        assert_eq!(app.document.skeleton.name, extra_name);
        assert_eq!(app.scene.secondary[0].document.skeleton.name, primary_name);

        assert_eq!(app.scene.secondary[0].document.history.undo_len(), 1);

        //单文件 .seric 保留主角色与全部附加角色。
        let tmp = std::env::temp_dir().join(format!("seric_scene_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let file_multi = tmp.join("multi.seric");
        app.scene
            .describe(SkeletonData::clone)
            .write_single_file(&file_multi, app.document.skeleton.clone(), None, true, false)
            .unwrap();

        let (loaded_primary, loaded_scene) = app.read_document(&file_multi).unwrap();
        assert_eq!(loaded_primary.name, extra_name);
        assert_eq!(loaded_scene.secondary.len(), 1);
        assert_eq!(loaded_scene.secondary[0].document.skeleton.name, primary_name);

        let file_single = tmp.join("single.seric");
        app.scene = SceneState::default();
        app.scene
            .describe(SkeletonData::clone)
            .write_single_file(&file_single, app.document.skeleton.clone(), None, false, false)
            .unwrap();
        let (_, empty_scene) = app.read_document(&file_single).unwrap();
        assert!(empty_scene.secondary.is_empty());
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
