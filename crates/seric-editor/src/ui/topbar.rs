// 顶部菜单栏、模式切换与底部状态栏

use crate::app::{AppScreen, EditorMode, FlipAxis, PropertyTab, SericApp, WorkMode};
use crate::config::dock::{DockPreset, EditorAreaKind};
use crate::config::i18n;
use crate::config::keymap::ShortcutAction;
use crate::pages::export_page::ExportTarget;
use crate::pages::preferences::PrefCategory;
use crate::pages::texture_packer_ui::TextureToolTab;
use crate::ui::icons::{self, Icon};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use crate::app::templates::build_demo_full;

//菜单、工作模式和常用窗口入口。
pub fn show_topbar(app: &mut SericApp, ctx: &egui::Context) {
    let lang = app.config.language;
    let pal = theme::palette();

    egui::TopBottomPanel::top("seric_topbar")
        .frame(
            egui::Frame::new()
                .fill(pal.bg_header)
                .inner_margin(Margin::symmetric(8, 4))
                .stroke(Stroke::new(1.0_f32, pal.border_dark)),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().button_padding = egui::Vec2::new(7.0, 3.0);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                icons::icon_inline(ui, Icon::SericLogo, 17.0, theme::palette().accent_warm);
                ui.strong(egui::RichText::new(lang.text("丝线", "Seric")).size(pal.font_size + 0.5));
                ui.add_space(7.0);
                ui.separator();

                // 文件菜单（全项配备 SVG 矢量图标与右对齐快捷键）
                let file_menu_resp = ui.menu_button(lang.text("文件", "File"), |ui| {
                    app.tutorial.any_menu_open = true;
                    ui.set_min_width(226.0);
                    let sc = |app: &SericApp, act: ShortcutAction| -> Option<String> {
                        app.config.keymap.get(act).map(|b| b.display())
                    };
                    if svg_icons::svg_menu_item(ui, SvgIcon::Export, theme::palette().accent_warm, lang.text("导出中心...", "Export Studio..."), None).clicked() {
                        app.open_export_window();
                        ui.close_menu();
                    }
                    ui.separator();
                    let s_open = sc(app, ShortcutAction::OpenProject);
                    if svg_icons::svg_menu_item(ui, SvgIcon::FolderOpen, Color32::from_rgb(240, 196, 88), lang.text("打开工程 (.seric)...", "Open Project (.seric)..."), s_open.as_deref()).clicked() {
                        ui.close_menu();
                        app.open_seric_dialog(ctx);
                    }
                    let s_save = sc(app, ShortcutAction::SaveProject);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Save, Color32::from_rgb(104, 188, 248), lang.text("保存工程 (.seric)...", "Save Project (.seric)..."), s_save.as_deref()).clicked() {
                        ui.close_menu();
                        app.save_seric_dialog();
                        crate::app::SericApp::reset_focus_after_dialog(ctx);
                    }
                    let s_as = sc(app, ShortcutAction::SaveAs);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Save, Color32::from_rgb(104, 188, 248), lang.text("另存为...", "Save As..."), s_as.as_deref()).clicked() {
                        ui.close_menu();
                        app.save_as_dialog();
                        crate::app::SericApp::reset_focus_after_dialog(ctx);
                    }
                    if app.backup.workspace.is_some() {
                        let label = if app.backup.using_project_layout {
                            lang.text("返回本机布局", "Restore local layout")
                        } else {
                            lang.text("使用工程布局", "Use project layout")
                        };
                        if ui.button(label).clicked() {
                            ui.close_menu();
                            app.toggle_project_workspace();
                        }
                    }
                    let s_pkg = sc(app, ShortcutAction::ExportPackage);
                    if svg_icons::svg_menu_item(ui, SvgIcon::PackageOut, theme::palette().accent_warm, lang.text("导出单文件工程 (.seric)...", "Export Single-File (.seric)..."), s_pkg.as_deref()).clicked() {
                        ui.close_menu();
                        app.export_project_package_dialog();
                        crate::app::SericApp::reset_focus_after_dialog(ctx);
                    }
                    ui.separator();
                    if svg_icons::svg_menu_item(ui, SvgIcon::ImageAdd, Color32::from_rgb(94, 214, 168), lang.text("导入 PNG 贴图...", "Import PNG..."), None).clicked() {
                        ui.close_menu();
                        app.import_png_dialog(ctx);
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Layers, Color32::from_rgb(112, 166, 250), lang.text("导入 PSD 图层...", "Import PSD..."), None).clicked() {
                        ui.close_menu();
                        app.import_psd_dialog(ctx);
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Layers, Color32::from_rgb(76, 224, 198), lang.text("PSD 增量合并（保留绑定与动画）...", "Incremental Merge PSD..."), None).clicked() {
                        ui.close_menu();
                        let prev_rev = app.document.history.revision();
                        app.merge_psd_dialog(ctx);
                        if app.document.history.revision() != prev_rev {
                            app.panels.screen = AppScreen::Editor;
                        }
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::PackageIn, Color32::from_rgb(142, 192, 245), lang.text("场景：导入附加骨架...", "Scene: Import Extra Skeleton..."), None).clicked() {
                        ui.close_menu();
                        app.import_secondary_skeleton_dialog(ctx);
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Dragon, Color32::from_rgb(240, 134, 92), lang.text("导入骨骼 (*_ske.json)...", "Import Skeleton (*_ske.json)..."), None).clicked() {
                        ui.close_menu();
                        app.import_dragonbones_dialog(ctx);
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Spine, Color32::from_rgb(184, 136, 252), lang.text("导入骨骼 (.json/.skel)...", "Import Skeleton (.json/.skel)..."), None).clicked() {
                        ui.close_menu();
                        app.import_spine_dialog(ctx);
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Layers, Color32::from_rgb(112, 214, 255), lang.text("导入立绘模型 (.model3.json/.moc3)...", "Import Model (.model3.json/.moc3)..."), None).clicked() {
                        ui.close_menu();
                        app.import_live2d_dialog(ctx);
                    }
                    ui.separator();
                    if svg_icons::svg_menu_item(ui, SvgIcon::Film, Color32::from_rgb(238, 126, 162), lang.text("导出 GIF 动图...", "Export GIF..."), None).clicked() {
                        app.open_export_window_for(ExportTarget::AnimatedGif);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Sequence, Color32::from_rgb(108, 218, 212), lang.text("导出 PNG 序列帧...", "Export PNG Sequence..."), None).clicked() {
                        app.open_export_window_for(ExportTarget::PngSequence);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Film, Color32::from_rgb(142, 178, 252), lang.text("导出视频 (.mp4/.webm/.avi)...", "Export Video..."), None).clicked() {
                        app.open_export_window_for(ExportTarget::Video);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Globe, Color32::from_rgb(96, 224, 178), lang.text("导出交互式 HTML5 预览...", "Export HTML5 Player..."), None).clicked() {
                        app.open_export_window_for(ExportTarget::Html5Player);
                        ui.close_menu();
                    }
                    ui.separator();
                    let s_srb = sc(app, ShortcutAction::ExportSrb);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Binary, theme::palette().accent_warm, lang.text("导出 .srb 二进制...", "Export .srb..."), s_srb.as_deref()).clicked() {
                        app.open_export_window_for(ExportTarget::SrbBinary);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Spine, Color32::from_rgb(184, 136, 252), lang.text("导出通用骨骼 4.3 (.json/.skel)...", "Export Skeleton 4.3 (.json/.skel)..."), None).clicked() {
                        app.open_export_window_for(ExportTarget::SpineJson);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::CheckFile, Color32::from_rgb(112, 224, 152), lang.text("验读 .srb 二进制...", "Inspect .srb..."), None).clicked() {
                        app.load_srb_dialog(ctx);
                        ui.close_menu();
                    }
                    ui.separator();
                    if svg_icons::svg_menu_item(ui, SvgIcon::Reset, theme::palette().text_muted, lang.text("重置内置演示", "Reset Demo"), None).clicked() {
                        let demo = build_demo_full();
                        app.replace_skeleton(
                            ctx,
                            demo,
                            lang.text("已重置为内置演示工程", "Reset to built-in demo").to_string(),
                        );
                        ui.close_menu();
                    }
                });
                app.record_tutorial_target("topbar_file", file_menu_resp.response.rect);

                // 编辑菜单
                let edit_menu_resp = ui.menu_button(lang.text("编辑", "Edit"), |ui| {
                    app.tutorial.any_menu_open = true;
                    ui.set_min_width(196.0);
                    let sc = |app: &SericApp, act: ShortcutAction| -> Option<String> {
                        app.config.keymap.get(act).map(|b| b.display())
                    };
                    let s_undo = sc(app, ShortcutAction::Undo);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Undo, theme::palette().text_primary, lang.text("撤销", "Undo"), s_undo.as_deref()).clicked() {
                        app.undo();
                        ui.close_menu();
                    }
                    let s_redo = sc(app, ShortcutAction::Redo);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Redo, theme::palette().text_primary, lang.text("重做", "Redo"), s_redo.as_deref()).clicked() {
                        app.redo();
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button(lang.text("新建", "New"), |ui| {
                        super::create_menu::show_and_apply_create_menu(app, ui, ctx, None);
                    });
                    let s_ext = sc(app, ShortcutAction::ExtrudeBone);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Bone, theme::palette().accent_warm, lang.text("挤出子骨骼", "Extrude Bone"), s_ext.as_deref()).clicked() {
                        app.begin_bone_extrude();
                        ui.close_menu();
                    }
                    let s_sub = sc(app, ShortcutAction::SubdivideMesh);
                    if svg_icons::svg_menu_item(ui, SvgIcon::MeshGrid, theme::palette().accent_primary, lang.text("细分（网格 / 骨骼）", "Subdivide (Mesh / Bone)"), s_sub.as_deref()).clicked() {
                        if app.work_mode() == WorkMode::MeshEdit || app.is_slot_focused_in_setup() {
                            app.begin_mesh_subdivide(false);
                        } else {
                            app.begin_bone_subdivide();
                        }
                        ui.close_menu();
                    }
                    let s_unsub = sc(app, ShortcutAction::Unsubdivide);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Reset, theme::palette().text_primary, lang.text("反细分 / 溶解（网格 / 骨骼）", "Unsubdivide / Dissolve"), s_unsub.as_deref()).clicked() {
                        if app.work_mode() == WorkMode::MeshEdit || app.is_slot_focused_in_setup() {
                            app.unsubdivide_selected_mesh();
                        } else {
                            app.dissolve_selected_bones();
                        }
                        ui.close_menu();
                    }
                    let s_mk_bone = sc(app, ShortcutAction::CreateBoneFromSlot);
                    if svg_icons::svg_menu_item(ui, SvgIcon::ImageAdd, Color32::from_rgb(94, 214, 168), lang.text("为选中图片创建匹配骨骼", "Create Bone from Image"), s_mk_bone.as_deref()).clicked() {
                        app.create_bones_for_selected_slots();
                        ui.close_menu();
                    }
                    ui.separator();
                    let s_dup = sc(app, ShortcutAction::DuplicateSelected);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Copy, theme::palette().accent_warm, lang.text("复制副本（骨骼 / 图像）", "Duplicate Selected"), s_dup.as_deref()).clicked() {
                        if app.is_slot_focused_in_setup() {
                            if app.duplicate_selected_slots_in_place() > 0 {
                                crate::ui::viewport::modal_transform::begin_modal_transform(
                                    app,
                                    crate::app::TransformTool::Move,
                                    ctx,
                                );
                            }
                        } else if app.duplicate_selected_bones_in_place() > 0 {
                            crate::ui::viewport::modal_transform::begin_modal_transform(
                                app,
                                crate::app::TransformTool::Move,
                                ctx,
                            );
                        }
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Copy, theme::palette().text_primary, lang.text("复制（骨骼含图 / 图像）", "Copy Bone / Image"), Some("Setup Ctrl+C")).clicked() {
                        if app.is_slot_focused_in_setup() {
                            app.copy_selected_slots();
                        } else {
                            app.copy_selected_bones();
                        }
                        ui.close_menu();
                    }
                    let has_any_clip = !app.document.bone_clipboard.nodes.is_empty()
                        || !app.document.slot_clipboard.slots.is_empty();
                    if ui
                        .add_enabled_ui(has_any_clip, |ui| {
                            svg_icons::svg_menu_item(ui, SvgIcon::Paste, theme::palette().text_primary, lang.text("粘贴（骨骼 / 图像）", "Paste Bone / Image"), Some("Setup Ctrl+V"))
                        })
                        .inner
                        .clicked()
                    {
                        if app.is_slot_focused_in_setup() && !app.document.slot_clipboard.slots.is_empty() {
                            app.paste_copied_slots();
                        } else if !app.document.bone_clipboard.nodes.is_empty() {
                            app.paste_copied_bones();
                        } else {
                            app.paste_copied_slots();
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    let slot_mode = app.is_slot_focused_in_setup();
                    let can_mirror = slot_mode || app.selection.selected_bones.iter().any(|&b| b > 0);
                    if ui
                        .add_enabled_ui(can_mirror, |ui| {
                            svg_icons::svg_menu_item(ui, SvgIcon::Sync, theme::palette().accent_primary, lang.text("水平镜像复制", "Mirror Horizontally"), None)
                        })
                        .inner
                        .clicked()
                    {
                        if slot_mode {
                            app.mirror_selected_slots(FlipAxis::Horizontal);
                        } else {
                            app.mirror_selected_bones(FlipAxis::Horizontal);
                        }
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled_ui(can_mirror, |ui| {
                            svg_icons::svg_menu_item(ui, SvgIcon::Sync, theme::palette().accent_primary, lang.text("垂直镜像复制", "Mirror Vertically"), None)
                        })
                        .inner
                        .clicked()
                    {
                        if slot_mode {
                            app.mirror_selected_slots(FlipAxis::Vertical);
                        } else {
                            app.mirror_selected_bones(FlipAxis::Vertical);
                        }
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Reset, theme::palette().accent_warm, lang.text("水平翻转骨骼", "Flip Bones Horizontally"), None).clicked() {
                        app.flip_selected_bones(FlipAxis::Horizontal);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Reset, theme::palette().accent_warm, lang.text("垂直翻转骨骼", "Flip Bones Vertically"), None).clicked() {
                        app.flip_selected_bones(FlipAxis::Vertical);
                        ui.close_menu();
                    }
                    ui.separator();
                    if svg_icons::svg_menu_item(ui, SvgIcon::Filter, theme::palette().accent_primary, lang.text("批量查找与替换命名...", "Find & Replace Names..."), None).clicked() {
                        app.panels.show_find_replace_window = true;
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Reload, theme::palette().accent_warm, lang.text("立即刷新全部外部贴图", "Reload All External Textures"), None).clicked() {
                        crate::app::asset_watch::reload_all_external_textures(app);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_checkbox(ui, SvgIcon::Sync, theme::palette().accent_primary, &mut app.config.auto_reload_textures, lang.text("外部贴图改动自动热重载", "Auto Hot-Reload Textures")) {
                        app.save_config();
                    }
                    ui.separator();
                    let s_del = sc(app, ShortcutAction::DeleteBone);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Trash, theme::AUTO_KEY_RED, lang.text("删除选中", "Delete Selected"), s_del.as_deref()).clicked() {
                        if app.work_mode() == WorkMode::MeshEdit {
                            app.remove_selected_mesh_vertex();
                        } else if app.view.mode == EditorMode::Setup && app.is_slot_focused_in_setup() {
                            app.delete_selected_slots();
                        } else {
                            app.delete_selected_bone();
                        }
                        ui.close_menu();
                    }
                });
                app.record_tutorial_target("topbar_edit", edit_menu_resp.response.rect);

                // 工具菜单（纹理打包器 / 解包器 / 快捷图集打包 / 曲线编辑器 / 导出中心）
                let tools_menu = ui.menu_button(lang.text("工具", "Tools"), |ui| {
                    app.tutorial.any_menu_open = true;
                    ui.set_min_width(218.0);
                    if svg_icons::svg_menu_item(ui, SvgIcon::AtlasPack, theme::palette().accent_primary, lang.text("纹理打包器 (Packer)...", "Texture Packer..."), None).clicked() {
                        app.open_texture_tool(TextureToolTab::Packer);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::AtlasUnpack, theme::palette().accent_warm, lang.text("纹理解包器 (Unpacker)...", "Texture Unpacker..."), None).clicked() {
                        app.open_texture_tool(TextureToolTab::Unpacker);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::PackageOut, Color32::from_rgb(104, 188, 248), lang.text("当前骨架一键合图集...", "Pack Project Atlas..."), None).clicked() {
                        app.pack_atlas_dialog(ctx);
                        ui.close_menu();
                    }
                    ui.separator();
                    let bp_item = svg_icons::svg_menu_item(ui, SvgIcon::BlendPad, Color32::from_rgb(96, 212, 255), lang.text("2.5D 姿态混合盘...", "2.5D Pose Blend Pad..."), None);
                    app.record_tutorial_menu_item_target("btn_open_blend_pad", bp_item.rect);
                    if bp_item.clicked() {
                        app.panels.show_blend_pad_window = true;
                        ui.close_menu();
                    }
                    let sm_item = svg_icons::svg_menu_item(ui, SvgIcon::StateMachine, Color32::from_rgb(76, 218, 152), lang.text("动画状态机与试玩台...", "State Machine & Playtest..."), None);
                    app.record_tutorial_menu_item_target("btn_open_state_machine", sm_item.rect);
                    if sm_item.clicked() {
                        app.panels.show_state_machine_window = true;
                        ui.close_menu();
                    }
                    let rt_item = svg_icons::svg_menu_item(ui, SvgIcon::Retarget, theme::palette().accent_warm, lang.text("跨骨架动作重定向...", "Animation Retargeting..."), None);
                    app.record_tutorial_menu_item_target("btn_open_retarget", rt_item.rect);
                    if rt_item.clicked() {
                        app.panels.show_retarget_window = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    let s_curve = app.config.keymap.get(ShortcutAction::ToggleGraphEditor).map(|b| b.display());
                    if svg_icons::svg_menu_item(ui, SvgIcon::Curve, theme::palette().accent_primary, lang.text("曲线编辑器...", "Curve Editor..."), s_curve.as_deref()).clicked() {
                        app.toggle_curve_window();
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Export, theme::palette().accent_warm, lang.text("导出中心...", "Export Studio..."), None).clicked() {
                        app.open_export_window();
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::CheckFile, Color32::from_rgb(92, 218, 156), lang.text("工程诊断与一键修复...", "Project Diagnostics..."), None).clicked() {
                        app.open_diagnostics_window();
                        ui.close_menu();
                    }
                });

                // 视图菜单（全项 SVG 图标 + 停靠面板开关 + Blender 风格布局预设）
                app.record_tutorial_target("topbar_tools", tools_menu.response.rect);
                ui.menu_button(lang.text("视图", "View"), |ui| {
                    app.tutorial.any_menu_open = true;
                    ui.set_min_width(226.0);
                    let mut changed = false;
                    {
                        let p = app.active_page_mut();
                        let tree = p.ensure_dock_layout();
                        let mut has_out = tree.contains_kind(EditorAreaKind::Outliner);
                        let mut has_prop = tree.contains_kind(EditorAreaKind::Properties);
                        let mut has_con = tree.contains_kind(EditorAreaKind::Constraints);
                        let mut has_tl = tree.contains_kind(EditorAreaKind::Timeline);
                        let mut has_curve = tree.contains_kind(EditorAreaKind::CurveEditor);
                        let mut has_plg = tree.contains_kind(EditorAreaKind::Plugins);

                        if svg_icons::svg_menu_checkbox(ui, SvgIcon::PanelTree, theme::palette().accent_primary, &mut has_out, lang.text("层级树 (Outliner)", "Outliner")) {
                            tree.toggle_kind(EditorAreaKind::Outliner, has_out);
                            changed = true;
                        }
                        if svg_icons::svg_menu_checkbox(ui, SvgIcon::PanelProps, theme::palette().accent_warm, &mut has_prop, lang.text("属性面板 (Properties)", "Properties")) {
                            tree.toggle_kind(EditorAreaKind::Properties, has_prop);
                            changed = true;
                        }
                        if svg_icons::svg_menu_checkbox(ui, SvgIcon::Link, Color32::from_rgb(76, 232, 208), &mut has_con, lang.text("独立约束专板 (IK/物理/路径)", "Constraints Panel")) {
                            tree.toggle_kind(EditorAreaKind::Constraints, has_con);
                            changed = true;
                        }
                        if svg_icons::svg_menu_checkbox(ui, SvgIcon::PanelTimeline, theme::palette().accent_primary, &mut has_tl, lang.text("时间轴摄影表", "Timeline")) {
                            tree.toggle_kind(EditorAreaKind::Timeline, has_tl);
                            changed = true;
                        }
                        if svg_icons::svg_menu_checkbox(ui, SvgIcon::Curve, Color32::from_rgb(184, 136, 252), &mut has_curve, lang.text("内嵌曲线编辑器", "Docked Curve Editor")) {
                            tree.toggle_kind(EditorAreaKind::CurveEditor, has_curve);
                            changed = true;
                        }
                        if svg_icons::svg_menu_checkbox(ui, SvgIcon::Plugin, Color32::from_rgb(184, 136, 252), &mut has_plg, lang.text("插件面板", "Plugin Panel")) {
                            tree.toggle_kind(EditorAreaKind::Plugins, has_plg);
                            changed = true;
                        }
                        p.sync_flags_from_dock();
                        changed |= svg_icons::svg_menu_checkbox(ui, SvgIcon::Toolbar, theme::palette().text_primary, &mut p.show_toolbar, lang.text("视口工具栏", "Viewport Toolbar"));
                    }
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::Curve, theme::palette().accent_primary, &mut app.document.curve_editor.open_window, lang.text("独立曲线浮窗", "Floating Curve Window"));

                    ui.separator();
                    let is_animate = app.work_mode() == WorkMode::Animate;
                    ui.menu_button(lang.text("界面排版预设 (可自由拆分/合并)", "Layout Presets (Split / Merge)"), |ui| {
                        ui.set_min_width(248.0);
                        for preset in DockPreset::ALL {
                            if ui.button(preset.label(lang)).clicked() {
                                app.active_page_mut().apply_dock_preset_for_mode(preset, is_animate);
                                changed = true;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if svg_icons::svg_menu_item(
                            ui,
                            SvgIcon::Reset,
                            theme::palette().text_muted,
                            lang.text("恢复默认布局", "Reset Default Layout"),
                            None,
                        )
                        .clicked()
                        {
                            app.active_page_mut()
                                .apply_dock_preset_for_mode(DockPreset::ClassicRight, is_animate);
                            changed = true;
                            ui.close_menu();
                        }
                    });
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::Plugin,
                        Color32::from_rgb(184, 136, 252),
                        lang.text("插件工作台", "Plugin Workbench"),
                        None,
                    )
                    .clicked()
                    {
                        app.active_page_mut()
                            .apply_dock_preset_for_mode(DockPreset::PluginWorkbench, is_animate);
                        changed = true;
                        ui.close_menu();
                    }
                    let mut clean_preview = app.active_page().is_clean_preview();
                    if svg_icons::svg_menu_checkbox(
                        ui,
                        SvgIcon::Eye,
                        theme::palette().accent_warm,
                        &mut clean_preview,
                        lang.text("纯净预览（隐藏侧栏与辅助线）", "Clean Preview"),
                    ) {
                        let preset = if clean_preview {
                            DockPreset::CleanPreview
                        } else {
                            DockPreset::ClassicRight
                        };
                        app.active_page_mut()
                            .apply_dock_preset_for_mode(preset, is_animate);
                        changed = true;
                    }
                    ui.separator();
                    if svg_icons::svg_menu_item(ui, SvgIcon::ImageAdd, Color32::from_rgb(94, 214, 168), lang.text("图像与网格面板", "Image & Mesh"), None).clicked() {
                        app.open_property_tab(PropertyTab::Slot);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Ik, theme::palette().accent_primary, lang.text("IK 约束面板", "IK Constraints"), None).clicked() {
                        app.open_property_tab(PropertyTab::Ik);
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Physics, Color32::from_rgb(104, 198, 252), lang.text("物理编辑面板", "Physics Editor"), None).clicked() {
                        app.open_property_tab(PropertyTab::Physics);
                        ui.close_menu();
                    }
                    {
                        let p = app.active_page_mut();
                        ui.separator();
                        changed |= svg_icons::svg_menu_checkbox(ui, SvgIcon::Bone, theme::palette().accent_warm, &mut p.show_bones, lang.text("骨骼与操纵杆", "Bones & Gizmos"));
                        changed |= svg_icons::svg_menu_checkbox(ui, SvgIcon::Grid, pal.text_primary, &mut p.show_grid, lang.text("背景网格", "Grid"));
                        changed |= svg_icons::svg_menu_checkbox(ui, SvgIcon::Onion, theme::palette().accent_primary, &mut p.show_onion_skin, lang.text("洋葱皮残影", "Onion Skin"));
                    }
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::MeshGrid, Color32::from_rgb(42, 186, 162), &mut app.mesh.show_mesh_wireframe, lang.text("网格线框与顶点 (Shift+M)", "Mesh Wireframe (Shift+M)"));
                    ui.separator();
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::Play, theme::palette().accent_warm, &mut app.panels.show_preview_window, lang.text("多轨道混合预览 (Preview)...", "Multi-Track Mix Preview..."));
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::StateMachine, Color32::from_rgb(76, 218, 152), &mut app.panels.show_state_machine_window, lang.text("动画状态机与试玩台...", "State Machine & Playtest..."));
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::BlendPad, Color32::from_rgb(96, 212, 255), &mut app.panels.show_blend_pad_window, lang.text("2.5D 姿态混合盘...", "2.5D Pose Blend Pad..."));
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::CheckFile, theme::palette().accent_primary, &mut app.panels.show_metrics_window, lang.text("性能指标与过绘统计 (Metrics)...", "Performance Metrics..."));
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::Eye, Color32::from_rgb(242, 128, 72), &mut app.view.overdraw_heatmap, lang.text("视口过绘热力图 (Overdraw)", "Overdraw Heatmap"));
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::ImageAdd, theme::palette().accent_primary, &mut app.panels.show_reference_popover, lang.text("背景参考图设置...", "Reference Image..."));
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::Grid, theme::palette().text_primary, &mut app.view.show_rulers, lang.text("标尺与可拖出参考线 (Rulers)", "Rulers & Guides"));
                    svg_icons::svg_menu_checkbox(ui, SvgIcon::Layout, theme::palette().accent_warm, &mut app.panels.export_state.edit_crop_in_viewport, lang.text("视口编辑导出裁剪框 (Crop Box)", "Edit Export Crop Box"));
                    if changed {
                        app.save_config();
                    }
                    ui.separator();
                    let s_home = app.config.keymap.get(ShortcutAction::ResetCamera).map(|b| b.display());
                    if svg_icons::svg_menu_item(ui, SvgIcon::FitView, theme::palette().text_primary, lang.text("视图居中复位", "Reset Camera"), s_home.as_deref()).clicked() {
                        app.fit_camera_to_skeleton();
                        ui.close_menu();
                    }
                });

                // 插件菜单（全 SVG 图标）
                let mut pending_plugin_call: Option<(usize, String)> = None;
                let plugins_menu_resp = ui.menu_button(lang.text("插件", "Plugins"), |ui| {
                    app.tutorial.any_menu_open = true;
                    ui.set_min_width(196.0);
                    if svg_icons::svg_menu_item(ui, SvgIcon::Reload, theme::palette().accent_primary, lang.text("重新扫描插件", "Reload Plugins"), None).clicked() {
                        app.reload_plugins();
                        ui.close_menu();
                    }
                    let mut show_plg = app.active_page().show_plugins;
                    if svg_icons::svg_menu_checkbox(ui, SvgIcon::Plugin, Color32::from_rgb(184, 136, 252), &mut show_plg, lang.text("插件侧边栏", "Plugin Panel")) {
                        let p = app.active_page_mut();
                        p.ensure_dock_layout().toggle_kind(EditorAreaKind::Plugins, show_plg);
                        p.sync_flags_from_dock();
                        app.save_config();
                    }
                    ui.separator();
                    if app.plugin_host.plugins.is_empty() {
                        ui.label(
                            egui::RichText::new(lang.text("（暂无已加载插件）", "(No plugins loaded)"))
                                .color(theme::palette().text_muted),
                        );
                    } else {
                        for (p_idx, plugin) in app.plugin_host.plugins.iter().enumerate() {
                            ui.menu_button(&plugin.manifest.name, |ui| {
                                for act in &plugin.manifest.actions {
                                    let label = lang.text(&act.label_zh, &act.label_en);
                                    if svg_icons::svg_menu_item(ui, SvgIcon::Plugin, theme::palette().accent_warm, label, None)
                                        .on_hover_text(&act.description)
                                        .clicked()
                                    {
                                        pending_plugin_call = Some((p_idx, act.id.clone()));
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                    }
                    crate::plugins::ui_runtime::show_plugin_menu_extras(app, ui);
                });
                app.record_tutorial_target("topbar_plugins", plugins_menu_resp.response.rect);
                if let Some((p_idx, action_id)) = pending_plugin_call {
                    app.run_plugin_action(p_idx, &action_id);
                }

                // 设置菜单（全 SVG 图标）
                ui.menu_button(lang.text("设置", "Settings"), |ui| {
                    app.tutorial.any_menu_open = true;
                    ui.set_min_width(214.0);
                    // 设置菜单：自适应系统语言 + 动态列出 locales/*.json 全部语言包
                    ui.horizontal(|ui| {
                        svg_icons::svg_inline(ui, SvgIcon::Globe, 13.0, pal.text_muted);
                        ui.label(egui::RichText::new(lang.text("界面语言", "Language")).size(11.0).color(pal.text_muted));
                    });
                    let is_auto = app.config.locale.eq_ignore_ascii_case("auto");
                    let auto_lbl = format!(
                        "{} ({})",
                        lang.text("自动适配系统", "Auto (Follow System)"),
                        i18n::system_locale()
                    );
                    let mut auto_chk = is_auto;
                    if svg_icons::svg_menu_checkbox(ui, SvgIcon::Globe, theme::palette().accent_primary, &mut auto_chk, &auto_lbl) {
                        app.set_locale("auto");
                        ui.close_menu();
                    }
                    for pack in i18n::installed_packs() {
                        let mut is_cur = !is_auto && app.config.locale.eq_ignore_ascii_case(&pack.code);
                        let lbl = format!("{}  [{}]", pack.name, pack.code);
                        if svg_icons::svg_menu_checkbox(ui, SvgIcon::Globe, theme::palette().accent_primary, &mut is_cur, &lbl) {
                            app.set_locale(&pack.code);
                            ui.close_menu();
                        }
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Reload, theme::palette().accent_primary, lang.text("重新扫描语言包", "Reload Packs"), None).clicked() {
                        app.reload_locales();
                        ui.close_menu();
                    }
                    ui.separator();
                    let s_pref = app.config.keymap.get(ShortcutAction::OpenPreferences).map(|b| b.display());
                    if svg_icons::svg_menu_item(ui, SvgIcon::Settings, theme::palette().accent_warm, lang.text("偏好设置与主题...", "Preferences & Themes..."), s_pref.as_deref()).clicked() {
                        app.open_preferences_window(Some(PrefCategory::General));
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Keyboard, theme::palette().accent_primary, lang.text("快捷键映射...", "Keymap..."), None).clicked() {
                        app.open_preferences_window(Some(PrefCategory::Keymap));
                        ui.close_menu();
                    }
                    if svg_icons::svg_menu_item(ui, SvgIcon::Animate, theme::palette().accent_warm, lang.text("首次启动向导与服务条款...", "First-Launch Setup & Terms..."), None).clicked() {
                        app.open_onboarding_wizard();
                        ui.close_menu();
                    }
                    ui.separator();
                    if svg_icons::svg_menu_item(
                        ui,
                        SvgIcon::Reload,
                        theme::palette().accent_primary,
                        lang.text("检查更新...", "Check for Updates..."),
                        None,
                    )
                    .clicked()
                    {
                        app.check_for_updates(true);
                        ui.close_menu();
                    }
                });

                if ui.available_width() < 470.0 * pal.button_scale.max(pal.font_size / 12.5) { ui.end_row(); }
                // 右段：右侧实用工具 SVG 组 + 紧邻其左的四大隔离模式组（组内按从左到右自然顺序排列）
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let utils_resp = egui::Frame::new()
                        .inner_margin(Margin::symmetric(1, 2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let sz = Vec2::new(24.0, 22.0);
                                if let Some(ver) = app.updater.available_version().map(str::to_string) {
                                    let pill_fg = if pal.is_light {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(20, 22, 28)
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(format!("↑ v{ver}"))
                                                    .size(10.5)
                                                    .strong()
                                                    .color(pill_fg),
                                            )
                                            .fill(pal.accent_warm)
                                            .corner_radius(CornerRadius::same(4))
                                            .min_size(Vec2::new(0.0, 20.0)),
                                        )
                                        .on_hover_text(lang.text("发现新版本，点击查看更新选项", "Update available — click to review"))
                                        .clicked()
                                    {
                                        app.updater.show_modal = true;
                                    }
                                }
                                if svg_icons::svg_toggle_btn(ui, SvgIcon::Home, sz, 13.5, app.panels.screen == AppScreen::Start, theme::palette().accent_warm, theme::palette().text_muted, lang.text("开始欢迎页", "Start Page")).clicked() {
                                    app.panels.screen = if app.panels.screen == AppScreen::Start { AppScreen::Editor } else { AppScreen::Start };
                                }
                                if app.tutorial.sandbox_backup.is_some() && app.tutorial.active.is_none()
                                    && ui.button(lang.text("返回原工程", "Return to Original Project")).clicked() {
                                    crate::tutorial::exit_tutorial(app, ctx, true);
                                }
                                let tut_on = app.tutorial.show_hub || app.tutorial.active.is_some();
                                if svg_icons::svg_toggle_btn(ui, SvgIcon::Help, sz, 13.5, tut_on, pal.accent_primary, pal.text_muted, lang.text("互动教程（按章节练习与沙箱）", "Interactive Tutorials")).clicked() {
                                    app.tutorial.show_hub = !app.tutorial.show_hub;
                                }
                                let proj_resp = svg_icons::svg_toggle_btn(ui, SvgIcon::Projects, sz, 13.5, app.panels.show_projects_window, theme::palette().accent_primary, theme::palette().text_muted, lang.text("工程管理", "Project Manager"));
                                app.record_tutorial_target("btn_projects", proj_resp.rect);
                                if proj_resp.clicked() {
                                    if app.panels.show_projects_window {
                                        app.panels.show_projects_window = false;
                                    } else {
                                        app.open_projects_window();
                                    }
                                }
                                if app.panels.screen == AppScreen::Editor {
                                    let curve_tip = app.config.keymap.tooltip(lang.text("曲线编辑器窗口", "Curve Editor"), ShortcutAction::ToggleGraphEditor);
                                    let curve_resp = svg_icons::svg_toggle_btn(ui, SvgIcon::Curve, sz, 13.5, app.document.curve_editor.open_window, pal.accent_primary, pal.text_muted, &curve_tip);
                                    app.record_tutorial_target("btn_curve", curve_resp.rect);
                                    if curve_resp.clicked() {
                                        app.toggle_curve_window();
                                    }
                                }
                                let tex_resp = svg_icons::svg_toggle_btn(ui, SvgIcon::AtlasPack, sz, 13.5, app.panels.show_texture_tool_window, pal.accent_primary, pal.text_muted, lang.text("纹理打包器 & 解包器", "Texture Packer & Unpacker"));
                                app.record_tutorial_target("btn_texture_tool", tex_resp.rect);
                                if tex_resp.clicked() {
                                    app.panels.show_texture_tool_window = !app.panels.show_texture_tool_window;
                                }
                                let diag_resp = svg_icons::svg_toggle_btn(
                                    ui,
                                    SvgIcon::CheckFile,
                                    sz,
                                    13.5,
                                    app.panels.show_diagnostics_window,
                                    pal.accent_primary,
                                    pal.text_muted,
                                    lang.text("工程诊断与一键修复", "Project Diagnostics & Repair"),
                                );
                                app.record_tutorial_target("btn_diagnostics", diag_resp.rect);
                                if diag_resp.clicked() {
                                    if app.panels.show_diagnostics_window {
                                        app.panels.show_diagnostics_window = false;
                                    } else {
                                        app.open_diagnostics_window();
                                    }
                                }
                                let exp_resp = svg_icons::svg_toggle_btn(ui, SvgIcon::Export, sz, 13.5, app.panels.show_export_window, pal.accent_primary, pal.text_muted, lang.text("导出中心", "Export Studio"));
                                app.record_tutorial_target("btn_export", exp_resp.rect);
                                if exp_resp.clicked() {
                                    if app.panels.show_export_window {
                                        app.panels.show_export_window = false;
                                    } else {
                                        app.open_export_window();
                                    }
                                }
                                let pref_tip = app.config.keymap.tooltip(lang.text("偏好设置与主题（独立窗口）", "Preferences Window"), ShortcutAction::OpenPreferences);
                                let pref_resp = svg_icons::svg_toggle_btn(ui, SvgIcon::Settings, sz, 13.5, app.panels.show_preferences_window, theme::palette().accent_primary, theme::palette().text_muted, &pref_tip);
                                app.record_tutorial_target("btn_preferences", pref_resp.rect);
                                if pref_resp.clicked() {
                                    app.panels.show_preferences_window = !app.panels.show_preferences_window;
                                }
                            });
                        });
                    app.record_tutorial_target("topbar_utils", utils_resp.response.rect);

                    if app.panels.screen == AppScreen::Editor {
                        ui.add_space(5.0);
                        ui.separator();
                        ui.add_space(5.0);
                        let wm = app.work_mode();
                        let modes_resp = egui::Frame::new()
                            .inner_margin(Margin::symmetric(1, 2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    let setup_resp = svg_icons::svg_chip_btn(
                                        ui,
                                        SvgIcon::Setup,
                                        pal.text_muted,
                                        lang.text("物体", "Object"),
                                        wm == WorkMode::Setup,
                                        pal.accent_primary,
                                        &app.config.keymap.tooltip(lang.text("物体模式：制作骨骼、导入并绑定图像、调整初始摆位", "Object Mode: Rig bones & bind images"), ShortcutAction::ToggleMode),
                                    );
                                    app.record_tutorial_target("mode_setup", setup_resp.rect);
                                    if setup_resp.clicked() {
                                        app.set_work_mode(WorkMode::Setup);
                                    }
                                    let can_edit = app.can_enter_edit_mode();
                                    let edit_tip = if can_edit || wm == WorkMode::MeshEdit {
                                        app.config.keymap.tooltip(
                                            lang.text(
                                                "编辑模式：细分网格、修剪或扩补轮廓（不变形原图；制作变形动画请切至动画模式）",
                                                "Edit Mode: Subdivide & adjust mesh contour without distorting image",
                                            ),
                                            ShortcutAction::ToggleMeshEdit,
                                        )
                                    } else {
                                        lang.text("请先在视口或大纲中选中一张图像，再进入编辑模式 (M)", "Select an image first to enter Edit Mode (M)").to_string()
                                    };
                                    let mesh_resp = ui
                                        .add_enabled_ui(can_edit || wm == WorkMode::MeshEdit, |ui| {
                                            svg_icons::svg_chip_btn(
                                                ui,
                                                SvgIcon::MeshGrid,
                                                pal.text_muted,
                                                lang.text("编辑", "Edit"),
                                                wm == WorkMode::MeshEdit,
                                                pal.accent_primary,
                                                &edit_tip,
                                            )
                                        })
                                        .inner;
                                    app.record_tutorial_target("mode_mesh", mesh_resp.rect);
                                    if mesh_resp.clicked() {
                                        app.set_work_mode(WorkMode::MeshEdit);
                                    }
                                    let wgt_resp = svg_icons::svg_chip_btn(
                                        ui,
                                        SvgIcon::WeightPaint,
                                        pal.text_muted,
                                        lang.text("权重", "Weight"),
                                        wm == WorkMode::WeightPaint,
                                        pal.accent_primary,
                                        &app.config.keymap.tooltip(lang.text("权重模式：自动绑定、笔刷/点选顶点权重与线框细分", "Weight Mode: Auto-bind, paint & pick vertex weights"), ShortcutAction::ToggleWeightPaint),
                                    );
                                    app.record_tutorial_target("mode_weight", wgt_resp.rect);
                                    if wgt_resp.clicked() {
                                        app.set_work_mode(WorkMode::WeightPaint);
                                    }
                                    let anim_resp = svg_icons::svg_chip_btn(
                                        ui,
                                        SvgIcon::Animate,
                                        pal.text_muted,
                                        lang.text("动画", "Animate"),
                                        wm == WorkMode::Animate,
                                        pal.accent_primary,
                                        &app.config.keymap.tooltip(lang.text("动画模式：摆姿势、自动关键帧与时间轴播放", "Animate Mode: Keyframe & playback"), ShortcutAction::ToggleMode),
                                    );
                                    app.record_tutorial_target("mode_animate", anim_resp.rect);
                                    if anim_resp.clicked() {
                                        app.set_work_mode(WorkMode::Animate);
                                    }
                                });
                            });
                        app.record_tutorial_target("topbar_modes", modes_resp.response.rect);
                    }
                });
            });
        });
}

