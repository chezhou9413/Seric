//跨面板复用的控件、撤销快照辅助与几何标记。

use crate::app::EditorMode;
use crate::config::history::History;
use crate::config::i18n::Language;
use crate::config::settings::{EditorConfig, OnionSkinLayer};
use crate::config::workspace::WorkspacePage;
use crate::ui::theme;
use eframe::egui::{self, Color32, Pos2, Shape, Stroke};
use seric_core::{BoneWeight, Constraint, SkeletonData, Vec2 as CoreVec2};

pub const ROLE_IK_TGT: u8 = 1;
pub const ROLE_IK_CHAIN: u8 = 2;
pub const ROLE_PHYS: u8 = 4;

// 判断数值控件是否通过键盘直接输入提交而非拖拽触发
#[inline]
pub fn is_direct_edit(resp: &egui::Response) -> bool {
    resp.changed() && !resp.dragged() && !resp.drag_started() && !resp.drag_stopped()
}

// 为单个数值拖拽或键盘输入控件记录撤销快照
pub fn record_drag_or_edit_undo(
    resp: &egui::Response,
    history: &mut History,
    before: &SkeletonData,
) {
    if resp.drag_started() {
        history.begin_drag(before);
    }
    if is_direct_edit(resp) {
        history.record(before.clone());
    }
    if resp.drag_stopped() {
        history.end_drag(true);
    }
}

// 为单行文本编辑框合并记录一次重命名撤销快照
pub fn record_text_edit_undo(
    resp: &egui::Response,
    history: &mut History,
    before: &SkeletonData,
) {
    if resp.changed() {
        history.begin_drag(before);
    }
    if resp.lost_focus() {
        history.end_drag(true);
    }
}

// 聚合多控件面板单帧内的拖拽、直输、文本与取色器交互，统一提交撤销历史
#[derive(Default, Clone, Copy)]
pub struct UndoCapture {
    pub drag_started: bool,
    pub drag_stopped: bool,
    pub direct_edit: bool,
    pub text_changed: bool,
    pub text_lost_focus: bool,
    pub color_dragging: bool,
}

impl UndoCapture {
    pub fn observe_drag(&mut self, resp: &egui::Response) -> bool {
        self.drag_started |= resp.drag_started();
        self.drag_stopped |= resp.drag_stopped();
        if is_direct_edit(resp) {
            self.direct_edit = true;
        }
        resp.changed()
    }

    pub fn observe_discrete(&mut self, changed: bool) -> bool {
        if changed {
            self.direct_edit = true;
        }
        changed
    }

    pub fn observe_text(&mut self, resp: &egui::Response) -> bool {
        if resp.changed() {
            self.text_changed = true;
        }
        if resp.lost_focus() {
            self.text_lost_focus = true;
        }
        resp.changed()
    }

    pub fn observe_color(&mut self, ui: &egui::Ui, resp: &egui::Response) -> bool {
        if resp.changed() {
            if ui.input(|i| i.pointer.primary_down()) {
                self.color_dragging = true;
            } else {
                self.direct_edit = true;
            }
        }
        resp.changed()
    }

    pub fn needs_before_snapshot(self) -> bool {
        self.drag_started || self.direct_edit || self.text_changed || self.color_dragging
    }

    pub fn apply(self, ui: &egui::Ui, history: &mut History, before: &SkeletonData) {
        if self.drag_started || self.text_changed || self.color_dragging {
            history.begin_drag(before);
        }
        if self.direct_edit {
            history.record(before.clone());
        }
        self.finish(ui, history);
    }

    pub fn finish(self, ui: &egui::Ui, history: &mut History) {
        let color_released = !ui.ctx().wants_keyboard_input()
            && ui.input(|i| i.pointer.primary_released());
        if self.drag_stopped || self.text_lost_focus || color_released {
            history.end_drag(true);
        }
    }
}

