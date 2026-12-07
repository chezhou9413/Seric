//命令行编辑只改动主骨架。未参与操作的附加场景及媒体路径按原文件保存。
use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};
use seric_core::{SkeletonData, compile_skeleton, encode_srb, from_json_str};
use seric_pipeline::{project_package, write_file_atomic};
use std::path::{Path, PathBuf};

pub(super) struct Original {
    pub(super) file: PathBuf,
    pub(super) asset_root: Option<PathBuf>,
    package: Option<PathBuf>,
    bundle: Option<Vec<(String, Vec<u8>)>>,
    raw_bytes: Vec<u8>,
    text: String,
}

//在单文件容器或工程包就绪后读取主骨架，保留原始载荷供提交时核对并发修改。
pub(super) fn load(path: &Path) -> Result<(SkeletonData, Original), String> {
    let path =
        std::path::absolute(path).map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
    let is_package = path.is_dir()
        || path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("sericproj"));
    let file = if is_package {
        path.join("project.seric")
    } else {
        path.clone()
    };
    let raw_bytes = project_package::with_project_lock(&path, || {
        std::fs::read(&file).map_err(|e| format!("读取工程 {} 失败：{e}", file.display()))
    })?;
    if !is_package && seric_pipeline::single_file::is_single_file_bundle(&raw_bytes) {
        let entries = seric_pipeline::single_file::decode_bundle(&raw_bytes)?;
        let project_bytes = entries
            .iter()
            .find(|(name, _)| name == "project.json")
            .map(|(_, bytes)| bytes)
            .ok_or_else(|| format!("单文件工程 {} 缺少 project.json", file.display()))?;
        let text = String::from_utf8(project_bytes.clone())
            .map_err(|_| format!("单文件工程 {} 内 project.json 编码无效", file.display()))?;
        let cache_dir = std::env::temp_dir()
            .join("seric-cli-cache")
            .join(seric_pipeline::single_file::bundle_cache_key(&raw_bytes));
        seric_pipeline::single_file::unpack_bundle_media(&entries, &cache_dir)?;
        let skeleton = from_json_str(&text)?;
        return Ok((
            skeleton,
            Original {
                file,
                asset_root: Some(cache_dir),
                package: None,
                bundle: Some(entries),
                raw_bytes,
                text,
            },
        ));
    }
    let text = String::from_utf8(raw_bytes.clone())
        .map_err(|_| format!("读取工程 {} 失败：内容不是有效的 UTF-8", file.display()))?;
    let skeleton = from_json_str(&text)?;
    Ok((
        skeleton,
        Original {
            file,
            asset_root: None,
            package: is_package.then_some(path),
            bundle: None,
            raw_bytes,
            text,
        },
    ))
}

impl Original {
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
        let original: Scene =
            serde_json::from_str(&self.text).map_err(|e| format!("读取原场景失败：{e}"))?;
        let json = serde_json::to_vec_pretty(&Document {
            primary: data,
            scene: original.scene,
        })
        .map_err(|e| format!("序列化工程失败：{e}"))?;
        let current = || {
            let content = std::fs::read(&self.file)
                .map_err(|e| format!("核对 {} 失败：{e}", self.file.display()))?;
            if content != self.raw_bytes {
                return Err("工程已被其他操作更改，请重新读取后再编辑".to_string());
            }
            Ok(())
        };
        if let Some(entries) = &self.bundle {
            project_package::with_project_lock(&self.file, || {
                current()?;
                let srb = encode_srb(data)?;
                let mut rebuilt: Vec<(String, Vec<u8>)> = Vec::with_capacity(entries.len() + 1);
                let mut wrote_srb = false;
                for (name, bytes) in entries {
                    if name == "project.json" {
                        rebuilt.push((name.clone(), json.clone()));
                    } else if name == "runtime/skeleton.srb" {
                        rebuilt.push((name.clone(), srb.clone()));
                        wrote_srb = true;
                    } else if name == "manifest.json" {
                        let updated = updated_manifest_slice(bytes, data)?;
                        rebuilt.push((name.clone(), updated));
                    } else {
                        rebuilt.push((name.clone(), bytes.clone()));
                    }
                }
                if !wrote_srb {
                    rebuilt.push(("runtime/skeleton.srb".to_string(), srb));
                }
                let refs: Vec<(&str, &[u8])> = rebuilt
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_slice()))
                    .collect();
                let packed = seric_pipeline::single_file::encode_bundle(&refs)?;
                write_file_atomic(&self.file, packed)
                    .map_err(|e| format!("写入 {} 失败：{e}", self.file.display()))
            })
        } else if let Some(dir) = &self.package {
            project_package::update_primary(dir, |ready| {
                current()?;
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
                current()?;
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
