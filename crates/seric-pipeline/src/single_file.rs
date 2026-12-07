//单文件工程的媒体收集、摘要读取与解包。
mod codec;
pub use codec::{Bundle, decode_bundle, encode_bundle, write_bundle_atomic};
use seric_core::SkeletonData;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path};

// 单文件工程魔数（8 字节），用于与早期纯 JSON .seric 文件快速区分
pub const BUNDLE_MAGIC: &[u8; 8] = b"SERICB1\0";

// 判断字节流是否为自包含单文件 .seric 容器
pub fn is_single_file_bundle(bytes: &[u8]) -> bool {
    bytes.starts_with(BUNDLE_MAGIC)
}

//校验容器中的相对路径，拒绝空片段、父级和平台路径前缀。
fn validate_entry_path(path: &str) -> Result<(), String> {
    if path.contains(['\\', ':', '\0']) || path.split('/').any(|part| {
        part.is_empty() || !matches!(Path::new(part).components().next(), Some(Component::Normal(_)))
    }) {
        return Err(format!("工程容器内路径无效：{path}"));
    }
    Ok(())
}

// 快速读取单文件 .seric 中的 manifest.json（按偏移跳过大体积贴图，供首页与工程管理器扫描）
pub fn read_bundle_manifest(path: &Path) -> Option<serde_json::Value> {
    let mut f = File::open(path).ok()?;
    let mut hdr = [0u8; 12];
    f.read_exact(&mut hdr).ok()?;
    if &hdr[..8] != BUNDLE_MAGIC {
        return None;
    }
    let count = u32::from_le_bytes(hdr[8..12].try_into().ok()?) as usize;
    let manifest_name = b"manifest.json";
    for _ in 0..count {
        let mut lb = [0u8; 4];
        f.read_exact(&mut lb).ok()?;
        let name_len = u32::from_le_bytes(lb) as usize;
        let is_manifest = if name_len == manifest_name.len() {
            let mut name = [0; b"manifest.json".len()];
            f.read_exact(&mut name).ok()?;
            &name == manifest_name
        } else {
            f.seek(SeekFrom::Current(name_len as i64)).ok()?;
            false
        };
        let mut db = [0u8; 8];
        f.read_exact(&mut db).ok()?;
        let data_len = u64::from_le_bytes(db);
        if is_manifest && data_len <= 1024 * 1024 {
            let mut body = vec![0u8; data_len as usize];
            f.read_exact(&mut body).ok()?;
            return serde_json::from_slice(&body).ok();
        }
        f.seek(SeekFrom::Current(i64::try_from(data_len).ok()?)).ok()?;
    }
    None
}

// 收集骨架引用的全部贴图与音轨原始字节，并将骨架内路径统一改写为容器内相对路径
pub fn collect_skeleton_asset_entries(
    skeleton: &mut SkeletonData,
    prefix: &str,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut ids = HashSet::new();
    let mut out = Vec::with_capacity(skeleton.textures.len() + skeleton.audio_tracks.len());
    for tex in &mut skeleton.textures {
        if !ids.insert(tex.id) {
            return Err(format!("纹理 ID 重复：{}", tex.id));
        }
        let src = Path::new(&tex.path);
        let bytes = fs::read(src)
            .map_err(|e| format!("无法读取贴图 {}（{}）：{e}", tex.name, src.display()))?;
        let base = src
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("texture.png");
        let id_prefix = format!("{}_", tex.id);
        let fname = format!("{id_prefix}{}", base.strip_prefix(&id_prefix).unwrap_or(base));
        let rel = if prefix.is_empty() {
            fname
        } else {
            format!("{prefix}/{fname}")
        };
        tex.path = rel.clone();
        out.push((rel, bytes));
    }
    for (idx, clip) in skeleton.audio_tracks.iter_mut().enumerate() {
        let src = Path::new(&clip.path);
        let bytes = fs::read(src)
            .map_err(|e| format!("无法读取音轨 {}（{}）：{e}", clip.name, src.display()))?;
        let base = src
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("audio.wav");
        let id_prefix = format!("audio_{idx}_");
        let fname = format!("{id_prefix}{}", base.strip_prefix(&id_prefix).unwrap_or(base));
        let rel = if prefix.is_empty() {
            fname
        } else {
            format!("{prefix}/{fname}")
        };
        clip.path = rel.clone();
        out.push((rel, bytes));
    }
    Ok(out)
}

