//识别工程生成的文件并携带用户附加的资料。
use serde::Deserialize;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

//只把已有工程明确列出的资源计入可替换文件，自行添加的素材、说明和子目录照常携带。
pub(super) fn original_files(dir: &Path) -> Result<HashSet<PathBuf>, String> {
    let mut owned = HashSet::new();
    if fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .next()
        .is_none()
    {
        return Ok(owned);
    }
    collect_assets(
        dir,
        Path::new("project.seric"),
        Path::new("assets"),
        &mut owned,
    )?;
    let manifest = Path::new("secondary/scene.json");
    if dir.join(manifest).try_exists().map_err(|e| e.to_string())? {
        #[derive(Deserialize)]
        struct Entry {
            file: String,
        }
        #[derive(Deserialize)]
        struct Scene {
            secondary: Vec<Entry>,
        }
        let scene: Scene = read_json(&dir.join(manifest))?;
        for (index, entry) in scene.secondary.into_iter().enumerate() {
            let name = Path::new(&entry.file);
            if !matches!(
                name.components().collect::<Vec<_>>().as_slice(),
                [Component::Normal(_)]
            ) {
                return Err("原场景清单包含无效骨架文件名".into());
            }
            collect_assets(
                dir,
                &Path::new("secondary").join(name),
                &PathBuf::from(format!("assets_{index:02}")),
                &mut owned,
            )?;
        }
        owned.insert(manifest.into());
    }
    owned.extend(["runtime/skeleton.srb", "workspace.json", "manifest.json"].map(PathBuf::from));
    Ok(owned)
}

//从旧工程只反序列化资源路径，不复制骨骼、顶点或动画。
fn collect_assets(
    root: &Path,
    file: &Path,
    prefix: &Path,
    owned: &mut HashSet<PathBuf>,
) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Asset {
        path: String,
    }
    #[derive(Deserialize)]
    struct Assets {
        #[serde(rename = "bones")]
        _bones: serde::de::IgnoredAny,
        #[serde(default)]
        textures: Vec<Asset>,
        #[serde(default)]
        audio_tracks: Vec<Asset>,
    }
    let Assets {
        textures,
        audio_tracks,
        ..
    } = read_json(&root.join(file))?;
    let base = file.parent().unwrap_or(Path::new(""));
    for asset in textures.into_iter().chain(audio_tracks) {
        let path = Path::new(&asset.path);
        if path.starts_with(prefix) && path.components().all(|c| matches!(c, Component::Normal(_)))
        {
            owned.insert(base.join(path));
        }
    }
    owned.insert(file.into());
    Ok(())
}

//读取既有清单失败时保留现有目录，向用户报告出错文件。
fn read_json<T: serde::de::DeserializeOwned>(file: &Path) -> Result<T, String> {
    let io = File::open(file).map_err(|e| format!("无法读取原工程 {}：{e}", file.display()))?;
    serde_json::from_reader(std::io::BufReader::new(io))
        .map_err(|e| format!("原工程文件 {} 无效：{e}", file.display()))
}

//跨目录链接不属于工程包内容，拒绝替换并保留使用它的原工程。
pub(super) fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

//尽量保留原数据块；不支持硬链接的文件系统逐文件复制。
pub(super) fn carry_files(
    source: &Path,
    dest: &Path,
    relative: &Path,
    owned: &HashSet<PathBuf>,
) -> io::Result<()> {
    for item in fs::read_dir(source.join(relative))? {
        let item = item?;
        let path = relative.join(item.file_name());
        let meta = fs::symlink_metadata(item.path())?;
        if is_link(&meta) {
            return Err(io::Error::other(format!(
                "{} 是文件系统链接",
                item.path().display()
            )));
        }
        if meta.is_dir() {
            fs::create_dir_all(dest.join(&path))?;
            carry_files(source, dest, &path, owned)?;
        } else if !owned.contains(&path) {
            if dest.join(&path).try_exists()? {
                return Err(io::Error::other(format!(
                    "输出与工程自带文件同名：{}",
                    path.display()
                )));
            }
            if !meta.is_file() {
                return Err(io::Error::other(format!(
                    "无法携带特殊文件 {}",
                    item.path().display()
                )));
            }
            if fs::hard_link(item.path(), dest.join(&path)).is_err() {
                fs::copy(item.path(), dest.join(&path))?;
            }
        }
    }
    Ok(())
}
