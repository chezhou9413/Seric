// 配置化教程目录加载器、安全沙箱备份与恢复及章节进度状态机

use super::confetti::ConfettiSystem;
use super::goals::{StepSnapshot, evaluate_goal};
use crate::app::templates;
use crate::app::{AppScreen, SericApp, WorkMode};
use crate::app::sandbox::SandboxBackup;
use crate::plugins::LoadedPlugin;
use eframe::egui;
use seric_plugin_api::{
    SandboxPreset, TutorialChapter, TutorialDemo, TutorialDifficulty, TutorialGoal,
    TutorialPackFile, TutorialStep,
};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

// 编译期嵌入 11 套官方交互 JSON 教程（离线单文件运行也能完整体验）
const BUILTIN_PACKS: &[&str] = &[
    include_str!("../../../../tutorials/01_getting_started.json"),
    include_str!("../../../../tutorials/02_rigging_and_precision.json"),
    include_str!("../../../../tutorials/03_keyframe_and_curves.json"),
    include_str!("../../../../tutorials/04_mesh_and_weights.json"),
    include_str!("../../../../tutorials/05_ik_and_physics.json"),
    include_str!("../../../../tutorials/06_pipeline_and_customize.json"),
    include_str!("../../../../tutorials/07_pro_rigging_and_skins.json"),
    include_str!("../../../../tutorials/08_scene_audio_and_delivery.json"),
    include_str!("../../../../tutorials/09_path_constraints.json"),
    include_str!("../../../../tutorials/10_vertex_ffd_animation.json"),
    include_str!("../../../../tutorials/11_audio_and_lipsync.json"),
];

// 教程章节来源标识
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TutorialSource {
    Builtin,
    External(PathBuf),
    Plugin(String),
}

// 教程中心中的单条目录项
#[derive(Debug, Clone)]
pub struct CatalogChapter {
    pub chapter: TutorialChapter,
    pub pack_name: String,
    pub author: String,
    pub source: TutorialSource,
}


// 当前正在进行的教学会话
pub struct ActiveTutorial {
    pub chapter: TutorialChapter,
    pub step_index: usize,
    pub baseline: StepSnapshot,
    pub completed: bool,
    pub hint_expanded: bool,
    pub step_guard_sec: f32,
}

// 编辑器全局教程与礼花子系统状态
pub struct TutorialSystem {
    pub tutorials_dir: PathBuf,
    pub catalog: Vec<CatalogChapter>,
    pub load_errors: Vec<String>,
    pub show_hub: bool,
    pub show_onboarding_modal: bool,
    pub pending_fullscreen_chapter: Option<String>,
    pub pending_fullscreen_wait_sec: f32,
    pub active: Option<ActiveTutorial>,
    pub sandbox_backup: Option<SandboxBackup>,
    pub confetti: ConfettiSystem,
    pub cheer_banner: Option<(String, f32)>,
    pub pending_events: Vec<String>,
    pub filter_category: Option<String>,
    pub new_pack_id: String,
    // 焦点聚光灯与动画示范开关及每帧目标追踪状态
    pub focus_mode: bool,
    pub show_demo_anim: bool,
    pub card_collapsed: bool,
    pub any_menu_open: bool,
    pub frame_targets: HashMap<String, egui::Rect>,
    pub menu_item_targets: HashMap<String, egui::Rect>,
    pub spotlight_rect: Option<egui::Rect>,
    pub spotlight_alpha: f32,
    pub step_card_rect: Option<egui::Rect>,
}

impl Default for TutorialSystem {
    fn default() -> Self {
        Self {
            tutorials_dir: resolve_tutorials_dir(),
            catalog: Vec::new(),
            load_errors: Vec::new(),
            show_hub: false,
            show_onboarding_modal: false,
            pending_fullscreen_chapter: None,
            pending_fullscreen_wait_sec: 0.0,
            active: None,
            sandbox_backup: None,
            confetti: ConfettiSystem::default(),
            cheer_banner: None,
            pending_events: Vec::new(),
            filter_category: None,
            new_pack_id: "my_custom_course".to_string(),
            focus_mode: true,
            show_demo_anim: false,
            card_collapsed: false,
            any_menu_open: false,
            frame_targets: HashMap::new(),
            menu_item_targets: HashMap::new(),
            spotlight_rect: None,
            spotlight_alpha: 0.0,
            step_card_rect: None,
        }
    }
}

