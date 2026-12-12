// Blender 风格可自由拆分、合并与拖拽停靠的主工作区渲染器

use crate::app::SericApp;
use crate::config::dock::{DockDropZone, DockNode, EditorAreaKind, SplitAxis};
use crate::plugins;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::{curve_editor, outliner, properties, theme, timeline, viewport};
use eframe::egui::{self, Color32, CornerRadius, Order, Pos2, Rect, Sense, Stroke, Vec2};

const SPLITTER_THICK: f32 = 5.0;
const PANE_HEADER_H: f32 = 24.0;
const MIN_PANE_PX: f32 = 96.0;

// 正在拖拽页签的临时会话状态
#[derive(Clone, Copy)]
struct DockDragState {
    src_pane: u32,
    src_tab: usize,
    kind: EditorAreaKind,
}

// 帧内交互产生的停靠树变更动作（延迟到递归绘制结束后统一执行并持久化）
enum DockAction {
    ResizeSplit(u32, f32),
    SwitchTab(u32, usize),
    ReplaceActive(u32, EditorAreaKind),
    AddTab(u32, EditorAreaKind),
    SplitPane(u32, SplitAxis, EditorAreaKind),
    DetachTab(u32, usize, SplitAxis),
    CloseTab(u32, usize),
    MoveTab(u32, usize, u32, DockDropZone),
}

