//命令行编辑只改动主骨架。未参与操作的附加场景及媒体路径按原文件保存。
use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};
use seric_core::{SkeletonData, compile_skeleton, encode_srb, from_json_str};
use seric_pipeline::single_file::{self, Bundle};
use seric_pipeline::{project_package, resolve_relative_assets, write_file_atomic};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub(super) struct Original {
    file: PathBuf,
    package: Option<PathBuf>,
    raw_bytes: Vec<u8>,
}

//编辑动作只读取骨架，保留原始文件供提交时核对。
pub(super) fn load(path: &Path) -> Result<(SkeletonData, Original), String> {
    let original = Original::read(path)?;
    let skeleton = original.skeleton()?.0;
    Ok((skeleton, original))
}

//渲染和导出将相对媒体路径解析到工程目录或单文件缓存。
pub(crate) fn load_project_with_paths(path: &Path) -> Result<SkeletonData, String> {
    let original = Original::read(path)?;
    let (mut skeleton, bundle) = original.skeleton()?;
    if let Some(bundle) = bundle {
        let cache = std::env::temp_dir().join("seric-cli-cache")
            .join(single_file::bundle_cache_key(&original.raw_bytes));
        single_file::unpack_bundle_media(bundle.entries(), &cache)?;
        resolve_relative_assets(&mut skeleton, &cache);
    } else if let Some(dir) = original.file.parent() {
        resolve_relative_assets(&mut skeleton, dir);
    }
    Ok(skeleton)
}

impl Original {
    //在工程锁内读取主文件，确保各条目来自同一版本。
    fn read(path: &Path) -> Result<Self, String> {
        let path = std::path::absolute(path).map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
        let is_package = path.is_dir() || path.extension().is_some_and(|s| s.eq_ignore_ascii_case("sericproj"));
        let file = if is_package { path.join("project.seric") } else { path.clone() };
        let raw_bytes = project_package::with_project_lock(&path, || {
            std::fs::read(&file).map_err(|e| format!("读取工程 {} 失败：{e}", file.display()))
        })?;
        Ok(Self { file, package: is_package.then_some(path), raw_bytes })
    }

