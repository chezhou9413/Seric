// 可扩展外部语言包引擎（locales/*.json 热加载 + 系统语言自适应 + 回退链 + 模板导出）

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

// 语言模式枚举（保持轻量 Copy 以零侵入兼容全编辑器文本调用）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    ZhCn,
    EnUs,
    External,
}

// 外部 JSON 语言包磁盘格式（全球开发者放入 locales/*.json 即可自动发现）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalePackFile {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub native_name: String,
    #[serde(default = "default_author")]
    pub author: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_fallback")]
    pub fallback: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub strings: BTreeMap<String, String>,
}

fn default_author() -> String {
    "Community".to_string()
}
fn default_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
fn default_fallback() -> String {
    "en-US".to_string()
}

// 面向偏好设置与菜单展示的只读语言包摘要
#[derive(Debug, Clone)]
pub struct LocalePackInfo {
    pub code: String,
    pub name: String,
    pub native_name: String,
    pub author: String,
    pub version: String,
    pub fallback: String,
    pub entry_count: usize,
    pub source_path: Option<PathBuf>,
    pub is_builtin: bool,
}

struct LoadedPack {
    file: LocalePackFile,
    source_path: Option<PathBuf>,
    is_builtin: bool,
}

struct LocaleStore {
    locales_dir: PathBuf,
    system_locale: String,
    packs: Vec<LoadedPack>,
    errors: Vec<String>,
    active_code: &'static str,
    active_fallback_zh: bool,
    active_map: HashMap<&'static str, &'static str>,
    interned: HashSet<&'static str>,
}

impl LocaleStore {
    fn new() -> Self {
        let mut s = Self {
            locales_dir: resolve_locales_dir(),
            system_locale: detect_system_locale(),
            packs: Vec::new(),
            errors: Vec::new(),
            active_code: "zh-CN",
            active_fallback_zh: true,
            active_map: HashMap::new(),
            interned: HashSet::new(),
        };
        s.reload_from_disk();
        s
    }

