// 自动网格详细参数弹出面板与视口实时真实三角网预览（支持工程级参数记忆与一键恢复默认）

use super::world_to_screen;
use crate::app::SericApp;
use crate::config::keymap::ShortcutAction;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Shape, Stroke};
use seric_core::{Attachment, AutoMeshSettings, Vec2 as CoreVec2};
use std::collections::{HashSet, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

//视口与参数面板共享同一份局部几何，缩放和平移只改变屏幕坐标。
struct AutoMeshPreviewCache {
    hash: u64,
    vertices: Vec<CoreVec2>,
    indices: Vec<u32>,
    edges: Vec<(usize, usize)>,
}

//根据当前工程、贴图、附件及构网参数判断是否需要重新生成轮廓。
fn hash_auto_mesh_key(app: &SericApp, slot_idx: usize, s: AutoMeshSettings) -> u64 {
    let mut h = DefaultHasher::new();
    app.document.skeleton.topology_revision.hash(&mut h);
    app.document.history.revision().hash(&mut h);
    app.document.textures.generation().hash(&mut h);
    slot_idx.hash(&mut h);
    s.interior_density.to_bits().hash(&mut h);
    s.outer_margin_px.to_bits().hash(&mut h);
    s.inner_margin_px.to_bits().hash(&mut h);
    s.contour_spacing_px.to_bits().hash(&mut h);
    s.alpha_threshold.hash(&mut h);
    match app.document.attachment(slot_idx) {
        Some(Attachment::Region(r)) => {
            1u8.hash(&mut h);
            r.texture_id.hash(&mut h);
            r.x.to_bits().hash(&mut h);
            r.y.to_bits().hash(&mut h);
            r.rotation.to_bits().hash(&mut h);
            r.uv.map(f32::to_bits).hash(&mut h);
            r.width.to_bits().hash(&mut h);
            r.height.to_bits().hash(&mut h);
        }
        Some(Attachment::Mesh(m)) => {
            2u8.hash(&mut h);
            m.texture_id.hash(&mut h);
            m.name.hash(&mut h);
            app.document.instance.effective_skins().hash(&mut h);
            m.vertices.len().hash(&mut h);
            m.indices.len().hash(&mut h);
        }
        _ => 0u8.hash(&mut h),
    }
    h.finish()
}

//首次计算时保存有效三角形与去重的边，后续绘制仅读取共享结果。
fn resolve_auto_mesh_preview(
    ctx: &egui::Context,
    app: &SericApp,
    slot_idx: usize,
    settings: AutoMeshSettings,
) -> Option<Arc<AutoMeshPreviewCache>> {
    let cache_id = egui::Id::new("seric_auto_mesh_preview_cache");
    let hash = hash_auto_mesh_key(app, slot_idx, settings);
    if let Some(cached) = ctx.data(|d| d.get_temp::<Arc<AutoMeshPreviewCache>>(cache_id))
        && cached.hash == hash
    {
        return (!cached.indices.is_empty()).then_some(cached);
    }
    let (vertices, indices) = app.preview_auto_mesh_for_slot(slot_idx, settings)
        .map(|mesh| (mesh.vertices, mesh.indices))
        .unwrap_or_default();
    let mut seen = HashSet::with_capacity(indices.len());
    let mut edges = Vec::new();
    for tri in indices.chunks_exact(3) {
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let edge = (a.min(b) as usize, a.max(b) as usize);
            if seen.insert(edge) {
                edges.push(edge);
            }
        }
    }
    let cached = Arc::new(AutoMeshPreviewCache { hash, vertices, indices, edges });
    ctx.data_mut(|d| d.insert_temp(cache_id, Arc::clone(&cached)));
    (!cached.indices.is_empty()).then_some(cached)
}