// 渲染整个可定制主编辑工作区（替代原先固定的左侧/右侧/底部停靠布局）
pub fn show_dock_workspace(app: &mut SericApp, ctx: &egui::Context, pal: theme::LivePalette) {
    let root = app.active_page_mut().ensure_dock_layout().clone();
    let drag_id = egui::Id::new("seric_dock_tab_drag");
    let mut drag_state: Option<DockDragState> = ctx.data(|d| d.get_temp(drag_id));
    let mut actions: Vec<DockAction> = Vec::new();
    let mut hovered_drop: Option<(u32, DockDropZone, Rect)> = None;
    let mut splitter_released = false;
    let vp_count = root.count_kind(EditorAreaKind::Viewport);

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(pal.bg_panel))
        .show(ctx, |ui| {
            let full_rect = ui.available_rect_before_wrap();
            render_node(
                app,
                ui,
                &root,
                full_rect,
                pal,
                vp_count,
                &mut drag_state,
                &mut hovered_drop,
                &mut actions,
                &mut splitter_released,
            );
        });

    // 绘制实时拖拽停靠预览半透明蓝框与浮标
    if let Some(drag) = drag_state {
        let lang = app.config.language;
        let ptr_down = ctx.input(|i| i.pointer.primary_down());
        let ptr_pos = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let fg = ctx.layer_painter(egui::LayerId::new(Order::Foreground, egui::Id::new("seric_dock_preview")));

        if let Some((_, zone, preview_rect)) = hovered_drop {
            fg.rect_filled(
                preview_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(64, 158, 255, 58),
            );
            fg.rect_stroke(
                preview_rect,
                CornerRadius::same(4),
                Stroke::new(2.0_f32, Color32::from_rgb(98, 194, 255)),
                egui::StrokeKind::Inside,
            );
            let hint = match zone {
                DockDropZone::Center => lang.text("合并为页签", "Merge as Tab"),
                DockDropZone::Left => lang.text("停靠到左侧", "Dock Left"),
                DockDropZone::Right => lang.text("停靠到右侧", "Dock Right"),
                DockDropZone::Top => lang.text("停靠到上方", "Dock Top"),
                DockDropZone::Bottom => lang.text("停靠到下方", "Dock Bottom"),
            };
            fg.text(
                preview_rect.center(),
                egui::Align2::CENTER_CENTER,
                hint,
                egui::FontId::proportional(13.0),
                Color32::WHITE,
            );
        }
        if let Some(pos) = ptr_pos {
            let pill = Rect::from_min_size(pos + Vec2::new(12.0, -10.0), Vec2::new(96.0, 22.0));
            fg.rect_filled(pill, CornerRadius::same(5), Color32::from_rgba_unmultiplied(30, 52, 78, 230));
            fg.rect_stroke(pill, CornerRadius::same(5), Stroke::new(1.0_f32, Color32::from_rgb(108, 196, 255)), egui::StrokeKind::Inside);
            fg.text(
                pill.center(),
                egui::Align2::CENTER_CENTER,
                drag.kind.label(lang),
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }

        if !ptr_down {
            if let Some((dst_pane, zone, _)) = hovered_drop {
                actions.push(DockAction::MoveTab(drag.src_pane, drag.src_tab, dst_pane, zone));
            }
            drag_state = None;
        }
    }
    ctx.data_mut(|d| {
        if let Some(st) = drag_state {
            d.insert_temp(drag_id, st);
        } else {
            d.remove::<DockDragState>(drag_id);
        }
    });

    // 应用全部树变更并在结构调整或拖拽释放时落盘保存
    if !actions.is_empty() || splitter_released {
        let mut structural = false;
        let page = app.active_page_mut();
        let tree = page.ensure_dock_layout();
        for act in actions {
            match act {
                DockAction::ResizeSplit(id, f) => {
                    tree.set_split_fraction(id, f);
                }
                DockAction::SwitchTab(pid, tidx) => {
                    structural |= tree.switch_tab(pid, tidx);
                }
                DockAction::ReplaceActive(pid, kind) => {
                    structural |= tree.replace_active_tab(pid, kind);
                }
                DockAction::AddTab(pid, kind) => {
                    structural |= tree.add_tab(pid, kind);
                }
                DockAction::SplitPane(pid, axis, kind) => {
                    structural |= tree.split_pane(pid, axis, kind, false);
                }
                DockAction::DetachTab(pid, tidx, axis) => {
                    structural |= tree.detach_tab_to_split(pid, tidx, axis);
                }
                DockAction::CloseTab(pid, tidx) => {
                    structural |= tree.close_tab(pid, tidx);
                }
                DockAction::MoveTab(sp, st, dp, zone) => {
                    structural |= tree.move_tab_to(sp, st, dp, zone);
                }
            }
        }
        page.sync_flags_from_dock();
        if structural || splitter_released {
            app.save_config();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_node(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    node: &DockNode,
    rect: Rect,
    pal: theme::LivePalette,
    vp_count: usize,
    drag_state: &mut Option<DockDragState>,
    hovered_drop: &mut Option<(u32, DockDropZone, Rect)>,
    actions: &mut Vec<DockAction>,
    splitter_released: &mut bool,
) {
    if rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }
    match node {
        DockNode::Split {
            id,
            axis,
            fraction,
            first,
            second,
        } => {
            let (first_rect, split_rect, second_rect) = compute_split_rects(rect, *axis, *fraction);
            render_node(
                app, ui, first, first_rect, pal, vp_count, drag_state, hovered_drop, actions, splitter_released,
            );
            render_node(
                app, ui, second, second_rect, pal, vp_count, drag_state, hovered_drop, actions, splitter_released,
            );

            // 可拖拽分割条（悬停与拖动高亮提示）
            let resp = ui.interact(split_rect, egui::Id::new(("seric_dock_split", *id)), Sense::drag());
            if resp.hovered() || resp.dragged() {
                ui.ctx().set_cursor_icon(match axis {
                    SplitAxis::Horizontal => egui::CursorIcon::ResizeHorizontal,
                    SplitAxis::Vertical => egui::CursorIcon::ResizeVertical,
                });
            }
            let painter = ui.painter();
            painter.rect_filled(split_rect, CornerRadius::ZERO, pal.bg_header);
            let line_col = if resp.dragged() {
                Color32::from_rgb(98, 194, 255)
            } else if resp.hovered() {
                pal.accent_primary
            } else {
                pal.border_dark
            };
            let stroke = Stroke::new(if resp.hovered() || resp.dragged() { 2.0_f32 } else { 1.0_f32 }, line_col);
            match axis {
                SplitAxis::Horizontal => {
                    let cx = split_rect.center().x;
                    painter.line_segment([Pos2::new(cx, split_rect.top()), Pos2::new(cx, split_rect.bottom())], stroke);
                }
                SplitAxis::Vertical => {
                    let cy = split_rect.center().y;
                    painter.line_segment([Pos2::new(split_rect.left(), cy), Pos2::new(split_rect.right(), cy)], stroke);
                }
            }
            if resp.dragged()
                && let Some(pos) = ui.input(|i| i.pointer.hover_pos()).or(resp.interact_pointer_pos())
            {
                let next_frac = match axis {
                    SplitAxis::Horizontal => ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.12, 0.88),
                    SplitAxis::Vertical => ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.12, 0.88),
                };
                if (next_frac - *fraction).abs() > 1e-4 {
                    actions.push(DockAction::ResizeSplit(*id, next_frac));
                }
            }
            if resp.drag_stopped() {
                *splitter_released = true;
            }
        }
        DockNode::Pane { id, tabs, active } => {
            if tabs.is_empty() {
                return;
            }
            let act_idx = (*active).min(tabs.len() - 1);
            let active_kind = tabs[act_idx];
            let pure_viewport = tabs.len() == 1 && active_kind == EditorAreaKind::Viewport;

            let content_rect = if pure_viewport {
                rect
            } else {
                let header_rect = Rect::from_min_max(
                    rect.min,
                    Pos2::new(rect.right(), (rect.top() + PANE_HEADER_H).min(rect.bottom())),
                );
                let body_rect = Rect::from_min_max(Pos2::new(rect.left(), header_rect.bottom()), rect.max);
                render_pane_header(app, ui, *id, tabs, act_idx, header_rect, pal, vp_count, drag_state, actions);
                body_rect
            };

            // 严格裁剪渲染该区域内容，防止子控件溢出到相邻分栏
            let bg = match active_kind {
                EditorAreaKind::Viewport => {
                    let g = app.config.viewport_bg_gray;
                    Color32::from_rgb(g, g, g)
                }
                EditorAreaKind::Timeline => pal.bg_timeline,
                _ => pal.bg_panel,
            };
            ui.painter().rect_filled(content_rect, CornerRadius::ZERO, bg);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("seric_dock_pane_body", *id, active_kind as u8))
                    .max_rect(content_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(content_rect);
            render_area_contents(app, &mut child, active_kind, content_rect);

            // 拖拽页签停靠落点判定
            if let Some(drag) = *drag_state
                && let Some(ptr) = ui.input(|i| i.pointer.hover_pos())
                && rect.contains(ptr)
            {
                let allow_center = !pure_viewport && drag.src_pane != *id;
                let (zone, preview) = compute_drop_zone(rect, ptr, allow_center);
                if !(drag.src_pane == *id && (zone == DockDropZone::Center || tabs.len() <= 1)) {
                    *hovered_drop = Some((*id, zone, preview));
                }
            }
        }
    }
}

