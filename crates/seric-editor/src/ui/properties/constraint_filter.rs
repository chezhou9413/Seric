// 选中部件关联约束解析与物理/IK 紧凑选择列表（避免多约束时整栏展开过长）

use crate::app::SericApp;
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2};
use seric_core::{Attachment, Constraint, IkConstraint, PhysicsConstraint, SkeletonData};
use std::collections::{HashMap, HashSet, VecDeque};

// 当前选中部件（图像/网格权重骨 + 选中骨骼）关联的约束范围
pub(super) struct SelectedPartScope {
    // 选中骨骼与选中部件绑定的骨骼集合
    pub direct_bones: HashSet<usize>,
    // 沿连续物理链扩展后的物理组骨骼集合
    pub physics_group_bones: HashSet<usize>,
    // 选中插槽索引集合（用于路径约束关联）
    pub selected_slots: Vec<usize>,
    // 顶部提示用部件/骨骼名称
    pub display_name: String,
    // 当前是否以图像部件为主选对象
    pub from_slot: bool,
}

impl SelectedPartScope {
    // 从当前编辑器选区提取选中部件关联的骨骼与连续物理组
    pub(super) fn from_app(app: &SericApp) -> Self {
        let skel = &app.document.skeleton;
        let mut sel_slots = Vec::new();
        for &si in &app.selection.selected_slots {
            if si < skel.slots.len() && !sel_slots.contains(&si) {
                sel_slots.push(si);
            }
        }
        if let Some(si) = app.selection.selected_slot
            && si < skel.slots.len()
            && !sel_slots.contains(&si)
        {
            sel_slots.push(si);
        }

        let mut sel_bones = Vec::new();
        for &bi in &app.selection.selected_bones {
            if bi < skel.bones.len() && !sel_bones.contains(&bi) {
                sel_bones.push(bi);
            }
        }
        if sel_bones.is_empty() && app.selection.selected_bone < skel.bones.len() {
            sel_bones.push(app.selection.selected_bone);
        }

        Self::from_selection(skel, &sel_bones, &sel_slots)
    }

    // 给定骨架与选中的骨骼/插槽列表，计算直接关联骨骼与连续物理组
    pub(super) fn from_selection(
        skel: &SkeletonData,
        selected_bones: &[usize],
        selected_slots: &[usize],
    ) -> Self {
        let bone_count = skel.bones.len();
        let mut direct_bones: HashSet<usize> = selected_bones
            .iter()
            .copied()
            .filter(|&b| b < bone_count)
            .collect();

        for &si in selected_slots {
            let Some(slot) = skel.slots.get(si) else {
                continue;
            };
            if slot.bone_index < bone_count {
                direct_bones.insert(slot.bone_index);
            }
            if let Some(att) = &slot.attachment {
                let weight_lists = match att {
                    Attachment::Mesh(m) => Some(&m.weights),
                    Attachment::Path(p) => Some(&p.weights),
                    Attachment::Clipping(c) => Some(&c.weights),
                    _ => None,
                };
                if let Some(lists) = weight_lists {
                    for vw in lists {
                        for w in vw {
                            if w.weight > 1e-4 && w.bone_index < bone_count {
                                direct_bones.insert(w.bone_index);
                            }
                        }
                    }
                }
            }
        }

        let physics_group_bones = expand_contiguous_physics_group(skel, &direct_bones);

        let from_slot = !selected_slots.is_empty();
        let display_name = if let Some(&first_slot) = selected_slots.first() {
            let base = skel
                .slots
                .get(first_slot)
                .map(|s| s.name.as_str())
                .unwrap_or("-");
            if selected_slots.len() > 1 {
                format!("{base} (+{})", selected_slots.len() - 1)
            } else {
                base.to_string()
            }
        } else if let Some(&first_bone) = selected_bones.first() {
            let base = skel
                .bones
                .get(first_bone)
                .map(|b| b.name.as_str())
                .unwrap_or("-");
            if selected_bones.len() > 1 {
                format!("{base} (+{})", selected_bones.len() - 1)
            } else {
                base.to_string()
            }
        } else {
            "-".to_string()
        };

        Self {
            direct_bones,
            physics_group_bones,
            selected_slots: selected_slots.to_vec(),
            display_name,
            from_slot,
        }
    }

