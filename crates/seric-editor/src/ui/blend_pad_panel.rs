//姿态混合盘的摇杆、采样点录制、视线跟随与时间轴插帧。

use crate::app::{EditorMode, SericApp};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use seric_core::{
    BlendPad2D, BlendPadTrack, KeyframeVec2, Vec2 as CoreVec2, capture_blend_pad_sample,
    compute_blend_pad_weights,
};

// 在视口每帧驱动开启了「鼠标视线跟随」的 2.5D 混合盘平滑追踪鼠标
pub fn update_blend_pad_cursor_tracking(app: &mut SericApp, ctx: &egui::Context, viewport_rect: Rect) {
    if !app
        .document
        .skeleton
        .blend_pads
        .iter()
        .any(|p| p.enabled && p.follow_cursor)
    {
        return;
    }
    let Some(ptr) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.05);
    let half_w = (viewport_rect.width() * 0.42).max(60.0);
    let half_h = (viewport_rect.height() * 0.42).max(60.0);
    let tx = ((ptr.x - viewport_rect.center().x) / half_w).clamp(-1.0, 1.0);
    let ty = (-(ptr.y - viewport_rect.center().y) / half_h).clamp(-1.0, 1.0);

    let mut moved = false;
    for (pi, pad) in app.document.skeleton.blend_pads.iter_mut().enumerate() {
        if !pad.enabled || !pad.follow_cursor {
            continue;
        }
        let k = 1.0 - (-pad.smooth_speed.clamp(1.0, 40.0) * dt).exp();
        let nx = pad.x + (tx - pad.x) * k;
        let ny = pad.y + (ty - pad.y) * k;
        if (nx - pad.x).abs() > 1e-4 || (ny - pad.y).abs() > 1e-4 {
            pad.x = nx;
            pad.y = ny;
            if let Some(ov) = app.document.instance.blend_pad_overrides.get_mut(pi) {
                *ov = Some(CoreVec2::new(nx, ny));
            }
            moved = true;
        }
    }
    if moved {
        app.refresh_pose();
        ctx.request_repaint();
    }
}

// 在右侧「约束与换装」属性页内嵌显示 2.5D 姿态混合盘紧凑卡片
pub fn show_blend_pad_section(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let count = app.document.skeleton.blend_pads.len();
    let title = if count > 0 {
        format!("{} ({count})", lang.text("2.5D 姿态混合盘 (Blend Pad)", "2.5D Pose Blend Pad"))
    } else {
        lang.text("2.5D 姿态混合盘 (Blend Pad)", "2.5D Pose Blend Pad").to_string()
    };
    theme::sub_panel(ui, &title, count > 0, |ui| {
        show_blend_pad_body(app, ui, false);
    });
}

// 独立可停靠/悬浮工具窗显示 2.5D 姿态混合盘（供边摆姿态边实时推摇杆）
pub fn show_blend_pad_window(app: &mut SericApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .id_salt("blend_pad_win_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            show_blend_pad_body(app, ui, true);
        });
}