//为分栏操作保留右侧位置，左侧标签按实测文字宽度分配。
#[allow(clippy::too_many_arguments)]
fn render_pane_header(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    pane_id: u32,
    tabs: &[EditorAreaKind],
    active: usize,
    rect: Rect,
    pal: theme::LivePalette,
    vp_count: usize,
    drag_state: &mut Option<DockDragState>,
    actions: &mut Vec<DockAction>,
) {
    let lang = app.config.language;
    ui.painter().rect_filled(rect, CornerRadius::ZERO, pal.bg_header);
    ui.painter().line_segment(
        [Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())],
        Stroke::new(1.0_f32, pal.border_dark),
    );

    let inner_rect = rect.shrink2(Vec2::new(4.0, 1.0));
    let right_w = if tabs.len() > 1 { 92.0 } else { 70.0 };
    let left_rect = Rect::from_min_max(
        inner_rect.min,
        Pos2::new((inner_rect.right() - right_w - 4.0).max(inner_rect.left() + 24.0), inner_rect.bottom()),
    );
    let right_rect = Rect::from_min_max(
        Pos2::new(left_rect.right() + 4.0, inner_rect.top()),
        inner_rect.max,
    );

    let mut hdr_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("seric_dock_pane_hdr_l", pane_id))
            .max_rect(left_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    hdr_ui.set_clip_rect(left_rect);
    hdr_ui.spacing_mut().item_spacing.x = 3.0;
    hdr_ui.spacing_mut().button_padding = Vec2::new(4.0, 1.0);
    hdr_ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    hdr_ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;

    //给添加按钮留位，停靠在一起的页签宽度不足时收为图标。
    let tab_limit = ((left_rect.width() - 23.0) / tabs.len() as f32 - hdr_ui.spacing().item_spacing.x).max(1.0);
    for (idx, &kind) in tabs.iter().enumerate() {
        let is_act = idx == active;
        let fg = if is_act { pal.text_primary } else { pal.text_muted };
        let label = kind.label(lang);
        let font = egui::FontId::proportional((pal.font_size - 1.0).clamp(10.0, 14.0));
        let caption = theme::fitted_text(&hdr_ui, label, font, fg, tab_limit - 26.0, 1);
        let width = (caption.size().x + 26.0).clamp(40.0, 150.0).min(tab_limit);
        let size = Vec2::new(width, (rect.height() - 2.0).max(1.0));
        let (tab_rect, resp) = hdr_ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = hdr_ui.painter().with_clip_rect(tab_rect);
        if is_act && tabs.len() > 1 {
            painter.rect_filled(tab_rect, 0.0, pal.bg_panel);
            let line = Rect::from_min_size(tab_rect.left_bottom() - Vec2::new(0.0, 2.0), Vec2::new(width, 2.0));
            painter.rect_filled(line, 0.0, area_accent(kind, pal));
        } else if resp.hovered() || resp.has_focus() {
            painter.rect_filled(tab_rect, 2.0, pal.bg_input_hover);
        }
        let show_label = width >= 44.0;
        let center = if show_label { tab_rect.left_center() + Vec2::new(9.0, 0.0) } else { tab_rect.center() };
        let icon = Rect::from_center_size(center, Vec2::splat(width.min(12.0)));
        svg_icons::paint_svg(&painter, icon, area_icon(kind), fg);
        if show_label {
            painter.galley(tab_rect.left_center() + Vec2::new(19.0, -caption.size().y * 0.5), caption, fg);
        }
        if resp.clicked() {
            actions.push(DockAction::SwitchTab(pane_id, idx));
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            *drag_state = Some(DockDragState {
                src_pane: pane_id,
                src_tab: idx,
                kind,
            });
        }
        resp.on_hover_ui(|ui| {
            ui.strong(label);
            ui.label(lang.text(
                "拖到区域中央合并，拖到边缘拆分，右键切换面板类型",
                "Drag to the center to merge or to an edge to split. Right-click to switch panels.",
            ));
        })
        .context_menu(|ui| {
            ui.label(egui::RichText::new(lang.text("切换当前区域类型", "Switch Editor Type")).size(10.5).color(pal.text_muted));
            for k in EditorAreaKind::ALL {
                if ui.selectable_label(k == kind, k.label(lang)).clicked() {
                    actions.push(DockAction::ReplaceActive(pane_id, k));
                    ui.close_menu();
                }
            }
            if tabs.len() > 1 {
                ui.separator();
                if ui.button(lang.text("拆出为左右独立分栏", "Detach to Side Split")).clicked() {
                    actions.push(DockAction::DetachTab(pane_id, idx, SplitAxis::Horizontal));
                    ui.close_menu();
                }
                if ui.button(lang.text("拆出为上下独立分栏", "Detach to Vertical Split")).clicked() {
                    actions.push(DockAction::DetachTab(pane_id, idx, SplitAxis::Vertical));
                    ui.close_menu();
                }
            }
        });
    }

    // 「+」合并添加页签按钮
    hdr_ui.menu_button(egui::RichText::new("+").size(11.5).strong(), |ui| {
        ui.label(egui::RichText::new(lang.text("合并添加页签", "Merge Tab Here")).size(10.5).color(pal.text_muted));
        for k in EditorAreaKind::ALL {
            if k == EditorAreaKind::Viewport {
                continue;
            }
            if ui.button(k.label(lang)).clicked() {
                actions.push(DockAction::AddTab(pane_id, k));
                ui.close_menu();
            }
        }
    });

    // 右侧独立裁剪区：拆分出页签 / 左右分栏 / 上下分栏 / 关闭区域（绝不与左侧页签重合）
    let active_kind = tabs[active];
    let can_close = !(active_kind == EditorAreaKind::Viewport && vp_count <= 1);
    let companion = default_split_companion(active_kind);
    let mut act_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("seric_dock_pane_hdr_r", pane_id))
            .max_rect(right_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    act_ui.set_clip_rect(right_rect);
    act_ui.spacing_mut().item_spacing.x = 2.0;
    act_ui.spacing_mut().button_padding = Vec2::new(4.0, 1.0);
    act_ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    act_ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
    if act_ui
        .add_enabled(can_close, egui::Button::new(egui::RichText::new("×").size(11.0)).small())
        .on_hover_text(lang.text("关闭当前页签并合并空间回相邻区域", "Close tab / join area"))
        .clicked()
    {
        actions.push(DockAction::CloseTab(pane_id, active));
    }
    if act_ui
        .small_button(egui::RichText::new("⬓").size(10.5))
        .on_hover_text(lang.text("上下拆分此区域", "Split area top/bottom"))
        .clicked()
    {
        actions.push(DockAction::SplitPane(pane_id, SplitAxis::Vertical, companion));
    }
    if act_ui
        .small_button(egui::RichText::new("◫").size(10.5))
        .on_hover_text(lang.text("左右拆分此区域", "Split area left/right"))
        .clicked()
    {
        actions.push(DockAction::SplitPane(pane_id, SplitAxis::Horizontal, companion));
    }
    if tabs.len() > 1
        && act_ui
            .small_button(egui::RichText::new("↗").size(10.5))
            .on_hover_text(lang.text("将当前合并页签拆分为独立区域", "Detach active tab into separate split"))
            .clicked()
    {
        actions.push(DockAction::DetachTab(pane_id, active, SplitAxis::Vertical));
    }
}