// 定位外部 tutorials/ 教程目录
pub fn resolve_tutorials_dir() -> PathBuf {
    crate::platform::user_dir("tutorials")
}

impl TutorialSystem {
    // 合并加载：内嵌官方教程 -> 外部 tutorials/*.json 覆盖/扩展 -> 已加载插件自带教程
    pub fn reload_catalog(&mut self, plugins: &[LoadedPlugin]) {
        self.tutorials_dir = resolve_tutorials_dir();
        self.load_errors.clear();
        let mut by_id: BTreeMap<String, CatalogChapter> = BTreeMap::new();

        // 1. 内嵌官方基准教程
        for raw in BUILTIN_PACKS {
            if let Ok(pack) = serde_json::from_str::<TutorialPackFile>(raw) {
                for ch in pack.chapters {
                    by_id.insert(
                        ch.id.clone(),
                        CatalogChapter {
                            chapter: ch,
                            pack_name: pack.name.clone(),
                            author: pack.author.clone(),
                            source: TutorialSource::Builtin,
                        },
                    );
                }
            }
        }

        // 2. 扫描外部 tutorials/*.json（外部文件可新增或覆盖官方同 ID 章节）
        for path in crate::platform::resource_files("tutorials", &mut self.load_errors) {
            if !path.is_file()
                || !path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                continue;
            }
            match std::fs::read_to_string(&path)
                .map_err(|e| format!("读取教程 {} 失败: {e}", path.display()))
                .and_then(|txt| {
                    serde_json::from_str::<TutorialPackFile>(&txt)
                        .map_err(|e| format!("解析教程 {} 失败: {e}", path.display()))
                }) {
                Ok(pack) => {
                    for ch in pack.chapters {
                        if ch.id.trim().is_empty() || ch.steps.is_empty() { self.load_errors.push(format!("{} 的章节缺少 ID 或步骤", path.display())); continue; }
                        by_id.insert(
                            ch.id.clone(),
                            CatalogChapter {
                                chapter: ch,
                                pack_name: pack.name.clone(),
                                author: pack.author.clone(),
                                source: TutorialSource::External(path.clone()),
                            },
                        );
                    }
                }
                Err(err) => self.load_errors.push(err),
            }
        }

        // 3. 合并所有多语言插件注册的教程章节
        for plg in plugins {
            for ch in &plg.manifest.tutorials {
                if ch.id.trim().is_empty() || ch.steps.is_empty() || by_id.contains_key(&ch.id) {
                    self.load_errors.push(format!("插件 {} 的教程 {} 标识重复、为空或缺少步骤", plg.manifest.name, ch.id));
                    continue;
                }
                by_id.insert(
                    ch.id.clone(),
                    CatalogChapter {
                        chapter: ch.clone(),
                        pack_name: plg.manifest.name.clone(),
                        author: plg.manifest.author.clone(),
                        source: TutorialSource::Plugin(plg.manifest.name.clone()),
                    },
                );
            }
        }