fn show_blend_pad_body(app: &mut SericApp, ui: &mut egui::Ui, is_window: bool) {
    let lang = app.config.language;
    let pal = theme::palette();

    // 无混合盘时的简洁引导与一键创建
    if app.document.skeleton.blend_pads.is_empty() {
        ui.label(
            egui::RichText::new(lang.text(
                "在二维摇杆盘上录制左/右/上/下等角点姿态（同时支持骨骼、网格 FFD 与绘制顺序），拖动摇杆或开启鼠标追踪即可实现丝滑 2.5D 转向。",
                "Capture corner poses (bones, FFD meshes & draw order) on a 2D pad for smooth 2.5D head/body turns and cursor tracking.",
            ))
            .size(11.0)
            .color(pal.text_muted),
        );
        ui.add_space(5.0);
        let mut create_kind: Option<bool> = None;
        let mut add_rect: Option<Rect> = None;
        theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
            0 => {
                let r = theme::tidy_button(ui, lang.text("+ 5点转向盘", "+ 5-Point Pad"), w);
                add_rect = Some(r.rect.intersect(ui.clip_rect()));
                if r.clicked() {
                    create_kind = Some(true);
                }
            }
            _ => {
                let r = theme::tidy_button(ui, lang.text("+ 空白混合盘", "+ Empty Pad"), w);
                if r.clicked() {
                    create_kind = Some(false);
                }
            }
        });
        if let Some(r) = add_rect {
            if is_window {
                app.record_tutorial_menu_item_target("btn_add_blend_pad", r);
            } else {
                app.record_tutorial_target("btn_add_blend_pad", r);
            }
        }
        if let Some(five_pt) = create_kind {
            create_new_blend_pad(app, five_pt);
            app.panels.selected_blend_pad = app.document.skeleton.blend_pads.len().saturating_sub(1);
        }
        return;
    }

    let pad_count = app.document.skeleton.blend_pads.len();
    app.panels.selected_blend_pad = app.panels.selected_blend_pad.min(pad_count - 1);
    let pi = app.panels.selected_blend_pad;

    // 顶部切换条：混合盘下拉 + 新建 + 弹出浮窗 + 删除
    let cur_pad_name = app.document.skeleton.blend_pads[pi].name.clone();
    let mut do_add_five = false;
    let mut do_del_pad = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let right_w = if is_window { 52.0 } else { 78.0 };
        let combo_w = (ui.available_width() - right_w - 8.0).max(80.0);
        egui::ComboBox::from_id_salt(("blend_pad_pick", is_window))
            .width(combo_w)
            .selected_text(&cur_pad_name)
            .show_ui(ui, |ui| {
                for (i, p) in app.document.skeleton.blend_pads.iter().enumerate() {
                    ui.selectable_value(&mut app.panels.selected_blend_pad, i, &p.name);
                }
            });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if svg_icons::svg_icon_btn(
                ui,
                SvgIcon::Trash,
                12.5,
                theme::AUTO_KEY_RED,
                lang.text("删除当前 2.5D 混合盘", "Delete Blend Pad"),
            )
            .clicked()
            {
                do_del_pad = true;
            }
            if !is_window
                && svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Layout,
                    12.5,
                    pal.accent_primary,
                    lang.text("在独立浮窗中打开（便于边摆姿势边调盘）", "Pop out into floating window"),
                )
                .clicked()
            {
                app.panels.show_blend_pad_window = true;
            }
            if svg_icons::svg_icon_btn(
                ui,
                SvgIcon::Plus,
                12.5,
                pal.accent_warm,
                lang.text("新建一套 5 点 2.5D 转向盘", "Create new 5-point Blend Pad"),
            )
            .clicked()
            {
                do_add_five = true;
            }
        });
    });

    if do_add_five {
        create_new_blend_pad(app, true);
        app.panels.selected_blend_pad = app.document.skeleton.blend_pads.len() - 1;
        return;
    }
    if do_del_pad {
        app.push_history_snapshot();
        app.document.skeleton.blend_pads.remove(pi);
        if pi < app.document.instance.blend_pad_overrides.len() {
            app.document.instance.blend_pad_overrides.remove(pi);
        }
        for anim in &mut app.document.skeleton.animations {
            anim.blend_pad_tracks.retain(|t| t.pad_index != pi);
            for t in &mut anim.blend_pad_tracks {
                if t.pad_index > pi {
                    t.pad_index -= 1;
                }
            }
        }
        app.refresh_pose();
        return;
    }

    ui.add_space(4.0);
    // 名称编辑与启用/视线跟随双列开关
    theme::form_row(ui, lang.text("盘名", "Name"), |ui, w| {
        ui.add_sized(
            [w, theme::form_row_height()],
            egui::TextEdit::singleline(&mut app.document.skeleton.blend_pads[pi].name),
        );
    });
    ui.add_space(3.0);
    let mut pad_changed = false;
    theme::equal_columns_row(ui, 2, 6.0, |ui, ci, _| match ci {
        0 => {
            if ui
                .checkbox(
                    &mut app.document.skeleton.blend_pads[pi].enabled,
                    lang.text("启用混合盘", "Enabled"),
                )
                .changed()
            {
                pad_changed = true;
            }
        }
        _ => {
            let gaze = ui
                .checkbox(
                    &mut app.document.skeleton.blend_pads[pi].follow_cursor,
                    lang.text("鼠标视线跟随", "Cursor Gaze"),
                )
                .on_hover_text(lang.text(
                    "开启后移动鼠标经过画布即可平滑驱动 2.5D 朝向盘，实时预览看板娘视线追踪",
                    "Smoothly tracks mouse pointer over viewport for live 2.5D gaze preview",
                ));
            let rect = gaze.rect.intersect(ui.clip_rect());
            if is_window {
                app.record_tutorial_menu_item_target("blend_pad_gaze", rect);
            } else {
                app.record_tutorial_target("blend_pad_gaze", rect);
            }
            if gaze.changed() {
                pad_changed = true;
            }
        }
    });

    ui.add_space(5.0);
    // 自定义矢量二维摇杆混合盘画布（正方形居中绘制）
    let pad_side = ui.available_width().clamp(150.0, if is_window { 250.0 } else { 216.0 });
    let mut dragged_xy: Option<(f32, f32)> = None;
    let mut pad_canvas_rect = Rect::NOTHING;
    ui.horizontal(|ui| {
        let side_pad = ((ui.available_width() - pad_side) * 0.5).max(0.0);
        if side_pad > 1.0 {
            ui.add_space(side_pad);
        }
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(pad_side), Sense::click_and_drag());
        pad_canvas_rect = rect;
        let pad = &app.document.skeleton.blend_pads[pi];
        draw_interactive_pad_canvas(ui, rect, pad, lang);
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let nx = (((pos.x - rect.left()) / rect.width()) * 2.0 - 1.0).clamp(-1.0, 1.0);
            let ny = (1.0 - ((pos.y - rect.top()) / rect.height()) * 2.0).clamp(-1.0, 1.0);
            // 靠近采样点时轻微磁吸，方便精准停靠到标定点
            let mut snapped = (nx, ny);
            for s in &pad.samples {
                let d2 = (nx - s.x).powi(2) + (ny - s.y).powi(2);
                if d2 < 0.012 {
                    snapped = (s.x, s.y);
                    break;
                }
            }
            dragged_xy = Some(snapped);
        }
    });
    if pad_canvas_rect.is_positive() {
        if is_window {
            app.record_tutorial_menu_item_target("panel_blend_pad", pad_canvas_rect);
        } else {
            app.record_tutorial_target("panel_blend_pad", pad_canvas_rect);
        }
    }

    if let Some((nx, ny)) = dragged_xy {
        let pad = &mut app.document.skeleton.blend_pads[pi];
        pad.follow_cursor = false;
        pad.x = nx;
        pad.y = ny;
        app.document.instance.set_blend_pad_override(&app.document.skeleton, pi, nx, ny);
        pad_changed = true;
    }

    // 坐标精确读写 + 归零
    ui.add_space(4.0);
    let mut x_val = app.document.skeleton.blend_pads[pi].x;
    let mut y_val = app.document.skeleton.blend_pads[pi].y;
    let (rx, ry) = theme::form_pair_row(
        ui,
        "X",
        |ui, w| ui.add_sized([w, theme::form_row_height()], egui::DragValue::new(&mut x_val).range(-1.0..=1.0).speed(0.02).fixed_decimals(2)),
        "Y",
        |ui, w| ui.add_sized([w, theme::form_row_height()], egui::DragValue::new(&mut y_val).range(-1.0..=1.0).speed(0.02).fixed_decimals(2)),
    );
    if rx.changed() || ry.changed() {
        let nx = x_val.clamp(-1.0, 1.0);
        let ny = y_val.clamp(-1.0, 1.0);
        {
            let pad = &mut app.document.skeleton.blend_pads[pi];
            pad.x = nx;
            pad.y = ny;
        }
        app.document.instance.set_blend_pad_override(&app.document.skeleton, pi, nx, ny);
        pad_changed = true;
    }

    ui.add_space(4.0);
    // 核心操作按钮组（2 列等宽对齐）
    let mut do_capture = false;
    let mut do_key = false;
    let mut do_zero = false;
    let mut cap_rect = Rect::NOTHING;
    let mut key_rect = Rect::NOTHING;
    theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
        0 => {
            let r = theme::tidy_button(ui, lang.text("录制姿态到此点", "Capture Pose Here"), w)
                .on_hover_text(lang.text(
                    "把当前画布中调整好的骨骼/网格变形（及可选绘制顺序）记录到摇杆当前坐标点",
                    "Record current bone poses & mesh deforms into the sample at current (X, Y)",
                ));
            cap_rect = r.rect;
            if r.clicked() {
                do_capture = true;
            }
        }
        _ => {
            let r = theme::tidy_button(ui, lang.text("写入混合盘关键帧", "Key Pad XY"), w)
                .on_hover_text(lang.text(
                    "在当前动画播放头位置插入此 2.5D 混合盘的 (X, Y) 坐标关键帧",
                    "Insert (X, Y) keyframe for this Blend Pad at current playhead",
                ));
            key_rect = r.rect;
            if r.clicked() {
                do_key = true;
            }
        }
    });
    if cap_rect.is_positive() {
        if is_window {
            app.record_tutorial_menu_item_target("btn_blend_pad_capture", cap_rect);
        } else {
            app.record_tutorial_target("btn_blend_pad_capture", cap_rect);
        }
    }
    if key_rect.is_positive() {
        if is_window {
            app.record_tutorial_menu_item_target("btn_blend_pad_key", key_rect);
        } else {
            app.record_tutorial_target("btn_blend_pad_key", key_rect);
        }
    }
    ui.add_space(3.0);
    theme::equal_columns_row(ui, 2, 6.0, |ui, ci, w| match ci {
        0 => {
            ui.checkbox(
                &mut app.panels.capture_blend_draw_order,
                lang.text("录制含绘制顺序", "Include DrawOrder"),
            );
        }
        _ => {
            if theme::tidy_button(ui, lang.text("摇杆归零 (0,0)", "Center (0, 0)"), w).clicked() {
                do_zero = true;
            }
        }
    });

    if do_zero {
        let pad = &mut app.document.skeleton.blend_pads[pi];
        pad.follow_cursor = false;
        pad.x = 0.0;
        pad.y = 0.0;
        app.document.instance.set_blend_pad_override(&app.document.skeleton, pi, 0.0, 0.0);
        pad_changed = true;
    }
    if do_capture {
        capture_current_pose_to_pad(app, pi, app.panels.capture_blend_draw_order, None);
    }
    if do_key {
        key_blend_pad_at_playhead(app, pi);
    }

    // 已标定姿态点清单（定宽列整齐排列）
    ui.add_space(4.0);
    let sample_count = app.document.skeleton.blend_pads[pi].samples.len();
    egui::CollapsingHeader::new(
        egui::RichText::new(format!("{} ({sample_count})", lang.text("标定姿态点列表", "Pose Samples")))
            .size(11.0)
            .strong(),
    )
    .id_salt(("blend_pad_samples", pi, is_window))
    .default_open(is_window)
    .show(ui, |ui| {
        let mut snap_idx: Option<usize> = None;
        let mut overwrite_idx: Option<usize> = None;
        let mut del_idx: Option<usize> = None;
        let samples_meta: Vec<(String, f32, f32, usize, usize, bool)> = app.document.skeleton.blend_pads[pi]
            .samples
            .iter()
            .map(|s| (s.name.clone(), s.x, s.y, s.bone_deltas.len(), s.slot_deforms.len(), s.draw_order.is_some()))
            .collect();

        for (si, (sname, sx, sy, nb, nd, has_do)) in samples_meta.iter().enumerate() {
            let row_w = ui.available_width();
            let right_w = 128.0_f32;
            let name_w = (row_w - right_w - 12.0).max(56.0);
            let is_recorded = *nb > 0 || *nd > 0 || *has_do;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(name_w, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let dot_col = if is_recorded { pal.accent_primary } else { pal.text_muted };
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.2, dot_col);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(sname)
                                    .size(11.0)
                                    .color(if is_recorded { pal.text_primary } else { pal.text_muted }),
                            )
                            .truncate(),
                        )
                        .on_hover_text(format!(
                            "{sname} ({sx:+.2}, {sy:+.2}) · {nb}骨 / {nd}网格{}",
                            if *has_do { " / 含绘制顺序" } else { "" }
                        ));
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if sample_count > 1
                        && svg_icons::svg_icon_btn(ui, SvgIcon::Trash, 11.5, theme::AUTO_KEY_RED, lang.text("删除此点", "Remove")).clicked()
                    {
                        del_idx = Some(si);
                    }
                    if theme::tidy_button(ui, lang.text("录制", "Set"), 40.0).clicked() {
                        overwrite_idx = Some(si);
                    }
                    if theme::tidy_button(ui, lang.text("定位", "Go"), 40.0).clicked() {
                        snap_idx = Some(si);
                    }
                });
            });
        }

        if let Some(si) = snap_idx
            && let Some(s) = app.document.skeleton.blend_pads[pi].samples.get(si).cloned()
        {
            let pad = &mut app.document.skeleton.blend_pads[pi];
            pad.follow_cursor = false;
            pad.x = s.x;
            pad.y = s.y;
            app.document.instance.set_blend_pad_override(&app.document.skeleton, pi, s.x, s.y);
            pad_changed = true;
        }
        if let Some(si) = overwrite_idx {
            capture_current_pose_to_pad(app, pi, app.panels.capture_blend_draw_order, Some(si));
        }
        if let Some(si) = del_idx {
            app.push_history_snapshot();
            app.document.skeleton.blend_pads[pi].samples.remove(si);
            pad_changed = true;
        }
    });

    if pad_changed {
        app.refresh_pose();
    }
}

