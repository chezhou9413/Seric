// 骨骼与图像插槽统一右键菜单（大纲树与 2D 视口画布共用，保证操作入口一致）

use crate::app::session::ViewportContextTarget;
use crate::app::{EditorMode, FlipAxis, PropertyTab, SericApp, WorkMode};
use crate::config::keymap::ShortcutAction;
use crate::ui::create_menu::{self, CreateAction};
use crate::ui::theme;
use eframe::egui::{self, Color32};
use seric_core::Attachment;

// 骨骼右键菜单可执行动作
#[derive(Clone)]
pub enum BoneContextAction {
    Create(CreateAction),
    Extrude,
    Subdivide,
    Dissolve,
    AlignToChild,
    SelectChain,
    Duplicate,
    Copy,
    Paste,
    Mirror(FlipAxis),
    Flip(FlipAxis),
    Delete,
    CreateGroup,
    AssignGroup(usize),
    RemoveFromGroup,
}

// 图像插槽右键菜单可执行动作
#[derive(Clone, Copy)]
pub enum SlotContextAction {
    CreateBone,
    SubdivideMesh,
    UnsubdivideMesh,
    ConvertToMesh,
    EnterMeshEdit,
    EnterWeightPaint,
    Duplicate,
    Copy,
    Paste,
    Mirror(FlipAxis),
    Delete,
    CreateGroup,
    AssignGroup(usize),
    RemoveFromGroup,
}

