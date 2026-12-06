// 丝线 Seric 无头命令行工具与内置 MCP 服务器（面向 AI 代理、CI/CD 批量导出、格式转换与离线渲染）

mod mcp;

use mcp::{
    inspect_skeleton_json, load_project_with_paths, resolve_anim_index, run_stdio_mcp_server,
};
use seric_core::demo::create_demo_skeleton;
use seric_core::{encode_srb, to_json_string};
use seric_pipeline::{
    ExportOptions, export_gif, export_png_sequence, export_single_frame, export_spine_to_files,
    import_dragonbones_to_package, import_live2d_to_package, import_psd_to_package,
    import_spine_to_package, pack_skeleton_atlas,
};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if args[0] == "mcp" {
        return match run_stdio_mcp_server() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("MCP 服务错误: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let result = match args[0].as_str() {
        "compile" => cmd_compile(&args[1..]),
        "export-character" => cmd_export_character(&args[1..]),
        "inspect" => cmd_inspect(&args[1..]),
        "render-frame" => cmd_render_frame(&args[1..]),
        "import-psd" => cmd_import_psd(&args[1..]),
        "import-dragonbones" => cmd_import_dragonbones(&args[1..]),
        "import-spine" => cmd_import_spine(&args[1..]),
        "import-live2d" => cmd_import_live2d(&args[1..]),
        "export-spine" => cmd_export_spine(&args[1..]),
        "pack-atlas" => cmd_pack_atlas(&args[1..]),
        "export-gif" => cmd_export_gif(&args[1..]),
        "export-frames" => cmd_export_frames(&args[1..]),
        "audit" => cmd_audit(&args[1..]),
        "init-demo" => cmd_init_demo(&args[1..]),
        other => Err(format!("未知子命令: '{other}'，执行 `seric --help` 查看用法")),
    };

    match result {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("错误: {err}");
            ExitCode::FAILURE
        }
    }
}

//将当前角色及其全部图集写入可移动的引擎导入目录。
fn cmd_export_character(args: &[String]) -> Result<String, String> {
    let [input, output] = args else { return Err("用法: seric export-character <工程> <角色目录>".into()); };
    seric_pipeline::project_package::export_character(&load_seric(Path::new(input))?, Path::new(output))?;
    Ok(format!("已导出引擎角色包 {output}"))
}

fn cmd_compile(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric compile <in.seric|pkg> <output.srb>".to_string());
    }
    let skel = load_seric(Path::new(&args[0]))?;
    let bytes = encode_srb(&skel)?;
    seric_pipeline::write_file_atomic(&args[1], &bytes).map_err(|e| format!("写入 {} 失败: {e}", args[1]))?;
    Ok(format!("已编译 {} -> {}（{} 字节）", args[0], args[1], bytes.len()))
}

fn cmd_inspect(args: &[String]) -> Result<String, String> {
    if args.is_empty() {
        return Err("用法: seric inspect <in.seric|in.sericproj>".to_string());
    }
    let skel = load_seric(Path::new(&args[0]))?;
    let val = inspect_skeleton_json(&skel);
    serde_json::to_string_pretty(&val).map_err(|e| format!("格式化 JSON 失败: {e}"))
}

fn cmd_render_frame(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric render-frame <in.seric|pkg> <out.png> [anim] [time_sec] [size]".to_string());
    }
    let skel = load_seric(Path::new(&args[0]))?;
    let anim_index = resolve_anim_index(&skel, args.get(2).map(String::as_str))?;
    let time_sec: f32 = match args.get(3) {
        Some(s) => {
            let v: f32 = s.parse().map_err(|_| format!("无效时间参数: '{s}'"))?;
            if !v.is_finite() || v < 0.0 {
                return Err(format!("无效时间参数: '{s}'（需为非负有限数值）"));
            }
            v
        }
        None => 0.0,
    };
    let size: u32 = match args.get(4) {
        Some(s) => {
            let v: u32 = s.parse().map_err(|_| format!("无效图像尺寸: '{s}'"))?;
            if v == 0 {
                return Err("无效图像尺寸: 必须大于 0".to_string());
            }
            v
        }
        None => 512,
    };
    let opts = ExportOptions {
        anim_index,
        width: size,
        height: size,
        ..Default::default()
    };
    let (w, h) = export_single_frame(&skel, opts, time_sec, Path::new(&args[1]))?;
    Ok(format!("已渲染单帧 {}（{w}x{h}，动画 #{anim_index} @ {time_sec:.2}s）", args[1]))
}

