//项目、自动备份和工程包共用同一份场景描述。

use super::io_ops::resolve_relative_assets;
use super::scene::{SceneState, SecondarySkeleton};
use super::{EditorConfig, SericApp};
use eframe::egui;
use serde::{Deserialize, Serialize};
use seric_core::{SkeletonData, compile_skeleton, from_json_str, to_json_string};
use std::path::{Component, Path};

//单文件直接内嵌骨架，工程包清单保存同目录内的文件名。
#[derive(Serialize, Deserialize)]
struct SceneEntry<T> {
    file: T,
    offset_x: f32,
    offset_y: f32,
    visible: bool,
    locked: bool,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SceneFile<T> {
    active_offset: [f32; 2],
    secondary: Vec<SceneEntry<T>>,
}

#[derive(Serialize, Deserialize)]
struct ProjectFile<T> {
    #[serde(flatten)]
    primary: T,
    #[serde(default = "Option::default", skip_serializing_if = "Option::is_none")]
    scene: Option<SceneFile<T>>,
}

impl SceneState {
    //用相同的排列顺序保存角色及其视口属性。
    pub(crate) fn describe<'a, T>(
        &'a self,
        mut serialize: impl FnMut(&'a SkeletonData) -> T,
    ) -> SceneFile<T> {
        let mut secondary = Vec::with_capacity(self.secondary.len());
        for entry in &self.secondary {
            secondary.push(SceneEntry {
                file: serialize(&entry.document.skeleton),
                offset_x: entry.offset.x,
                offset_y: entry.offset.y,
                visible: entry.visible,
                locked: entry.locked,
            });
        }
        SceneFile {
            active_offset: [self.active_offset.x, self.active_offset.y],
            secondary,
        }
    }

    //全部角色及资源均可读取后才返回新场景。
    fn assemble<T>(
        file: SceneFile<T>,
        config: &EditorConfig,
        mut read: impl FnMut(T) -> Result<SkeletonData, String>,
    ) -> Result<Self, String> {
        let mut secondary = Vec::with_capacity(file.secondary.len());
        for entry in file.secondary {
            let mut role = SecondarySkeleton::from_data(
                read(entry.file)?,
                egui::vec2(entry.offset_x, entry.offset_y),
                config,
            )?;
            role.visible = entry.visible;
            role.locked = entry.locked;
            secondary.push(role);
        }
        Ok(Self {
            secondary,
            active_offset: file.active_offset.into(),
        })
    }

    //读取工程包附加骨架，缺少可选清单表示单角色场景。
    pub(super) fn load_package(dir: &Path, config: &EditorConfig) -> Result<Self, String> {
        let secondary = dir.join("secondary");
        let manifest = secondary.join("scene.json");
        let text = match std::fs::read_to_string(&manifest) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(format!("读取 {} 失败：{err}", manifest.display())),
        };
        let file: SceneFile<String> =
            serde_json::from_str(&text).map_err(|e| format!("场景清单无效：{e}"))?;
        Self::assemble(file, config, |name| {
            let mut components = Path::new(&name).components();
            if !matches!(components.next(), Some(Component::Normal(_)))
                || components.next().is_some()
            {
                return Err(format!("场景清单需要同目录内的骨架文件名：{name}"));
            }
            let path = secondary.join(name);
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
            let mut skeleton =
                from_json_str(&text).map_err(|e| format!("{}：{e}", path.display()))?;
            resolve_relative_assets(&mut skeleton, &secondary);
            Ok(skeleton)
        })
    }
}

impl SericApp {
    //把当前主骨架和其余角色写入同一份工程快照。
    pub(super) fn project_json(&self) -> Result<String, String> {
        let scene =
            if self.scene.secondary.is_empty() && self.scene.active_offset == egui::Vec2::ZERO {
                None
            } else {
                Some(self.scene.describe(|skel| skel))
            };
        serde_json::to_string_pretty(&ProjectFile {
            primary: &self.document.skeleton,
            scene,
        })
        .map_err(|e| format!("序列化工程失败：{e}"))
    }

