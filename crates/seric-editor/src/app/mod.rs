// 编辑器核心应用状态、业务命令与生命周期调度

mod anim_ops;
pub(crate) mod asset_watch;
pub mod audio_player;
//只容纳播放头的浮点舍入误差，保留相邻帧与导入的子帧。
pub(crate) const KEY_EPS: f32 = 0.00001;

pub mod backup;
pub(crate) mod bone_edit_ops;
pub(crate) mod builtin_assets;
pub(crate) mod control_bone_ops;
mod control_pin_ops;
pub(crate) mod group_ops;
mod hierarchy_ops;
mod io_ops;
mod keying;
pub(crate) mod lipsync_ops;
mod mesh_deform_ops;
pub(crate) mod path_ops;
pub(crate) mod pose_tool;
mod rig_edit_ops;
pub(crate) mod save;
mod save_prompt;
pub mod scene;
pub(crate) mod scene_file;
mod shell;
pub(crate) mod sandbox;
pub(crate) mod session;
pub(crate) mod slot_edit_ops;
use audio_player::AudioRuntime;
use backup::BackupState;
use scene::SceneState;
use session::{DocumentState, EditorSelection, MeshTools, PanelState, PhysicsTools, ViewportState};
mod shortcuts;
mod skeleton_ops;
pub mod templates;
mod types;
pub mod updater;
pub(crate) mod updater_crypto;
mod visibility;
mod weight_tools_ops;

pub use bone_edit_ops::FlipAxis;
pub use crate::config::workspace::EditorMode;
pub use keying::{KeyChannels, TimelineScope};
pub use session::{AxisConstraint, ModalTarget, ModalTransformState, OutlinerDragItem};
pub use types::{
    AppScreen, MeshEditTool, OutlinerTab, PivotMode, PropertyTab, SelectMode, TransformSpace,
    TransformTool, WeightPaintTool, WorkMode,
};

use crate::config::history::History;
use crate::config::keymap::{ShortcutAction, ShortcutCategory};
use crate::config::settings::EditorConfig;
use crate::config::workspace::WorkspacePage;
use crate::pages::export_page::ExportState;
use crate::pages::preferences::PrefCategory;
use crate::pages::project_manager::{self, ManagedProject};
use crate::pages::start_page::{self, CaseItem};
use crate::pages::texture_packer_ui::{TextureToolState, TextureToolTab};
use crate::plugins::PluginHost;
use crate::tutorial::TutorialSystem;
use crate::ui::curve_editor::CurveEditorState;
use crate::ui::textures::TextureRegistry;
use crate::ui::viewport::gl_batch::GlBatchRenderer;
use eframe::egui;
use seric_core::{
    Animation, BoneData, BonePose, BrushFalloff, Curve, InheritMode, SkeletonData,
    SkeletonInstance, build_render_data, compile_skeleton, from_json_str, to_json_string,
};
use seric_plugin_api::{PluginRequest, SandboxPreset};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// 编辑器主状态
pub struct SericApp {
    pub document: DocumentState,
    pub scene: SceneState,
    pub backup: BackupState,
    save_prompt: Option<save_prompt::SavePrompt>,
    exit_confirmed: bool,
    pub(crate) asset_watch: asset_watch::AssetWatchState,
    pub reference_image: crate::ui::viewport::reference_ui::ReferenceImageState,
    pub audio: AudioRuntime,
    pub cached_diagnostics: Vec<seric_core::DiagnosticIssue>,
    pub selection: EditorSelection,
    pub view: ViewportState,
    pub mesh: MeshTools,
    pub physics: PhysicsTools,
    pub panels: PanelState,
    pub pref_category: PrefCategory,
    pub capturing_shortcut: Option<ShortcutAction>,
    pub keymap_search: String,
    pub keymap_filter_category: Option<ShortcutCategory>,
    pub keymap_only_conflicts: bool,
    pub cases: Vec<CaseItem>,
    pub managed_projects: Vec<ManagedProject>,
    pub project_search: String,
    pub pending_delete_project: Option<PathBuf>,
    pub gl_renderer: Arc<Mutex<GlBatchRenderer>>,
    pub config: EditorConfig,
    pub(crate) pending_export: Option<crate::pages::export_page::ExportTask>,
    pub updater: updater::UpdateManager,
    pub plugin_host: PluginHost,
    pub tutorial: TutorialSystem,
    pub onboarding: crate::pages::onboarding::OnboardingState,
    pub new_locale_code: String,
    pub new_locale_name: String,
    pub status_message: String,
}

impl SericApp {
    pub fn new() -> Self {
        let mut config = EditorConfig::load();
        config.language = crate::config::i18n::reload_locale_packs(&config.locale);
        let mut plugin_host = PluginHost::default();
        plugin_host.reload(&config.trusted_native_plugins);
        let mut tutorial = TutorialSystem::default();
        tutorial.reload_catalog(&plugin_host.plugins);
        tutorial.show_onboarding_modal = !config.onboarding_seen || !config.terms_accepted;

        let mut app = Self::from_catalogs(config, plugin_host, tutorial);
        app.refresh_project_manager();
        app
    }