fn cmd_import_psd(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric import-psd <input.psd> <out_dir>".to_string());
    }
    let out_dir = Path::new(&args[1]);
    let report = import_psd_to_package(Path::new(&args[0]), out_dir)?;
    let proj_path = out_dir.join("project.seric");
    Ok(format!(
        "PSD 导入完成: {}x{}，导出 {} 个可见图层 -> {}",
        report.canvas_width,
        report.canvas_height,
        report.layer_count,
        proj_path.display()
    ))
}

fn cmd_import_dragonbones(args: &[String]) -> Result<String, String> {
    if args.len() < 4 {
        return Err("用法: seric import-dragonbones <ske.json> <tex.json> <tex.png> <out_pkg_dir> [title]".to_string());
    }
    let title = args.get(4).map(String::as_str);
    let source = args.get(5).map(String::as_str);
    let rep = import_dragonbones_to_package(
        Path::new(&args[0]),
        Path::new(&args[1]),
        Path::new(&args[2]),
        Path::new(&args[3]),
        title,
        source,
    )?;
    Ok(format!(
        "DragonBones 转换完成 [{}] -> {}（骨骼 {} | 插槽 {} | 动画 {}）",
        rep.armature_name, args[3], rep.bone_count, rep.slot_count, rep.anim_count
    ))
}

fn cmd_import_spine(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric import-spine <in.json|.skel> <out_pkg_dir> [atlas.atlas]".to_string());
    }
    let atlas = args.get(2).map(Path::new);
    let rep = import_spine_to_package(Path::new(&args[0]), atlas, Path::new(&args[1]), None)?;
    Ok(format!(
        "Spine {} 转换完成 -> {}（骨骼 {} | 插槽 {} | 皮肤 {} | 约束 {} | 动画 {} | 贴图 {}）",
        rep.spine_version,
        args[1],
        rep.bone_count,
        rep.slot_count,
        rep.skin_count,
        rep.constraint_count,
        rep.anim_count,
        rep.texture_count
    ))
}

fn cmd_import_live2d(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric import-live2d <in.model3.json|in.moc3> <out_pkg_dir> [title]".to_string());
    }
    let title = args.get(2).map(String::as_str);
    let rep = import_live2d_to_package(Path::new(&args[0]), Path::new(&args[1]), title)?;
    Ok(format!(
        "Live2D (moc3 v{}) 转换完成 -> {}（骨骼 {} | 网格 {} | 裁剪 {} | 皮肤 {} | 滑块 {} | 动画 {} | 贴图 {}）",
        rep.moc_version,
        args[1],
        rep.bone_count,
        rep.artmesh_count,
        rep.clipping_count,
        rep.skin_count,
        rep.slider_count,
        rep.anim_count,
        rep.texture_count
    ))
}

fn cmd_export_spine(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric export-spine <in.seric|in.sericproj> <out.json> [fps]".to_string());
    }
    let skel = load_seric(Path::new(&args[0]))?;
    let fps: f32 = args
        .get(2)
        .map(|s| s.parse().map_err(|_| format!("无效帧率: {s}")))
        .transpose()?
        .unwrap_or(24.0);
    let rep = export_spine_to_files(&skel, Path::new(&args[1]), fps)?;
    let atlas_note = rep
        .atlas_path
        .as_ref()
        .map(|p| format!("，配套图集: {}", p.display()))
        .unwrap_or_default();
    Ok(format!(
        "已导出 Spine 4.3 JSON -> {}（骨骼 {} | 插槽 {} | 动画 {}{}）",
        rep.json_path.display(),
        rep.bone_count,
        rep.slot_count,
        rep.anim_count,
        atlas_note
    ))
}

fn cmd_pack_atlas(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric pack-atlas <input.seric> <out_dir>".to_string());
    }
    let mut skel = load_seric(Path::new(&args[0]))?;
    let out_dir = Path::new(&args[1]);
    let report = pack_skeleton_atlas(&mut skel, out_dir, 2)?;
    seric_pipeline::write_file_atomic(out_dir.join("project.seric"), to_json_string(&skel)?)
        .map_err(|e| format!("写入更新后工程失败: {e}"))?;
    seric_pipeline::write_file_atomic(out_dir.join("skeleton.srb"), encode_srb(&skel)?)
        .map_err(|e| format!("写入 SRB 失败: {e}"))?;
    Ok(format!(
        "图集打包完成: {} 张贴图 -> {} ({}x{})",
        report.packed_count,
        report.atlas_png.display(),
        report.width,
        report.height
    ))
}