    // 判断某条 IK 约束是否属于当前选中部件关联的 IK 组
    pub(super) fn matches_ik(&self, ik: &IkConstraint) -> bool {
        self.direct_bones.contains(&ik.target_bone)
            || ik.bones.iter().any(|b| self.direct_bones.contains(b))
    }

    // 判断某条物理约束是否属于当前选中部件关联的物理组
    pub(super) fn matches_physics(&self, p: &PhysicsConstraint) -> bool {
        self.physics_group_bones.contains(&p.bone_index)
    }

    // 判断任意约束是否与当前选中部件关联
    pub(super) fn matches_constraint(&self, c: &Constraint) -> bool {
        match c {
            Constraint::Ik(ik) => self.matches_ik(ik),
            Constraint::Physics(p) => self.matches_physics(p),
            Constraint::Path(pc) => {
                pc.bones.iter().any(|b| self.direct_bones.contains(b))
                    || self.selected_slots.contains(&pc.path_slot)
            }
            Constraint::Transform(tc) => {
                self.direct_bones.contains(&tc.source_bone)
                    || tc.target_bones.iter().any(|b| self.direct_bones.contains(b))
            }
            Constraint::Slider(s) => s
                .driver_bone
                .is_some_and(|b| self.direct_bones.contains(&b)),
        }
    }

    // 统计与当前选中部件关联的 IK 与物理数量
    pub(super) fn count_related_ik_physics(&self, skel: &SkeletonData) -> (usize, usize) {
        let mut ik = 0;
        let mut phy = 0;
        for c in &skel.constraints {
            match c {
                Constraint::Ik(c) if self.matches_ik(c) => ik += 1,
                Constraint::Physics(c) if self.matches_physics(c) => phy += 1,
                _ => {}
            }
        }
        (ik, phy)
    }
}

// 仅沿均挂有物理约束的父子骨骼连续扩展，确保选中发丝链任一节即可定位整组物理链，又不会误吸父级头部或其它分支
fn expand_contiguous_physics_group(
    skel: &SkeletonData,
    seed_bones: &HashSet<usize>,
) -> HashSet<usize> {
    let mut all_phys_bones: HashSet<usize> = HashSet::new();
    for c in &skel.constraints {
        if let Constraint::Physics(p) = c
            && p.bone_index < skel.bones.len()
        {
            all_phys_bones.insert(p.bone_index);
        }
    }
    if all_phys_bones.is_empty() {
        return HashSet::new();
    }

    let mut phys_children: HashMap<usize, Vec<usize>> = HashMap::new();
    for &b in &all_phys_bones {
        if let Some(parent) = skel.bones[b].parent
            && all_phys_bones.contains(&parent)
        {
            phys_children.entry(parent).or_default().push(b);
        }
    }

    let mut group: HashSet<usize> = HashSet::new();
    let mut queue: VecDeque<usize> = VecDeque::new();
    for &b in seed_bones {
        if all_phys_bones.contains(&b) && group.insert(b) {
            queue.push_back(b);
        }
    }

    while let Some(b) = queue.pop_front() {
        if let Some(parent) = skel.bones[b].parent
            && all_phys_bones.contains(&parent)
            && group.insert(parent)
        {
            queue.push_back(parent);
        }
        if let Some(kids) = phys_children.get(&b) {
            for &kid in kids {
                if group.insert(kid) {
                    queue.push_back(kid);
                }
            }
        }
    }
    group
}

