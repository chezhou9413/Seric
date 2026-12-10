// 统一 Spine 风格「+ 新建...」菜单（聚合骨骼、图像、路径点画、遮罩、碰撞框、挂点、IK、物理、路径/变换约束与控制骨）

use crate::app::{PropertyTab, SericApp};
use crate::config::keymap::ShortcutAction;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, Margin, Pos2, Rect, Stroke, Vec2};
use seric_core::Attachment;

// 统一新建菜单返回的延迟执行动作（避免在大纲虚拟滚动遍历期间就地修改骨架数组）
#[derive(Debug, Clone)]
pub enum CreateAction {
    ChildBone,
    ImportPng,
    ColorQuad,
    DrawPath { owner_bone: usize, bind_bones: Vec<usize> },
    ClippingMask,
    BoundingBox,
    PointAttachment,
    ParticleEmitter(seric_core::ParticlePreset),
    TrailEmitter(seric_core::TrailPreset),
    IkAutoTarget,
    IkManual,
    PhysicsSingle,
    PhysicsChain,
    PathConstraintExisting(usize),
    TransformConstraint,
    MasterControlBone,
    SliderControlBone { vertical: bool },
    FreeControlBone,
    SliderConstraint,
    BlendPad2D,
}

// 菜单项分组标题
fn menu_section_label(ui: &mut egui::Ui, title: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(10.0)
            .color(theme::palette().text_muted),
    );
}

// 渲染大纲底部的 Spine 风格固定「+ 新建...」操作条
pub fn show_outliner_create_footer(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let sel_bone_name = app
        .document
        .skeleton
        .bones
        .get(app.selection.selected_bone)
        .map(|b| b.name.as_str())
        .unwrap_or("-")
        .to_string();

    egui::Frame::new()
        .fill(pal.bg_header)
        .stroke(Stroke::new(1.0_f32, pal.border_dark))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // 左侧显示当前新建将挂接的目标骨骼名称
                let btn_reserve = 96.0 * pal.button_scale.clamp(0.9, 1.2);
                let label_w = (ui.available_width() - btn_reserve).max(40.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(label_w, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let txt = format!("{}: {sel_bone_name}", lang.text("目标", "Target"));
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&txt)
                                    .size(10.5)
                                    .color(pal.text_muted),
                            )
                            .truncate(),
                        )
                        .on_hover_text(txt);
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ctx = ui.ctx().clone();
                    let label = format!("+ {}   ", lang.text("新建...", "New..."));
                    let mut pending = None;
                    let resp = ui.menu_button(
                        egui::RichText::new(label)
                            .size(11.5)
                            .strong()
                            .color(pal.accent_warm),
                        |ui| {
                            pending = show_create_menu_items(app, ui, None);
                        },
                    );
                    let r = resp.response.rect;
                    // 用内置矢量下拉箭头绘制，避免字符缺字出现方块
                    let chev = Rect::from_center_size(
                        Pos2::new(r.right() - 8.5, r.center().y + 0.5),
                        Vec2::splat(9.5),
                    );
                    svg_icons::paint_svg(ui.painter(), chev, SvgIcon::ChevronDown, pal.accent_warm);

                    app.record_tutorial_target("btn_new_menu", r);
                    if let Some(act) = pending {
                        apply_create_action(app, &ctx, None, act);
                    }
                });
            });
        });
}

// 直接弹出统一「新建」菜单并立即应用点击动作（供顶部编辑菜单调用）
pub fn show_and_apply_create_menu(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    override_bone: Option<usize>,
) {
    if let Some(act) = show_create_menu_items(app, ui, override_bone) {
        apply_create_action(app, ctx, override_bone, act);
    }
}