// 绘制二维摇杆混合盘（网格、采样点影响光晕、实时手柄与坐标标尺）
fn draw_interactive_pad_canvas(
    ui: &egui::Ui,
    rect: Rect,
    pad: &BlendPad2D,
    lang: crate::config::i18n::Language,
) {
    let pal = theme::palette();
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), pal.bg_input);
    painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, pal.border_subtle), StrokeKind::Inside);

    let to_screen = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            rect.left() + (x * 0.5 + 0.5) * rect.width(),
            rect.top() + (0.5 - y * 0.5) * rect.height(),
        )
    };

    // 4×4 细参考网格与中心十字轴
    let grid_col = Color32::from_rgba_unmultiplied(pal.text_muted.r(), pal.text_muted.g(), pal.text_muted.b(), 36);
    for step in 1..4 {
        let f = step as f32 / 4.0;
        let x = rect.left() + rect.width() * f;
        let y = rect.top() + rect.height() * f;
        let is_mid = step == 2;
        let st = Stroke::new(
            if is_mid { 1.1_f32 } else { 0.7_f32 },
            if is_mid {
                Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), 82)
            } else {
                grid_col
            },
        );
        painter.line_segment([Pos2::new(x, rect.top() + 4.0), Pos2::new(x, rect.bottom() - 4.0)], st);
        painter.line_segment([Pos2::new(rect.left() + 4.0, y), Pos2::new(rect.right() - 4.0, y)], st);
    }

    // 计算当前实时权重并绘制采样点光环与标签
    let mut weights = Vec::new();
    compute_blend_pad_weights(&pad.samples, pad.x, pad.y, &mut weights);
    let orb = to_screen(pad.x, pad.y);

    for (s, &w) in pad.samples.iter().zip(weights.iter()) {
        let sp = to_screen(s.x, s.y);
        let has_data = !s.bone_deltas.is_empty() || !s.slot_deforms.is_empty() || s.draw_order.is_some();
        if w > 0.04 {
            let line_a = (w * 140.0).round() as u8;
            painter.line_segment(
                [orb, sp],
                Stroke::new(
                    1.0 + w * 1.2,
                    Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), line_a),
                ),
            );
            painter.circle_filled(
                sp,
                7.0 + w * 11.0,
                Color32::from_rgba_unmultiplied(pal.accent_primary.r(), pal.accent_primary.g(), pal.accent_primary.b(), (w * 46.0) as u8),
            );
        }
        let col = if has_data { pal.accent_primary } else { pal.text_muted };
        if has_data {
            painter.circle_filled(sp, 4.5, col);
        } else {
            painter.circle_stroke(sp, 4.5, Stroke::new(1.3_f32, col));
        }
        let align = if s.x < -0.5 {
            egui::Align2::LEFT_CENTER
        } else if s.x > 0.5 {
            egui::Align2::RIGHT_CENTER
        } else {
            egui::Align2::CENTER_BOTTOM
        };
        let off = if s.x < -0.5 {
            Vec2::new(7.0, 0.0)
        } else if s.x > 0.5 {
            Vec2::new(-7.0, 0.0)
        } else if s.y > 0.5 {
            Vec2::new(0.0, 15.0)
        } else {
            Vec2::new(0.0, -7.0)
        };
        painter.text(
            sp + off,
            align,
            &s.name,
            egui::FontId::proportional(9.5),
            Color32::from_rgba_unmultiplied(pal.text_primary.r(), pal.text_primary.g(), pal.text_primary.b(), 200),
        );
    }

    // 摇杆当前指示球
    let orb_col = if pad.follow_cursor { pal.accent_warm } else { pal.accent_primary };
    painter.circle_filled(
        orb,
        10.0,
        Color32::from_rgba_unmultiplied(orb_col.r(), orb_col.g(), orb_col.b(), 56),
    );
    painter.circle_filled(orb, 5.5, orb_col);
    painter.circle_stroke(orb, 5.5, Stroke::new(1.4_f32, Color32::WHITE));

    // 左下角紧凑状态角标
    let corner_lbl = if pad.follow_cursor {
        lang.text("视线追踪中", "Gaze Live")
    } else {
        lang.text("拖拽摇杆预览", "Drag Pad")
    };
    painter.text(
        Pos2::new(rect.left() + 6.0, rect.bottom() - 4.0),
        egui::Align2::LEFT_BOTTOM,
        corner_lbl,
        egui::FontId::proportional(9.2),
        pal.text_muted,
    );
}