// 在视口图像上实时叠加真实自动轮廓三角网格预览
pub(super) fn draw_auto_mesh_overlay(painter: &egui::Painter, rect: Rect, app: &SericApp) {
    let Some(draft) = &app.view.auto_mesh else {
        return;
    };
    let Some(slot) = app.document.skeleton.slots.get(draft.slot_idx) else {
        return;
    };
    let Some(&bone_world) = app.document.instance.world_transforms.get(slot.bone_index) else {
        return;
    };
    let Some(preview) =
        resolve_auto_mesh_preview(painter.ctx(), app, draft.slot_idx, draft.settings)
    else {
        return;
    };

    let screen_pts: Vec<Pos2> = preview.vertices
        .iter()
        .map(|&lp| {
            let wp = bone_world.transform_point(lp);
            world_to_screen(rect, app.view.pan, app.view.zoom, wp.x, wp.y)
        })
        .collect();

    let tri_fill = Color32::from_rgba_unmultiplied(64, 224, 208, 28);
    let wire_stroke = Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(84, 232, 220, 205));
    let mut fill = egui::Mesh::default();
    fill.vertices.reserve(screen_pts.len());
    for &point in &screen_pts {
        fill.colored_vertex(point, tri_fill);
    }
    fill.indices.extend_from_slice(&preview.indices);
    painter.add(Shape::mesh(fill));
    for &(a, b) in &preview.edges {
        painter.line_segment([screen_pts[a], screen_pts[b]], wire_stroke);
    }
    let mut top_anchor = Pos2::new(rect.center().x, rect.bottom());
    let v_fill = Color32::from_rgba_unmultiplied(156, 246, 238, 235);
    let v_rim = Stroke::new(0.9_f32, Color32::from_rgb(16, 22, 30));
    for &sp in &screen_pts {
        if sp.y < top_anchor.y {
            top_anchor = sp;
        }
        painter.circle_filled(sp, 2.5, v_fill);
        painter.circle_stroke(sp, 2.5, v_rim);
    }

    let tag = format!("自动网格预览：{} 点 / {} 面", preview.vertices.len(), preview.indices.len() / 3);
    super::draw_tag_pill(painter, rect, top_anchor, tag, Color32::from_rgb(76, 232, 206));
}