// 绘制骨骼右键菜单项（大纲与视口画布共用）
pub fn show_bone_context_items(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    bone_idx: usize,
    in_group: bool,
) -> Option<BoneContextAction> {
    let lang = app.config.language;
    let is_setup = app.view.mode == EditorMode::Setup;
    let Some(bone_len) = app.document.skeleton.bones.get(bone_idx).map(|b| b.length) else {
        return None;
    };
    let has_child = app
        .document
        .skeleton
        .bones
        .iter()
        .any(|b| b.parent == Some(bone_idx));
    let can_subdiv = is_setup && bone_len >= 2.0;
    let can_dissolve = is_setup && bone_idx > 0;
    let has_bone_clip = !app.document.bone_clipboard.nodes.is_empty();
    let s_ext = app.config.keymap.label(ShortcutAction::ExtrudeBone);
    let s_sub = app.config.keymap.label(ShortcutAction::SubdivideMesh);
    let s_unsub = app.config.keymap.label(ShortcutAction::Unsubdivide);
    let s_chain = app.config.keymap.label(ShortcutAction::SelectBoneChain);
    let s_dup = app.config.keymap.label(ShortcutAction::DuplicateSelected);
    let s_copy = app.config.keymap.label(ShortcutAction::CopyPose);
    let s_paste = app.config.keymap.label(ShortcutAction::PastePose);
    let s_del = app.config.keymap.label(ShortcutAction::DeleteBone);

    let mut chosen = None;
    ui.set_min_width(204.0);
    ui.menu_button(lang.text("新建", "New"), |ui| {
        if let Some(act) = create_menu::show_create_menu_items(app, ui, Some(bone_idx)) {
            chosen = Some(BoneContextAction::Create(act));
        }
    });
    if ui
        .add_enabled(
            is_setup,
            egui::Button::new(with_shortcut(lang.text("挤出子骨骼", "Extrude Bone"), &s_ext)),
        )
        .clicked()
    {
        chosen = Some(BoneContextAction::Extrude);
        ui.close_menu();
    }
    ui.separator();

    let mut subdiv_btn = ui.add_enabled(
        can_subdiv,
        egui::Button::new(with_shortcut(lang.text("细分骨骼", "Subdivide Bone"), &s_sub)),
    );
    if !can_subdiv {
        let tip = if !is_setup {
            lang.text("细分骨骼请在物体（Setup）模式下使用", "Switch to Setup mode to subdivide bones")
        } else {
            lang.text("当前骨骼长度为 0，无法细分", "Bone length is 0; cannot subdivide")
        };
        subdiv_btn = subdiv_btn.on_disabled_hover_text(tip);
    } else {
        subdiv_btn = subdiv_btn.on_hover_text(lang.text(
            "进入交互细分：滚轮或输入段数预览，左键/Enter 确认",
            "Interactive subdivide: scroll wheel or type segments, LMB/Enter confirm",
        ));
    }
    if subdiv_btn.clicked() {
        chosen = Some(BoneContextAction::Subdivide);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            can_dissolve,
            egui::Button::new(with_shortcut(
                lang.text("反细分 / 溶解骨骼", "Unsubdivide / Dissolve Bone"),
                &s_unsub,
            )),
        )
        .clicked()
    {
        chosen = Some(BoneContextAction::Dissolve);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            is_setup && has_child,
            egui::Button::new(lang.text("对齐骨尾到子骨骼", "Align Bone to Child")),
        )
        .clicked()
    {
        chosen = Some(BoneContextAction::AlignToChild);
        ui.close_menu();
    }
    ui.separator();

    if ui
        .button(with_shortcut(
            lang.text("选中整条子链", "Select Bone Subtree"),
            &s_chain,
        ))
        .clicked()
    {
        chosen = Some(BoneContextAction::SelectChain);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            is_setup,
            egui::Button::new(with_shortcut(
                lang.text("复制骨骼副本（含图像）", "Duplicate Bone (+ Images)"),
                &s_dup,
            )),
        )
        .clicked()
    {
        chosen = Some(BoneContextAction::Duplicate);
        ui.close_menu();
    }
    if ui
        .button(with_shortcut(
            lang.text("复制骨骼（含子链与图像）", "Copy Bone(s) + Images"),
            &s_copy,
        ))
        .clicked()
    {
        chosen = Some(BoneContextAction::Copy);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            is_setup && has_bone_clip,
            egui::Button::new(with_shortcut(
                lang.text("粘贴骨骼到此", "Paste Bones Here"),
                &s_paste,
            )),
        )
        .clicked()
    {
        chosen = Some(BoneContextAction::Paste);
        ui.close_menu();
    }
    ui.separator();

    if ui
        .add_enabled(
            is_setup && bone_idx > 0,
            egui::Button::new(lang.text("水平镜像复制（含图像）", "Mirror Horizontally (+ Images)")),
        )
        .clicked()
    {
        chosen = Some(BoneContextAction::Mirror(FlipAxis::Horizontal));
        ui.close_menu();
    }
    if ui
        .add_enabled(
            is_setup && bone_idx > 0,
            egui::Button::new(lang.text("垂直镜像复制（含图像）", "Mirror Vertically (+ Images)")),
        )
        .clicked()
    {
        chosen = Some(BoneContextAction::Mirror(FlipAxis::Vertical));
        ui.close_menu();
    }
    if ui.button(lang.text("水平翻转骨骼", "Flip Horizontally")).clicked() {
        chosen = Some(BoneContextAction::Flip(FlipAxis::Horizontal));
        ui.close_menu();
    }
    if ui.button(lang.text("垂直翻转骨骼", "Flip Vertically")).clicked() {
        chosen = Some(BoneContextAction::Flip(FlipAxis::Vertical));
        ui.close_menu();
    }
    ui.separator();

    if ui.button(lang.text("+ 新建分组并加入", "+ New Group with Bone")).clicked() {
        chosen = Some(BoneContextAction::CreateGroup);
        ui.close_menu();
    }
    if let Some(g) = pick_group(ui, &app.document.skeleton.hierarchy_groups, lang) {
        chosen = Some(BoneContextAction::AssignGroup(g));
    }
    if in_group && ui.button(lang.text("移出当前分组", "Remove from Group")).clicked() {
        chosen = Some(BoneContextAction::RemoveFromGroup);
        ui.close_menu();
    }
    if bone_idx > 0 {
        ui.separator();
        if ui
            .button(
                egui::RichText::new(with_shortcut(lang.text("删除骨骼", "Delete Bone"), &s_del))
                    .color(theme::AUTO_KEY_RED),
            )
            .clicked()
        {
            chosen = Some(BoneContextAction::Delete);
            ui.close_menu();
        }
    }
    chosen
}