// 渲染统一的「新建」菜单项并返回待执行动作（不在此处直接修改骨架数组）
pub fn show_create_menu_items(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    override_bone: Option<usize>,
) -> Option<CreateAction> {
    ui.set_min_width(228.0);
    let lang = app.config.language;
    let pal = theme::palette();
    let has_bones = !app.document.skeleton.bones.is_empty();
    let target_bone = override_bone
        .unwrap_or(app.selection.selected_bone)
        .min(app.document.skeleton.bones.len().saturating_sub(1));
    let mut picked: Option<CreateAction> = None;

    // 1. 骨骼与图像
    app.tutorial.any_menu_open = true;
    menu_section_label(ui, lang.text("骨骼与图像", "Bones & Images"));
    let s_add = app
        .config
        .keymap
        .get(ShortcutAction::AddChildBone)
        .map(|b| b.display());
    let bone_resp = svg_icons::svg_menu_item(
        ui,
        SvgIcon::BoneAdd,
        pal.accent_warm,
        lang.text("子骨骼", "Child Bone"),
        s_add.as_deref(),
    );
    app.record_tutorial_menu_item_target("btn_add_bone", bone_resp.rect);
    if bone_resp.clicked() {
        picked = Some(CreateAction::ChildBone);
        ui.close_menu();
    }
    if svg_icons::svg_menu_item(
        ui,
        SvgIcon::ImageAdd,
        Color32::from_rgb(94, 214, 168),
        lang.text("导入 PNG 图像...", "Import PNG Image..."),
        None,
    )
    .clicked()
    {
        picked = Some(CreateAction::ImportPng);
        ui.close_menu();
    }
    if svg_icons::svg_menu_item(
        ui,
        SvgIcon::Layers,
        Color32::from_rgb(232, 162, 82),
        lang.text("纯色面片", "Color Quad"),
        None,
    )
    .clicked()
    {
        picked = Some(CreateAction::ColorQuad);
        ui.close_menu();
    }

    ui.separator();

    // 2. 几何与辅助附件（路径进入画布直接点画，其余创建后直接选中并定位到属性/控制点）
    menu_section_label(ui, lang.text("几何与辅助附件", "Geometry & Helpers"));
    if ui
        .add_enabled_ui(has_bones, |ui| {
            svg_icons::svg_menu_item(
                ui,
                SvgIcon::Curve,
                Color32::from_rgb(76, 226, 178),
                lang.text("路径（画布点画）", "Path (Draw on Canvas)"),
                None,
            )
            .on_hover_text(lang.text(
                "在画布上逐点绘制三次贝塞尔路径（按住拖拽可拉出切线手柄，Enter 或右键完成）",
                "Draw a cubic Bezier path directly on the canvas (drag for handles, Enter/Right-click to finish)",
            ))
        })
        .inner
        .clicked()
    {
        picked = Some(CreateAction::DrawPath {
            owner_bone: target_bone,
            bind_bones: Vec::new(),
        });
        ui.close_menu();
    }
    if svg_icons::svg_menu_item(
        ui,
        SvgIcon::MeshGrid,
        Color32::from_rgb(228, 134, 198),
        lang.text("裁剪遮罩", "Clipping Mask"),
        None,
    )
    .clicked()
    {
        picked = Some(CreateAction::ClippingMask);
        ui.close_menu();
    }
    let bbox_resp = svg_icons::svg_menu_item(
        ui,
        SvgIcon::MeshGrid,
        Color32::from_rgb(82, 222, 128),
        lang.text("碰撞框", "Bounding Box"),
        None,
    );
    app.record_tutorial_menu_item_target("btn_add_bbox", bbox_resp.rect);
    if bbox_resp.clicked() {
        picked = Some(CreateAction::BoundingBox);
        ui.close_menu();
    }
    let pt_resp = svg_icons::svg_menu_item(
        ui,
        SvgIcon::Crosshair,
        Color32::from_rgb(248, 204, 86),
        lang.text("挂点", "Point Attachment"),
        None,
    );
    app.record_tutorial_menu_item_target("btn_add_point", pt_resp.rect);
    if pt_resp.clicked() {
        picked = Some(CreateAction::PointAttachment);
        ui.close_menu();
    }
    let ptl_menu_resp = ui.menu_button(
        egui::RichText::new(format!("     {}", lang.text("粒子发射器（内置导出）", "Particle Emitter")))
            .color(theme::ink_color(Color32::from_rgb(255, 168, 76))),
        |ui| {
            ui.set_min_width(180.0);
            for (preset, lbl_zh, lbl_en, col) in [
                (seric_core::ParticlePreset::Sparks, "火星 / 火花 (Sparks)", "Sparks", Color32::from_rgb(255, 152, 68)),
                (seric_core::ParticlePreset::GlowDust, "星芒光尘 (Glow Dust)", "Glow Dust", Color32::from_rgb(96, 218, 255)),
                (seric_core::ParticlePreset::Smoke, "轻烟雾气 (Smoke)", "Smoke", Color32::from_rgb(168, 178, 196)),
                (seric_core::ParticlePreset::Petals, "飘落花瓣 (Petals)", "Petals", Color32::from_rgb(248, 138, 186)),
                (seric_core::ParticlePreset::BurstRing, "能量爆发环 (Burst Ring)", "Burst Ring", Color32::from_rgb(248, 206, 86)),
                (seric_core::ParticlePreset::MagicTrail, "魔法移动拖尾 (Magic Trail)", "Magic Trail", Color32::from_rgb(186, 138, 255)),
            ] {
                let item = svg_icons::svg_menu_item(ui, SvgIcon::Particle, col, lang.text(lbl_zh, lbl_en), None);
                if preset == seric_core::ParticlePreset::Sparks {
                    app.record_tutorial_menu_item_target("menu_sparks", item.rect.intersect(ui.clip_rect()));
                }
                if item.clicked() {
                    picked = Some(CreateAction::ParticleEmitter(preset));
                    ui.close_menu();
                }
            }
        },
    );
    let ptl_icon_rect = Rect::from_center_size(
        Pos2::new(
            ptl_menu_resp.response.rect.left() + 13.5,
            ptl_menu_resp.response.rect.center().y,
        ),
        Vec2::splat(13.5 * theme::palette().button_scale.clamp(0.85, 1.25)),
    );
    svg_icons::paint_svg(
        ui.painter(),
        ptl_icon_rect,
        SvgIcon::Particle,
        Color32::from_rgb(255, 162, 72),
    );
    app.record_tutorial_menu_item_target("btn_add_particle", ptl_menu_resp.response.rect);

    let tr_menu_resp = ui.menu_button(
        egui::RichText::new(format!("     {}", lang.text("刀光与丝带拖尾（内置导出）", "Ribbon & Trail")))
            .color(theme::ink_color(Color32::from_rgb(86, 204, 255))),
        |ui| {
            ui.set_min_width(184.0);
            for (preset, lbl_zh, lbl_en, col) in [
                (seric_core::TrailPreset::SwordSlash, "弯月刀光 (Sword Slash)", "Sword Slash", Color32::from_rgb(86, 206, 255)),
                (seric_core::TrailPreset::SilkRibbon, "飘逸丝带 (Silk Ribbon)", "Silk Ribbon", Color32::from_rgb(248, 138, 186)),
                (seric_core::TrailPreset::EnergyArc, "奥术弧光 (Energy Arc)", "Energy Arc", Color32::from_rgb(255, 178, 72)),
                (seric_core::TrailPreset::CometFlame, "流星尾焰 (Comet Flame)", "Comet Flame", Color32::from_rgb(255, 118, 62)),
            ] {
                let item = svg_icons::svg_menu_item(ui, SvgIcon::Trail, col, lang.text(lbl_zh, lbl_en), None);
                if preset == seric_core::TrailPreset::SwordSlash {
                    app.record_tutorial_menu_item_target("menu_sword_slash", item.rect.intersect(ui.clip_rect()));
                }
                if item.clicked() {
                    picked = Some(CreateAction::TrailEmitter(preset));
                    ui.close_menu();
                }
            }
        },
    );
    let tr_icon_rect = Rect::from_center_size(
        Pos2::new(
            tr_menu_resp.response.rect.left() + 13.5,
            tr_menu_resp.response.rect.center().y,
        ),
        Vec2::splat(13.5 * theme::palette().button_scale.clamp(0.85, 1.25)),
    );
    svg_icons::paint_svg(
        ui.painter(),
        tr_icon_rect,
        SvgIcon::Trail,
        Color32::from_rgb(86, 204, 255),
    );
    app.record_tutorial_menu_item_target("btn_add_trail", tr_menu_resp.response.rect);

    ui.separator();

    // 3. 约束与控制骨
    menu_section_label(ui, lang.text("约束与控制", "Constraints & Controls"));
    let ik_auto_resp = ui
        .add_enabled_ui(has_bones, |ui| {
            svg_icons::svg_menu_item(
                ui,
                SvgIcon::Ik,
                Color32::from_rgb(76, 232, 208),
                lang.text("IK 约束（自动生成目标骨）", "IK Constraint (Auto Target)"),
                None,
            )
        })
        .inner;
    app.record_tutorial_menu_item_target("btn_create_ik", ik_auto_resp.rect);
    if ik_auto_resp.clicked() {
        picked = Some(CreateAction::IkAutoTarget);
        ui.close_menu();
    }
    let ik_man_resp = ui
        .add_enabled_ui(has_bones, |ui| {
            svg_icons::svg_menu_item(
                ui,
                SvgIcon::Ik,
                Color32::from_rgb(76, 212, 198),
                lang.text("IK 约束（手动绑定）", "IK Constraint (Manual)"),
                None,
            )
        })
        .inner;
    app.record_tutorial_menu_item_target("manual_ik", ik_man_resp.rect);
    if ik_man_resp.clicked() {
        picked = Some(CreateAction::IkManual);
        ui.close_menu();
    }

    let can_single_phy = has_bones && !app.has_physics_on_bone(target_bone);
    let single_phy_resp = ui
        .add_enabled_ui(can_single_phy, |ui| {
            svg_icons::svg_menu_item(
                ui,
                SvgIcon::Physics,
                Color32::from_rgb(112, 186, 255),
                lang.text("物理约束（单骨）", "Physics (Single Bone)"),
                None,
            )
        })
        .inner;
    app.record_tutorial_menu_item_target("single_physics", single_phy_resp.rect);
    if single_phy_resp.clicked() {
        picked = Some(CreateAction::PhysicsSingle);
        ui.close_menu();
    }
    if ui
        .add_enabled_ui(has_bones, |ui| {
            svg_icons::svg_menu_item(
                ui,
                SvgIcon::Chain,
                Color32::from_rgb(86, 166, 248),
                lang.text("物理链（当前骨及子链）", "Physics Chain (Subtree)"),
                None,
            )
        })
        .inner
        .clicked()
    {
        picked = Some(CreateAction::PhysicsChain);
        ui.close_menu();
    }

    // 路径约束：有已有路径时支持一步选路径或画新路径并绑定；无路径时直接进入画布画路径并绑定
    let existing_paths: Vec<(usize, String)> = app
        .document
        .skeleton
        .slots
        .iter()
        .enumerate()
        .filter_map(|(si, s)| {
            matches!(s.attachment, Some(Attachment::Path(_))).then(|| (si, s.name.clone()))
        })
        .collect();
    let bind_bones: Vec<usize> = if let Some(b) = override_bone {
        vec![b]
    } else if !app.selection.selected_bones.is_empty() {
        app.selection.selected_bones.clone()
    } else {
        vec![target_bone]
    };
    if existing_paths.is_empty() {
        let path_c_resp = ui
            .add_enabled_ui(has_bones, |ui| {
                svg_icons::svg_menu_item(
                    ui,
                    SvgIcon::Curve,
                    Color32::from_rgb(96, 224, 186),
                    lang.text("路径约束（画路径并绑定）", "Path Constraint (Draw & Bind)"),
                    None,
                )
            })
            .inner;
        app.record_tutorial_menu_item_target("btn_add_path_constraint", path_c_resp.rect);
        if path_c_resp.clicked() {
            picked = Some(CreateAction::DrawPath {
                owner_bone: 0,
                bind_bones,
            });
            ui.close_menu();
        }
    } else {
        let sub = ui.menu_button(lang.text("路径约束", "Path Constraint"), |ui| {
            ui.set_min_width(196.0);
            for (si, pname) in &existing_paths {
                if svg_icons::svg_menu_item(
                    ui,
                    SvgIcon::Curve,
                    Color32::from_rgb(96, 224, 186),
                    &format!("{}「{pname}」", lang.text("绑定到", "Bind to")),
                    None,
                )
                .clicked()
                {
                    picked = Some(CreateAction::PathConstraintExisting(*si));
                    ui.close_menu();
                }
            }
            ui.separator();
            if svg_icons::svg_menu_item(
                ui,
                SvgIcon::Plus,
                pal.accent_warm,
                lang.text("画布新画路径并绑定...", "Draw New Path & Bind..."),
                None,
            )
            .clicked()
            {
                picked = Some(CreateAction::DrawPath {
                    owner_bone: 0,
                    bind_bones: bind_bones.clone(),
                });
                ui.close_menu();
            }
        });
        app.record_tutorial_menu_item_target("btn_add_path_constraint", sub.response.rect);
    }

    if ui
        .add_enabled_ui(has_bones, |ui| {
            svg_icons::svg_menu_item(
                ui,
                SvgIcon::Link,
                pal.accent_warm,
                lang.text("变换约束 (Transform)", "Transform Constraint"),
                None,
            )
        })
        .inner
        .clicked()
    {
        picked = Some(CreateAction::TransformConstraint);
        ui.close_menu();
    }

    ui.menu_button(lang.text("滑块与控制骨", "Sliders & Control Bones"), |ui| {
        ui.set_min_width(196.0);
        if svg_icons::svg_menu_item(
            ui,
            SvgIcon::Crosshair,
            pal.accent_warm,
            lang.text("总控骨 (Transform 联动)", "Master Control Bone"),
            None,
        )
        .clicked()
        {
            picked = Some(CreateAction::MasterControlBone);
            ui.close_menu();
        }
        if svg_icons::svg_menu_item(
            ui,
            SvgIcon::Crosshair,
            Color32::from_rgb(104, 198, 252),
            lang.text("横向滑块控制骨", "Horizontal Slider Bone"),
            None,
        )
        .clicked()
        {
            picked = Some(CreateAction::SliderControlBone { vertical: false });
            ui.close_menu();
        }
        if svg_icons::svg_menu_item(
            ui,
            SvgIcon::Crosshair,
            Color32::from_rgb(104, 198, 252),
            lang.text("竖向滑块控制骨", "Vertical Slider Bone"),
            None,
        )
        .clicked()
        {
            picked = Some(CreateAction::SliderControlBone { vertical: true });
            ui.close_menu();
        }
        if svg_icons::svg_menu_item(
            ui,
            SvgIcon::Crosshair,
            Color32::from_rgb(184, 136, 252),
            lang.text("自由控制骨", "Free Control Bone"),
            None,
        )
        .clicked()
        {
            picked = Some(CreateAction::FreeControlBone);
            ui.close_menu();
        }
        ui.separator();
        if svg_icons::svg_menu_item(
            ui,
            SvgIcon::Link,
            pal.text_primary,
            lang.text("纯滑块 / 属性驱动约束", "Slider / Property Driver"),
            None,
        )
        .clicked()
        {
            picked = Some(CreateAction::SliderConstraint);
            ui.close_menu();
        }
        let bp_item = svg_icons::svg_menu_item(
            ui,
            SvgIcon::BlendPad,
            Color32::from_rgb(96, 212, 255),
            lang.text("2.5D 姿态混合盘 (5点转向)", "2.5D Pose Blend Pad"),
            None,
        );
        app.record_tutorial_menu_item_target("btn_add_blend_pad", bp_item.rect);
        if bp_item.clicked() {
            picked = Some(CreateAction::BlendPad2D);
            ui.close_menu();
        }
    });

    picked
}

