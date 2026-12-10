// 纹理打包器 & 纹理解包器独立弹出窗口（MaxRects 多页装箱、90° 旋转、裁剪、反旋解包与实时预览）

use crate::app::SericApp;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};
use seric_pipeline::{
    AtlasInspectReport, TexturePackReport, TexturePackSettings, TextureUnpackReport,
    TextureUnpackSettings, inspect_spine_atlas, pack_folder_to_atlas, pack_image_list_to_atlas,
    unpack_spine_atlas,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureToolTab {
    Packer,
    Unpacker,
}

// 纹理打包 / 解包窗口持久化状态
#[derive(Clone)]
pub struct TextureToolState {
    pub tab: TextureToolTab,
    // 打包器参数
    pub pack_input_dir: String,
    pub pack_output_dir: String,
    pub pack_atlas_name: String,
    pub pack_settings: TexturePackSettings,
    pub pack_result: Option<Result<TexturePackReport, String>>,
    pub pack_preview_page: usize,
    pub pack_show_bounds: bool,
    // 解包器参数
    pub unpack_atlas_path: String,
    pub unpack_override_img_dir: String,
    pub unpack_output_dir: String,
    pub unpack_settings: TextureUnpackSettings,
    pub unpack_inspect: Option<Result<AtlasInspectReport, String>>,
    pub unpack_result: Option<Result<TextureUnpackReport, String>>,
    pub unpack_search: String,
    unpack_filtered: Vec<usize>,
    pub unpack_selected: HashSet<String>,
    pub unpack_preview_page: usize,
    pub unpack_highlight: Option<String>,
    preview: AtlasPreview,
}

//只缓存当前页的 GPU 纹理，预览可以同时借用完整图集清单。
#[derive(Clone, Default)]
struct AtlasPreview {
    preview_path: Option<(PathBuf, bool)>,
    preview_tex: Option<egui::TextureHandle>,
    preview_size: [usize; 2],
    preview_error: Option<String>,
}

impl Default for TextureToolState {
    fn default() -> Self {
        Self {
            tab: TextureToolTab::Packer,
            pack_input_dir: String::new(),
            pack_output_dir: String::new(),
            pack_atlas_name: "atlas".to_string(),
            pack_settings: TexturePackSettings::default(),
            pack_result: None,
            pack_preview_page: 0,
            pack_show_bounds: true,
            unpack_atlas_path: String::new(),
            unpack_override_img_dir: String::new(),
            unpack_output_dir: String::new(),
            unpack_settings: TextureUnpackSettings::default(),
            unpack_inspect: None,
            unpack_result: None,
            unpack_search: String::new(),
            unpack_filtered: Vec::new(),
            unpack_selected: HashSet::new(),
            unpack_preview_page: 0,
            unpack_highlight: None,
            preview: AtlasPreview::default(),
        }
    }
}

impl AtlasPreview {
    // 加载并缓存当前预览图集 PNG 到 egui 纹理句柄，失败时缓存明确错误避免每帧重复读盘
    fn ensure_preview(&mut self, ctx: &egui::Context, path: &Path, pma: bool) -> Result<(egui::TextureId, [usize; 2]), String> {
        if self.preview_path.as_ref().is_some_and(|(cached, mode)| cached == path && *mode == pma) {
            if let Some(tex) = &self.preview_tex {
                return Ok((tex.id(), self.preview_size));
            }
            if let Some(err) = &self.preview_error {
                return Err(err.clone());
            }
        }
        let img = match image::open(path) {
            Ok(img) => img.into_rgba8(),
            Err(err) => {
                let msg = format!("预览图加载失败 ({}): {err}", path.display());
                self.preview_path = Some((path.to_path_buf(), pma));
                self.preview_tex = None;
                self.preview_error = Some(msg.clone());
                return Err(msg);
            }
        };
        let size = [img.width() as usize, img.height() as usize];
        let color_img = if pma { egui::ColorImage::from_rgba_premultiplied(size, img.as_raw()) } else { egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()) };
        let handle = ctx.load_texture(
            format!("atlas_preview_{}", path.display()),
            color_img,
            egui::TextureOptions::LINEAR,
        );
        let id = handle.id();
        self.preview_path = Some((path.to_path_buf(), pma));
        self.preview_size = size;
        self.preview_tex = Some(handle);
        self.preview_error = None;
        Ok((id, size))
    }

}

