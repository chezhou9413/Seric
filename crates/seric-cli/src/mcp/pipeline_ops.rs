// MCP 格式转换、图集打包、二进制编译与离线渲染工具集

use super::project_ops::load_project_with_paths;
use super::{opt_f32, req_str};
use serde_json::{Value, json};
use seric_core::{SkeletonData, encode_srb, to_json_string};
use seric_pipeline::{
    ExportOptions, export_gif, export_png_sequence, export_single_frame, export_spine_to_files,
    import_dragonbones_to_package, import_live2d_to_package, import_psd_to_package,
    import_spine_to_package, pack_skeleton_atlas,
};
use std::path::Path;

pub fn tool_import_spine(args: &Value) -> Result<Value, String> {
    let input = Path::new(req_str(args, "input_path")?);
    let out_pkg = Path::new(req_str(args, "output_package")?);
    let atlas = args.get("atlas_path").and_then(Value::as_str).map(Path::new);
    let title = args.get("title").and_then(Value::as_str);
    let rep = import_spine_to_package(input, atlas, out_pkg, title)?;
    Ok(json!({
        "status": "ok",
        "spine_version": rep.spine_version,
        "output_package": out_pkg.display().to_string(),
        "bones": rep.bone_count,
        "slots": rep.slot_count,
        "skins": rep.skin_count,
        "constraints": rep.constraint_count,
        "animations": rep.anim_count,
        "textures": rep.texture_count
    }))
}

pub fn tool_import_live2d(args: &Value) -> Result<Value, String> {
    let input = Path::new(req_str(args, "input_path")?);
    let out_pkg = Path::new(req_str(args, "output_package")?);
    let title = args.get("title").and_then(Value::as_str);
    let rep = import_live2d_to_package(input, out_pkg, title)?;
    Ok(json!({
        "status": "ok",
        "moc_version": rep.moc_version,
        "output_package": out_pkg.display().to_string(),
        "bones": rep.bone_count,
        "artmeshes": rep.artmesh_count,
        "slots": rep.slot_count,
        "clippings": rep.clipping_count,
        "skins": rep.skin_count,
        "sliders": rep.slider_count,
        "animations": rep.anim_count,
        "textures": rep.texture_count
    }))
}

pub fn tool_export_spine(args: &Value) -> Result<Value, String> {
    let skel = load_project_with_paths(Path::new(req_str(args, "project_path")?))?;
    let out_json = Path::new(req_str(args, "output_json")?);
    let fps = opt_f32(args, "fps").unwrap_or(24.0);
    let rep = export_spine_to_files(&skel, out_json, fps)?;
    Ok(json!({
        "status": "ok",
        "json_path": rep.json_path.display().to_string(),
        "atlas_path": rep.atlas_path.map(|p| p.display().to_string()),
        "bones": rep.bone_count,
        "slots": rep.slot_count,
        "animations": rep.anim_count
    }))
}

pub fn tool_import_dragonbones(args: &Value) -> Result<Value, String> {
    let rep = import_dragonbones_to_package(
        Path::new(req_str(args, "ske_json")?),
        Path::new(req_str(args, "tex_json")?),
        Path::new(req_str(args, "tex_png")?),
        Path::new(req_str(args, "output_package")?),
        args.get("title").and_then(Value::as_str),
        None,
    )?;
    Ok(json!({
        "status": "ok",
        "armature": rep.armature_name,
        "bones": rep.bone_count,
        "slots": rep.slot_count,
        "animations": rep.anim_count
    }))
}

pub fn tool_import_psd(args: &Value) -> Result<Value, String> {
    let psd = Path::new(req_str(args, "psd_path")?);
    let out_dir = Path::new(req_str(args, "output_dir")?);
    let rep = import_psd_to_package(psd, out_dir)?;
    let proj_path = out_dir.join("project.seric");
    Ok(json!({
        "status": "ok",
        "project_path": proj_path.display().to_string(),
        "canvas": [rep.canvas_width, rep.canvas_height],
        "layers": rep.layer_count
    }))
}

