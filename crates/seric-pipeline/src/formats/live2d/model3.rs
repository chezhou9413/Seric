// Live2D Cubism .model3.json 与 .cdi3.json 清单解析及资源自动发现

use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Model3Bundle {
    pub model_name: String,
    pub moc_path: PathBuf,
    pub texture_paths: Vec<PathBuf>,
    pub motion_entries: Vec<(String, PathBuf)>,
    pub param_display_names: HashMap<String, String>,
    // 仅作为 physics3.json 输出（未作为输入）的纯物理内部参数集合
    pub pure_physics_outputs: HashSet<String>,
}

#[derive(Deserialize)]
struct Model3Json {
    #[serde(rename = "FileReferences")]
    file_references: FileRefsJson,
}

#[derive(Deserialize)]
struct FileRefsJson {
    #[serde(rename = "Moc")]
    moc: String,
    #[serde(rename = "Textures", default)]
    textures: Vec<String>,
    #[serde(rename = "DisplayInfo", default)]
    display_info: Option<String>,
    #[serde(rename = "Physics", default)]
    physics: Option<String>,
    #[serde(rename = "Motions", default)]
    motions: BTreeMap<String, Vec<MotionRefJson>>,
}

#[derive(Deserialize)]
struct Physics3Json {
    #[serde(rename = "PhysicsSettings", default)]
    physics_settings: Vec<PhysicsSettingJson>,
}

#[derive(Deserialize)]
struct PhysicsSettingJson {
    #[serde(rename = "Input", default)]
    input: Vec<PhysicsInputJson>,
    #[serde(rename = "Output", default)]
    output: Vec<PhysicsOutputJson>,
}

#[derive(Deserialize)]
struct PhysicsInputJson {
    #[serde(rename = "Source")]
    source: PhysicsTargetJson,
}

#[derive(Deserialize)]
struct PhysicsOutputJson {
    #[serde(rename = "Destination")]
    destination: PhysicsTargetJson,
}

#[derive(Deserialize)]
struct PhysicsTargetJson {
    #[serde(rename = "Id", default)]
    id: String,
}

#[derive(Deserialize)]
struct MotionRefJson {
    #[serde(rename = "File")]
    file: String,
}

#[derive(Deserialize)]
struct Cdi3Json {
    #[serde(rename = "Parameters", default)]
    parameters: Vec<CdiEntryJson>,
}

#[derive(Deserialize)]
struct CdiEntryJson {
    #[serde(rename = "Id")]
    id: String,
    #[serde(rename = "Name", default)]
    name: String,
}

// 从 .model3.json 或直接从 .moc3 / .moc.bytes 解析模型资源清单
pub fn load_model3_bundle(input_path: &Path) -> Result<Model3Bundle, String> {
    let file_name = input_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if file_name.ends_with(".model3.json") || file_name == "model3.json" || file_name.ends_with(".json") {
        return parse_model3_file(input_path);
    }

    // 允许直接选择 .moc3 或 .moc.bytes：优先查找同目录 .model3.json，否则自动搜寻贴图与动作
    let base_dir = input_path.parent().unwrap_or_else(|| Path::new("."));
    if let Ok(entries) = std::fs::read_dir(base_dir) {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        let low = n.to_ascii_lowercase();
                        low.ends_with(".model3.json") || low == "model3.json"
                    })
                    .unwrap_or(false)
            })
            .collect();
        candidates.sort();
        for cand in candidates {
            if let Ok(bundle) = parse_model3_file(&cand)
                && same_file_name(&bundle.moc_path, input_path)
            {
                return Ok(bundle);
            }
        }
    }

    let model_name = clean_model_stem(input_path);
    let texture_paths = discover_sibling_textures(base_dir, &model_name);
    let motion_entries = discover_sibling_motions(base_dir);
    Ok(Model3Bundle {
        model_name,
        moc_path: input_path.to_path_buf(),
        texture_paths,
        motion_entries,
        param_display_names: HashMap::new(),
        pure_physics_outputs: HashSet::new(),
    })
}

