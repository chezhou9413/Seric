// 控制骨外观（造型 / 单骨配色 / 手柄尺寸）与局部变换限位检查器卡片

use crate::app::{EditorMode, SericApp};
use crate::app::control_bone_ops::default_control_color;
use crate::config::i18n::Language;
use crate::ui::shared_widgets::UndoCapture;
use crate::ui::theme;
use eframe::egui::{self, Color32, Vec2};
use seric_core::BoneControlShape;

const CONTROL_COLOR_SWATCHES: [[u8; 3]; 7] = [
    [56, 228, 198],  // 青绿（IK/目标）
    [246, 188, 72],  // 琥珀金（主控）
    [92, 226, 168],  // 薄荷绿（滑块）
    [114, 184, 255], // 天蓝（左肢/辅助）
    [244, 126, 158], // 珊瑚粉（右肢/表情）
    [186, 134, 255], // 紫罗兰（2D 框控）
    [238, 242, 248], // 亮白
];

fn shape_label(shape: BoneControlShape, lang: Language) -> &'static str {
    match shape {
        BoneControlShape::Bone => lang.text("普通骨形", "Bone (Default)"),
        BoneControlShape::Circle => lang.text("圆环控制器", "Circle"),
        BoneControlShape::Diamond => lang.text("菱形控制器", "Diamond"),
        BoneControlShape::Box => lang.text("方框控制器", "Box"),
        BoneControlShape::Crosshair => lang.text("十字靶心", "Crosshair"),
        BoneControlShape::SliderH => lang.text("水平滑块", "Horizontal Slider"),
        BoneControlShape::SliderV => lang.text("竖直滑块", "Vertical Slider"),
    }
}