pub fn tool_pack_atlas(args: &Value) -> Result<Value, String> {
    let mut skel = load_project_with_paths(Path::new(req_str(args, "project_path")?))?;
    let out_dir = Path::new(req_str(args, "output_dir")?);
    let pad = args.get("padding").and_then(Value::as_u64).unwrap_or(2) as u32;
    let rep = pack_skeleton_atlas(&mut skel, out_dir, pad)?;
    seric_pipeline::write_file_atomic(out_dir.join("project.seric"), to_json_string(&skel)?)
        .map_err(|e| format!("写入工程失败: {e}"))?;
    seric_pipeline::write_file_atomic(out_dir.join("skeleton.srb"), encode_srb(&skel)?)
        .map_err(|e| format!("写入 SRB 失败: {e}"))?;
    Ok(json!({
        "status": "ok",
        "atlas_png": rep.atlas_png.display().to_string(),
        "packed_count": rep.packed_count,
        "size": [rep.width, rep.height]
    }))
}

pub fn tool_compile_srb(args: &Value) -> Result<Value, String> {
    let skel = load_project_with_paths(Path::new(req_str(args, "project_path")?))?;
    let out_srb = Path::new(req_str(args, "output_srb")?);
    let bytes = encode_srb(&skel)?;
    seric_pipeline::write_file_atomic(out_srb, &bytes).map_err(|e| format!("写入 SRB 失败: {e}"))?;
    Ok(json!({ "status": "ok", "output_srb": out_srb.display().to_string(), "bytes": bytes.len() }))
}

pub fn tool_render_frame(args: &Value) -> Result<Value, String> {
    let skel = load_project_with_paths(Path::new(req_str(args, "project_path")?))?;
    let out_png = Path::new(req_str(args, "output_png")?);
    let anim_index = resolve_anim_index(&skel, args.get("animation").and_then(Value::as_str))?;
    let time = opt_f32(args, "time").unwrap_or(0.0);
    let size = args.get("size").and_then(Value::as_u64).unwrap_or(512).clamp(64, 2048) as u32;
    let opts = ExportOptions {
        anim_index,
        width: size,
        height: size,
        ..Default::default()
    };
    let (w, h) = export_single_frame(&skel, opts, time, out_png)?;
    Ok(json!({
        "status": "ok",
        "output_png": out_png.display().to_string(),
        "animation": skel.animations.get(anim_index).map(|a| a.name.as_str()).unwrap_or("setup"),
        "time": time,
        "size": [w, h]
    }))
}

pub fn tool_export_media(args: &Value) -> Result<Value, String> {
    let skel = load_project_with_paths(Path::new(req_str(args, "project_path")?))?;
    let fmt = req_str(args, "format")?;
    let out = Path::new(req_str(args, "output_path")?);
    let anim_index = resolve_anim_index(&skel, args.get("animation").and_then(Value::as_str))?;
    let fps = args.get("fps").and_then(Value::as_u64).unwrap_or(24).clamp(1, 60) as u32;
    let size = args.get("size").and_then(Value::as_u64).unwrap_or(512).clamp(64, 2048) as u32;

    let mut opts = ExportOptions {
        anim_index,
        fps,
        width: size,
        height: size,
        ..Default::default()
    };
    let frames = match fmt {
        "gif" => {
            opts.bg_rgba = [42, 42, 42, 255];
            export_gif(&skel, opts, out)?
        }
        "png_sequence" => export_png_sequence(&skel, opts, out)?,
        other => return Err(format!("不支持的导出格式: '{other}'")),
    };
    Ok(json!({
        "status": "ok",
        "format": fmt,
        "output_path": out.display().to_string(),
        "frames": frames,
        "fps": fps
    }))
}

pub fn resolve_anim_index(skel: &SkeletonData, spec: Option<&str>) -> Result<usize, String> {
    let Some(s) = spec else { return Ok(0) };
    if let Ok(idx) = s.parse::<usize>() {
        if idx < skel.animations.len() || (idx == 0 && skel.animations.is_empty()) {
            return Ok(idx);
        }
        if let Some(pos) = skel.animations.iter().position(|a| a.name.eq_ignore_ascii_case(s)) {
            return Ok(pos);
        }
        return Err(format!(
            "动画索引越界: {idx}（当前工程共有 {} 个动画）",
            skel.animations.len()
        ));
    }
    skel.animations
        .iter()
        .position(|a| a.name.eq_ignore_ascii_case(s))
        .ok_or_else(|| format!("未找到名为 '{s}' 的动画"))
}