    //使用已载入的插件与教程组装初始会话。
    fn from_catalogs(config: EditorConfig, plugin_host: PluginHost, tutorial: TutorialSystem) -> Self {
        let skeleton = templates::build_demo_full();

        let initial_mode = config.pages[config.active_page].mode;
        let initial_screen = if config.start_on_welcome {
            AppScreen::Start
        } else {
            AppScreen::Editor
        };
        let plugin_count = plugin_host.plugins.len();
        let status = config.language.text(
            "已加载「跃起挥斩」案例",
            "Loaded the Leaping Slash example",
        );

        let mut onboarding = crate::pages::onboarding::OnboardingState::default();
        onboarding.open(config.terms_accepted, false);

        let mut app = Self {
            document: DocumentState::new(skeleton, &config),
            scene: SceneState::default(),
            backup: BackupState::default(),
            save_prompt: None,
            exit_confirmed: false,
            asset_watch: asset_watch::AssetWatchState::default(),
            reference_image: crate::ui::viewport::reference_ui::ReferenceImageState::new(),
            audio: AudioRuntime::default(),
            cached_diagnostics: Vec::new(),
            selection: EditorSelection::new(),
            view: ViewportState::new(initial_mode),
            mesh: MeshTools::new(),
            physics: PhysicsTools::new(),
            panels: PanelState::new(initial_screen),
            pref_category: PrefCategory::General,
            capturing_shortcut: None,
            keymap_search: String::new(),
            keymap_filter_category: None,
            keymap_only_conflicts: false,
            cases: Vec::new(),
            managed_projects: Vec::new(),
            project_search: String::new(),
            pending_delete_project: None,
            gl_renderer: Arc::new(Mutex::new(GlBatchRenderer::default())),
            config,
            pending_export: None,
            updater: updater::UpdateManager::default(),
            plugin_host,
            tutorial,
            onboarding,
            new_locale_code: "es-ES".to_string(),
            new_locale_name: "Español".to_string(),
            status_message: format!("{status}（已载入 {plugin_count} 个插件）"),
        };
        app.backup.saved_revision = app.project_revision();
        app.select_single_bone(10);
        app.mesh.weight_paint_bone = app.selection.selected_bone;
        app.panels.export_state.sync_from_app(
            &app.document.skeleton.name,
            app.config.default_fps,
            app.config.export_resolution,
            app.config.atlas_padding,
            app.document.instance.current_animation,
        );
        app
    }

    // 支持通过命令行参数直接打开 .seric 或 .sericproj 工程包
    pub fn new_with_startup(ctx: &egui::Context, startup_path: Option<PathBuf>) -> Self {
        let mut app = Self::new();
        if let Some(path) = startup_path {
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sericproj"))
                || (path.is_dir() && path.join("project.seric").is_file())
            {
                if app.open_package_confirmed(ctx, &path) && app.document.instance.current_animation.is_some() {
                    app.document.playing = true;
                }
            } else if path.is_file() {
                app.open_file_confirmed(ctx, &path);
            }
        }
        if app.config.auto_check_updates {
            app.check_for_updates(false);
        }
        app
    }

    // 触发基于 Git 仓库的后台版本检查（manual=false 时静默检查，仅发现未跳过新版本时弹窗）
    pub fn check_for_updates(&mut self, manual: bool) {
        let repo = self.config.update_repo_url.clone();
        self.updater.start_check(&repo, manual);
    }

    pub fn active_page(&self) -> &WorkspacePage {
        &self.config.pages[self.config.active_page]
    }

    // 记录当前帧界面控件锚点，供教程焦点模式精准定位
    pub fn record_tutorial_target(&mut self, id: &'static str, rect: egui::Rect) {
        self.tutorial.record_target(id, rect);
    }

    // 记录展开下拉菜单内部子项的精确矩形（菜单打开时直接高亮子项且不盖暗幕）
    pub fn record_tutorial_menu_item_target(&mut self, id: &'static str, rect: egui::Rect) {
        self.tutorial.record_menu_item_target(id, rect);
    }

    // 返回当前允许绘制的教程高亮区域 ID（打开任何弹窗或教程目录时自动隐藏避免穿透）
    pub fn tutorial_highlight_target(&self) -> Option<&str> {
        if self.tutorial.show_hub
            || self.tutorial.show_onboarding_modal
            || self.tutorial.pending_fullscreen_chapter.is_some()
            || self.panels.show_projects_window
            || self.panels.show_export_window
            || self.panels.show_texture_tool_window
            || self.panels.show_diagnostics_window
            || self.view.auto_mesh.is_some()
            || self.document.curve_editor.open_window
        {
            return None;
        }
        let target = self.tutorial.active_highlight_target()?;
        if self.panels.show_lipsync_window
            && !matches!(
                target,
                "btn_lipsync_demo_audio" | "btn_lipsync_generate" | "btn_lipsync_play"
            )
        {
            return None;
        }
        Some(target)
    }

    //刷新用户工程和示例目录，并在状态栏显示读取失败的原因。
    pub fn refresh_project_manager(&mut self) {
        match project_manager::scan_projects(Path::new(&self.config.projects_root)) {
            Ok(projects) => self.managed_projects = projects,
            Err(error) => {
                self.managed_projects.clear();
                self.status_message = error;
            }
        }
        self.cases = start_page::scan_case_gallery(self.config.language);
    }

    // 创建一个仅含根骨骼与空动画的干净空白工程
    pub fn create_blank_project(&mut self, ctx: &egui::Context) {
        let mut skel = SkeletonData {
            name: self.config.language.text("新建工程", "Untitled Project").to_string(),
            bones: vec![BoneData {
                name: "根骨骼".to_string(),
                parent: None,
                length: 48.0,
                inherit: InheritMode::Normal,
                setup: BonePose::default(),
                control: None,
            }],
            slots: Vec::new(),
            animations: vec![Animation {
                name: "默认动画".to_string(),
                duration: 2.0,
                bone_tracks: Vec::new(),
                slot_tracks: Vec::new(),
                deform_tracks: Vec::new(),
                ik_tracks: Vec::new(),
                transform_tracks: Vec::new(),
                path_tracks: Vec::new(),
                physics_tracks: Vec::new(),
                particle_tracks: Vec::new(),
                trail_tracks: Vec::new(),
                blend_pad_tracks: Vec::new(),
                draw_order: Vec::new(),
                events: Vec::new(),
            }],
            skins: Vec::new(),
            constraints: Vec::new(),
            textures: Vec::new(),
            draw_order_groups: Vec::new(),
            hierarchy_groups: Vec::new(),
            control_pins: Vec::new(),
            audio_tracks: Vec::new(),
            blend_pads: Vec::new(),
            state_machine: None,
            auto_mesh_settings: Default::default(),
            update_order: Vec::new(),
            topology_revision: 0,
        };
        let _ = compile_skeleton(&mut skel);
        self.replace_skeleton(ctx, skel, "已创建空白工程".to_string());
    }

    //确认切换后再创建模板和设置默认选区。
    pub fn open_template_project(&mut self, ctx: &egui::Context, preset: SandboxPreset) {
        self.with_save_confirmation(ctx, move |app, ctx| app.load_template(ctx, preset));
    }

