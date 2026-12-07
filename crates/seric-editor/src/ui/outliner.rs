// 右上专业分层大纲视图（矢量层级箭头、树枝连接点、自动锚定、骨骼与图像层级隐藏/显影）

use crate::app::{OutlinerDragItem, OutlinerTab, PropertyTab, SericApp};
use crate::config::keymap::ShortcutAction;
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets::{self, ROLE_IK_CHAIN, ROLE_IK_TGT, ROLE_PHYS};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Shape, Stroke, Vec2};
use seric_core::Attachment;
use std::collections::HashSet;

const ROW_H: f32 = 22.0;
const INDENT_STEP: f32 = 14.0;
const TREE_PAD_LEFT: f32 = 12.0;
const MAX_GUIDE_DEPTH: usize = 14;

// 大纲层级分组操作挂起指令（避免遍历行时直接变更骨架集合）
enum PendingGroupAction {
    ToggleFold(usize),
    Select(usize),
    ToggleHide(usize),
    KeyGroup(usize),
    AddSelection(usize),
    StartRename(usize),
    SetColor(usize, [u8; 3]),
    Delete(usize),
    AssignBone(usize, usize),
    AssignSlot(usize, usize),
    RemoveBone(usize),
    RemoveSlot(usize),
    CreateGroupWithBone(usize),
    CreateGroupWithSlot(usize),
    SelectBoneChain(usize),
    ReparentBone(usize, usize),
    RebindSlot(usize, usize),
    ReorderGroup(usize, usize),
}

#[derive(Clone, Copy)]
enum OutlinerRow {
    Group {
        group_idx: usize,
        has_kids: bool,
        is_collapsed: bool,
    },
    Bone {
        bone_idx: usize,
        depth: u16,
        has_kids: bool,
        is_collapsed: bool,
        is_last: bool,
        anc_mask: u64,
    },
    Slot {
        slot_idx: usize,
        bone_idx: usize,
        depth: u16,
        is_last: bool,
        anc_mask: u64,
    },
}

