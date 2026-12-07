//编辑器与命令行共用工程包的读写锁、整包提交及中断恢复。
mod files;
mod duplicate;
pub use duplicate::duplicate_project;
use files::{carry_files, is_link, original_files};
use std::collections::{HashSet, hash_map::DefaultHasher};
use std::ffi::OsString;
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

const OWNER: &[u8] = b"Seric project package transaction\n";

//工程浏览器跳过尚未提交的副本，避免同一工程出现两份。
pub fn is_work_directory(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.') && n.ends_with(".seric-writing"))
}

//同一工程的读取、恢复和提交共用文件锁，编辑器关闭时操作系统会释放它。
fn with_lock<T>(dest: &Path, work: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    let parent = dest
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent).map_err(|e| format!("打开工程包父目录失败：{e}"))?;
    let name = dest.file_name().ok_or("缺少工程包目录名")?;
    let mut key = DefaultHasher::new();
    let path = parent.join(name);
    if cfg!(windows) {
        path.to_string_lossy().to_lowercase().hash(&mut key);
    } else {
        path.hash(&mut key);
    }
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(std::env::temp_dir().join(format!("seric-project-{:016x}.lock", key.finish())))
        .map_err(|e| format!("无法打开工程包读写锁：{e}"))?;
    lock.try_lock()
        .map_err(|e| format!("无法独占读写 {}：{e}", dest.display()))?;
    let mut scratch = OsString::from(".");
    scratch.push(name);
    scratch.push(".seric-writing");
    let scratch = parent.join(scratch);
    recover(dest, &scratch)?;
    work(&scratch)
}

//新目录已就位时可以清理事务。两次重命名之间断电时先恢复上一份目录。
fn recover(dest: &Path, scratch: &Path) -> Result<(), String> {
    if !scratch.try_exists().map_err(|e| e.to_string())? {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(scratch).map_err(|e| e.to_string())?;
    if is_link(&metadata) || fs::read(scratch.join("owner")).as_deref().ok() != Some(OWNER) {
        return Err(format!(
            "工程写入目录已被其他文件占用：{}",
            scratch.display()
        ));
    }
    let previous = scratch.join("previous");
    if previous.try_exists().map_err(|e| e.to_string())? {
        if !dest.try_exists().map_err(|e| e.to_string())? {
            fs::rename(&previous, dest).map_err(|e| {
                format!(
                    "恢复 {} 失败：{e}，原工程在 {}",
                    dest.display(),
                    previous.display()
                )
            })?;
        } else if scratch
            .join("ready")
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            return Err(format!(
                "工程目录已被占用，原工程保留在 {}",
                previous.display()
            ));
        }
    }
    fs::remove_dir_all(scratch)
        .map_err(|e| format!("清理工程写入目录 {} 失败：{e}", scratch.display()))
}

//独占访问同一个工程，读取多个文件或更新单文件时都使用同一把锁。
pub fn with_project_lock<T>(
    dest: &Path,
    operation: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    with_lock(dest, |_| operation())
}

//所有新资源写入完成后替换目录。上次导出后由用户放入的其他文件继续保留。
pub fn publish<T>(
    dest: &Path,
    write: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建工程父目录 {} 失败：{e}", parent.display()))?;
    }
    commit(dest, write, |previous, _| original_files(previous))
}

//角色交付使用同一套整目录提交；只替换原 SRB 实际登记的图集，保留引擎生成的元数据。
pub fn export_character(skeleton: &seric_core::SkeletonData, dest: &Path) -> Result<(), String> {
    let stem = dest.file_name().and_then(|s| s.to_str()).ok_or("需要指定角色目录名")?;
    let binary = PathBuf::from(format!("{stem}.srb"));
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    commit(dest, |ready| {
        let mut portable = skeleton.clone();
        if !portable.textures.is_empty() {
            let pages = ready.join("textures");
            fs::create_dir(&pages).map_err(|e| e.to_string())?;
            crate::copy_project_textures(&mut portable.textures, &pages, "textures")?;
            for page in &mut portable.textures {
                let path = ready.join(&page.path);
                let img = image::open(&path).map_err(|e| format!("读取图集透明度 {} 失败：{e}", path.display()))?;
                bake_pick_mask(page, img)?;
            }
        }
        //音轨用于编辑时间轴，游戏播放只依赖骨架和图集。
        portable.audio_tracks.clear();
        fs::write(ready.join(&binary), seric_core::encode_srb(&portable)?).map_err(|e| e.to_string())
    }, |previous, _| {
        let mut owned = HashSet::new();
        let previous_srb = previous.join(&binary);
        if previous_srb.try_exists().map_err(|e| e.to_string())? {
            let old = seric_core::decode_srb(&fs::read(previous_srb).map_err(|e| e.to_string())?)?;
            owned.insert(binary.clone());
            for tex in old.textures {
                let path = PathBuf::from(tex.path);
                if path.parent() == Some(Path::new("textures")) && path.file_name().is_some() {
                    owned.insert(path);
                }
            }
        }
        Ok(owned)
    })
}