    //按模板选择合适的编辑模式。
    fn load_template(&mut self, ctx: &egui::Context, preset: SandboxPreset) {
        let skel = templates::build_template_skeleton(preset, self.config.language);
        let name = skel.name.clone();
        self.replace_confirmed(ctx, skel, format!("已从模版创建：{name}"), None);
        if self.document.skeleton.bones.len() > 1 {
            self.select_single_bone(1);
        }
        if !self.document.skeleton.slots.is_empty() {
            self.selection.selected_slot = Some(0);
            self.selection.selected_slots = vec![0];
        }
        match preset {
            SandboxPreset::DemoFull | SandboxPreset::PhysicsPortrait => {
                self.set_work_mode(WorkMode::Animate);
                self.document.playing = true;
            }
            SandboxPreset::MeshPractice => {
                self.set_work_mode(WorkMode::MeshEdit);
            }
            _ => {
                self.set_work_mode(WorkMode::Setup);
            }
        }
        self.fit_camera_to_skeleton();
        self.panels.screen = AppScreen::Editor;
    }

    pub fn active_page_mut(&mut self) -> &mut WorkspacePage {
        let idx = self.config.active_page;
        &mut self.config.pages[idx]
    }

    // 跳转到指定属性编辑专页，并确保停靠树中的属性或约束区域处于激活可见状态
    pub fn open_property_tab(&mut self, tab: PropertyTab) {
        self.panels.prop_tab = tab;
        let page = self.active_page_mut();
        let tree = page.ensure_dock_layout();
        let had_props = tree.contains_kind(crate::config::dock::EditorAreaKind::Properties);
        tree.focus_or_open_kind(crate::config::dock::EditorAreaKind::Properties);
        page.sync_flags_from_dock();
        if !had_props {
            self.save_config();
        }
    }

    // 切换当前界面语言包（支持 "auto" 自适应系统语言或任意外部语言代码）
    pub fn set_locale(&mut self, locale_code: &str) {
        self.config.locale = locale_code.to_string();
        self.config.language = crate::config::i18n::select_locale(&self.config.locale);
        self.save_config();
        let active_name = crate::config::i18n::active_pack_info()
            .map(|p| format!("{} ({})", p.name, p.code))
            .unwrap_or_else(|| self.config.locale.clone());
        self.status_message = if self.config.locale.eq_ignore_ascii_case("auto") {
            format!("语言已设为自适应系统 → {active_name}")
        } else {
            format!("已切换语言包：{active_name}")
        };
    }

    // 热重载外部 locales/*.json 语言包目录
    pub fn reload_locales(&mut self) {
        self.config.language = crate::config::i18n::reload_locale_packs(&self.config.locale);
        let count = crate::config::i18n::installed_packs().len();
        self.status_message = format!("已热重载语言包目录（共 {count} 套语言包）");
    }

    //同一工程重新打开面板时保留导出参数。
    pub fn open_export_window(&mut self) {
        self.panels.show_export_window = true;
    }

    // 弹出「导出中心」并直接定位到指定导出格式（用于文件菜单各格式快捷入口）
    pub fn open_export_window_for(&mut self, target: crate::pages::export_page::ExportTarget) {
        self.open_export_window();
        self.panels.export_state.target = target;
        self.panels.export_state.last_result = None;
    }

    // 弹出「偏好设置」悬浮窗口（可选直接定位分类页）
    pub fn open_preferences_window(&mut self, cat: Option<PrefCategory>) {
        if let Some(c) = cat {
            self.pref_category = c;
        }
        self.panels.show_preferences_window = true;
    }

    // 弹出「工程管理」悬浮窗口并刷新工程列表
    pub fn open_projects_window(&mut self) {
        self.refresh_project_manager();
        self.panels.show_projects_window = true;
    }

    // 开关独立曲线编辑器弹出窗口
    pub fn toggle_curve_window(&mut self) {
        self.document.curve_editor.open_window = !self.document.curve_editor.open_window;
        if self.document.curve_editor.open_window {
            crate::ui::curve_editor::focus_keyed_bone_if_empty(self);
            self.document.curve_editor.needs_auto_fit = true;
        }
    }

    // 弹出「纹理打包器 / 解包器」悬浮窗口并切到指定页签
    pub fn open_texture_tool(&mut self, tab: TextureToolTab) {
        self.panels.texture_tool.tab = tab;
        self.panels.show_texture_tool_window = true;
    }

    // 刷新当前工程的健康体检结果
    pub fn refresh_diagnostics(&mut self) {
        self.cached_diagnostics = seric_core::audit_skeleton(&self.document.skeleton);
    }

    // 打开集中工程诊断与修复面板并自动执行一次体检
    pub fn open_diagnostics_window(&mut self) {
        self.refresh_diagnostics();
        self.panels.show_diagnostics_window = true;
        self.tutorial.push_event("open_diagnostics");
    }