    //普通工程直接借用 JSON，单文件工程只建立条目索引。
    fn bundle(&self) -> Result<Option<Bundle<'_>>, String> {
        (self.package.is_none() && single_file::is_single_file_bundle(&self.raw_bytes))
            .then(|| Bundle::parse(&self.raw_bytes)).transpose()
    }

    //从同一份原文读取骨架和场景字段。
    fn project_json<'a>(&'a self, bundle: Option<&Bundle<'a>>) -> Result<&'a [u8], String> {
        bundle.map_or(Ok(self.raw_bytes.as_slice()), Bundle::project_json)
    }

    //编译主骨架并保留索引，以便需要媒体的调用者解包。
    fn skeleton(&self) -> Result<(SkeletonData, Option<Bundle<'_>>), String> {
        let bundle = self.bundle()?;
        let text = std::str::from_utf8(self.project_json(bundle.as_ref())?)
            .map_err(|_| format!("工程 {} 的 JSON 不是有效的 UTF-8", self.file.display()))?;
        Ok((from_json_str(text)?, bundle))
    }

    //持锁分块核对原文件，提交前识别并发更改。
    fn check_current(&self) -> Result<(), String> {
        let compare = || -> std::io::Result<bool> {
            let mut reader = BufReader::new(std::fs::File::open(&self.file)?);
            let mut remaining = self.raw_bytes.as_slice();
            loop {
                let chunk = reader.fill_buf()?;
                if chunk.is_empty() { return Ok(remaining.is_empty()); }
                let Some(rest) = remaining.strip_prefix(chunk) else { return Ok(false) };
                remaining = rest;
                let len = chunk.len();
                reader.consume(len);
            }
        };
        if !compare().map_err(|e| format!("核对 {} 失败：{e}", self.file.display()))? {
            return Err("工程已被其他操作更改，请重新读取后再编辑".into());
        }
        Ok(())
    }
    //只解析保存所需的场景字段，逐字保留附加骨架与内嵌资源。
    pub(super) fn save(&self, data: &mut SkeletonData) -> Result<(), String> {
        #[derive(Deserialize)]
        struct Scene<'a> {
            #[serde(borrow)]
            scene: Option<&'a RawValue>,
        }
        #[derive(Serialize)]
        struct Document<'a> {
            #[serde(flatten)]
            primary: &'a SkeletonData,
            #[serde(skip_serializing_if = "Option::is_none")]
            scene: Option<&'a RawValue>,
        }
        compile_skeleton(data)?;
        let bundle = self.bundle()?;
        let original: Scene = serde_json::from_slice(self.project_json(bundle.as_ref())?)
            .map_err(|e| format!("读取原场景失败：{e}"))?;
        let json = serde_json::to_vec_pretty(&Document {
            primary: data,
            scene: original.scene,
        })
        .map_err(|e| format!("序列化工程失败：{e}"))?;
        if let Some(bundle) = bundle {
            project_package::with_project_lock(&self.file, || {
                self.check_current()?;
                let srb = encode_srb(data)?;
                let manifest = bundle.get("manifest.json")
                    .map(|bytes| updated_manifest_slice(bytes, data)).transpose()?;
                let mut entries = bundle.entries().to_vec();
                for (name, bytes) in &mut entries {
                    match *name {
                        "project.json" => *bytes = &json,
                        "runtime/skeleton.srb" => *bytes = &srb,
                        "manifest.json" => *bytes = manifest.as_deref().unwrap(),
                        _ => {}
                    }
                }
                if bundle.get("runtime/skeleton.srb").is_none() {
                    entries.push(("runtime/skeleton.srb", &srb));
                }
                single_file::write_bundle_atomic(&self.file, &entries).map(|_| ())
            })
        } else if let Some(dir) = &self.package {
            project_package::update_primary(dir, |ready| {
                self.check_current()?;
                std::fs::create_dir(ready.join("runtime"))
                    .map_err(|e| format!("准备运行时目录失败：{e}"))?;
                write_file_atomic(ready.join("runtime/skeleton.srb"), encode_srb(data)?)
                    .map_err(|e| format!("更新运行时文件失败：{e}"))?;
                if let Some(manifest) = updated_manifest(dir, data)? {
                    write_file_atomic(ready.join("manifest.json"), manifest)
                        .map_err(|e| format!("更新工程清单失败：{e}"))?;
                }
                write_file_atomic(ready.join("project.seric"), &json)
                    .map_err(|e| format!("写入主骨架失败：{e}"))
            })
        } else {
            project_package::with_project_lock(&self.file, || {
                self.check_current()?;
                write_file_atomic(&self.file, &json)
                    .map_err(|e| format!("写入 {} 失败：{e}", self.file.display()))
            })
        }
    }
}

//已有清单同步更新数量，保留项目作者和素材来源等其余字段。
fn updated_manifest_slice(text: &[u8], data: &SkeletonData) -> Result<Vec<u8>, String> {
    let mut manifest: serde_json::Map<String, Value> =
        serde_json::from_slice(text).map_err(|e| format!("原工程清单无效：{e}"))?;
    manifest.insert("project_name".into(), Value::String(data.name.clone()));
    for (key, n) in [
        ("bones", data.bones.len()),
        ("slots", data.slots.len()),
        ("animations", data.animations.len()),
        ("textures", data.textures.len()),
    ] {
        manifest.insert(key.into(), Value::from(n));
    }
    serde_json::to_vec_pretty(&manifest).map_err(|e| format!("序列化工程清单失败：{e}"))
}