        let mut list: Vec<CatalogChapter> = by_id.into_values().collect();
        list.sort_by(|a, b| {
            a.chapter
                .order
                .cmp(&b.chapter.order)
                .then_with(|| a.chapter.difficulty.cmp(&b.chapter.difficulty))
                .then_with(|| a.chapter.id.cmp(&b.chapter.id))
        });
        self.catalog = list;
    }

    // 每帧开始清空界面聚焦锚点表
    pub fn begin_frame(&mut self) {
        self.any_menu_open = false;
        if !self.frame_targets.is_empty() {
            self.frame_targets.clear();
        }
        if !self.menu_item_targets.is_empty() {
            self.menu_item_targets.clear();
        }
    }

    // 记录界面控件或区域的屏幕矩形，仅在教程进行中生效
    pub fn record_target(&mut self, id: &str, rect: egui::Rect) {
        if self.active.is_some() && rect.is_positive() {
            self.frame_targets.insert(id.to_string(), rect);
        }
    }

    // 记录展开菜单内部子项的屏幕矩形（菜单打开时优先精确高亮该子项而不盖暗幕）
    pub fn record_menu_item_target(&mut self, id: &str, rect: egui::Rect) {
        if self.active.is_some() && rect.is_positive() {
            self.any_menu_open = true;
            self.menu_item_targets.insert(id.to_string(), rect);
            self.frame_targets.insert(id.to_string(), rect);
        }
    }

    // 记录一次自定义交互事件（如复位相机、撤销等）
    pub fn push_event(&mut self, name: impl Into<String>) {
        if self.active.is_some() {
            self.pending_events.push(name.into());
        }
    }

    // 导出自定义外部教程 JSON 模板到 tutorials/ 目录供作者快速编写
    pub fn export_template(&self, stem: &str) -> Result<PathBuf, String> {
        let clean = stem.trim();
        if clean.is_empty()
            || !clean
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err("文件名仅支持字母、数字、下划线或连字符".to_string());
        }
        std::fs::create_dir_all(&self.tutorials_dir)
            .map_err(|e| format!("创建 tutorials 目录失败: {e}"))?;
        let pack = TutorialPackFile {
            pack_id: format!("community.{clean}"),
            name: format!("自定义教程包 · {clean}"),
            author: "Community".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            chapters: vec![TutorialChapter {
                id: format!("custom_{clean}_ch1"),
                category: "自定义课程".to_string(),
                difficulty: TutorialDifficulty::Beginner,
                order: 100,
                icon: Some("tools".to_string()),
                title: "自定义示例：旋转骨骼与播放预览".to_string(),
                summary: "由模板生成的示例章节，直接修改这份 JSON 就能编排新的交互步骤。".to_string(),
                sandbox: SandboxPreset::HumanoidIk,
                complete_cheer: "这份自定义教程已经完整跑通了。".to_string(),
                steps: vec![
                    TutorialStep {
                        id: "step_rotate".to_string(),
                        title: "旋转一根骨骼".to_string(),
                        instruction: "按 R 切到旋转工具，在画布里拖动任意骨骼转个角度。".to_string(),
                        hint: Some("也可以直接点底部旋转栏里的 +15° 按钮。".to_string()),
                        shortcut: Some("R".to_string()),
                        highlight_target: Some("viewport_canvas".to_string()),
                        demo: Some(TutorialDemo::DragRotate),
                        goal: TutorialGoal::BoneTransformed {
                            channel: Some("rotate".to_string()),
                        },
                        cheer: "第一步稳妥通过。".to_string(),
                    },
                    TutorialStep {
                        id: "step_play".to_string(),
                        title: "按空格播放动画".to_string(),
                        instruction: "按 Space 键或点时间轴的播放按钮，预览当前动作。".to_string(),
                        hint: None,
                        shortcut: Some("Space".to_string()),
                        highlight_target: Some("timeline_play".to_string()),
                        demo: Some(TutorialDemo::PlayAnim),
                        goal: TutorialGoal::TogglePlayback,
                        cheer: "示例全部走完，接下来可以按你的想法改写这份 JSON 了。".to_string(),
                    },
                ],
            }],
        };
        let path = self.tutorials_dir.join(format!("{clean}.json"));
        let txt = serde_json::to_string_pretty(&pack)
            .map_err(|e| format!("序列化教程模板失败: {e}"))?;
        std::fs::write(&path, txt).map_err(|e| format!("写入教程模板失败: {e}"))?;
        Ok(path)
    }

    // 返回当前正在进行步骤的界面高亮目标 ID
    pub fn active_highlight_target(&self) -> Option<&str> {
        let act = self.active.as_ref()?;
        if act.completed {
            return None;
        }
        act.chapter
            .steps
            .get(act.step_index)?
            .highlight_target
            .as_deref()
    }
}

// 判断主窗口当前是否已处于全屏或最大化（占满显示器）状态；无头测试环境下默认视作已就绪
pub fn is_window_maximized_or_fullscreen(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        let vp = i.viewport();
        if vp.fullscreen == Some(true) || vp.maximized == Some(true) {
            return true;
        }
        if vp.fullscreen.is_none() && vp.maximized.is_none() && vp.monitor_size.is_none() {
            return true;
        }
        if let (Some(inner), Some(mon)) = (vp.inner_rect, vp.monitor_size) {
            return inner.width() >= mon.x * 0.92 && inner.height() >= mon.y * 0.88;
        }
        false
    })
}

