//编辑器和命令行共用的工程目录发现与清单摘要。
use serde::Deserialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

//目录工程以其目录作为入口，单文件工程以文件本身作为入口。
pub struct ProjectEntry {
    pub path: PathBuf,
    pub is_package: bool,
}

//清单只提供浏览工程所需的元数据，缺少字段时沿用默认值。
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct PackageManifestSummary {
    pub project_name: String,
    pub source: String,
    pub license: String,
    pub bones: usize,
    pub slots: usize,
    pub animations: usize,
    pub textures: usize,
}

//目录工程读取旁置清单，单文件工程按偏移读取内嵌清单。
pub fn read_package_manifest(path: &Path) -> Option<PackageManifestSummary> {
    if path.is_file() {
        let value = crate::single_file::read_bundle_manifest(path)?;
        serde_json::from_value(value).ok()
    } else {
        let bytes = fs::read(path.join("manifest.json")).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
}

//遍历根目录及两层子目录，跳过事务目录和已找到的工程包内部。
pub fn scan_projects(root: &Path) -> io::Result<Vec<ProjectEntry>> {
    let mut found = Vec::new();
    collect(fs::read_dir(root)?, 2, &mut found);
    Ok(found)
}

//保留可读的工程条目，单个子目录不可读时仍可列出同级工程。
fn collect(entries: fs::ReadDir, depth: usize, out: &mut Vec<ProjectEntry>) {
    for entry in entries.flatten() {
        let path = entry.path();
        if crate::project_package::is_work_directory(&path) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if path.join("project.seric").is_file() {
                out.push(ProjectEntry {
                    path,
                    is_package: true,
                });
            } else if depth > 0
                && let Ok(children) = fs::read_dir(path)
            {
                collect(children, depth - 1, out);
            }
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("seric"))
        {
            out.push(ProjectEntry {
                path,
                is_package: false,
            });
        }
    }
}