//操作反馈从左侧开始显示，窄窗口将统计信息收进悬停提示。
pub fn show_statusbar(app: &SericApp, ctx: &egui::Context) {
    let lang = app.config.language;
    let pal = theme::palette();
    let font_size = (pal.font_size - 1.0).max(10.0);
    egui::TopBottomPanel::bottom("seric_statusbar")
        .frame(egui::Frame::new().fill(pal.bg_header).inner_margin(Margin::symmetric(10, 2)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let stats = format!(
                    "{} {}    {} {}    {} {}    {} {}    {} {}    {} {}",
                    lang.text("骨骼", "Bones"), app.document.skeleton.bones.len(),
                    lang.text("插槽", "Slots"), app.document.skeleton.slots.len(),
                    lang.text("顶点", "Verts"), app.document.instance.vertices.len(),
                    lang.text("批次", "Batches"), app.document.instance.commands.len(),
                    lang.text("插件", "Plugins"), app.plugin_host.plugins.len(),
                    lang.text("撤销", "Undo"), app.document.history.undo_len(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let help = egui::RichText::new(lang.text("快捷键", "Shortcuts")).size(font_size).color(pal.text_muted);
                    ui.label(help).on_hover_ui(|ui| {
                        for (action, name) in [
                            (ShortcutAction::ToolSelect, lang.text("选择", "Select")),
                            (ShortcutAction::ToolMove, lang.text("移动", "Move tool")),
                            (ShortcutAction::ToolRotate, lang.text("旋转", "Rotate")),
                            (ShortcutAction::ToolScale, lang.text("缩放", "Scale")),
                            (ShortcutAction::InsertKeyframe, lang.text("插帧", "Insert key")),
                            (ShortcutAction::PlayPause, lang.text("播放 / 暂停", "Play / Pause")),
                            (ShortcutAction::ToggleGrid, lang.text("网格", "Grid")),
                            (ShortcutAction::ToggleMeshWireframe, lang.text("线框", "Wireframe")),
                        ] {
                            ui.label(app.config.keymap.tooltip(name, action));
                        }
                    });
                    let show_stats = ui.available_width() > 62.0 * font_size;
                    if show_stats {
                        ui.separator();
                        ui.label(egui::RichText::new(&stats).size(font_size).color(pal.text_muted));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let status = app.status_message.lines().next().unwrap_or_default();
                        let text = egui::RichText::new(status).size(font_size).color(pal.text_primary);
                        ui.add(egui::Label::new(text).truncate()).on_hover_ui(|ui| {
                            ui.label(&app.status_message);
                            if !show_stats { ui.label(stats); }
                        });
                    });
                });
            });
        });
}
