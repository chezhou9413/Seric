//按实际工程规模保存撤销历史，一个连续拖动只记录一次。

use seric_core::{Attachment, SkeletonData};
use std::collections::VecDeque;

const MAX_HISTORY: usize = 64;
const HISTORY_BYTES: usize = 256 * 1024 * 1024;

//快照同时记录持有的主要堆内存，撤销操作只移动工程所有权。
#[derive(Clone)]
struct Snapshot {
    data: SkeletonData,
    bytes: usize,
}

impl Snapshot {
    //计入网格、权重和动画控制点等主要变长数据。
    fn new(data: SkeletonData) -> Self {
        fn bytes<T>(values: &Vec<T>) -> usize {
            values.capacity() * size_of::<T>()
        }
        let mut size = size_of::<SkeletonData>()
            + bytes(&data.bones)
            + bytes(&data.slots)
            + bytes(&data.textures)
            + bytes(&data.animations)
            + bytes(&data.constraints);
        for a in data.attachments() {
            let (geometry, weights) = match a {
                Attachment::Mesh(m) => (
                    bytes(&m.vertices) + bytes(&m.uvs) + bytes(&m.indices),
                    &m.weights,
                ),
                Attachment::Clipping(c) => (bytes(&c.polygon), &c.weights),
                Attachment::BoundingBox(b) => (bytes(&b.polygon), &b.weights),
                Attachment::Path(p) => (bytes(&p.points), &p.weights),
                Attachment::Region(_) | Attachment::Point(_) => {
                    size += size_of_val(a) + a.name().len();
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
                + bytes(&a.events);
            for t in &a.bone_tracks {
                size += bytes(&t.translate) + bytes(&t.scale) + bytes(&t.rotate) + bytes(&t.shear);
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
            for k in &a.draw_order {
                size += bytes(&k.order);
            }
        }
        Self { data, bytes: size }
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
        self.drag_before = None;
        self.redo_stack.clear();
        self.undo_stack.push_back(Snapshot::new(before));
        self.revision = self.revision.wrapping_add(1);
        self.trim();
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
    pub fn undo(&mut self, current: &mut SkeletonData) -> bool {
        self.drag_before = None;
        let Some(prev) = self.undo_stack.pop_back() else {
            return false;
        };
        self.redo_stack
            .push_back(Snapshot::new(std::mem::replace(current, prev.data)));
        self.revision = self.revision.wrapping_add(1);
        self.trim();
        true
    }

    //恢复撤销前的状态。
    pub fn redo(&mut self, current: &mut SkeletonData) -> bool {
        self.drag_before = None;
        let Some(next) = self.redo_stack.pop_back() else {
            return false;
        };
        self.undo_stack
            .push_back(Snapshot::new(std::mem::replace(current, next.data)));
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
