// Metrics 实时性能统计与过绘热力图（Overdraw）控制面板

use crate::app::SericApp;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};
use seric_core::Attachment;

// 当前帧实时统计摘要（供性能面板与单元测试复用）
#[derive(Debug, Clone, Default)]
pub struct SkeletonMetrics {
    pub total_bones: usize,
    pub active_bones: usize,
    pub total_slots: usize,
    pub visible_slots: usize,
    pub rendered_vertices: usize,
    pub rendered_triangles: usize,
    pub draw_calls: usize,
    pub weighted_vertex_evals: usize,
    pub clipping_slots: usize,
    pub clipping_vertices: usize,
    pub texture_count: usize,
    pub constraint_count: usize,
}

// 从当前骨架和实例计算实时渲染与蒙皮开销指标
pub fn compute_skeleton_metrics(app: &SericApp) -> SkeletonMetrics {
    let skel = &app.document.skeleton;
    let inst = &app.document.instance;

    let mut m = SkeletonMetrics {
        total_bones: skel.bones.len(),
        active_bones: (0..skel.bones.len())
            .filter(|&i| inst.is_bone_active(skel, i))
            .count(),
        total_slots: skel.slots.len(),
        visible_slots: inst.slot_states.iter().filter(|s| s.visible).count(),
        rendered_vertices: inst.vertices.len(),
        rendered_triangles: inst.indices.len() / 3,
        draw_calls: inst.commands.len(),
        texture_count: skel.textures.len(),
        constraint_count: skel.constraints.len(),
        ..Default::default()
    };

    for si in 0..skel.slots.len() {
        if !inst.slot_states.get(si).is_some_and(|s| s.visible) {
            continue;
        }
        match inst.resolve_attachment(skel, si) {
            Some(Attachment::Mesh(mesh)) => {
                for vw in &mesh.weights {
                    m.weighted_vertex_evals += vw.len();
                }
            }
            Some(Attachment::Clipping(clip)) => {
                m.clipping_slots += 1;
                m.clipping_vertices += clip.polygon.len();
            }
            _ => {}
        }
    }
    m
}

// 渲染 Metrics 实时性能质检面板（含手游性能警戒色提示与过绘热力图一键切换）
pub fn show_metrics_window(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let m = compute_skeleton_metrics(app);

    let warn_col = Color32::from_rgb(242, 174, 68);
    let danger_col = Color32::from_rgb(232, 82, 86);
    let ok_col = Color32::from_rgb(86, 206, 152);

    let level_col = |val: usize, warn: usize, danger: usize| {
        if val >= danger {
            danger_col
        } else if val >= warn {
            warn_col
        } else {
            ok_col
        }
    };

    theme::sub_panel(ui, lang.text("实时渲染与蒙皮指标 (Metrics)", "Live Render & Skinning Metrics"), true, |ui| {
        egui::Grid::new("seric_metrics_grid")
            .num_columns(2)
            .spacing([18.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                metric_row(ui, lang.text("绘制批次 (Draw Calls)", "Draw Calls / Batches"), format!("{}", m.draw_calls), level_col(m.draw_calls, 8, 20));
                metric_row(ui, lang.text("当前渲染顶点 / 三角形", "Vertices / Triangles"), format!("{} / {}", m.rendered_vertices, m.rendered_triangles), level_col(m.rendered_triangles, 400, 1200));
                metric_row(ui, lang.text("每帧蒙皮权重计算量", "Weighted Vertex Ops"), format!("{}", m.weighted_vertex_evals), level_col(m.weighted_vertex_evals, 450, 1400));
                metric_row(ui, lang.text("裁剪遮罩插槽 / 顶点数", "Clipping Masks / Verts"), format!("{} / {}", m.clipping_slots, m.clipping_vertices), level_col(m.clipping_vertices, 16, 48));
                metric_row(ui, lang.text("活跃骨骼 / 总骨骼数", "Active / Total Bones"), format!("{} / {}", m.active_bones, m.total_bones), pal.text_primary);
                metric_row(ui, lang.text("可见插槽 / 总插槽数", "Visible / Total Slots"), format!("{} / {}", m.visible_slots, m.total_slots), pal.text_primary);
                metric_row(ui, lang.text("约束数 / 贴图资源数", "Constraints / Textures"), format!("{} / {}", m.constraint_count, m.texture_count), pal.text_primary);
            });
    });

    ui.add_space(8.0);
    egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(Stroke::new(
            1.0_f32,
            if app.view.overdraw_heatmap { warn_col } else { pal.border_subtle },
        ))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.checkbox(
                &mut app.view.overdraw_heatmap,
                egui::RichText::new(lang.text("开启视口过绘热力图 (Overdraw Heatmap)", "Enable Overdraw Heatmap"))
                    .strong(),
            );
            ui.label(
                egui::RichText::new(lang.text(
                    "以叠加亮度可视化每像素的重叠透明绘制层数：越亮红表示重叠越多，可通过自动轮廓网格紧贴透明边缘以大幅降低移动端 GPU 填充率开销。",
                    "Visualizes per-pixel overdraw layers via additive glow: brighter regions indicate stacked transparent pixels; tighten meshes with Auto Mesh to cut fill-rate cost.",
                ))
                .size(11.0)
                .color(pal.text_muted),
            );
        });
}

fn metric_row(ui: &mut egui::Ui, label: &str, value: String, col: Color32) {
    ui.label(egui::RichText::new(label).size(11.8).color(theme::palette().text_muted));
    ui.label(egui::RichText::new(value).strong().size(12.2).color(col));
    ui.end_row();
}
