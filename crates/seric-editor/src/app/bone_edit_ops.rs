// 编辑器内置骨骼镜像复制（水平/垂直，世界空间精确重算，连带复制挂接插槽）、原地翻转与复制粘贴

use super::{EditorMode, KeyChannels, SericApp};
use seric_core::{
    Affine2D, Attachment, BoneData, BonePose, SlotData, compile_skeleton,
    decompose_affine_to_pose, shortest_angle_diff,
};
use std::collections::{HashMap, HashSet};

// 镜像复制与翻转方向
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlipAxis {
    Horizontal,
    Vertical,
}

// 骨骼剪贴板中的单个层级节点
#[derive(Clone)]
pub struct CopiedBoneNode {
    pub bone: BoneData,
    pub local_parent: Option<usize>,
}

// 随骨骼剪贴板一并复制的挂接插槽（记录来源所属骨骼的剪贴板局部下标）
#[derive(Clone)]
pub struct CopiedSlotNode {
    pub slot: SlotData,
    pub local_bone: usize,
}

// 骨骼复制剪贴板（保留子链内部父子拓扑、挂接插槽与来源父级，支持同级或跨父级粘贴）
#[derive(Clone, Default)]
pub struct BoneClipboard {
    pub nodes: Vec<CopiedBoneNode>,
    pub slots: Vec<CopiedSlotNode>,
    pub source_bone_to_local: HashMap<usize, usize>,
    pub source_roots: Vec<usize>,
    pub source_external_parent: Option<usize>,
}

impl SericApp {
    // 按世界空间对称轴（根骨中心）水平或垂直镜像复制选中骨骼及其完整子链
    pub fn mirror_selected_bones(&mut self, axis: FlipAxis) -> usize {
        self.sanitize_bone_selection();
        let bone_count = self.document.skeleton.bones.len();
        let roots: Vec<usize> = self
            .top_level_selected_bones()
            .into_iter()
            .filter(|&b| b > 0 && b < bone_count)
            .collect();
        if roots.is_empty() {
            self.status_message = "请先选中一根或多根非根骨骼再执行镜像复制".to_string();
            return 0;
        }

        let ordered = self.collect_subtrees_topological(&roots);
        if ordered.is_empty() {
            return 0;
        }

        let before = self.document.skeleton.clone();
        let setup_worlds = self.compute_setup_worlds();
        let root_w = setup_worlds.first().copied().unwrap_or(Affine2D::IDENTITY);
        let mut used_names: HashSet<String> = self
            .document
            .skeleton
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let mut old_to_new: HashMap<usize, usize> = HashMap::with_capacity(ordered.len());
        let mut mirrored_worlds: HashMap<usize, Affine2D> = HashMap::with_capacity(ordered.len());
        let mut new_roots = Vec::new();

        for &old_idx in &ordered {
            let src = self.document.skeleton.bones[old_idx].clone();
            let new_parent = match src.parent {
                Some(p) => old_to_new.get(&p).copied().or(Some(p)),
                None => None,
            };
            let parent_world = new_parent
                .and_then(|p| mirrored_worlds.get(&p).or_else(|| setup_worlds.get(p)).copied())
                .unwrap_or(Affine2D::IDENTITY);

            let w = setup_worlds[old_idx];
            let target_world = mirror_world_affine(w, root_w.tx, root_w.ty, axis);
            let rel = parent_world
                .inverse()
                .map(|inv| inv.mul(target_world))
                .unwrap_or(target_world);
            let mut next_setup = decompose_affine_to_pose(rel);
            if next_setup.scale_x < 0.0 {
                next_setup.rotation = wrap_deg_180(next_setup.rotation + 180.0);
                next_setup.scale_x = -next_setup.scale_x;
                next_setup.scale_y = -next_setup.scale_y;
            }
            next_setup.shear_x = -src.setup.shear_x;

            let name = mirror_bone_name(&src.name, axis, &mut used_names);
            let new_idx = self.document.skeleton.bones.len();
            self.document.skeleton.bones.push(BoneData {
                name,
                parent: new_parent,
                length: src.length,
                inherit: src.inherit,
                setup: next_setup,
                control: src.control,
            });
            old_to_new.insert(old_idx, new_idx);
            mirrored_worlds.insert(new_idx, target_world);
            if roots.contains(&old_idx) {
                new_roots.push(new_idx);
            }
        }

        // 连带复制挂接在被镜像骨骼子树上的图像插槽（镜像骨骼已含反射矩阵，局部附件自动呈镜像效果）
        let mut used_slot_names: HashSet<String> = self
            .document
            .skeleton
            .slots
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let src_slot_count = self.document.skeleton.slots.len();
        let mut copied_slots = 0usize;
        for si in 0..src_slot_count {
            let old_bi = self.document.skeleton.slots[si].bone_index;
            let Some(&new_bi) = old_to_new.get(&old_bi) else {
                continue;
            };
            let mut slot = self.document.skeleton.slots[si].clone();
            slot.bone_index = new_bi;
            slot.name = mirror_bone_name(&slot.name, axis, &mut used_slot_names);
            if let Some(att) = slot.attachment.as_mut() {
                remap_copied_attachment_bones(att, &old_to_new, true);
            }
            for att in &mut slot.extra_attachments {
                remap_copied_attachment_bones(att, &old_to_new, true);
            }
            self.document.skeleton.slots.push(slot);
            copied_slots += 1;
        }

        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("镜像复制骨骼失败: {err}");
            return 0;
        }
        if copied_slots > 0 {
            self.sync_instance_after_slot_addition();
        }