// 渲染工作区页面的名称、默认模式与面板显隐组合配置项
pub fn workspace_page_editor_ui(
    ui: &mut egui::Ui,
    page: &mut WorkspacePage,
    lang: Language,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(lang.text("页面名称", "Page Name"));
        let w = (ui.available_width() - 8.0).max(110.0);
        changed |= ui.add(egui::TextEdit::singleline(&mut page.name).desired_width(w)).changed();
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(lang.text("默认模式", "Default Mode"));
        if ui
            .selectable_label(page.mode == EditorMode::Setup, lang.text("装配 Setup", "Setup"))
            .clicked()
        {
            page.mode = EditorMode::Setup;
            changed = true;
        }
        if ui
            .selectable_label(page.mode == EditorMode::Animate, lang.text("动画 Animate", "Animate"))
            .clicked()
        {
            page.mode = EditorMode::Animate;
            changed = true;
        }
    });
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);
    if ui.checkbox(&mut page.show_outliner, lang.text("层级树 (Outliner)", "Outliner")).changed() {
        let show = page.show_outliner;
        page.ensure_dock_layout().toggle_kind(crate::config::dock::EditorAreaKind::Outliner, show);
        changed = true;
    }
    if ui.checkbox(&mut page.show_properties, lang.text("属性编辑器 (Properties)", "Properties")).changed() {
        let show = page.show_properties;
        page.ensure_dock_layout().toggle_kind(crate::config::dock::EditorAreaKind::Properties, show);
        changed = true;
    }
    if ui.checkbox(&mut page.show_timeline, lang.text("底部时间轴 (Timeline)", "Timeline")).changed() {
        let show = page.show_timeline;
        page.ensure_dock_layout().toggle_kind(crate::config::dock::EditorAreaKind::Timeline, show);
        changed = true;
    }
    changed |= ui.checkbox(&mut page.show_toolbar, lang.text("视口左侧工具栏", "Viewport Toolbar")).changed();
    if ui.checkbox(&mut page.show_plugins, lang.text("插件侧边栏 (Plugins)", "Plugins Panel")).changed() {
        let show = page.show_plugins;
        page.ensure_dock_layout().toggle_kind(crate::config::dock::EditorAreaKind::Plugins, show);
        changed = true;
    }
    changed |= ui.checkbox(&mut page.show_bones, lang.text("视口骨骼与操纵杆", "Bones & Gizmos")).changed();
    changed |= ui.checkbox(&mut page.show_grid, lang.text("视口背景网格", "Viewport Grid")).changed();
    changed |= ui.checkbox(&mut page.show_onion_skin, lang.text("洋葱皮残影", "Onion Skin")).changed();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(lang.text("快速布局：", "Preset:")).color(theme::palette().text_muted));
        for preset in crate::config::dock::DockPreset::ALL {
            if ui.small_button(preset.label(lang)).clicked() {
                page.apply_dock_preset(preset);
                changed = true;
            }
        }
    });
    changed
}

// 渲染洋葱皮层级、步长、透明度与双色染色配置控件
pub fn onion_skin_settings_ui(ui: &mut egui::Ui, cfg: &mut EditorConfig) -> bool {
    let lang = cfg.language;
    let mut dirty = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(lang.text("洋葱皮显示层级:", "Onion Skin Layer:"));
        for (layer, label) in [
            (OnionSkinLayer::Behind, lang.text("图像下方", "Behind")),
            (OnionSkinLayer::InFront, lang.text("图像上方", "In Front")),
            (OnionSkinLayer::Split, lang.text("前下后上", "Split")),
        ] {
            if ui.selectable_label(cfg.onion_layer == layer, label).clicked() {
                cfg.onion_layer = layer;
                dirty = true;
            }
        }
    });
    dirty |= ui
        .add(
            egui::Slider::new(&mut cfg.onion_offset_sec, 0.02..=0.50)
                .text(lang.text("洋葱皮每层帧间隔（秒）", "Onion Skin Step (sec)")),
        )
        .changed();
    dirty |= ui
        .add(
            egui::Slider::new(&mut cfg.onion_opacity, 0.05..=1.0)
                .text(lang.text("洋葱皮残影不透明度", "Onion Skin Opacity")),
        )
        .changed();
    ui.horizontal(|ui| {
        ui.label(lang.text("前帧层数:", "Prev Frames:"));
        dirty |= ui
            .add(egui::DragValue::new(&mut cfg.onion_prev_frames).range(0..=5).speed(0.1))
            .changed();
        ui.add_space(10.0);
        ui.label(lang.text("后帧层数:", "Next Frames:"));
        dirty |= ui
            .add(egui::DragValue::new(&mut cfg.onion_next_frames).range(0..=5).speed(0.1))
            .changed();
    });
    dirty |= ui
        .checkbox(
            &mut cfg.onion_tint_enabled,
            lang.text("启用前后帧双色染色（取消则显示原图半透明残影）", "Tint Prev/Next Frames"),
        )
        .changed();
    if cfg.onion_tint_enabled {
        ui.horizontal(|ui| {
            ui.label(lang.text("前帧颜色:", "Prev Color:"));
            dirty |= ui.color_edit_button_srgb(&mut cfg.onion_prev_color).changed();
            ui.add_space(10.0);
            ui.label(lang.text("后帧颜色:", "Next Color:"));
            dirty |= ui.color_edit_button_srgb(&mut cfg.onion_next_color).changed();
        });
    }
    dirty
}