// 提取单条约束对应的目标骨骼摘要文本（供紧凑列表右侧显示）
pub(super) fn constraint_bone_summary(c: &Constraint, bone_names: &[String]) -> String {
    let name_of = |bi: usize| bone_names.get(bi).map(String::as_str).unwrap_or("-");
    match c {
        Constraint::Physics(p) => name_of(p.bone_index).to_string(),
        Constraint::Ik(ik) => {
            let chain: Vec<&str> = ik.bones.iter().map(|&b| name_of(b)).collect();
            if chain.is_empty() {
                name_of(ik.target_bone).to_string()
            } else {
                chain.join("→")
            }
        }
        Constraint::Path(pc) => pc
            .bones
            .first()
            .map(|&b| {
                if pc.bones.len() > 1 {
                    format!("{} (+{})", name_of(b), pc.bones.len() - 1)
                } else {
                    name_of(b).to_string()
                }
            })
            .unwrap_or_else(|| "-".to_string()),
        Constraint::Transform(tc) => name_of(tc.source_bone).to_string(),
        Constraint::Slider(s) => s
            .driver_bone
            .map(|b| name_of(b).to_string())
            .unwrap_or_else(|| "-".to_string()),
    }
}

// 判断约束是否匹配搜索关键词（匹配约束名或关联骨骼名）
pub(super) fn constraint_matches_query(
    c: &Constraint,
    bone_names: &[String],
    query_lower: &str,
) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    if c.name().to_lowercase().contains(query_lower) {
        return true;
    }
    constraint_bone_summary(c, bone_names)
        .to_lowercase()
        .contains(query_lower)
}

// 紧凑约束列表单帧交互结果
#[derive(Default)]
pub(super) struct CompactListAction {
    pub selected: Option<usize>,
    pub toggle_enabled: Option<usize>,
    pub locate_bone: Option<usize>,
    pub locate_bones: Option<Vec<usize>>,
}

