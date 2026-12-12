//按实际工程规模保存撤销历史，一个连续拖动只记录一次。

use crate::app::scene::{SceneState, SecondarySkeleton};
use seric_core::{Attachment, SkeletonData};
use std::collections::VecDeque;

const MAX_HISTORY: usize = 64;
const HISTORY_BYTES: usize = 256 * 1024 * 1024;

//快照同时记录持有的主要堆内存，撤销操作只移动工程所有权。
#[derive(Clone)]
struct Snapshot {
    change: Change,
    bytes: usize,
}

//移除角色时直接保留会话，重做只根据角色身份定位。
#[derive(Clone)]
enum Change {
    Skeleton(SkeletonData),
    Restore(usize, Box<SecondarySkeleton>),
    Remove(u64),
}

impl Snapshot {
    //交换当前内容和历史内容，角色切换后不能按旧序号删除。
    fn apply(self, current: &mut SkeletonData, scene: &mut SceneState) -> Option<Self> {
        match self.change {
            Change::Skeleton(data) => Some(Self::new(std::mem::replace(current, data))),
            Change::Restore(index, entry) => {
                let id = entry.document.id;
                scene.secondary.insert(index.min(scene.secondary.len()), *entry);
                Some(Self { change: Change::Remove(id), bytes: size_of::<Self>() })
            }
            Change::Remove(id) => {
                let index = scene.secondary.iter().position(|e| e.document.id == id)?;
                Some(Self::restore(index, scene.secondary.remove(index)))
            }
        }
    }

    //把角色自身的历史也计入预算。
    fn restore(index: usize, entry: SecondarySkeleton) -> Self {
        let hist = &entry.document.history;
        let bytes = Self::estimate(&entry.document.skeleton)
            + hist.undo_stack.iter().chain(&hist.redo_stack).map(|s| s.bytes).sum::<usize>();
        Self { change: Change::Restore(index, Box::new(entry)), bytes }
    }

    //记录骨架所有权。
    fn new(data: SkeletonData) -> Self {
        Self { bytes: Self::estimate(&data), change: Change::Skeleton(data) }
    }

    //计入网格、权重和动画控制点等主要变长数据。
    fn estimate(data: &SkeletonData) -> usize {
        fn bytes<T>(values: &Vec<T>) -> usize {
            values.capacity() * size_of::<T>()
        }
        let mut size = size_of::<SkeletonData>()
            + bytes(&data.bones)
            + bytes(&data.slots)
            + bytes(&data.textures)
            + bytes(&data.animations)
            + bytes(&data.constraints)
            + bytes(&data.skins)
            + bytes(&data.control_pins)
            + bytes(&data.blend_pads)
            + bytes(&data.audio_tracks)
            + bytes(&data.draw_order_groups)
            + bytes(&data.hierarchy_groups)
            + bytes(&data.update_order);
        for tex in &data.textures {
            size += tex.pick_alpha_edges.as_ref().map_or(0, bytes) + tex.name.capacity() + tex.path.capacity();
        }
        for slot in &data.slots {
            size += slot.name.capacity() + bytes(&slot.extra_attachments);
        }
        for skin in &data.skins {
            size += bytes(&skin.entries) + bytes(&skin.bones) + bytes(&skin.constraints);
        }
        for group in &data.draw_order_groups { size += bytes(&group.slots); }
        for group in &data.hierarchy_groups { size += bytes(&group.bones) + bytes(&group.slots); }
        for pad in &data.blend_pads {
            size += bytes(&pad.samples);
            for sample in &pad.samples {
                size += bytes(&sample.bone_deltas) + bytes(&sample.slot_deforms)
                    + sample.draw_order.as_ref().map_or(0, bytes)
                    + sample.slot_deforms.iter().map(|d| bytes(&d.offsets)).sum::<usize>();
            }
        }
        if let Some(sm) = &data.state_machine {
            size += bytes(&sm.states) + bytes(&sm.transitions) + bytes(&sm.parameters) + bytes(&sm.key_bindings);
            size += sm.transitions.iter().map(|t| bytes(&t.conditions)).sum::<usize>();
            size += sm.states.iter().filter_map(|s| s.blend_1d.as_ref()).map(|b| bytes(&b.stops)).sum::<usize>();
        }
        for a in data.attachments() {
            let (geometry, weights) = match a {
                Attachment::Mesh(m) => (
                    bytes(&m.vertices) + bytes(&m.uvs) + bytes(&m.indices),
                    &m.weights,
                ),
                Attachment::Clipping(c) => (bytes(&c.polygon), &c.weights),
                Attachment::BoundingBox(b) => (bytes(&b.polygon), &b.weights),
                Attachment::Path(p) => (bytes(&p.points), &p.weights),
                Attachment::Region(_) | Attachment::Point(_) | Attachment::Particle(_) | Attachment::Trail(_) => {
                    size += a.name().len();
                    continue;
                }
            };
            size += geometry
                + bytes(weights)
                + weights.iter().map(bytes).sum::<usize>()
                + a.name().len();
        }
        for a in &data.animations {
            size += bytes(&a.bone_tracks)
                + bytes(&a.slot_tracks)
                + bytes(&a.deform_tracks)
                + bytes(&a.ik_tracks) + bytes(&a.transform_tracks) + bytes(&a.path_tracks) + bytes(&a.physics_tracks)
                + bytes(&a.particle_tracks) + bytes(&a.trail_tracks) + bytes(&a.blend_pad_tracks)
                + bytes(&a.draw_order) + bytes(&a.events);
            for t in &a.bone_tracks {
                size += bytes(&t.translate) + bytes(&t.translate_x) + bytes(&t.translate_y)
                    + bytes(&t.scale) + bytes(&t.scale_x) + bytes(&t.scale_y) + bytes(&t.rotate)
                    + bytes(&t.shear) + bytes(&t.shear_x) + bytes(&t.shear_y);
            }
            for t in &a.slot_tracks {
                size += bytes(&t.color)
                    + bytes(&t.dark_color)
                    + bytes(&t.visible)
                    + bytes(&t.attachment);
            }
            for t in &a.deform_tracks {
                size += bytes(&t.keys) + t.keys.iter().map(|k| bytes(&k.offsets)).sum::<usize>();
            }
            for t in &a.ik_tracks {
                size += bytes(&t.keys);
            }
            for t in &a.transform_tracks {
                size += bytes(&t.keys);
            }
            for t in &a.path_tracks {
                size += bytes(&t.position) + bytes(&t.spacing) + bytes(&t.mix);
            }
            for t in &a.physics_tracks {
                size += bytes(&t.keys);
            }
            for t in &a.particle_tracks { size += bytes(&t.rate_scale) + bytes(&t.burst); }
            for t in &a.trail_tracks { size += bytes(&t.active); }
            for t in &a.blend_pad_tracks { size += bytes(&t.xy); }
            for k in &a.draw_order {
                size += bytes(&k.order);
            }
        }
        size
    }
}