// 启动指定章节；若窗口尚未全屏/最大化，先弹出全屏提醒后再进入沙箱
pub fn start_chapter(app: &mut SericApp, ctx: &egui::Context, chapter_id: &str) {
    if !app
        .tutorial
        .catalog
        .iter()
        .any(|c| c.chapter.id == chapter_id)
    {
        return;
    }
    if !is_window_maximized_or_fullscreen(ctx) {
        app.tutorial.show_onboarding_modal = false;
        app.tutorial.show_hub = false;
        app.tutorial.pending_fullscreen_chapter = Some(chapter_id.to_string());
        app.tutorial.pending_fullscreen_wait_sec = 0.0;
        return;
    }
    start_chapter_now(app, ctx, chapter_id);
}

// 立即启动指定章节并进入安全隔离沙箱（首次进入时备份用户当前工程）
pub(super) fn start_chapter_now(app: &mut SericApp, ctx: &egui::Context, chapter_id: &str) {
    app.tutorial.pending_fullscreen_chapter = None;
    app.tutorial.pending_fullscreen_wait_sec = 0.0;
    app.document.playing = false;
    app.stop_audio_playback();
    let Some(entry) = app
        .tutorial
        .catalog
        .iter()
        .find(|c| c.chapter.id == chapter_id)
        .cloned()
    else {
        return;
    };

    if !app.config.onboarding_seen {
        app.config.onboarding_seen = true;
        app.save_config();
    }
    app.tutorial.show_onboarding_modal = false;
    app.tutorial.show_hub = false;

    let first = app.tutorial.sandbox_backup.is_none();
    if first {
        app.tutorial.sandbox_backup = Some(SandboxBackup::capture(app, entry.chapter.sandbox));
    }
    load_chapter_sandbox(app, ctx, &entry.chapter, !first);

    let baseline = StepSnapshot::capture(app);
    app.tutorial.pending_events.clear();
    app.tutorial.cheer_banner = None;
    app.tutorial.spotlight_rect = None;
    app.tutorial.spotlight_alpha = 0.0;
    app.tutorial.card_collapsed = false;
    app.tutorial.active = Some(ActiveTutorial {
        chapter: entry.chapter,
        step_index: 0,
        baseline,
        completed: false,
        hint_expanded: false,
        step_guard_sec: 0.25,
    });
}

// 重置当前章节的沙箱环境回到初始状态
pub fn reset_current_sandbox(app: &mut SericApp, ctx: &egui::Context) {
    let Some(ch) = app.tutorial.active.as_ref().map(|a| a.chapter.clone()) else {
        return;
    };
    load_chapter_sandbox(app, ctx, &ch, true);
    let baseline = StepSnapshot::capture(app);
    if let Some(act) = app.tutorial.active.as_mut() {
        act.baseline = baseline;
        act.step_guard_sec = 0.25;
    }
    app.tutorial.pending_events.clear();
    app.status_message = "教程沙箱已重置，放心继续演练！".to_string();
}