    // 修复单条诊断问题并自动重新体检
    pub fn repair_single_diagnostic(&mut self, issue_idx: usize) {
        let Some(issue) = self.cached_diagnostics.get(issue_idx).cloned() else {
            return;
        };
        let Some(fix) = issue.fix else {
            return;
        };
        self.push_history_snapshot();
        if seric_core::repair_issue(&mut self.document.skeleton, &fix) {
            if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
                self.status_message = format!("修复后校验异常：{err}");
                return;
            }
            self.refresh_pose();
            self.refresh_diagnostics();
            self.tutorial.push_event("repair_diagnostics");
            self.status_message = format!("已修复：{}", issue.title);
        }
    }

    // 一键修复当前工程中全部可自动处理的问题
    pub fn repair_all_diagnostics(&mut self) {
        self.push_history_snapshot();
        let fixed = seric_core::repair_skeleton(&mut self.document.skeleton);
        self.refresh_pose();
        self.refresh_diagnostics();
        self.tutorial.push_event("repair_diagnostics");
        self.status_message = if fixed > 0 {
            format!("工程体检修复完成：共自动修复 {fixed} 项问题")
        } else {
            "当前工程没有可自动修复的问题".to_string()
        };
    }

    // 获取当前严格隔离的工作模式（装配 / 动画 / 网格编辑 / 权重绘制）
    pub fn work_mode(&self) -> WorkMode {
        if self.mesh.mesh_edit_mode {
            if self.mesh.mesh_tool == MeshEditTool::WeightPaint {
                WorkMode::WeightPaint
            } else {
                WorkMode::MeshEdit
            }
        } else if self.view.mode == EditorMode::Setup {
            WorkMode::Setup
        } else {
            WorkMode::Animate
        }
    }

    // 判断是否处于动画模式内部的变形帧子模式（不脱离动画模式直接编辑与 K 网格 FFD）
    pub fn is_animate_deform_active(&self) -> bool {
        self.work_mode() == WorkMode::Animate && self.view.anim_deform_mode
    }

    // 判断当前视口是否显示并交互网格覆盖层（图像编辑、权重绘制或动画变形帧子模式）
    pub fn is_mesh_viewport_active(&self) -> bool {
        self.mesh.mesh_edit_mode || self.is_animate_deform_active()
    }

    // 切换装配/动画基础模式，并自动退出网格编辑或权重子模式、按需同步时间轴显隐
    pub fn switch_editor_mode(&mut self, mode: EditorMode) {
        if self.view.modal_transform.is_some() {
            crate::ui::viewport::modal_transform::cancel_modal_transform(self);
        }
        self.view.path_draw = None;
        let prev_animate = self.work_mode() == WorkMode::Animate;
        let was_mesh = self.mesh.mesh_edit_mode;
        self.mesh.mesh_edit_mode = false;
        self.view.mode = mode;
        if mode == EditorMode::Setup {
            self.view.anim_deform_mode = false;
            self.document.playing = false;
            self.clear_pending_manual_edits();
        }
        let next_animate = mode == EditorMode::Animate;
        if prev_animate != next_animate {
            self.sync_timeline_for_mode(next_animate);
        }
        if was_mesh {
            self.clear_mesh_interactive_drafts();
            self.rebuild_render_data();
        }
        self.refresh_pose();
    }

    // 切换进出动画模式时按需展开或收起时间轴（不打断用户在同模式内手动调整的时间轴显隐）
    fn sync_timeline_for_mode(&mut self, animate_mode: bool) {
        let page = self.active_page_mut();
        page.mode = if animate_mode {
            EditorMode::Animate
        } else {
            EditorMode::Setup
        };
        let tree = page.ensure_dock_layout();
        let has_timeline = tree.contains_kind(crate::config::dock::EditorAreaKind::Timeline);
        if animate_mode && !has_timeline {
            tree.toggle_kind(crate::config::dock::EditorAreaKind::Timeline, true);
            page.sync_flags_from_dock();
        } else if !animate_mode && has_timeline {
            tree.toggle_kind(crate::config::dock::EditorAreaKind::Timeline, false);
            page.sync_flags_from_dock();
        }
    }

    // 切换至四大隔离模式之一，自动隔离视口交互、选中状态、时间轴与属性专页，并触发过渡动效
    pub fn set_work_mode(&mut self, target: WorkMode) {
        if self.view.modal_transform.is_some() {
            crate::ui::viewport::modal_transform::cancel_modal_transform(self);
        }
        self.view.path_draw = None;
        let prev_animate = self.work_mode() == WorkMode::Animate;
        if self.work_mode() != target {
            self.view.mode_switch_pulse = 1.0;
        }
        self.view.box_select_start = None;
        self.mesh.mesh_box_select_start = None;
        self.mesh.weight_gradient_drag = None;
        self.clear_mesh_interactive_drafts();
        match target {
            WorkMode::Setup => {
                self.mesh.mesh_edit_mode = false;
                self.view.anim_deform_mode = false;
                self.view.mode = EditorMode::Setup;
                self.document.playing = false;
                if prev_animate {
                    self.sync_timeline_for_mode(false);
                }
                self.clear_pending_manual_edits();
                self.refresh_pose();
                self.status_message = "当前模式：物体模式 (Object)".to_string();
            }
            WorkMode::Animate => {
                self.mesh.mesh_edit_mode = false;
                self.view.anim_deform_mode = false;
                self.view.mode = EditorMode::Animate;
                if !prev_animate {
                    self.sync_timeline_for_mode(true);
                }
                self.refresh_pose();
                self.status_message = "当前模式：动画模式 (Animate)".to_string();
            }
            WorkMode::MeshEdit => {
                let Some(slot_idx) = self.selected_editable_image_slot() else {
                    self.status_message = "请先在视口或大纲中选中一张图像，再进入编辑模式".to_string();
                    return;
                };
                if !self.selection.selected_slots.contains(&slot_idx) {
                    self.selection.selected_slots = vec![slot_idx];
                }
                self.view.mode = EditorMode::Setup;
                self.view.anim_deform_mode = false;
                self.mesh.mesh_edit_mode = true;
                self.mesh.show_mesh_wireframe = true;
                if matches!(
                    self.mesh.mesh_tool,
                    MeshEditTool::WeightPaint | MeshEditTool::LatticeDeform | MeshEditTool::ControlPoints
                ) {
                    self.mesh.mesh_tool = MeshEditTool::MoveVertex;
                }
                self.document.playing = false;
                if prev_animate {
                    self.sync_timeline_for_mode(false);
                }
                self.clear_pending_manual_edits();
                self.open_property_tab(PropertyTab::Slot);
                self.refresh_pose();
                self.rebuild_render_data();
                let slot_name = self.document.skeleton.slots[slot_idx].name.clone();
                let stats_text = self
                    .image_subdiv_summary(slot_idx)
                    .map(|s| format!(" · {}", s.label()))
                    .unwrap_or_default();
                self.status_message = format!(
                    "当前模式：编辑模式 · '{slot_name}'{stats_text}（调整顶点与轮廓不变形原图；制作变形动画请切至动画模式）"
                );
            }
            WorkMode::WeightPaint => {
                let bone_idx = self
                    .selection.selected_bone
                    .min(self.document.skeleton.bones.len().saturating_sub(1));
                self.mesh.weight_paint_bone = bone_idx;
                self.view.anim_deform_mode = false;
                self.mesh.show_mesh_wireframe = true;
                self.select_skinning_targets_for_bone(bone_idx, true);
                self.mesh.mesh_edit_mode = true;
                self.mesh.mesh_tool = MeshEditTool::WeightPaint;
                self.document.playing = false;
                if prev_animate {
                    self.sync_timeline_for_mode(false);
                }
                self.open_property_tab(PropertyTab::Slot);
                self.rebuild_render_data();
                self.status_message = format!(
                    "当前模式：权重模式 · 目标骨 '{}'（D 点绑硬权重 / V 选点 / 1-7/E 笔刷与橡皮擦 / K 切刀）",
                    self.document.skeleton
                        .bones
                        .get(self.mesh.weight_paint_bone)
                        .map(|b| b.name.as_str())
                        .unwrap_or("-")
                );
            }
        }
    }

    // 返回当前明确选中且可进入编辑模式的图像插槽（矩形图或网格；未选图像时返回 None）
    pub fn selected_editable_image_slot(&self) -> Option<usize> {
        let si = self
            .selection
            .selected_slot
            .filter(|&i| i < self.document.skeleton.slots.len())?;
        matches!(
            self.document.attachment(si),
            Some(seric_core::Attachment::Region(_) | seric_core::Attachment::Mesh(_))
        )
        .then_some(si)
    }

    // 检查是否允许进入图像编辑模式（Blender 风格：必须先选中一张图像）
    pub fn can_enter_edit_mode(&self) -> bool {
        self.selected_editable_image_slot().is_some()
    }

    // 读取指定骨骼在当前工作模式下的可编辑局部姿态（物体模式读初始姿态，动画模式读挂起修改或当前帧输入）
    pub fn editable_pose(&self, bone_idx: usize) -> seric_core::BonePose {
        match self.view.mode {
            EditorMode::Setup => self.document.skeleton.bones[bone_idx].setup,
            EditorMode::Animate => self
                .document
                .pending_manual_poses
                .get(&bone_idx)
                .copied()
                .unwrap_or_else(|| self.document.instance.input_poses()[bone_idx]),
        }
    }

    // 查找与指定骨骼关联的全部网格插槽（先匹配权重引用或直接挂接，再回退子骨链）
    pub fn find_meshes_for_bone(&self, bone_idx: usize) -> Vec<usize> {
        let slots = &self.document.skeleton.slots;
        let is_weighted_to = |m: &seric_core::MeshAttachment, b: usize| {
            m.weights
                .iter()
                .any(|list| list.iter().any(|bw| bw.bone_index == b && bw.weight > 1e-3))
        };
        let mut direct = Vec::new();
        for (si, slot) in slots.iter().enumerate() {
            if let Some(seric_core::Attachment::Mesh(m)) = self.document.attachment(si)
                && (slot.bone_index == bone_idx || is_weighted_to(m, bone_idx))
            {
                direct.push(si);
            }
        }
        if !direct.is_empty() {
            return direct;
        }
        let mut subtree = vec![bone_idx];
        for &b in &self.document.skeleton.update_order {
            if b != bone_idx
                && self.document.skeleton.bones[b]
                    .parent
                    .is_some_and(|p| subtree.contains(&p))
            {
                subtree.push(b);
            }
        }
        let mut sub_meshes = Vec::new();
        for (si, slot) in slots.iter().enumerate() {
            if let Some(seric_core::Attachment::Mesh(m)) = self.document.attachment(si)
                && (subtree.contains(&slot.bone_index)
                    || subtree.iter().any(|&b| is_weighted_to(m, b)))
            {
                sub_meshes.push(si);
            }
        }
        sub_meshes
    }

    // 查找直接挂接在指定骨骼下、尚未转为网格的矩形图像插槽
    pub fn find_region_slots_for_bone(&self, bone_idx: usize) -> Vec<usize> {
        self.document
            .skeleton
            .slots
            .iter()
            .enumerate()
            .filter_map(|(si, slot)| {
                (slot.bone_index == bone_idx
                    && matches!(self.document.attachment(si), Some(seric_core::Attachment::Region(_))))
                .then_some(si)
            })
            .collect()
    }

    // 按当前选中骨骼锁定蒙皮目标网格或待转网格图像，确保立即显示对应线框
    pub fn select_skinning_targets_for_bone(&mut self, bone_idx: usize, keep_multi_meshes: bool) {
        let prev_slot = self.selection.selected_slot;
        let is_mesh = |i: usize| matches!(self.document.attachment(i), Some(seric_core::Attachment::Mesh(_)));
        if keep_multi_meshes {
            let cur_meshes = self.target_mesh_slots();
            if cur_meshes.len() >= 2 {
                if !self.selection.selected_slot.is_some_and(|s| cur_meshes.contains(&s)) {
                    self.selection.selected_slot = Some(cur_meshes[0]);
                }
                self.selection.selected_slots = cur_meshes;
                return;
            }
        }
        let bone_meshes = self.find_meshes_for_bone(bone_idx);
        if !bone_meshes.is_empty() {
            let primary = prev_slot.filter(|s| bone_meshes.contains(s)).unwrap_or(bone_meshes[0]);
            self.selection.selected_slot = Some(primary);
            self.selection.selected_slots = bone_meshes;
        } else {
            let bone_regions = self.find_region_slots_for_bone(bone_idx);
            if let Some(&ri) = bone_regions.first() {
                self.selection.selected_slot = Some(ri);
                self.selection.selected_slots = vec![ri];
            } else if let Some(si) = prev_slot.filter(|&i| i < self.document.skeleton.slots.len() && is_mesh(i)) {
                self.selection.selected_slot = Some(si);
                self.selection.selected_slots = vec![si];
            } else {
                self.ensure_mesh_or_slot_selected();
            }
        }
        if self.selection.selected_slot != prev_slot {
            self.mesh.selected_mesh_vertex = None;
            self.mesh.mesh_selected_vertices.clear();
        }
    }

    // 在蒙皮模式中切换目标权重骨，同步骨骼高亮且保持当前蒙皮网格选区不被清空
    pub fn select_weight_bone(&mut self, bone_idx: usize) {
        if bone_idx >= self.document.skeleton.bones.len() {
            return;
        }
        self.mesh.weight_paint_bone = bone_idx;
        self.selection.selected_bone = bone_idx;
        self.selection.selected_bones = vec![bone_idx];
        if self.selection.selected_slot.is_none() {
            self.select_skinning_targets_for_bone(bone_idx, false);
        }
        self.status_message = format!("蒙皮目标骨已切换为 '{}'", self.document.skeleton.bones[bone_idx].name);
    }

    // 在保留当前多选骨骼组的前提下切换主活动权重骨（便于在多骨组内逐骨检查与修刷热力图）
    pub fn focus_weight_bone_in_group(&mut self, bone_idx: usize) {
        if bone_idx >= self.document.skeleton.bones.len() {
            return;
        }
        self.mesh.weight_paint_bone = bone_idx;
        self.selection.selected_bone = bone_idx;
        if !self.selection.selected_bones.contains(&bone_idx) {
            self.selection.selected_bones.push(bone_idx);
        }
        self.status_message = format!(
            "主权重骨已切为 '{}'（保留当前 {} 根多选骨骼）",
            self.document.skeleton.bones[bone_idx].name,
            self.selection.selected_bones.len()
        );
    }

    // 在蒙皮模式中切换活动网格插槽，不破坏当前蒙皮目标骨骼
    pub fn select_skinning_slot(&mut self, slot_idx: usize) {
        if slot_idx >= self.document.skeleton.slots.len() {
            return;
        }
        if self.selection.selected_slot != Some(slot_idx) {
            self.mesh.selected_mesh_vertex = None;
            self.mesh.mesh_selected_vertices.clear();
        }
        self.selection.selected_slot = Some(slot_idx);
        self.selection.selected_slots = vec![slot_idx];
        self.rebuild_render_data();
    }

    fn ensure_mesh_or_slot_selected(&mut self) {
        let slots = &self.document.skeleton.slots;
        let is_mesh = |i: usize| matches!(self.document.attachment(i), Some(seric_core::Attachment::Mesh(_)));
        if let Some(si) = self.selection.selected_slot.filter(|&i| i < slots.len() && is_mesh(i)) {
            if !self.selection.selected_slots.contains(&si) {
                self.selection.selected_slots = vec![si];
            }
            return;
        }
        let any_mesh = (0..slots.len()).find(|&i| slots[i].bone_index == self.selection.selected_bone && is_mesh(i))
            .or_else(|| (0..slots.len()).find(|&i| is_mesh(i)));
        if let Some(si) = any_mesh {
            self.selection.selected_slot = Some(si);
            self.selection.selected_slots = vec![si];
        } else if self.selection.selected_slot.is_none() && !self.document.skeleton.slots.is_empty() {
            let bone_slot = self
                .document.skeleton
                .slots
                .iter()
                .position(|s| s.bone_index == self.selection.selected_bone)
                .unwrap_or(0);
            self.selection.selected_slot = Some(bone_slot);
            self.selection.selected_slots = vec![bone_slot];
        }
    }

    pub fn save_config(&mut self) {
        let config = if let Some(original) = &mut self.tutorial.sandbox_backup {
            original.config.completed_tutorials.clone_from(&self.config.completed_tutorials);
            original.config.onboarding_seen = self.config.onboarding_seen;
            original.config.terms_accepted = self.config.terms_accepted;
            &original.config
        } else {
            &self.config
        };
        let mut local;
        let config = if self.backup.using_project_layout && let Some(layout) = &self.backup.workspace {
            local = config.clone();
            local.swap_workspace(&mut layout.clone());
            &local
        } else {
            config
        };
        if let Err(err) = config.save() {
            self.status_message = err;
        }
    }

    // 从菜单或设置中重新打开首次启动向导与服务条款面板
    pub fn open_onboarding_wizard(&mut self) {
        self.onboarding.open(self.config.terms_accepted, true);
        self.tutorial.show_onboarding_modal = true;
    }

    pub fn reload_plugins(&mut self) {
        self.plugin_host.reload(&self.config.trusted_native_plugins);
        self.tutorial.reload_catalog(&self.plugin_host.plugins);
        let n = self.plugin_host.plugins.len();
        let e = self.plugin_host.errors.len();
        self.status_message = if e == 0 {
            format!("已重新扫描插件：成功加载 {n} 个")
        } else {
            format!("插件扫描完成：加载 {n} 个，{e} 个告警")
        };
    }

    // 调用指定插件动作，并在插件返回更新工程或动态 UI 指令时自动校验与应用
    pub fn run_plugin_action(&mut self, plugin_idx: usize, action_id: &str) {
        self.run_plugin_action_from(plugin_idx, action_id, None);
    }

    // 带 UI 来源标识执行插件动作（透传持久化控件状态并应用返回的 ui_ops）
    pub fn run_plugin_action_from(
        &mut self,
        plugin_idx: usize,
        action_id: &str,
        ui_source: Option<String>,
    ) {
        let project_json = match to_json_string(&self.document.skeleton) {
            Ok(j) => j,
            Err(err) => {
                self.status_message = err;
                return;
            }
        };
        let ui_state = self
            .plugin_host
            .plugins
            .get(plugin_idx)
            .map(|p| p.ui_values.clone())
            .unwrap_or_default();
        let req = PluginRequest {
            action_id: action_id.to_string(),
            locale: self.config.language.locale_code().to_string(),
            selected_bone: self.selection.selected_bone,
            current_time: self.document.instance.time,
            project_json,
            ui_state,
            ui_source,
        };
        self.status_message = match self.plugin_host.start(plugin_idx, req, self.document.skeleton.topology_revision, self.tutorial.sandbox_backup.is_some()) {
            Ok(()) => format!("正在执行插件操作 {action_id}"),
            Err(e) => e,
        };
    }

    //在界面线程接收插件操作，编辑或切换工程后丢弃过时结果。
    pub fn poll_plugin_action(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        let Some(pending) = &self.plugin_host.pending else { return; };
        let plugin_idx = pending.plugin;
        let received = pending.result.try_recv();
        if matches!(received, Err(TryRecvError::Empty)) && pending.started.elapsed() < std::time::Duration::from_secs(25) {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
            return;
        }
        let same_document = pending.revision == self.document.skeleton.topology_revision
            && pending.sandbox == self.tutorial.sandbox_backup.is_some();
        let action_id = pending.action_id.clone();
        self.plugin_host.pending = None;
        let (source, reply) = match received {
            Ok(value) => value,
            Err(TryRecvError::Empty) => { self.status_message = "插件执行超时，已放弃本次结果".into(); return; }
            Err(TryRecvError::Disconnected) => { self.status_message = "插件工作线程已中断".into(); return; }
        };
        let resp = match reply {
            Ok(resp) => resp,
            Err(err) => { self.status_message = format!("插件运行错误：{err}"); return; }
        };
        if !same_document || (resp.updated_project_json.is_some() && !to_json_string(&self.document.skeleton).is_ok_and(|current| current == source)) {
            self.status_message = "工程已切换或编辑，插件结果未应用".into();
            return;
        }
        if !resp.ok {
            self.status_message = format!("插件执行失败: {}", resp.message);
            return;
        }
        if let Some(json) = resp.updated_project_json {
            let skel = match from_json_str(&json) {
                Ok(skel) => skel,
                Err(err) => {
                    self.status_message = format!("插件返回的工程无效：{err}");
                    return;
                }
            };
            let appended = skel.animations.len() > self.document.skeleton.animations.len();
            let target = if appended { skel.animations.len().checked_sub(1) } else { self.document.instance.current_animation };
            self.push_history_snapshot();
            self.document.skeleton = skel;
            self.sync_document(target, format!("插件完成：{}", resp.message));
        } else {
            self.status_message = resp.message;
        }
        if let Some(plugin) = self.plugin_host.plugins.get_mut(plugin_idx) {
            plugin.apply_ui_ops(resp.ui_ops);
            if self.tutorial.active.is_some() {
                self.tutorial.push_event(format!("plugin_action:{}:{action_id}", plugin.manifest.id));
                self.tutorial.push_event(format!("plugin_action:{action_id}"));
                self.tutorial.push_event("plugin_action_any");
            }
        }
    }

    pub fn current_duration(&self) -> f32 {
        self.document.instance
            .current_animation
            .and_then(|i| self.document.skeleton.animations.get(i))
            .map(|a| a.duration.max(0.1))
            .unwrap_or(1.0)
    }

    pub fn push_history_snapshot(&mut self) {
        self.document.history.record(self.document.skeleton.clone());
    }

    pub fn select_slot_of_bone(&mut self, bone_idx: usize) {
        self.selection.selected_slot = self
            .document.skeleton
            .slots
            .iter()
            .position(|s| s.bone_index == bone_idx);
    }

    pub fn refresh_pose(&mut self) {
        self.refresh_pose_with_dt(0.0);
    }

    pub fn refresh_pose_with_dt(&mut self, dt: f32) {
        match self.view.mode {
            EditorMode::Setup => {
                self.document.instance.reset_to_setup_pose(&self.document.skeleton);
                self.document.instance.update_world_transforms_with_dt(&self.document.skeleton, dt);
            }
            EditorMode::Animate => {
                self.document.instance.apply_animation(&self.document.skeleton);
                for (&bone_idx, &pose) in &self.document.pending_manual_poses {
                    if bone_idx < self.document.instance.local_poses.len() {
                        self.document.instance.local_poses[bone_idx] = pose;
                    }
                }
                self.document.instance.update_world_transforms_with_dt(&self.document.skeleton, dt);
            }
        }
        self.rebuild_render_data();
    }

    // 根据当前骨架渲染顶点包围盒自动居中并匹配视口缩放
    pub fn fit_camera_to_skeleton(&mut self) {
        self.tutorial.push_event("fit_camera");
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for v in self.document.instance.vertices.iter() {
            min_x = min_x.min(v.x);
            max_x = max_x.max(v.x);
            min_y = min_y.min(v.y);
            max_y = max_y.max(v.y);
        }
        if !min_x.is_finite() || (max_x - min_x) < 2.0 || (max_y - min_y) < 2.0 {
            self.view.pan = egui::Vec2::new(0.0, 32.0);
            self.view.zoom = 1.55;
            return;
        }
        let span = (max_x - min_x).max(max_y - min_y).max(32.0);
        // 留出充足四周画布呼吸空间，同时兼容 400px 战斗小人与 2000px+ 动态立绘
        let zoom = (380.0 / span).clamp(0.12, 2.4);
        let mid_x = (min_x + max_x) * 0.5;
        let mid_y = (min_y + max_y) * 0.5;
        self.view.zoom = zoom;
        self.view.pan = egui::Vec2::new(-mid_x * zoom, mid_y * zoom);
    }

    //先确认当前工程的保存选择，再接管新骨架。
    pub fn replace_skeleton(&mut self, ctx: &egui::Context, data: SkeletonData, msg: String) {
        self.with_save_confirmation(ctx, move |app, ctx| {
            app.replace_confirmed(ctx, data, msg, None);
        });
    }

    //恢复备份时保留恢复前的快照，普通切换沿用自动备份设置。
    pub(crate) fn replace_confirmed(&mut self, ctx: &egui::Context, data: SkeletonData, msg: String, required_backup: Option<&str>) {
        let tag = required_backup.or(self.config.auto_backup_enabled.then_some("before-switch"));
        if let Some(tag) = tag && self.has_unsaved_changes()
            && let Err(error) = backup::create_backup_now(self, tag)
        {
            self.backup.last_backup_note = format!("切换前备份失败：{error}");
        }
        if self.backup.using_project_layout { self.toggle_project_workspace(); }
        self.stop_audio_playback();
        self.asset_watch.reset();
        self.panels.retarget = Default::default();
        self.panels.state_machine_playtest = false;
        self.document.playing = false;
        self.panels.screen = AppScreen::Editor;
        self.panels.show_projects_window = false;
        self.scene = SceneState::default();
        self.audio = AudioRuntime::default();
        self.document.textures.clear();
        let errs = self.document.textures.sync_from_skeleton(&data.textures);
        self.document.instance = SkeletonInstance::new(&data);
        self.document.skeleton = data;
        self.document.id = DocumentState::next_id();
        self.document.history.clear();
        self.document.dopesheet = Default::default();
        self.document.bone_clipboard = Default::default();
        self.document.slot_clipboard = Default::default();
        self.document.copied_pose = None;
        self.backup.reset_for_new_skeleton();
        self.backup.saved_revision = self.project_revision();
        self.selection.collapsed_bones.clear();
        self.selection.outliner_search.clear();
        self.selection.outliner_scroll_to_selection = false;
        self.selection.hidden_bones.clear();
        self.selection.hidden_slots.clear();
        self.selection.selected_bone = 0;
        self.selection.selected_bones = vec![0];
        self.selection.selected_slots.clear();
        self.mesh.weight_paint_bone = 0;
        self.mesh.selected_mesh_vertex = None;
        self.document.curve_editor.reset_for_new_skeleton();
        self.clear_pending_manual_edits();
        self.view.active_ik_redirect = None;
        self.view.active_gizmo_axis = None;
        self.view.box_select_start = None;
        self.view.rotate_drag_prev_angle = None;
        self.view.modal_transform = None;
        self.view.bone_extrude = None;
        self.view.bone_subdivide = None;
        self.view.mesh_subdivide = None;
        self.view.auto_mesh = None;
        self.view.viewport_context_menu = None;
        self.panels.lipsync.initialized = false;
        self.select_slot_of_bone(0);
        self.refresh_pose();
        self.fit_camera_to_skeleton();
        self.panels.export_state = Default::default();
        self.panels.export_state.sync_from_app(
            &self.document.skeleton.name,
            self.config.default_fps,
            self.config.export_resolution,
            self.config.atlas_padding,
            self.document.instance.current_animation,
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "丝线 · Seric — {}",
            self.document.skeleton.name
        )));
        self.status_message = if errs.is_empty() {
            msg
        } else {
            format!("{msg}（部分贴图未找到: {}）", errs[0])
        };
    }

    // 系统原生文件对话框返回后清理残留的菜单/控件焦点并归还视口输入，防止 Ctrl+Z 等快捷键被截断
    pub(crate) fn reset_focus_after_dialog(ctx: &egui::Context) {
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
            m.close_popup();
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    //同步同一工程的编辑结果，保留撤销栈并清除失效的文档引用。
    pub fn sync_document(&mut self, requested: Option<usize>, message: String) {
        self.stop_audio_playback();
        self.asset_watch.reset();
        let doc = &mut self.document;
        let data = &doc.skeleton;
        let active = requested.filter(|&i| i < data.animations.len())
            .or_else(|| (!data.animations.is_empty()).then_some(0));
        let prev_time = doc.instance.time;
        let prev_loop = doc.instance.looping;
        let prev_skins: Vec<usize> = doc
            .instance
            .effective_skins()
            .iter()
            .copied()
            .filter(|&i| i < data.skins.len())
            .collect();
        let layout_changed = doc.instance.local_poses.len() != data.bones.len()
            || doc.instance.slot_states.len() != data.slots.len()
            || doc.instance.draw_order.len() != data.slots.len();
        if layout_changed {
            let mut next_inst = SkeletonInstance::new(data);
            next_inst.set_skins(data, &prev_skins);
            next_inst.set_animation(data, active, prev_loop);
            next_inst.time = active.map_or(0.0, |i| prev_time.clamp(0.0, data.animations[i].duration));
            doc.instance = next_inst;
        } else {
            let inst = &mut doc.instance;
            if active != inst.current_animation || inst.tracks.get(&0).map(|t| t.anim_index) != active {
                inst.set_animation(data, active, inst.looping);
            }
            inst.tracks.retain(|_, track| {
                let Some(anim) = data.animations.get(track.anim_index) else { return false };
                track.time = track.time.clamp(0.0, anim.duration);
                track.mix_from = None;
                true
            });
            inst.time = active.map_or(0.0, |i| inst.time.clamp(0.0, data.animations[i].duration));
            inst.active_skin = inst.active_skin.filter(|&i| i < data.skins.len());
            inst.active_skins.retain(|&i| i < data.skins.len());
            inst.skin_overrides.clear();
            inst.physics_states.clear();
        }
        let errors = doc.textures.sync_from_skeleton(&data.textures);
        doc.curve_editor.reset_for_new_skeleton();
        self.mesh.selected_mesh_vertex = None;
        self.mesh.mesh_selected_vertices.clear();
        self.view.modal_transform = None;
        self.view.bone_extrude = None;
        self.view.bone_subdivide = None;
        self.view.mesh_subdivide = None;
        self.view.auto_mesh = None;
        self.view.viewport_context_menu = None;
        self.panels.lipsync.initialized = false;
        self.sanitize_bone_selection();
        self.clear_pending_manual_edits();
        self.clear_mesh_interactive_drafts();
        self.refresh_pose();
        self.status_message = if errors.is_empty() { message } else { format!("{message}（{}）", errors.join("，")) };
    }

    //撤销和重做时，跟随整段动画的条目需要恢复对应结束时间。
    fn sync_history(&mut self, durations: Vec<f32>, message: &str) {
        let doc = &mut self.document;
        for (i, (old, clip)) in durations.into_iter().zip(&doc.skeleton.animations).enumerate() {
            if old != clip.duration {
                doc.instance.resize_clip(i, old, clip.duration, 1.0);
            }
        }
        self.panels.retarget = Default::default();
        let active = doc.instance.current_animation;
        self.sync_document(active, message.into());
    }

    //撤销本次工程编辑并同步当前动画和贴图。
    pub fn undo(&mut self) {
        let durations = self.document.skeleton.animations.iter().map(|a| a.duration).collect();
        if self.document.history.undo(&mut self.document.skeleton, &mut self.scene) {
            self.tutorial.push_event("undo");
            self.sync_history(durations, "已撤销上一步操作");
        }
    }

    pub fn redo(&mut self) {
        let durations = self.document.skeleton.animations.iter().map(|a| a.duration).collect();
        if self.document.history.redo(&mut self.document.skeleton, &mut self.scene) {
            self.sync_history(durations, "已重做操作");
        }
    }
}
