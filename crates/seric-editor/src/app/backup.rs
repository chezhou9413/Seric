//自动备份使用独立扩展名，滚动清理只处理编辑器生成的快照。

use super::{AppScreen, SericApp};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BACKUP_EXTENSION: &str = "sericbackup";

//备份列表的磁盘信息。
#[derive(Debug, Clone)]
pub struct BackupEntry {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
    modified: SystemTime,
}

//在空闲界面也按真实经过时间安排下次快照。
#[derive(Default)]
pub struct BackupState {
    since: Option<Instant>,
    pub last_auto_revision: Option<u64>,
    pub last_backup_note: String,
    pub cached_entries: Vec<BackupEntry>,
    pub scanned_dir: Option<PathBuf>,
}

impl BackupState {
    // 切换工程后清空自动备份计时与上次已备份修订号
    pub fn reset_for_new_skeleton(&mut self) {
        self.since = None;
        self.last_auto_revision = None;
    }
}

//仅在当前工程实际发生新编辑后定时备份，避免空白工程或挂机状态刷屏冲掉旧备份。
pub fn tick_auto_backup(app: &mut SericApp, ctx: &egui::Context) {
    if !app.config.auto_backup_enabled
        || app.tutorial.sandbox_backup.is_some()
        || app.panels.screen != AppScreen::Editor
    {
        app.backup.since = None;
        return;
    }
    let cur_rev = app.document.history.revision();
    if cur_rev == 0 || app.backup.last_auto_revision == Some(cur_rev) {
        app.backup.since = None;
        return;
    }
    let interval =
        Duration::from_secs(app.config.auto_backup_interval_mins.clamp(1, 60) as u64 * 60);
    let elapsed = app.backup.since.get_or_insert_with(Instant::now).elapsed();
    if elapsed >= interval {
        app.backup.since = Some(Instant::now());
        match create_backup_now(app, "auto") {
            Ok(_) => app.backup.last_auto_revision = Some(cur_rev),
            Err(err) => {
                app.backup.last_backup_note = err.clone();
                app.status_message = err;
            }
        }
        ctx.request_repaint_after(interval);
    } else {
        ctx.request_repaint_after(interval - elapsed);
    }
}

//先原子写入完整场景，再清理同目录内超出数量上限的专用快照。
pub fn create_backup_now(app: &mut SericApp, tag: &str) -> Result<PathBuf, String> {
    let dir = resolve_backup_dir(&app.config.auto_backup_dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("创建备份目录 {} 失败：{e}", dir.display()))?;
    let stem: String = app
        .document
        .skeleton
        .name
        .chars()
        .take(36)
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("读取备份时间失败：{e}"))?
        .as_nanos();
    let name = format!(
        "seric-{stem}-{tag}-{ts}-{}.{BACKUP_EXTENSION}",
        std::process::id()
    );
    let path = dir.join(&name);
    seric_pipeline::write_file_atomic(&path, app.project_json()?)
        .map_err(|e| format!("写入备份 {} 失败：{e}", path.display()))?;
    let mut entries = scan_backups(&dir)?;
    let keep = app.config.auto_backup_max_files.clamp(3, 50);
    for old in entries.drain(keep.min(entries.len())..) {
        std::fs::remove_file(&old.path)
            .map_err(|e| format!("清理旧备份 {} 失败：{e}", old.path.display()))?;
    }
    app.backup.cached_entries = entries;
    app.backup.scanned_dir = Some(dir);
    app.backup.last_backup_note = format!("已备份：{name}");
    Ok(path)
}

//只列出应用专用的备份文件，按修改时间从近到远排列。
pub fn scan_backups(dir: &Path) -> Result<Vec<BackupEntry>, String> {
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("读取备份目录 {} 失败：{e}", dir.display())),
    };
    let mut out = Vec::new();
    for entry in rd {
        let entry = entry.map_err(|e| format!("读取备份目录条目失败：{e}"))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("seric-")
            || path.extension().and_then(|s| s.to_str()) != Some(BACKUP_EXTENSION)
        {
            continue;
        }
        let meta = entry
            .metadata()
            .map_err(|e| format!("读取备份 {name} 的属性失败：{e}"))?;
        if !meta.is_file() || entry.file_type().map_err(|e| e.to_string())?.is_symlink() {
            continue;
        }
        let modified = meta
            .modified()
            .map_err(|e| format!("读取备份时间失败：{e}"))?;
        out.push(BackupEntry {
            path,
            name,
            size_bytes: meta.len(),
            modified,
        });
    }
    out.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| b.name.cmp(&a.name))
    });
    Ok(out)
}

//先完整读取要恢复的场景，再保留当前工程的恢复前快照。
pub fn restore_backup(app: &mut SericApp, ctx: &egui::Context, path: &Path) {
    match app
        .read_document(path)
        .and_then(|project| create_backup_now(app, "before-restore").map(|_| project))
    {
        Ok((data, scene)) => {
            app.replace_skeleton(ctx, data, format!("已从备份恢复：{}", path.display()));
            app.scene = scene;
        }
        Err(err) => app.status_message = err,
    }
}

//偏好设置未指定目录时，使用应用工作目录中的备份文件夹。
pub fn resolve_backup_dir(configured: &str) -> PathBuf {
    if configured.trim().is_empty() {
        PathBuf::from("backups")
    } else {
        PathBuf::from(configured.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_backup_creates_prunes_and_parses() {
        let tmp = std::env::temp_dir().join(format!("seric_backup_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut app = SericApp::new();
        app.config.auto_backup_dir = tmp.to_string_lossy().into_owned();
        app.config.auto_backup_max_files = 3;

        let user_project = tmp.join("客户原稿.seric");
        std::fs::write(&user_project, b"project").unwrap();
        app.duplicate_active_as_secondary();
        for tag in ["t1", "t2", "t3", "t4", "t5"] {
            let p = create_backup_now(&mut app, tag).unwrap();
            assert!(p.is_file());
        }

        let remaining = scan_backups(&tmp).unwrap();
        assert_eq!(remaining.len(), 3);
        assert_eq!(std::fs::read(user_project).unwrap(), b"project");
        let (restored, scene) = app.read_document(&remaining[0].path).unwrap();
        assert_eq!(scene.secondary.len(), 1);
        assert_eq!(restored.name, app.document.skeleton.name);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
