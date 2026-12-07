// 工程包导入导出、单文件 .seric/.srb 读写及本地 PNG 贴图导入

use crate::app::{AppScreen, PropertyTab, SericApp};
use eframe::egui;
use seric_core::{
    Attachment, BlendMode, Color, RegionAttachment, SkeletonData, SlotData, TextureAsset,
    decode_srb, encode_srb, from_json_str,
};
use seric_pipeline::{
    import_dragonbones_to_package, import_live2d_to_package, import_psd_to_skeleton,
    import_spine_to_package, merge_psd_into_skeleton, pack_skeleton_atlas,
};
use std::path::{Path, PathBuf};

impl SericApp {
    fn default_samples_dir() -> PathBuf {
        let dir = crate::platform::user_dir("samples");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    // 导出 Blender 风格自包含单文件工程（.seric：内嵌全部贴图、音频、多角色场景、布局与 SRB）
    pub fn export_project_package_dialog(&mut self) {
        let safe_name: String = self
            .document
            .skeleton
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let default_name = if safe_name.trim_matches('_').is_empty() {
            "seric_project.seric".to_string()
        } else {
            format!("{safe_name}.seric")
        };
        let Some(path) = rfd::FileDialog::new()
            .set_directory(Self::default_samples_dir())
            .set_file_name(&default_name)
            .add_filter("Seric 单文件工程", &["seric"])
            .save_file()
        else {
            return;
        };
        if self.config.auto_backup_enabled && self.tutorial.sandbox_backup.is_none()
            && let Err(err) = super::backup::create_backup_now(self, "pre_pkg")
        {
            self.status_message = err;
            return;
        }
        let tex_count = self.document.skeleton.textures.len();
        match self.scene.describe(|s| s).write_single_file(
            &path,
            self.document.skeleton.clone(),
            Some(&self.config),
            true,
            false,
        ) {
            Ok((total_len, srb_len)) => {
                self.config.push_recent(
                    self.document.skeleton.name.clone(),
                    path.to_string_lossy().into_owned(),
                    false,
                );
                self.save_config();
                self.status_message = format!(
                    "已导出单文件工程 {}（{:.1} KB · 含 {tex_count} 张贴图 · SRB {srb_len} 字节）",
                    path.display(),
                    total_len as f64 / 1024.0
                );
            }
            Err(err) => self.status_message = err,
        }
    }

    // 按指定目录路径直接打开 .sericproj 工程包并登记到最近工程
    pub fn open_project_package_path(&mut self, ctx: &egui::Context, pkg_dir: &Path) {
        let res = seric_pipeline::project_package::with_project_lock(pkg_dir, || {
            let path = pkg_dir.join("project.seric");
            let text = std::fs::read_to_string(&path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
            let mut data = from_json_str(&text)?;
            resolve_relative_assets(&mut data, pkg_dir);
            let scene = super::scene::SceneState::load_package(pkg_dir, &self.config)?;
            Ok((data, scene))
        });

        match res {
            Ok((data, scene)) => {
                let name = data.name.clone();
                self.config.push_recent(name, pkg_dir.to_string_lossy().into_owned(), true);
                self.save_config();
                self.replace_skeleton(ctx, data, format!("已导入工程包 {}", pkg_dir.display()));
                self.scene = scene;
                // 若首条动画为静态默认帧，优先切换到 Idle 或首个有效动态动画方便直接查看
                let pick = self
                    .document.skeleton
                    .animations
                    .iter()
                    .position(|a| a.name.eq_ignore_ascii_case("idle") && a.duration > 0.1)
                    .or_else(|| {
                        if self.document.skeleton.animations.first().is_some_and(|a| a.duration <= 0.1) {
                            self.document.skeleton.animations.iter().position(|a| a.duration > 0.1)
                        } else {
                            None
                        }
                    });
                if let Some(idx) = pick {
                    self.document.instance.set_animation(&self.document.skeleton, Some(idx), true);
                    self.view.mode = super::EditorMode::Animate;
                    self.refresh_pose();
                }
                self.fit_camera_to_skeleton();
            }
            Err(err) => self.status_message = format!("导入工程包失败: {err}"),
        }
    }

    // 保存自包含单文件 .seric 工程（内嵌全部贴图、音频、多角色场景与布局，与 Blender 单文件一致）
    pub fn save_seric_dialog(&mut self) {
        let safe_name: String = self
            .document
            .skeleton
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let default_name = if safe_name.trim_matches('_').is_empty() {
            "project.seric".to_string()
        } else {
            format!("{safe_name}.seric")
        };
        let Some(path) = rfd::FileDialog::new()
            .set_directory(Self::default_samples_dir())
            .set_file_name(&default_name)
            .add_filter("Seric 单文件工程", &["seric"])
            .save_file()
        else {
            return;
        };
        if self.config.auto_backup_enabled && self.tutorial.sandbox_backup.is_none()
            && let Err(err) = super::backup::create_backup_now(self, "pre_save")
        {
            self.status_message = err;
            return;
        }
        let tex_count = self.document.skeleton.textures.len();
        match self.scene.describe(|s| s).write_single_file(
            &path,
            self.document.skeleton.clone(),
            Some(&self.config),
            false,
            false,
        ) {
            Ok((total_len, _)) => {
                self.config.push_recent(
                    self.document.skeleton.name.clone(),
                    path.to_string_lossy().into_owned(),
                    false,
                );
                self.save_config();
                self.status_message = format!(
                    "已保存单文件工程 {}（{:.1} KB · 内嵌 {tex_count} 张贴图）",
                    path.display(),
                    total_len as f64 / 1024.0
                );
            }
            Err(err) => self.status_message = format!("保存失败: {err}"),
        }
    }

    // 打开单个 .seric 工程文件（弹窗选择）
    pub fn open_seric_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_directory(Self::default_samples_dir())
            .add_filter("Seric 单文件工程", &["seric", "json"])
            .pick_file()
        else {
            return;
        };
        self.open_seric_file_path(ctx, &path);
    }

    // 按指定路径打开单个 .seric 工程文件并登记最近工程
    pub fn open_seric_file_path(&mut self, ctx: &egui::Context, path: &Path) {
        match self.read_document(path) {
            Ok((data, scene)) => {
                let name = data.name.clone();
                self.config.push_recent(name, path.to_string_lossy().into_owned(), false);
                self.save_config();
                self.replace_skeleton(ctx, data, format!("已打开工程 {}", path.display()));
                self.scene = scene;
                let pick = self
                    .document
                    .skeleton
                    .animations
                    .iter()
                    .position(|a| a.name.eq_ignore_ascii_case("idle") && a.duration > 0.1)
                    .or_else(|| {
                        if self.document.skeleton.animations.first().is_some_and(|a| a.duration <= 0.1) {
                            self.document.skeleton.animations.iter().position(|a| a.duration > 0.1)
                        } else {
                            None
                        }
                    });
                if let Some(idx) = pick {
                    self.document.instance.set_animation(&self.document.skeleton, Some(idx), true);
                    self.view.mode = super::EditorMode::Animate;
                    self.refresh_pose();
                }
                self.fit_camera_to_skeleton();
            }
            Err(err) => self.status_message = format!("读取工程失败: {err}"),
        }
    }

    // 编译并导出 .srb 二进制运行资产
    pub fn export_srb_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_directory(Self::default_samples_dir())
            .set_file_name("project.srb")
            .add_filter("Seric 二进制运行资产", &["srb"])
            .save_file()
        else {
            return;
        };
        match encode_srb(&self.document.skeleton).and_then(|bytes| {
            let len = bytes.len();
            seric_pipeline::write_file_atomic(&path, bytes)
                .map(|()| len)
                .map_err(|e| e.to_string())
        }) {
            Ok(len) => {
                self.status_message = format!("已导出二进制资产 {}（{len} 字节）", path.display())
            }
            Err(err) => self.status_message = format!("导出 SRB 失败: {err}"),
        }
    }

