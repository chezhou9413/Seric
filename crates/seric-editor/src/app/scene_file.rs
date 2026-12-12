//项目、自动备份和工程包共用同一份场景描述。

use super::scene::{SceneState, SecondarySkeleton};
use super::{EditorConfig, SericApp};
use eframe::egui;
use serde::{Deserialize, Serialize};
use seric_core::{SkeletonData, compile_skeleton, from_json_str};
use seric_pipeline::{resolve_relative_assets, single_file};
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

//与读到的同一份文件内容绑定，避免把之后的磁盘修改误认为原版。
pub(super) struct ProjectSource {
    pub fingerprint: String,
    pub workspace: Option<Result<crate::config::workspace::WorkspaceLayout, String>>,
}

impl SericApp {
    //载入自包含单文件 .seric 工程（或纯 JSON 快照），全部数据与贴图校验通过后交给调用方切换。
    pub(crate) fn read_document(&self, path: &Path) -> Result<(SkeletonData, SceneState), String> {
        self.read_project(path).map(|(data, scene, _)| (data, scene))
    }

    //同时读取文件版本和可选布局，布局损坏不阻止打开工程。
    pub(super) fn read_project(&self, path: &Path) -> Result<(SkeletonData, SceneState, ProjectSource), String> {
        let raw = std::fs::read(path)
            .map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
        let mut source = ProjectSource {
            fingerprint: super::updater_crypto::sha256_bytes(&raw),
            workspace: None,
        };
        let cache;
        let (json, base) = if single_file::is_single_file_bundle(&raw) {
            let bundle = single_file::Bundle::parse(&raw)?;
            let json = bundle.project_json()?;
            source.workspace = bundle.get("workspace.json").map(crate::config::workspace::WorkspaceLayout::read);
            cache = crate::platform::user_dir("cache/projects").join(single_file::bundle_cache_key(&raw));
            single_file::unpack_bundle_media(bundle.entries(), &cache)?;
            (json, Some(cache.as_path()))
        } else {
            (raw.as_slice(), path.parent())
        };
        let file: ProjectFile<SkeletonData> = serde_json::from_slice(json)
            .map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
        let prepare = |mut data: SkeletonData| {
            compile_skeleton(&mut data)?;
            if let Some(base) = base {
                resolve_relative_assets(&mut data, base);
            }
            Ok(data)
        };
        let scene = match file.scene {
            Some(scene) => SceneState::assemble(scene, &self.config, prepare)?,
            None => SceneState::default(),
        };
        Ok((prepare(file.primary)?, scene, source))
    }
}

impl SceneFile<SkeletonData> {
    //导出前逐个处理附加角色的资源清单。
    pub(crate) fn skeletons_mut(&mut self) -> impl Iterator<Item = &mut SkeletonData> {
        self.secondary.iter_mut().map(|entry| &mut entry.file)
    }

    //把场景及其媒体写入单文件工程，附带所选布局和运行时数据。
    pub(crate) fn write_single_file(
        self,
        dest: &Path,
        primary: SkeletonData,
        workspace: Option<&crate::config::workspace::WorkspaceLayout>,
        include_srb: bool,
        pretty: bool,
    ) -> Result<(usize, usize), String> {
        let bundle = self.prepare_bundle(primary, workspace, include_srb, pretty)?;
        let size = seric_pipeline::project_package::with_project_lock(dest, || bundle.write(dest))?;
        Ok((size, bundle.srb_len))
    }

    //主工程与保存前备份共用相同的媒体和序列化结果。
    pub(super) fn prepare_bundle(
        mut self,
        mut primary: SkeletonData,
        workspace: Option<&crate::config::workspace::WorkspaceLayout>,
        include_srb: bool,
        pretty: bool,
    ) -> Result<ProjectBundle, String> {
        compile_skeleton(&mut primary)?;
        for entry in &mut self.secondary {
            compile_skeleton(&mut entry.file).map_err(|err| format!("附加角色「{}」：{err}", entry.file.name))?;
        }
        let mut owned_entries = single_file::collect_skeleton_asset_entries(&mut primary, "assets")?;
        for (i, entry) in self.secondary.iter_mut().enumerate() {
            let prefix = format!("secondary/{i:02}/assets");
            owned_entries.extend(single_file::collect_skeleton_asset_entries(&mut entry.file, &prefix)?);
        }
        let scene_opt = (!self.secondary.is_empty() || self.active_offset != [0.0; 2]).then_some(self);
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

        drop(project_payload);
        //部分非有限数在 JSON 中会被编码为空值，写入前核对实际可读性。
        serde_json::from_slice::<ProjectFile<SkeletonData>>(&project_bytes)
            .map_err(|err| format!("工程数据无法重新读取：{err}"))?;
        let mut entries = Vec::with_capacity(owned_entries.len() + 4);
        entries.push(("manifest.json".into(), manifest_bytes));
        entries.push(("project.json".into(), project_bytes));
        if let Some(bytes) = workspace_bytes { entries.push(("workspace.json".into(), bytes)); }
        if let Some(bytes) = srb_bytes { entries.push(("runtime/skeleton.srb".into(), bytes)); }
        entries.append(&mut owned_entries);
        Ok(ProjectBundle { entries, srb_len })
    }
}

//只读的单文件内容，写入多个目标时不重复解码媒体或复制骨架。
pub(super) struct ProjectBundle {
    entries: Vec<(String, Vec<u8>)>,
    srb_len: usize,
}

impl ProjectBundle {
    //原子写入新快照或已锁定的工程。
    pub(super) fn write(&self, dest: &Path) -> Result<usize, String> {
        let refs: Vec<_> = self.entries.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
        single_file::write_bundle_atomic(dest, &refs)
    }

    //仅编辑器持有的工程需要跟踪版本，读取和更新版本均在写锁内进行。
    pub(super) fn save(&self, dest: &Path, expected: Option<&str>) -> Result<(usize, String), String> {
        seric_pipeline::project_package::with_project_lock(dest, || {
            if let Some(old) = expected
                && super::updater_crypto::sha256_file(dest)
                    .map_err(|err| format!("{err}，请另存为新文件"))? != old
            {
                return Err("磁盘工程已被其他窗口或工具更新，请另存为新文件或重新打开".into());
            }
            let size = self.write(dest)?;
            Ok((size, super::updater_crypto::sha256_file(dest)?))
        })
    }
}