fn parse_model3_file(json_path: &Path) -> Result<Model3Bundle, String> {
    let raw = std::fs::read_to_string(json_path)
        .map_err(|e| format!("读取 {} 失败: {e}", json_path.display()))?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    let parsed: Model3Json = serde_json::from_str(trimmed)
        .map_err(|e| format!("解析 model3.json 失败: {e}"))?;

    let base_dir = json_path.parent().unwrap_or_else(|| Path::new("."));
    let moc_path = base_dir.join(&parsed.file_references.moc);
    if !moc_path.is_file() {
        return Err(format!("找不到 model3.json 指向的 moc3 文件: {}", moc_path.display()));
    }

    let mut texture_paths = Vec::with_capacity(parsed.file_references.textures.len());
    for rel in &parsed.file_references.textures {
        let path = base_dir.join(rel);
        if !path.is_file() {
            return Err(format!("找不到 Live2D 贴图文件: {}", path.display()));
        }
        texture_paths.push(path);
    }

    let mut motion_entries = Vec::new();
    for (group, list) in &parsed.file_references.motions {
        for (idx, item) in list.iter().enumerate() {
            let path = base_dir.join(&item.file);
            if !path.is_file() {
                continue;
            }
            let clip_name = if list.len() == 1 {
                if group.is_empty() {
                    clean_motion_stem(&path)
                } else {
                    group.clone()
                }
            } else {
                let stem = clean_motion_stem(&path);
                if group.is_empty() {
                    stem
                } else {
                    format!("{group}_{idx}_{stem}")
                }
            };
            motion_entries.push((clip_name, path));
        }
    }

    // 将 Idle 待机动作排在首位，便于打开工程时默认预览待机状态
    if let Some(pos) = motion_entries
        .iter()
        .position(|(n, _)| n.eq_ignore_ascii_case("idle"))
        && pos > 0
    {
        let idle = motion_entries.remove(pos);
        motion_entries.insert(0, idle);
    }

    let mut param_display_names = HashMap::new();
    if let Some(cdi_rel) = &parsed.file_references.display_info
        && !cdi_rel.trim().is_empty()
    {
        let cdi_path = base_dir.join(cdi_rel);
        if cdi_path.exists() {
            let cdi_raw = std::fs::read_to_string(&cdi_path)
                .map_err(|e| format!("读取 {} 失败: {e}", cdi_path.display()))?;
            let cdi: Cdi3Json = serde_json::from_str(cdi_raw.trim_start_matches('\u{feff}'))
                .map_err(|e| format!("解析 {} 失败: {e}", cdi_path.display()))?;
            for p in cdi.parameters {
                if !p.id.is_empty() && !p.name.trim().is_empty() {
                    param_display_names.insert(p.id, p.name.trim().to_string());
                }
            }
        }
    }

    let mut pure_physics_outputs = HashSet::new();
    if let Some(phy_rel) = &parsed.file_references.physics
        && !phy_rel.trim().is_empty()
    {
        let phy_path = base_dir.join(phy_rel);
        if phy_path.exists() {
            let phy_raw = std::fs::read_to_string(&phy_path)
                .map_err(|e| format!("读取 {} 失败: {e}", phy_path.display()))?;
            let phy: Physics3Json = serde_json::from_str(phy_raw.trim_start_matches('\u{feff}'))
                .map_err(|e| format!("解析 {} 失败: {e}", phy_path.display()))?;
            let mut inputs = HashSet::new();
            let mut outputs = HashSet::new();
            for setting in phy.physics_settings {
                for inp in setting.input {
                    if !inp.source.id.is_empty() {
                        inputs.insert(inp.source.id);
                    }
                }
                for out in setting.output {
                    if !out.destination.id.is_empty() {
                        outputs.insert(out.destination.id);
                    }
                }
            }
            for id in outputs {
                if !inputs.contains(&id) {
                    pure_physics_outputs.insert(id);
                }
            }
        }
    }

    let model_name = if json_path
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("model3.json"))
    {
        clean_model_stem(&moc_path)
    } else {
        clean_model_stem(json_path)
    };
    Ok(Model3Bundle {
        model_name,
        moc_path,
        texture_paths,
        motion_entries,
        param_display_names,
        pure_physics_outputs,
    })
}

fn clean_model_stem(path: &Path) -> String {
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("live2d_model");
    for suffix in [".model3.json", ".moc3.bytes", ".moc.bytes", ".moc3", ".json"] {
        if let Some(stripped) = fname.strip_suffix(suffix)
            && !stripped.is_empty()
        {
            return stripped.to_string();
        }
    }
    if fname.eq_ignore_ascii_case("model3.json")
        && let Some(parent_name) = path.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str())
    {
        return parent_name.to_string();
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("live2d_model")
        .to_string()
}

fn clean_motion_stem(path: &Path) -> String {
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("Motion");
    for suffix in [".motion3.json", ".json"] {
        if let Some(stripped) = fname.strip_suffix(suffix)
            && !stripped.is_empty()
        {
            return stripped.to_string();
        }
    }
    fname.to_string()
}

fn same_file_name(a: &Path, b: &Path) -> bool {
    let fa = a.file_name().and_then(|s| s.to_str()).unwrap_or_default();
    let fb = b.file_name().and_then(|s| s.to_str()).unwrap_or_default();
    !fa.is_empty() && fa.eq_ignore_ascii_case(fb)
}

fn discover_sibling_textures(base_dir: &Path, model_name: &str) -> Vec<PathBuf> {
    let candidate_dirs = [
        base_dir.join(format!("{model_name}.2048")),
        base_dir.join(format!("{model_name}.4096")),
        base_dir.join(format!("{model_name}.1024")),
        base_dir.join("textures"),
        base_dir.to_path_buf(),
    ];
    for dir in candidate_dirs {
        if !dir.is_dir() {
            continue;
        }
        let mut pngs: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("png"))
            })
            .collect();
        pngs.sort();
        if !pngs.is_empty() {
            return pngs;
        }
    }
    Vec::new()
}

fn discover_sibling_motions(base_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for dir in [base_dir.join("motions"), base_dir.to_path_buf()] {
        if !dir.is_dir() {
            continue;
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(".motion3.json"))
            })
            .collect();
        files.sort();
        for f in files {
            out.push((clean_motion_stem(&f), f));
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}
