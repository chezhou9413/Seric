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

// 编译期嵌入 8 套官方交互 JSON 教程（离线单文件运行也能完整体验）
const BUILTIN_PACKS: &[&str] = &[
    include_str!("../../../../tutorials/01_getting_started.json"),
    include_str!("../../../../tutorials/02_rigging_and_precision.json"),
    include_str!("../../../../tutorials/03_keyframe_and_curves.json"),
    include_str!("../../../../tutorials/04_mesh_and_weights.json"),
    include_str!("../../../../tutorials/05_ik_and_physics.json"),
    include_str!("../../../../tutorials/06_pipeline_and_customize.json"),
    include_str!("../../../../tutorials/07_pro_rigging_and_skins.json"),
    include_str!("../../../../tutorials/08_scene_audio_and_delivery.json"),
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
    pub frame_targets: HashMap<String, egui::Rect>,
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
            active: None,
            sandbox_backup: None,
            confetti: ConfettiSystem::default(),
            cheer_banner: None,
            pending_events: Vec::new(),
            filter_category: None,
            new_pack_id: "my_custom_course".to_string(),
            focus_mode: true,
            show_demo_anim: true,
            frame_targets: HashMap::new(),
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
        if !self.frame_targets.is_empty() {
            self.frame_targets.clear();
        }
    }

    // 记录界面控件或区域的屏幕矩形，仅在教程进行中生效
    pub fn record_target(&mut self, id: &str, rect: egui::Rect) {
        if self.active.is_some() && rect.is_positive() {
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

// 启动指定章节并自动进入安全隔离沙箱（首次进入时备份用户当前工程）
pub fn start_chapter(app: &mut SericApp, ctx: &egui::Context, chapter_id: &str) {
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
    app.document.curve_editor.open_window = false;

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
        if app.document.skeleton.bones.len() > 1 {
            app.select_single_bone(1);
        }
        // 带网格/图像的沙箱默认选中第 0 个插槽，确保可直接进入编辑模式
        if !app.document.skeleton.slots.is_empty() {
            app.selection.selected_slot = Some(0);
            app.selection.selected_slots = vec![0];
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
        assert_eq!(BUILTIN_PACKS.len(), 8);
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
}