impl TextureToolState {
    // 预检 .atlas 清单并默认全选全部子图区域
    pub fn run_inspect(&mut self) {
        let path = PathBuf::from(self.unpack_atlas_path.trim());
        let ov_dir = if self.unpack_override_img_dir.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(self.unpack_override_img_dir.trim()))
        };
        let res = inspect_spine_atlas(&path, ov_dir.as_deref());
        self.unpack_selected.clear();
        self.unpack_filtered.clear();
        self.unpack_preview_page = 0;
        self.unpack_highlight = None;
        self.preview = AtlasPreview::default();
        if let Ok(rep) = &res {
            self.unpack_filtered = filter_regions(rep, &self.unpack_search);
            for r in &rep.regions {
                self.unpack_selected.insert(r.name.clone());
            }
            if self.unpack_output_dir.trim().is_empty()
                && let Some(parent) = path.parent()
            {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("unpacked");
                self.unpack_output_dir = parent.join(format!("{stem}_unpacked")).to_string_lossy().into_owned();
            }
        }
        self.unpack_inspect = Some(res);
    }
}

//只在换图集或编辑搜索词时计算列表索引。
fn filter_regions(report: &AtlasInspectReport, query: &str) -> Vec<usize> {
    let query = query.trim().to_ascii_lowercase();
    report.regions.iter().enumerate()
        .filter(|(_, r)| query.is_empty() || r.name.to_ascii_lowercase().contains(&query))
        .map(|(i, _)| i)
        .collect()
}

// 渲染纹理打包器 & 解包器主窗口内容（内部 TopBottomPanel + SidePanel + CentralPanel 严格分区防撑大）
pub fn show_texture_tool_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    egui::TopBottomPanel::top("seric_tex_tool_tabs")
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_subheader)
                .stroke(Stroke::new(1.0_f32, pal.border_dark))
                .inner_margin(Margin::symmetric(10, 6)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if svg_icons::svg_chip_btn(
                    ui,
                    SvgIcon::AtlasPack,
                    theme::palette().accent_primary,
                    lang.text("纹理打包器", "Texture Packer"),
                    app.panels.texture_tool.tab == TextureToolTab::Packer,
                    Color32::from_rgb(36, 132, 120),
                    lang.text("将散图目录或当前工程贴图打包为 .atlas + PNG 图集", "Pack loose PNGs into .atlas + PNG pages"),
                )
                .clicked()
                {
                    app.panels.texture_tool.tab = TextureToolTab::Packer;
                }
                if svg_icons::svg_chip_btn(
                    ui,
                    SvgIcon::AtlasUnpack,
                    theme::palette().accent_warm,
                    lang.text("纹理解包器", "Texture Unpacker"),
                    app.panels.texture_tool.tab == TextureToolTab::Unpacker,
                    theme::palette().accent_warm,
                    lang.text("将 3.8/4.x .atlas 图集反旋并还原透明白边拆分为独立 PNG", "Unpack .atlas pages back into individual PNGs"),
                )
                .clicked()
                {
                    app.panels.texture_tool.tab = TextureToolTab::Unpacker;
                }
            });
        });

    match app.panels.texture_tool.tab {
        TextureToolTab::Packer => show_packer_view(app, ui),
        TextureToolTab::Unpacker => show_unpacker_view(app, ui),
    }
}

