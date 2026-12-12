// 骨架校验、拓扑排序、骨骼删除重排与 JSON 工程读写

use crate::model::{BoneData, Constraint, SkeletonData};

// 校验骨架引用关系、同步链接网格、排序全部关键帧轨道并生成骨骼拓扑更新顺序
pub fn compile_skeleton(data: &mut SkeletonData) -> Result<(), String> {
    data.sync_linked_meshes();
    crate::validation::validate_geometry(data)?;
    let bone_count = data.bones.len();
    let slot_count = data.slots.len();

    let mut state = vec![0u8; bone_count];
    let mut order = Vec::with_capacity(bone_count);
    for i in 0..bone_count {
        if state[i] == 0 {
            visit_bone(i, &data.bones, &mut state, &mut order)?;
        }
    }
    data.update_order = order;
    static TOPOLOGY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    data.topology_revision = TOPOLOGY.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    for (slot_idx, slot) in data.slots.iter().enumerate() {
        if slot.bone_index >= bone_count {
            return Err(format!(
                "插槽[{slot_idx}] '{}' 引用的骨骼索引 {} 越界",
                slot.name, slot.bone_index
            ));
        }
    }

    for anim in &mut data.animations {
        if !anim.duration.is_finite() || anim.duration < 0.0 {
            return Err(format!("动画 '{}' 的时长不能为负数", anim.name));
        }
        for track in &mut anim.bone_tracks {
            if track.bone_index >= bone_count {
                return Err(format!(
                    "动画 '{}' 骨骼轨道引用的索引 {} 越界",
                    anim.name, track.bone_index
                ));
            }
            track.translate.sort_by(|a, b| a.time.total_cmp(&b.time));
            for keys in [&mut track.rotate, &mut track.translate_x, &mut track.translate_y,
                &mut track.scale_x, &mut track.scale_y, &mut track.shear_x, &mut track.shear_y] {
                keys.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            track.scale.sort_by(|a, b| a.time.total_cmp(&b.time));
            track.shear.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for st in &mut anim.slot_tracks {
            if st.slot_index >= slot_count {
                return Err(format!(
                    "动画 '{}' 插槽轨道引用的索引 {} 越界",
                    anim.name, st.slot_index
                ));
            }
            st.color.sort_by(|a, b| a.time.total_cmp(&b.time));
            st.dark_color.sort_by(|a, b| a.time.total_cmp(&b.time));
            st.visible.sort_by(|a, b| a.time.total_cmp(&b.time));
            st.attachment.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for dt in &mut anim.deform_tracks {
            if dt.slot_index >= slot_count {
                return Err(format!(
                    "动画 '{}' FFD 变形轨道引用的插槽索引 {} 越界",
                    anim.name, dt.slot_index
                ));
            }
            dt.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for ik_t in &mut anim.ik_tracks {
            ik_t.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for tc_t in &mut anim.transform_tracks {
            tc_t.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for pc_t in &mut anim.path_tracks {
            pc_t.position.sort_by(|a, b| a.time.total_cmp(&b.time));
            pc_t.spacing.sort_by(|a, b| a.time.total_cmp(&b.time));
            pc_t.mix.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for phy_t in &mut anim.physics_tracks {
            phy_t.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for ptl_t in &mut anim.particle_tracks {
            ptl_t.rate_scale.sort_by(|a, b| a.time.total_cmp(&b.time));
            ptl_t.burst.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for tr_t in &mut anim.trail_tracks {
            tr_t.active.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        for bp_t in &mut anim.blend_pad_tracks {
            bp_t.xy.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        anim.draw_order.sort_by(|a, b| a.time.total_cmp(&b.time));
        if anim.events.iter().any(|event| !event.time.is_finite()) {
            return Err(format!("动画 '{}' 包含无效的事件时间", anim.name));
        }
        anim.events.sort_by(|a, b| a.time.total_cmp(&b.time));
    }

    Ok(())
}

// 删除指定非根骨骼，将直接子骨骼重挂到其父骨骼并重排全部骨骼与插槽索引
pub fn remove_bone(data: &mut SkeletonData, bone_idx: usize) -> Result<(), String> {
    if bone_idx == 0 || bone_idx >= data.bones.len() {
        return Err("不能删除根骨骼或无效索引".to_string());
    }
    crate::deform::remove_bone_offsets(data, bone_idx);
    let parent_of_removed = data.bones[bone_idx].parent;
    data.bones.remove(bone_idx);

    for bone in &mut data.bones {
        if bone.parent == Some(bone_idx) {
            bone.parent = parent_of_removed;
        }
        if let Some(p) = &mut bone.parent
            && *p > bone_idx
        {
            *p -= 1;
        }
    }

    // 记录旧插槽到新插槽的映射，便于同步修复插槽轨道与绘制顺序帧
    let mut slot_remap: Vec<Option<usize>> = Vec::with_capacity(data.slots.len());
    let mut new_slots = Vec::with_capacity(data.slots.len());
    for mut slot in data.slots.drain(..) {
        if slot.bone_index == bone_idx {
            slot_remap.push(None);
        } else {
            if slot.bone_index > bone_idx {
                slot.bone_index -= 1;
            }
            slot_remap.push(Some(new_slots.len()));
            new_slots.push(slot);
        }
    }
    data.slots = new_slots;

    // 同步重排约束引用的骨骼/插槽索引，并移除引用已删除骨骼的失效约束
    let remap_bone = |idx: usize| -> Option<usize> {
        if idx == bone_idx {
            None
        } else if idx > bone_idx {
            Some(idx - 1)
        } else {
            Some(idx)
        }
    };
    for sample in data.blend_pads.iter_mut().flat_map(|pad| &mut pad.samples) {
        sample.bone_deltas.retain_mut(|delta| {
            let Some(index) = remap_bone(delta.bone_index) else { return false };
            delta.bone_index = index;
            true
        });
        let remap_slot = |i: usize| slot_remap.get(i).copied().flatten();
        sample.slot_deforms.retain_mut(|delta| {
            let Some(index) = remap_slot(delta.slot_index) else { return false };
            delta.slot_index = index;
            true
        });
        if let Some(order) = &mut sample.draw_order {
            *order = order.iter().copied().filter_map(remap_slot).collect();
        }
    }
    for skin in &mut data.skins {
        skin.entries.retain_mut(|entry| {
            if let Some(i) = slot_remap.get(entry.slot_index).copied().flatten() {
                entry.slot_index = i;
                true
            } else { false }
        });
        skin.bones = skin.bones.iter().copied().filter_map(remap_bone).collect();
    }
    for group in &mut data.draw_order_groups {
        group.slots = group
            .slots
            .iter()
            .filter_map(|&s| slot_remap.get(s).copied().flatten())
            .collect();
    }
    for group in &mut data.hierarchy_groups {
        group.bones = group.bones.iter().copied().filter_map(remap_bone).collect();
        group.slots = group
            .slots
            .iter()
            .filter_map(|&s| slot_remap.get(s).copied().flatten())
            .collect();
    }
    data.control_pins.retain_mut(|pin| {
        if let Some(ns) = slot_remap.get(pin.slot_index).copied().flatten() {
            pin.slot_index = ns;
            true
        } else {
            false
        }
    });
    for attachment in data.attachments_mut() {
        use crate::Attachment;
        let weights = match attachment {
            Attachment::Mesh(mesh) => {
                if let Some(link) = &mut mesh.parent_mesh {
                    if let Some(new_slot) = slot_remap.get(link.slot_index).copied().flatten() {
                        link.slot_index = new_slot;
                    } else {
                        mesh.parent_mesh = None;
                    }
                }
                &mut mesh.weights
            }
            Attachment::Path(path) => &mut path.weights,
            Attachment::Clipping(clip) => {
                if let Some(end) = clip.end_slot {
                    clip.end_slot = slot_remap.get(..=end).and_then(|prior| prior.iter().rev().copied().flatten().next());
                }
                &mut clip.weights
            }
            Attachment::BoundingBox(bbox) => &mut bbox.weights,
            Attachment::Region(_) | Attachment::Point(_) | Attachment::Particle(_) | Attachment::Trail(_) => continue,
        };
        for influences in weights {
            influences.retain_mut(|w| {
                if let Some(i) = remap_bone(w.bone_index) { w.bone_index = i; true } else { false }
            });
            let total: f32 = influences.iter().map(|w| w.weight).sum();
            if total > 0.0 { for w in influences { w.weight /= total; } }
        }
    }
    let mut constraint_remap: Vec<Option<usize>> = Vec::with_capacity(data.constraints.len());
    let mut new_constraints = Vec::with_capacity(data.constraints.len());
    for c in data.constraints.drain(..) {
        let remapped = match c {
            Constraint::Ik(mut ik) => {
                ik.bones = ik.bones.into_iter().filter_map(remap_bone).collect();
                match remap_bone(ik.target_bone) {
                    Some(t) if !ik.bones.is_empty() => {
                        ik.target_bone = t;
                        Some(Constraint::Ik(ik))
                    }
                    _ => None,
                }
            }
            Constraint::Transform(mut tc) => {
                tc.target_bones = tc.target_bones.into_iter().filter_map(remap_bone).collect();
                match remap_bone(tc.source_bone) {
                    Some(s) if !tc.target_bones.is_empty() => {
                        tc.source_bone = s;
                        Some(Constraint::Transform(tc))
                    }
                    _ => None,
                }
            }
            Constraint::Path(mut pc) => {
                pc.bones = pc.bones.into_iter().filter_map(remap_bone).collect();
                match slot_remap.get(pc.path_slot).copied().flatten() {
                    Some(s) if !pc.bones.is_empty() => {
                        pc.path_slot = s;
                        Some(Constraint::Path(pc))
                    }
                    _ => None,
                }
            }
            Constraint::Physics(mut phy) => remap_bone(phy.bone_index).map(|b| {
                phy.bone_index = b;
                Constraint::Physics(phy)
            }),
            Constraint::Slider(mut sl) => {
                sl.driver_bone = sl.driver_bone.and_then(remap_bone);
                sl.targets.retain_mut(|t| match t.kind {
                    crate::PropertyTargetKind::BoneTranslateX
                    | crate::PropertyTargetKind::BoneTranslateY
                    | crate::PropertyTargetKind::BoneRotation
                    | crate::PropertyTargetKind::BoneScaleX
                    | crate::PropertyTargetKind::BoneScaleY
                    | crate::PropertyTargetKind::BoneShearX => {
                        if let Some(nb) = remap_bone(t.target_index) {
                            t.target_index = nb;
                            true
                        } else {
                            false
                        }
                    }
                    crate::PropertyTargetKind::SlotAlpha => {
                        if let Some(ns) = slot_remap.get(t.target_index).copied().flatten() {
                            t.target_index = ns;
                            true
                        } else {
                            false
                        }
                    }
                    _ => true,
                });
                Some(Constraint::Slider(sl))
            }
        };
        if let Some(valid_c) = remapped {
            constraint_remap.push(Some(new_constraints.len()));
            new_constraints.push(valid_c);
        } else {
            constraint_remap.push(None);
        }
    }
    data.constraints = new_constraints;
    remap_constraint_scopes(data, &constraint_remap);
    for anim in &mut data.animations {
        anim.bone_tracks.retain(|t| t.bone_index != bone_idx);
        for track in &mut anim.bone_tracks {
            if track.bone_index > bone_idx {
                track.bone_index -= 1;
            }
        }
        anim.slot_tracks.retain_mut(|st| match slot_remap.get(st.slot_index).copied().flatten() {
            Some(new_idx) => {
                st.slot_index = new_idx;
                true
            }
            None => false,
        });
        anim.deform_tracks.retain_mut(|dt| match slot_remap.get(dt.slot_index).copied().flatten() {
            Some(new_idx) => {
                dt.slot_index = new_idx;
                true
            }
            None => false,
        });
        anim.particle_tracks.retain_mut(|pt| match slot_remap.get(pt.slot_index).copied().flatten() {
            Some(new_idx) => {
                pt.slot_index = new_idx;
                true
            }
            None => false,
        });
        anim.trail_tracks.retain_mut(|tt| match slot_remap.get(tt.slot_index).copied().flatten() {
            Some(new_idx) => {
                tt.slot_index = new_idx;
                true
            }
            None => false,
        });
        remap_constraint_tracks(anim, &constraint_remap);
        for dk in &mut anim.draw_order {
            dk.order = dk
                .order
                .iter()
                .filter_map(|&old| slot_remap.get(old).copied().flatten())
                .collect();
        }
    }

    compile_skeleton(data)
}

//沿父链迭代检查环，再把这一段倒序写成父骨骼优先的顺序。
fn visit_bone(mut idx: usize, bones: &[BoneData], state: &mut [u8], order: &mut Vec<usize>) -> Result<(), String> {
    let begin = order.len();
    while state[idx] != 2 {
        if state[idx] == 1 { return Err(format!("骨骼 '{}' 存在父子循环依赖", bones[idx].name)); }
        state[idx] = 1;
        order.push(idx);
        let Some(parent) = bones[idx].parent else { break; };
        if parent >= bones.len() { return Err(format!("骨骼 '{}' 的父骨骼索引 {parent} 越界", bones[idx].name)); }
        idx = parent;
    }
    order[begin..].reverse();
    for &visited in &order[begin..] { state[visited] = 2; }
    Ok(())
}

// 序列化为可读的 .seric 工程 JSON
pub fn to_json_string(data: &SkeletonData) -> Result<String, String> {
    serde_json::to_string_pretty(data).map_err(|e| format!("序列化 JSON 失败: {e}"))
}

// 解析 .seric 工程 JSON 并执行编译校验
pub fn from_json_str(json: &str) -> Result<SkeletonData, String> {
    let mut data: SkeletonData =
        serde_json::from_str(json).map_err(|e| format!("解析 JSON 失败: {e}"))?;
    compile_skeleton(&mut data)?;
    Ok(data)
}

//约束列表删减后，同步皮肤启用项和属性驱动的目标。
pub fn remap_constraint_scopes(data: &mut SkeletonData, constraint_remap: &[Option<usize>]) {
    for skin in &mut data.skins {
        skin.constraints = skin
            .constraints
            .iter()
            .filter_map(|&c| constraint_remap.get(c).copied().flatten())
            .collect();
    }
    for c in &mut data.constraints {
        if let Constraint::Slider(sl) = c {
            sl.targets.retain_mut(|t| match t.kind {
                crate::PropertyTargetKind::IkMix
                | crate::PropertyTargetKind::PhysicsWind
                | crate::PropertyTargetKind::PhysicsStrength
                | crate::PropertyTargetKind::PhysicsMix
                | crate::PropertyTargetKind::PathPosition
                | crate::PropertyTargetKind::TransformMix => {
                    if let Some(nc) = constraint_remap.get(t.target_index).copied().flatten() {
                        t.target_index = nc;
                        true
                    } else {
                        false
                    }
                }
                _ => true,
            });
        }
    }
}

//同步动画轨道中的约束索引。
pub fn remap_constraint_tracks(anim: &mut crate::Animation, constraint_remap: &[Option<usize>]) {
    anim.ik_tracks.retain_mut(|it| match constraint_remap.get(it.constraint_index).copied().flatten() {
        Some(new_idx) => {
            it.constraint_index = new_idx;
            true
        }
        None => false,
    });
    anim.transform_tracks.retain_mut(|tt| match constraint_remap.get(tt.constraint_index).copied().flatten() {
        Some(new_idx) => {
            tt.constraint_index = new_idx;
            true
        }
        None => false,
    });
    anim.path_tracks.retain_mut(|pt| match constraint_remap.get(pt.constraint_index).copied().flatten() {
        Some(new_idx) => {
            pt.constraint_index = new_idx;
            true
        }
        None => false,
    });
    anim.physics_tracks.retain_mut(|pt| match constraint_remap.get(pt.constraint_index).copied().flatten() {
        Some(new_idx) => {
            pt.constraint_index = new_idx;
            true
        }
        None => false,
    });
}

// 调整装配默认绘制顺序中的插槽位置，并同步重映射骨架内全部插槽索引引用，返回旧索引→新索引映射表
pub fn reorder_slot(
    data: &mut SkeletonData,
    from_idx: usize,
    to_idx: usize,
) -> Result<Vec<usize>, String> {
    let n = data.slots.len();
    if from_idx >= n || to_idx >= n {
        return Err("插槽重排索引越界".to_string());
    }
    if from_idx == to_idx {
        return Ok((0..n).collect());
    }
    let slot = data.slots.remove(from_idx);
    data.slots.insert(to_idx, slot);

    // 构造 old_to_new 映射表
    let mut old_to_new = vec![0usize; n];
    for old_i in 0..n {
        old_to_new[old_i] = if old_i == from_idx {
            to_idx
        } else if from_idx < to_idx && old_i > from_idx && old_i <= to_idx {
            old_i - 1
        } else if to_idx < from_idx && old_i >= to_idx && old_i < from_idx {
            old_i + 1
        } else {
            old_i
        };
    }

    for sample in data.blend_pads.iter_mut().flat_map(|pad| &mut pad.samples) {
        for delta in &mut sample.slot_deforms {
            if let Some(&index) = old_to_new.get(delta.slot_index) { delta.slot_index = index; }
        }
        if let Some(order) = &mut sample.draw_order {
            for slot in order {
                if let Some(&index) = old_to_new.get(*slot) { *slot = index; }
            }
        }
    }
    for skin in &mut data.skins {
        for entry in &mut skin.entries {
            if let Some(&ni) = old_to_new.get(entry.slot_index) {
                entry.slot_index = ni;
            }
        }
    }
    for att in data.attachments_mut() {
        match att {
            crate::Attachment::Mesh(m) => {
                if let Some(link) = &mut m.parent_mesh
                    && let Some(&ni) = old_to_new.get(link.slot_index)
                {
                    link.slot_index = ni;
                }
            }
            crate::Attachment::Clipping(c) => {
                if let Some(end) = c.end_slot
                    && let Some(&ni) = old_to_new.get(end)
                {
                    c.end_slot = Some(ni);
                }
            }
            _ => {}
        }
    }
    for c in &mut data.constraints {
        match c {
            Constraint::Path(pc) => {
                if let Some(&ni) = old_to_new.get(pc.path_slot) {
                    pc.path_slot = ni;
                }
            }
            Constraint::Slider(sl) => {
                for t in &mut sl.targets {
                    if t.kind == crate::PropertyTargetKind::SlotAlpha
                        && let Some(&ni) = old_to_new.get(t.target_index)
                    {
                        t.target_index = ni;
                    }
                }
            }
            _ => {}
        }
    }
    for anim in &mut data.animations {
        for st in &mut anim.slot_tracks {
            if let Some(&ni) = old_to_new.get(st.slot_index) {
                st.slot_index = ni;
            }
        }
        for dt in &mut anim.deform_tracks {
            if let Some(&ni) = old_to_new.get(dt.slot_index) {
                dt.slot_index = ni;
            }
        }
        for pt in &mut anim.particle_tracks {
            if let Some(&ni) = old_to_new.get(pt.slot_index) {
                pt.slot_index = ni;
            }
        }
        for tt in &mut anim.trail_tracks {
            if let Some(&ni) = old_to_new.get(tt.slot_index) {
                tt.slot_index = ni;
            }
        }
        for dk in &mut anim.draw_order {
            for s in &mut dk.order {
                if let Some(&ni) = old_to_new.get(*s) {
                    *s = ni;
                }
            }
        }
    }
    for g in &mut data.draw_order_groups {
        for s in &mut g.slots {
            if let Some(&ni) = old_to_new.get(*s) {
                *s = ni;
            }
        }
    }
    for g in &mut data.hierarchy_groups {
        for s in &mut g.slots {
            if let Some(&ni) = old_to_new.get(*s) {
                *s = ni;
            }
        }
    }
    for pin in &mut data.control_pins {
        if let Some(&ni) = old_to_new.get(pin.slot_index) {
            pin.slot_index = ni;
        }
    }
    Ok(old_to_new)
}

#[cfg(test)]
mod hierarchy_tests {
    use super::*;

    //长父链可从任意索引开始排列，末端闭环应得到错误。
    #[test]
    fn compiles_deep_reversed_chain_and_reports_cycle() {
        let bone = crate::demo::create_demo_skeleton().bones.remove(0);
        let mut bones = vec![bone; 4096];
        for (i,bone) in bones.iter_mut().take(4095).enumerate() { bone.parent = Some(i+1); }
        let mut order = Vec::new();
        visit_bone(0, &bones, &mut vec![0; bones.len()], &mut order).unwrap();
        assert!(order.into_iter().eq((0..bones.len()).rev()));
        bones.last_mut().unwrap().parent = Some(0);
        assert!(visit_bone(0, &bones, &mut vec![0; bones.len()], &mut Vec::new()).is_err());
    }

    #[test]
    fn reorder_slot_remaps_groups_pins_and_tracks() {
        let mut skel = crate::demo::create_demo_skeleton();
        assert!(skel.slots.len() >= 3);
        let orig_name_0 = skel.slots[0].name.clone();
        let orig_name_2 = skel.slots[2].name.clone();
        skel.hierarchy_groups.push(crate::HierarchyGroup {
            name: "G".to_string(),
            color: [96, 178, 236],
            collapsed: false,
            bones: Vec::new(),
            slots: vec![0, 2],
        });
        skel.control_pins.push(crate::ControlPin {
            name: "P0".to_string(),
            slot_index: 0,
            rest_pos: crate::Vec2::ZERO,
            radius: 0.0,
            locked: false,
        });
        let map = reorder_slot(&mut skel, 0, 2).unwrap();
        assert_eq!(map[0], 2);
        assert_eq!(skel.slots[2].name, orig_name_0);
        assert_eq!(skel.slots[1].name, orig_name_2);
        assert_eq!(skel.hierarchy_groups[0].slots, vec![2, 1]);
        assert_eq!(skel.control_pins[0].slot_index, 2);
        assert!(compile_skeleton(&mut skel).is_ok());
    }
}
