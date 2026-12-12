// 用户偏好配置持久化（详细设置、最近工程记录与自定义工作区页面自动读写 seric_config.json）

use crate::config::i18n::Language;
use crate::config::keymap::KeymapConfig;
use crate::config::workspace::WorkspacePage;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// 编辑器内置艺术主题配色预设
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePreset {
    #[default]
    ObsidianNight,
    MidnightIndigo,
    SakuraInk,
    PaperLight,
    MonoStudio,
}

impl ThemePreset {
    pub const ALL: [Self; 5] = [
        Self::ObsidianNight,
        Self::MidnightIndigo,
        Self::SakuraInk,
        Self::PaperLight,
        Self::MonoStudio,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::ObsidianNight => lang.text("曜石夜间", "Obsidian Night"),
            Self::MidnightIndigo => lang.text("深海星夜", "Midnight Indigo"),
            Self::SakuraInk => lang.text("樱墨暗调", "Sakura Ink"),
            Self::PaperLight => lang.text("宣纸明昼", "Paper Light"),
            Self::MonoStudio => lang.text("极简纯白", "Mono Studio"),
        }
    }

    // 返回 [背景色, 卡片色, 强调色] 供偏好设置色卡预览
    pub fn swatches(self) -> [[u8; 3]; 3] {
        match self {
            Self::ObsidianNight => [[26, 28, 33], [38, 41, 49], [238, 168, 66]],
            Self::MidnightIndigo => [[19, 24, 38], [30, 38, 58], [72, 198, 238]],
            Self::SakuraInk => [[31, 24, 30], [46, 36, 44], [234, 118, 152]],
            Self::PaperLight => [[242, 240, 235], [252, 251, 248], [52, 114, 206]],
            Self::MonoStudio => [[24, 24, 26], [38, 38, 42], [244, 244, 246]],
        }
    }
}

// 洋葱皮残影相对当前主图像的显示层级
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OnionSkinLayer {
    #[default]
    Behind,
    InFront,
    Split,
}

// 最近打开的工程记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentProject {
    pub name: String,
    pub path: String,
    pub is_package: bool,
}

pub const DEFAULT_UPDATE_REPO_URL: &str = "https://github.com/chezhou9413/Seric";

fn default_true() -> bool { true }
fn default_update_repo_url() -> String { DEFAULT_UPDATE_REPO_URL.to_string() }
fn default_locale() -> String { "auto".to_string() }
fn default_projects_root() -> String { crate::platform::user_dir("samples").to_string_lossy().into_owned() }
fn default_ui_scale() -> f32 { 1.0 }
fn default_font_size() -> f32 { 12.5 }
fn default_button_scale() -> f32 { 1.0 }
fn default_custom_bg() -> [u8; 3] { [28, 30, 36] }
fn default_custom_accent() -> [u8; 3] { [240, 240, 244] }
fn default_custom_text() -> [u8; 3] { [234, 238, 244] }
fn default_viewport_gray() -> u8 { 58 }
fn default_bone_width_scale() -> f32 { 1.0 }
fn default_bone_joint_scale() -> f32 { 1.0 }
fn default_bone_alpha() -> f32 { 0.85 }
fn default_bone_fill_alpha() -> f32 { 0.36 }
fn default_onion_offset() -> f32 { 0.12 }
fn default_onion_opacity() -> f32 { 0.35 }
fn default_onion_frames() -> u32 { 1 }
fn default_onion_prev_color() -> [u8; 3] { [78, 165, 245] }
fn default_onion_next_color() -> [u8; 3] { [245, 162, 68] }
fn default_fps() -> u32 { 24 }
fn default_mix() -> f32 { 0.22 }
fn default_padding() -> u32 { 2 }
fn default_export_res() -> u32 { 512 }
fn default_backup_interval() -> u32 { 5 }
fn default_backup_max() -> usize { 12 }
fn default_backup_dir() -> String { crate::platform::user_dir("backups").to_string_lossy().into_owned() }

