// Blender 风格自包含单文件 .seric 工程容器（单文件内嵌骨架、多角色场景、贴图、音频与布局）

use seric_core::SkeletonData;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path};

// 单文件工程魔数（8 字节），用于与早期纯 JSON .seric 文件快速区分
pub const BUNDLE_MAGIC: &[u8; 8] = b"SERICB1\0";

// 判断字节流是否为自包含单文件 .seric 容器
pub fn is_single_file_bundle(bytes: &[u8]) -> bool {
    bytes.len() >= BUNDLE_MAGIC.len() && &bytes[..BUNDLE_MAGIC.len()] == BUNDLE_MAGIC
}

// 校验容器内部相对路径，禁止绝对路径或父目录穿越
fn validate_entry_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.contains('\\') || path.starts_with('/') {
        return Err(format!("工程容器内路径无效：{path}"));
    }
    let mut has_normal = false;
    for comp in Path::new(path).components() {
        match comp {
            Component::Normal(_) => has_normal = true,
            _ => return Err(format!("工程容器内路径包含非法片段：{path}")),
        }
    }
    if !has_normal {
        return Err(format!("工程容器内路径为空：{path}"));
    }
    Ok(())
}

// 将多条命名二进制载荷编码为单个 .seric 容器字节流
pub fn encode_bundle(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut seen = HashSet::with_capacity(entries.len());
    let mut total_size = BUNDLE_MAGIC.len() + 4;
    for &(name, data) in entries {
        validate_entry_path(name)?;
        if !seen.insert(name) {
            return Err(format!("工程容器内条目重复：{name}"));
        }
        total_size += 4 + name.len() + 8 + data.len();
    }

    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(BUNDLE_MAGIC);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for &(name, data) in entries {
        let nb = name.as_bytes();
        out.extend_from_slice(&(nb.len() as u32).to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(&(data.len() as u64).to_le_bytes());
        out.extend_from_slice(data);
    }
    Ok(out)
}

// 解码单文件 .seric 容器，返回全部命名条目
pub fn decode_bundle(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if !is_single_file_bundle(bytes) {
        return Err("不是有效的 Seric 单文件工程格式".to_string());
    }
    let mut pos = BUNDLE_MAGIC.len();
    if pos + 4 > bytes.len() {
        return Err("工程文件头损坏（缺少条目计数）".to_string());
    }
    let count = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
    pos += 4;

    let mut entries = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        if pos + 4 > bytes.len() {
            return Err("工程文件损坏（路径长度截断）".to_string());
        }
        let name_len = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if pos + name_len + 8 > bytes.len() {
            return Err("工程文件损坏（条目元数据截断）".to_string());
        }
        let name = std::str::from_utf8(&bytes[pos..pos + name_len])
            .map_err(|_| "工程容器条目名称不是有效 UTF-8".to_string())?
            .to_owned();
        validate_entry_path(&name)?;
        pos += name_len;

        let data_len = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        if pos + data_len > bytes.len() {
            return Err(format!("工程文件损坏（条目 {name} 数据截断）"));
        }
        entries.push((name, bytes[pos..pos + data_len].to_vec()));
        pos += data_len;
    }
    Ok(entries)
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
    for _ in 0..count.min(4096) {
        let mut lb = [0u8; 4];
        f.read_exact(&mut lb).ok()?;
        let name_len = u32::from_le_bytes(lb) as usize;
        if name_len == 0 || name_len > 1024 {
            return None;
        }
        let mut nb = vec![0u8; name_len];
        f.read_exact(&mut nb).ok()?;
        let name = std::str::from_utf8(&nb).ok()?;
        let mut db = [0u8; 8];
        f.read_exact(&mut db).ok()?;
        let data_len = u64::from_le_bytes(db);
        if name == "manifest.json" && data_len <= 1024 * 1024 {
            let mut body = vec![0u8; data_len as usize];
            f.read_exact(&mut body).ok()?;
            return serde_json::from_slice(&body).ok();
        }
        f.seek(SeekFrom::Current(data_len as i64)).ok()?;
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
pub fn unpack_bundle_media(entries: &[(String, Vec<u8>)], cache_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("创建工程缓存目录 {} 失败：{e}", cache_dir.display()))?;
    for (rel, data) in entries {
        if matches!(
            rel.as_str(),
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