// 为当前骨架新建 2.5D 混合盘
pub fn create_new_blend_pad(app: &mut SericApp, five_point: bool) {
    app.push_history_snapshot();
    let n = app.document.skeleton.blend_pads.len() + 1;
    let name = format!("2.5D 朝向盘_{n}");
    let pad = if five_point {
        BlendPad2D::preset_five_point(name.clone())
    } else {
        BlendPad2D::new(name.clone())
    };
    app.document.skeleton.blend_pads.push(pad);
    app.refresh_pose();
    app.tutorial.push_event("blend_pad_created");
    app.status_message = format!("已创建 2.5D 姿态混合盘 '{name}'");
}

// 捕获当前画布中的骨骼、网格变形与可选绘制顺序到指定混合盘坐标点
fn capture_current_pose_to_pad(
    app: &mut SericApp,
    pad_idx: usize,
    include_draw_order: bool,
    target_sample: Option<usize>,
) {
    if pad_idx >= app.document.skeleton.blend_pads.len() {
        return;
    }
    app.push_history_snapshot();
    let (x, y) = {
        let p = &app.document.skeleton.blend_pads[pad_idx];
        (p.x, p.y)
    };
    let slot_idx = target_sample.or_else(|| {
        app.document.skeleton.blend_pads[pad_idx]
            .samples
            .iter()
            .enumerate()
            .find(|(_, s)| (s.x - x).powi(2) + (s.y - y).powi(2) < 0.015)
            .map(|(i, _)| i)
    });
    let sample_name = slot_idx
        .and_then(|i| app.document.skeleton.blend_pads[pad_idx].samples.get(i).map(|s| s.name.clone()))
        .unwrap_or_else(|| format!("姿态 ({x:+.1},{y:+.1})"));
    let (sx, sy) = slot_idx
        .and_then(|i| app.document.skeleton.blend_pads[pad_idx].samples.get(i).map(|s| (s.x, s.y)))
        .unwrap_or((x, y));

    let sample = capture_blend_pad_sample(
        &app.document.skeleton,
        sample_name.clone(),
        sx,
        sy,
        &app.document.instance.local_poses,
        &app.document.instance.slot_deforms,
        &app.document.instance.draw_order,
        include_draw_order,
    );
    let bone_n = sample.bone_deltas.len();
    let def_n = sample.slot_deforms.len();
    if let Some(i) = slot_idx {
        app.document.skeleton.blend_pads[pad_idx].samples[i] = sample;
    } else {
        app.document.skeleton.blend_pads[pad_idx].samples.push(sample);
    }
    app.tutorial.push_event("blend_pad_sample_added");
    if sx.abs().max(sy.abs()) <= 0.1 {
        app.tutorial.push_event("blend_pad_center_captured");
    } else if (bone_n > 0 || def_n > 0) && app.document.skeleton.blend_pads[pad_idx].samples.len() >= 2 {
        app.tutorial.push_event("blend_pad_multi_samples");
    }
    // 清理暂存手工偏移，防止采样点与未提交手工修改双倍叠加
    app.clear_pending_manual_edits();
    app.document.skeleton.blend_pads[pad_idx].x = sx;
    app.document.skeleton.blend_pads[pad_idx].y = sy;
    app.document.instance.set_blend_pad_override(&app.document.skeleton, pad_idx, sx, sy);
    app.refresh_pose();
    app.status_message = format!("已录制姿态点「{sample_name}」（记录 {bone_n} 根骨骼 / {def_n} 个变形网格）");
}