// 执行骨骼右键菜单选中的动作
pub fn apply_bone_context_action(
    app: &mut SericApp,
    ctx: &egui::Context,
    bone_idx: usize,
    action: BoneContextAction,
) {
    match action {
        BoneContextAction::Create(act) => {
            create_menu::apply_create_action(app, ctx, Some(bone_idx), act);
        }
        BoneContextAction::Extrude => {
            app.select_single_bone(bone_idx);
            app.begin_bone_extrude();
        }
        BoneContextAction::Subdivide => {
            if !app.is_bone_selected(bone_idx) {
                app.select_single_bone(bone_idx);
            }
            app.begin_bone_subdivide();
        }
        BoneContextAction::Dissolve => {
            if !app.is_bone_selected(bone_idx) {
                app.select_single_bone(bone_idx);
            }
            app.dissolve_selected_bones();
        }
        BoneContextAction::AlignToChild => {
            app.select_single_bone(bone_idx);
            app.align_selected_bone_to_child();
        }
        BoneContextAction::SelectChain => app.select_bone_chain(bone_idx),
        BoneContextAction::Duplicate => {
            if !app.is_bone_selected(bone_idx) {
                app.select_single_bone(bone_idx);
            }
            if app.duplicate_selected_bones_in_place() > 0 {
                crate::ui::viewport::modal_transform::begin_modal_transform(
                    app,
                    crate::app::TransformTool::Move,
                    ctx,
                );
            }
        }
        BoneContextAction::Copy => {
            if !app.is_bone_selected(bone_idx) {
                app.select_single_bone(bone_idx);
            }
            app.copy_selected_bones();
        }
        BoneContextAction::Paste => {
            app.select_single_bone(bone_idx);
            app.paste_copied_bones();
        }
        BoneContextAction::Mirror(axis) => {
            if !app.is_bone_selected(bone_idx) {
                app.select_single_bone(bone_idx);
            }
            app.mirror_selected_bones(axis);
        }
        BoneContextAction::Flip(axis) => {
            if !app.is_bone_selected(bone_idx) {
                app.select_single_bone(bone_idx);
            }
            app.flip_selected_bones(axis);
        }
        BoneContextAction::Delete => {
            app.select_single_bone(bone_idx);
            app.delete_selected_bone();
        }
        BoneContextAction::CreateGroup => {
            app.select_single_bone(bone_idx);
            app.panels.prop_tab = PropertyTab::Bone;
            app.create_hierarchy_group_from_selection();
        }
        BoneContextAction::AssignGroup(gi) => app.assign_bone_to_hierarchy_group(bone_idx, gi),
        BoneContextAction::RemoveFromGroup => app.remove_bone_from_hierarchy_groups(bone_idx),
    }
}

