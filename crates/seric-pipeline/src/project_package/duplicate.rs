//在源工程旁创建独立副本，已存在的副本按顺序编号。
use super::{commit, files::is_link, with_project_lock};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

//先确定空闲名称，再在工程锁内完整复制，以免覆盖之前的副本。
pub fn duplicate_project(src: &Path) -> Result<PathBuf, String> {
    with_project_lock(src, || {
        let meta = fs::symlink_metadata(src).map_err(|e| e.to_string())?;
        if is_link(&meta) || !(meta.is_dir() || meta.is_file()) {
            return Err(format!("不能复制链接或特殊文件：{}", src.display()));
        }
        let stem = src.file_stem().ok_or("工程名为空")?.to_string_lossy();
        let ext = if meta.is_dir() { "sericproj" } else { "seric" };
        let mut number = 1;
        let dst = loop {
            let name = if number == 1 {
                format!("{stem}_copy.{ext}")
            } else {
                format!("{stem}_copy_{number}.{ext}")
            };
            let path = src.with_file_name(name);
            match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => break path,
                Err(e) => return Err(e.to_string()),
                Ok(_) => number += 1,
            }
        };
        if meta.is_dir() {
            commit(
                &dst,
                |ready| copy_directory(src, ready).map_err(|e| e.to_string()),
                |_, _| Err(format!("副本已存在：{}", dst.display())),
            )?;
        } else {
            let parent = dst
                .parent()
                .filter(|dir| !dir.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
            let mut source = fs::File::open(src).map_err(|e| e.to_string())?;
            io::copy(&mut source, &mut temp).map_err(|e| e.to_string())?;
            temp.as_file()
                .set_permissions(meta.permissions())
                .map_err(|e| e.to_string())?;
            temp.as_file().sync_all().map_err(|e| e.to_string())?;
            temp.persist_noclobber(&dst)
                .map_err(|e| format!("创建副本 {} 失败：{e}", dst.display()))?;
        }
        Ok(dst)
    })
}

//只复制工程目录内的普通文件，读取错误交给事务清理。
fn copy_directory(src: &Path, dst: &Path) -> io::Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&from)?;
        if is_link(&meta) || !(meta.is_dir() || meta.is_file()) {
            return Err(io::Error::other(format!(
                "不能复制链接或特殊文件：{}",
                from.display()
            )));
        }
        if meta.is_dir() {
            fs::create_dir(&to)?;
            copy_directory(&from, &to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}