        self.document.history.record(before);
        self.clear_pending_manual_edits();
        self.document.instance.reset_physics();
        if !new_roots.is_empty() {
            self.selection.selected_bones = new_roots.clone();
            self.selection.selected_bone = new_roots[0];
        }
        self.refresh_pose();
        let axis_lbl = match axis {
            FlipAxis::Horizontal => "水平",
            FlipAxis::Vertical => "垂直",
        };
        let count = ordered.len();
        let head = self
            .document
            .skeleton
            .bones
            .get(self.selection.selected_bone)
            .map(|b| b.name.as_str())
            .unwrap_or("");
        self.status_message = if copied_slots > 0 {
            format!("已{axis_lbl}镜像复制 {count} 根骨骼与 {copied_slots} 个图像（首骨：{head}）")
        } else {
            format!("已{axis_lbl}镜像复制 {count} 根骨骼（首骨：{head}）")
        };
        count
    }

    // 原地水平或垂直翻转选中骨骼（按世界屏幕轴翻转，兼容任意旋转父骨与 Setup / Animate 双模式）
    pub fn flip_selected_bones(&mut self, axis: FlipAxis) -> bool {
        self.sanitize_bone_selection();
        let targets = self.top_level_selected_bones();
        if targets.is_empty() {
            return false;
        }

        let worlds = match self.view.mode {
            EditorMode::Setup => self.compute_setup_worlds(),
            EditorMode::Animate => {
                if self.document.instance.world_transforms.len() == self.document.skeleton.bones.len() {
                    self.document.instance.world_transforms.clone()
                } else {
                    self.compute_setup_worlds()
                }
            }
        };

        let mut next_poses: Vec<(usize, BonePose)> = Vec::with_capacity(targets.len());
        for &bi in &targets {
            let w = worlds[bi];
            let flipped_w = match axis {
                FlipAxis::Horizontal => Affine2D {
                    a: -w.a,
                    b: -w.b,
                    c: w.c,
                    d: w.d,
                    tx: w.tx,
                    ty: w.ty,
                },
                FlipAxis::Vertical => Affine2D {
                    a: w.a,
                    b: w.b,
                    c: -w.c,
                    d: -w.d,
                    tx: w.tx,
                    ty: w.ty,
                },
            };
            let parent_w = self.document.skeleton.bones[bi]
                .parent
                .and_then(|p| worlds.get(p).copied())
                .unwrap_or(Affine2D::IDENTITY);
            let rel = parent_w
                .inverse()
                .map(|inv| inv.mul(flipped_w))
                .unwrap_or(flipped_w);
            let old_pose = self.editable_pose(bi);
            let mut next_pose = normalize_flipped_pose(decompose_affine_to_pose(rel), old_pose.rotation);
            next_pose.x = old_pose.x;
            next_pose.y = old_pose.y;
            next_poses.push((bi, next_pose));
        }

        self.push_history_snapshot();
        match self.view.mode {
            EditorMode::Setup => {
                for (bi, pose) in next_poses {
                    self.document.skeleton.bones[bi].setup = pose;
                }
                self.clear_pending_manual_edits();
                self.document.instance.reset_physics();
                self.refresh_pose();
            }
            EditorMode::Animate => {
                self.document.playing = false;
                for (bi, pose) in next_poses {
                    self.apply_edited_pose_channels(bi, pose, KeyChannels::ALL);
                }
            }
        }

        let axis_lbl = match axis {
            FlipAxis::Horizontal => "水平",
            FlipAxis::Vertical => "垂直",
        };
        self.status_message = format!("已{axis_lbl}翻转 {} 根骨骼", targets.len());
        true
    }

    // 复制当前选中的骨骼及其完整子链到编辑器剪贴板
    pub fn copy_selected_bones(&mut self) -> usize {
        self.sanitize_bone_selection();
        let roots = self.top_level_selected_bones();
        if roots.is_empty() {
            return 0;
        }
        let ordered = self.collect_subtrees_topological(&roots);
        if ordered.is_empty() {
            return 0;
        }

        let mut old_to_clip: HashMap<usize, usize> = HashMap::with_capacity(ordered.len());
        let mut nodes = Vec::with_capacity(ordered.len());
        for &bi in &ordered {
            let bone = self.document.skeleton.bones[bi].clone();
            let local_parent = bone.parent.and_then(|p| old_to_clip.get(&p).copied());
            let clip_idx = nodes.len();
            old_to_clip.insert(bi, clip_idx);
            nodes.push(CopiedBoneNode { bone, local_parent });
        }

        let slots: Vec<CopiedSlotNode> = self
            .document
            .skeleton
            .slots
            .iter()
            .filter_map(|s| {
                old_to_clip.get(&s.bone_index).map(|&local_bone| CopiedSlotNode {
                    slot: s.clone(),
                    local_bone,
                })
            })
            .collect();

        let source_external_parent = self.document.skeleton.bones[roots[0]].parent;
        let count = nodes.len();
        let slot_count = slots.len();
        self.document.bone_clipboard = BoneClipboard {
            nodes,
            slots,
            source_bone_to_local: old_to_clip,
            source_roots: roots,
            source_external_parent,
        };
        self.status_message = if slot_count > 0 {
            format!("已复制 {count} 根骨骼与 {slot_count} 个挂接图像")
        } else {
            format!("已复制 {count} 根骨骼（含子链）")
        };
        count
    }

    // 将剪贴板中的骨骼粘贴到当前骨架（同骨即刻粘贴为同级副本并偏移，切到其他骨骼则粘贴为其子骨骼）
    pub fn paste_copied_bones(&mut self) -> usize {
        self.paste_copied_bones_with_offset(24.0)
    }

    // 原地复制选中的骨骼（含子链与挂接图像，同级零偏移，适合复制后立刻进入模态移动）
    pub fn duplicate_selected_bones_in_place(&mut self) -> usize {
        if self.view.mode != EditorMode::Setup {
            self.status_message = "复制骨骼请在物体（Setup）模式下使用".to_string();
            return 0;
        }
        if self.copy_selected_bones() == 0 {
            return 0;
        }
        self.paste_copied_bones_with_offset(0.0)
    }

    fn paste_copied_bones_with_offset(&mut self, same_bone_offset_x: f32) -> usize {
        self.sanitize_bone_selection();
        let clip = self.document.bone_clipboard.clone();
        if clip.nodes.is_empty() || self.document.skeleton.bones.is_empty() {
            self.status_message = "骨骼剪贴板为空，请先复制骨骼".to_string();
            return 0;
        }

        let cur_sel = self.selection.selected_bone;
        let same_as_source = clip.source_roots.contains(&cur_sel) && clip.source_external_parent.is_some();
        let target_parent = if same_as_source {
            clip.source_external_parent.unwrap_or(0)
        } else {
            cur_sel
        }
        .min(self.document.skeleton.bones.len() - 1);

        let before = self.document.skeleton.clone();
        let mut used_names: HashSet<String> = self
            .document
            .skeleton
            .bones
            .iter()
            .map(|b| b.name.clone())
            .collect();
        let mut clip_to_new: Vec<usize> = Vec::with_capacity(clip.nodes.len());
        let mut new_roots = Vec::new();

        for node in &clip.nodes {
            let parent = match node.local_parent {
                Some(lp) => Some(clip_to_new[lp]),
                None => Some(target_parent),
            };
            let mut setup = node.bone.setup;
            if node.local_parent.is_none() && same_as_source {
                setup.x += same_bone_offset_x;
            }
            let name = unique_copy_name(&node.bone.name, &mut used_names);
            let new_idx = self.document.skeleton.bones.len();
            self.document.skeleton.bones.push(BoneData {
                name,
                parent,
                length: node.bone.length,
                inherit: node.bone.inherit,
                setup,
                control: node.bone.control.clone(),
            });
            clip_to_new.push(new_idx);
            if node.local_parent.is_none() {
                new_roots.push(new_idx);
            }
        }

        let old_to_new: HashMap<usize, usize> = clip
            .source_bone_to_local
            .iter()
            .filter_map(|(&old_bi, &local_idx)| clip_to_new.get(local_idx).map(|&new_bi| (old_bi, new_bi)))
            .collect();
        let mut used_slot_names: HashSet<String> = self
            .document
            .skeleton
            .slots
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let mut pasted_slots = 0usize;
        for cs in &clip.slots {
            let Some(&new_bi) = clip_to_new.get(cs.local_bone) else {
                continue;
            };
            let mut slot = cs.slot.clone();
            slot.bone_index = new_bi;
            slot.name = unique_copy_name(&slot.name, &mut used_slot_names);
            if let Some(att) = slot.attachment.as_mut() {
                remap_copied_attachment_bones(att, &old_to_new, false);
            }
            for att in &mut slot.extra_attachments {
                remap_copied_attachment_bones(att, &old_to_new, false);
            }
            self.document.skeleton.slots.push(slot);
            pasted_slots += 1;
        }

        if let Err(err) = compile_skeleton(&mut self.document.skeleton) {
            self.document.skeleton = before;
            self.status_message = format!("粘贴骨骼失败: {err}");
            return 0;
        }
        if pasted_slots > 0 {
            self.sync_instance_after_slot_addition();
        }

        self.document.history.record(before);
        self.clear_pending_manual_edits();
        self.document.instance.reset_physics();
        if !new_roots.is_empty() {
            self.selection.selected_bones = new_roots.clone();
            self.selection.selected_bone = new_roots[0];
        }
        self.refresh_pose();
        let pname = self.document.skeleton.bones[target_parent].name.as_str();
        let count = clip.nodes.len();
        self.status_message = if pasted_slots > 0 {
            format!("已粘贴 {count} 根骨骼与 {pasted_slots} 个图像到 '{pname}' 下")
        } else {
            format!("已粘贴 {count} 根骨骼到 '{pname}' 下")
        };
        count
    }

    // 按父先子后的拓扑顺序收集多棵子树的所有骨骼下标
    fn collect_subtrees_topological(&self, roots: &[usize]) -> Vec<usize> {
        let mut visited = HashSet::new();
        let mut ordered = Vec::new();
        let mut stack: Vec<usize> = roots.iter().rev().copied().collect();
        while let Some(bi) = stack.pop() {
            if bi >= self.document.skeleton.bones.len() || !visited.insert(bi) {
                continue;
            }
            ordered.push(bi);
            let kids: Vec<usize> = self
                .document
                .skeleton
                .bones
                .iter()
                .enumerate()
                .filter_map(|(i, b)| (b.parent == Some(bi)).then_some(i))
                .collect();
            for kid in kids.into_iter().rev() {
                stack.push(kid);
            }
        }
        ordered
    }
}

