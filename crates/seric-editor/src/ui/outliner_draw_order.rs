// 大纲「绘制顺序」视图：可视化图层栈（前景→背景）、直接拖拽重排、上下微调、置顶置底与绘制顺序分组

use crate::app::{EditorMode, SericApp};
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};
use seric_core::Attachment;

const DO_ROW_H: f32 = 24.0;

// 渲染大纲面板的「绘制顺序」标签页（装配永久图层顺序 + 动画绘制顺序关键帧 + 拖拽重排）
pub(crate) fn show_draw_order_tab(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let is_anim = app.view.mode == EditorMode::Animate;

    // 顶部模式说明与关键帧操作栏
    egui::Frame::new()
        .fill(pal.bg_panel)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(6, 5))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (mode_txt, mode_col) = if is_anim {
                        (
                            lang.text("动画绘制顺序（拖行改当前帧前后）", "Animate Draw Order (Drag to reorder frame)"),
                            pal.accent_primary,
                        )
                    } else {
                        (
                            lang.text("装配默认顺序（拖行改永久前后）", "Setup Draw Order (Drag to reorder base)"),
                            pal.accent_warm,
                        )
                    };
                    ui.label(egui::RichText::new(mode_txt).size(10.5).strong().color(mode_col));
                });

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if is_anim {
                        let key_do_resp = svg_icons::svg_chip_btn(
                            ui,
                            SvgIcon::KeyAdd,
                            pal.accent_warm,
                            lang.text("记录绘制顺序", "Record Draw Order"),
                            false,
                            pal.accent_warm,
                            lang.text("将当前图层绘制顺序写入时间轴关键帧", "Insert draw order keyframe at playhead"),
                        );
                        app.record_tutorial_target("btn_key_draw_order", key_do_resp.rect);
                        if key_do_resp.clicked() {
                            app.key_current_draw_order();
                        }
                        if svg_icons::svg_chip_btn(
                            ui,
                            SvgIcon::Reset,
                            pal.text_muted,
                            lang.text("重置默认", "Reset"),
                            false,
                            pal.accent_primary,
                            lang.text("恢复当前帧为装配默认绘制顺序", "Reset frame draw order to setup order"),
                        )
                        .clicked()
                        {
                            app.reset_draw_order_to_setup();
                        }
                    }
                    if svg_icons::svg_chip_btn(
                        ui,
                        SvgIcon::FolderOpen,
                        Color32::from_rgb(138, 198, 255),
                        lang.text("+ 选槽建顺序组", "+ Order Group"),
                        false,
                        pal.accent_primary,
                        lang.text("将当前选中插槽新建为绘制顺序分组，便于整组置前/置后", "Create draw order group from selected slots"),
                    )
                    .clicked()
                    {
                        app.create_draw_order_group_from_selection();
                    }
                });

                // 共享搜索框
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let w = (ui.available_width()
                        - if app.selection.outliner_search.is_empty() { 0.0 } else { 20.0 })
                    .max(72.0);
                    ui.add_sized(
                        [w, (20.0 * pal.button_scale).round()],
                        egui::TextEdit::singleline(&mut app.selection.outliner_search)
                            .hint_text(lang.text("搜索图层插槽...", "Filter draw order slots...")),
                    );
                    if !app.selection.outliner_search.is_empty()
                        && svg_icons::svg_icon_btn(
                            ui,
                            SvgIcon::Close,
                            11.5,
                            pal.text_muted,
                            lang.text("清空搜索", "Clear Search"),
                        )
                        .clicked()
                    {
                        app.selection.outliner_search.clear();
                    }
                });
            });
        });

    // 绘制顺序分组折叠抽屉（有分组时默认展开，方便整组前移/后移）
    if !app.document.skeleton.draw_order_groups.is_empty() {
        egui::Frame::new()
            .fill(pal.bg_subpanel)
            .stroke(Stroke::new(1.0_f32, pal.border_dark))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                let do_title = format!(
                    "{} ({})",
                    lang.text("绘制顺序分组", "Draw Order Groups"),
                    app.document.skeleton.draw_order_groups.len()
                );
                egui::CollapsingHeader::new(egui::RichText::new(do_title).size(11.0).strong())
                    .id_salt("outliner_draw_order_groups")
                    .default_open(true)
                    .show(ui, |ui| {
                        let mut move_grp: Option<(usize, bool)> = None;
                        let mut del_grp: Option<usize> = None;
                        let g_len = app.document.skeleton.draw_order_groups.len();
                        for gi in 0..g_len {
                            let count = app.document.skeleton.draw_order_groups[gi].slots.len();
                            ui.horizontal(|ui| {
                                let mut g_name = app.document.skeleton.draw_order_groups[gi].name.clone();
                                let name_resp = ui.add_sized([92.0, 18.0], egui::TextEdit::singleline(&mut g_name));
                                shared_widgets::record_text_edit_undo(&name_resp, &mut app.document.history, &app.document.skeleton);
                                if name_resp.changed() {
                                    app.document.skeleton.draw_order_groups[gi].name = g_name;
                                }
                                ui.label(
                                    egui::RichText::new(format!("{count}槽"))
                                        .size(10.0)
                                        .color(pal.text_muted),
                                );
                                if icons::flat_icon_button(
                                    ui,
                                    Icon::ArrowUp,
                                    11.0,
                                    pal.text_primary,
                                    lang.text("整组置前", "Bring Forward"),
                                )
                                .clicked()
                                {
                                    move_grp = Some((gi, true));
                                }
                                if icons::flat_icon_button(
                                    ui,
                                    Icon::ArrowDown,
                                    11.0,
                                    pal.text_primary,
                                    lang.text("整组置后", "Send Backward"),
                                )
                                .clicked()
                                {
                                    move_grp = Some((gi, false));
                                }
                                if icons::flat_icon_button(
                                    ui,
                                    Icon::Trash,
                                    10.5,
                                    theme::AUTO_KEY_RED,
                                    lang.text("删除分组", "Delete Group"),
                                )
                                .clicked()
                                {
                                    del_grp = Some(gi);
                                }
                            });
                        }
                        if let Some((gi, front)) = move_grp {
                            app.move_draw_order_group(gi, front);
                        } else if let Some(gi) = del_grp {
                            app.push_history_snapshot();
                            app.document.skeleton.draw_order_groups.remove(gi);
                        }
                    });
            });
    }

    // 构建从前景(顶层=0)到背景(底层=n-1)的可视顺序表
    let raw_order = app.current_draw_order_vec();
    let total_slots = raw_order.len();
    let visual_all: Vec<usize> = raw_order.into_iter().rev().collect();
    let query = app.selection.outliner_search.trim().to_lowercase();
    let filtering = !query.is_empty();
    let visible_rows: Vec<(usize, usize)> = visual_all
        .iter()
        .enumerate()
        .filter_map(|(rank, &si)| {
            let slot = app.document.skeleton.slots.get(si)?;
            if filtering {
                let bname = app
                    .document
                    .skeleton
                    .bones
                    .get(slot.bone_index)
                    .map(|b| b.name.as_str())
                    .unwrap_or("");
                if !slot.name.to_lowercase().contains(&query)
                    && !bname.to_lowercase().contains(&query)
                {
                    return None;
                }
            }
            Some((rank, si))
        })
        .collect();

    if visible_rows.is_empty() {
        ui.add_space(16.0);
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new(lang.text("当前没有可排序的插槽图层", "No slots to order"))
                    .size(11.5)
                    .color(pal.text_muted),
            );
        });
        return;
    }

    // 顶部图例提示：上方=前景遮挡下方
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(lang.text("▲ 顶层前景（后绘覆盖下方）", "▲ Front / Top (Drawn Last)"))
                .size(10.0)
                .color(pal.text_muted),
        );
    });

    let eff_hidden_bones = app.effective_hidden_bones();
    let additive = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl);
    let pointer_pos = ui.input(|i| i.pointer.latest_pos());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.selection.draw_order_drag_slot = None;
    }

    let mut pending_select_slot: Option<(usize, bool)> = None;
    let mut pending_toggle_hide: Option<usize> = None;
    let mut pending_step: Option<(usize, bool)> = None;
    let mut pending_extreme: Option<(usize, bool)> = None;
    let mut pending_slot_ctx: Option<(usize, super::context_menus::SlotContextAction)> = None;
    let mut pending_start_drag: Option<usize> = None;
    let mut hovered_drop_rank: Option<usize> = None;

    let active_drag_slot = app.selection.draw_order_drag_slot;

    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .id_salt("outliner_draw_order_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, DO_ROW_H, visible_rows.len(), |ui, row_range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let visible_count = row_range.len();
            if visible_count == 0 {
                return;
            }
            let avail_w = ui.available_width().max(180.0);
            let (block_rect, _) = ui.allocate_exact_size(
                Vec2::new(avail_w, visible_count as f32 * DO_ROW_H),
                egui::Sense::hover(),
            );
            let painter = ui.painter_at(block_rect);
            let mut drop_line_y: Option<f32> = None;

            for (k, row_num) in row_range.enumerate() {
                let (visual_rank, slot_idx) = visible_rows[row_num];
                let Some(slot) = app.document.skeleton.slots.get(slot_idx) else {
                    continue;
                };
                let y0 = block_rect.top() + k as f32 * DO_ROW_H;
                let y1 = y0 + DO_ROW_H;
                let cy = (y0 + y1) * 0.5;
                let row_rect = Rect::from_min_max(
                    Pos2::new(block_rect.left(), y0),
                    Pos2::new(block_rect.right(), y1),
                );
                let is_hovered = pointer_pos.is_some_and(|p| row_rect.contains(p));
                let is_primary = app.selection.selected_slot == Some(slot_idx);
                let is_multi = !is_primary && app.selection.selected_slots.contains(&slot_idx);
                let is_dragged = active_drag_slot == Some(slot_idx);

                let row_bg = if is_dragged {
                    Color32::from_rgba_unmultiplied(pal.accent_warm.r(), pal.accent_warm.g(), pal.accent_warm.b(), 64)
                } else if is_primary {
                    theme::selection_fill(pal)
                } else if is_multi {
                    pal.bg_panel.lerp_to_gamma(pal.accent_primary, 0.17)
                } else if is_hovered {
                    pal.bg_input_hover
                } else if row_num % 2 == 1 {
                    pal.bg_subheader
                } else {
                    pal.bg_panel
                };
                painter.rect_filled(row_rect, 0.0, row_bg);

                // 拖拽目标插入线计算
                if let Some(drag_si) = active_drag_slot
                    && is_hovered
                    && let Some(p) = pointer_pos
                {
                    let upper_half = p.y < cy;
                    let drag_rank = visual_all.iter().position(|&s| s == drag_si).unwrap_or(visual_rank);
                    let mut target = if upper_half { visual_rank } else { visual_rank + 1 };
                    if target > drag_rank {
                        target = target.saturating_sub(1);
                    }
                    hovered_drop_rank = Some(target.min(total_slots.saturating_sub(1)));
                    drop_line_y = Some(if upper_half { y0 + 1.0 } else { y1 - 1.0 });
                }

                // 眼睛按钮
                let eye_rect = Rect::from_min_max(
                    Pos2::new(row_rect.right() - 22.0, y0 + 3.0),
                    Pos2::new(row_rect.right() - 4.0, y1 - 3.0),
                );
                let is_direct_hidden = app.selection.hidden_slots.contains(&slot_idx) || !slot.visible;
                let is_bone_hidden = eff_hidden_bones.get(slot.bone_index).copied().unwrap_or(false);
                let visible = !is_direct_hidden && !is_bone_hidden;
                let eye_resp = ui.interact(
                    eye_rect,
                    ui.id().with(("do_eye", slot_idx)),
                    egui::Sense::click(),
                );
                icons::paint_icon(
                    &painter,
                    Rect::from_center_size(eye_rect.center(), Vec2::splat(12.0)),
                    if visible { Icon::EyeOpen } else { Icon::EyeClosed },
                    if is_direct_hidden {
                        pal.accent_warm
                    } else if is_bone_hidden {
                        Color32::from_rgb(90, 96, 110)
                    } else {
                        pal.text_muted
                    },
                );
                if eye_resp.clicked() {
                    pending_toggle_hide = Some(slot_idx);
                }

                // 右侧上移/下移快捷微调按钮
                let mut right_x = eye_rect.left() - 2.0;
                if is_hovered || is_primary {
                    let down_rect = Rect::from_min_max(
                        Pos2::new(right_x - 16.0, y0 + 3.0),
                        Pos2::new(right_x, y1 - 3.0),
                    );
                    let up_rect = Rect::from_min_max(
                        Pos2::new(down_rect.left() - 16.0, y0 + 3.0),
                        Pos2::new(down_rect.left(), y1 - 3.0),
                    );
                    let down_r = ui.interact(down_rect, ui.id().with(("do_dn", slot_idx)), egui::Sense::click());
                    let up_r = ui.interact(up_rect, ui.id().with(("do_up", slot_idx)), egui::Sense::click());
                    if down_r.hovered() {
                        painter.rect_filled(down_rect, CornerRadius::same(3), pal.hover_sheen);
                    }
                    if up_r.hovered() {
                        painter.rect_filled(up_rect, CornerRadius::same(3), pal.hover_sheen);
                    }
                    let step_col = if is_primary || is_multi { theme::text_on_fill(row_bg) } else { pal.text_primary };
                    icons::paint_icon(&painter, Rect::from_center_size(down_rect.center(), Vec2::splat(10.5)), Icon::ArrowDown, step_col);
                    icons::paint_icon(&painter, Rect::from_center_size(up_rect.center(), Vec2::splat(10.5)), Icon::ArrowUp, step_col);
                    if down_r.on_hover_text(lang.text("下移一层（更靠背景）", "Move Down (Behind)")).clicked() {
                        pending_step = Some((slot_idx, false));
                    }
                    if up_r.on_hover_text(lang.text("上移一层（更靠前景）", "Move Up (In Front)")).clicked() {
                        pending_step = Some((slot_idx, true));
                    }
                    right_x = up_rect.left() - 3.0;
                }

                // 整行拖拽与点击区
                let body_rect = Rect::from_min_max(
                    Pos2::new(row_rect.left() + 2.0, y0),
                    Pos2::new(right_x, y1),
                );
                let body_resp = ui.interact(
                    body_rect,
                    ui.id().with(("do_row", slot_idx)),
                    egui::Sense::click_and_drag(),
                );
                if body_resp.drag_started_by(egui::PointerButton::Primary) {
                    pending_start_drag = Some(slot_idx);
                } else if body_resp.clicked() {
                    pending_select_slot = Some((slot_idx, additive));
                }
                body_resp.context_menu(|ui| {
                    ui.set_min_width(150.0);
                    if ui.button(lang.text("⤒ 置顶（最前景）", "Bring to Front")).clicked() {
                        pending_extreme = Some((slot_idx, true));
                        ui.close_menu();
                    }
                    if ui.button(lang.text("↑ 上移一层", "Move Up")).clicked() {
                        pending_step = Some((slot_idx, true));
                        ui.close_menu();
                    }
                    if ui.button(lang.text("↓ 下移一层", "Move Down")).clicked() {
                        pending_step = Some((slot_idx, false));
                        ui.close_menu();
                    }
                    if ui.button(lang.text("⤓ 置底（最背景）", "Send to Back")).clicked() {
                        pending_extreme = Some((slot_idx, false));
                        ui.close_menu();
                    }
                    ui.separator();
                    let in_grp = app
                        .document
                        .skeleton
                        .hierarchy_groups
                        .iter()
                        .any(|g| g.slots.contains(&slot_idx));
                    if let Some(act) =
                        super::context_menus::show_slot_context_items(app, ui, slot_idx, in_grp)
                    {
                        pending_slot_ctx = Some((slot_idx, act));
                    }
                });

                // 左侧拖拽握点 + 层序号 + 附件图标 + 插槽名 + 归属骨骼名
                let gx = row_rect.left() + 9.0;
                let grip_col = if is_hovered || is_primary { pal.text_primary } else { pal.text_muted };
                for dy in [-3.5_f32, 0.0, 3.5] {
                    painter.circle_filled(Pos2::new(gx - 2.0, cy + dy), 1.0, grip_col);
                    painter.circle_filled(Pos2::new(gx + 1.5, cy + dy), 1.0, grip_col);
                }

                let rank_txt = format!("#{}", visual_rank + 1);
                let rg = painter.layout_no_wrap(rank_txt, egui::FontId::proportional(9.5), pal.text_muted);
                painter.galley(Pos2::new(gx + 7.0, cy - rg.size().y * 0.5), rg, pal.text_muted);

                let icon_x = gx + 31.0;
                let (att_icon, att_col) = match slot.attachment.as_ref() {
                    Some(Attachment::Mesh(_)) => (Icon::Mesh, pal.accent_warm),
                    Some(Attachment::Clipping(_)) => (Icon::SlotQuad, Color32::from_rgb(186, 126, 232)),
                    Some(Attachment::BoundingBox(_)) => (Icon::SlotQuad, Color32::from_rgb(78, 216, 122)),
                    Some(Attachment::Point(_)) => (Icon::Keyframe, Color32::from_rgb(246, 200, 72)),
                    Some(Attachment::Particle(_)) => (Icon::Particle, Color32::from_rgb(255, 148, 66)),
                    Some(Attachment::Trail(_)) => (Icon::Trail, Color32::from_rgb(86, 204, 255)),
                    Some(Attachment::Path(_)) => (Icon::Curve, pal.accent_primary),
                    Some(Attachment::Region(r)) if r.texture_id > 0 => (Icon::SlotImage, Color32::from_rgb(122, 196, 146)),
                    _ => (Icon::SlotQuad, pal.text_muted),
                };
                icons::paint_icon(
                    &painter,
                    Rect::from_center_size(Pos2::new(icon_x, cy), Vec2::splat(12.0)),
                    att_icon,
                    if is_primary || is_multi {
                        theme::text_on_fill(row_bg)
                    } else if visible {
                        theme::ink_color(att_col)
                    } else {
                        pal.text_muted
                    },
                );

                let label_left = icon_x + 10.0;
                if right_x > label_left + 8.0 {
                    let clip = Rect::from_min_max(Pos2::new(label_left, y0), Pos2::new(right_x, y1));
                    let p_clip = ui.painter_at(clip);
                    let bone_tag = app
                        .document
                        .skeleton
                        .bones
                        .get(slot.bone_index)
                        .map(|b| format!("  [{}]", b.name))
                        .unwrap_or_default();
                    let text_col = if !visible && !is_primary {
                        pal.text_muted
                    } else if is_primary || is_multi {
                        theme::text_on_fill(row_bg)
                    } else {
                        pal.text_primary
                    };
                    let g_name = p_clip.layout_no_wrap(slot.name.clone(), egui::FontId::proportional(11.5), text_col);
                    let name_w = g_name.size().x;
                    p_clip.galley(Pos2::new(label_left, cy - g_name.size().y * 0.5), g_name, text_col);
                    if !bone_tag.is_empty() && label_left + name_w + 6.0 < right_x {
                        let g_bone = p_clip.layout_no_wrap(bone_tag, egui::FontId::proportional(10.0), pal.text_muted);
                        p_clip.galley(Pos2::new(label_left + name_w, cy - g_bone.size().y * 0.5), g_bone, pal.text_muted);
                    }
                }
            }

            // 醒目的拖拽落点金色插入横线
            if let Some(ly) = drop_line_y {
                let col = pal.accent_warm;
                painter.line_segment(
                    [Pos2::new(block_rect.left() + 4.0, ly), Pos2::new(block_rect.right() - 4.0, ly)],
                    Stroke::new(2.4_f32, col),
                );
                painter.circle_filled(Pos2::new(block_rect.left() + 5.0, ly), 3.2, col);
                painter.circle_filled(Pos2::new(block_rect.right() - 5.0, ly), 3.2, col);
            }
        });

    // 拖拽中绘制跟随光标的悬浮标签，并在松手时提交顺序变更
    if let Some(drag_si) = active_drag_slot {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(p) = pointer_pos
            && let Some(s) = app.document.skeleton.slots.get(drag_si)
        {
            let lp = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("draw_order_drag_ghost"),
            ));
            let label = match hovered_drop_rank {
                Some(rk) => format!("⇅ {}  →  #{}", s.name, rk + 1),
                None => format!("⇅ {}", s.name),
            };
            let g = lp.layout_no_wrap(label, egui::FontId::proportional(11.5), Color32::WHITE);
            let pill = Rect::from_min_size(Pos2::new(p.x + 14.0, p.y - 12.0), Vec2::new(g.size().x + 14.0, 22.0));
            lp.rect_filled(pill, CornerRadius::same(5), Color32::from_rgba_unmultiplied(22, 26, 36, 238));
            lp.rect_stroke(pill, CornerRadius::same(5), Stroke::new(1.2_f32, pal.accent_warm), egui::StrokeKind::Inside);
            lp.galley(Pos2::new(pill.left() + 7.0, pill.center().y - g.size().y * 0.5), g, Color32::WHITE);
        }
        if !primary_down {
            if let Some(target_rank) = hovered_drop_rank {
                app.move_slot_draw_order_to_visual_rank(drag_si, target_rank);
            }
            app.selection.draw_order_drag_slot = None;
        }
    } else if let Some(si) = pending_start_drag {
        app.selection.draw_order_drag_slot = Some(si);
        app.select_single_slot(si, false);
    }

    if let Some((si, add)) = pending_select_slot {
        if add {
            app.toggle_slot_selection(si, false);
        } else {
            app.select_single_slot(si, false);
        }
    }
    if let Some(si) = pending_toggle_hide {
        app.toggle_slot_hidden(si);
    }
    if let Some((si, front)) = pending_step {
        app.step_slot_draw_order(si, front);
    }
    if let Some((si, front)) = pending_extreme {
        app.move_slot_draw_order_extreme(si, front);
    }
    if let Some((si, act)) = pending_slot_ctx {
        let ctx = ui.ctx().clone();
        super::context_menus::apply_slot_context_action(app, &ctx, si, act);
    }
}
