//从骨架、插槽和分组生成大纲行，绘制和拖放共用同一份归属索引。
use super::OutlinerRow;
use seric_core::SkeletonData;
use std::collections::HashSet;

pub(super) struct OutlinerHierarchy {
    roots: Vec<usize>,
    children: Vec<Vec<usize>>,
    slots: Vec<Vec<usize>>,
    pub bone_group: Vec<Option<usize>>,
    pub slot_group: Vec<Option<usize>>,
}

impl OutlinerHierarchy {
    //同一条目被多次分组时采用最后一次声明。
    pub fn new(data: &SkeletonData) -> Self {
        let mut tree = Self {
            roots: Vec::new(),
            children: vec![Vec::new(); data.bones.len()],
            slots: vec![Vec::new(); data.bones.len()],
            bone_group: vec![None; data.bones.len()],
            slot_group: vec![None; data.slots.len()],
        };
        for (i, bone) in data.bones.iter().enumerate() {
            if let Some(children) = bone
                .parent
                .filter(|&p| p != i)
                .and_then(|p| tree.children.get_mut(p))
            {
                children.push(i);
            } else {
                tree.roots.push(i);
            }
        }
        for (i, slot) in data.slots.iter().enumerate() {
            if let Some(slots) = tree.slots.get_mut(slot.bone_index) {
                slots.push(i);
            }
        }
        for (group, members) in data.hierarchy_groups.iter().enumerate() {
            for &i in &members.bones {
                if let Some(owner) = tree.bone_group.get_mut(i) {
                    *owner = Some(group);
                }
            }
            for &i in &members.slots {
                if let Some(owner) = tree.slot_group.get_mut(i) {
                    *owner = Some(group);
                }
            }
        }
        tree
    }

    //分组沿骨骼父链继承，显式换组时从新分组建立子树。
    pub fn rows(
        &self,
        data: &SkeletonData,
        collapsed: &HashSet<usize>,
        query: &str,
    ) -> Vec<OutlinerRow> {
        let mut rows =
            Vec::with_capacity(data.bones.len() + data.slots.len() + data.hierarchy_groups.len());
        if !query.is_empty() {
            self.search_rows(data, query, &mut rows);
            return rows;
        }
        if data.hierarchy_groups.is_empty() {
            self.push_subtrees(&mut rows, &self.roots, None, false, collapsed);
            return rows;
        }
        let mut scope = self.bone_group.clone();
        for &i in &data.update_order {
            if let Some(parent) = data.bones.get(i).and_then(|bone| bone.parent)
                && scope[i].is_none()
            {
                scope[i] = scope.get(parent).copied().flatten();
            }
        }
        for (index, group) in data.hierarchy_groups.iter().enumerate() {
            let owner = Some(index);
            let roots: Vec<_> = group
                .bones
                .iter()
                .copied()
                .filter(|&i| {
                    self.bone_group.get(i) == Some(&owner)
                        && data.bones[i]
                            .parent
                            .and_then(|p| scope.get(p))
                            .copied()
                            .flatten()
                            != owner
                })
                .collect();
            let direct_slots: Vec<_> = group
                .slots
                .iter()
                .copied()
                .filter(|&i| {
                    self.slot_group.get(i) == Some(&owner)
                        && scope.get(data.slots[i].bone_index) != Some(&owner)
                })
                .collect();
            rows.push(OutlinerRow::Group {
                group_idx: index,
                has_kids: !roots.is_empty() || !direct_slots.is_empty(),
                is_collapsed: group.collapsed,
            });
            if group.collapsed {
                continue;
            }
            self.push_subtrees(
                &mut rows,
                &roots,
                owner,
                !direct_slots.is_empty(),
                collapsed,
            );
            for (pos, &slot_idx) in direct_slots.iter().enumerate() {
                rows.push(OutlinerRow::Slot {
                    slot_idx,
                    bone_idx: data.slots[slot_idx].bone_index,
                    depth: 1,
                    is_last: pos + 1 == direct_slots.len(),
                    anc_mask: 0,
                });
            }
        }
        let ungrouped: Vec<_> = self
            .roots
            .iter()
            .copied()
            .filter(|&i| scope[i].is_none())
            .collect();
        self.push_subtrees(&mut rows, &ungrouped, None, false, collapsed);
        rows
    }

    //搜索穿过折叠分组，保留骨骼前序和原始插槽顺序。
    fn search_rows(&self, data: &SkeletonData, query: &str, rows: &mut Vec<OutlinerRow>) {
        let mut stack: Vec<_> = self.roots.iter().rev().copied().collect();
        while let Some(bone_idx) = stack.pop() {
            let mut slots = self.slots[bone_idx]
                .iter()
                .copied()
                .filter(|&s| data.slots[s].name.to_lowercase().contains(query))
                .peekable();
            if data.bones[bone_idx].name.to_lowercase().contains(query) || slots.peek().is_some() {
                rows.push(OutlinerRow::Bone {
                    bone_idx,
                    depth: 0,
                    has_kids: !self.children[bone_idx].is_empty()
                        || !self.slots[bone_idx].is_empty(),
                    is_collapsed: false,
                    is_last: true,
                    anc_mask: 0,
                });
                while let Some(slot_idx) = slots.next() {
                    rows.push(OutlinerRow::Slot {
                        slot_idx,
                        bone_idx,
                        depth: 1,
                        is_last: slots.peek().is_none(),
                        anc_mask: 0,
                    });
                }
            }
            stack.extend(self.children[bone_idx].iter().rev().copied());
        }
    }

    //一次前序遍历输出可见行，连接线标记随栈传给后代。
    fn push_subtrees(
        &self,
        rows: &mut Vec<OutlinerRow>,
        roots: &[usize],
        group: Option<usize>,
        trailing_slots: bool,
        collapsed: &HashSet<usize>,
    ) {
        let depth = u16::from(group.is_some());
        let mut stack: Vec<_> = roots
            .iter()
            .enumerate()
            .rev()
            .map(|(pos, &i)| (i, depth, !trailing_slots && pos + 1 == roots.len(), 0u64))
            .collect();
        while let Some((bone_idx, depth, is_last, anc_mask)) = stack.pop() {
            let mut slots = self.slots[bone_idx]
                .iter()
                .copied()
                .filter(|&s| self.slot_group[s].is_none() || self.slot_group[s] == group)
                .peekable();
            let mut children = self.children[bone_idx]
                .iter()
                .rev()
                .copied()
                .filter(|&b| self.bone_group[b].is_none() || self.bone_group[b] == group)
                .peekable();
            let has_children = children.peek().is_some();
            let is_collapsed = collapsed.contains(&bone_idx);
            rows.push(OutlinerRow::Bone {
                bone_idx,
                depth,
                has_kids: has_children || slots.peek().is_some(),
                is_collapsed,
                is_last,
                anc_mask,
            });
            if is_collapsed {
                continue;
            }
            let mask = if !is_last && (1..=64).contains(&depth) {
                anc_mask | (1 << (depth - 1))
            } else {
                anc_mask
            };
            let depth = depth.saturating_add(1);
            while let Some(slot_idx) = slots.next() {
                rows.push(OutlinerRow::Slot {
                    slot_idx,
                    bone_idx,
                    depth,
                    is_last: !has_children && slots.peek().is_none(),
                    anc_mask: mask,
                });
            }
            for (pos, child) in children.enumerate() {
                stack.push((child, depth, pos == 0, mask));
            }
        }
    }
}