// 计算骨骼在世界空间对称轴反射后的目标世界矩阵（保持右手正缩放便于继续动画编辑）
fn mirror_world_affine(w: Affine2D, axis_x: f32, axis_y: f32, axis: FlipAxis) -> Affine2D {
    let sx = w.a.hypot(w.c).max(1e-4);
    let sy = w.b.hypot(w.d).max(1e-4);
    match axis {
        FlipAxis::Horizontal => {
            let tx = 2.0 * axis_x - w.tx;
            let rot = w.c.atan2(-w.a).to_degrees();
            Affine2D::from_trs(tx, w.ty, rot, sx, sy)
        }
        FlipAxis::Vertical => {
            let ty = 2.0 * axis_y - w.ty;
            let rot = (-w.c).atan2(w.a).to_degrees();
            Affine2D::from_trs(w.tx, ty, rot, sx, sy)
        }
    }
}

// 规范化翻转后的等价旋转/缩放表达，尽量贴近原旋转角（避免 0° 水平翻转被拆成 180° + ScaleY=-1）
fn normalize_flipped_pose(mut pose: BonePose, prev_rot: f32) -> BonePose {
    if shortest_angle_diff(prev_rot, pose.rotation).abs() > 90.0 {
        pose.rotation = wrap_deg_180(pose.rotation + 180.0);
        pose.scale_x = -pose.scale_x;
        pose.scale_y = -pose.scale_y;
    }
    if pose.rotation.abs() < 1e-3 {
        pose.rotation = 0.0;
    }
    pose
}