// 绘制图像插槽右键菜单项（大纲与视口画布共用，支持细分/反细分网格、复制、镜像、按图建骨等）
pub fn show_slot_context_items(
    app: &SericApp,
    ui: &mut egui::Ui,
    slot_idx: usize,
    in_group: bool,
) -> Option<SlotContextAction> {
    let lang = app.config.language;
    let is_setup = app.view.mode == EditorMode::Setup;
    let att = app.document.attachment(slot_idx);
    let is_mesh = matches!(att, Some(Attachment::Mesh(_)));
    let is_region = matches!(att, Some(Attachment::Region(_)));
    let is_image = is_mesh || is_region;
    let has_slot_clip = !app.document.slot_clipboard.slots.is_empty();
    let sc = |act: ShortcutAction| -> String { app.config.keymap.label(act) };

    let mut chosen = None;
    ui.set_min_width(204.0);

    if is_image {
        if ui
            .add_enabled(
                is_setup,
                egui::Button::new(with_shortcut(
                    lang.text("为此图片创建匹配骨骼", "Create Bone from Image"),
                    &sc(ShortcutAction::CreateBoneFromSlot),
                )),
            )
            .clicked()
        {
            chosen = Some(SlotContextAction::CreateBone);
            ui.close_menu();
        }
        ui.separator();

        if ui
            .button(with_shortcut(
                lang.text("细分网格", "Subdivide Mesh"),
                &sc(ShortcutAction::SubdivideMesh),
            ))
            .clicked()
        {
            chosen = Some(SlotContextAction::SubdivideMesh);
            ui.close_menu();
        }
        if ui
            .add_enabled(
                is_mesh,
                egui::Button::new(with_shortcut(
                    lang.text("反细分网格", "Unsubdivide Mesh"),
                    &sc(ShortcutAction::Unsubdivide),
                )),
            )
            .clicked()
        {
            chosen = Some(SlotContextAction::UnsubdivideMesh);
            ui.close_menu();
        }
        if is_region && ui.button(lang.text("转为轮廓网格（滚轮调密度）", "Convert to Traced Mesh")).clicked() {
            chosen = Some(SlotContextAction::ConvertToMesh);
            ui.close_menu();
        }
        if ui
            .button(with_shortcut(
                lang.text("编辑网格顶点", "Edit Mesh Vertices"),
                &sc(ShortcutAction::ToggleMeshEdit),
            ))
            .clicked()
        {
            chosen = Some(SlotContextAction::EnterMeshEdit);
            ui.close_menu();
        }
        if ui
            .button(with_shortcut(
                lang.text("绘制骨骼权重", "Paint Bone Weights"),
                &sc(ShortcutAction::ToggleWeightPaint),
            ))
            .clicked()
        {
            chosen = Some(SlotContextAction::EnterWeightPaint);
            ui.close_menu();
        }
        ui.separator();
    }

    if ui
        .add_enabled(
            is_setup,
            egui::Button::new(with_shortcut(
                lang.text("复制图像副本", "Duplicate Image Slot"),
                &sc(ShortcutAction::DuplicateSelected),
            )),
        )
        .clicked()
    {
        chosen = Some(SlotContextAction::Duplicate);
        ui.close_menu();
    }
    if ui
        .button(with_shortcut(
            lang.text("复制图像插槽", "Copy Image Slot"),
            &sc(ShortcutAction::CopyPose),
        ))
        .clicked()
    {
        chosen = Some(SlotContextAction::Copy);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            is_setup && has_slot_clip,
            egui::Button::new(with_shortcut(
                lang.text("粘贴图像插槽", "Paste Image Slot"),
                &sc(ShortcutAction::PastePose),
            )),
        )
        .clicked()
    {
        chosen = Some(SlotContextAction::Paste);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            is_setup,
            egui::Button::new(lang.text("水平镜像复制图像", "Mirror Image Horizontally")),
        )
        .clicked()
    {
        chosen = Some(SlotContextAction::Mirror(FlipAxis::Horizontal));
        ui.close_menu();
    }
    if ui
        .add_enabled(
            is_setup,
            egui::Button::new(lang.text("垂直镜像复制图像", "Mirror Image Vertically")),
        )
        .clicked()
    {
        chosen = Some(SlotContextAction::Mirror(FlipAxis::Vertical));
        ui.close_menu();
    }
    ui.separator();

    if ui.button(lang.text("+ 新建分组并加入", "+ New Group with Slot")).clicked() {
        chosen = Some(SlotContextAction::CreateGroup);
        ui.close_menu();
    }
    if let Some(g) = pick_group(ui, &app.document.skeleton.hierarchy_groups, lang) {
        chosen = Some(SlotContextAction::AssignGroup(g));
    }
    if in_group && ui.button(lang.text("移出当前分组", "Remove from Group")).clicked() {
        chosen = Some(SlotContextAction::RemoveFromGroup);
        ui.close_menu();
    }
    ui.separator();
    if ui
        .button(
            egui::RichText::new(with_shortcut(
                lang.text("删除图像插槽", "Delete Image Slot"),
                &sc(ShortcutAction::DeleteBone),
            ))
            .color(theme::AUTO_KEY_RED),
        )
        .clicked()
    {
        chosen = Some(SlotContextAction::Delete);
        ui.close_menu();
    }
    chosen
}