fn show_packer_view(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    // 左侧打包配置栏
    egui::SidePanel::left("seric_packer_cfg_panel")
        .resizable(false)
        .exact_width((ui.available_width() * 0.46).min(326.0))
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_header)
                .stroke(Stroke::new(1.0_f32, pal.border_dark))
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("packer_cfg_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // 路径与名称
                    theme::sub_panel(ui, lang.text("输入与输出路径", "Paths"), true, |ui| {
                        ui.label(egui::RichText::new(lang.text("散图输入目录", "Input Folder")).size(11.0).color(theme::palette().text_muted));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.panels.texture_tool.pack_input_dir)
                                    .desired_width((ui.available_width() - 32.0).max(1.0)),
                            );
                            if svg_icons::svg_icon_btn(
                                ui,
                                SvgIcon::FolderOpen,
                                13.5,
                                theme::palette().accent_primary,
                                lang.text("选择散图输入目录", "Pick Input Folder"),
                            )
                            .clicked()
                                && let Some(dir) = rfd::FileDialog::new().pick_folder()
                            {
                                app.panels.texture_tool.pack_input_dir = dir.to_string_lossy().into_owned();
                                if app.panels.texture_tool.pack_output_dir.trim().is_empty() {
                                    app.panels.texture_tool.pack_output_dir = dir.join("packed_atlas").to_string_lossy().into_owned();
                                }
                            }
                        });

                        ui.add_space(3.0);
                        ui.label(egui::RichText::new(lang.text("图集输出目录", "Atlas Output Folder")).size(11.0).color(theme::palette().text_muted));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.panels.texture_tool.pack_output_dir)
                                    .desired_width((ui.available_width() - 32.0).max(1.0)),
                            );
                            if svg_icons::svg_icon_btn(
                                ui,
                                SvgIcon::FolderOpen,
                                13.5,
                                theme::palette().accent_warm,
                                lang.text("选择输出目录", "Pick Output Folder"),
                            )
                            .clicked()
                                && let Some(dir) = rfd::FileDialog::new().pick_folder()
                            {
                                app.panels.texture_tool.pack_output_dir = dir.to_string_lossy().into_owned();
                            }
                        });

                        ui.add_space(3.0);
                        theme::form_row_with_label_w(ui, lang.text("图集名", "Atlas Name"), 68.0, |ui, w| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.add_sized(
                                    [(w - 42.0).max(80.0), theme::form_row_height()],
                                    egui::TextEdit::singleline(&mut app.panels.texture_tool.pack_atlas_name),
                                );
                                ui.label(egui::RichText::new(".atlas").size(11.0).color(theme::palette().text_muted));
                            });
                        });
                    });

                    // 图集清单格式参数
                    theme::sub_panel(ui, lang.text("图集打包参数", "Packer Settings"), true, |ui| {
                        let s = &mut app.panels.texture_tool.pack_settings;
                        theme::form_row_with_label_w(ui, lang.text("最大宽×高", "Max Size"), 68.0, |ui, _| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for sz in [512u32, 1024, 2048, 4096] {
                                    let act = s.max_width == sz && s.max_height == sz;
                                    if ui.selectable_label(act, format!("{sz}")).clicked() {
                                        s.max_width = sz;
                                        s.max_height = sz;
                                    }
                                }
                            });
                        });
                        theme::form_row_with_label_w(ui, lang.text("间距 Pad", "Padding"), 68.0, |ui, w| {
                            let half = ((w - 6.0) * 0.5).max(52.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.add_sized([half, 20.0], egui::DragValue::new(&mut s.padding_x).range(0..=32).prefix("X "));
                                ui.add_sized([half, 20.0], egui::DragValue::new(&mut s.padding_y).range(0..=32).prefix("Y "));
                            });
                        });
                        ui.add_space(2.0);
                        theme::equal_columns_row(ui, 2, 8.0, |ui, ci, _| match ci {
                            0 => { ui.checkbox(&mut s.pot, lang.text("2 的幂次 (POT)", "Power of Two")); }
                            _ => { ui.checkbox(&mut s.square, lang.text("正方形", "Square")); }
                        });
                        theme::equal_columns_row(ui, 2, 8.0, |ui, ci, _| match ci {
                            0 => { ui.checkbox(&mut s.allow_rotation, lang.text("90° 旋转装箱", "Rotate 90°")); }
                            _ => { ui.checkbox(&mut s.bleed_edge, lang.text("1px 边缘扩边", "Edge Bleed")); }
                        });
                        theme::equal_columns_row(ui, 2, 8.0, |ui, ci, _| match ci {
                            0 => { ui.checkbox(&mut s.strip_whitespace_x, lang.text("裁剪透明 X", "Strip X")); }
                            _ => { ui.checkbox(&mut s.strip_whitespace_y, lang.text("裁剪透明 Y", "Strip Y")); }
                        });
                        theme::equal_columns_row(ui, 2, 8.0, |ui, ci, _| match ci {
                            0 => { ui.checkbox(&mut s.premultiply_alpha, lang.text("预乘 Alpha (PMA)", "Premultiply Alpha")); }
                            _ => { ui.checkbox(&mut s.recursive, lang.text("扫描子目录", "Subfolders")); }
                        });
                        ui.add_space(2.0);
                        theme::form_row_with_label_w(ui, lang.text("格式", "Format"), 68.0, |ui, _| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.selectable_value(&mut s.spine_v4_format, true, "Atlas 4.1");
                                ui.selectable_value(&mut s.spine_v4_format, false, "Atlas 3.8");
                                ui.separator();
                                ui.selectable_value(&mut s.filter_linear, true, "Linear");
                                ui.selectable_value(&mut s.filter_linear, false, "Nearest");
                            });
                        });
                    });

                    // 执行按钮组
                    let can_pack = !app.panels.texture_tool.pack_input_dir.trim().is_empty()
                        && !app.panels.texture_tool.pack_output_dir.trim().is_empty();
                    let has_proj_tex = !app.document.skeleton.textures.is_empty();
                    let mut run_pack_dir = false;
                    let mut run_pack_proj = false;
                    let btn_h = (24.0 * theme::palette().button_scale).clamp(22.0, 28.0);
                    theme::equal_columns_row(ui, 2, 8.0, |ui, ci, w| match ci {
                        0 => {
                            if ui
                                .add_enabled(
                                    can_pack,
                                    egui::Button::new(
                                        egui::RichText::new(lang.text("开始打包目录", "Pack Folder"))
                                            .size(11.5)
                                            .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(36, 134, 120))
                                    .min_size(Vec2::new(w, btn_h))
                                    .corner_radius(CornerRadius::same(4)),
                                )
                                .clicked()
                            {
                                run_pack_dir = true;
                            }
                        }
                        _ => {
                            if ui
                                .add_enabled(
                                    has_proj_tex,
                                    egui::Button::new(
                                        egui::RichText::new(lang.text("打包当前工程贴图", "Pack Current Project")).size(11.5),
                                    )
                                    .min_size(Vec2::new(w, btn_h))
                                    .corner_radius(CornerRadius::same(4)),
                                )
                                .on_hover_text(lang.text(
                                    "直接收集当前打开骨架的全部外部贴图按以上参数打包",
                                    "Pack all external textures referenced by current skeleton",
                                ))
                                .clicked()
                            {
                                run_pack_proj = true;
                            }
                        }
                    });
                    if run_pack_dir {
                        let in_d = PathBuf::from(app.panels.texture_tool.pack_input_dir.trim());
                        let out_d = PathBuf::from(app.panels.texture_tool.pack_output_dir.trim());
                        let name = app.panels.texture_tool.pack_atlas_name.clone();
                        let cfg = app.panels.texture_tool.pack_settings.clone();
                        let res = pack_folder_to_atlas(&in_d, &out_d, &name, &cfg);
                        app.panels.texture_tool.pack_preview_page = 0;
                        app.panels.texture_tool.preview = AtlasPreview::default();
                        app.panels.texture_tool.pack_result = Some(res);
                    } else if run_pack_proj {
                        if app.panels.texture_tool.pack_output_dir.trim().is_empty()
                            && let Some(dir) = rfd::FileDialog::new().pick_folder()
                        {
                            app.panels.texture_tool.pack_output_dir = dir.to_string_lossy().into_owned();
                        }
                        if !app.panels.texture_tool.pack_output_dir.trim().is_empty() {
                            let items: Vec<(String, PathBuf)> = app
                                .document.skeleton
                                .textures
                                .iter()
                                .map(|t| (t.name.clone(), PathBuf::from(&t.path)))
                                .collect();
                            let out_d = PathBuf::from(app.panels.texture_tool.pack_output_dir.trim());
                            let name = app.panels.texture_tool.pack_atlas_name.clone();
                            let cfg = app.panels.texture_tool.pack_settings.clone();
                            let res = pack_image_list_to_atlas(&items, &out_d, &name, &cfg);
                            app.panels.texture_tool.pack_preview_page = 0;
                            app.panels.texture_tool.preview = AtlasPreview::default();
                            app.panels.texture_tool.pack_result = Some(res);
                        }
                    }

                    // 结果反馈与打开目录
                    if let Some(res) = &app.panels.texture_tool.pack_result {
                        ui.add_space(6.0);
                        match res {
                            Ok(rep) => {
                                ui.colored_label(
                                    Color32::from_rgb(108, 224, 152),
                                    format!(
                                        "✔ 打包完成：{} 张散图 → {} 页图集",
                                        rep.total_sprites,
                                        rep.pages.len()
                                    ),
                                );
                                ui.label(
                                    egui::RichText::new(rep.atlas_path.display().to_string())
                                        .size(10.5)
                                        .color(theme::palette().text_muted),
                                );
                                let mut open_dir: Option<PathBuf> = None;
                                if let Some(dir) = rep.atlas_path.parent()
                                    && ui.small_button(lang.text("打开输出目录", "Open Folder")).clicked()
                                {
                                    open_dir = Some(dir.to_path_buf());
                                }
                                if let Some(dir) = open_dir
                                    && let Err(err) = crate::platform::open_folder(&dir)
                                {
                                    app.status_message = format!("打开目录失败: {err}");
                                }
                            }
                            Err(err) => {
                                ui.colored_label(theme::AUTO_KEY_RED, err);
                            }
                        }
                    }
                });
        });

    // 右侧实时图集预览区
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::palette().bg_panel).inner_margin(Margin::same(10)))
        .show_inside(ui, |ui| {
            let preview_info = match &app.panels.texture_tool.pack_result {
                Some(Ok(rep)) if !rep.pages.is_empty() => {
                    let pi = app.panels.texture_tool.pack_preview_page.min(rep.pages.len() - 1);
                    let page = &rep.pages[pi];
                    Some((rep.pages.len(), pi, page))
                }
                _ => None,
            };

            let Some((page_cnt, cur_pi, page)) = preview_info else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        egui::RichText::new(lang.text(
                            "选择散图目录并点击「开始打包」后，将在此实时预览图集页面、利用率与区域绿框",
                            "Pick an input folder and click Pack to preview generated atlas pages & region bounds here",
                        ))
                        .color(theme::palette().text_muted),
                    );
                });
                return;
            };

            ui.horizontal(|ui| {
                for i in 0..page_cnt {
                    if ui
                        .selectable_label(cur_pi == i, format!("{} {}", lang.text("第", "Page"), i + 1))
                        .clicked()
                    {
                        app.panels.texture_tool.pack_preview_page = i;
                    }
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "{}  {}×{}  ·  {} 图  ·  利用率 {:.1}%",
                        page.image_name,
                        page.width,
                        page.height,
                        page.regions.len(),
                        page.utilization * 100.0
                    ))
                    .size(11.5)
                    .color(theme::palette().text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(&mut app.panels.texture_tool.pack_show_bounds, lang.text("区域框", "Bounds"));
                });
            });

            ui.add_space(6.0);
            let boxes: Vec<(Rect, bool)> = if app.panels.texture_tool.pack_show_bounds {
                page.regions
                    .iter()
                    .map(|r| {
                        let (bw, bh) = if r.rotated { (r.height, r.width) } else { (r.width, r.height) };
                        (
                            Rect::from_min_size(
                                Pos2::new(r.x as f32, r.y as f32),
                                Vec2::new(bw as f32, bh as f32),
                            ),
                            r.rotated,
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
            show_atlas_preview_panel(
                ui,
                &mut app.panels.texture_tool.preview,
                &page.image_path,
                page.pma,
                page.width as f32,
                page.height as f32,
                &boxes,
                None,
                None,
            );
        });
}

fn show_unpacker_view(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    // 左侧解包配置栏
    egui::SidePanel::left("seric_unpacker_cfg_panel")
        .resizable(false)
        .exact_width((ui.available_width() * 0.46).min(326.0))
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(pal.bg_header)
                .stroke(Stroke::new(1.0_f32, pal.border_dark))
                .inner_margin(Margin::same(10)),
        )
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("unpacker_cfg_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    theme::sub_panel(ui, lang.text("图集与输出路径", "Atlas & Output"), true, |ui| {
                        ui.label(egui::RichText::new(lang.text("图集清单 (.atlas)", "Atlas File (.atlas)")).size(11.0).color(theme::palette().text_muted));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.panels.texture_tool.unpack_atlas_path)
                                    .desired_width((ui.available_width() - 58.0).max(1.0)),
                            );
                            if svg_icons::svg_icon_btn(
                                ui,
                                SvgIcon::FolderOpen,
                                13.5,
                                theme::palette().accent_primary,
                                lang.text("选择 .atlas 图集文件", "Pick .atlas File"),
                            )
                            .clicked()
                                && let Some(file) = rfd::FileDialog::new()
                                    .add_filter("Atlas File", &["atlas", "txt"])
                                    .pick_file()
                            {
                                app.panels.texture_tool.unpack_atlas_path = file.to_string_lossy().into_owned();
                                app.panels.texture_tool.run_inspect();
                            }
                            if svg_icons::svg_icon_btn(
                                ui,
                                SvgIcon::Reload,
                                13.0,
                                theme::palette().text_primary,
                                lang.text("重新解析清单", "Reload Atlas"),
                            )
                            .clicked()
                            {
                                app.panels.texture_tool.run_inspect();
                            }
                        });

                        ui.add_space(3.0);
                        ui.label(egui::RichText::new(lang.text("散图输出目录", "Image Output Folder")).size(11.0).color(theme::palette().text_muted));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.panels.texture_tool.unpack_output_dir)
                                    .desired_width((ui.available_width() - 32.0).max(1.0)),
                            );
                            if svg_icons::svg_icon_btn(
                                ui,
                                SvgIcon::FolderOpen,
                                13.5,
                                theme::palette().accent_warm,
                                lang.text("选择输出目录", "Pick Output Folder"),
                            )
                            .clicked()
                                && let Some(dir) = rfd::FileDialog::new().pick_folder()
                            {
                                app.panels.texture_tool.unpack_output_dir = dir.to_string_lossy().into_owned();
                            }
                        });

                        ui.add_space(3.0);
                        ui.label(
                            egui::RichText::new(lang.text("图片目录覆盖（可选，默认同目录）", "Image Folder Override (Optional)"))
                                .size(10.5)
                                .color(theme::palette().text_muted),
                        );
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut app.panels.texture_tool.unpack_override_img_dir)
                                    .desired_width((ui.available_width() - 32.0).max(1.0)),
                            );
                            if svg_icons::svg_icon_btn(
                                ui,
                                SvgIcon::FolderOpen,
                                13.0,
                                theme::palette().text_muted,
                                lang.text("选择 PNG 所在目录", "Pick Image Folder"),
                            )
                            .clicked()
                                && let Some(dir) = rfd::FileDialog::new().pick_folder()
                            {
                                app.panels.texture_tool.unpack_override_img_dir = dir.to_string_lossy().into_owned();
                                app.panels.texture_tool.run_inspect();
                            }
                        });
                    });

                    theme::sub_panel(ui, lang.text("解包还原选项", "Unpack Options"), true, |ui| {
                        let u = &mut app.panels.texture_tool.unpack_settings;
                        ui.checkbox(&mut u.unrotate, lang.text("自动反旋 90°/180°/270° 子图", "Unrotate 90°/180°/270°"));
                        ui.checkbox(&mut u.restore_whitespace, lang.text("还原裁剪透明白边到原画布尺寸", "Restore Trimmed Whitespace"));
                        ui.checkbox(&mut u.unpremultiply_alpha, lang.text("反预乘 Alpha (修复 PMA 暗边)", "Unpremultiply Alpha (PMA)"));
                        ui.checkbox(&mut u.preserve_subfolders, lang.text("保留子目录层级结构", "Preserve Subfolders"));
                    });

                    let selected_cnt = app.panels.texture_tool.unpack_selected.len();
                    let can_unpack = matches!(app.panels.texture_tool.unpack_inspect, Some(Ok(_)))
                        && !app.panels.texture_tool.unpack_output_dir.trim().is_empty()
                        && selected_cnt > 0;
                    if ui
                        .add_enabled(
                            can_unpack,
                            egui::Button::new(
                                egui::RichText::new(format!(
                                    "{} ({selected_cnt})",
                                    lang.text("开始解包所选散图", "Unpack Selected")
                                ))
                                .color(Color32::WHITE),
                            )
                            .fill(theme::palette().accent_warm),
                        )
                        .clicked()
                    {
                        let atlas_p = PathBuf::from(app.panels.texture_tool.unpack_atlas_path.trim());
                        let out_d = PathBuf::from(app.panels.texture_tool.unpack_output_dir.trim());
                        let mut cfg = app.panels.texture_tool.unpack_settings.clone();
                        cfg.override_image_dir = if app.panels.texture_tool.unpack_override_img_dir.trim().is_empty() {
                            None
                        } else {
                            Some(PathBuf::from(app.panels.texture_tool.unpack_override_img_dir.trim()))
                        };
                        cfg.filter_regions = Some(app.panels.texture_tool.unpack_selected.clone());
                        app.panels.texture_tool.unpack_result = Some(unpack_spine_atlas(&atlas_p, &out_d, &cfg));
                    }

                    let mut open_unpack_dir: Option<PathBuf> = None;
                    if let Some(res) = &app.panels.texture_tool.unpack_result {
                        ui.add_space(6.0);
                        match res {
                            Ok(rep) => {
                                ui.colored_label(
                                    Color32::from_rgb(108, 224, 152),
                                    format!("✔ 解包完成：已还原 {} 张独立 PNG", rep.unpacked_count),
                                );
                                if ui.small_button(lang.text("打开输出目录", "Open Folder")).clicked() {
                                    open_unpack_dir = Some(rep.output_dir.clone());
                                }
                            }
                            Err(err) => {
                                ui.colored_label(theme::AUTO_KEY_RED, err);
                            }
                        }
                    }
                    if let Some(dir) = open_unpack_dir
                        && let Err(err) = crate::platform::open_folder(&dir)
                    {
                        app.status_message = format!("打开目录失败: {err}");
                    }
                });
        });

    // 右侧：上预览大图 + 下子图清单勾选
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::palette().bg_panel).inner_margin(Margin::same(10)))
        .show_inside(ui, |ui| {
            let report = match &app.panels.texture_tool.unpack_inspect {
                Some(Ok(rep)) => Some(rep),
                Some(Err(err)) => {
                    ui.colored_label(theme::AUTO_KEY_RED, err);
                    return;
                }
                None => None,
            };
            let Some(rep) = report else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        egui::RichText::new(lang.text(
                            "选择一个 .atlas 图集文件后，将在此预览图集页并列出全部可解包子图",
                            "Select an .atlas file to inspect pages and pick regions to unpack",
                        ))
                        .color(theme::palette().text_muted),
                    );
                });
                return;
            };

            let pi = app.panels.texture_tool.unpack_preview_page.min(rep.pages.len().saturating_sub(1));
            let page = &rep.pages[pi];

            // 页签 + 筛选条
            ui.horizontal(|ui| {
                for (i, p) in rep.pages.iter().enumerate() {
                    let lbl = if p.exists {
                        format!("{} {}", lang.text("页", "Atlas Page"), i + 1)
                    } else {
                        format!("{} {} (!)", lang.text("页", "Atlas Page"), i + 1)
                    };
                    if ui.selectable_label(pi == i, lbl).clicked() {
                        app.panels.texture_tool.unpack_preview_page = i;
                    }
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "{} ({}×{}) · {} 区域{}",
                        page.image_name,
                        page.width,
                        page.height,
                        rep.regions.len(),
                        if page.pma { " · PMA" } else { "" }
                    ))
                    .size(11.0)
                    .color(theme::palette().text_primary),
                );
            });

            // 上半区：图集预览与高亮区域框
            if page.exists {
                let mut boxes = Vec::new();
                let mut hl_rect = None;
                for r in rep.regions.iter().filter(|r| r.page_index == pi) {
                    let (bw, bh) = if r.rotate_deg == 90 || r.rotate_deg == 270 {
                        (r.height, r.width)
                    } else {
                        (r.width, r.height)
                    };
                    let rr = Rect::from_min_size(Pos2::new(r.x as f32, r.y as f32), Vec2::new(bw as f32, bh as f32));
                    if app.panels.texture_tool.unpack_highlight.as_deref() == Some(r.name.as_str()) {
                        hl_rect = Some(rr);
                    }
                    boxes.push((rr, r.rotate_deg != 0));
                }
                show_atlas_preview_panel(
                    ui,
                    &mut app.panels.texture_tool.preview,
                    &page.image_path,
                    page.pma,
                    page.width as f32,
                    page.height as f32,
                    &boxes,
                    hl_rect,
                    Some(220.0),
                );
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(
                    egui::TextEdit::singleline(&mut app.panels.texture_tool.unpack_search)
                        .hint_text(lang.text("搜索子图名...", "Filter regions..."))
                        .desired_width(160.0),
                ).changed() {
                    app.panels.texture_tool.unpack_filtered = filter_regions(rep, &app.panels.texture_tool.unpack_search);
                }
                if ui.small_button(lang.text("全选", "Select All")).clicked() {
                    for r in &rep.regions {
                        app.panels.texture_tool.unpack_selected.insert(r.name.clone());
                    }
                }
                if ui.small_button(lang.text("全不选", "Deselect All")).clicked() {
                    app.panels.texture_tool.unpack_selected.clear();
                }
            });

            let filtered = &app.panels.texture_tool.unpack_filtered;
            egui::ScrollArea::vertical()
                .id_salt("unpack_regions_scroll")
                .auto_shrink([false, false])
                .show_rows(ui, ui.spacing().interact_size.y, filtered.len(), |ui, rows| {
                    for &i in &filtered[rows] {
                        let r = &rep.regions[i];
                        let mut checked = app.panels.texture_tool.unpack_selected.contains(&r.name);
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut checked, "").changed() {
                                if checked {
                                    app.panels.texture_tool.unpack_selected.insert(r.name.clone());
                                } else {
                                    app.panels.texture_tool.unpack_selected.remove(&r.name);
                                }
                            }
                            let is_hl = app.panels.texture_tool.unpack_highlight.as_deref() == Some(r.name.as_str());
                            if ui.selectable_label(is_hl, &r.name).clicked() {
                                app.panels.texture_tool.unpack_preview_page = r.page_index;
                                app.panels.texture_tool.unpack_highlight = Some(r.name.clone());
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}×{}{}{}",
                                        r.orig_width,
                                        r.orig_height,
                                        if r.rotate_deg != 0 { " · 旋90°" } else { "" },
                                        if r.trimmed { " · 裁剪" } else { "" }
                                    ))
                                    .size(10.5)
                                    .color(theme::palette().text_muted),
                                );
                            });
                        });
                    }
                });
        });
}