fn updated_manifest(dir: &Path, data: &SkeletonData) -> Result<Option<Vec<u8>>, String> {
    let path = dir.join("manifest.json");
    let text = match std::fs::read(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("读取 {} 失败：{e}", path.display())),
    };
    updated_manifest_slice(&text, data).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    //通过实际 MCP 编辑动作修改骨骼，单文件和工程目录中的附加角色均可原样读回。
    #[test]
    fn bone_edit_preserves_scene_media_and_concurrent_changes() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("seric-mcp-edit-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut source = serde_json::to_value(seric_core::demo::create_demo_skeleton()).unwrap();
        let scene = serde_json::json!({"active_offset":[2,3],"secondary":[{"file":source.clone(),"offset_x":4,"offset_y":0,"visible":true,"locked":true}]});
        source["scene"] = scene;
        source["audio_tracks"] = serde_json::json!([{"name":"Cue","path":"assets/cue.wav"}]);
        for pkg in [false, true] {
            let target = dir.join(if pkg {
                "scene.sericproj"
            } else {
                "scene.seric"
            });
            let file = if pkg {
                std::fs::create_dir(&target).unwrap();
                std::fs::write(target.join("notes.txt"), "保留").unwrap();
                std::fs::write(target.join("manifest.json"), r#"{"source":"artist"}"#).unwrap();
                target.join("project.seric")
            } else {
                target.clone()
            };
            #[derive(Deserialize)]
            struct OriginalScene<'a> {
                #[serde(borrow)]
                scene: &'a RawValue,
            }
            let original_text = serde_json::to_vec(&source).unwrap();
            let original_scene: OriginalScene = serde_json::from_slice(&original_text).unwrap();
            std::fs::write(&file, &original_text).unwrap();
            let (mut args_data, old) = load(&target).unwrap();
            super::super::project_ops::tool_edit_bone(
                &serde_json::json!({"project_path":target,"action":"add","name":"测试骨"}),
            )
            .unwrap();
            let edited_text = std::fs::read(&file).unwrap();
            let edited_scene: OriginalScene = serde_json::from_slice(&edited_text).unwrap();
            assert_eq!(edited_scene.scene.get(), original_scene.scene.get());
            let edited: Value = serde_json::from_slice(&edited_text).unwrap();
            assert_eq!(edited["audio_tracks"][0]["path"], "assets/cue.wav");
            assert_eq!(
                edited["bones"].as_array().unwrap().len(),
                args_data.bones.len() + 1
            );
            assert!(
                old.save(&mut args_data)
                    .unwrap_err()
                    .contains("其他操作")
            );
            if pkg {
                assert_eq!(
                    std::fs::read_to_string(target.join("notes.txt")).unwrap(),
                    "保留"
                );
                let m: Value =
                    serde_json::from_slice(&std::fs::read(target.join("manifest.json")).unwrap())
                        .unwrap();
                assert_eq!(m["source"], "artist");
                assert_eq!(m["bones"], edited["bones"].as_array().unwrap().len());
                assert!(target.join("runtime/skeleton.srb").is_file());
            }
        }
        // 同时验证 Blender 风格自包含单文件 .seric 容器的读写、并发检测与内嵌资产保留
        let bundle_path = dir.join("packed.seric");
        let original_text = serde_json::to_vec(&source).unwrap();
        let manifest_init = br#"{"source":"artist","bones":0}"#;
        let fake_png = b"\x89PNG\r\n\x1a\nDEMO";
        let packed = seric_pipeline::single_file::encode_bundle(&[
            ("manifest.json", manifest_init),
            ("project.json", &original_text),
            ("assets/1_face.png", fake_png),
        ])
        .unwrap();
        std::fs::write(&bundle_path, packed).unwrap();
        let (mut bundle_data, old_bundle) = load(&bundle_path).unwrap();
        super::super::project_ops::tool_edit_bone(
            &serde_json::json!({"project_path":bundle_path,"action":"add","name":"单文件测试骨"}),
        )
        .unwrap();
        let (reloaded, _) = load(&bundle_path).unwrap();
        assert_eq!(reloaded.bones.len(), bundle_data.bones.len() + 1);
        let decoded = seric_pipeline::single_file::decode_bundle(&std::fs::read(&bundle_path).unwrap()).unwrap();
        assert!(decoded.iter().any(|(n, b)| n == "assets/1_face.png" && b == fake_png));
        assert!(decoded.iter().any(|(n, _)| n == "runtime/skeleton.srb"));
        let manifest_val = seric_pipeline::single_file::read_bundle_manifest(&bundle_path).unwrap();
        assert_eq!(manifest_val["source"], "artist");
        assert_eq!(manifest_val["bones"], reloaded.bones.len());
        assert!(old_bundle.save(&mut bundle_data).unwrap_err().contains("其他操作"));

        std::fs::remove_dir_all(dir).unwrap();
    }
}