    // 验读 .srb 二进制资产
    pub fn load_srb_dialog(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_directory(Self::default_samples_dir())
            .add_filter("Seric 二进制运行资产", &["srb"])
            .pick_file()
        else {
            return;
        };
        let res = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| decode_srb(&bytes));
        match res {
            Ok(data) => {
                self.replace_skeleton(ctx, data, format!("已从 {} 验读 SRB", path.display()));
            }
            Err(err) => self.status_message = format!("读取 SRB 失败: {err}"),
        }
    }

    // 导入本地 PNG 贴图并自动创建插槽挂接到当前选中骨骼
    pub fn import_png_dialog(&mut self, _ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG 透明贴图", &["png"])
            .pick_file()
        else {
            return;
        };

        let next_id = self
            .document.skeleton
            .textures
            .iter()
            .map(|t| t.id)
            .max()
            .unwrap_or(0)
            + 1;
        let path_str = path.to_string_lossy().to_string();
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("贴图_{next_id}"));

        let (w, h) = match self.document.textures.load_png(next_id, &path_str) {
            Ok(dim) => dim,
            Err(err) => {
                self.status_message = err;
                return;
            }
        };

        self.push_history_snapshot();
        self.document.skeleton.textures.push(TextureAsset {
            pick_alpha_edges: None,
            id: next_id,
            name: stem.clone(),
            path: path_str,
            width: w,
            height: h,
        });

        let bone_idx = self.selection.selected_bone.min(self.document.skeleton.bones.len().saturating_sub(1));
        let scale = if w.max(h) > 240 {
            240.0 / w.max(h) as f32
        } else {
            1.0
        };
        let (reg_x, reg_y, reg_w, reg_h, reg_uv, trimmed_px) = self
            .document
            .textures
            .get_pixels(next_id)
            .and_then(|px| compute_trimmed_region(px.0, px.1, &px.2, scale))
            .unwrap_or((0.0, 0.0, w as f32 * scale, h as f32 * scale, [0.0, 0.0, 1.0, 1.0], None));
        self.document.skeleton.slots.push(SlotData {
            name: stem.clone(),
            bone_index: bone_idx,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Region(RegionAttachment {
                name: stem.clone(),
                x: reg_x,
                y: reg_y,
                rotation: 0.0,
                width: reg_w,
                height: reg_h,
                color: Color::WHITE,
                texture_id: next_id,
                uv: reg_uv,
                sequence: None,
            })),
            extra_attachments: Vec::new(),
        });
        let new_slot = self.document.skeleton.slots.len() - 1;
        self.selection.selected_slot = Some(new_slot);
        self.selection.selected_slots = vec![new_slot];
        self.panels.prop_tab = PropertyTab::Slot;
        self.refresh_pose();
        self.status_message = if let Some((tw, th)) = trimmed_px {
            format!("已导入贴图 '{stem}'（原图 {w}×{h}，已自动裁去透明边距 → {tw}×{th}）")
        } else {
            format!("已导入贴图 '{stem}'（{w}×{h}）并挂接到当前骨骼")
        };
    }

    // 导入 PSD 分层文件：自动切图、按原位建骨并载入编辑器
    pub fn import_psd_dialog(&mut self, ctx: &egui::Context) {
        let Some(psd_path) = rfd::FileDialog::new()
            .add_filter("Photoshop PSD", &["psd"])
            .pick_file()
        else {
            return;
        };
        let stem = psd_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "psd_import".to_string());
        let out_images = Self::default_samples_dir().join(format!("{stem}_layers"));

        match import_psd_to_skeleton(&psd_path, &out_images) {
            Ok(report) => {
                let msg = format!(
                    "已直导 PSD '{}'（{}x{}，{} 个图层）",
                    stem, report.canvas_width, report.canvas_height, report.layer_count
                );
                self.replace_skeleton(ctx, report.skeleton, msg);
            }
            Err(err) => self.status_message = format!("PSD 导入失败: {err}"),
        }
    }

    // PSD 增量合并：按图层名原地更新贴图，保留已完成的骨骼、网格、权重、皮肤与动画，新增图层自动追加
    pub fn merge_psd_dialog(&mut self, _ctx: &egui::Context) {
        let Some(psd_path) = rfd::FileDialog::new()
            .add_filter("Photoshop PSD", &["psd"])
            .pick_file()
        else {
            return;
        };
        let stem = psd_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "psd_merge".to_string());
        let out_images = Self::default_samples_dir().join(format!("{stem}_layers"));

        let mut merged = self.document.skeleton.clone();
        match merge_psd_into_skeleton(&mut merged, &psd_path, &out_images) {
            Ok(rep) => {
                self.push_history_snapshot();
                self.document.skeleton = merged;
                self.sync_document(
                    self.document.instance.current_animation,
                    format!(
                        "PSD 增量合并完成：更新 {} 个已有图层，新增 {} 个图层（骨骼/权重/动画完整保留）",
                        rep.updated_layers, rep.added_layers
                    ),
                );
            }
            Err(err) => self.status_message = format!("PSD 增量合并失败: {err}"),
        }
    }

    // 一键将当前工程所有外部 PNG 打包为单张图集并重写全部附件 UV
    pub fn pack_atlas_dialog(&mut self, _ctx: &egui::Context) {
        let Some(out_dir) = rfd::FileDialog::new()
            .set_directory(Self::default_samples_dir())
            .pick_folder()
        else {
            return;
        };
        let mut skel = self.document.skeleton.clone();
        match pack_skeleton_atlas(&mut skel, &out_dir, self.config.atlas_padding) {
            Ok(report) => {
                self.push_history_snapshot();
                let msg = format!(
                    "图集打包完成：{} 张图 -> {}x{} ({})",
                    report.packed_count,
                    report.width,
                    report.height,
                    report.atlas_png.display()
                );
                self.document.skeleton = skel;
                self.sync_document(self.document.instance.current_animation, msg);
            }
            Err(err) => self.status_message = format!("图集打包失败: {err}"),
        }
    }

    // 选择 DragonBones *_ske.json，自动配对同目录 *_tex.json 与 *_tex.png 转换并打开
    pub fn import_dragonbones_dialog(&mut self, ctx: &egui::Context) {
        let Some(ske_path) = rfd::FileDialog::new()
            .add_filter("DragonBones Skeleton JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        let Some(parent) = ske_path.parent() else {
            return;
        };
        let file_name = ske_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let prefix = file_name
            .strip_suffix("_ske.json")
            .or_else(|| file_name.strip_suffix(".json"))
            .unwrap_or("db_import");
        let tex_json = parent.join(format!("{prefix}_tex.json"));
        let tex_png = parent.join(format!("{prefix}_tex.png"));
        if !tex_json.exists() || !tex_png.exists() {
            self.status_message = format!(
                "同目录下未找到配套图集 {} 与 {}",
                tex_json.display(),
                tex_png.display()
            );
            return;
        }
        let staging = temp_import_staging_dir(prefix);
        match import_dragonbones_to_package(&ske_path, &tex_json, &tex_png, &staging, None, None)
            .and_then(|_| self.finalize_imported_package_as_single_file(ctx, &staging, prefix))
        {
            Ok(_) => {}
            Err(err) => {
                let _ = std::fs::remove_dir_all(&staging);
                self.status_message = format!("DragonBones 转换失败: {err}");
            }
        }
    }

    // 导入 Spine 3.8/4.x JSON 或 3.8/4.x 二进制 .skel（自动匹配同目录 .atlas 与散图 PNG）并生成单文件 .seric 工程
    pub fn import_spine_dialog(&mut self, ctx: &egui::Context) {
        let Some(input_path) = rfd::FileDialog::new()
            .add_filter("Spine Skeleton (.json / .skel)", &["json", "skel", "bytes"])
            .pick_file()
        else {
            return;
        };
        let fname = input_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "spine_import".to_string());
        let stem = fname
            .strip_suffix(".skel.bytes")
            .or_else(|| fname.strip_suffix(".skel"))
            .or_else(|| fname.strip_suffix(".json"))
            .unwrap_or(&fname);
        let staging = temp_import_staging_dir(stem);
        match import_spine_to_package(&input_path, None, &staging, None) {
            Ok(rep) => match self.finalize_imported_package_as_single_file(ctx, &staging, stem) {
                Ok(out_seric) => {
                    self.status_message = format!(
                        "已导入 Spine {} 单文件工程 {}（骨骼 {} | 插槽 {} | 皮肤 {} | 约束 {} | 动画 {}）",
                        rep.spine_version,
                        out_seric.display(),
                        rep.bone_count,
                        rep.slot_count,
                        rep.skin_count,
                        rep.constraint_count,
                        rep.anim_count
                    );
                }
                Err(err) => {
                    let _ = std::fs::remove_dir_all(&staging);
                    self.status_message = format!("Spine 单文件封装失败: {err}");
                }
            },
            Err(err) => {
                let _ = std::fs::remove_dir_all(&staging);
                self.status_message = format!("Spine JSON 导入失败: {err}");
            }
        }
    }

    // 导入 Live2D Cubism 3/4/5 模型（.model3.json / .moc3 / .moc.bytes）并生成单文件 .seric 工程
    pub fn import_live2d_dialog(&mut self, ctx: &egui::Context) {
        let Some(input_path) = rfd::FileDialog::new()
            .add_filter(
                "Live2D Cubism (.model3.json / .moc3)",
                &["json", "moc3", "bytes"],
            )
            .pick_file()
        else {
            return;
        };
        let fname = input_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "live2d_import".to_string());
        let stem = fname
            .strip_suffix(".model3.json")
            .or_else(|| fname.strip_suffix(".moc3.bytes"))
            .or_else(|| fname.strip_suffix(".moc.bytes"))
            .or_else(|| fname.strip_suffix(".moc3"))
            .or_else(|| fname.strip_suffix(".json"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                input_path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("live2d_import")
            });
        let staging = temp_import_staging_dir(stem);
        match import_live2d_to_package(&input_path, &staging, None) {
            Ok(rep) => match self.finalize_imported_package_as_single_file(ctx, &staging, stem) {
                Ok(out_seric) => {
                    self.status_message = format!(
                        "已导入 Live2D (moc3 v{}) 单文件工程 {}（骨骼 {} | 网格 {} | 裁剪 {} | 皮肤 {} | 滑块 {} | 动画 {}）",
                        rep.moc_version,
                        out_seric.display(),
                        rep.bone_count,
                        rep.artmesh_count,
                        rep.clipping_count,
                        rep.skin_count,
                        rep.slider_count,
                        rep.anim_count
                    );
                }
                Err(err) => {
                    let _ = std::fs::remove_dir_all(&staging);
                    self.status_message = format!("Live2D 单文件封装失败: {err}");
                }
            },
            Err(err) => {
                let _ = std::fs::remove_dir_all(&staging);
                self.status_message = format!("Live2D 导入失败: {err}");
            }
        }
    }

    // 将外部格式临时导入结果封装为单文件 .seric，清理临时目录并立即打开
    fn finalize_imported_package_as_single_file(
        &mut self,
        ctx: &egui::Context,
        staging_dir: &Path,
        stem: &str,
    ) -> Result<PathBuf, String> {
        let proj_path = staging_dir.join("project.seric");
        let text = std::fs::read_to_string(&proj_path)
            .map_err(|e| format!("读取临时导入工程 {} 失败：{e}", proj_path.display()))?;
        let mut skel = from_json_str(&text)?;
        resolve_relative_assets(&mut skel, staging_dir);
        let root = PathBuf::from(&self.config.projects_root);
        let _ = std::fs::create_dir_all(&root);
        let out_seric = root.join(format!("{stem}.seric"));
        super::scene::SceneState::default()
            .describe(|s| s)
            .write_single_file(&out_seric, skel, None, true, false)?;
        let _ = std::fs::remove_dir_all(staging_dir);
        self.open_seric_file_path(ctx, &out_seric);
        self.refresh_project_manager();
        self.panels.screen = AppScreen::Editor;
        Ok(out_seric)
    }
}

