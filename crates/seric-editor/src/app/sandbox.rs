//教程期间保留原编辑会话，归还时直接恢复原运行实例和撤销历史。

use super::session::{
    DocumentState, EditorSelection, MeshTools, PanelState, PhysicsTools, ViewportState,
};
use super::{AppScreen, EditorMode, SericApp, templates};
use crate::ui::viewport::reference_ui::ReferenceImageState;
use crate::config::{history::History, settings::EditorConfig};
use eframe::egui;
use seric_plugin_api::SandboxPreset;

//持有进入教程时的完整文档与编辑工具。
pub struct SandboxBackup {
    document: DocumentState,
    scene: super::scene::SceneState,
    audio: super::audio_player::AudioRuntime,
    selection: EditorSelection,
    view: ViewportState,
    mesh: MeshTools,
    physics: PhysicsTools,
    panels: PanelState,
    backup: super::backup::BackupState,
    asset_watch: super::asset_watch::AssetWatchState,
    reference_image: ReferenceImageState,
    plugin_windows: Vec<(String, String, bool)>,
    pub config: EditorConfig,
    status: String,
}

impl SandboxBackup {
    //独立练习文档沿用资源引用，原工程的撤销栈只移动一次。
    pub fn capture(app: &mut SericApp, preset: SandboxPreset) -> Self {
        app.poll_save(true);
        app.stop_audio_playback();
        let scene = std::mem::take(&mut app.scene);
        if preset == SandboxPreset::None { app.scene = scene.clone(); }
        let audio = std::mem::take(&mut app.audio);
        let history = std::mem::replace(&mut app.document.history, History::new());
        let practice = if preset == SandboxPreset::None {
            app.document.clone()
        } else {
            DocumentState::new(
                templates::build_template_skeleton(preset, app.config.language),
                &app.config,
            )
        };
        let mut document = std::mem::replace(&mut app.document, practice);
        document.history = history;
        let mut plugin_windows = Vec::new();
        for plugin in &mut app.plugin_host.plugins {
            for panel in &mut plugin.ui_panels {
                if panel.mount == seric_plugin_api::PluginUiMount::FloatingWindow {
                    plugin_windows.push((plugin.manifest.id.clone(), panel.id.clone(), panel.open));
                    panel.open = false;
                }
            }
        }
        let (selection, view, mesh, physics) = if preset == SandboxPreset::None {
            (app.selection.clone(), app.view.clone(), app.mesh.clone(), app.physics.clone())
        } else {
            (
                std::mem::replace(&mut app.selection, EditorSelection::new()),
                std::mem::replace(&mut app.view, ViewportState::new(EditorMode::Setup)),
                std::mem::replace(&mut app.mesh, MeshTools::new()),
                std::mem::replace(&mut app.physics, PhysicsTools::new()),
            )
        };
        Self {
            document,
            scene,
            audio,
            selection,
            view,
            mesh,
            physics,
            panels: std::mem::replace(&mut app.panels, PanelState::new(AppScreen::Editor)),
            backup: std::mem::take(&mut app.backup),
            asset_watch: std::mem::take(&mut app.asset_watch),
            reference_image: std::mem::replace(&mut app.reference_image, ReferenceImageState::new()),
            plugin_windows,
            config: app.config.clone(),
            status: app.status_message.clone(),
        }
    }

    //还原运行实例与工具，仅将练习进度合入原配置。
    pub(crate) fn restore_session(mut self, app: &mut SericApp) {
        app.poll_save(true);
        self.config.completed_tutorials = std::mem::take(&mut app.config.completed_tutorials);
        self.config.onboarding_seen = app.config.onboarding_seen;
        self.config.terms_accepted = app.config.terms_accepted;
        if app.config.locale != self.config.locale {
            self.config.language = crate::config::i18n::select_locale(&self.config.locale);
        }
        app.config = self.config;
        app.stop_audio_playback();
        app.document = self.document;
        app.scene = self.scene;
        app.audio = self.audio;
        app.selection = self.selection;
        app.view = self.view;
        app.mesh = self.mesh;
        app.physics = self.physics;
        app.panels = self.panels;
        app.backup = self.backup;
        app.asset_watch = self.asset_watch;
        app.reference_image = self.reference_image;
        for plugin in &mut app.plugin_host.plugins {
            for panel in &mut plugin.ui_panels {
                if panel.mount == seric_plugin_api::PluginUiMount::FloatingWindow {
                    panel.open = self.plugin_windows.iter().any(|(id, window, open)| {
                        id == &plugin.manifest.id && window == &panel.id && *open
                    });
                }
            }
        }
        app.status_message = self.status;
    }

    //同步恢复后的窗口标题与持久化进度。
    pub fn restore(self, app: &mut SericApp, ctx: &egui::Context) {
        self.restore_session(app);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "丝线 · Seric — {}",
            app.document.skeleton.name
        )));
        app.save_config();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{plugins::PluginHost, tutorial::TutorialSystem};

    //原工程与练习工程的时间、隐藏项目、编辑历史和相机分别保存。
    #[test]
    fn sandbox_restores_the_document_and_undo_history() {
        let mut app = SericApp::from_catalogs(
            EditorConfig::default(),
            PluginHost::default(),
            TutorialSystem::default(),
        );
        for preset in [SandboxPreset::None, SandboxPreset::Blank] {
            app.document.skeleton.name = "原工程".into();
            app.document.history.record(app.document.skeleton.clone());
            app.document.skeleton.name = "已编辑工程".into();
            app.document.instance.time = 0.75;
            app.selection.hidden_slots.insert(3);
            app.view.zoom = 2.25;
            app.scene.active_offset = egui::vec2(15.0, 6.0);
            let backup = SandboxBackup::capture(&mut app, preset);
            assert_eq!(app.document.history.undo_len(), 0);
            app.document.skeleton.name = "练习".into();
            app.document.instance.time = 0.0;
            app.view.zoom = 1.0;
            app.selection.hidden_slots.clear();
            app.scene.active_offset = egui::Vec2::ZERO;
            backup.restore_session(&mut app);
            assert_eq!(app.scene.active_offset, egui::vec2(15.0, 6.0));
            assert_eq!(app.document.skeleton.name, "已编辑工程");
            assert_eq!(app.document.instance.time, 0.75);
            assert_eq!(app.view.zoom, 2.25);
            assert!(app.selection.hidden_slots.contains(&3));
            assert!(app.document.history.undo(&mut app.document.skeleton, &mut app.scene));
            assert_eq!(app.document.skeleton.name, "原工程");
        }
    }
}
