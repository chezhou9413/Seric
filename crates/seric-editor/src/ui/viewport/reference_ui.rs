// 视口背景/前景参考图垫底叠加层与轻量设置浮层（支持 PNG/JPG、透明度、偏移、缩放与锁定）

use super::world_to_screen;
use crate::app::SericApp;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};

// 参考图运行时状态（仅保存当前会话的贴图句柄与变换参数）
#[derive(Default)]
pub struct ReferenceImageState {
    pub path: Option<String>,
    pub texture: Option<egui::TextureHandle>,
    pub size: [f32; 2],
    pub visible: bool,
    pub in_front: bool,
    pub opacity: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale: f32,
    pub locked: bool,
}

impl ReferenceImageState {
    pub fn new() -> Self {
        Self {
            path: None,
            texture: None,
            size: [0.0, 0.0],
            visible: true,
            in_front: false,
            opacity: 0.45,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            locked: false,
        }
    }

    // 弹出系统文件对话框载入本地 PNG/JPG 作为视口垫底参考图
    pub fn load_dialog(&mut self, ctx: &egui::Context) -> Result<Option<String>, String> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Image", &["png", "jpg", "jpeg"])
            .pick_file()
        else {
            return Ok(None);
        };
        let img = image::open(&path)
            .map_err(|e| format!("读取参考图 '{}' 失败: {e}", path.display()))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let color_img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
        let handle = ctx.load_texture("seric_viewport_ref_image", color_img, egui::TextureOptions::LINEAR);
        let path_str = path.to_string_lossy().into_owned();
        self.texture = Some(handle);
        self.size = [w as f32, h as f32];
        self.path = Some(path_str.clone());
        self.visible = true;
        Ok(Some(path_str))
    }

    pub fn clear(&mut self) {
        self.path = None;
        self.texture = None;
        self.size = [0.0, 0.0];
    }
}

// 在视口绘制垫底或前景半透明参考图，随相机平移缩放精准跟随世界坐标系
pub(super) fn paint_reference_image(
    painter: &egui::Painter,
    rect: Rect,
    app: &SericApp,
    foreground_pass: bool,
) {
    let rf = &app.reference_image;
    if !rf.visible || rf.in_front != foreground_pass {
        return;
    }
    let Some(tex) = &rf.texture else {
        return;
    };
    let w = rf.size[0] * rf.scale.clamp(0.05, 10.0) * app.view.zoom;
    let h = rf.size[1] * rf.scale.clamp(0.05, 10.0) * app.view.zoom;
    if w < 2.0 || h < 2.0 {
        return;
    }
    let center = world_to_screen(rect, app.view.pan, app.view.zoom, rf.offset_x, rf.offset_y);
    let img_rect = Rect::from_center_size(center, Vec2::new(w, h));
    let alpha = (rf.opacity.clamp(0.05, 1.0) * 255.0).round() as u8;
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    painter.with_clip_rect(rect).image(
        tex.id(),
        img_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );
}

// 视口右上角弹出的参考图设置浮层
pub(super) fn show_reference_popover(app: &mut SericApp, ui: &mut egui::Ui, rect: Rect) {
    if !app.panels.show_reference_popover {
        return;
    }
    let lang = app.config.language;
    let pal = theme::palette();
    let pos = Pos2::new((rect.right() - 296.0).max(rect.left() + 8.0), rect.top() + 42.0);
    let mut close = false;

    egui::Area::new(egui::Id::new("seric_ref_image_popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.bg_subpanel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(272.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(lang.text("背景参考图 (Reference)", "Reference Image")).strong().size(12.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(lang.text("载入参考图...", "Load Image...")).clicked() {
                            match app.reference_image.load_dialog(ui.ctx()) {
                                Ok(Some(p)) => app.status_message = format!("已载入参考图: {p}"),
                                Ok(None) => {}
                                Err(e) => app.status_message = e,
                            }
                        }
                        if app.reference_image.texture.is_some()
                            && ui.button(lang.text("清除", "Clear")).clicked()
                        {
                            app.reference_image.clear();
                        }
                    });
                    if let Some(p) = &app.reference_image.path {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(p).size(10.5).color(pal.text_muted));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut app.reference_image.visible, lang.text("显示", "Visible"));
                        ui.checkbox(&mut app.reference_image.in_front, lang.text("置于顶层", "In Front"));
                        ui.checkbox(&mut app.reference_image.locked, lang.text("锁定", "Lock"));
                    });
                    ui.add(
                        egui::Slider::new(&mut app.reference_image.opacity, 0.05..=1.0)
                            .text(lang.text("不透明度", "Opacity")),
                    );
                    ui.add_enabled_ui(!app.reference_image.locked, |ui| {
                        ui.add(
                            egui::Slider::new(&mut app.reference_image.scale, 0.1..=4.0)
                                .text(lang.text("缩放倍率", "Scale")),
                        );
                        ui.horizontal(|ui| {
                            ui.label(lang.text("世界偏移:", "Offset:"));
                            ui.add(egui::DragValue::new(&mut app.reference_image.offset_x).speed(1.0).prefix("X "));
                            ui.add(egui::DragValue::new(&mut app.reference_image.offset_y).speed(1.0).prefix("Y "));
                            if ui.small_button(lang.text("复位", "Reset")).clicked() {
                                app.reference_image.offset_x = 0.0;
                                app.reference_image.offset_y = 0.0;
                                app.reference_image.scale = 1.0;
                            }
                        });
                    });
                });
        });
    if close {
        app.panels.show_reference_popover = false;
    }
}