//保留最近的工程状态及正在进行的拖动。
#[derive(Clone, Default)]
pub struct History {
    undo_stack: VecDeque<Snapshot>,
    redo_stack: VecDeque<Snapshot>,
    drag_before: Option<SkeletonData>,
    revision: u64,
}

impl History {
    //建立空历史。
    pub fn new() -> Self {
        Self::default()
    }

    //保留至少一次撤销，并同时约束撤销和重做快照占用。
    fn trim(&mut self) {
        let mut total: usize = self
            .undo_stack
            .iter()
            .chain(&self.redo_stack)
            .map(|s| s.bytes)
            .sum();
        while self.undo_stack.len() + self.redo_stack.len() > 1
            && (total > HISTORY_BYTES
                || self.undo_stack.len() + self.redo_stack.len() > MAX_HISTORY)
        {
            let oldest = if self.undo_stack.len() >= self.redo_stack.len() {
                self.undo_stack.pop_front()
            } else {
                self.redo_stack.pop_front()
            };
            if let Some(s) = oldest {
                total -= s.bytes;
            }
        }
    }

    //提交一次离散编辑。
    pub fn record(&mut self, before: SkeletonData) {
        self.push(Snapshot::new(before));
    }

    //移除操作与骨架编辑按发生顺序撤销。
    pub fn record_removal(&mut self, index: usize, entry: SecondarySkeleton) {
        self.push(Snapshot::restore(index, entry));
    }

    //提交编辑时清除该角色的重做记录。
    fn push(&mut self, snapshot: Snapshot) {
        self.drag_before = None;
        self.redo_stack.clear();
        self.undo_stack.push_back(snapshot);
        self.revision = self.revision.wrapping_add(1);
        self.trim();
    }

    //连续输入共用一条撤销记录，每次修改仍会影响保存版本。
    pub fn continue_edit(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    //开始拖动时只复制一次工程。
    pub fn begin_drag(&mut self, before: &SkeletonData) {
        if self.drag_before.is_none() {
            self.drag_before = Some(before.clone());
        }
    }

    //拖动确实改动工程时才入栈。
    pub fn end_drag(&mut self, modified: bool) {
        if let Some(before) = self.drag_before.take()
            && modified
        {
            self.record(before);
        }
    }

    //恢复上一个状态。
    pub fn undo(&mut self, current: &mut SkeletonData, scene: &mut SceneState) -> bool {
        self.drag_before = None;
        let Some(prev) = self.undo_stack.pop_back() else {
            return false;
        };
        let Some(inverse) = prev.apply(current, scene) else { return false; };
        self.redo_stack.push_back(inverse);
        self.revision = self.revision.wrapping_add(1);
        self.trim();
        true
    }

    //恢复撤销前的状态。
    pub fn redo(&mut self, current: &mut SkeletonData, scene: &mut SceneState) -> bool {
        self.drag_before = None;
        let Some(next) = self.redo_stack.pop_back() else {
            return false;
        };
        let Some(inverse) = next.apply(current, scene) else { return false; };
        self.undo_stack.push_back(inverse);
        self.revision = self.revision.wrapping_add(1);
        self.trim();
        true
    }

    //切换工程后释放全部历史。
    pub fn clear(&mut self) {
        *self = Self::new();
    }

    //返回可撤销次数。
    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    //返回自打开当前工程以来的编辑修订号（未发生编辑时为 0）。
    pub fn revision(&self) -> u64 {
        self.revision
    }
}