fn render_area_contents(app: &mut SericApp, ui: &mut egui::Ui, kind: EditorAreaKind, rect: Rect) {
    match kind {
        EditorAreaKind::Viewport => viewport::show_viewport(app, ui),
        EditorAreaKind::Outliner => {
            outliner::show_outliner(app, ui);
            app.record_tutorial_target("outliner_panel", rect);
        }
        EditorAreaKind::Properties => {
            properties::show_properties(app, ui);
            app.record_tutorial_target("properties_rail", rect);
        }
        EditorAreaKind::Constraints => {
            properties::show_constraints_panel(app, ui);
        }
        EditorAreaKind::Timeline => {
            timeline::show_timeline(app, ui);
            app.record_tutorial_target("timeline_bar", rect);
        }
        EditorAreaKind::CurveEditor => {
            curve_editor::show_curve_editor_panel(app, ui);
        }
        EditorAreaKind::Plugins => {
            plugins::show_plugin_panel(app, ui);
        }
    }
}

fn compute_split_rects(rect: Rect, axis: SplitAxis, fraction: f32) -> (Rect, Rect, Rect) {
    let half = SPLITTER_THICK * 0.5;
    match axis {
        SplitAxis::Horizontal => {
            let total = rect.width().max(1.0);
            let min_f = (MIN_PANE_PX / total).min(0.45);
            let f = fraction.clamp(min_f, 1.0 - min_f);
            let mid_x = (rect.left() + total * f).round();
            let a = Rect::from_min_max(rect.min, Pos2::new((mid_x - half).max(rect.left()), rect.bottom()));
            let s = Rect::from_min_max(Pos2::new(a.right(), rect.top()), Pos2::new((mid_x + half).min(rect.right()), rect.bottom()));
            let b = Rect::from_min_max(Pos2::new(s.right(), rect.top()), rect.max);
            (a, s, b)
        }
        SplitAxis::Vertical => {
            let total = rect.height().max(1.0);
            let min_f = (MIN_PANE_PX / total).min(0.45);
            let f = fraction.clamp(min_f, 1.0 - min_f);
            let mid_y = (rect.top() + total * f).round();
            let a = Rect::from_min_max(rect.min, Pos2::new(rect.right(), (mid_y - half).max(rect.top())));
            let s = Rect::from_min_max(Pos2::new(rect.left(), a.bottom()), Pos2::new(rect.right(), (mid_y + half).min(rect.bottom())));
            let b = Rect::from_min_max(Pos2::new(rect.left(), s.bottom()), rect.max);
            (a, s, b)
        }
    }
}