// 渲染有高度上限的紧凑约束选择列表（单行显示启停、名称、关联骨与快速定位，避免堆叠展开）
pub(super) fn show_compact_constraint_selector(
    ui: &mut egui::Ui,
    id_salt: &str,
    constraints: &[Constraint],
    bone_names: &[String],
    visible_indices: &[usize],
    active_idx: usize,
    accent: Color32,
    locate_tip: &str,
) -> CompactListAction {
    let mut act = CompactListAction::default();
    let pal = theme::palette();

    egui::Frame::new()
        .fill(pal.bg_input)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(4, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let row_h = 22.0 * pal.button_scale.clamp(0.9, 1.2);
            let max_h = (visible_indices.len().min(6) as f32 * (row_h + 2.0) + 4.0).min(156.0);
            egui::ScrollArea::vertical()
                .id_salt(id_salt)
                .max_height(max_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for &ci in visible_indices {
                        let c = &constraints[ci];
                        let is_active = ci == active_idx;
                        let enabled_opt = constraint_is_enabled(c);
                        let is_enabled = enabled_opt.unwrap_or(true);
                        let summary = constraint_bone_summary(c, bone_names);

                        let row_w = ui.available_width().max(60.0);
                        let (row_rect, _) =
                            ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::hover());

                        let row_hovered = !is_active && ui.rect_contains_pointer(row_rect);
                        let bg = if is_active {
                            if pal.mono_white_buttons {
                                pal.active_btn_fill
                            } else {
                                accent.gamma_multiply(0.24)
                            }
                        } else if row_hovered {
                            pal.bg_input_hover.gamma_multiply(0.6)
                        } else {
                            Color32::TRANSPARENT
                        };
                        if bg != Color32::TRANSPARENT {
                            ui.painter().rect_filled(row_rect, CornerRadius::same(4), bg);
                        }
                        if is_active && !pal.mono_white_buttons {
                            let bar = egui::Rect::from_min_max(
                                row_rect.left_top() + Vec2::new(0.0, 3.0),
                                egui::Pos2::new(row_rect.left() + 2.5, row_rect.bottom() - 3.0),
                            );
                            ui.painter().rect_filled(bar, CornerRadius::same(1), accent);
                        }

                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(row_rect.shrink2(Vec2::new(4.0, 0.0)))
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        child.spacing_mut().item_spacing.x = 4.0;

                        if let Some(mut en) = enabled_opt {
                            if child.checkbox(&mut en, "").changed() {
                                act.toggle_enabled = Some(ci);
                            }
                        }

                        let fg = if is_active && pal.mono_white_buttons {
                            pal.active_btn_fg
                        } else if !is_enabled {
                            pal.text_muted
                        } else {
                            pal.text_primary
                        };
                        let sub_fg = if is_active && pal.mono_white_buttons {
                            pal.active_btn_fg.gamma_multiply(0.8)
                        } else {
                            pal.text_muted
                        };

                        let loc_reserve = 20.0;
                        let text_w = (child.available_width() - loc_reserve).max(40.0);
                        let (txt_rect, txt_resp) = child.allocate_exact_size(
                            Vec2::new(text_w, row_h),
                            Sense::click(),
                        );
                        if txt_resp.clicked() {
                            act.selected = Some(ci);
                        }

                        let badge_g = child.painter().layout_no_wrap(
                            summary,
                            egui::FontId::proportional((pal.font_size - 2.0).max(9.5)),
                            sub_fg,
                        );
                        let badge_w = badge_g.size().x.min(text_w * 0.44);
                        let name_max_w = (text_w - badge_w - 6.0).max(24.0);
                        let name_text = format!("#{} {}", ci + 1, c.name());
                        let name_g = theme::fitted_text(
                            &child,
                            &name_text,
                            egui::FontId::proportional((pal.font_size - 0.8).max(10.5)),
                            fg,
                            name_max_w,
                            1,
                        );
                        let cy = txt_rect.center().y;
                        child.painter().galley(
                            egui::Pos2::new(txt_rect.left(), cy - name_g.size().y * 0.5),
                            name_g,
                            fg,
                        );
                        let badge_clip = egui::Rect::from_min_max(
                            egui::Pos2::new(txt_rect.right() - badge_w, txt_rect.top()),
                            txt_rect.right_bottom(),
                        );
                        child.painter().with_clip_rect(badge_clip).galley(
                            egui::Pos2::new(
                                txt_rect.right() - badge_g.size().x.min(badge_w),
                                cy - badge_g.size().y * 0.5,
                            ),
                            badge_g,
                            sub_fg,
                        );

                        if svg_icons::svg_icon_btn(
                            &mut child,
                            SvgIcon::Crosshair,
                            11.5,
                            if is_active { accent } else { pal.text_muted },
                            locate_tip,
                        )
                        .clicked()
                        {
                            act.selected = Some(ci);
                            match c {
                                Constraint::Physics(p) => act.locate_bone = Some(p.bone_index),
                                Constraint::Ik(ik) => {
                                    if !ik.bones.is_empty() {
                                        act.locate_bones = Some(ik.bones.clone());
                                    } else {
                                        act.locate_bone = Some(ik.target_bone);
                                    }
                                }
                                Constraint::Transform(tc) => act.locate_bone = Some(tc.source_bone),
                                Constraint::Path(pc) => {
                                    if let Some(&b) = pc.bones.first() {
                                        act.locate_bone = Some(b);
                                    }
                                }
                                Constraint::Slider(s) => act.locate_bone = s.driver_bone,
                            }
                        }
                    }
                });
        });

    act
}