// 预建每根骨骼关联的 IK 目标、IK 链与物理约束角色位掩码
pub fn build_bone_roles(skel: &SkeletonData) -> Vec<u8> {
    let bone_count = skel.bones.len();
    let mut roles = vec![0u8; bone_count];
    for c in &skel.constraints {
        match c {
            Constraint::Ik(ik) => {
                if ik.target_bone < bone_count {
                    roles[ik.target_bone] |= ROLE_IK_TGT;
                }
                if ik.enabled {
                    for &cb in &ik.bones {
                        if cb < bone_count {
                            roles[cb] |= ROLE_IK_CHAIN;
                        }
                    }
                }
            }
            Constraint::Physics(p) if p.bone_index < bone_count => {
                roles[p.bone_index] |= ROLE_PHYS;
            }
            _ => {}
        }
    }
    roles
}

// 在给定中心绘制菱形关键帧或控制点
pub fn draw_diamond(
    painter: &egui::Painter,
    center: Pos2,
    half: f32,
    fill: Color32,
    stroke: Stroke,
) {
    let pts = vec![
        Pos2::new(center.x, center.y - half),
        Pos2::new(center.x + half, center.y),
        Pos2::new(center.x, center.y + half),
        Pos2::new(center.x - half, center.y),
    ];
    painter.add(Shape::convex_polygon(pts, fill, stroke));
}

// 渲染裁剪遮罩与碰撞框共用的多边形顶点列表编辑器，同步维护蒙皮权重数组长度
pub fn polygon_vertices_editor_ui(
    ui: &mut egui::Ui,
    polygon: &mut Vec<CoreVec2>,
    weights: &mut Vec<Vec<BoneWeight>>,
    lang: Language,
    undo: &mut UndoCapture,
) -> bool {
    let mut any_changed = false;
    let can_del = polygon.len() > 3;
    let mut remove_pt: Option<usize> = None;
    for (pi, pt) in polygon.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("P{pi}")).color(theme::palette().text_muted));
            let rx = ui.add(egui::DragValue::new(&mut pt.x).speed(1.0));
            let ry = ui.add(egui::DragValue::new(&mut pt.y).speed(1.0));
            any_changed |= undo.observe_drag(&rx);
            any_changed |= undo.observe_drag(&ry);
            if can_del && ui.small_button("×").clicked() {
                remove_pt = Some(pi);
            }
        });
    }
    if let Some(pi) = remove_pt {
        polygon.remove(pi);
        if pi < weights.len() {
            weights.remove(pi);
        }
        undo.observe_discrete(true);
        any_changed = true;
    }
    if ui.small_button(lang.text("+ 添加顶点", "+ Add Vertex")).clicked() {
        let last = polygon.last().copied().unwrap_or(CoreVec2::ZERO);
        let first = polygon.first().copied().unwrap_or(CoreVec2::ZERO);
        polygon.push(CoreVec2::new((last.x + first.x) * 0.5, (last.y + first.y) * 0.5));
        if !weights.is_empty() {
            let w = weights.last().cloned().unwrap_or_default();
            weights.push(w);
        }
        undo.observe_discrete(true);
        any_changed = true;
    }
    any_changed
}