//记录透明度达到 5% 的连续像素区间，运行时无需从显存读回图集。
pub(crate) fn bake_pick_mask(page: &mut seric_core::TextureAsset, image: image::DynamicImage) -> Result<(), String> {
    let img = image.into_rgba8();
    (page.width, page.height) = img.dimensions();
    page.width.checked_mul(page.height).ok_or_else(|| format!("图集 {} 超出点选索引范围", page.name))?;
    let mut edges = Vec::new();
    let mut inside = false;
    for (i, pixel) in img.pixels().enumerate() {
        let opaque = pixel[3] >= 13;
        if opaque != inside {
            edges.push(i as u32);
            inside = opaque;
        }
    }
    page.pick_alpha_edges = Some(edges);
    Ok(())
}

//主骨架编辑只替换明确写出的文件，原包里的附加角色、媒体和布局全部沿用。
pub fn update_primary<T>(
    dest: &Path,
    write: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    commit(dest, write, |_, ready| {
        Ok(["project.seric", "runtime/skeleton.srb", "manifest.json"]
            .into_iter()
            .filter(|name| ready.join(name).is_file())
            .map(PathBuf::from)
            .collect())
    })
}

//准备好完整内容后再短暂交换目录，各入口指明允许替换的原文件。
fn commit<T>(
    dest: &Path,
    write: impl FnOnce(&Path) -> Result<T, String>,
    replaced: impl FnOnce(&Path, &Path) -> Result<HashSet<PathBuf>, String>,
) -> Result<T, String> {
    with_lock(dest, |scratch| {
        fs::create_dir(scratch).map_err(|e| format!("创建工程写入目录失败：{e}"))?;
        if let Err(e) = fs::write(scratch.join("owner"), OWNER) {
            fs::remove_dir_all(scratch).map_err(|cleanup| {
                format!(
                    "写入事务标记失败：{e}。清理 {} 失败：{cleanup}",
                    scratch.display()
                )
            })?;
            return Err(format!("写入事务标记 {} 失败：{e}", scratch.display()));
        }
        let ready = scratch.join("ready");
        let previous = scratch.join("previous");
        let result = (|| {
            fs::create_dir(&ready).map_err(|e| e.to_string())?;
            let value = write(&ready)?;
            if dest.try_exists().map_err(|e| e.to_string())? {
                let meta = fs::symlink_metadata(dest).map_err(|e| e.to_string())?;
                if !meta.is_dir() || is_link(&meta) {
                    return Err(format!("目标不是普通工程包目录：{}", dest.display()));
                }
                let owned = replaced(dest, &ready)?;
                fs::rename(dest, &previous)
                    .map_err(|e| format!("无法替换正在使用的工程包 {}：{e}", dest.display()))?;
                carry_files(&previous, &ready, Path::new(""), &owned)
                    .map_err(|e| format!("保留工程附带文件失败：{e}"))?;
            }
            fs::rename(&ready, dest)
                .map_err(|e| format!("提交工程包 {} 失败：{e}", dest.display()))?;
            Ok(value)
        })();
        if let Err(e) = recover(dest, scratch) {
            return Err(match result {
                Ok(_) => e,
                Err(original) => format!("{original}；{e}"),
            });
        }
        result
    })
}

//素材导入器使用同一份工程、运行时和来源清单，素材授权由原作者决定。
pub(crate) fn write_import(
    dir: &Path,
    skeleton: &seric_core::SkeletonData,
    source: &str,
) -> Result<(), String> {
    let runtime = dir.join("runtime");
    fs::create_dir_all(&runtime).map_err(|e| format!("创建运行时目录失败：{e}"))?;
    crate::write_file_atomic(
        runtime.join("skeleton.srb"),
        seric_core::encode_srb(skeleton)?,
    )
    .map_err(|e| format!("写入 skeleton.srb 失败：{e}"))?;
    let manifest = serde_json::json!({"format":"seric-project-package","version":1,"project_name":skeleton.name,
        "source":source,"bones":skeleton.bones.len(),"slots":skeleton.slots.len(),"animations":skeleton.animations.len(),"textures":skeleton.textures.len()});
    crate::write_file_atomic(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("写入 manifest.json 失败：{e}"))?;
    crate::write_file_atomic(
        dir.join("project.seric"),
        seric_core::to_json_string(skeleton)?,
    )
    .map_err(|e| format!("写入 project.seric 失败：{e}"))
}

