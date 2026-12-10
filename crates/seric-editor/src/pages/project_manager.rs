// 独立工程管理与导入弹窗：清晰双行卡片防文字重叠、目录筛选、导入/新建、复制与安全删除

use crate::app::SericApp;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use seric_core::{encode_srb, from_json_str};
use seric_pipeline::project_catalog::{self, PackageManifestSummary, ProjectEntry, read_package_manifest};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ManagedProject {
    pub name: String,
    pub path: PathBuf,
    pub is_package: bool,
    pub bones: usize,
    pub slots: usize,
    pub animations: usize,
    pub textures: usize,
    pub size_kb: u64,
    pub load_error: Option<String>,
}

//首次启动时工程目录可以尚未创建，其他读取错误交给界面提示。
pub fn scan_projects(root: &Path) -> Result<Vec<ManagedProject>, String> {
    let entries = match project_catalog::scan_projects(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("读取工程目录 {} 失败：{e}", root.display())),
    };
    let mut out: Vec<_> = entries.into_iter().map(inspect_project).collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

//优先使用摘要展示工程，仅在缺少清单时解析主骨架。
fn inspect_project(entry: ProjectEntry) -> ManagedProject {
    let ProjectEntry { path, is_package } = entry;
    let file = if is_package { path.join("project.seric") } else { path.clone() };
    let size_kb = std::fs::metadata(&file).map(|meta| (meta.len() / 1024).max(1)).unwrap_or(0);
    let summary = match read_package_manifest(&path) {
        Some(summary) => Ok(summary),
        None => summarize_document(&file),
    };
    let (summary, load_error) = match summary {
        Ok(summary) => (summary, None),
        Err(error) => (PackageManifestSummary::default(), Some(error)),
    };
    let name = if summary.project_name.is_empty() {
        path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "未命名工程".to_owned())
    } else { summary.project_name };
    ManagedProject {
        name, path, is_package, size_kb, load_error, bones: summary.bones,
        slots: summary.slots, animations: summary.animations, textures: summary.textures,
    }
}

//没有摘要的工程从主骨架取统计信息，内嵌媒体无需解包。
fn summarize_document(path: &Path) -> Result<PackageManifestSummary, String> {
    let raw = std::fs::read(path).map_err(|e| format!("读取失败：{e}"))?;
    let json = if seric_pipeline::single_file::is_single_file_bundle(&raw) {
        seric_pipeline::single_file::Bundle::parse(&raw)?.project_json()?
    } else { raw.as_slice() };
    let text = std::str::from_utf8(json).map_err(|e| format!("工程 JSON 编码无效：{e}"))?;
    let skel = from_json_str(text)?;
    Ok(PackageManifestSummary {
        project_name: skel.name, bones: skel.bones.len(), slots: skel.slots.len(),
        animations: skel.animations.len(), textures: skel.textures.len(), ..Default::default()
    })
}