// 读取支持启停的约束（IK / 物理）开关状态
fn constraint_is_enabled(c: &Constraint) -> Option<bool> {
    match c {
        Constraint::Ik(x) => Some(x.enabled),
        Constraint::Physics(x) => Some(x.enabled),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::{
        BlendMode, BoneData, BonePose, BoneWeight, Color, InheritMode, MeshAttachment, SlotData,
        Vec2 as CoreVec2, compile_skeleton,
    };

    fn make_bone(name: &str, parent: Option<usize>) -> BoneData {
        BoneData {
            name: name.to_string(),
            parent,
            length: 40.0,
            inherit: InheritMode::Normal,
            setup: BonePose::default(),
            control: None,
        }
    }

    #[test]
    fn selected_part_scope_matches_weighted_mesh_and_contiguous_physics_without_leaking_parent() {
        let mut app = SericApp::new();
        let mut skel = app.document.skeleton.clone();
        skel.skins.clear();
        skel.animations.clear();
        skel.draw_order_groups.clear();
        skel.hierarchy_groups.clear();
        skel.control_pins.clear();
        skel.bones = vec![
            make_bone("root", None),
            make_bone("头部", Some(0)),
            make_bone("前发1", Some(1)),
            make_bone("前发2", Some(2)),
            make_bone("右鬓发", Some(1)),
            make_bone("大臂", Some(0)),
            make_bone("小臂", Some(5)),
            make_bone("IK目标", Some(0)),
        ];
        // 前发网格挂在头部下，但顶点权重绑到前发1（前发2为其连续物理子骨）
        let hair_mesh = MeshAttachment {
            name: "前发".to_string(),
            vertices: vec![CoreVec2::new(0.0, 0.0)],
            uvs: vec![CoreVec2::new(0.0, 0.0)],
            indices: Vec::new(),
            weights: vec![vec![BoneWeight {
                bone_index: 2,
                weight: 1.0,
                local_pos: CoreVec2::new(0.0, 0.0),
            }]],
            color: Color::WHITE,
            texture_id: 1,
            parent_mesh: None,
        };
        skel.slots = vec![SlotData {
            name: "前发".to_string(),
            bone_index: 1,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(hair_mesh)),
            extra_attachments: Vec::new(),
        }];
        skel.constraints = vec![
            Constraint::Physics(PhysicsConstraint::new_default("前发1_物理".to_string(), 2)),
            Constraint::Physics(PhysicsConstraint::new_default("前发2_物理".to_string(), 3)),
            Constraint::Physics(PhysicsConstraint::new_default("右鬓发_物理".to_string(), 4)),
            Constraint::Ik(IkConstraint {
                name: "IK_手臂".to_string(),
                bones: vec![5, 6],
                target_bone: 7,
                mix: 1.0,
                bend_positive: true,
                softness: 0.0,
                compress: false,
                stretch: false,
                uniform: false,
                enabled: true,
            }),
        ];
        compile_skeleton(&mut skel).unwrap();
        app.document.skeleton = skel;

        // 1. 选中“前发”网格插槽 -> 应定位到前发1+前发2整组物理链，不混入右鬓发
        let scope_hair = SelectedPartScope::from_selection(&app.document.skeleton, &[1], &[0]);
        assert!(scope_hair.matches_constraint(&app.document.skeleton.constraints[0]));
        assert!(scope_hair.matches_constraint(&app.document.skeleton.constraints[1]));
        assert!(!scope_hair.matches_constraint(&app.document.skeleton.constraints[2]));
        assert!(!scope_hair.matches_constraint(&app.document.skeleton.constraints[3]));

        // 2. 仅选中“头部”骨骼（未选前发图像）-> 头部本身无物理，不把全部发丝物理倒出来
        let scope_head = SelectedPartScope::from_selection(&app.document.skeleton, &[1], &[]);
        assert_eq!(scope_head.count_related_ik_physics(&app.document.skeleton), (0, 0));

        // 3. 选中 IK 链骨或目标骨 -> 精准命中对应 IK 组
        let scope_ik = SelectedPartScope::from_selection(&app.document.skeleton, &[7], &[]);
        assert_eq!(scope_ik.count_related_ik_physics(&app.document.skeleton), (1, 0));
        assert!(scope_ik.matches_constraint(&app.document.skeleton.constraints[3]));
    }
}
