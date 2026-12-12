//保存、关闭和自动备份共用提交时刻的工程版本。
use super::{SericApp, backup};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

//线程只返回磁盘结果，工作区状态由界面线程更新。
pub(super) struct SaveResult {
    revision: u64,
    backup: Option<Result<String, String>>,
    project: Option<Result<SavedProject, String>>,
}

//用于更新最近工程和后续保存的磁盘版本。
struct SavedProject {
    path: PathBuf,
    name: String,
    fingerprint: String,
    message: String,
    portable: bool,
}

//对话框和最近列表可能以不同形式表示同一文件。
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    a == b || match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b || cfg!(windows) && a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
        _ => false,
    }
}

impl SericApp {
    //只读取各角色的修订和场景属性，不在每帧复制动画数据。
    pub(crate) fn project_revision(&self) -> u64 {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        let mut role = |doc: &super::session::DocumentState, offset: eframe::egui::Vec2, visible: bool, locked: bool| {
            (doc.id, doc.history.revision(), offset.x.to_bits(), offset.y.to_bits(), visible, locked).hash(&mut hash);
        };
        role(&self.document, self.scene.active_offset, true, false);
        for sec in &self.scene.secondary {
            role(&sec.document, sec.offset, sec.visible, sec.locked);
        }
        hash.finish()
    }

    //手动保存和定时备份只在界面线程取得一次快照。
    pub(super) fn queue_save(&mut self, dest: Option<PathBuf>, portable: bool) {
        let revision = self.project_revision();
        let expected = self.backup.file.as_ref()
            .filter(|(path, _)| dest.as_ref().is_some_and(|d| same_file(path, d)))
            .map(|(_, fingerprint)| fingerprint.clone());
        if portable && expected.is_some() {
            self.status_message = "导出目标是正在编辑的工程，请选择其他文件名".into();
            return;
        }
        let config = self.config.clone();
        let primary = self.document.skeleton.clone();
        let scene = self.scene.describe(Clone::clone);
        let backup_enabled = config.auto_backup_enabled && self.tutorial.sandbox_backup.is_none();
        if dest.is_some() { self.status_message = "正在保存工程…".into(); }
        let job = std::thread::Builder::new().name("seric-save".into()).spawn(move || {
            let mut result = SaveResult { revision, backup: None, project: None };
            let name = primary.name.clone();
            let bundle = match scene.prepare_bundle(primary, Some(&config.workspace_layout()), portable, false) {
                Ok(bundle) => bundle,
                Err(err) => {
                    if dest.is_some() { result.project = Some(Err(err)); }
                    else { result.backup = Some(Err(err)); }
                    return result;
                }
            };
            if backup_enabled {
                let tag = if dest.is_none() { "auto" } else if portable { "pre_pkg" } else { "pre_save" };
                result.backup = Some(backup::write_backup(&config, tag, &name, &bundle).map(|(_, note)| note));
            }
            if let Some(path) = dest {
                result.project = Some(bundle.save(&path, expected.as_deref()).map(|(bytes, fingerprint)| {
                    let action = if portable { "已导出便携工程" } else { "已保存工程" };
                    let message = format!("{action} {}（{:.1} KB）", path.display(), bytes as f64 / 1024.0);
                    SavedProject { path, fingerprint, name, message, portable }
                }));
            }
            result
        });
        match job {
            Ok(job) => self.backup.pending = Some(job),
            Err(err) => self.status_message = format!("无法启动保存线程：{err}"),
        }
    }

    //关闭或切换前等待磁盘结果，后台编辑产生的后续修订仍然未保存。
    pub(crate) fn poll_save(&mut self, wait: bool) -> bool {
        if !wait && self.backup.pending.as_ref().is_some_and(|job| !job.is_finished()) { return true; }
        let Some(job) = self.backup.pending.take() else { return true; };
        let Ok(result) = job.join() else {
            self.status_message = "保存线程异常退出，当前工程仍保留在编辑器中".into();
            return false;
        };
        let mut warning = None;
        if let Some(backup) = result.backup {
            self.backup.scanned_dir = None;
            match backup {
                Ok(note) => {
                    self.backup.last_auto_revision = Some(result.revision);
                    self.backup.last_backup_note = note;
                }
                Err(error) => {
                    self.backup.last_backup_note = format!("备份失败：{error}");
                    warning = Some(self.backup.last_backup_note.clone());
                }
            }
        }
        if let Some(project) = result.project {
            match project {
                Ok(SavedProject { path, fingerprint, name, message, portable }) => {
                    self.config.push_recent(name, path.to_string_lossy().into_owned(), false);
                    if !portable {
                        self.backup.file = Some((path, fingerprint));
                        self.backup.saved_revision = result.revision;
                    }
                    self.status_message = message;
                    self.save_config();
                }
                Err(error) => {
                    self.status_message = format!("保存失败：{error}");
                    return false;
                }
            }
        }
        if let Some(error) = warning {
            self.status_message.push_str(&format!("（{error}）"));
        }
        true
    }

    //教学练习只修改副本，实际工程在退出练习后另行判断。
    pub(super) fn has_unsaved_changes(&self) -> bool {
        self.tutorial.sandbox_backup.is_none() && self.project_revision() != self.backup.saved_revision
    }

    //工程布局仅用于本次会话，原布局可随时切回。
    pub(crate) fn toggle_project_workspace(&mut self) {
        if let Some(layout) = &mut self.backup.workspace {
            self.config.swap_workspace(layout);
            self.backup.using_project_layout = !self.backup.using_project_layout;
            self.switch_editor_mode(self.config.pages[self.config.active_page].mode);
        }
    }
}