// 在当前动画时间点写入混合盘 XY 关键帧
fn key_blend_pad_at_playhead(app: &mut SericApp, pad_idx: usize) {
    if app.view.mode != EditorMode::Animate {
        app.switch_editor_mode(EditorMode::Animate);
    }
    let Some(anim_idx) = app.document.instance.current_animation else {
        app.status_message = "请先创建或选中一个动画后再记录混合盘关键帧".to_string();
        return;
    };
    let (x, y, pname) = match app.document.skeleton.blend_pads.get(pad_idx) {
        Some(p) => (p.x, p.y, p.name.clone()),
        None => return,
    };
    let t = app.document.instance.time;
    let curve = app.document.active_curve;
    app.push_history_snapshot();
    if let Some(anim) = app.document.skeleton.animations.get_mut(anim_idx) {
        let track = match anim.blend_pad_tracks.iter_mut().find(|tr| tr.pad_index == pad_idx) {
            Some(tr) => tr,
            None => {
                anim.blend_pad_tracks.push(BlendPadTrack {
                    pad_index: pad_idx,
                    xy: Vec::new(),
                });
                anim.blend_pad_tracks.last_mut().unwrap()
            }
        };
        if let Some(ex) = track.xy.iter_mut().find(|k| (k.time - t).abs() < 1e-3) {
            ex.x = x;
            ex.y = y;
            ex.curve = curve;
        } else {
            track.xy.push(KeyframeVec2 {
                time: t,
                x,
                y,
                curve,
            });
            track.xy.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }
    if let Some(slot) = app.document.instance.blend_pad_overrides.get_mut(pad_idx) {
        *slot = None;
    }
    app.refresh_pose();
    app.tutorial.push_event("blend_pad_keyed");
    app.status_message = format!("已在 {t:.2}s 记录 2.5D 混合盘「{pname}」关键帧 ({x:+.2}, {y:+.2})");
}