// 渲染当前骨骼的「控制骨外观与变换限位」设置面板
pub(super) fn show_control_bone_panel(app: &mut SericApp, ui: &mut egui::Ui, idx: usize) {
    let lang = app.config.language;
    let Some(bone_ref) = app.document.skeleton.bones.get(idx) else {
        return;
    };
    let setup = bone_ref.setup;
    let orig_ctrl = bone_ref.control.clone();
    let mut ctrl = orig_ctrl.clone().unwrap_or_default();
    let mut undo = UndoCapture::default();
    let mut instant_changed = false;
    let mut drag_changed = false;
    let mut pending_reset_pose = false;
    let mut pending_wrap_transform = false;

    theme::sub_panel(
        ui,
        lang.text("控制骨外观与限位 (Control Bone)", "Control Bone & Limits"),
        true,
        |ui| {
            // 1. 造型选择
            let old_shape = ctrl.shape;
            egui::ComboBox::from_id_salt(("bone_ctrl_shape", idx))
                .selected_text(shape_label(ctrl.shape, lang))
                .show_ui(ui, |ui| {
                    for s in [
                        BoneControlShape::Bone,
                        BoneControlShape::Circle,
                        BoneControlShape::Diamond,
                        BoneControlShape::Box,
                        BoneControlShape::Crosshair,
                        BoneControlShape::SliderH,
                        BoneControlShape::SliderV,
                    ] {
                        ui.selectable_value(&mut ctrl.shape, s, shape_label(s, lang));
                    }
                });
            if ctrl.shape != old_shape {
                if ctrl.shape != BoneControlShape::Bone && ctrl.color.is_none() {
                    ctrl.color = Some(default_control_color(ctrl.shape));
                }
                instant_changed = true;
            }

            // 2. 单骨自定义色标 + 调色器
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    egui::RichText::new(lang.text("色标:", "Color:"))
                        .size(11.0)
                        .color(theme::palette().text_muted),
                );
                if ui
                    .selectable_label(ctrl.color.is_none(), lang.text("默认", "Auto"))
                    .clicked()
                    && ctrl.color.is_some()
                {
                    ctrl.color = None;
                    instant_changed = true;
                }
                for sw in CONTROL_COLOR_SWATCHES {
                    let c32 = Color32::from_rgb(sw[0], sw[1], sw[2]);
                    let selected = ctrl.color == Some(sw);
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::click());
                    ui.painter().circle_filled(r.center(), 5.8, c32);
                    if selected {
                        ui.painter().circle_stroke(
                            r.center(),
                            7.2,
                            egui::Stroke::new(1.5_f32, Color32::WHITE),
                        );
                    }
                    if resp.clicked() && !selected {
                        ctrl.color = Some(sw);
                        instant_changed = true;
                    }
                }
                let mut rgb = ctrl.color.unwrap_or_else(|| default_control_color(ctrl.shape));
                let cr = ui.color_edit_button_srgb(&mut rgb);
                if undo.observe_color(ui, &cr) {
                    ctrl.color = Some(rgb);
                    drag_changed = true;
                }
            });

            // 3. 控制器尺寸（非普通骨形时生效）
            if ctrl.shape != BoneControlShape::Bone {
                let r = theme::axis_drag_value(
                    ui,
                    lang.text("手柄尺寸", "Handle Size"),
                    theme::palette().accent_warm,
                    &mut ctrl.size,
                    0.5,
                    " px",
                );
                ctrl.size = ctrl.size.clamp(6.0, 64.0);
                drag_changed |= undo.observe_drag(&r);
            }

            // 4. 变换限位（轴向锁 + 位移/旋转边界区间）
            ui.add_space(4.0);
            let lim_open = ctrl.limits.is_active();
            egui::CollapsingHeader::new(
                egui::RichText::new(if lim_open {
                    lang.text("变换限位（已启用）", "Transform Limits (Active)")
                } else {
                    lang.text("变换限位（动画拖拽边界）", "Transform Limits")
                })
                .size(11.5)
                .color(if lim_open {
                    theme::palette().accent_warm
                } else {
                    theme::palette().text_muted
                }),
            )
            .id_salt(("bone_ctrl_limits", idx))
            .default_open(lim_open)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut ctrl.limits.lock_x, lang.text("锁 X", "Lock X")).changed() {
                        instant_changed = true;
                    }
                    if ui.checkbox(&mut ctrl.limits.lock_y, lang.text("锁 Y", "Lock Y")).changed() {
                        instant_changed = true;
                    }
                    if ui
                        .checkbox(&mut ctrl.limits.lock_rotation, lang.text("锁旋转", "Lock Rot"))
                        .changed()
                    {
                        instant_changed = true;
                    }
                });

                // X 范围
                let mut has_xr = ctrl.limits.x_range.is_some();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!ctrl.limits.lock_x, egui::Checkbox::new(&mut has_xr, "X"))
                        .changed()
                    {
                        ctrl.limits.x_range = has_xr.then_some([setup.x - 60.0, setup.x + 60.0]);
                        instant_changed = true;
                    }
                    if let Some(xr) = &mut ctrl.limits.x_range {
                        ui.add_enabled_ui(!ctrl.limits.lock_x, |ui| {
                            let r0 = ui.add(egui::DragValue::new(&mut xr[0]).speed(1.0).max_decimals(1));
                            ui.label("~");
                            let r1 = ui.add(egui::DragValue::new(&mut xr[1]).speed(1.0).max_decimals(1));
                            drag_changed |= undo.observe_drag(&r0) | undo.observe_drag(&r1);
                        });
                    }
                });

                // Y 范围
                let mut has_yr = ctrl.limits.y_range.is_some();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!ctrl.limits.lock_y, egui::Checkbox::new(&mut has_yr, "Y"))
                        .changed()
                    {
                        ctrl.limits.y_range = has_yr.then_some([setup.y - 60.0, setup.y + 60.0]);
                        instant_changed = true;
                    }
                    if let Some(yr) = &mut ctrl.limits.y_range {
                        ui.add_enabled_ui(!ctrl.limits.lock_y, |ui| {
                            let r0 = ui.add(egui::DragValue::new(&mut yr[0]).speed(1.0).max_decimals(1));
                            ui.label("~");
                            let r1 = ui.add(egui::DragValue::new(&mut yr[1]).speed(1.0).max_decimals(1));
                            drag_changed |= undo.observe_drag(&r0) | undo.observe_drag(&r1);
                        });
                    }
                });

                // 旋转范围
                let mut has_rr = ctrl.limits.rotation_range.is_some();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !ctrl.limits.lock_rotation,
                            egui::Checkbox::new(&mut has_rr, lang.text("旋转", "Rot")),
                        )
                        .changed()
                    {
                        ctrl.limits.rotation_range =
                            has_rr.then_some([setup.rotation - 45.0, setup.rotation + 45.0]);
                        instant_changed = true;
                    }
                    if let Some(rr) = &mut ctrl.limits.rotation_range {
                        ui.add_enabled_ui(!ctrl.limits.lock_rotation, |ui| {
                            let r0 = ui.add(
                                egui::DragValue::new(&mut rr[0])
                                    .speed(1.0)
                                    .suffix("°")
                                    .max_decimals(1),
                            );
                            ui.label("~");
                            let r1 = ui.add(
                                egui::DragValue::new(&mut rr[1])
                                    .speed(1.0)
                                    .suffix("°")
                                    .max_decimals(1),
                            );
                            drag_changed |= undo.observe_drag(&r0) | undo.observe_drag(&r1);
                        });
                    }
                });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button(lang.text("2D 框控 ±60", "2D Box ±60"))
                        .on_hover_text(lang.text(
                            "以当前装配位为中心建立 ±60px 矩形边界框并切换为方框控制骨",
                            "Center a ±60px 2D pad around setup pose",
                        ))
                        .clicked()
                    {
                        ctrl.shape = BoneControlShape::Box;
                        if ctrl.color.is_none() {
                            ctrl.color = Some(default_control_color(BoneControlShape::Box));
                        }
                        ctrl.limits.lock_x = false;
                        ctrl.limits.lock_y = false;
                        ctrl.limits.lock_rotation = true;
                        ctrl.limits.x_range = Some([setup.x - 60.0, setup.x + 60.0]);
                        ctrl.limits.y_range = Some([setup.y - 60.0, setup.y + 60.0]);
                        instant_changed = true;
                    }
                    if ctrl.limits.is_active()
                        && ui.small_button(lang.text("清空限位", "Clear Limits")).clicked()
                    {
                        ctrl.limits = Default::default();
                        instant_changed = true;
                    }
                });
            });

            // 5. 快捷操作
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button(lang.text("+ 生成总控骨", "+ Wrap Control"))
                    .on_hover_text(lang.text(
                        "为当前选中的骨骼一键生成圆环控制骨并自动绑定 Transform 约束",
                        "Create a Circle control bone driving selected bone(s) via Transform constraint",
                    ))
                    .clicked()
                {
                    pending_wrap_transform = true;
                }
                if app.view.mode == EditorMode::Animate
                    && ui
                        .small_button(lang.text("复位至装配位", "Reset to Setup"))
                        .on_hover_text(lang.text(
                            "将控制骨姿态一键归零到 Setup 装配位",
                            "Reset bone pose to Setup rest pose",
                        ))
                        .clicked()
                {
                    pending_reset_pose = true;
                }
            });
        },
    );

    let next_ctrl = if ctrl.is_empty() { None } else { Some(ctrl) };
    if instant_changed {
        app.push_history_snapshot();
        app.document.skeleton.bones[idx].control = next_ctrl;
        app.refresh_pose();
    } else if drag_changed {
        undo.apply(ui, &mut app.document.history, &app.document.skeleton);
        app.document.skeleton.bones[idx].control = next_ctrl;
        app.refresh_pose();
    } else {
        undo.finish(ui, &mut app.document.history);
    }

    if pending_wrap_transform {
        app.add_transform_control_bone_for_selected();
    }
    if pending_reset_pose {
        app.reset_control_bone_to_setup(idx);
    }
}