// 为外部格式导入生成临时暂存目录，封装为单文件 .seric 后立即删除
fn temp_import_staging_dir(stem: &str) -> PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    crate::platform::user_dir("cache")
        .join("import_staging")
        .join(format!("{stem}_{}_{ts}", std::process::id()))
}

pub(super) fn resolve_relative_assets(data: &mut SkeletonData, base_dir: &Path) {
    for path in data.textures.iter_mut().map(|tex| &mut tex.path).chain(data.audio_tracks.iter_mut().map(|clip| &mut clip.path)) {
        if !path.is_empty() && Path::new(path).is_relative() {
            *path = base_dir.join(&*path).to_string_lossy().into_owned();
        }
    }
}

// 计算导入 PNG 贴图的非透明像素紧致包围盒，自动裁去四周空白透明区并保持与原图中心的相对偏移
pub(crate) fn compute_trimmed_region(
    w: u32,
    h: u32,
    rgba: &[u8],
    scale: f32,
) -> Option<(f32, f32, f32, f32, [f32; 4], Option<(u32, u32)>)> {
    if w == 0 || h == 0 || rgba.len() < (w as usize) * (h as usize) * 4 {
        return None;
    }
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for y in 0..h {
        let row = (y as usize) * (w as usize) * 4;
        for x in 0..w {
            if rgba[row + (x as usize) * 4 + 3] > 4 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x || min_y > max_y {
        return None;
    }
    // 保留 1px 安全边，避免双线性采样在边缘裁切半透明抗锯齿像素
    let x0 = min_x.saturating_sub(1);
    let y0 = min_y.saturating_sub(1);
    let x1 = (max_x + 2).min(w);
    let y1 = (max_y + 2).min(h);
    let tw = x1 - x0;
    let th = y1 - y0;
    let trimmed = (tw < w || th < h).then_some((tw, th));
    let u0 = x0 as f32 / w as f32;
    let v0 = y0 as f32 / h as f32;
    let u1 = x1 as f32 / w as f32;
    let v1 = y1 as f32 / h as f32;
    let cx = ((x0 + x1) as f32 * 0.5 - w as f32 * 0.5) * scale;
    let cy = (h as f32 * 0.5 - (y0 + y1) as f32 * 0.5) * scale;
    Some((cx, cy, (tw as f32 * scale).max(1.0), (th as f32 * scale).max(1.0), [u0, v0, u1, v1], trimmed))
}