fn compute_drop_zone(rect: Rect, ptr: Pos2, allow_center: bool) -> (DockDropZone, Rect) {
    let rx = ((ptr.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
    let ry = ((ptr.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    let edge = 0.24;
    let zone = if allow_center && rx > edge && rx < 1.0 - edge && ry > edge && ry < 1.0 - edge {
        DockDropZone::Center
    } else {
        let dl = rx;
        let dr = 1.0 - rx;
        let dt = ry;
        let db = 1.0 - ry;
        let m = dl.min(dr).min(dt).min(db);
        if (m - dl).abs() < 1e-5 {
            DockDropZone::Left
        } else if (m - dr).abs() < 1e-5 {
            DockDropZone::Right
        } else if (m - dt).abs() < 1e-5 {
            DockDropZone::Top
        } else {
            DockDropZone::Bottom
        }
    };
    let preview = match zone {
        DockDropZone::Center => rect.shrink(6.0),
        DockDropZone::Left => Rect::from_min_max(rect.min, Pos2::new(rect.left() + rect.width() * 0.45, rect.bottom())),
        DockDropZone::Right => Rect::from_min_max(Pos2::new(rect.right() - rect.width() * 0.45, rect.top()), rect.max),
        DockDropZone::Top => Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + rect.height() * 0.45)),
        DockDropZone::Bottom => Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - rect.height() * 0.45), rect.max),
    };
    (zone, preview)
}

