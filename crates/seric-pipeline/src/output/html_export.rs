//生成内嵌骨架、贴图与 WebAssembly 播放器的离线预览。

use seric_core::{SkeletonData, compile_skeleton};
use std::collections::HashMap;
use std::path::Path;

// 导出单文件交互式 HTML5 预览页，支持动画切换、多皮肤叠加、时间轴拖动、缩放平移与碰撞框/挂点显示
#[cfg(test)]
pub fn export_interactive_html(
    skeleton: &SkeletonData,
    out_html_path: &Path,
) -> Result<usize, String> {
    export_interactive_html_with_options(skeleton, out_html_path, &skeleton.name, [960, 540])
}

//按导出中心的标题和画布大小生成可离线打开的网页。
pub fn export_interactive_html_with_options(
    skeleton: &SkeletonData,
    out_html_path: &Path,
    page_title: &str,
    [width, height]: [u32; 2],
) -> Result<usize, String> {
    if width == 0 || height == 0 {
        return Err("预览画布尺寸必须大于零".into());
    }
    if let Some(parent) = out_html_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 HTML 输出目录失败: {e}"))?;
    }

    let mut compiled = skeleton.clone();
    compile_skeleton(&mut compiled)?;

    // 将外部贴图编码为内嵌 Data URL，避免本地 file:// 打开时的跨域限制
    let mut tex_urls: HashMap<u32, String> = HashMap::new();
    for tex in &mut compiled.textures {
        let p = Path::new(&tex.path);
        let bytes = std::fs::read(p)
            .map_err(|e| format!("读取贴图 {}（{}）失败：{e}", tex.name, p.display()))?;
        let mime = image::guess_format(&bytes)
            .map_err(|e| format!("无法识别贴图 {}：{e}", p.display()))?
            .to_mime_type();
        let image = image::load_from_memory(&bytes).map_err(|e| format!("读取图集透明度 {} 失败：{e}", p.display()))?;
        crate::project_package::bake_pick_mask(tex, image)?;
        tex_urls.insert(
            tex.id,
            format!("data:{mime};base64,{}", encode_base64(&bytes)),
        );
    }

    let skel_json = serde_json::to_string(&compiled)
        .map_err(|e| format!("序列化骨架 JSON 失败: {e}"))?
        .replace('<', "\\u003c");
    let tex_json = serde_json::to_string(&tex_urls)
        .map_err(|e| format!("序列化贴图数据失败: {e}"))?
        .replace('<', "\\u003c");
    let title = page_title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    //离线交付页直接内嵌与 SDK 相同的播放器和已编译内核。
    let wasm = encode_base64(include_bytes!(
        "../../../../runtimes/seric-web/seric_ffi.wasm"
    ));
    let ui = include_str!("preview_ui.html")
        .replace("@WIDTH@", &width.to_string())
        .replace("@HEIGHT@", &height.to_string());
    let library = include_str!("../../../../runtimes/seric-web/src/player.js");
    let controls = include_str!("preview_controls.js");
    let html = format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title} · Seric</title>{ui}<script type=\"module\">{library}\nconst SKEL = {skel_json};\nconst TEXTURES = {tex_json};\nconst WASM = '{wasm}';\n{controls}</script></body></html>"
    );

    crate::write_file_atomic(out_html_path, html.as_bytes())
        .map_err(|e| format!("写入 HTML5 预览 '{}' 失败: {e}", out_html_path.display()))?;
    Ok(html.len())
}

// 轻量 Base64 编码器（零外部依赖）
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::rasterizer::ExportOptions;
    use crate::output::video_export::{VideoFormat, export_video};

    // 验证单文件交互式 HTML5 预览与零依赖原生 AVI 视频导出
    #[test]
    fn html5_and_native_avi_exports_produce_valid_files() {
        let skel = seric_core::demo::create_demo_skeleton();
        let tmp = std::env::temp_dir().join("seric_test_media_export");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let html_path = tmp.join("preview.html");
        let len = export_interactive_html(&skel, &html_path).unwrap();
        assert!(len > 2000);
        let text = std::fs::read_to_string(&html_path).unwrap();
        assert!(text.contains("<canvas") && text.contains("const SKEL ="));

        let avi_path = tmp.join("clip.avi");
        let opts = ExportOptions {
            width: 64,
            height: 64,
            fps: 6,
            end_time: Some(0.4),
            physics_warmup: false,
            ..Default::default()
        };
        let frames = export_video(&skel, opts, VideoFormat::NativeAvi, &avi_path).unwrap();
        assert!(frames >= 2);
        let avi = std::fs::read(&avi_path).unwrap();
        assert!(avi.len() > 1024 && &avi[0..4] == b"RIFF" && &avi[8..12] == b"AVI ");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
