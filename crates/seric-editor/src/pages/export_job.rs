//后台导出持有工程快照，完成时将结果交回编辑器。
use super::{ExportState, ExportTarget};
use crate::app::SericApp;
use crate::config::workspace::WorkspaceLayout;
use eframe::egui;
use seric_core::{Attachment, Constraint, SkeletonData, encode_srb, to_json_string};
use seric_pipeline::{
    SpineExportOptions, export_animated_webp, export_apng, export_gif,
    export_interactive_html_with_options, export_png_sequence, export_single_frame,
    export_spine_with_options, export_spritesheet, export_video, pack_skeleton_atlas,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

type ExportResult = Result<(String, PathBuf), String>;
//媒体任务可按帧取消。工程和角色包只在写完后结束。
pub(crate) struct ExportTask {
    worker: std::thread::JoinHandle<ExportResult>,
    pub(super) progress: Option<std::sync::Arc<seric_pipeline::ExportProgress>>,
}

//按实际产物检查覆盖目标，序列帧和多文件包确认整个输出目录。
fn confirm_output(app: &mut SericApp) -> bool {
    let options = &app.panels.export_state;
    let dir = Path::new(options.output_dir.trim());
    let stem = if options.file_stem.trim().is_empty() { "seric_export" } else { options.file_stem.trim() };
    let paths = match options.target {
        ExportTarget::EngineCharacter => vec![dir.join(stem)],
        ExportTarget::SrbBinary => vec![dir.join(format!("{stem}.srb"))],
        ExportTarget::ProjectPackage => vec![dir.join(format!("{stem}.seric"))],
        ExportTarget::SpineJson => {
            let mut paths = vec![dir.join(format!("{stem}.json"))];
            if options.spine_export_skel { paths.push(dir.join(format!("{stem}.skel"))); }
            if options.spine_export_atlas { paths.push(dir.join(format!("{stem}.atlas"))); }
            paths
        }
        ExportTarget::TextureAtlas => vec![dir.join(format!("{stem}_atlas"))],
        ExportTarget::AnimatedGif => vec![dir.join(format!("{stem}.gif"))],
        ExportTarget::AnimatedApng => vec![dir.join(format!("{stem}.apng.png"))],
        ExportTarget::AnimatedWebp => vec![dir.join(format!("{stem}.webp"))],
        ExportTarget::SpriteSheet => vec![dir.join(format!("{stem}_spritesheet.png")), dir.join(format!("{stem}_spritesheet.json"))],
        ExportTarget::PngSequence => vec![dir.join(format!("{stem}_frames"))],
        ExportTarget::SingleFramePng => vec![dir.join(format!("{stem}_frame.png"))],
        ExportTarget::Video => vec![dir.join(format!("{stem}.{}", options.video_format.extension()))],
        ExportTarget::Html5Player => vec![dir.join(format!("{stem}_preview.html"))],
    };
    if let Some((current, _)) = &app.backup.file
        && paths.iter().any(|p| crate::app::save::same_file(p, current))
    {
        app.panels.export_state.last_result = Some(Err("不能覆盖正在编辑的工程，请选择其他文件名".into()));
        return false;
    }
    let existing: Vec<_> = paths.iter().filter(|p| p.exists()).map(|p| p.display().to_string()).collect();
    existing.is_empty() || rfd::MessageDialog::new()
        .set_title(app.config.language.text("确认覆盖已有产物", "Overwrite existing output?"))
        .set_description(existing.join("\n"))
        .set_buttons(rfd::MessageButtons::OkCancel).show() == rfd::MessageDialogResult::Ok
}

//一个编辑器只允许一次导出占用输出目录。
pub(super) fn start_export(app: &mut SericApp, ctx: &egui::Context) {
    if app.pending_export.is_some() || !app.poll_save(true) || !confirm_output(app) {
        return;
    }
    let skeleton = app.document.skeleton.clone();
    let options = app.panels.export_state.clone();
    let scene = (options.target == ExportTarget::ProjectPackage).then(|| app.scene.describe(SkeletonData::clone));
    let layout = (scene.is_some() && options.pkg_include_workspace).then(|| app.config.workspace_layout());
    let progress = matches!(options.target, ExportTarget::AnimatedGif | ExportTarget::AnimatedApng |
        ExportTarget::AnimatedWebp | ExportTarget::SpriteSheet | ExportTarget::PngSequence | ExportTarget::Video)
        .then(|| std::sync::Arc::new(seric_pipeline::ExportProgress::default()));
    let render_progress = progress.clone();
    let ctx = ctx.clone();
    match std::thread::Builder::new()
        .name("seric-export".into())
        .spawn(move || {
            let result = write_export(skeleton, &options, layout.as_ref(), scene, render_progress);
            ctx.request_repaint();
            result
        }) {
        Ok(task) => {
            app.pending_export = Some(ExportTask { worker: task, progress });
            app.panels.export_state.last_result = None;
        }
        Err(error) => {
            app.panels.export_state.last_result =
                Some(Err(format!("创建导出工作线程失败：{error}")));
        }
    }
}

//关闭编辑器时等候当前文件写完；通常帧只取已完成的任务。
pub(crate) fn poll_export(app: &mut SericApp, closing: bool) {
    if !closing
        && app
            .pending_export
            .as_ref()
            .is_none_or(|task| !task.worker.is_finished())
    {
        return;
    }
    let Some(task) = app.pending_export.take() else {
        return;
    };
    if closing && let Some(progress) = task.progress { progress.cancel(); }
    let result = task.worker
        .join()
        .unwrap_or_else(|_| Err("导出工作线程意外中断".into()));
    let message = result.map(|(message, directory)| {
        app.panels.export_state.last_output_dir = Some(directory);
        message
    });
    app.status_message = match &message {
        Ok(s) | Err(s) => s.clone(),
    };
    app.panels.export_state.last_result = Some(message);
}

// 剔除未被引用的贴图清单条目（避免打包导出多余贴图）
fn prepare_textures(skel: &mut SkeletonData, strip: bool) -> Result<(), String> {
    let used: HashSet<_> = skel
        .attachments()
        .filter_map(|att| match att {
            Attachment::Region(region) => Some(region.texture_id),
            Attachment::Mesh(mesh) => Some(mesh.texture_id),
            Attachment::Particle(p) => Some(p.texture_id),
            Attachment::Trail(t) => Some(t.texture_id),
            _ => None,
        })
        .collect();
    let available: HashSet<_> = skel.textures.iter().map(|t| t.id).collect();
    if let Some(id) = used.iter().find(|&&id| id != 0 && !available.contains(&id)) {
        return Err(format!("角色「{}」引用了缺失的贴图编号 {id}", skel.name));
    }
    if strip { skel.textures.retain(|t| used.contains(&t.id)); }
    Ok(())
}

//依照提交时的工程和选项写入产物。
fn write_export(
    mut skeleton: SkeletonData,
    options: &ExportState,
    layout: Option<&WorkspaceLayout>,
    scene: Option<crate::app::scene_file::SceneFile<SkeletonData>>,
    progress: Option<std::sync::Arc<seric_pipeline::ExportProgress>>,
) -> ExportResult {
    let dir = PathBuf::from(options.output_dir.trim());
    let stem = if options.file_stem.trim().is_empty() {
        "seric_export".to_string()
    } else {
        options.file_stem.trim().to_string()
    };
    if stem.contains(['/', '\\'])
        || stem == "."
        || stem == ".."
        || Path::new(&stem).components().count() != 1
    {
        return Err(format!("输出文件名不能包含目录：{stem}"));
    }
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("创建输出目录 {} 失败：{e}", dir.display()))?;
    let anim_dur = skeleton
        .animations
        .get(options.anim_index)
        .map(|a| a.duration.max(0.05))
        .unwrap_or(1.0);

    let media_options = || {
        let mut opts = options.build_media_opts(anim_dur);
        opts.progress = progress.clone();
        opts
    };
    prepare_textures(&mut skeleton, false)?;
    match options.target {
        ExportTarget::SrbBinary | ExportTarget::EngineCharacter => {
            let out = dir.join(format!("{stem}.srb"));
            let mut filtered = skeleton;
            let selected = options.srb_only_selected_anim.then_some(options.anim_index);
            let mut mapping = Vec::with_capacity(filtered.constraints.len());
            let mut next = 0usize;
            filtered.constraints.retain_mut(|c| {
                let keep = match c {
                    Constraint::Physics(_) => options.srb_include_physics,
                    Constraint::Slider(s) if selected.is_some() => {
                        let keep = s.drive_properties_only || Some(s.animation_index) == selected;
                        if keep {
                            s.animation_index = 0;
                        }
                        keep
                    }
                    _ => true,
                };
                mapping.push(keep.then_some(next));
                if keep {
                    next += 1;
                }
                keep
            });
            if let Some(i) = selected {
                let clip = filtered.animations.into_iter().nth(i).ok_or("请选择要导出的动画")?;
                filtered.animations = vec![clip];
                filtered.state_machine = None;
            }
            seric_core::compiler::remap_constraint_scopes(&mut filtered, &mapping);
            for anim in &mut filtered.animations {
                seric_core::compiler::remap_constraint_tracks(anim, &mapping);
            }
            if options.srb_strip_unused_textures {
                prepare_textures(&mut filtered, true)?;
            }
            if options.target == ExportTarget::EngineCharacter {
                let folder = dir.join(&stem);
                seric_pipeline::project_package::export_character(&filtered, &folder)?;
                return Ok((format!("已导出引擎角色包：{}", folder.display()), folder));
            }
            encode_srb(&filtered).and_then(|bytes| {
                seric_pipeline::write_file_atomic(&out, &bytes)
                    .map_err(|e| format!("写入失败: {e}"))?;
                Ok((
                    format!("已导出 SRB：{}（{} 字节）", out.display(), bytes.len()),
                    dir.clone(),
                ))
            })
        }
        ExportTarget::ProjectPackage => {
            let out = dir.join(format!("{stem}.seric"));
            let mut scene = scene.ok_or("单文件工程缺少场景快照")?;
            if options.pkg_strip_unused_textures { prepare_textures(&mut skeleton, true)?; }
            for role in scene.skeletons_mut() { prepare_textures(role, options.pkg_strip_unused_textures)?; }
            let (total_len, _) = scene.write_single_file(
                &out,
                skeleton,
                layout,
                options.pkg_include_srb,
                options.pkg_pretty_json,
            )?;
            Ok((
                format!(
                    "已导出单文件工程：{}（{:.1} KB）",
                    out.display(),
                    total_len as f64 / 1024.0
                ),
                dir.clone(),
            ))
        }
        ExportTarget::SpineJson => {
            let out = dir.join(format!("{stem}.json"));
            let opts = SpineExportOptions {
                fps: options.fps as f32,
                scale: options.spine_scale,
                pretty_json: options.spine_pretty_json,
                export_atlas: options.spine_export_atlas,
                spine_version: options.spine_version.clone(),
                export_skel_binary: options.spine_export_skel,
            };
            export_spine_with_options(&skeleton, &out, &opts).map(|rep| {
                let skel_note = if rep.skel_path.is_some() { " + .skel" } else { "" };
                (
                    format!(
                        "已导出通用骨骼 {} JSON{skel_note}：{}（缩放 {:.2}x | 骨骼 {} | 动画 {}）",
                        options.spine_version,
                        rep.json_path.display(),
                        options.spine_scale,
                        rep.bone_count,
                        rep.anim_count
                    ),
                    dir.clone(),
                )
            })
        }
        ExportTarget::TextureAtlas => {
            let sub = dir.join(format!("{stem}_atlas"));
            pack_skeleton_atlas(&mut skeleton, &sub, options.padding).and_then(|rep| {
                seric_pipeline::write_file_atomic(
                    sub.join("project.seric"),
                    to_json_string(&skeleton)?,
                )
                .map_err(|e| format!("写入工程失败: {e}"))?;
                Ok((
                    format!(
                        "已打包图集：{}（{}x{}，合并 {} 张贴图）",
                        rep.atlas_png.display(),
                        rep.width,
                        rep.height,
                        rep.packed_count
                    ),
                    sub,
                ))
            })
        }
        ExportTarget::AnimatedGif => {
            let out = dir.join(format!("{stem}.gif"));
            let opts = media_options();
            export_gif(&skeleton, opts, &out).map(|n| {
                (
                    format!(
                        "已导出 GIF 动图：{}（{}×{} · {} FPS · 共 {n} 帧）",
                        out.display(),
                        options.width,
                        options.height,
                        options.fps.min(50)
                    ),
                    dir.clone(),
                )
            })
        }
        ExportTarget::AnimatedApng => {
            let out = dir.join(format!("{stem}.apng.png"));
            let opts = media_options();
            export_apng(&skeleton, opts, &out).map(|n| {
                (
                    format!(
                        "已导出透明 APNG 动图：{}（{}×{} · {} FPS · 共 {n} 帧）",
                        out.display(),
                        options.width,
                        options.height,
                        options.fps.min(60)
                    ),
                    dir.clone(),
                )
            })
        }
        ExportTarget::AnimatedWebp => {
            let out = dir.join(format!("{stem}.webp"));
            let opts = media_options();
            export_animated_webp(&skeleton, opts, &out).map(|n| {
                (
                    format!(
                        "已导出动态 WebP：{}（{}×{} · {} FPS · 共 {n} 帧）",
                        out.display(),
                        options.width,
                        options.height,
                        options.fps.min(60)
                    ),
                    dir.clone(),
                )
            })
        }
        ExportTarget::SpriteSheet => {
            let out = dir.join(format!("{stem}_spritesheet.png"));
            let opts = media_options();
            export_spritesheet(&skeleton, opts, &out).map(|(n, sw, sh)| {
                (
                    format!(
                        "已导出雪碧图与 JSON 清单：{}（整图 {sw}×{sh} · 共 {n} 帧）",
                        out.display(),
                    ),
                    dir.clone(),
                )
            })
        }
        ExportTarget::PngSequence => {
            let sub = dir.join(format!("{stem}_frames"));
            let opts = media_options();
            export_png_sequence(&skeleton, opts, &sub).map(|n| {
                let extra = if options.export_spritesheet {
                    " + 雪碧图"
                } else {
                    ""
                };
                (
                    format!(
                        "已导出 PNG 序列{extra}：{}（{}×{} · {} FPS · 共 {n} 帧）",
                        sub.display(),
                        options.width,
                        options.height,
                        options.fps
                    ),
                    sub,
                )
            })
        }
        ExportTarget::SingleFramePng => {
            let out = dir.join(format!("{stem}_frame.png"));
            let opts = media_options();
            export_single_frame(&skeleton, opts, options.sample_time, &out).map(|(w, h)| {
                (
                    format!("已导出高清静帧：{}（{w}×{h}）", out.display()),
                    dir.clone(),
                )
            })
        }
        ExportTarget::Video => {
            let ext = options.video_format.extension();
            let out = dir.join(format!("{stem}.{ext}"));
            let render = media_options();
            if !options.video_include_audio {
                skeleton.audio_tracks.clear();
            }
            export_video(&skeleton, render, options.video_format, &out).map(|frames| {
                (
                    format!(
                        "已导出视频：{}（{}×{} · {} FPS · {frames} 帧）",
                        out.display(),
                        options.width,
                        options.height,
                        options.fps
                    ),
                    dir.clone(),
                )
            })
        }
        ExportTarget::Html5Player => {
            let out = dir.join(format!("{stem}_preview.html"));
            let title = options.html_title.trim();
            let title = if title.is_empty() { &skeleton.name } else { title };
            export_interactive_html_with_options(&skeleton, &out, title, [options.width, options.height]).map(|bytes| {
                (
                    format!(
                        "已导出交互式 HTML5 预览页：{}（{bytes} 字节，双击即可离线预览）",
                        out.display()
                    ),
                    dir.clone(),
                )
            })
        }
    }
}