// 渲染独立工程管理与导入弹窗内容（顶部双排清爽工具栏 + 防重叠双行工程卡片）
pub fn show_project_manager(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    egui::TopBottomPanel::top("seric_projects_top_bar")
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_subheader)
                .inner_margin(Margin::symmetric(14, 10))
                .stroke(Stroke::new(1.0_f32, pal.border_dark)),
        )
        .show_inside(ui, |ui| {
            // 第一行：目录路径与搜索筛选
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                ui.label(RichText::new(lang.text("工程库目录:", "Root:")).size(12.0).color(pal.text_muted));
                ui.label(RichText::new(&app.config.projects_root).monospace().size(12.0).color(pal.text_primary));
                if ui.small_button(lang.text("更改目录...", "Browse...")).clicked()
                    && let Some(dir) = rfd::FileDialog::new().pick_folder()
                {
                    app.config.projects_root = dir.to_string_lossy().into_owned();
                    app.save_config();
                    app.refresh_project_manager();
                }

                ui.add_space(6.0);
                ui.label(RichText::new(lang.text("筛选:", "Filter:")).size(12.0).color(pal.text_muted));
                ui.add(
                    egui::TextEdit::singleline(&mut app.project_search)
                        .desired_width(150.0)
                        .hint_text(lang.text("名称或路径...", "Name or path...")),
                );
                if svg_icons::svg_icon_btn(ui, SvgIcon::Reload, 13.5, pal.text_primary, lang.text("重新扫描工程目录", "Rescan Directory")).clicked() {
                    app.refresh_project_manager();
                }
            });

            ui.add_space(8.0);
            // 第二行：常用新建与导入动作（自动换行，清晰不挤）
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new(lang.text("+ 新建工程", "+ New")).color(Color32::WHITE))
                            .fill(pal.accent_primary)
                            .corner_radius(CornerRadius::same(5)),
                    )
                    .clicked()
                {
                    app.create_blank_project(ui.ctx());
                }
                if ui.button(lang.text("打开工程 (.seric)...", "Open Project (.seric)...")).clicked() {
                    app.open_seric_dialog(ui.ctx());
                }
                if ui.button(lang.text("导入骨骼 (.json/.skel)...", "Import Skeleton (.json/.skel)...")).clicked() {
                    app.import_spine_dialog(ui.ctx());
                }
                if ui.button(lang.text("导入立绘模型 (.model3)...", "Import Model (.model3)...")).clicked() {
                    app.import_live2d_dialog(ui.ctx());
                }
                if ui.button(lang.text("导入 PSD...", "Import PSD...")).clicked() {
                    app.import_psd_dialog(ui.ctx());
                }
                if ui.button(lang.text("导出单文件工程 (.seric)", "Export Project (.seric)")).clicked() {
                    app.export_project_package_dialog();
                    app.refresh_project_manager();
                }
            });
        });

    let filter = app.project_search.trim().to_ascii_lowercase();
    let list = &app.managed_projects;
    let mut open_item: Option<(PathBuf, bool)> = None;
    let mut compile_item: Option<(PathBuf, bool)> = None;
    let mut duplicate_item: Option<PathBuf> = None;
    let mut delete_item: Option<(PathBuf, bool)> = None;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(pal.bg_panel))
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("project_manager_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            let mut filtered = list
                                .iter()
                                .filter(|p| {
                                    filter.is_empty()
                                        || p.name.to_ascii_lowercase().contains(&filter)
                                        || p.path.to_string_lossy().to_ascii_lowercase().contains(&filter)
                                })
                                .peekable();

                            if filtered.peek().is_none() {
                                ui.add_space(48.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(lang.text(
                                            "当前目录下没有匹配的 .seric 工程",
                                            "No matching .seric projects found",
                                        ))
                                        .size(13.5)
                                        .color(pal.text_muted),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(lang.text(
                                            "可以在上方切换目录，或直接新建 / 导入外部工程。",
                                            "Change the folder above, or create / import a project.",
                                        ))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    );
                                });
                                return;
                            }

                            for item in filtered {
                                let is_confirming = app
                                    .pending_delete_project
                                    .as_ref()
                                    .is_some_and(|p| p == &item.path);

                                egui::Frame::new()
                                    .fill(pal.bg_subpanel)
                                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::symmetric(14, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let avail = ui.available_width();
                                        let actions_w = if is_confirming { 290.0 } else { 258.0 };
                                        let title_w = (avail - actions_w).max(160.0);

                                        // 第一行：左侧工程名+格式徽章，右侧操作按钮（严格分区零重合）
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(title_w, 24.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    let ic = if item.is_package { SvgIcon::PackageIn } else { SvgIcon::Bone };
                                                    svg_icons::svg_inline(ui, ic, 16.0, pal.accent_warm);
                                                    ui.add_space(4.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&item.name)
                                                                .strong()
                                                                .size(13.5)
                                                                .color(pal.text_primary),
                                                        )
                                                        .truncate(),
                                                    );
                                                    let badge_text = if item.is_package {
                                                        lang.text("工程包", "Package")
                                                    } else {
                                                        lang.text("单文件", "Single")
                                                    };
                                                    egui::Frame::new()
                                                        .fill(if item.is_package {
                                                            Color32::from_rgb(56, 92, 138)
                                                        } else {
                                                            pal.bg_elevated
                                                        })
                                                        .corner_radius(CornerRadius::same(4))
                                                        .inner_margin(Margin::symmetric(6, 1))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new(badge_text)
                                                                    .size(10.0)
                                                                    .color(if item.is_package { Color32::WHITE } else { pal.text_primary }),
                                                            );
                                                        });
                                                },
                                            );

                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                let btn_h = (22.0 * pal.button_scale).clamp(20.0, 26.0);
                                                if is_confirming {
                                                    if ui
                                                        .add_sized(
                                                            [68.0, btn_h],
                                                            egui::Button::new(
                                                                RichText::new(lang.text("确认删除", "Confirm"))
                                                                    .size(11.0)
                                                                    .color(Color32::WHITE),
                                                            )
                                                            .fill(theme::AUTO_KEY_RED)
                                                            .corner_radius(CornerRadius::same(4)),
                                                        )
                                                        .clicked()
                                                    {
                                                        delete_item = Some((item.path.clone(), item.is_package));
                                                        app.pending_delete_project = None;
                                                    }
                                                    if theme::tidy_button(ui, lang.text("取消", "Cancel"), 48.0).clicked() {
                                                        app.pending_delete_project = None;
                                                    }
                                                } else if svg_icons::svg_icon_btn(
                                                    ui,
                                                    SvgIcon::Trash,
                                                    13.5,
                                                    pal.text_muted,
                                                    lang.text("删除此工程", "Delete Project"),
                                                )
                                                .clicked()
                                                {
                                                    app.pending_delete_project = Some(item.path.clone());
                                                }

                                                if theme::tidy_button(ui, lang.text("编译 SRB", "Build SRB"), 68.0).clicked() {
                                                    compile_item = Some((item.path.clone(), item.is_package));
                                                }
                                                if theme::tidy_button(ui, lang.text("复制", "Duplicate"), 50.0).clicked() {
                                                    duplicate_item = Some(item.path.clone());
                                                }
                                                if ui
                                                    .add_sized(
                                                        [56.0, btn_h],
                                                        egui::Button::new(
                                                            RichText::new(lang.text("打开", "Open"))
                                                                .size(11.0)
                                                                .color(Color32::WHITE),
                                                        )
                                                        .fill(pal.accent_primary)
                                                        .corner_radius(CornerRadius::same(4)),
                                                    )
                                                    .clicked()
                                                {
                                                    open_item = Some((item.path.clone(), item.is_package));
                                                }
                                            });
                                        });

                                        // 第二行：统计信息或损坏提示与完整路径独立一行自动换行，绝不和按钮碰撞
                                        ui.add_space(5.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(10.0, 3.0);
                                            if let Some(err) = &item.load_error {
                                                ui.label(
                                                    RichText::new(err)
                                                        .size(11.0)
                                                        .color(theme::AUTO_KEY_RED),
                                                );
                                            } else {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} {}  ·  {} {}  ·  {} {}  ·  {} {}  ·  {} KB",
                                                        lang.text("骨骼", "Bones"),
                                                        item.bones,
                                                        lang.text("插槽", "Slots"),
                                                        item.slots,
                                                        lang.text("动画", "Anims"),
                                                        item.animations,
                                                        lang.text("贴图", "Tex"),
                                                        item.textures,
                                                        item.size_kb,
                                                    ))
                                                    .size(11.0)
                                                    .color(pal.accent_warm),
                                                );
                                            }
                                            ui.label(
                                                RichText::new(item.path.display().to_string())
                                                    .size(11.0)
                                                    .color(pal.text_muted),
                                            );
                                        });
                                    });
                                ui.add_space(8.0);
                            }
                        });
                });
        });

    if let Some((path, is_pkg)) = open_item {
        if is_pkg {
            app.open_project_package_path(ui.ctx(), &path);
        } else {
            app.open_seric_file_path(ui.ctx(), &path);
        }
    } else if let Some((path, is_pkg)) = compile_item {
        let json_path = if is_pkg { path.join("project.seric") } else { path.clone() };
        let srb_path = if is_pkg {
            let _ = std::fs::create_dir_all(path.join("runtime"));
            path.join("runtime").join("skeleton.srb")
        } else {
            path.with_extension("srb")
        };
        let res = app
            .read_document(&json_path)
            .and_then(|(skel, _)| encode_srb(&skel))
            .and_then(|bytes| {
                let n = bytes.len();
                seric_pipeline::write_file_atomic(&srb_path, bytes).map(|()| n).map_err(|e| e.to_string())
            });
        match res {
            Ok(n) => app.status_message = format!("已编译 SRB -> {}（{n} 字节）", srb_path.display()),
            Err(e) => app.status_message = format!("编译 SRB 失败: {e}"),
        }
    } else if let Some(path) = duplicate_item {
        match seric_pipeline::project_package::duplicate_project(&path) {
            Ok(dst) => {
                app.status_message = format!("已复制工程副本到 {}", dst.display());
                app.refresh_project_manager();
            }
            Err(e) => app.status_message = format!("复制失败: {e}"),
        }
    } else if let Some((path, is_pkg)) = delete_item {
        let res = if is_pkg {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        match res {
            Ok(()) => {
                app.status_message = format!("已删除工程 {}", path.display());
                app.refresh_project_manager();
            }
            Err(e) => app.status_message = format!("删除失败: {e}"),
        }
    }
}