// 商业级编辑器全局偏好配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorConfig {
    #[serde(default)]
    pub language: Language,
    // 外部语言包代码（"auto" 表示自动适配操作系统语言，或指定如 "zh-CN" / "en-US" / "ja-JP"）
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default = "default_true")]
    pub start_on_welcome: bool,
    #[serde(default = "default_projects_root")]
    pub projects_root: String,
    #[serde(default)]
    pub recent_projects: Vec<RecentProject>,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default)]
    pub theme_preset: ThemePreset,
    #[serde(default)]
    pub custom_colors: bool,
    #[serde(default = "default_custom_bg")]
    pub custom_bg_rgb: [u8; 3],
    #[serde(default = "default_custom_accent")]
    pub custom_accent_rgb: [u8; 3],
    #[serde(default = "default_custom_text")]
    pub custom_text_rgb: [u8; 3],
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default = "default_button_scale")]
    pub button_scale: f32,
    #[serde(default = "default_true")]
    pub enable_animations: bool,
    #[serde(default = "default_viewport_gray")]
    pub viewport_bg_gray: u8,
    // 视口骨骼外观参数（粗细、关节大小、整体不透明度、骨身填充与高对比暗边）
    #[serde(default = "default_bone_width_scale")]
    pub bone_width_scale: f32,
    #[serde(default = "default_bone_joint_scale")]
    pub bone_joint_scale: f32,
    #[serde(default = "default_bone_alpha")]
    pub bone_alpha: f32,
    #[serde(default = "default_bone_fill_alpha")]
    pub bone_fill_alpha: f32,
    #[serde(default = "default_true")]
    pub bone_contrast_outline: bool,
    #[serde(default = "default_onion_offset")]
    pub onion_offset_sec: f32,
    #[serde(default = "default_onion_opacity")]
    pub onion_opacity: f32,
    #[serde(default)]
    pub onion_layer: OnionSkinLayer,
    #[serde(default = "default_onion_frames")]
    pub onion_prev_frames: u32,
    #[serde(default = "default_onion_frames")]
    pub onion_next_frames: u32,
    #[serde(default = "default_true")]
    pub onion_tint_enabled: bool,
    #[serde(default = "default_onion_prev_color")]
    pub onion_prev_color: [u8; 3],
    #[serde(default = "default_onion_next_color")]
    pub onion_next_color: [u8; 3],
    // 仅渲染当前选中骨骼/部件的洋葱皮残影（Ghosting 过滤）
    #[serde(default)]
    pub onion_selected_only: bool,
    // 外部贴图文件改动后自动监听热重载
    #[serde(default = "default_true")]
    pub auto_reload_textures: bool,
    // 用户自定义收藏的贝塞尔曲线预设 (名称, [cx1, cy1, cx2, cy2])
    #[serde(default)]
    pub custom_curve_presets: Vec<(String, [f32; 4])>,
    #[serde(default = "default_fps")]
    pub default_fps: u32,
    #[serde(default = "default_mix")]
    pub default_mix_duration: f32,
    #[serde(default = "default_true")]
    pub default_auto_key: bool,
    #[serde(default = "default_padding")]
    pub atlas_padding: u32,
    #[serde(default = "default_export_res")]
    pub export_resolution: u32,
    pub active_page: usize,
    pub pages: Vec<WorkspacePage>,
    #[serde(default)]
    pub keymap: KeymapConfig,
    // 是否已完成首次进入引导向导
    #[serde(default)]
    pub onboarding_seen: bool,
    // 是否已阅读并同意《丝线 Seric 使用条款与开源许可协议》
    #[serde(default)]
    pub terms_accepted: bool,
    // 已通关的交互教程章节 ID 列表
    #[serde(default)]
    pub completed_tutorials: Vec<String>,
    // 定时与保存前自动备份设置
    #[serde(default = "default_true")]
    pub auto_backup_enabled: bool,
    #[serde(default = "default_backup_interval")]
    pub auto_backup_interval_mins: u32,
    #[serde(default = "default_backup_max")]
    pub auto_backup_max_files: usize,
    #[serde(default = "default_backup_dir")]
    pub auto_backup_dir: String,
    // Git 仓库自动更新设置（默认开启启动检查，用户可自行选择更新或跳过）
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_update_repo_url")]
    pub update_repo_url: String,
    #[serde(default)]
    pub skipped_update_version: String,
    //仅允许加载用户确认过路径和文件内容的原生插件。
    #[serde(default)]
    pub trusted_native_plugins: std::collections::BTreeMap<std::path::PathBuf, String>,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            language: Language::ZhCn,
            locale: default_locale(),
            start_on_welcome: true,
            projects_root: default_projects_root(),
            recent_projects: Vec::new(),
            ui_scale: default_ui_scale(),
            theme_preset: ThemePreset::default(),
            custom_colors: false,
            custom_bg_rgb: default_custom_bg(),
            custom_accent_rgb: default_custom_accent(),
            custom_text_rgb: default_custom_text(),
            font_size: default_font_size(),
            button_scale: default_button_scale(),
            enable_animations: true,
            viewport_bg_gray: default_viewport_gray(),
            bone_width_scale: default_bone_width_scale(),
            bone_joint_scale: default_bone_joint_scale(),
            bone_alpha: default_bone_alpha(),
            bone_fill_alpha: default_bone_fill_alpha(),
            bone_contrast_outline: true,
            onion_offset_sec: default_onion_offset(),
            onion_opacity: default_onion_opacity(),
            onion_layer: OnionSkinLayer::Behind,
            onion_prev_frames: default_onion_frames(),
            onion_next_frames: default_onion_frames(),
            onion_tint_enabled: true,
            onion_prev_color: default_onion_prev_color(),
            onion_next_color: default_onion_next_color(),
            onion_selected_only: false,
            auto_reload_textures: true,
            custom_curve_presets: Vec::new(),
            default_fps: default_fps(),
            default_mix_duration: default_mix(),
            default_auto_key: true,
            atlas_padding: default_padding(),
            export_resolution: default_export_res(),
            active_page: 0,
            pages: WorkspacePage::default_pages(),
            keymap: KeymapConfig::default(),
            onboarding_seen: false,
            terms_accepted: false,
            completed_tutorials: Vec::new(),
            auto_backup_enabled: true,
            auto_backup_interval_mins: default_backup_interval(),
            auto_backup_max_files: default_backup_max(),
            auto_backup_dir: default_backup_dir(),
            auto_check_updates: true,
            update_repo_url: default_update_repo_url(),
            skipped_update_version: String::new(),
            trusted_native_plugins: Default::default(),
        }
    }
}