// 执行选中的新建动作，并自动切入对应编辑态或属性面板
pub fn apply_create_action(
    app: &mut SericApp,
    ctx: &egui::Context,
    override_bone: Option<usize>,
    action: CreateAction,
) {
    if let Some(b) = override_bone
        && b < app.document.skeleton.bones.len()
        && app.selection.selected_bone != b
    {
        app.select_single_bone(b);
    }
    match action {
        CreateAction::ChildBone => app.add_child_bone(),
        CreateAction::ImportPng => app.import_png_dialog(ctx),
        CreateAction::ColorQuad => {
            app.add_color_slot_to_selected_bone();
            app.panels.prop_tab = PropertyTab::Slot;
        }
        CreateAction::DrawPath { owner_bone, bind_bones } => {
            app.begin_path_draw(owner_bone, bind_bones);
        }
        CreateAction::ClippingMask => {
            app.add_clipping_slot_to_selected_bone();
            app.mesh.special_selected_point = Some((0, 0));
            app.panels.prop_tab = PropertyTab::Slot;
        }
        CreateAction::BoundingBox => {
            app.add_bounding_box_slot_to_selected_bone();
            app.mesh.special_selected_point = app.selection.selected_slot.map(|si| (si, 0));
            app.panels.prop_tab = PropertyTab::Slot;
        }
        CreateAction::PointAttachment => {
            app.add_point_slot_to_selected_bone();
            app.panels.prop_tab = PropertyTab::Slot;
        }
        CreateAction::ParticleEmitter(preset) => {
            app.add_particle_slot_to_selected_bone(preset);
            app.panels.prop_tab = PropertyTab::Slot;
        }
        CreateAction::TrailEmitter(preset) => {
            app.add_trail_slot_to_selected_bone(preset);
            app.panels.prop_tab = PropertyTab::Slot;
        }
        CreateAction::IkAutoTarget => {
            app.add_ik_with_target_bone();
            app.physics.active_ik_constraint =
                app.document.skeleton.constraints.len().checked_sub(1);
            app.panels.prop_tab = PropertyTab::Ik;
        }
        CreateAction::IkManual => app.add_manual_ik_for_selected(),
        CreateAction::PhysicsSingle => app.add_single_physics_for_selected(),
        CreateAction::PhysicsChain => {
            let before = app.document.skeleton.constraints.len();
            app.add_physics_chain_from_selected();
            if app.document.skeleton.constraints.len() > before {
                app.physics.active_physics_constraint = Some(before);
            }
            app.panels.prop_tab = PropertyTab::Physics;
        }
        CreateAction::PathConstraintExisting(slot_idx) => {
            app.add_path_constraint_for_slot(slot_idx);
        }
        CreateAction::TransformConstraint => app.add_transform_constraint_for_selected(),
        CreateAction::MasterControlBone => {
            app.add_transform_control_bone_for_selected();
            app.panels.prop_tab = PropertyTab::Rig;
        }
        CreateAction::SliderControlBone { vertical } => {
            app.add_slider_control_bone(vertical);
            app.panels.prop_tab = PropertyTab::Rig;
        }
        CreateAction::FreeControlBone => {
            app.add_free_control_bone(seric_core::BoneControlShape::Diamond);
            app.panels.prop_tab = PropertyTab::Bone;
        }
        CreateAction::SliderConstraint => app.add_slider_constraint_for_selected(),
        CreateAction::BlendPad2D => {
            crate::ui::blend_pad_panel::create_new_blend_pad(app, true);
            app.panels.prop_tab = PropertyTab::Rig;
        }
    }
}