// 执行图像插槽右键菜单选中的动作
pub fn apply_slot_context_action(
    app: &mut SericApp,
    ctx: &egui::Context,
    slot_idx: usize,
    action: SlotContextAction,
) {
    let ensure_slot = |app: &mut SericApp| {
        if !app.selection.selected_slots.contains(&slot_idx) {
            app.select_single_slot(slot_idx, false);
        } else {
            app.selection.selected_slot = Some(slot_idx);
        }
    };
    match action {
        SlotContextAction::CreateBone => {
            ensure_slot(app);
            app.create_bones_for_selected_slots();
        }
        SlotContextAction::SubdivideMesh => {
            ensure_slot(app);
            app.begin_mesh_subdivide(false);
        }
        SlotContextAction::UnsubdivideMesh => {
            ensure_slot(app);
            app.unsubdivide_selected_mesh();
        }
        SlotContextAction::ConvertToMesh => {
            app.select_single_slot(slot_idx, false);
            app.open_auto_mesh_dialog();
        }
        SlotContextAction::EnterMeshEdit => {
            app.select_single_slot(slot_idx, false);
            app.set_work_mode(WorkMode::MeshEdit);
        }
        SlotContextAction::EnterWeightPaint => {
            app.select_single_slot(slot_idx, false);
            app.set_work_mode(WorkMode::WeightPaint);
        }
        SlotContextAction::Duplicate => {
            ensure_slot(app);
            if app.duplicate_selected_slots_in_place() > 0 {
                crate::ui::viewport::modal_transform::begin_modal_transform(
                    app,
                    crate::app::TransformTool::Move,
                    ctx,
                );
            }
        }
        SlotContextAction::Copy => {
            ensure_slot(app);
            app.copy_selected_slots();
        }
        SlotContextAction::Paste => {
            app.paste_copied_slots();
        }
        SlotContextAction::Mirror(axis) => {
            ensure_slot(app);
            app.mirror_selected_slots(axis);
        }
        SlotContextAction::Delete => {
            if app.selection.selected_slots.contains(&slot_idx) && app.selection.selected_slots.len() > 1 {
                app.delete_selected_slots();
            } else {
                app.remove_slot(slot_idx);
            }
        }
        SlotContextAction::CreateGroup => {
            app.select_single_slot(slot_idx, false);
            app.panels.prop_tab = PropertyTab::Slot;
            app.create_hierarchy_group_from_selection();
        }
        SlotContextAction::AssignGroup(gi) => app.assign_slot_to_hierarchy_group(slot_idx, gi),
        SlotContextAction::RemoveFromGroup => app.remove_slot_from_hierarchy_groups(slot_idx),
    }
}

fn with_shortcut(label: &str, shortcut: &str) -> String {
    if shortcut.is_empty() {
        label.to_string()
    } else {
        format!("{label}  ({shortcut})")
    }
}

fn pick_group(
    ui: &mut egui::Ui,
    groups: &[seric_core::HierarchyGroup],
    lang: crate::config::i18n::Language,
) -> Option<usize> {
    let mut selected = None;
    if !groups.is_empty() {
        ui.menu_button(lang.text("加入已有分组", "Add to Group"), |ui| {
            for (i, group) in groups.iter().enumerate() {
                let [r, g, b] = group.color;
                let name = egui::RichText::new(format!("● {}", group.name))
                    .color(Color32::from_rgb(r, g, b));
                if ui.button(name).clicked() {
                    selected = Some(i);
                    ui.close_menu();
                }
            }
        });
    }
    selected
}

// 在 egui 原生 response.context_menu 内渲染 2D 视口右键菜单内容（原生支持所有嵌套子菜单）
pub fn show_viewport_context_menu_contents(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    target: ViewportContextTarget,
) {
    let pal = theme::palette();
    match target {
        ViewportContextTarget::Bone(bi) => {
            let in_grp = app
                .document
                .skeleton
                .hierarchy_groups
                .iter()
                .any(|g| g.bones.contains(&bi));
            if let Some(b) = app.document.skeleton.bones.get(bi) {
                ui.label(
                    egui::RichText::new(format!("🦴 {}", b.name))
                        .size(11.0)
                        .strong()
                        .color(pal.accent_warm),
                );
                ui.separator();
            }
            if let Some(act) = show_bone_context_items(app, ui, bi, in_grp) {
                app.view.viewport_context_menu = None;
                let ctx = ui.ctx().clone();
                apply_bone_context_action(app, &ctx, bi, act);
            }
        }
        ViewportContextTarget::Slot(si) => {
            let in_grp = app
                .document
                .skeleton
                .hierarchy_groups
                .iter()
                .any(|g| g.slots.contains(&si));
            if let Some(s) = app.document.skeleton.slots.get(si) {
                ui.label(
                    egui::RichText::new(format!("🖼 {}", s.name))
                        .size(11.0)
                        .strong()
                        .color(pal.accent_primary),
                );
                ui.separator();
            }
            if let Some(act) = show_slot_context_items(app, ui, si, in_grp) {
                app.view.viewport_context_menu = None;
                let ctx = ui.ctx().clone();
                apply_slot_context_action(app, &ctx, si, act);
            }
        }
    }
}
