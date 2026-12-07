//项目、自动备份和工程包共用同一份场景描述。

use super::io_ops::resolve_relative_assets;
use super::scene::{SceneState, SecondarySkeleton};
use super::{EditorConfig, SericApp};
use eframe::egui;
use serde::{Deserialize, Serialize};
use seric_core::{SkeletonData, compile_skeleton, from_json_str};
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

    //载入自包含单文件 .seric 工程（或纯 JSON 快照），全部数据与贴图校验通过后交给调用方切换。
    pub(crate) fn read_document(&self, path: &Path) -> Result<(SkeletonData, SceneState), String> {
        let raw = std::fs::read(path)
            .map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
        if seric_pipeline::single_file::is_single_file_bundle(&raw) {
            let entries = seric_pipeline::single_file::decode_bundle(&raw)?;
            let cache_dir = crate::platform::user_dir("cache/projects")
                .join(seric_pipeline::single_file::bundle_cache_key(&raw));
            seric_pipeline::single_file::unpack_bundle_media(&entries, &cache_dir)?;
            let proj_bytes = entries
                .iter()
                .find(|(k, _)| k == "project.json")
                .map(|(_, v)| v.as_slice())
                .ok_or_else(|| format!("单文件工程 {} 缺少 project.json", path.display()))?;
            let file: ProjectFile<SkeletonData> = serde_json::from_slice(proj_bytes)
                .map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
            let prepare = |mut data: SkeletonData| {
                compile_skeleton(&mut data)?;
                resolve_relative_assets(&mut data, &cache_dir);
                Ok(data)
            };
            let scene = match file.scene {
                Some(scene) => SceneState::assemble(scene, &self.config, prepare)?,
                None => SceneState::default(),
            };
            return Ok((prepare(file.primary)?, scene));
        }

        let text = String::from_utf8(raw)
            .map_err(|_| format!("读取 {} 失败：文件不是有效的 UTF-8 JSON 或 Seric 容器", path.display()))?;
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
    // 导出 Blender 风格自包含单文件 .seric（主骨架、附加角色、全部贴图与音频、可选 SRB 与布局一次性内嵌）
    pub(crate) fn write_single_file(
        &self,
        dest: &Path,
        mut primary: SkeletonData,
        workspace: Option<&EditorConfig>,
        include_srb: bool,
        pretty: bool,
    ) -> Result<(usize, usize), String> {
        let mut owned_entries: Vec<(String, Vec<u8>)> = Vec::new();
        owned_entries.extend(
            seric_pipeline::single_file::collect_skeleton_asset_entries(&mut primary, "assets")?,
        );

        let scene_opt = if self.secondary.is_empty() && self.active_offset == [0.0; 2] {
            None
        } else {
            let mut sec_entries = Vec::with_capacity(self.secondary.len());
            for (i, entry) in self.secondary.iter().enumerate() {
                let mut sec_skel = entry.file.borrow().clone();
                let prefix = format!("secondary/{i:02}/assets");
                owned_entries.extend(
                    seric_pipeline::single_file::collect_skeleton_asset_entries(&mut sec_skel, &prefix)?,
                );
                sec_entries.push(SceneEntry {
                    file: sec_skel,
                    offset_x: entry.offset_x,
                    offset_y: entry.offset_y,
                    visible: entry.visible,
                    locked: entry.locked,
                });
            }
            Some(SceneFile {
                active_offset: self.active_offset,
                secondary: sec_entries,
            })
        };

        let manifest = serde_json::json!({
            "format": "seric-single-project",
            "version": 1,
            "project_name": primary.name,
            "bones": primary.bones.len(),
            "slots": primary.slots.len(),
            "animations": primary.animations.len(),
            "textures": primary.textures.len()
        });
        let manifest_bytes = serde_json::to_vec(&manifest)
            .map_err(|e| format!("序列化工程清单失败：{e}"))?;

        let srb_bytes = if include_srb {
            Some(seric_core::encode_srb(&primary)?)
        } else {
            None
        };
        let srb_len = srb_bytes.as_ref().map_or(0, Vec::len);

        let workspace_bytes = match workspace {
            Some(cfg) => Some(
                serde_json::to_vec_pretty(cfg)
                    .map_err(|e| format!("序列化工作区布局失败：{e}"))?,
            ),
            None => None,
        };

        let project_payload = ProjectFile {
            primary,
            scene: scene_opt,
        };
        let project_bytes = if pretty {
            serde_json::to_vec_pretty(&project_payload)
        } else {
            serde_json::to_vec(&project_payload)
        }
        .map_err(|e| format!("序列化单文件工程失败：{e}"))?;

        let mut bundle_refs: Vec<(&str, &[u8])> = Vec::with_capacity(owned_entries.len() + 4);
        bundle_refs.push(("manifest.json", &manifest_bytes));
        bundle_refs.push(("project.json", &project_bytes));
        if let Some(wb) = &workspace_bytes {
            bundle_refs.push(("workspace.json", wb));
        }
        if let Some(sb) = &srb_bytes {
            bundle_refs.push(("runtime/skeleton.srb", sb));
        }
        for (name, bytes) in &owned_entries {
            bundle_refs.push((name.as_str(), bytes.as_slice()));
        }

        let packed = seric_pipeline::single_file::encode_bundle(&bundle_refs)?;
        let total_len = packed.len();
        seric_pipeline::write_file_atomic(dest, packed)
            .map_err(|e| format!("写入单文件工程 {} 失败：{e}", dest.display()))?;
        Ok((total_len, srb_len))
    }
}