    fn intern(&mut self, text: &str) -> &'static str {
        if let Some(&existing) = self.interned.get(text) {
            return existing;
        }
        let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
        self.interned.insert(leaked);
        leaked
    }

    fn reload_from_disk(&mut self) {
        self.locales_dir = resolve_locales_dir();
        self.system_locale = detect_system_locale();
        self.errors.clear();

        let mut by_code: BTreeMap<String, LoadedPack> = BTreeMap::new();
        // 先注册内嵌基准包（即使脱离 locales 目录单文件运行依然可用）
        for builtin in builtin_packs() {
            by_code.insert(
                normalize_code(&builtin.code),
                LoadedPack {
                    file: builtin,
                    source_path: None,
                    is_builtin: true,
                },
            );
        }

        // 扫描外部 locales/*.json（同 code 外部文件可覆盖或扩展内嵌包）
        for path in crate::platform::resource_files("locales", &mut self.errors) {
            if !path.is_file()
                || !path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                continue;
            }
            match std::fs::read_to_string(&path)
                .map_err(|e| format!("读取语言包 {} 失败: {e}", path.display()))
                .and_then(|txt| {
                    serde_json::from_str::<LocalePackFile>(&txt)
                        .map_err(|e| format!("解析语言包 {} 失败: {e}", path.display()))
                }) {
                Ok(mut pack) => {
                    if pack.code.trim().is_empty() {
                        pack.code = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "custom".to_string());
                    }
                    if pack.native_name.trim().is_empty() {
                        pack.native_name = pack.name.clone();
                    }
                    let norm = normalize_code(&pack.code);
                    let base = by_code.remove(&norm);
                    let is_builtin = base.as_ref().is_some_and(|p| p.is_builtin);
                    if let Some(mut base) = base {
                        pack.strings.retain(|_, value| !value.trim().is_empty());
                        base.file.strings.append(&mut pack.strings);
                        pack.strings = base.file.strings;
                        for alias in base.file.aliases {
                            if !pack.aliases.contains(&alias) { pack.aliases.push(alias); }
                        }
                    }
                    by_code.insert(
                        norm,
                        LoadedPack {
                            file: pack,
                            source_path: Some(path),
                            is_builtin,
                        },
                    );
                }
                Err(err) => self.errors.push(err),
            }
        }

        self.packs = by_code.into_values().collect();
        self.packs.sort_by(|a, b| a.file.code.cmp(&b.file.code));
    }

    // 解析目标区域码（支持 "auto" 自适应系统语言，按精确匹配 -> 别名 -> 主语言前缀 -> en-US 降级）
    fn resolve_pack_index(&self, requested: &str) -> usize {
        let query = if requested.trim().is_empty() || requested.eq_ignore_ascii_case("auto") {
            self.system_locale.as_str()
        } else {
            requested.trim()
        };
        let norm_q = normalize_code(query);

        // 1. 精确 code 匹配
        if let Some(i) = self
            .packs
            .iter()
            .position(|p| normalize_code(&p.file.code) == norm_q)
        {
            return i;
        }
        // 2. 别名精确匹配
        if let Some(i) = self
            .packs
            .iter()
            .position(|p| p.file.aliases.iter().any(|a| normalize_code(a) == norm_q))
        {
            return i;
        }
        // 3. 主语言前缀匹配（例如 ja -> ja-JP, zh-SG -> zh-CN, en-GB -> en-US）
        let primary = primary_lang(&norm_q);
        if !primary.is_empty()
            && let Some(i) = self.packs.iter().position(|p| {
                primary_lang(&normalize_code(&p.file.code)) == primary
                    || p.file
                        .aliases
                        .iter()
                        .any(|a| primary_lang(&normalize_code(a)) == primary)
            }) {
                return i;
            }
        // 4. 最终回退 en-US 或第 0 个包
        self.packs
            .iter()
            .position(|p| normalize_code(&p.file.code) == "en-us")
            .unwrap_or(0)
    }

    fn activate(&mut self, requested: &str) -> Language {
        if self.packs.is_empty() {
            self.active_code = "en-US";
            self.active_fallback_zh = false;
            self.active_map.clear();
            return Language::EnUs;
        }
        let idx = self.resolve_pack_index(requested);
        let code_str = self.packs[idx].file.code.clone();
        let fallback_str = self.packs[idx].file.fallback.clone();
        let strings = self.packs[idx].file.strings.clone();

        // 若该包声明了链式回退包（如 zh-HK -> zh-TW），先装载回退词条再由当前包覆盖
        let mut merged: Vec<(String, String)> = Vec::new();
        let norm_fb = normalize_code(&fallback_str);
        if !norm_fb.is_empty() && norm_fb != normalize_code(&code_str)
            && let Some(fb_pack) = self
                .packs
                .iter()
                .find(|p| normalize_code(&p.file.code) == norm_fb)
            {
                for (k, v) in &fb_pack.file.strings {
                    if !v.is_empty() {
                        merged.push((k.clone(), v.clone()));
                    }
                }
            }
        for (k, v) in strings {
            if !v.is_empty() {
                merged.push((k, v));
            }
        }

        self.active_map.clear();
        for (k, v) in merged {
            let ik = self.intern(&k);
            let iv = self.intern(&v);
            self.active_map.insert(ik, iv);
        }

        self.active_code = self.intern(&code_str);
        let norm_code = normalize_code(&code_str);
        self.active_fallback_zh =
            norm_code == "zh-cn" || norm_code == "zh-sg" || norm_fb == "zh-cn";

        if norm_code == "zh-cn" {
            Language::ZhCn
        } else if norm_code == "en-us" {
            Language::EnUs
        } else {
            Language::External
        }
    }
}

static STORE: OnceLock<RwLock<LocaleStore>> = OnceLock::new();

fn store() -> &'static RwLock<LocaleStore> {
    STORE.get_or_init(|| RwLock::new(LocaleStore::new()))
}

//定位当前用户可以写入的语言包目录。
pub fn resolve_locales_dir() -> PathBuf {
    crate::platform::user_dir("locales")
}

//读取桌面系统的区域语言，也兼容从终端启动时设置的语言环境。
pub fn detect_system_locale() -> String {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
        }
        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            let s = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let base = val.split('.').next().unwrap_or("").trim();
            if !base.is_empty() && !base.eq_ignore_ascii_case("C") && !base.eq_ignore_ascii_case("POSIX") {
                return base.replace('_', "-");
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(output) = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLocale"]).output()
        && output.status.success()
        && let Ok(locale) = std::str::from_utf8(&output.stdout)
        && let Some(base) = locale.trim().split('@').next().filter(|s| !s.is_empty())
    {
        return base.replace('_', "-");
    }
    "en-US".to_string()
}

// 重新扫描磁盘 locales/*.json 并激活目标语言（支持 "auto" 自适应）
pub fn reload_locale_packs(requested_locale: &str) -> Language {
    let mut guard = store().write().unwrap_or_else(|e| e.into_inner());
    guard.reload_from_disk();
    guard.activate(requested_locale)
}