// 计算容器内容指纹，用于稳定映射到本机缓存目录避免重复解包
pub fn bundle_cache_key(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}_{}", bytes.len())
}

// 将单文件容器内嵌的贴图、音频等媒体条目解包到本机缓存目录
pub fn unpack_bundle_media(
    entries: &[(impl AsRef<str>, impl AsRef<[u8]>)],
    cache_dir: &Path,
) -> Result<(), String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("创建工程缓存目录 {} 失败：{e}", cache_dir.display()))?;
    for (rel, data) in entries {
        let (rel, data) = (rel.as_ref(), data.as_ref());
        if matches!(
            rel,
            "project.json" | "manifest.json" | "workspace.json" | "runtime/skeleton.srb"
        ) {
            continue;
        }
        validate_entry_path(rel)?;
        let dst = cache_dir.join(rel);
        if dst.is_file()
            && fs::metadata(&dst).is_ok_and(|m| m.len() == data.len() as u64)
        {
            continue;
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建资源缓存目录 {} 失败：{e}", parent.display()))?;
        }
        crate::write_file_atomic(&dst, data)
            .map_err(|e| format!("解包工程资源 {rel} 失败：{e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::{AudioClipTrack, TextureAsset, demo::create_demo_skeleton};

    #[test]
    fn single_file_bundle_roundtrip_survives_deleting_source_assets() {
        let tmp = std::env::temp_dir().join(format!("seric_single_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let src_png = tmp.join("hero.png");
        let src_wav = tmp.join("bgm.wav");
        let fake_png = b"\x89PNG\r\n\x1a\nDEMO_PNG_BYTES_12345";
        let fake_wav = b"RIFF\x24\x00\x00\x00WAVEfmt DEMO_WAV";
        fs::write(&src_png, fake_png).unwrap();
        fs::write(&src_wav, fake_wav).unwrap();

        let mut skel = create_demo_skeleton();
        skel.textures.push(TextureAsset {
            pick_alpha_edges: None,
            id: 1,
            name: "hero".to_string(),
            path: src_png.to_string_lossy().into_owned(),
            width: 64,
            height: 64,
        });
        skel.audio_tracks.push(AudioClipTrack {
            name: "bgm".to_string(),
            path: src_wav.to_string_lossy().into_owned(),
            bpm: 120.0,
            start_time: 0.0,
            volume: 1.0,
            muted: false,
        });

        let asset_entries = collect_skeleton_asset_entries(&mut skel, "assets").unwrap();
        assert_eq!(skel.textures[0].path, "assets/1_hero.png");
        assert_eq!(skel.audio_tracks[0].path, "assets/audio_0_bgm.wav");

        let manifest = serde_json::json!({
            "format": "seric-single-project",
            "version": 1,
            "project_name": skel.name,
            "bones": skel.bones.len(),
            "slots": skel.slots.len(),
            "animations": skel.animations.len(),
            "textures": skel.textures.len(),
        });
        let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
        let proj_bytes = serde_json::to_vec(&skel).unwrap();

        let mut list: Vec<(&str, &[u8])> = vec![
            ("manifest.json", &manifest_bytes),
            ("project.json", &proj_bytes),
        ];
        for (k, v) in &asset_entries {
            list.push((k.as_str(), v.as_slice()));
        }
        let bundle = encode_bundle(&list).unwrap();
        assert!(is_single_file_bundle(&bundle));

        let out_file = tmp.join("hero.seric");
        fs::write(&out_file, &bundle).unwrap();

        // 删除源贴图和音频，模拟将单个 .seric 拷贝到另一台电脑打开
        fs::remove_file(&src_png).unwrap();
        fs::remove_file(&src_wav).unwrap();

        let read_m = read_bundle_manifest(&out_file).expect("应能跳过媒体直接读取清单");
        assert_eq!(read_m["project_name"], skel.name);
        assert_eq!(read_m["textures"], 1);

        let decoded = decode_bundle(&fs::read(&out_file).unwrap()).unwrap();
        let cache = tmp.join("cache");
        unpack_bundle_media(&decoded, &cache).unwrap();
        assert_eq!(fs::read(cache.join("assets/1_hero.png")).unwrap(), fake_png);
        assert_eq!(fs::read(cache.join("assets/audio_0_bgm.wav")).unwrap(), fake_wav);

        let _ = fs::remove_dir_all(&tmp);
    }
}