fn wrap_deg_180(deg: f32) -> f32 {
    let mut a = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if a <= -180.0 {
        a += 360.0;
    }
    a
}

// 重映射复制/镜像插槽中引用了被复制子树骨骼的权重，并断开链接网格引用保证副本独立
fn remap_copied_attachment_bones(
    att: &mut Attachment,
    old_to_new: &HashMap<usize, usize>,
    flip_winding: bool,
) {
    let remap_weights = |weights: &mut [Vec<seric_core::BoneWeight>]| {
        for list in weights {
            for bw in list {
                if let Some(&nb) = old_to_new.get(&bw.bone_index) {
                    bw.bone_index = nb;
                }
            }
        }
    };
    match att {
        Attachment::Mesh(m) => {
            m.parent_mesh = None;
            remap_weights(&mut m.weights);
            if flip_winding {
                for tri in m.indices.chunks_exact_mut(3) {
                    tri.swap(1, 2);
                }
            }
        }
        Attachment::BoundingBox(b) => remap_weights(&mut b.weights),
        Attachment::Clipping(c) => remap_weights(&mut c.weights),
        Attachment::Path(p) => remap_weights(&mut p.weights),
        _ => {}
    }
}

// 智能生成镜像后的骨骼名称（自动互换左/右、L/R、上/下并保证全骨架唯一）
pub(crate) fn mirror_bone_name(src: &str, axis: FlipAxis, used: &mut HashSet<String>) -> String {
    let pairs: &[(&str, &str)] = match axis {
        FlipAxis::Horizontal => &[
            ("左", "右"),
            ("Left", "Right"),
            ("left", "right"),
            ("_L", "_R"),
            ("-L", "-R"),
            (".L", ".R"),
            ("L_", "R_"),
            ("_l", "_r"),
        ],
        FlipAxis::Vertical => &[
            ("上", "下"),
            ("Top", "Bottom"),
            ("Upper", "Lower"),
            ("_T", "_B"),
        ],
    };
    let mut base = None;
    for &(a, b) in pairs {
        if src.contains(a) {
            base = Some(src.replacen(a, b, 1));
            break;
        }
        if src.contains(b) {
            base = Some(src.replacen(b, a, 1));
            break;
        }
    }
    let stem = base.unwrap_or_else(|| match axis {
        FlipAxis::Horizontal => format!("{src}_镜像"),
        FlipAxis::Vertical => format!("{src}_垂直镜像"),
    });
    dedup_name(&stem, used)
}