// 立即切换当前已加载语言包（支持 "auto" 或任意语言代码）
pub fn select_locale(requested_locale: &str) -> Language {
    let mut guard = store().write().unwrap_or_else(|e| e.into_inner());
    guard.activate(requested_locale)
}

// 返回全部已发现的语言包摘要列表（供顶栏菜单与偏好设置渲染）
pub fn installed_packs() -> Vec<LocalePackInfo> {
    let guard = store().read().unwrap_or_else(|e| e.into_inner());
    guard
        .packs
        .iter()
        .map(|p| LocalePackInfo {
            code: p.file.code.clone(),
            name: p.file.name.clone(),
            native_name: if p.file.native_name.is_empty() {
                p.file.name.clone()
            } else {
                p.file.native_name.clone()
            },
            author: p.file.author.clone(),
            version: p.file.version.clone(),
            fallback: p.file.fallback.clone(),
            entry_count: p.file.strings.len(),
            source_path: p.source_path.clone(),
            is_builtin: p.is_builtin,
        })
        .collect()
}

// 返回当前生效语言包的元信息
pub fn active_pack_info() -> Option<LocalePackInfo> {
    let guard = store().read().unwrap_or_else(|e| e.into_inner());
    let norm = normalize_code(guard.active_code);
    guard
        .packs
        .iter()
        .find(|p| normalize_code(&p.file.code) == norm)
        .map(|p| LocalePackInfo {
            code: p.file.code.clone(),
            name: p.file.name.clone(),
            native_name: if p.file.native_name.is_empty() {
                p.file.name.clone()
            } else {
                p.file.native_name.clone()
            },
            author: p.file.author.clone(),
            version: p.file.version.clone(),
            fallback: p.file.fallback.clone(),
            entry_count: p.file.strings.len(),
            source_path: p.source_path.clone(),
            is_builtin: p.is_builtin,
        })
}

pub fn active_locale_code() -> &'static str {
    let guard = store().read().unwrap_or_else(|e| e.into_inner());
    guard.active_code
}

pub fn system_locale() -> String {
    let guard = store().read().unwrap_or_else(|e| e.into_inner());
    guard.system_locale.clone()
}

pub fn locales_dir() -> PathBuf {
    let guard = store().read().unwrap_or_else(|e| e.into_inner());
    guard.locales_dir.clone()
}

pub fn load_errors() -> Vec<String> {
    let guard = store().read().unwrap_or_else(|e| e.into_inner());
    guard.errors.clone()
}

// 一键为全球开发者生成可翻译的完整 JSON 语言包模板（预填英文原词或当前参考词表）
pub fn export_locale_template(code: &str, name: &str, author: &str) -> Result<PathBuf, String> {
    let clean_code = code.trim();
    if clean_code.is_empty()
        || !clean_code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("语言代码仅支持字母、数字与连字符（如 fr-FR / es-ES / de-DE）".to_string());
    }
    let dir = locales_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建 locales 目录失败: {e}"))?;

    //以完整英文字典作为新语言包的译文底稿。
    let strings = parse_builtin(include_str!("../../../../locales/en-US.json")).strings;

    let display = if name.trim().is_empty() { clean_code } else { name.trim() };
    let pack = LocalePackFile {
        code: clean_code.to_string(),
        name: display.to_string(),
        native_name: display.to_string(),
        author: if author.trim().is_empty() {
            "Community".to_string()
        } else {
            author.trim().to_string()
        },
        version: env!("CARGO_PKG_VERSION").to_string(),
        fallback: "en-US".to_string(),
        aliases: vec![primary_lang(&normalize_code(clean_code))],
        strings,
    };
    let out_path = dir.join(format!("{clean_code}.json"));
    let json = serde_json::to_string_pretty(&pack)
        .map_err(|e| format!("序列化语言包模板失败: {e}"))?;
    std::fs::write(&out_path, json).map_err(|e| format!("写入语言包模板失败: {e}"))?;
    Ok(out_path)
}