// 在等比适配画布中绘制图集棋盘底、纹理图像、全部子图边框与高亮选区
fn draw_atlas_preview_canvas(
    ui: &mut egui::Ui,
    tex_id: egui::TextureId,
    img_w: f32,
    img_h: f32,
    boxes: &[(Rect, bool)],
    highlight: Option<Rect>,
) {
    let avail = ui.available_size();
    let canvas_size = Vec2::new(avail.x.max(120.0), avail.y.max(120.0));
    let (rect, _) = ui.allocate_exact_size(canvas_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(24, 27, 34));
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, theme::palette().border_dark),
        egui::StrokeKind::Inside,
    );

    let pad = 8.0;
    let inner = rect.shrink(pad);
    let scale = (inner.width() / img_w.max(1.0)).min(inner.height() / img_h.max(1.0));
    let disp = Vec2::new(img_w * scale, img_h * scale);
    let img_rect = Rect::from_center_size(inner.center(), disp);

    // 透明棋盘底便于观察透明区域与白边
    painter.rect_filled(img_rect, 0.0, Color32::from_rgb(38, 42, 50));
    painter.image(
        tex_id,
        img_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );

    for &(r, rotated) in boxes {
        let sr = Rect::from_min_max(
            Pos2::new(img_rect.left() + r.left() * scale, img_rect.top() + r.top() * scale),
            Pos2::new(img_rect.left() + r.right() * scale, img_rect.top() + r.bottom() * scale),
        );
        let col = if rotated {
            Color32::from_rgba_unmultiplied(245, 184, 72, 160)
        } else {
            Color32::from_rgba_unmultiplied(76, 224, 178, 145)
        };
        painter.rect_stroke(sr, 0.0, Stroke::new(1.0_f32, col), egui::StrokeKind::Inside);
    }

    if let Some(r) = highlight {
        let sr = Rect::from_min_max(
            Pos2::new(img_rect.left() + r.left() * scale, img_rect.top() + r.top() * scale),
            Pos2::new(img_rect.left() + r.right() * scale, img_rect.top() + r.bottom() * scale),
        );
        painter.rect_filled(sr, 0.0, Color32::from_rgba_unmultiplied(255, 140, 64, 60));
        painter.rect_stroke(sr, 0.0, Stroke::new(2.0_f32, theme::palette().accent_warm), egui::StrokeKind::Inside);
    }
}

// 打包与解包共用的图集预览加载与错误展示封装
#[allow(clippy::too_many_arguments)]
fn show_atlas_preview_panel(
    ui: &mut egui::Ui,
    preview: &mut AtlasPreview,
    image_path: &Path,
    pma: bool,
    img_w: f32,
    img_h: f32,
    boxes: &[(Rect, bool)],
    highlight: Option<Rect>,
    fixed_height: Option<f32>,
) {
    match preview.ensure_preview(ui.ctx(), image_path, pma) {
        Ok((tex_id, _)) => {
            if let Some(h) = fixed_height {
                ui.allocate_ui(Vec2::new(ui.available_width(), h), |ui| {
                    draw_atlas_preview_canvas(ui, tex_id, img_w, img_h, boxes, highlight);
                });
            } else {
                draw_atlas_preview_canvas(ui, tex_id, img_w, img_h, boxes, highlight);
            }
        }
        Err(err) => {
            ui.colored_label(theme::AUTO_KEY_RED, err);
        }
    }
}