// 渲染大纲视图面板
pub fn show_outliner(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();

    // 顶部面板标题条（含一键全部显影提示胶囊）
    egui::Frame::new()
        .fill(pal.bg_subheader)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(egui::RichText::new(lang.text("大纲视图", "Outliner")).size(12.5));
                ui.label(
                    egui::RichText::new(format!(
                        "{} / {}",
                        app.document.skeleton.bones.len(),
                        app.document.skeleton.slots.len()
                    ))
                    .size(11.0)
                    .color(theme::palette().text_muted),
                );
                if app.has_any_hidden() {
                    let reveal_tip = app.config.keymap.tooltip(
                        lang.text("全部显影（恢复所有隐藏的骨骼与图像）", "Reveal All Hidden"),
                        ShortcutAction::UnhideAll,
                    );
                    let label = format!(
                        "{} ({})",
                        lang.text("显影", "Reveal"),
                        app.hidden_item_count()
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(label)
                                    .size(10.5)
                                    .color(Color32::from_rgb(255, 226, 178)),
                            )
                            .fill(Color32::from_rgb(92, 62, 28))
                            .stroke(Stroke::new(1.0_f32, theme::palette().accent_warm))
                            .corner_radius(CornerRadius::same(4))
                            .small(),
                        )
                        .on_hover_text(reveal_tip)
                        .clicked()
                    {
                        app.unhide_all();
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if svg_icons::svg_icon_btn(
                        ui,
                        SvgIcon::ImageAdd,
                        13.5,
                        Color32::from_rgb(132, 198, 148),
                        lang.text("导入本地 PNG 并挂接到当前骨骼", "Import PNG onto selected bone"),
                    )
                    .clicked()
                    {
                        app.import_png_dialog(ui.ctx());
                    }
                    if svg_icons::svg_icon_btn(
                        ui,
                        SvgIcon::Trash,
                        13.5,
                        theme::palette().text_muted,
                        lang.text("删除当前选中骨骼", "Delete selected bone"),
                    )
                    .clicked()
                    {
                        app.delete_selected_bone();
                    }
                    if svg_icons::svg_icon_btn(
                        ui,
                        SvgIcon::BoneAdd,
                        13.5,
                        theme::palette().accent_warm,
                        lang.text("在当前骨骼下新建子骨骼", "Add child bone"),
                    )
                    .clicked()
                    {
                        app.add_child_bone();
                    }
                });
            });
        });

    // 置顶动作快捷切换卡片（限制最大高度并折叠滑块姿态，确保下方骨骼与插槽树始终可见）
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let mut main_anims = Vec::new();
            let mut param_anims = Vec::new();
            for (i, anim) in app.document.skeleton.animations.iter().enumerate() {
                if anim.name.starts_with("Param/") {
                    param_anims.push(i);
                } else {
                    main_anims.push(i);
                }
            }
            ui.horizontal(|ui| {
                icons::icon_inline(ui, Icon::Play, 12.0, theme::palette().accent_warm);
                ui.strong(
                    egui::RichText::new(format!(
                        "{} ({})",
                        lang.text("动画切换", "Animations"),
                        main_anims.len()
                    ))
                    .size(12.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::flat_icon_button(
                        ui,
                        Icon::Plus,
                        12.0,
                        theme::palette().text_primary,
                        lang.text("新建动画片段", "New Animation"),
                    )
                    .clicked()
                    {
                        app.add_new_animation();
                    }
                });
            });
            ui.add_space(4.0);
            let mut switch_to: Option<usize> = None;
            let draw_anim_chips = |ui: &mut egui::Ui, indices: &[usize], strip_param: bool, switch_to: &mut Option<usize>| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for &i in indices {
                        let active = app.document.instance.current_animation == Some(i);
                        let raw_name = &app.document.skeleton.animations[i].name;
                        let name = if strip_param {
                            raw_name.strip_prefix("Param/").unwrap_or(raw_name)
                        } else {
                            raw_name.as_str()
                        };
                        let fill = if active { theme::palette().accent_primary } else { theme::palette().bg_input };
                        let text_col = if active { theme::text_on_fill(fill) } else { pal.text_primary };
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(name).size(11.5).color(text_col))
                                    .fill(fill)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if active { theme::palette().accent_primary } else { theme::palette().border_subtle },
                                    ))
                                    .corner_radius(CornerRadius::same(4))
                                    .small(),
                            )
                            .on_hover_text(format!("{:.2}s", app.document.skeleton.animations[i].duration))
                            .clicked()
                        {
                            *switch_to = Some(i);
                        }
                    }
                });
            };
            egui::ScrollArea::vertical()
                .id_salt("outliner_main_anims")
                .max_height(110.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    draw_anim_chips(ui, &main_anims, false, &mut switch_to);
                });
            if !param_anims.is_empty() {
                ui.add_space(2.0);
                let sub_title = format!(
                    "{} ({})",
                    lang.text("滑块姿态", "Slider Poses"),
                    param_anims.len()
                );
                egui::CollapsingHeader::new(
                    egui::RichText::new(sub_title).size(11.0).color(pal.text_muted),
                )
                .id_salt("outliner_param_anims")
                .default_open(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("outliner_param_anims_scroll")
                        .max_height(110.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            draw_anim_chips(ui, &param_anims, true, &mut switch_to);
                        });
                });
            }
            if let Some(i) = switch_to {
                app.switch_animation(i);
            }
        });

    // 同工程多骨架场景与绘制顺序分组折叠条（保持大纲紧凑）
    egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            let scene_title = format!(
                "{} ({})",
                lang.text("多骨架场景", "Scene Skeletons"),
                app.scene.secondary.len() + 1
            );
            egui::CollapsingHeader::new(egui::RichText::new(scene_title).size(11.5).strong())
                .id_salt("outliner_multi_skeleton")
                .default_open(!app.scene.secondary.is_empty())
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let dup_resp = ui.small_button(lang.text("+ 复制对照", "+ Duplicate"));
                        app.record_tutorial_target("btn_scene_dup", dup_resp.rect);
                        if dup_resp.clicked() {
                            app.duplicate_active_as_secondary();
                        }
                        if ui.small_button(lang.text("+ 导入骨架", "+ Import")).clicked() {
                            app.import_secondary_skeleton_dialog();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.colored_label(pal.accent_warm, "★");
                        ui.label(
                            egui::RichText::new(format!("{} {}", app.document.skeleton.name, lang.text("(编辑中)", "(Active)")))
                                .size(11.0)
                                .strong(),
                        );
                    });
                    let mut switch_sec: Option<usize> = None;
                    let mut remove_sec: Option<usize> = None;
                    for si in 0..app.scene.secondary.len() {
                        let sec_name = app.scene.secondary[si].document.skeleton.name.clone();
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut app.scene.secondary[si].visible, "");
                            if ui
                                .selectable_label(false, egui::RichText::new(&sec_name).size(11.0))
                                .on_hover_text(lang.text("点击切换为当前编辑骨架", "Click to edit this skeleton"))
                                .clicked()
                            {
                                switch_sec = Some(si);
                            }
                            ui.add(
                                egui::DragValue::new(&mut app.scene.secondary[si].offset.x)
                                    .speed(2.0)
                                    .prefix("X "),
                            );
                            ui.add(
                                egui::DragValue::new(&mut app.scene.secondary[si].offset.y)
                                    .speed(2.0)
                                    .prefix("Y "),
                            );
                            if icons::flat_icon_button(ui, Icon::Trash, 11.0, theme::AUTO_KEY_RED, lang.text("移出场景", "Remove"))
                                .clicked()
                            {
                                remove_sec = Some(si);
                            }
                        });
                    }
                    if let Some(si) = switch_sec {
                        app.switch_active_skeleton(Some(ui.ctx()), si);
                    } else if let Some(si) = remove_sec {
                        app.remove_secondary_skeleton(si);
                    }
                });
        });

    // 大纲双视图切换条：「层级树（支持拖拽改父子与分组）」 / 「绘制顺序（支持拖拽改图层前后）」
    egui::Frame::new()
        .fill(pal.bg_subheader)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let half_w = ((ui.available_width() - 4.0) * 0.5).max(76.0);
                let tabs = [
                    (
                        OutlinerTab::Hierarchy,
                        SvgIcon::PanelTree,
                        lang.text("层级树", "Hierarchy").to_string(),
                        lang.text("骨骼与插槽层级树（直接拖动重挂父子与归组）", "Bone/slot hierarchy tree (drag to reparent/group)"),
                    ),
                    (
                        OutlinerTab::DrawOrder,
                        SvgIcon::Layers,
                        format!("{} ({})", lang.text("绘制顺序", "Draw Order"), app.document.skeleton.slots.len()),
                        lang.text("可视化图层绘制顺序（前景→背景，拖动直接改前后遮挡并支持 K 帧）", "Visual slot draw order stack (drag to reorder & keyframe)"),
                    ),
                ];
                for (tab, icon, label, tip) in tabs {
                    let active = app.selection.outliner_tab == tab;
                    let fill = if active { pal.accent_primary } else { pal.bg_input };
                    let txt_col = if active { theme::text_on_fill(fill) } else { pal.text_primary };
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(half_w, 22.0), egui::Sense::click());
                    ui.painter().rect_filled(r, CornerRadius::same(4), fill);
                    ui.painter().rect_stroke(
                        r,
                        CornerRadius::same(4),
                        Stroke::new(1.0_f32, if active { pal.accent_primary } else { pal.border_subtle }),
                        egui::StrokeKind::Inside,
                    );
                    let g = ui.painter().layout_no_wrap(label, egui::FontId::proportional(11.5), txt_col);
                    let content_w = 13.0 + 4.0 + g.size().x;
                    let sx = (r.center().x - content_w * 0.5).max(r.left() + 6.0);
                    svg_icons::paint_svg(
                        ui.painter(),
                        Rect::from_center_size(Pos2::new(sx + 6.0, r.center().y), Vec2::splat(12.5)),
                        icon,
                        txt_col,
                    );
                    ui.painter().galley(
                        Pos2::new(sx + 16.0, r.center().y - g.size().y * 0.5),
                        g,
                        txt_col,
                    );
                    if resp.on_hover_text(tip).clicked() {
                        app.selection.outliner_tab = tab;
                        app.selection.outliner_drag = None;
                        app.selection.draw_order_drag_slot = None;
                    }
                }
            });
        });

    if app.selection.outliner_tab == OutlinerTab::DrawOrder {
        super::outliner_draw_order::show_draw_order_tab(app, ui);
        return;
    }

    let bone_count = app.document.skeleton.bones.len();

    // 单遍 O(bones + slots) 构建父子骨骼邻接表与插槽归属表
    let mut children_by_bone: Vec<Vec<usize>> = vec![Vec::new(); bone_count];
    let mut roots: Vec<usize> = Vec::new();
    for (bi, b) in app.document.skeleton.bones.iter().enumerate() {
        if let Some(p) = b.parent
            && p < bone_count
            && p != bi
        {
            children_by_bone[p].push(bi);
        } else {
            roots.push(bi);
        }
    }
    let mut slots_by_bone: Vec<Vec<usize>> = vec![Vec::new(); bone_count];
    for (si, s) in app.document.skeleton.slots.iter().enumerate() {
        if s.bone_index < bone_count {
            slots_by_bone[s.bone_index].push(si);
        }
    }
    let has_kids: Vec<bool> = (0..bone_count)
        .map(|i| !children_by_bone[i].is_empty() || !slots_by_bone[i].is_empty())
        .collect();

    // 搜索过滤与纯矢量折叠/展开/锚定定位栏
    egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let s_btn = Vec2::new(22.0, 20.0);
                    if svg_icons::svg_toggle_btn(
                        ui,
                        SvgIcon::FolderOpen,
                        s_btn,
                        13.0,
                        false,
                        theme::palette().accent_warm,
                        Color32::from_rgb(240, 196, 88),
                        lang.text(
                            "新建层级树分组（将当前选中骨骼/插槽归组，右键任意项可随时调整分组）",
                            "New Hierarchy Group from Selection (right-click items to organize)",
                        ),
                    )
                    .clicked()
                    {
                        app.create_hierarchy_group_from_selection();
                    }
                    if svg_icons::svg_toggle_btn(
                        ui,
                        SvgIcon::CollapseAll,
                        s_btn,
                        12.5,
                        false,
                        theme::palette().accent_primary,
                        theme::palette().text_muted,
                        lang.text("折叠所有父骨骼与分组", "Collapse All"),
                    )
                    .clicked()
                    {
                        for (i, &hk) in has_kids.iter().enumerate() {
                            if hk {
                                app.selection.collapsed_bones.insert(i);
                            }
                        }
                        for g in &mut app.document.skeleton.hierarchy_groups {
                            g.collapsed = true;
                        }
                    }
                    if svg_icons::svg_toggle_btn(
                        ui,
                        SvgIcon::ExpandAll,
                        s_btn,
                        12.5,
                        false,
                        theme::palette().accent_primary,
                        theme::palette().text_muted,
                        lang.text("展开全部骨骼树与分组", "Expand All"),
                    )
                    .clicked()
                    {
                        app.selection.collapsed_bones.clear();
                        for g in &mut app.document.skeleton.hierarchy_groups {
                            g.collapsed = false;
                        }
                    }
                    if svg_icons::svg_toggle_btn(
                        ui,
                        SvgIcon::Locate,
                        s_btn,
                        13.0,
                        false,
                        theme::palette().accent_primary,
                        theme::palette().accent_warm,
                        lang.text("锚定定位到当前选中骨骼或图像", "Anchor to Selected Item"),
                    )
                    .clicked()
                    {
                        app.request_outliner_anchor();
                    }
                    if !app.selection.outliner_search.is_empty()
                        && svg_icons::svg_icon_btn(ui, SvgIcon::Close, 11.5, theme::palette().text_muted, lang.text("清空搜索", "Clear Search")).clicked()
                    {
                        app.selection.outliner_search.clear();
                    }
                    let w = ui.available_width().max(72.0);
                    ui.add_sized(
                        [w, (20.0 * pal.button_scale).round()],
                        egui::TextEdit::singleline(&mut app.selection.outliner_search)
                            .hint_text(lang.text("搜索骨骼或插槽...", "Filter bones/slots...")),
                    );
                });
            });
        });

    let query = app.selection.outliner_search.trim().to_lowercase();
    let filtering = !query.is_empty();

    // 外部点击锚定时若目标骨骼或插槽位于折叠分组内，自动展开该分组以便精准定位
    if app.selection.outliner_scroll_to_selection && !filtering {
        let sel_b = app.selection.selected_bone;
        let sel_s = app.selection.selected_slot;
        for g in &mut app.document.skeleton.hierarchy_groups {
            if g.collapsed && (g.bones.contains(&sel_b) || sel_s.is_some_and(|si| g.slots.contains(&si))) {
                g.collapsed = false;
            }
        }
    }

    let rows = build_outliner_rows(
        app,
        &roots,
        &children_by_bone,
        &slots_by_bone,
        &has_kids,
        &query,
        filtering,
    );

    // 预建骨骼与插槽的归属分组表（供右键菜单快速判断“移出当前分组”）
    let mut bone_to_group: Vec<Option<usize>> = vec![None; bone_count];
    let mut slot_to_group: Vec<Option<usize>> = vec![None; app.document.skeleton.slots.len()];
    let group_labels: Vec<(usize, String, [u8; 3])> = app
        .document
        .skeleton
        .hierarchy_groups
        .iter()
        .enumerate()
        .map(|(gi, g)| {
            for &b in &g.bones {
                if b < bone_to_group.len() {
                    bone_to_group[b] = Some(gi);
                }
            }
            for &s in &g.slots {
                if s < slot_to_group.len() {
                    slot_to_group[s] = Some(gi);
                }
            }
            (gi, g.name.clone(), g.color)
        })
        .collect();

    // 单遍预建骨骼角色位标记与级联隐藏表
    let roles = shared_widgets::build_bone_roles(&app.document.skeleton);
    let eff_hidden_bones = app.effective_hidden_bones();

    // 自动锚定计算：当外部选中变化或点击定位按钮时平滑滚动到选中行
    let scroll_id = ui.make_persistent_id("outliner_scroll");
    let mut scroll_target_y: Option<f32> = None;
    if app.selection.outliner_scroll_to_selection {
        if let Some(target_row) = find_selected_row_index(app, &rows) {
            let view_h = ui.available_height().max(ROW_H * 3.0);
            let total_h = rows.len() as f32 * ROW_H;
            let row_top = target_row as f32 * ROW_H;
            let row_bot = row_top + ROW_H;
            let cur_y = egui::scroll_area::State::load(ui.ctx(), scroll_id)
                .map(|s| s.offset.y)
                .unwrap_or(0.0);
            if row_top < cur_y + ROW_H || row_bot > cur_y + view_h - ROW_H {
                let max_off = (total_h - view_h).max(0.0);
                scroll_target_y = Some((row_top - (view_h - ROW_H) * 0.42).clamp(0.0, max_off));
            }
        }
        app.selection.outliner_scroll_to_selection = false;
    }

    let additive = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl);
    let pointer_latest = ui.input(|i| i.pointer.latest_pos());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.selection.outliner_drag = None;
    }
    let active_drag = app.selection.outliner_drag;

    let mut pending_toggle_fold: Option<(usize, bool)> = None;
    let mut pending_select_bone: Option<(usize, bool)> = None;
    let mut pending_select_slot: Option<(usize, bool)> = None;
    let mut pending_toggle_bone_hide: Option<usize> = None;
    let mut pending_toggle_slot_hide: Option<usize> = None;
    let mut pending_group_action: Option<PendingGroupAction> = None;
    let mut pending_finish_rename = false;
    let mut group_name_edit: Option<(usize, String)> = None;
    let mut pending_start_drag: Option<OutlinerDragItem> = None;
    let mut hovered_drop: Option<(PendingGroupAction, String, Color32)> = None;
    let mut hovered_invalid_msg: Option<String> = None;

    // 拖拽期间顶部快速落点条：支持一键拖到根骨骼或移出当前分组
    if let Some(drag_item) = active_drag {
        egui::Frame::new()
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.accent_warm))
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    match drag_item {
                        OutlinerDragItem::Bone(bi) => {
                            if bi > 0 {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(108.0, 20.0), egui::Sense::hover());
                                let hov = pointer_latest.is_some_and(|p| r.contains(p));
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::same(4),
                                    if hov { pal.accent_warm } else { pal.bg_input },
                                );
                                ui.painter().text(
                                    r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    lang.text("⬆ 挂到根骨骼", "⬆ Attach to Root"),
                                    egui::FontId::proportional(10.5),
                                    if hov { Color32::from_rgb(16, 20, 28) } else { pal.accent_warm },
                                );
                                if hov {
                                    hovered_drop = Some((
                                        PendingGroupAction::ReparentBone(bi, 0),
                                        "挂到根骨骼下".to_string(),
                                        pal.accent_warm,
                                    ));
                                }
                            }
                            if bone_to_group.get(bi).copied().flatten().is_some() {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(82.0, 20.0), egui::Sense::hover());
                                let hov = pointer_latest.is_some_and(|p| r.contains(p));
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::same(4),
                                    if hov { pal.accent_primary } else { pal.bg_input },
                                );
                                ui.painter().text(
                                    r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    lang.text("⏏ 移出分组", "⏏ Ungroup"),
                                    egui::FontId::proportional(10.5),
                                    if hov { Color32::WHITE } else { pal.text_primary },
                                );
                                if hov {
                                    hovered_drop = Some((
                                        PendingGroupAction::RemoveBone(bi),
                                        "移出分组".to_string(),
                                        pal.accent_primary,
                                    ));
                                }
                            }
                        }
                        OutlinerDragItem::Slot(si) => {
                            if slot_to_group.get(si).copied().flatten().is_some() {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(136.0, 20.0), egui::Sense::hover());
                                let hov = pointer_latest.is_some_and(|p| r.contains(p));
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::same(4),
                                    if hov { pal.accent_primary } else { pal.bg_input },
                                );
                                ui.painter().text(
                                    r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    lang.text("⏏ 移出分组（归属骨下）", "⏏ Ungroup Slot"),
                                    egui::FontId::proportional(10.5),
                                    if hov { Color32::WHITE } else { pal.text_primary },
                                );
                                if hov {
                                    hovered_drop = Some((
                                        PendingGroupAction::RemoveSlot(si),
                                        "移出分组".to_string(),
                                        pal.accent_primary,
                                    ));
                                }
                            } else {
                                ui.label(
                                    egui::RichText::new(lang.text("拖到任意骨骼重绑 / 拖到分组归类", "Drop on bone to rebind / group to organize"))
                                        .size(10.5)
                                        .color(pal.accent_warm),
                                );
                            }
                        }
                        OutlinerDragItem::Group(_) => {
                            ui.label(
                                egui::RichText::new(lang.text("拖到其他分组文件夹调整排序", "Drop onto another group to reorder"))
                                    .size(10.5)
                                    .color(pal.accent_warm),
                            );
                        }
                    }
                });
            });
    }

    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("outliner_scroll")
        .auto_shrink([false, false]);
    if let Some(y) = scroll_target_y {
        scroll = scroll.vertical_scroll_offset(y);
    }

    // 虚拟滚动列表：整块连续画布三通道绘制（背景 → 无断缝连续树线/箭头 → 交互元素），彻底消除行间拼接感
    ui.spacing_mut().item_spacing.y = 0.0;
    scroll.show_rows(ui, ROW_H, rows.len(), |ui, row_range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let visible_count = row_range.len();
        if visible_count == 0 {
            return;
        }
        let avail_w = ui.available_width().max(180.0);
        let (block_rect, _) = ui.allocate_exact_size(
            Vec2::new(avail_w, visible_count as f32 * ROW_H),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(block_rect);
        let pointer_pos = if active_drag.is_some() {
            pointer_latest
        } else {
            ui.input(|i| i.pointer.hover_pos())
        };

        // 通道 1：严丝合缝的整行背景、悬停高亮与拖拽落点实时边框提示
        for (k, row_num) in row_range.clone().enumerate() {
            let y0 = block_rect.top() + k as f32 * ROW_H;
            let row_rect = Rect::from_min_max(
                Pos2::new(block_rect.left(), y0),
                Pos2::new(block_rect.right(), y0 + ROW_H),
            );
            let is_hovered = pointer_pos.is_some_and(|p| row_rect.contains(p));
            let row_bg = match rows[row_num] {
                OutlinerRow::Group { group_idx, .. } => {
                    let gcol = app
                        .document
                        .skeleton
                        .hierarchy_groups
                        .get(group_idx)
                        .map(|g| g.color)
                        .unwrap_or([96, 178, 236]);
                    if is_hovered {
                        pal.bg_input_hover
                    } else {
                        Color32::from_rgba_unmultiplied(
                            ((pal.bg_subheader.r() as u16 * 5 + gcol[0] as u16) / 6) as u8,
                            ((pal.bg_subheader.g() as u16 * 5 + gcol[1] as u16) / 6) as u8,
                            ((pal.bg_subheader.b() as u16 * 5 + gcol[2] as u16) / 6) as u8,
                            255,
                        )
                    }
                }
                OutlinerRow::Bone { bone_idx, .. } => {
                    if app.selection.selected_bone == bone_idx {
                        pal.accent_primary
                    } else if app.selection.selected_bones.contains(&bone_idx) {
                        Color32::from_rgb(56, 84, 122)
                    } else if is_hovered {
                        pal.bg_input_hover
                    } else if row_num % 2 == 1 {
                        pal.bg_subheader
                    } else {
                        pal.bg_panel
                    }
                }
                OutlinerRow::Slot { slot_idx, .. } => {
                    if app.selection.selected_slot == Some(slot_idx) {
                        Color32::from_rgb(48, 86, 126)
                    } else if app.selection.selected_slots.contains(&slot_idx) {
                        Color32::from_rgb(46, 72, 102)
                    } else if is_hovered {
                        pal.bg_input_hover
                    } else if row_num % 2 == 1 {
                        pal.bg_subheader
                    } else {
                        pal.bg_panel
                    }
                }
            };
            painter.rect_filled(row_rect, 0.0, row_bg);

            // 若当前处于层级树拖拽中且光标悬停该行，计算合法性并绘制落点指示边框
            if let Some(drag_item) = active_drag
                && is_hovered
            {
                match (drag_item, rows[row_num]) {
                    (OutlinerDragItem::Bone(src_b), OutlinerRow::Bone { bone_idx: dst_b, .. }) => {
                        if src_b == 0 {
                            let msg = "根骨骼不能改父级（可拖入分组）".to_string();
                            painter.rect_stroke(row_rect.shrink(1.0), 2.0, Stroke::new(1.5_f32, theme::AUTO_KEY_RED), egui::StrokeKind::Inside);
                            hovered_invalid_msg = Some(msg);
                        } else if src_b == dst_b || app.is_bone_descendant_of(dst_b, src_b) {
                            let msg = "不可拖入自身或子骨骼".to_string();
                            painter.rect_stroke(row_rect.shrink(1.0), 2.0, Stroke::new(1.5_f32, theme::AUTO_KEY_RED), egui::StrokeKind::Inside);
                            hovered_invalid_msg = Some(msg);
                        } else {
                            let dst_name = &app.document.skeleton.bones[dst_b].name;
                            painter.rect_stroke(row_rect.shrink(1.0), 2.0, Stroke::new(1.8_f32, pal.accent_warm), egui::StrokeKind::Inside);
                            hovered_drop = Some((
                                PendingGroupAction::ReparentBone(src_b, dst_b),
                                format!("设为 '{dst_name}' 子骨骼"),
                                pal.accent_warm,
                            ));
                        }
                    }
                    (OutlinerDragItem::Bone(src_b), OutlinerRow::Group { group_idx: dst_g, .. }) => {
                        if let Some(g) = app.document.skeleton.hierarchy_groups.get(dst_g) {
                            let c = Color32::from_rgb(g.color[0], g.color[1], g.color[2]);
                            painter.rect_stroke(row_rect.shrink(1.0), 2.0, Stroke::new(1.8_f32, c), egui::StrokeKind::Inside);
                            hovered_drop = Some((
                                PendingGroupAction::AssignBone(src_b, dst_g),
                                format!("移入分组 '{}'", g.name),
                                c,
                            ));
                        }
                    }
                    (OutlinerDragItem::Slot(src_s), OutlinerRow::Bone { bone_idx: dst_b, .. }) => {
                        let dst_name = &app.document.skeleton.bones[dst_b].name;
                        let col = Color32::from_rgb(76, 224, 198);
                        painter.rect_stroke(row_rect.shrink(1.0), 2.0, Stroke::new(1.8_f32, col), egui::StrokeKind::Inside);
                        hovered_drop = Some((
                            PendingGroupAction::RebindSlot(src_s, dst_b),
                            format!("重绑到骨骼 '{dst_name}'"),
                            col,
                        ));
                    }
                    (OutlinerDragItem::Slot(src_s), OutlinerRow::Group { group_idx: dst_g, .. }) => {
                        if let Some(g) = app.document.skeleton.hierarchy_groups.get(dst_g) {
                            let c = Color32::from_rgb(g.color[0], g.color[1], g.color[2]);
                            painter.rect_stroke(row_rect.shrink(1.0), 2.0, Stroke::new(1.8_f32, c), egui::StrokeKind::Inside);
                            hovered_drop = Some((
                                PendingGroupAction::AssignSlot(src_s, dst_g),
                                format!("移入分组 '{}'", g.name),
                                c,
                            ));
                        }
                    }
                    (OutlinerDragItem::Group(src_g), OutlinerRow::Group { group_idx: dst_g, .. })
                        if src_g != dst_g =>
                    {
                        let line_y = if src_g > dst_g { row_rect.top() + 1.0 } else { row_rect.bottom() - 1.0 };
                        painter.line_segment(
                            [Pos2::new(row_rect.left() + 4.0, line_y), Pos2::new(row_rect.right() - 4.0, line_y)],
                            Stroke::new(2.2_f32, pal.accent_warm),
                        );
                        hovered_drop = Some((
                            PendingGroupAction::ReorderGroup(src_g, dst_g),
                            "调整分组顺序".to_string(),
                            pal.accent_warm,
                        ));
                    }
                    _ => {}
                }
            }
        }

        // 通道 2：合并连续竖向主干线、横向分支线、连接点与流向小箭头（全块一次贯通绘制，零断缝）
        draw_continuous_tree_lines(&painter, block_rect, &rows, row_range.clone(), filtering, app);

        // 通道 3：每行的折叠箭头、图标、名称、状态徽标与隐藏眼睛按钮
        for (k, row_num) in row_range.enumerate() {
            let y0 = block_rect.top() + k as f32 * ROW_H;
            let y1 = y0 + ROW_H;
            let cy = (y0 + y1) * 0.5;
            let row_rect = Rect::from_min_max(
                Pos2::new(block_rect.left(), y0),
                Pos2::new(block_rect.right(), y1),
            );

            match rows[row_num] {
                OutlinerRow::Group {
                    group_idx,
                    has_kids,
                    is_collapsed,
                } => {
                    let Some(group) = app.document.skeleton.hierarchy_groups.get(group_idx) else {
                        continue;
                    };
                    let gcol = Color32::from_rgb(group.color[0], group.color[1], group.color[2]);
                    let is_hidden = app.is_hierarchy_group_hidden(group_idx);
                    let x_col = tree_col_x(block_rect.left(), 0);

                    // 左侧分组色带标记
                    painter.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(row_rect.left(), y0 + 1.0),
                            Pos2::new(row_rect.left() + 3.0, y1 - 1.0),
                        ),
                        0.0,
                        gcol,
                    );

                    // 折叠/展开箭头
                    if has_kids {
                        let arrow_hit = Rect::from_center_size(Pos2::new(x_col, cy), Vec2::new(14.0, ROW_H));
                        let aresp = ui.interact(
                            arrow_hit,
                            ui.id().with(("ol_g_fold", group_idx)),
                            egui::Sense::click(),
                        );
                        if aresp.hovered() {
                            painter.rect_filled(
                                Rect::from_center_size(Pos2::new(x_col, cy), Vec2::splat(15.0)),
                                CornerRadius::same(3),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                            );
                        }
                        icons::paint_icon(
                            &painter,
                            Rect::from_center_size(Pos2::new(x_col, cy), Vec2::splat(9.0)),
                            if is_collapsed { Icon::ChevronRight } else { Icon::ChevronDown },
                            gcol,
                        );
                        if aresp.clicked() {
                            pending_group_action = Some(PendingGroupAction::ToggleFold(group_idx));
                        }
                    }

                    // 右侧整组眼睛显隐按钮
                    let eye_rect = Rect::from_min_max(
                        Pos2::new(row_rect.right() - 22.0, y0 + 2.0),
                        Pos2::new(row_rect.right() - 4.0, y1 - 2.0),
                    );
                    let eye_resp = ui.interact(
                        eye_rect,
                        ui.id().with(("ol_g_eye", group_idx)),
                        egui::Sense::click(),
                    );
                    if eye_resp.hovered() {
                        painter.rect_filled(
                            eye_rect,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                        );
                    }
                    icons::paint_icon(
                        &painter,
                        Rect::from_center_size(eye_rect.center(), Vec2::splat(12.0)),
                        if is_hidden { Icon::EyeClosed } else { Icon::EyeOpen },
                        if is_hidden { theme::palette().accent_warm } else { gcol },
                    );
                    if eye_resp
                        .on_hover_text(lang.text("一键显示/隐藏整组骨骼与插槽", "Toggle group visibility"))
                        .clicked()
                    {
                        pending_group_action = Some(PendingGroupAction::ToggleHide(group_idx));
                    }

                    // 右侧整组一键 K 帧按钮
                    let key_rect = Rect::from_min_max(
                        Pos2::new(eye_rect.left() - 20.0, y0 + 2.0),
                        Pos2::new(eye_rect.left() - 2.0, y1 - 2.0),
                    );
                    let key_resp = ui.interact(
                        key_rect,
                        ui.id().with(("ol_g_key", group_idx)),
                        egui::Sense::click(),
                    );
                    if key_resp.hovered() {
                        painter.rect_filled(
                            key_rect,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(255, 210, 96, 36),
                        );
                    }
                    svg_icons::paint_svg(
                        &painter,
                        Rect::from_center_size(key_rect.center(), Vec2::splat(11.5)),
                        SvgIcon::KeyAdd,
                        if key_resp.hovered() {
                            Color32::from_rgb(255, 224, 108)
                        } else {
                            theme::palette().accent_warm
                        },
                    );
                    if key_resp
                        .on_hover_text(lang.text(
                            "一键为整组骨骼姿态与网格 FFD 写入当前时间点关键帧",
                            "Key all bones & mesh FFD in this group at playhead",
                        ))
                        .clicked()
                    {
                        pending_group_action = Some(PendingGroupAction::KeyGroup(group_idx));
                    }

                    // 成员计数徽标
                    let mut right_x = key_rect.left() - 4.0;
                    let count_str = match (group.bones.len(), group.slots.len()) {
                        (b, 0) => format!("{b}骨"),
                        (0, s) => format!("{s}槽"),
                        (b, s) => format!("{b}骨·{s}槽"),
                    };
                    let cg = painter.layout_no_wrap(
                        count_str,
                        egui::FontId::proportional(10.0),
                        theme::palette().text_muted,
                    );
                    let cgx = right_x - cg.size().x;
                    painter.galley(Pos2::new(cgx, cy - cg.size().y * 0.5), cg, theme::palette().text_muted);
                    right_x = cgx - 5.0;

                    let icon_left = x_col + 8.0;
                    svg_icons::paint_svg(
                        &painter,
                        Rect::from_center_size(Pos2::new(icon_left + 6.5, cy), Vec2::splat(13.0)),
                        SvgIcon::FolderOpen,
                        gcol,
                    );

                    let label_left = icon_left + 16.0;
                    if app.selection.renaming_hierarchy_group == Some(group_idx) {
                        let edit_rect = Rect::from_min_max(
                            Pos2::new(label_left, y0 + 1.5),
                            Pos2::new(right_x.max(label_left + 48.0), y1 - 1.5),
                        );
                        let mut draft = group.name.clone();
                        let te = ui.put(
                            edit_rect,
                            egui::TextEdit::singleline(&mut draft)
                                .font(egui::FontId::proportional(11.5))
                                .margin(Vec2::new(4.0, 1.0)),
                        );
                        if !te.has_focus() {
                            te.request_focus();
                        }
                        if te.changed() {
                            group_name_edit = Some((group_idx, draft));
                        }
                        if te.lost_focus()
                            || ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
                        {
                            pending_finish_rename = true;
                        }
                    } else {
                        let body_rect = Rect::from_min_max(
                            Pos2::new(icon_left - 2.0, y0),
                            Pos2::new(key_rect.left() - 2.0, y1),
                        );
                        let body_resp = ui.interact(
                            body_rect,
                            ui.id().with(("ol_g_row", group_idx)),
                            egui::Sense::click_and_drag(),
                        );
                        if body_resp.drag_started_by(egui::PointerButton::Primary) {
                            pending_start_drag = Some(OutlinerDragItem::Group(group_idx));
                        } else if body_resp.double_clicked() {
                            pending_group_action = Some(PendingGroupAction::StartRename(group_idx));
                        } else if body_resp.clicked() {
                            pending_group_action = Some(PendingGroupAction::Select(group_idx));
                        }
                        body_resp.context_menu(|ui| {
                            ui.set_min_width(168.0);
                            if ui.button(lang.text("选中整组骨骼 / 插槽", "Select All Members")).clicked() {
                                pending_group_action = Some(PendingGroupAction::Select(group_idx));
                                ui.close_menu();
                            }
                            if ui.button(lang.text("将当前选区加入此分组", "Add Current Selection")).clicked() {
                                pending_group_action = Some(PendingGroupAction::AddSelection(group_idx));
                                ui.close_menu();
                            }
                            if ui.button(lang.text("◆ 一键为整组写入关键帧", "Key Whole Group")).clicked() {
                                pending_group_action = Some(PendingGroupAction::KeyGroup(group_idx));
                                ui.close_menu();
                            }
                            if ui.button(lang.text("重命名分组", "Rename Group")).clicked() {
                                pending_group_action = Some(PendingGroupAction::StartRename(group_idx));
                                ui.close_menu();
                            }
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(lang.text("色标", "Color")).size(11.0));
                                for col in crate::app::group_ops::HIERARCHY_GROUP_PALETTE {
                                    let c32 = Color32::from_rgb(col[0], col[1], col[2]);
                                    let (cr, resp) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::click());
                                    ui.painter().circle_filled(cr.center(), 5.5, c32);
                                    if resp.clicked() {
                                        pending_group_action = Some(PendingGroupAction::SetColor(group_idx, col));
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.separator();
                            if ui
                                .button(
                                    egui::RichText::new(lang.text("解散分组（保留成员）", "Ungroup (Keep Items)"))
                                        .color(theme::AUTO_KEY_RED),
                                )
                                .clicked()
                            {
                                pending_group_action = Some(PendingGroupAction::Delete(group_idx));
                                ui.close_menu();
                            }
                        });

                        if right_x > label_left + 4.0 {
                            let clip = Rect::from_min_max(
                                Pos2::new(label_left, y0),
                                Pos2::new(right_x, y1),
                            );
                            let p_clip = ui.painter_at(clip);
                            let g = p_clip.layout_no_wrap(
                                group.name.clone(),
                                egui::FontId::proportional(12.0),
                                if is_hidden { Color32::from_rgb(122, 128, 142) } else { Color32::WHITE },
                            );
                            p_clip.galley(
                                Pos2::new(label_left, cy - g.size().y * 0.5),
                                g,
                                Color32::WHITE,
                            );
                        }
                    }
                }
                OutlinerRow::Bone {
                    bone_idx,
                    depth,
                    has_kids,
                    is_collapsed,
                    ..
                } => {
                    let is_primary = app.selection.selected_bone == bone_idx;
                    let is_multi = !is_primary && app.selection.selected_bones.contains(&bone_idx);
                    let is_direct_hidden = app.selection.hidden_bones.contains(&bone_idx);
                    let is_eff_hidden = eff_hidden_bones.get(bone_idx).copied().unwrap_or(false);
                    let role = roles[bone_idx];
                    let is_ik_tgt = (role & ROLE_IK_TGT) != 0;
                    let is_ik_chain = (role & ROLE_IK_CHAIN) != 0;
                    let is_phys = (role & ROLE_PHYS) != 0;
                    let is_dirty = app.document.dirty_bones.contains_key(&bone_idx);
                    let bone_name = &app.document.skeleton.bones[bone_idx].name;

                    let self_col = (depth as usize).min(MAX_GUIDE_DEPTH - 1);
                    let x_col = tree_col_x(block_rect.left(), self_col);

                    // 父骨骼展开/折叠矢量箭头（严格居中在主干列正上方，向下直接引出子主干）
                    if has_kids && !filtering {
                        let arrow_hit = Rect::from_center_size(Pos2::new(x_col, cy), Vec2::new(14.0, ROW_H));
                        let aresp = ui.interact(
                            arrow_hit,
                            ui.id().with(("ol_fold", row_num)),
                            egui::Sense::click(),
                        );
                        if aresp.hovered() {
                            let hover_bg = Rect::from_center_size(Pos2::new(x_col, cy), Vec2::splat(15.0));
                            painter.rect_filled(
                                hover_bg,
                                CornerRadius::same(3),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                            );
                        }
                        let arrow_col = if is_primary || is_multi {
                            Color32::WHITE
                        } else if aresp.hovered() {
                            theme::palette().accent_warm
                        } else {
                            Color32::from_rgb(176, 188, 210)
                        };
                        let arrow_rect = Rect::from_center_size(Pos2::new(x_col, cy), Vec2::splat(9.0));
                        icons::paint_icon(
                            &painter,
                            arrow_rect,
                            if is_collapsed {
                                Icon::ChevronRight
                            } else {
                                Icon::ChevronDown
                            },
                            arrow_col,
                        );
                        if aresp.clicked() {
                            pending_toggle_fold = Some((bone_idx, is_collapsed));
                        }
                    }

                    // 右侧眼睛按钮
                    let eye_rect = Rect::from_min_max(
                        Pos2::new(row_rect.right() - 22.0, y0 + 2.0),
                        Pos2::new(row_rect.right() - 4.0, y1 - 2.0),
                    );
                    let eye_resp = ui.interact(
                        eye_rect,
                        ui.id().with(("ol_b_eye", row_num)),
                        egui::Sense::click(),
                    );
                    if eye_resp.hovered() {
                        painter.rect_filled(
                            eye_rect,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                        );
                    }
                    let eye_icon = if is_eff_hidden {
                        Icon::EyeClosed
                    } else {
                        Icon::EyeOpen
                    };
                    let eye_col = if is_direct_hidden {
                        theme::palette().accent_warm
                    } else if is_eff_hidden {
                        Color32::from_rgb(94, 100, 114)
                    } else if is_primary || is_multi {
                        Color32::from_rgba_unmultiplied(235, 242, 255, 220)
                    } else {
                        Color32::from_rgba_unmultiplied(150, 160, 178, 180)
                    };
                    let eye_tip = if is_direct_hidden {
                        lang.text("点击显影该骨骼及子层级（Alt+H 全部显影）", "Reveal bone subtree (Alt+H)")
                    } else if is_eff_hidden {
                        lang.text("父级骨骼已隐藏；点击恢复父级显示", "Hidden by parent; click to reveal")
                    } else {
                        lang.text("隐藏该骨骼及其全部子骨骼与图像 (H)", "Hide bone & subtree (H)")
                    };
                    icons::paint_icon(
                        &painter,
                        Rect::from_center_size(eye_rect.center(), Vec2::splat(12.0)),
                        eye_icon,
                        eye_col,
                    );
                    if eye_resp.on_hover_text(eye_tip).clicked() {
                        pending_toggle_bone_hide = Some(bone_idx);
                    }

                    // 右侧状态徽标（自右向左排版并记录文字裁切右界）
                    let mut right_x = eye_rect.left() - 3.0;
                    if is_dirty {
                        painter.circle_filled(Pos2::new(right_x - 4.0, cy), 3.0, theme::AUTO_KEY_RED);
                        right_x -= 11.0;
                    }
                    if is_phys {
                        let g = painter.layout_no_wrap(
                            lang.text("物", "Physics Badge").to_string(),
                            egui::FontId::proportional(10.0),
                            Color32::from_rgb(132, 188, 255),
                        );
                        let gx = right_x - g.size().x;
                        painter.galley(Pos2::new(gx, cy - g.size().y * 0.5), g, Color32::from_rgb(132, 188, 255));
                        right_x = gx - 4.0;
                    }
                    if is_ik_tgt || is_ik_chain {
                        let (txt, col) = if is_ik_tgt {
                            (lang.text("IK目", "IKT"), Color32::from_rgb(76, 236, 206))
                        } else {
                            ("IK", Color32::from_rgb(88, 204, 188))
                        };
                        let g = painter.layout_no_wrap(txt.to_string(), egui::FontId::proportional(10.0), col);
                        let gx = right_x - g.size().x;
                        painter.galley(Pos2::new(gx, cy - g.size().y * 0.5), g, col);
                        right_x = gx - 4.0;
                    } else if let Some(ctrl) = &app.document.skeleton.bones[bone_idx].control
                        && ctrl.shape != seric_core::BoneControlShape::Bone
                    {
                        let col = ctrl
                            .color
                            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                            .unwrap_or_else(|| theme::palette().accent_warm);
                        let g = painter.layout_no_wrap(
                            lang.text("控", "CTL").to_string(),
                            egui::FontId::proportional(10.0),
                            col,
                        );
                        let gx = right_x - g.size().x;
                        painter.galley(Pos2::new(gx, cy - g.size().y * 0.5), g, col);
                        right_x = gx - 4.0;
                    }

                    // 整行内容点击区（图标 + 名称）
                    let icon_left = x_col + 8.0;
                    let body_rect = Rect::from_min_max(
                        Pos2::new(icon_left - 2.0, y0),
                        Pos2::new(eye_rect.left() - 2.0, y1),
                    );
                    let body_resp = ui.interact(
                        body_rect,
                        ui.id().with(("ol_b_row", row_num)),
                        egui::Sense::click_and_drag(),
                    );
                    if body_resp.drag_started_by(egui::PointerButton::Primary) {
                        pending_start_drag = Some(OutlinerDragItem::Bone(bone_idx));
                    } else if body_resp.double_clicked() && has_kids && !filtering {
                        pending_toggle_fold = Some((bone_idx, is_collapsed));
                    } else if body_resp.clicked() {
                        pending_select_bone = Some((bone_idx, additive));
                    }
                    body_resp.context_menu(|ui| {
                        ui.set_min_width(164.0);
                        if ui.button(lang.text("选中整条子链", "Select Bone Subtree")).clicked() {
                            pending_group_action = Some(PendingGroupAction::SelectBoneChain(bone_idx));
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(lang.text("+ 新建分组并加入", "+ New Group with Bone")).clicked() {
                            pending_group_action = Some(PendingGroupAction::CreateGroupWithBone(bone_idx));
                            ui.close_menu();
                        }
                        if !group_labels.is_empty() {
                            ui.menu_button(lang.text("加入已有分组", "Add to Group"), |ui| {
                                for (gi, gname, gcol) in &group_labels {
                                    let txt = egui::RichText::new(format!("● {gname}"))
                                        .color(Color32::from_rgb(gcol[0], gcol[1], gcol[2]));
                                    if ui.button(txt).clicked() {
                                        pending_group_action = Some(PendingGroupAction::AssignBone(bone_idx, *gi));
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                        if bone_to_group.get(bone_idx).copied().flatten().is_some()
                            && ui.button(lang.text("移出当前分组", "Remove from Group")).clicked()
                        {
                            pending_group_action = Some(PendingGroupAction::RemoveBone(bone_idx));
                            ui.close_menu();
                        }
                    });

                    let ctrl_opt = app.document.skeleton.bones[bone_idx].control.as_ref();
                    let is_ctrl_shape =
                        ctrl_opt.is_some_and(|c| c.shape != seric_core::BoneControlShape::Bone);
                    let bone_col = if is_eff_hidden && !is_primary {
                        Color32::from_rgb(92, 98, 112)
                    } else if is_primary {
                        theme::palette().accent_warm
                    } else if is_multi {
                        Color32::from_rgb(245, 206, 98)
                    } else if let Some([r, g, b]) = ctrl_opt.and_then(|c| c.color) {
                        Color32::from_rgb(r, g, b)
                    } else if is_ik_tgt || is_ik_chain {
                        Color32::from_rgb(76, 224, 198)
                    } else if is_phys {
                        Color32::from_rgb(132, 182, 255)
                    } else {
                        theme::palette().text_muted
                    };
                    if is_ctrl_shape {
                        svg_icons::paint_svg(
                            &painter,
                            Rect::from_center_size(Pos2::new(icon_left + 6.5, cy), Vec2::splat(13.0)),
                            SvgIcon::Crosshair,
                            bone_col,
                        );
                    } else {
                        icons::paint_icon(
                            &painter,
                            Rect::from_center_size(Pos2::new(icon_left + 6.5, cy), Vec2::splat(13.0)),
                            Icon::Bone,
                            bone_col,
                        );
                    }

                    let name_col = if is_eff_hidden && !is_primary && !is_multi {
                        Color32::from_rgb(104, 110, 124)
                    } else if is_primary || is_multi {
                        Color32::WHITE
                    } else {
                        theme::palette().text_primary
                    };
                    let label_left = icon_left + 16.0;
                    if right_x > label_left + 4.0 {
                        let clip = Rect::from_min_max(
                            Pos2::new(label_left, y0),
                            Pos2::new(right_x, y1),
                        );
                        let p_clip = ui.painter_at(clip);
                        let g = p_clip.layout_no_wrap(
                            bone_name.clone(),
                            egui::FontId::proportional(12.0),
                            name_col,
                        );
                        p_clip.galley(Pos2::new(label_left, cy - g.size().y * 0.5), g, name_col);
                    }
                }
                OutlinerRow::Slot {
                    slot_idx,
                    bone_idx,
                    depth,
                    ..
                } => {
                    let slot = &app.document.skeleton.slots[slot_idx];
                    let is_primary_slot = app.selection.selected_slot == Some(slot_idx);
                    let is_multi_slot = !is_primary_slot && app.selection.selected_slots.contains(&slot_idx);
                    let slot_sel = is_primary_slot || is_multi_slot;
                    let is_direct_hidden =
                        app.selection.hidden_slots.contains(&slot_idx) || !slot.visible;
                    let is_bone_hidden = eff_hidden_bones.get(bone_idx).copied().unwrap_or(false);
                    let visible = !is_direct_hidden && !is_bone_hidden;
                    let (att_icon, att_col, att_badge) = match slot.attachment.as_ref() {
                        Some(Attachment::Mesh(m)) if m.parent_mesh.is_some() => (
                            Icon::Mesh,
                            Color32::from_rgb(76, 224, 212),
                            Some((lang.text("链接", "LNK"), Color32::from_rgb(76, 224, 212))),
                        ),
                        Some(Attachment::Mesh(_)) => (Icon::Mesh, theme::palette().accent_warm, None),
                        Some(Attachment::Clipping(c)) => (
                            Icon::SlotQuad,
                            Color32::from_rgb(186, 126, 232),
                            c.inverted.then_some((lang.text("反裁", "INV"), Color32::from_rgb(245, 96, 178))),
                        ),
                        Some(Attachment::BoundingBox(_)) => (
                            Icon::SlotQuad,
                            Color32::from_rgb(78, 216, 122),
                            Some((lang.text("碰撞", "BOX"), Color32::from_rgb(78, 216, 122))),
                        ),
                        Some(Attachment::Point(_)) => (
                            Icon::Keyframe,
                            Color32::from_rgb(246, 200, 72),
                            Some((lang.text("挂点", "PT"), Color32::from_rgb(246, 200, 72))),
                        ),
                        Some(Attachment::Path(_)) => (Icon::Curve, theme::palette().accent_primary, None),
                        Some(Attachment::Region(r)) if r.texture_id > 0 => {
                            (Icon::SlotImage, Color32::from_rgb(122, 196, 146), None)
                        }
                        _ => (Icon::SlotQuad, theme::palette().text_muted, None),
                    };

                    let self_col = (depth as usize).min(MAX_GUIDE_DEPTH - 1);
                    let x_col = tree_col_x(block_rect.left(), self_col);

                    let eye_rect = Rect::from_min_max(
                        Pos2::new(row_rect.right() - 22.0, y0 + 2.0),
                        Pos2::new(row_rect.right() - 4.0, y1 - 2.0),
                    );
                    let eye_resp = ui.interact(
                        eye_rect,
                        ui.id().with(("ol_s_eye", row_num)),
                        egui::Sense::click(),
                    );
                    if eye_resp.hovered() {
                        painter.rect_filled(
                            eye_rect,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                        );
                    }
                    let eye = if visible { Icon::EyeOpen } else { Icon::EyeClosed };
                    let eye_col = if is_direct_hidden {
                        theme::palette().accent_warm
                    } else if is_bone_hidden {
                        Color32::from_rgb(90, 96, 110)
                    } else {
                        theme::palette().text_muted
                    };
                    let tip = if visible {
                        lang.text("隐藏该图像插槽 (H)", "Hide slot image (H)")
                    } else {
                        lang.text("显影该图像插槽（Alt+H 全部显影）", "Reveal slot image (Alt+H)")
                    };
                    icons::paint_icon(
                        &painter,
                        Rect::from_center_size(eye_rect.center(), Vec2::splat(12.0)),
                        eye,
                        eye_col,
                    );
                    if eye_resp.on_hover_text(tip).clicked() {
                        pending_toggle_slot_hide = Some(slot_idx);
                    }

                    let icon_left = x_col + 8.0;
                    let body_rect = Rect::from_min_max(
                        Pos2::new(icon_left - 2.0, y0),
                        Pos2::new(eye_rect.left() - 2.0, y1),
                    );
                    let slot_resp = ui.interact(
                        body_rect,
                        ui.id().with(("ol_s_row", row_num)),
                        egui::Sense::click_and_drag(),
                    );
                    if slot_resp.drag_started_by(egui::PointerButton::Primary) {
                        pending_start_drag = Some(OutlinerDragItem::Slot(slot_idx));
                    } else if slot_resp.clicked() {
                        pending_select_slot = Some((slot_idx, additive));
                    }
                    slot_resp.context_menu(|ui| {
                        ui.set_min_width(164.0);
                        if ui.button(lang.text("+ 新建分组并加入", "+ New Group with Slot")).clicked() {
                            pending_group_action = Some(PendingGroupAction::CreateGroupWithSlot(slot_idx));
                            ui.close_menu();
                        }
                        if !group_labels.is_empty() {
                            ui.menu_button(lang.text("加入已有分组", "Add to Group"), |ui| {
                                for (gi, gname, gcol) in &group_labels {
                                    let txt = egui::RichText::new(format!("● {gname}"))
                                        .color(Color32::from_rgb(gcol[0], gcol[1], gcol[2]));
                                    if ui.button(txt).clicked() {
                                        pending_group_action = Some(PendingGroupAction::AssignSlot(slot_idx, *gi));
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                        if slot_to_group.get(slot_idx).copied().flatten().is_some()
                            && ui.button(lang.text("移出当前分组", "Remove from Group")).clicked()
                        {
                            pending_group_action = Some(PendingGroupAction::RemoveSlot(slot_idx));
                            ui.close_menu();
                        }
                    });

                    let icon_tint = if visible {
                        att_col
                    } else {
                        Color32::from_rgb(86, 92, 106)
                    };
                    icons::paint_icon(
                        &painter,
                        Rect::from_center_size(Pos2::new(icon_left + 6.0, cy), Vec2::splat(12.0)),
                        att_icon,
                        icon_tint,
                    );

                    let text_col = if !visible && !slot_sel {
                        Color32::from_rgb(100, 106, 120)
                    } else if slot_sel {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(198, 206, 218)
                    };
                    let label_left = icon_left + 15.0;
                    let mut right_x = eye_rect.left() - 3.0;
                    if let Some((b_txt, b_col)) = att_badge {
                        let g = painter.layout_no_wrap(b_txt.to_string(), egui::FontId::proportional(9.5), b_col);
                        let gx = right_x - g.size().x;
                        painter.galley(Pos2::new(gx, cy - g.size().y * 0.5), g, b_col);
                        right_x = gx - 4.0;
                    }
                    if right_x > label_left + 4.0 {
                        let clip = Rect::from_min_max(
                            Pos2::new(label_left, y0),
                            Pos2::new(right_x, y1),
                        );
                        let p_clip = ui.painter_at(clip);
                        let g = p_clip.layout_no_wrap(
                            slot.name.clone(),
                            egui::FontId::proportional(11.5),
                            text_col,
                        );
                        p_clip.galley(Pos2::new(label_left, cy - g.size().y * 0.5), g, text_col);
                    }
                }
            }
        }
    });

    // 拖拽期间渲染光标跟随悬浮标牌，并在松开鼠标时执行落点重挂/归组
    if let Some(drag_item) = active_drag {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(p) = pointer_latest {
            let src_label = match drag_item {
                OutlinerDragItem::Bone(bi) => app
                    .document
                    .skeleton
                    .bones
                    .get(bi)
                    .map(|b| format!("🦴 {}", b.name))
                    .unwrap_or_default(),
                OutlinerDragItem::Slot(si) => app
                    .document
                    .skeleton
                    .slots
                    .get(si)
                    .map(|s| format!("🖼 {}", s.name))
                    .unwrap_or_default(),
                OutlinerDragItem::Group(gi) => app
                    .document
                    .skeleton
                    .hierarchy_groups
                    .get(gi)
                    .map(|g| format!("📁 {}", g.name))
                    .unwrap_or_default(),
            };
            let (text, border_col) = if let Some((_, hint, col)) = &hovered_drop {
                (format!("{src_label}  →  {hint}"), *col)
            } else if let Some(err) = &hovered_invalid_msg {
                (format!("{src_label}  ✕  {err}"), theme::AUTO_KEY_RED)
            } else {
                (src_label, pal.accent_warm)
            };
            let lp = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("outliner_drag_ghost"),
            ));
            let g = lp.layout_no_wrap(text, egui::FontId::proportional(11.5), Color32::WHITE);
            let pill = Rect::from_min_size(Pos2::new(p.x + 14.0, p.y - 12.0), Vec2::new(g.size().x + 14.0, 22.0));
            lp.rect_filled(pill, CornerRadius::same(5), Color32::from_rgba_unmultiplied(20, 24, 34, 240));
            lp.rect_stroke(pill, CornerRadius::same(5), Stroke::new(1.2_f32, border_col), egui::StrokeKind::Inside);
            lp.galley(Pos2::new(pill.left() + 7.0, pill.center().y - g.size().y * 0.5), g, Color32::WHITE);
        }
        if !primary_down {
            if let Some((act, _, _)) = hovered_drop {
                pending_group_action = Some(act);
            }
            app.selection.outliner_drag = None;
        }
    } else if let Some(start_item) = pending_start_drag {
        app.selection.outliner_drag = Some(start_item);
    }

    if let Some((bone_idx, was_collapsed)) = pending_toggle_fold {
        if was_collapsed {
            app.selection.collapsed_bones.remove(&bone_idx);
        } else {
            app.selection.collapsed_bones.insert(bone_idx);
        }
    }
    if let Some((bone_idx, is_add)) = pending_select_bone {
        if is_add {
            app.toggle_bone_selection(bone_idx);
        } else {
            app.select_single_bone(bone_idx);
        }
        // 大纲内主动点击不强跳滚动条；蒙皮模式下留在插槽蒙皮面板不切走
        app.selection.outliner_scroll_to_selection = false;
        if app.work_mode() != crate::app::WorkMode::WeightPaint {
            app.panels.prop_tab = PropertyTab::Bone;
        }
    }
    if let Some((slot_idx, is_add)) = pending_select_slot {
        if is_add {
            app.toggle_slot_selection(slot_idx, false);
        } else {
            app.select_single_slot(slot_idx, false);
        }
    }
    if let Some(bone_idx) = pending_toggle_bone_hide {
        app.toggle_bone_hidden(bone_idx);
    }
    if let Some(slot_idx) = pending_toggle_slot_hide {
        app.toggle_slot_hidden(slot_idx);
    }
    if let Some((gi, new_name)) = group_name_edit
        && gi < app.document.skeleton.hierarchy_groups.len()
    {
        app.document.history.begin_drag(&app.document.skeleton);
        app.document.skeleton.hierarchy_groups[gi].name = new_name;
    }
    if pending_finish_rename {
        if let Some(gi) = app.selection.renaming_hierarchy_group.take()
            && let Some(g) = app.document.skeleton.hierarchy_groups.get_mut(gi)
            && g.name.trim().is_empty()
        {
            g.name = format!("分组_{}", gi + 1);
        }
        app.document.history.end_drag(true);
    }
    if let Some(act) = pending_group_action {
        match act {
            PendingGroupAction::ToggleFold(gi) => {
                if let Some(g) = app.document.skeleton.hierarchy_groups.get_mut(gi) {
                    g.collapsed = !g.collapsed;
                }
            }
            PendingGroupAction::Select(gi) => app.select_hierarchy_group(gi),
            PendingGroupAction::ToggleHide(gi) => app.toggle_hierarchy_group_hidden(gi),
            PendingGroupAction::KeyGroup(gi) => app.key_hierarchy_group(gi),
            PendingGroupAction::AddSelection(gi) => app.add_selection_to_hierarchy_group(gi),
            PendingGroupAction::StartRename(gi) => {
                app.selection.renaming_hierarchy_group = Some(gi);
            }
            PendingGroupAction::SetColor(gi, col) => app.set_hierarchy_group_color(gi, col),
            PendingGroupAction::Delete(gi) => app.delete_hierarchy_group(gi),
            PendingGroupAction::AssignBone(bi, gi) => app.assign_bone_to_hierarchy_group(bi, gi),
            PendingGroupAction::AssignSlot(si, gi) => app.assign_slot_to_hierarchy_group(si, gi),
            PendingGroupAction::RemoveBone(bi) => app.remove_bone_from_hierarchy_groups(bi),
            PendingGroupAction::RemoveSlot(si) => app.remove_slot_from_hierarchy_groups(si),
            PendingGroupAction::CreateGroupWithBone(bi) => {
                app.select_single_bone(bi);
                app.panels.prop_tab = PropertyTab::Bone;
                app.create_hierarchy_group_from_selection();
            }
            PendingGroupAction::CreateGroupWithSlot(si) => {
                app.select_single_slot(si, false);
                app.panels.prop_tab = PropertyTab::Slot;
                app.create_hierarchy_group_from_selection();
            }
            PendingGroupAction::SelectBoneChain(bi) => app.select_bone_chain(bi),
            PendingGroupAction::ReparentBone(src_b, dst_b) => {
                if app.reparent_bone(src_b, Some(dst_b)) {
                    // 若源骨此前归属其他分组，同步调整归属并展开目标骨，确保立即嵌套在目标骨下方可见
                    let dst_g = bone_to_group.get(dst_b).copied().flatten();
                    let src_g = bone_to_group.get(src_b).copied().flatten();
                    if src_g != dst_g {
                        for g in &mut app.document.skeleton.hierarchy_groups {
                            g.bones.retain(|&b| b != src_b);
                        }
                    }
                    app.selection.collapsed_bones.remove(&dst_b);
                }
            }
            PendingGroupAction::RebindSlot(src_s, dst_b) => {
                app.rebind_slot_to_bone(src_s, dst_b);
                let dst_g = bone_to_group.get(dst_b).copied().flatten();
                let src_g = slot_to_group.get(src_s).copied().flatten();
                if src_g != dst_g {
                    for g in &mut app.document.skeleton.hierarchy_groups {
                        g.slots.retain(|&s| s != src_s);
                    }
                }
                app.selection.collapsed_bones.remove(&dst_b);
            }
            PendingGroupAction::ReorderGroup(src_g, dst_g) => {
                app.reorder_hierarchy_group(src_g, dst_g);
            }
        }
    }
}

// 按严格 DFS 前序构建大纲行列表（含层级树分组文件夹，确保每个骨骼与插槽严格仅出现一次）
fn build_outliner_rows(
    app: &SericApp,
    roots: &[usize],
    children_by_bone: &[Vec<usize>],
    slots_by_bone: &[Vec<usize>],
    has_kids: &[bool],
    query: &str,
    filtering: bool,
) -> Vec<OutlinerRow> {
    let bone_count = app.document.skeleton.bones.len();
    let slot_count = app.document.skeleton.slots.len();
    let mut rows = Vec::with_capacity(
        bone_count + slot_count + app.document.skeleton.hierarchy_groups.len(),
    );

    // 搜索过滤模式保持扁平全量检索，保证任何分组内的节点都能秒搜
    if filtering {
        let mut stack: Vec<usize> = roots.iter().rev().copied().collect();
        while let Some(bone_idx) = stack.pop() {
            let bone_slots = &slots_by_bone[bone_idx];
            let child_bones = &children_by_bone[bone_idx];
            let bone_matches = app.document.skeleton.bones[bone_idx]
                .name
                .to_lowercase()
                .contains(query);
            let mut matched_slots: Vec<usize> = Vec::new();
            for &si in bone_slots {
                if app.document.skeleton.slots[si].name.to_lowercase().contains(query) {
                    matched_slots.push(si);
                }
            }
            if bone_matches || !matched_slots.is_empty() {
                rows.push(OutlinerRow::Bone {
                    bone_idx,
                    depth: 0,
                    has_kids: has_kids[bone_idx],
                    is_collapsed: false,
                    is_last: true,
                    anc_mask: 0,
                });
                let total_ms = matched_slots.len();
                for (mi, si) in matched_slots.into_iter().enumerate() {
                    rows.push(OutlinerRow::Slot {
                        slot_idx: si,
                        bone_idx,
                        depth: 1,
                        is_last: mi + 1 == total_ms,
                        anc_mask: 0,
                    });
                }
            }
            for &cb in child_bones.iter().rev() {
                stack.push(cb);
            }
        }
        return rows;
    }

    // 预建归属分组表：确保每个骨骼与插槽仅归属最后一个声明它的有效分组
    let mut bone_group: Vec<Option<usize>> = vec![None; bone_count];
    let mut slot_group: Vec<Option<usize>> = vec![None; slot_count];
    for (gi, g) in app.document.skeleton.hierarchy_groups.iter().enumerate() {
        for &b in &g.bones {
            if b < bone_count {
                bone_group[b] = Some(gi);
            }
        }
        for &s in &g.slots {
            if s < slot_count {
                slot_group[s] = Some(gi);
            }
        }
    }

    // 局部 DFS 辅助：在 scope_group 范围内展开一棵骨骼子树，跳过明确归属其他分组的节点
    let push_bone_subtree = |rows: &mut Vec<OutlinerRow>,
                             entry_bones: &[usize],
                             base_depth: u16,
                             base_anc_mask: u64,
                             has_trailing_siblings: bool,
                             scope_group: Option<usize>,
                             emitted_slots: &mut HashSet<usize>| {
        let mut stack: Vec<(usize, u16, bool, u64)> = Vec::with_capacity(64);
        let total = entry_bones.len();
        for (i, &b) in entry_bones.iter().enumerate().rev() {
            let is_last = !has_trailing_siblings && (i + 1 == total);
            stack.push((b, base_depth, is_last, base_anc_mask));
        }
        while let Some((bone_idx, depth, is_last, anc_mask)) = stack.pop() {
            let vis_slots: Vec<usize> = slots_by_bone[bone_idx]
                .iter()
                .copied()
                .filter(|&si| match slot_group[si] {
                    None => true,
                    Some(sg) => scope_group == Some(sg),
                })
                .collect();
            let vis_children: Vec<usize> = children_by_bone[bone_idx]
                .iter()
                .copied()
                .filter(|&cb| match bone_group[cb] {
                    None => true,
                    Some(bg) => scope_group == Some(bg),
                })
                .collect();
            let node_has_kids = !vis_slots.is_empty() || !vis_children.is_empty();
            let is_collapsed = app.selection.collapsed_bones.contains(&bone_idx);
            let child_anc_mask = if depth == 0 {
                0
            } else {
                let bit_idx = (depth - 1) as usize;
                if !is_last && bit_idx < 64 {
                    anc_mask | (1u64 << bit_idx)
                } else {
                    anc_mask
                }
            };
            rows.push(OutlinerRow::Bone {
                bone_idx,
                depth,
                has_kids: node_has_kids,
                is_collapsed,
                is_last,
                anc_mask,
            });
            for &si in &vis_slots {
                emitted_slots.insert(si);
            }
            if !is_collapsed {
                let child_depth = depth.saturating_add(1);
                let has_child_bones = !vis_children.is_empty();
                let slen = vis_slots.len();
                for (si_pos, &si) in vis_slots.iter().enumerate() {
                    rows.push(OutlinerRow::Slot {
                        slot_idx: si,
                        bone_idx,
                        depth: child_depth,
                        is_last: !has_child_bones && (si_pos + 1 == slen),
                        anc_mask: child_anc_mask,
                    });
                }
                let clen = vis_children.len();
                for (ci, &cb) in vis_children.iter().enumerate().rev() {
                    stack.push((cb, child_depth, ci + 1 == clen, child_anc_mask));
                }
            }
        }
    };

    // 1. 优先渲染所有层级树分组文件夹及其内部骨骼/插槽树
    let mut dummy_slots = HashSet::new();
    for (gi, g) in app.document.skeleton.hierarchy_groups.iter().enumerate() {
        let entry_bones: Vec<usize> = g
            .bones
            .iter()
            .copied()
            .filter(|&b| {
                b < bone_count
                    && bone_group[b] == Some(gi)
                    && app.document.skeleton.bones[b]
                        .parent
                        .and_then(|p| bone_group.get(p).copied().flatten())
                        != Some(gi)
            })
            .collect();
        let group_slots: Vec<usize> = g
            .slots
            .iter()
            .copied()
            .filter(|&s| s < slot_count && slot_group[s] == Some(gi))
            .collect();
        let g_has_kids = !entry_bones.is_empty() || !group_slots.is_empty();
        rows.push(OutlinerRow::Group {
            group_idx: gi,
            has_kids: g_has_kids,
            is_collapsed: g.collapsed,
        });
        if !g.collapsed && g_has_kids {
            let mut emitted_in_group = HashSet::new();
            // 先预判哪些插槽不挂在组内骨骼下，作为组内直属插槽展示
            let mut group_bone_set: HashSet<usize> = HashSet::new();
            let mut bfs = entry_bones.clone();
            while let Some(b) = bfs.pop() {
                if group_bone_set.insert(b) {
                    for &cb in &children_by_bone[b] {
                        if bone_group[cb].is_none() || bone_group[cb] == Some(gi) {
                            bfs.push(cb);
                        }
                    }
                }
            }
            let direct_slots: Vec<usize> = group_slots
                .iter()
                .copied()
                .filter(|&si| !group_bone_set.contains(&app.document.skeleton.slots[si].bone_index))
                .collect();
            let has_direct_slots = !direct_slots.is_empty();
            push_bone_subtree(
                &mut rows,
                &entry_bones,
                1,
                0,
                has_direct_slots,
                Some(gi),
                &mut emitted_in_group,
            );
            let dlen = direct_slots.len();
            for (di, si) in direct_slots.into_iter().enumerate() {
                if !emitted_in_group.contains(&si) {
                    rows.push(OutlinerRow::Slot {
                        slot_idx: si,
                        bone_idx: app.document.skeleton.slots[si].bone_index,
                        depth: 1,
                        is_last: di + 1 == dlen,
                        anc_mask: 0,
                    });
                }
            }
        }
    }

    // 2. 渲染未归入分组的剩余骨架树
    let ungrouped_roots: Vec<usize> = roots
        .iter()
        .copied()
        .filter(|&r| bone_group[r].is_none())
        .collect();
    push_bone_subtree(&mut rows, &ungrouped_roots, 0, 0, false, None, &mut dummy_slots);
    rows
}

// 查找当前选中插槽或骨骼在大纲行表中的索引位置
fn find_selected_row_index(app: &SericApp, rows: &[OutlinerRow]) -> Option<usize> {
    if app.panels.prop_tab == PropertyTab::Slot
        && let Some(si) = app.selection.selected_slot
        && let Some(pos) = rows
            .iter()
            .position(|r| matches!(r, OutlinerRow::Slot { slot_idx, .. } if *slot_idx == si))
    {
        return Some(pos);
    }
    rows.iter()
        .position(|r| matches!(r, OutlinerRow::Bone { bone_idx, .. } if *bone_idx == app.selection.selected_bone))
}

#[inline]
fn tree_col_x(left: f32, col: usize) -> f32 {
    (left + TREE_PAD_LEFT + col as f32 * INDENT_STEP).floor() + 0.5
}

fn row_depth(row: OutlinerRow) -> usize {
    match row {
        OutlinerRow::Group { .. } => 0,
        OutlinerRow::Bone { depth, .. } | OutlinerRow::Slot { depth, .. } => depth as usize,
    }
}

// 整块贯通绘制连续竖向主干、无缝横向支线、连接圆点与流向箭头（同列垂直段合并为单条无断缝直线）
fn draw_continuous_tree_lines(
    painter: &egui::Painter,
    block_rect: Rect,
    rows: &[OutlinerRow],
    row_range: std::ops::Range<usize>,
    filtering: bool,
    app: &SericApp,
) {
    let trunk_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 142, 168, 138));

    // 1. 按列合并所有连续垂直区间，每条主干仅提交一条完整线段，彻底消除行间拼接缝
    for d in 0..MAX_GUIDE_DEPTH {
        let x = tree_col_x(block_rect.left(), d);
        let mut span: Option<(f32, f32)> = None;

        for (k, row_num) in row_range.clone().enumerate() {
            let y0 = block_rect.top() + k as f32 * ROW_H;
            let y1 = y0 + ROW_H;
            let cy = (y0 + ROW_H * 0.5).floor() + 0.5;
            let row = rows[row_num];
            let depth = row_depth(row);

            let seg: Option<(f32, f32)> = match row {
                OutlinerRow::Group {
                    has_kids,
                    is_collapsed,
                    ..
                } => {
                    let next_is_child = rows.get(row_num + 1).is_some_and(|nr| row_depth(*nr) > 0);
                    if !filtering && has_kids && !is_collapsed && d == 0 && next_is_child {
                        Some((cy + 2.0, y1))
                    } else {
                        None
                    }
                }
                OutlinerRow::Bone {
                    has_kids,
                    is_collapsed,
                    is_last,
                    anc_mask,
                    ..
                } => {
                    let self_col = depth.min(MAX_GUIDE_DEPTH - 1);
                    let next_is_child = rows
                        .get(row_num + 1)
                        .is_some_and(|nr| row_depth(*nr) > depth);
                    if !filtering && has_kids && !is_collapsed && self_col == d && next_is_child {
                        // 从父骨骼折叠箭头底尖无缝垂下主干（极深嵌套复用同列时保留上段衔接）
                        let start_y = if depth > 0 && (depth - 1).min(MAX_GUIDE_DEPTH - 1) == d {
                            y0
                        } else {
                            cy + 2.0
                        };
                        Some((start_y, y1))
                    } else if depth > 0 && (depth - 1).min(MAX_GUIDE_DEPTH - 1) == d {
                        Some((y0, if is_last { cy } else { y1 }))
                    } else if depth > d + 1 && d < 64 && (anc_mask & (1u64 << d)) != 0 {
                        Some((y0, y1))
                    } else {
                        None
                    }
                }
                OutlinerRow::Slot {
                    is_last, anc_mask, ..
                } => {
                    if depth > 0 && (depth - 1).min(MAX_GUIDE_DEPTH - 1) == d {
                        Some((y0, if is_last { cy } else { y1 }))
                    } else if depth > d + 1 && d < 64 && (anc_mask & (1u64 << d)) != 0 {
                        Some((y0, y1))
                    } else {
                        None
                    }
                }
            };

            match (span, seg) {
                (Some((s0, s1)), Some((a, b))) if (a - s1).abs() <= 0.6 => {
                    span = Some((s0, b));
                }
                (Some((s0, s1)), Some((a, b))) => {
                    painter.line_segment([Pos2::new(x, s0), Pos2::new(x, s1)], trunk_stroke);
                    span = Some((a, b));
                }
                (None, Some((a, b))) => {
                    span = Some((a, b));
                }
                (Some((s0, s1)), None) => {
                    painter.line_segment([Pos2::new(x, s0), Pos2::new(x, s1)], trunk_stroke);
                    span = None;
                }
                (None, None) => {}
            }
        }
        if let Some((s0, s1)) = span {
            painter.line_segment([Pos2::new(x, s0), Pos2::new(x, s1)], trunk_stroke);
        }
    }

    // 2. 绘制无缝横向支线、主干拐点连接圆点与末端连续流向小箭头
    for (k, row_num) in row_range.enumerate() {
        let row = rows[row_num];
        let depth = row_depth(row);
        if depth == 0 {
            continue;
        }
        let y0 = block_rect.top() + k as f32 * ROW_H;
        let cy = (y0 + ROW_H * 0.5).floor() + 0.5;
        let parent_col = (depth - 1).min(MAX_GUIDE_DEPTH - 1);
        let self_col = depth.min(MAX_GUIDE_DEPTH - 1);
        let x_trunk = tree_col_x(block_rect.left(), parent_col);
        let x_self = tree_col_x(block_rect.left(), self_col);

        let (is_selected, has_fold_arrow, is_slot) = match row {
            OutlinerRow::Group { .. } => (false, false, false),
            OutlinerRow::Bone {
                bone_idx, has_kids, ..
            } => (
                app.selection.selected_bone == bone_idx || app.selection.selected_bones.contains(&bone_idx),
                has_kids && !filtering,
                false,
            ),
            OutlinerRow::Slot { slot_idx, .. } => (
                app.selection.selected_slot == Some(slot_idx) || app.selection.selected_slots.contains(&slot_idx),
                false,
                true,
            ),
        };

        let branch_col = if is_selected {
            Color32::from_rgba_unmultiplied(240, 246, 255, 225)
        } else if is_slot {
            Color32::from_rgba_unmultiplied(120, 178, 172, 165)
        } else {
            Color32::from_rgba_unmultiplied(138, 154, 184, 165)
        };
        let branch_stroke = Stroke::new(1.0_f32, branch_col);

        if has_fold_arrow {
            // 横线无缝插入子骨骼折叠箭头本体，展开/折叠态均零缝隙
            let x_end = (x_self - 1.0).max(x_trunk);
            if x_end > x_trunk + 0.5 {
                painter.line_segment([Pos2::new(x_trunk, cy), Pos2::new(x_end, cy)], branch_stroke);
            }
        } else {
            // 叶子骨骼与图像插槽：横线无缝引出流向小箭头指向节点图标
            let tip_x = x_self + 4.5;
            let base_x = (tip_x - 4.2).max(x_trunk);
            if base_x > x_trunk {
                painter.line_segment([Pos2::new(x_trunk, cy), Pos2::new(base_x, cy)], branch_stroke);
            }
            let head_pts = vec![
                Pos2::new(tip_x, cy),
                Pos2::new(base_x, cy - 2.6),
                Pos2::new(base_x, cy + 2.6),
            ];
            painter.add(Shape::convex_polygon(head_pts, branch_col, Stroke::NONE));
        }

        // 主干与支线交汇处唯一连接点（紧致清爽，无重影双点）
        let dot_col = if is_selected {
            theme::palette().accent_warm
        } else if is_slot {
            Color32::from_rgb(108, 198, 178)
        } else {
            Color32::from_rgb(144, 168, 206)
        };
        painter.circle_filled(Pos2::new(x_trunk, cy), 1.65, dot_col);
    }
}