fn cmd_export_gif(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric export-gif <input.seric> <output.gif> [anim_index] [fps]".to_string());
    }
    let skel = load_seric(Path::new(&args[0]))?;
    let mut opts = ExportOptions::default();
    if let Some(a) = args.get(2) {
        opts.anim_index = a.parse().map_err(|_| format!("无效动画索引: {a}"))?;
    }
    if let Some(f) = args.get(3) {
        opts.fps = f.parse().map_err(|_| format!("无效帧率: {f}"))?;
    }
    opts.bg_rgba = [42, 42, 42, 255];
    let fps = opts.fps;
    let frames = export_gif(&skel, opts, Path::new(&args[1]))?;
    Ok(format!("已导出 GIF 动图 {}（共 {frames} 帧，{fps} FPS）", args[1]))
}

fn cmd_export_frames(args: &[String]) -> Result<String, String> {
    if args.len() < 2 {
        return Err("用法: seric export-frames <input.seric> <out_dir> [anim_index] [fps]".to_string());
    }
    let skel = load_seric(Path::new(&args[0]))?;
    let mut opts = ExportOptions::default();
    if let Some(a) = args.get(2) {
        opts.anim_index = a.parse().map_err(|_| format!("无效动画索引: {a}"))?;
    }
    if let Some(f) = args.get(3) {
        opts.fps = f.parse().map_err(|_| format!("无效帧率: {f}"))?;
    }
    let frames = export_png_sequence(&skel, opts, Path::new(&args[1]))?;
    Ok(format!("已导出 PNG 序列到 {}（共 {frames} 帧）", args[1]))
}

fn cmd_audit(args: &[String]) -> Result<String, String> {
    if args.is_empty() {
        return Err("用法: seric audit <input.seric>".to_string());
    }
    let skel = load_seric(Path::new(&args[0]))?;
    Ok(format!(
        "资产体检通过 | 工程: {} | 骨骼 {} | 插槽 {} | 动画 {} | 皮肤 {} | 约束 {} | 贴图 {}",
        skel.name,
        skel.bones.len(),
        skel.slots.len(),
        skel.animations.len(),
        skel.skins.len(),
        skel.constraints.len(),
        skel.textures.len()
    ))
}

fn cmd_init_demo(args: &[String]) -> Result<String, String> {
    let out = args.first().map(String::as_str).unwrap_or("samples/demo.seric");
    if let Some(parent) = Path::new(out).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建 {} 失败：{e}", parent.display()))?;
    }
    let demo = create_demo_skeleton();
    seric_pipeline::write_file_atomic(out, to_json_string(&demo)?).map_err(|e| format!("写入演示工程失败: {e}"))?;
    Ok(format!("已生成演示工程: {out}"))
}

fn load_seric(path: &Path) -> Result<seric_core::SkeletonData, String> {
    let skel = load_project_with_paths(path)?;
    Ok(skel)
}

fn print_usage() {
    println!("丝线 · Seric 命令行工具与内置 MCP 服务器");
    println!("用法:");
    println!("  seric mcp                                          启动标准 stdio MCP 服务器（供 AI 直接调用）");
    println!("  seric inspect <in.seric|pkg>                       输出结构化 JSON 骨架/动画详情（供 AI 查询）");
    println!("  seric render-frame <in> <out.png> [anim] [t] [sz]  渲染指定时刻单帧 PNG（供 AI 视觉验收）");
    println!("  seric compile <in.seric|pkg> <out.srb>             编译二进制运行资产");
    println!("  seric export-character <in.seric|pkg> <folder>     导出带相对图集路径的引擎角色包");
    println!("  seric import-psd <in.psd> <out_dir>                PSD 图层直导切图并生成工程");
    println!("  seric import-dragonbones <ske> <tex> <png> <dir>   转换 DragonBones 5.x 工程包");
    println!("  seric import-spine <in.json|.skel> <out.sericproj> 转换 Spine 3.8/4.x 为丝线工程包");
    println!("  seric import-live2d <model3|moc3> <out.sericproj>  纯 Rust 转换 Live2D Cubism 3/4/5 为工程包");
    println!("  seric export-spine <in.seric|pkg> <out.json> [fps] 导出丝线工程为 Spine 4.3 JSON + .atlas");
    println!("  seric pack-atlas <in.seric|pkg> <out_dir>          打包图集并输出 atlas + .srb");
    println!("  seric export-gif <in.seric|pkg> <out.gif> [a] [f]  离线渲染导出 GIF 动图");
    println!("  seric export-frames <in.seric|pkg> <dir> [a] [f]   离线导出透明 PNG 序列帧");
    println!("  seric audit <in.seric|pkg>                         校验并输出资产性能指标");
    println!("  seric init-demo [out.seric]                        生成内置演示工程文件");
}