impl EditorConfig {
    fn config_path() -> PathBuf {
        crate::platform::config_path()
    }

    // 启动时读取本地配置；若现有配置文件损坏则先备份原件再回退默认，避免后续保存静默覆盖用户原文件
    pub fn load() -> Self {
        let path = Self::config_path();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(_) => return Self::default(),
        };
        let mut cfg = match serde_json::from_str::<Self>(&text) {
            Ok(c) => c,
            Err(_) => {
                let bak = path.with_extension("corrupt.json");
                let _ = std::fs::copy(&path, bak);
                return Self::default();
            }
        };
        if cfg.pages.is_empty() {
            cfg.pages = WorkspacePage::default_pages();
        }
        if cfg.active_page >= cfg.pages.len() {
            cfg.active_page = 0;
        }
        cfg.ui_scale = cfg.ui_scale.clamp(0.8, 1.5);
        cfg.bone_width_scale = cfg.bone_width_scale.clamp(0.5, 2.0);
        cfg.bone_joint_scale = cfg.bone_joint_scale.clamp(0.5, 2.0);
        cfg.bone_alpha = cfg.bone_alpha.clamp(0.15, 1.0);
        cfg.bone_fill_alpha = cfg.bone_fill_alpha.clamp(0.0, 0.85);
        cfg.onion_offset_sec = cfg.onion_offset_sec.clamp(0.02, 0.50);
        cfg.onion_opacity = cfg.onion_opacity.clamp(0.05, 1.0);
        cfg.onion_prev_frames = cfg.onion_prev_frames.min(5);
        cfg.onion_next_frames = cfg.onion_next_frames.min(5);
        cfg.keymap.ensure_complete();
        cfg
    }

    // 恢复视口骨骼外观默认值
    pub fn reset_bone_style(&mut self) {
        self.bone_width_scale = default_bone_width_scale();
        self.bone_joint_scale = default_bone_joint_scale();
        self.bone_alpha = default_bone_alpha();
        self.bone_fill_alpha = default_bone_fill_alpha();
        self.bone_contrast_outline = true;
    }

    // 记录并置顶最近打开的工程（最多保留 12 条）
    pub fn push_recent(&mut self, name: String, path: String, is_package: bool) {
        self.recent_projects.retain(|r| r.path != path);
        self.recent_projects.insert(
            0,
            RecentProject {
                name,
                path,
                is_package,
            },
        );
        self.recent_projects.truncate(12);
    }

    // 将当前配置保存为 UTF-8 JSON
    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("序列化配置文件失败: {e}"))?;
        let path = Self::config_path();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
        }
        seric_pipeline::write_file_atomic(path, json).map_err(|e| format!("写入配置文件失败: {e}"))
    }
}