fn load_chapter_sandbox(app: &mut SericApp, ctx: &egui::Context, ch: &TutorialChapter, install: bool) {
    app.panels.screen = AppScreen::Editor;
    if ch.sandbox == SandboxPreset::None {
        return;
    }
    app.panels.show_export_window = false;
    app.panels.show_projects_window = false;
    app.panels.show_texture_tool_window = false;
    app.panels.show_diagnostics_window = false;
    app.panels.show_preferences_window = false;
    app.panels.show_lipsync_window = false;
    app.view.auto_mesh = None;
    app.view.path_draw = None;
    app.view.anim_deform_mode = false;
    app.selection.outliner_tab = crate::app::OutlinerTab::Hierarchy;
    app.document.curve_editor.open_window = false;
    for plugin in &mut app.plugin_host.plugins {
        for panel in &mut plugin.ui_panels {
            if panel.mount == seric_plugin_api::PluginUiMount::FloatingWindow {
                panel.open = false;
            }
        }
    }

    // 沙箱内确保网格、骨骼和核心工作面板全部可见，避免因旧布局隐藏导致黑屏或找不到入口
    {
        let p = app.active_page_mut();
        p.show_outliner = true;
        p.show_properties = true;
        p.show_timeline = true;
        p.show_toolbar = true;
        p.show_bones = true;
        p.show_grid = true;
        p.apply_dock_preset(crate::config::dock::DockPreset::ClassicRight);
    }
    if app.config.viewport_bg_gray < 60 {
        app.config.viewport_bg_gray = 62;
    }

    // 若首步即要求切换到装配模式，则先从动画模式起步，避免刚进沙箱就直接跳过第一步
    let starts_with_setup_goal = ch.steps.first().is_some_and(|s| {
        matches!(
            &s.goal,
            TutorialGoal::SwitchWorkMode { mode } if mode.eq_ignore_ascii_case("setup")
        )
    });
    app.set_work_mode(if starts_with_setup_goal {
        WorkMode::Animate
    } else {
        WorkMode::Setup
    });

    // 若首步要求切换右侧属性页，避免默认已停留在该页导致一进入就秒跳过第一步
    if let Some(TutorialGoal::OpenPropertyTab { tab }) = ch.steps.first().map(|s| &s.goal) {
        app.panels.prop_tab = if tab.eq_ignore_ascii_case("bone") {
            crate::app::PropertyTab::Slot
        } else {
            crate::app::PropertyTab::Bone
        };
    }

    if ch.sandbox != SandboxPreset::None {
        if install {
            let skel = templates::build_template_skeleton(ch.sandbox, app.config.language);
            if !app.replace_skeleton(ctx, skel, ch.title.clone()) { return; }
        } else {
            let issues = app.document.textures.sync_from_skeleton(&app.document.skeleton.textures);
            app.status_message = issues.into_iter().next().unwrap_or_else(|| ch.title.clone());
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("丝线 · Seric — {}", ch.title)));
        }
        app.document.playing = false;
        app.stop_audio_playback();
        if app.document.skeleton.bones.len() > 1 {
            app.select_single_bone(1);
        }
        // 优先选中首个可编辑的图像/网格插槽，确保「编辑」模式按钮立即可点
        if !app.document.skeleton.slots.is_empty() {
            let editable = (0..app.document.skeleton.slots.len())
                .find(|&si| {
                    matches!(
                        app.document.attachment(si),
                        Some(seric_core::Attachment::Region(_) | seric_core::Attachment::Mesh(_))
                    )
                })
                .unwrap_or(0);
            app.selection.selected_slot = Some(editable);
            app.selection.selected_slots = vec![editable];
        }
        app.fit_camera_to_skeleton();
    }
}

// 退出教程（restore_original = true 时无损恢复进入教程前的用户工程与面板状态）
pub fn exit_tutorial(app: &mut SericApp, ctx: &egui::Context, restore_original: bool) {
    app.tutorial.active = None;
    app.tutorial.pending_events.clear();
    app.tutorial.cheer_banner = None;
    app.tutorial.spotlight_rect = None;
    app.tutorial.spotlight_alpha = 0.0;
    app.tutorial.frame_targets.clear();
    app.tutorial.menu_item_targets.clear();
    app.tutorial.any_menu_open = false;
    app.tutorial.card_collapsed = false;
    app.tutorial.pending_fullscreen_chapter = None;
    app.tutorial.pending_fullscreen_wait_sec = 0.0;
    app.document.playing = false;
    app.stop_audio_playback();
    if restore_original && let Some(original) = app.tutorial.sandbox_backup.take() {
        original.restore(app, ctx);
    }
}

// 推进到下一步或触发整章通关礼花（manual_skip=true 表示手动跳过，不计礼花仍可正常前进）
pub fn advance_tutorial_step(app: &mut SericApp, ctx: &egui::Context, manual_skip: bool) {
    let screen = ctx.screen_rect();
    let (cheer, finished, chapter_id, complete_cheer) = {
        let Some(act) = app.tutorial.active.as_mut() else {
            return;
        };
        if act.completed {
            return;
        }
        let step_cheer = act
            .chapter
            .steps
            .get(act.step_index)
            .map(|s| s.cheer.clone())
            .unwrap_or_default();
        if act.step_index + 1 < act.chapter.steps.len() {
            act.step_index += 1;
            act.hint_expanded = false;
            act.step_guard_sec = 0.35;
            (step_cheer, false, act.chapter.id.clone(), String::new())
        } else {
            act.completed = true;
            (
                step_cheer,
                true,
                act.chapter.id.clone(),
                act.chapter.complete_cheer.clone(),
            )
        }
    };

    // 刷新下一步的比较基线
    let new_base = StepSnapshot::capture(app);
    if let Some(act) = app.tutorial.active.as_mut() {
        act.baseline = new_base;
    }
    app.tutorial.pending_events.clear();

    if finished {
        if !app.config.completed_tutorials.contains(&chapter_id) {
            app.config.completed_tutorials.push(chapter_id);
            app.save_config();
        }
        app.tutorial.confetti.burst_grand_celebration(screen);
        app.tutorial.cheer_banner = Some((complete_cheer, 4.2));
    } else if !manual_skip {
        let origin = egui::Pos2::new(screen.center().x, screen.top() + 96.0);
        app.tutorial.confetti.burst(origin, 58);
        app.tutorial.cheer_banner = Some((cheer, 2.8));
    }
}