impl Language {
    // 返回当前生效的标准 BCP-47 区域代码（透传给所有多语言插件）
    pub fn locale_code(self) -> &'static str {
        active_locale_code()
    }

    // 根据当前激活语言包返回本地化文本（优先查外部语言包，缺词时按回退链平滑兜底）
    #[inline]
    pub fn text<'a>(self, zh: &'a str, en: &'a str) -> &'a str {
        if let Ok(guard) = store().read() {
            let use_active_map = match self {
                Self::External => true,
                Self::ZhCn => guard.active_code.eq_ignore_ascii_case("zh-CN"),
                Self::EnUs => guard.active_code.eq_ignore_ascii_case("en-US"),
            };
            if use_active_map
                && !guard.active_map.is_empty()
                && let Some(&hit) = guard.active_map.get(en).or_else(|| guard.active_map.get(zh))
            {
                return hit;
            }
            return match self {
                Self::ZhCn => zh,
                Self::EnUs => en,
                Self::External => {
                    if guard.active_fallback_zh {
                        zh
                    } else {
                        en
                    }
                }
            };
        }
        match self {
            Self::ZhCn => zh,
            Self::EnUs | Self::External => en,
        }
    }
}

fn normalize_code(s: &str) -> String {
    s.trim().replace('_', "-").to_ascii_lowercase()
}

fn primary_lang(norm: &str) -> String {
    norm.split('-').next().unwrap_or("").to_string()
}

//内嵌词典在工作区测试中逐项核对。
fn parse_builtin(raw: &str) -> LocalePackFile {
    serde_json::from_str(raw).expect("内嵌语言包格式错误")
}

//安装目录缺少外部词典时仍可选择全部官方语言。
fn builtin_packs() -> impl Iterator<Item = LocalePackFile> {
    [
        include_str!("../../../../locales/zh-CN.json"),
        include_str!("../../../../locales/en-US.json"),
        include_str!("../../../../locales/zh-TW.json"),
        include_str!("../../../../locales/ja-JP.json"),
        include_str!("../../../../locales/ko-KR.json"),
    ].into_iter().map(parse_builtin)
}

//外部教程和插件可以沿用原文，也可以由语言包提供对应译文。
pub fn localized(source: &str) -> &str {
    let guard = store().read().unwrap_or_else(|e| e.into_inner());
    guard.active_map.get(source).copied().unwrap_or(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_resolution_supports_exact_alias_prefix_and_fallback() {
        let mut s = LocaleStore {
            locales_dir: PathBuf::from("locales"),
            system_locale: "ja-JP".to_string(),
            packs: vec![
                LoadedPack {
                    file: parse_builtin(include_str!("../../../../locales/zh-CN.json")),
                    source_path: None,
                    is_builtin: true,
                },
                LoadedPack {
                    file: parse_builtin(include_str!("../../../../locales/en-US.json")),
                    source_path: None,
                    is_builtin: true,
                },
                LoadedPack {
                    file: LocalePackFile {
                        code: "ja-JP".to_string(),
                        name: "日本語".to_string(),
                        native_name: "日本語".to_string(),
                        author: "Community".to_string(),
                        version: env!("CARGO_PKG_VERSION").to_string(),
                        fallback: "en-US".to_string(),
                        aliases: vec!["ja".to_string(), "jp".to_string()],
                        strings: BTreeMap::from([("File".to_string(), "ファイル".to_string())]),
                    },
                    source_path: None,
                    is_builtin: false,
                },
            ],
            errors: Vec::new(),
            active_code: "en-US",
            active_fallback_zh: false,
            active_map: HashMap::new(),
            interned: HashSet::new(),
        };

        // auto 匹配系统 ja-JP
        assert_eq!(s.activate("auto"), Language::External);
        assert_eq!(s.active_code, "ja-JP");
        assert_eq!(s.active_map.get("File"), Some(&"ファイル"));

        // 别名与主前缀匹配
        assert_eq!(s.packs[s.resolve_pack_index("jp")].file.code, "ja-JP");
        assert_eq!(s.packs[s.resolve_pack_index("zh-SG")].file.code, "zh-CN");
        assert_eq!(s.packs[s.resolve_pack_index("en-GB")].file.code, "en-US");
        // 未知语言安全回退到 en-US
        assert_eq!(s.packs[s.resolve_pack_index("xx-YY")].file.code, "en-US");
    }

    //五份发布词典应覆盖相同的控件及教程词条。
    #[test]
    fn shipped_locales_cover_the_same_controls_and_lessons() {
        let mut packs = builtin_packs();
        let reference = packs.next().unwrap();
        assert_ne!(reference.strings["Name"], reference.strings["Atlas Name"]);
        assert!(reference.strings.contains_key("基础上手"));
        for pack in packs {
            assert!(pack.strings.keys().eq(reference.strings.keys()), "{}", pack.code);
            assert!(pack.strings.values().all(|s| !s.trim().is_empty()), "{}", pack.code);
            assert_ne!(pack.strings["教程引导"], reference.strings["教程引导"], "{}", pack.code);
        }
    }
}