pub(crate) fn unique_copy_name(src: &str, used: &mut HashSet<String>) -> String {
    let stem = format!("{src}_副本");
    dedup_name(&stem, used)
}

pub(crate) fn dedup_name(stem: &str, used: &mut HashSet<String>) -> String {
    if used.insert(stem.to_string()) {
        return stem.to_string();
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{stem}_{n}");
        if used.insert(cand.clone()) {
            return cand;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::{BoneData, BonePose, InheritMode, Vec2};

    fn make_bone(name: &str, parent: Option<usize>, length: f32, setup: BonePose) -> BoneData {
        BoneData {
            name: name.to_string(),
            parent,
            length,
            inherit: InheritMode::default(),
            setup,
            control: None,
        }
    }

    fn rig_with_rotated_spine_and_left_arm() -> SericApp {
        let mut app = SericApp::new();
        let mut skel = app.document.skeleton.clone();
        skel.name = "MirrorTest".to_string();
        skel.slots.clear();
        skel.animations.clear();
        skel.constraints.clear();
        skel.skins.clear();
        skel.bones = vec![
            make_bone("root", None, 0.0, BonePose::default()),
            make_bone(
                "胸腔",
                Some(0),
                80.0,
                BonePose { x: 0.0, y: 20.0, rotation: 90.0, ..Default::default() },
            ),
            make_bone(
                "左大臂",
                Some(1),
                60.0,
                // 在旋转 90° 的胸腔局部空间下，x=60 表示向上 60，y=30 表示向左 30；rotation=135° 使世界角为 225°(-135°)
                BonePose { x: 60.0, y: 30.0, rotation: 135.0, ..Default::default() },
            ),
            make_bone(
                "左小臂",
                Some(2),
                50.0,
                BonePose { x: 60.0, y: 0.0, rotation: 15.0, ..Default::default() },
            ),
        ];
        compile_skeleton(&mut skel).unwrap();
        app.document.skeleton = skel;
        app.document.instance = seric_core::SkeletonInstance::new(&app.document.skeleton);
        app.view.mode = EditorMode::Setup;
        app.refresh_pose();
        app
    }

    #[test]
    fn mirror_subtree_reflects_exact_world_positions_under_rotated_parent() {
        let mut app = rig_with_rotated_spine_and_left_arm();
        let orig_worlds = app.compute_setup_worlds();
        let orig_upper_tip = orig_worlds[2].transform_point(Vec2::new(60.0, 0.0));
        let orig_lower_tip = orig_worlds[3].transform_point(Vec2::new(50.0, 0.0));

        app.select_single_bone(2);
        let created = app.mirror_selected_bones(FlipAxis::Horizontal);
        assert_eq!(created, 2);
        assert_eq!(app.document.skeleton.bones.len(), 6);
        assert_eq!(app.document.skeleton.bones[4].name, "右大臂");
        assert_eq!(app.document.skeleton.bones[5].name, "右小臂");
        assert_eq!(app.document.skeleton.bones[4].parent, Some(1));
        assert_eq!(app.document.skeleton.bones[5].parent, Some(4));

        let worlds = app.compute_setup_worlds();
        assert!((worlds[4].tx + orig_worlds[2].tx).abs() < 1e-2);
        assert!((worlds[4].ty - orig_worlds[2].ty).abs() < 1e-2);
        let mir_upper_tip = worlds[4].transform_point(Vec2::new(60.0, 0.0));
        let mir_lower_tip = worlds[5].transform_point(Vec2::new(50.0, 0.0));
        assert!((mir_upper_tip.x + orig_upper_tip.x).abs() < 1e-2);
        assert!((mir_upper_tip.y - orig_upper_tip.y).abs() < 1e-2);
        assert!((mir_lower_tip.x + orig_lower_tip.x).abs() < 1e-2);
        assert!((mir_lower_tip.y - orig_lower_tip.y).abs() < 1e-2);
    }

    #[test]
    fn flip_bones_respects_world_axis_and_roundtrips() {
        let mut app = rig_with_rotated_spine_and_left_arm();
        // 胸腔旋转 90°（朝上），水平翻转应保持朝上（世界 +X 不变）且水平基底反向
        app.select_single_bone(1);
        let before_w = app.compute_setup_worlds()[1];
        assert!(app.flip_selected_bones(FlipAxis::Horizontal));
        let after_w = app.compute_setup_worlds()[1];
        assert!((after_w.a + before_w.a).abs() < 1e-3);
        assert!((after_w.b + before_w.b).abs() < 1e-3);
        assert!((after_w.c - before_w.c).abs() < 1e-3);
        assert!((after_w.d - before_w.d).abs() < 1e-3);
        // 再次水平翻转应还原
        assert!(app.flip_selected_bones(FlipAxis::Horizontal));
        let restored = app.compute_setup_worlds()[1];
        assert!((restored.a - before_w.a).abs() < 1e-3);
        assert!((restored.b - before_w.b).abs() < 1e-3);
        assert!((restored.c - before_w.c).abs() < 1e-3);
        assert!((restored.d - before_w.d).abs() < 1e-3);

        // 根骨垂直翻转应干净产生 ScaleY = -1 且保持 Rotation = 0°
        app.select_single_bone(0);
        assert!(app.flip_selected_bones(FlipAxis::Vertical));
        let root_pose = app.document.skeleton.bones[0].setup;
        assert!((root_pose.rotation).abs() < 1e-3);
        assert!((root_pose.scale_x - 1.0).abs() < 1e-3);
        assert!((root_pose.scale_y + 1.0).abs() < 1e-3);
    }

    #[test]
    fn copy_and_paste_bones_preserves_subtree_and_supports_sibling_or_reparent() {
        let mut app = rig_with_rotated_spine_and_left_arm();
        app.select_single_bone(2);
        assert_eq!(app.copy_selected_bones(), 2);

        // 停留在源骨直接粘贴 -> 挂在同父骨胸腔下并自动命名
        assert_eq!(app.paste_copied_bones(), 2);
        assert_eq!(app.document.skeleton.bones.len(), 6);
        assert_eq!(app.document.skeleton.bones[4].parent, Some(1));
        assert_eq!(app.document.skeleton.bones[5].parent, Some(4));
        assert_eq!(app.document.skeleton.bones[4].name, "左大臂_副本");

        // 切换到根骨再粘贴 -> 挂在根骨下成为子链
        app.select_single_bone(0);
        assert_eq!(app.paste_copied_bones(), 2);
        assert_eq!(app.document.skeleton.bones.len(), 8);
        assert_eq!(app.document.skeleton.bones[6].parent, Some(0));
        assert_eq!(app.document.skeleton.bones[7].parent, Some(6));
    }
}