// 每帧驱动教程目标自动检测、鼓励横幅倒计时与礼花物理模拟
pub fn tick_tutorial(app: &mut SericApp, ctx: &egui::Context, dt: f32) {
    if let Some((_, ttl)) = &mut app.tutorial.cheer_banner {
        *ttl -= dt;
        if *ttl <= 0.0 {
            app.tutorial.cheer_banner = None;
        } else {
            ctx.request_repaint();
        }
    }
    if app.tutorial.confetti.tick(dt) {
        ctx.request_repaint();
    }

    // 等待用户或系统完成全屏/最大化后自动进入待启动章节
    if let Some(ch_id) = app.tutorial.pending_fullscreen_chapter.clone() {
        if is_window_maximized_or_fullscreen(ctx) {
            start_chapter_now(app, ctx, &ch_id);
        } else if app.tutorial.pending_fullscreen_wait_sec > 0.0 {
            app.tutorial.pending_fullscreen_wait_sec =
                (app.tutorial.pending_fullscreen_wait_sec - dt).max(0.0);
            if app.tutorial.pending_fullscreen_wait_sec <= 0.0 {
                start_chapter_now(app, ctx, &ch_id);
            } else {
                ctx.request_repaint();
            }
        }
    }

    let eval_ctx = {
        let Some(act) = app.tutorial.active.as_mut() else {
            app.tutorial.pending_events.clear();
            return;
        };
        if act.completed {
            app.tutorial.pending_events.clear();
            return;
        }
        if act.step_guard_sec > 0.0 {
            act.step_guard_sec = (act.step_guard_sec - dt).max(0.0);
            ctx.request_repaint();
            None
        } else {
            act.chapter
                .steps
                .get(act.step_index)
                .map(|s| (s.goal.clone(), act.baseline.clone()))
        }
    };

    let should_advance = eval_ctx.is_some_and(|(goal, baseline)| {
        evaluate_goal(app, &goal, &baseline, &app.tutorial.pending_events)
    });

    app.tutorial.pending_events.clear();
    if should_advance {
        advance_tutorial_step(app, ctx, false);
    }
}