// 绘制自动网格详细参数设置浮窗（可拖动、保留画布缩放平移、记住工程上次参数并支持恢复默认）
pub(super) fn show_auto_mesh_panel(app: &mut SericApp, ui: &egui::Ui, rect: Rect) {
    let Some(snap) = app.view.auto_mesh.clone() else {
        return;
    };
    let lang = app.config.language;
    let pal = theme::palette();
    let slot_name = app
        .document
        .skeleton
        .slots
        .get(snap.slot_idx)
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let preview_stats = resolve_auto_mesh_preview(ui.ctx(), app, snap.slot_idx, snap.settings)
        .map(|mesh| (mesh.vertices.len(), mesh.indices.len() / 3));
    let shortcut_hint = app
        .config
        .keymap
        .get(ShortcutAction::AutoFitMesh)
        .map(|b| b.display())
        .unwrap_or_else(|| "Ctrl+Alt+D".to_string());

    let mut settings = snap.settings;
    let mut open = true;
    let mut do_commit = false;
    let mut do_cancel = false;

    // 非文本框编辑态下支持 Enter 确认生成、Esc 取消关闭
    if !ui.ctx().output(|o| o.ime.is_some()) {
        let (enter, esc) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if esc {
            do_cancel = true;
        } else if enter {
            do_commit = true;
        }
    }

    let default_pos = Pos2::new((rect.right() - 344.0).max(rect.left() + 14.0), rect.top() + 48.0);
    egui::Window::new(lang.text("自动网格设置", "Auto Mesh Settings"))
        .id(egui::Id::new("seric_auto_mesh_settings_panel"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_pos(default_pos)
        .default_width(326.0)
        .frame(
            egui::Frame::window(ui.style())
                .fill(Color32::from_rgba_unmultiplied(24, 30, 38, 244))
                .stroke(Stroke::new(1.2_f32, theme::MODE_MESH_EDIT))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::same(10)),
        )
        .show(ui.ctx(), |ui| {
            // 目标插槽与实时点数/面数统计
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{}: {slot_name}", lang.text("目标图像", "Target")))
                        .size(11.5)
                        .strong()
                        .color(theme::ink_color(Color32::from_rgb(132, 238, 224))),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some((vc, tc)) = preview_stats {
                        ui.label(
                            egui::RichText::new(format!("{vc} 点 / {tc} 面"))
                                .size(11.0)
                                .color(pal.accent_warm),
                        );
                    }
                });
            });
            ui.add_space(4.0);

            // 快捷预设与恢复默认
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(lang.text("预设", "Preset")).size(11.0).color(pal.text_muted));
                if ui.small_button(lang.text("低面", "Low")).clicked() {
                    settings = AutoMeshSettings::low_poly();
                }
                if ui.small_button(lang.text("标准", "Std")).clicked() {
                    settings = AutoMeshSettings::standard();
                }
                if ui.small_button(lang.text("精细", "High")).clicked() {
                    settings = AutoMeshSettings::detailed();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(lang.text("恢复默认", "Reset Default"))
                        .on_hover_text(lang.text("恢复所有自动网格参数为默认值", "Restore default auto-mesh parameters"))
                        .clicked()
                    {
                        settings = AutoMeshSettings::default();
                    }
                });
            });

            ui.separator();

            // 详细参数调节区（所有数值变更即刻刷新视口三角网预览）
            egui::Grid::new("seric_auto_mesh_param_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(lang.text("内部点密度", "Inner Density"))
                        .on_hover_text(lang.text("0 表示仅生成外轮廓无内部点；值越大内部布点越密", "0 = boundary only; higher = denser interior points"));
                    ui.add(
                        egui::Slider::new(&mut settings.interior_density, 0.0..=3.0)
                            .step_by(0.05)
                            .fixed_decimals(2),
                    );
                    ui.end_row();

                    ui.label(lang.text("外边缘距离", "Outer Margin"))
                        .on_hover_text(lang.text("沿透明轮廓向外扩补的安全像素距离（0 表示紧贴不透明像素）", "Outward expansion margin around alpha contour (px)"));
                    ui.add(
                        egui::Slider::new(&mut settings.outer_margin_px, 0.0..=24.0)
                            .step_by(0.5)
                            .fixed_decimals(1)
                            .suffix(" px"),
                    );
                    ui.end_row();

                    ui.label(lang.text("内边缘距离", "Inner Margin"))
                        .on_hover_text(lang.text("内部布点与外轮廓边缘保持的最小安全内距，越大边缘越清爽", "Minimum inward margin from outer contour for interior vertices (px)"));
                    ui.add(
                        egui::Slider::new(&mut settings.inner_margin_px, 0.0..=40.0)
                            .step_by(0.5)
                            .fixed_decimals(1)
                            .suffix(" px"),
                    );
                    ui.end_row();

                    ui.label(lang.text("外轮廓点距", "Contour Step"))
                        .on_hover_text(lang.text("外轮廓顶点步长：越小曲线越贴合精细，越大面数越精简", "Outer contour vertex spacing (smaller = finer curve)"));
                    ui.add(
                        egui::Slider::new(&mut settings.contour_spacing_px, 4.0..=80.0)
                            .step_by(1.0)
                            .fixed_decimals(0)
                            .suffix(" px"),
                    );
                    ui.end_row();

                    ui.label(lang.text("透明阈值", "Alpha Cutoff"))
                        .on_hover_text(lang.text("不透明像素判定阈值，调高可裁掉边缘微弱发光或软阴影", "Alpha threshold to classify opaque pixels"));
                    ui.add(egui::Slider::new(&mut settings.alpha_threshold, 1..=250));
                    ui.end_row();
                });

            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!(
                    "{} · {} {}",
                    lang.text("参数随当前工程自动记住", "Saved per project"),
                    lang.text("快捷键直接应用上次参数:", "Quick shortcut:"),
                    shortcut_hint
                ))
                .size(10.0)
                .color(pal.text_muted),
            );
            ui.separator();

            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(lang.text("生成网格 (Enter)", "Generate (Enter)"))
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(Color32::from_rgb(36, 156, 138)),
                    )
                    .clicked()
                {
                    do_commit = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(lang.text("取消 (Esc)", "Cancel")).clicked() {
                        do_cancel = true;
                    }
                });
            });
        });

    if let Some(draft) = app.view.auto_mesh.as_mut() {
        draft.settings = settings;
    }
    if do_cancel || !open {
        app.cancel_auto_mesh_dialog();
    } else if do_commit {
        app.commit_auto_mesh_dialog();
    }
}