fn default_split_companion(kind: EditorAreaKind) -> EditorAreaKind {
    match kind {
        EditorAreaKind::Outliner => EditorAreaKind::Properties,
        EditorAreaKind::Properties => EditorAreaKind::Constraints,
        EditorAreaKind::Constraints => EditorAreaKind::Outliner,
        EditorAreaKind::Timeline => EditorAreaKind::CurveEditor,
        EditorAreaKind::CurveEditor => EditorAreaKind::Timeline,
        _ => EditorAreaKind::Outliner,
    }
}

fn area_icon(kind: EditorAreaKind) -> SvgIcon {
    match kind {
        EditorAreaKind::Viewport => SvgIcon::Setup,
        EditorAreaKind::Outliner => SvgIcon::PanelTree,
        EditorAreaKind::Properties => SvgIcon::PanelProps,
        EditorAreaKind::Constraints => SvgIcon::Link,
        EditorAreaKind::Timeline => SvgIcon::PanelTimeline,
        EditorAreaKind::CurveEditor => SvgIcon::Curve,
        EditorAreaKind::Plugins => SvgIcon::Plugin,
    }
}

fn area_accent(kind: EditorAreaKind, pal: theme::LivePalette) -> Color32 {
    match kind {
        EditorAreaKind::Viewport => pal.accent_primary,
        EditorAreaKind::Outliner => pal.accent_primary,
        EditorAreaKind::Properties => pal.accent_warm,
        EditorAreaKind::Constraints => Color32::from_rgb(76, 232, 208),
        EditorAreaKind::Timeline => pal.accent_primary,
        EditorAreaKind::CurveEditor => Color32::from_rgb(184, 136, 252),
        EditorAreaKind::Plugins => Color32::from_rgb(184, 136, 252),
    }
}