    //载入独立工程或备份，全部数据完成校验后交给调用方切换。
    pub(super) fn read_document(&self, path: &Path) -> Result<(SkeletonData, SceneState), String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
        let file: ProjectFile<SkeletonData> = serde_json::from_str(&text)
            .map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
        let prepare = |mut data: SkeletonData| {
            compile_skeleton(&mut data)?;
            if let Some(parent) = path.parent() {
                resolve_relative_assets(&mut data, parent);
            }
            Ok(data)
        };
        let scene = match file.scene {
            Some(scene) => SceneState::assemble(scene, &self.config, prepare)?,
            None => SceneState::default(),
        };
        Ok((prepare(file.primary)?, scene))
    }
}

impl<T: std::borrow::Borrow<SkeletonData>> SceneFile<T> {
    //文件菜单和导出中心交付相同的多角色工程，资源齐备后才替换原目录。
    pub(crate) fn write_project(
        &self,
        dest: &Path,
        mut primary: SkeletonData,
        workspace: Option<&EditorConfig>,
        include_srb: bool,
        pretty: bool,
    ) -> Result<usize, String> {
        seric_pipeline::project_package::publish(dest, |dir| {
            seric_pipeline::copy_project_assets(&mut primary, &dir.join("assets"), "assets")?;
            let mut size = 0;
            if include_srb {
                let runtime = dir.join("runtime");
                std::fs::create_dir(&runtime).map_err(|e| format!("创建运行时目录失败：{e}"))?;
                let bytes = seric_core::encode_srb(&primary)?;
                size = bytes.len();
                seric_pipeline::write_file_atomic(runtime.join("skeleton.srb"), bytes)
                    .map_err(|e| format!("写入 skeleton.srb 失败：{e}"))?;
            }
            if let Some(layout) = workspace {
                let bytes = serde_json::to_vec_pretty(layout)
                    .map_err(|e| format!("序列化布局失败：{e}"))?;
                seric_pipeline::write_file_atomic(dir.join("workspace.json"), bytes)
                    .map_err(|e| format!("写入 workspace.json 失败：{e}"))?;
            }
            let manifest = serde_json::json!({
                "format": "seric-project-package", "version": 1, "project_name": primary.name,
                "bones": primary.bones.len(), "slots": primary.slots.len(),
                "animations": primary.animations.len(), "textures": primary.textures.len()
            });
            let bytes =
                serde_json::to_vec_pretty(&manifest).map_err(|e| format!("序列化清单失败：{e}"))?;
            seric_pipeline::write_file_atomic(dir.join("manifest.json"), bytes)
                .map_err(|e| format!("写入 manifest.json 失败：{e}"))?;
            self.save_package(dir)?;
            let bytes = if pretty {
                serde_json::to_vec_pretty(&primary)
            } else {
                serde_json::to_vec(&primary)
            }
            .map_err(|e| format!("序列化工程失败：{e}"))?;
            seric_pipeline::write_file_atomic(dir.join("project.seric"), bytes)
                .map_err(|e| format!("写入 project.seric 失败：{e}"))?;
            Ok(size)
        })
    }

    //每个附加骨架分别写入自己的资源目录。
    pub(super) fn save_package(&self, pkg_dir: &Path) -> Result<(), String> {
        let sec_dir = pkg_dir.join("secondary");
        if !sec_dir.exists() && self.secondary.is_empty() && self.active_offset == [0.0; 2] {
            return Ok(());
        }
        std::fs::create_dir_all(&sec_dir).map_err(|e| format!("创建附加骨架目录失败：{e}"))?;
        let mut secondary = Vec::with_capacity(self.secondary.len());
        for (i, entry) in self.secondary.iter().enumerate() {
            let name = format!("skeleton_{i:02}.seric");
            let assets = format!("assets_{i:02}");
            let mut portable = entry.file.borrow().clone();
            seric_pipeline::copy_project_assets(&mut portable, &sec_dir.join(&assets), &assets)?;
            seric_pipeline::write_file_atomic(sec_dir.join(&name), to_json_string(&portable)?)
                .map_err(|e| format!("写入附加骨架 {name} 失败：{e}"))?;
            secondary.push(SceneEntry {
                file: name,
                offset_x: entry.offset_x,
                offset_y: entry.offset_y,
                visible: entry.visible,
                locked: entry.locked,
            });
        }
        let manifest = SceneFile {
            active_offset: self.active_offset,
            secondary,
        };
        let text = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("序列化场景清单失败：{e}"))?;
        seric_pipeline::write_file_atomic(sec_dir.join("scene.json"), text)
            .map_err(|e| format!("写入场景清单失败：{e}"))
    }
}