// 查找指定章节之后按顺序排列的下一章 ID（通关后一键连刷下一课）
pub fn next_chapter_id(app: &SericApp, cur_id: &str) -> Option<String> {
    let idx = app
        .tutorial
        .catalog
        .iter()
        .position(|c| c.chapter.id == cur_id)?;
    app.tutorial
        .catalog
        .get(idx + 1)
        .map(|c| c.chapter.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_tutorial_packs_parse_cleanly() {
        assert_eq!(BUILTIN_PACKS.len(), 11);
        let mut total_chapters = 0;
        let mut total_steps = 0;
        for (idx, raw) in BUILTIN_PACKS.iter().enumerate() {
            let pack: TutorialPackFile = serde_json::from_str(raw)
                .unwrap_or_else(|e| panic!("内置教程包 #{idx} JSON 解析失败: {e}"));
            assert!(!pack.chapters.is_empty(), "教程包 {} 不应为空", pack.pack_id);
            for ch in &pack.chapters {
                assert!(!ch.id.is_empty());
                assert!(!ch.title.is_empty());
                assert!(!ch.steps.is_empty(), "章节 {} 缺少步骤", ch.id);
                total_chapters += 1;
                total_steps += ch.steps.len();
            }
        }
        assert!(total_chapters >= 8);
        assert!(total_steps >= 30);
    }

    // 校验所有内置教程的高亮目标 ID、快捷键占位符与沙箱骨架引用全部有效
    #[test]
    fn builtin_tutorial_targets_placeholders_and_sandboxes_are_valid() {
        use crate::config::keymap::KeymapConfig;
        use crate::config::i18n::Language;
        use std::collections::HashSet;

        let valid_targets: HashSet<&str> = [
            "viewport_canvas",
            "viewport_overlays",
            "viewport_t_panel",
            "outliner_panel",
            "outliner_scene_header",
            "outliner_tab_hierarchy",
            "outliner_tab_draw_order",
            "properties_rail",
            "timeline_bar",
            "timeline_play",
            "btn_add_audio",
            "btn_lipsync",
            "btn_lipsync_demo_audio",
            "btn_lipsync_generate",
            "btn_lipsync_play",
            "topbar_file",
            "topbar_edit",
            "topbar_plugins",
            "topbar_utils",
            "topbar_modes",
            "mode_setup",
            "mode_mesh",
            "mode_weight",
            "mode_animate",
            "btn_projects",
            "btn_curve",
            "btn_texture_tool",
            "btn_diagnostics",
            "btn_diag_fix_all",
            "btn_export",
            "btn_preferences",
            "btn_grid",
            "btn_wireframe",
            "btn_onion_skin",
            "tool_select",
            "tool_move",
            "tool_rotate",
            "tool_scale",
            "btn_tpanel_ffd",
            "prop_tab_bone",
            "prop_tab_slot",
            "prop_tab_ik",
            "prop_tab_physics",
            "prop_tab_rig",
            "prop_tab_curve",
            "plugin_panel_bone",
            "plugin_floating_window",
            "btn_new_menu",
            "btn_add_bone",
            "btn_add_bbox",
            "btn_add_point",
            "btn_create_ik",
            "manual_ik",
            "single_physics",
            "btn_add_path_constraint",
            "btn_key_path",
            "slider_path_position",
            "btn_scene_dup",
            "btn_key_draw_order",
            "hud_weight_bone",
            "btn_hud_ffd_lattice",
            "btn_hud_ffd_pins",
            "btn_hud_ffd_vertex",
            "btn_hud_key_deform",
        ]
        .into_iter()
        .collect();

        let km = KeymapConfig::default();
        for raw in BUILTIN_PACKS {
            let pack: TutorialPackFile = serde_json::from_str(raw).unwrap();
            for ch in &pack.chapters {
                let skel = (ch.sandbox != SandboxPreset::None)
                    .then(|| templates::build_template_skeleton(ch.sandbox, Language::ZhCn));
                let bone_names: HashSet<String> = skel
                    .as_ref()
                    .map(|s| s.bones.iter().map(|b| b.name.clone()).collect())
                    .unwrap_or_default();

                for step in &ch.steps {
                    if let Some(tid) = step.highlight_target.as_deref() {
                        assert!(
                            valid_targets.contains(tid),
                            "章节 {} 步骤 {} 指向了未注册的 UI 目标 `{tid}`",
                            ch.id,
                            step.id
                        );
                    }
                    for field in [&step.instruction]
                        .into_iter()
                        .chain(step.hint.iter())
                        .chain(step.shortcut.iter())
                    {
                        let rendered = super::super::text::lesson_text(&km, field);
                        assert!(
                            !rendered.contains('{') && !rendered.contains('}'),
                            "章节 {} 步骤 {} 包含未解析的占位符: {rendered}",
                            ch.id,
                            step.id
                        );
                    }
                    if let Some(skel_ref) = skel.as_ref() {
                        let check_bone = |name: &str| {
                            assert!(
                                bone_names.contains(name),
                                "章节 {} 步骤 {} 引用了沙箱中不存在的骨骼 `{name}`",
                                ch.id,
                                step.id
                            );
                        };
                        match &step.goal {
                            TutorialGoal::BoneSelected { bone }
                            | TutorialGoal::BrushBone { bone }
                            | TutorialGoal::PhysicsOnBone { bone }
                            | TutorialGoal::PhysicsParameter { bone, .. }
                            | TutorialGoal::BonePositionKeys { bone, .. } => check_bone(bone),
                            TutorialGoal::IkBound {
                                first,
                                second,
                                target,
                            } => {
                                check_bone(first);
                                check_bone(second);
                                check_bone(target);
                            }
                            TutorialGoal::SwitchWorkMode { mode }
                                if mode.eq_ignore_ascii_case("mesh_edit") =>
                            {
                                let inst = seric_core::SkeletonInstance::new(skel_ref);
                                let has_editable = (0..skel_ref.slots.len()).any(|si| {
                                    matches!(
                                        inst.resolve_attachment(skel_ref, si),
                                        Some(
                                            seric_core::Attachment::Region(_)
                                                | seric_core::Attachment::Mesh(_)
                                        )
                                    )
                                });
                                assert!(
                                    has_editable,
                                    "章节 {} 需要进入编辑模式但沙箱缺少图像/网格附件",
                                    ch.id
                                );
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}
