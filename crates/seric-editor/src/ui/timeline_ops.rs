// 摄影表时间轴状态与批量关键帧运算（多选、框选、缩放、平移、复制粘贴、整列拖动、循环偏移与帧网格）

mod repeat;
mod times;
pub(crate) use times::collect_target_times;
pub(crate) use repeat::repeat_selected_to_end;
use eframe::egui::Pos2;
use seric_core::{
    Animation, BoneTrack, DeformTrack, DrawOrderKeyframe, EventKeyframe, IkTrack,
    KeyframeAttachment, KeyframeBool, KeyframeColor, KeyframeDeform, KeyframeF32, KeyframeIk,
    KeyframePhysics, KeyframeTransform, KeyframeVec2, ParticleTrack, PathTrack, PhysicsTrack,
    SlotTrack,
    TransformTrack,
};
use std::collections::{HashMap, HashSet};

// 骨骼四通道分类（用于精确标识单条关键帧轨）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoneChannelKind {
    Translate,
    Rotate,
    Scale,
    Shear,
}

// 摄影表可选择/重定时/复制/删除的轨道目标
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DopeKeyTarget {
    Summary,
    BoneHeader { bone_idx: usize },
    BoneChannel { bone_idx: usize, channel: BoneChannelKind },
    IkTrack { constraint_idx: usize },
    TransformTrack { constraint_idx: usize },
    PathTrack { constraint_idx: usize },
    PhysicsTrack { constraint_idx: usize },
    SlotColor { slot_idx: usize },
    SlotVisible { slot_idx: usize },
    SlotAttachment { slot_idx: usize },
    DeformTrack { slot_idx: usize },
    ParticleRate { slot_idx: usize },
    ParticleBurst { slot_idx: usize },
    TrailActive { slot_idx: usize },
    BlendPadXY { pad_idx: usize },
    DrawOrder,
}

//保留原始时间以精确移动分数帧，用毫秒标识同一列。
#[derive(Debug, Clone, Copy)]
pub struct DopeKeyId {
    pub target: DopeKeyTarget,
    pub time_ms: i64,
    time: f32,
}

impl PartialEq for DopeKeyId {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target && self.time_ms == other.time_ms
    }
}

impl DopeKeyId {
    pub fn new(target: DopeKeyTarget, time: f32) -> Self {
        Self {
            target,
            time_ms: quantize_ms(time),
            time,
        }
    }

    pub fn time_sec(self) -> f32 {
        self.time
    }
}

#[inline]
pub fn quantize_ms(t: f32) -> i64 {
    (t * 1000.0).round() as i64
}

// 摄影表剪贴板单条关键帧载荷（带相对基准偏移 rel_time）
#[derive(Clone)]
pub enum DopeClipboardEntry {
    BoneAxis { bone_idx: usize, channel: BoneChannelKind, y: bool, rel_time: f32, key: KeyframeF32 },
    BoneTranslate { bone_idx: usize, rel_time: f32, key: KeyframeVec2 },
    BoneRotate { bone_idx: usize, rel_time: f32, key: KeyframeF32 },
    BoneScale { bone_idx: usize, rel_time: f32, key: KeyframeVec2 },
    BoneShear { bone_idx: usize, rel_time: f32, key: KeyframeVec2 },
    Ik { constraint_idx: usize, rel_time: f32, key: KeyframeIk },
    Transform { constraint_idx: usize, rel_time: f32, key: KeyframeTransform },
    PathPos { constraint_idx: usize, rel_time: f32, key: KeyframeF32 },
    PathSpacing { constraint_idx: usize, rel_time: f32, key: KeyframeF32 },
    PathMix { constraint_idx: usize, rel_time: f32, key: KeyframeVec2 },
    Physics { constraint_idx: usize, rel_time: f32, key: KeyframePhysics },
    SlotColor { slot_idx: usize, rel_time: f32, key: KeyframeColor },
    SlotDarkColor { slot_idx: usize, rel_time: f32, key: KeyframeColor },
    SlotVisible { slot_idx: usize, rel_time: f32, key: KeyframeBool },
    SlotAttachment { slot_idx: usize, rel_time: f32, key: KeyframeAttachment },
    Deform {
        slot_idx: usize,
        attachment_name: Option<String>,
        skin_name: Option<String>,
        rel_time: f32,
        key: KeyframeDeform,
    },
    ParticleRate { slot_idx: usize, rel_time: f32, key: KeyframeF32 },
    ParticleBurst { slot_idx: usize, rel_time: f32, key: KeyframeF32 },
    TrailActive { slot_idx: usize, rel_time: f32, key: KeyframeF32 },
    BlendPadXY { pad_idx: usize, rel_time: f32, key: KeyframeVec2 },
    DrawOrder { rel_time: f32, key: DrawOrderKeyframe },
    Event { rel_time: f32, key: EventKeyframe },
}

// 摄影表当前拖拽交互模式
#[derive(Clone)]
pub enum DopeDragMode {
    None,
    ScrubRuler,
    PanView {
        start_x: f32,
        orig_min: f32,
        orig_max: f32,
    },
    BoxSelect {
        start: Pos2,
        additive: bool,
    },
    MoveSelected {
        anim_idx: usize,
        anchor_time: f32,
        grab_offset: f32,
        delta_bounds: (f32, f32),
        last_delta: f32,
        orig_anim: Animation,
        orig_keys: Vec<DopeKeyId>,
        moved: bool,
    },
    ScaleSelected {
        anim_idx: usize,
        pivot_t: f32,
        orig_edge_t: f32,
        orig_anim: Animation,
        orig_keys: Vec<DopeKeyId>,
        moved: bool,
    },
}

// 摄影表持久视口/选区/剪贴板与播放参数状态
#[derive(Clone)]
pub struct DopesheetState {
    pub view_t_min: f32,
    pub view_t_max: f32,
    pub view_anim: Option<usize>,
    pub view_dur: f32,
    pub show_frames: bool,
    pub snap_frames: bool,
    pub playback_speed: f32,
    pub preview_range: Option<(f32, f32)>,
    pub selected_keys: Vec<DopeKeyId>,
    pub clipboard: Vec<DopeClipboardEntry>,
    pub clipboard_revision: u64,
    pub drag: DopeDragMode,
}

impl Default for DopesheetState {
    fn default() -> Self {
        Self {
            view_t_min: 0.0,
            view_t_max: 1.0,
            view_anim: None,
            view_dur: 1.0,
            show_frames: false,
            snap_frames: false,
            playback_speed: 1.0,
            preview_range: None,
            selected_keys: Vec::new(),
            clipboard: Vec::new(),
            clipboard_revision: 0,
            drag: DopeDragMode::None,
        }
    }
}

impl DopesheetState {
    // 切换动画或时长改变时自动适配可视时间范围，并保持区间合法
    pub fn sync_view_bounds(&mut self, anim_idx: Option<usize>, duration: f32) {
        let dur = duration.max(0.1);
        if self.view_anim != anim_idx || (self.view_dur - dur).abs() > 1e-3 {
            self.view_anim = anim_idx;
            self.view_dur = dur;
            self.view_t_min = 0.0;
            self.view_t_max = dur;
            self.selected_keys.clear();
            self.drag = DopeDragMode::None;
            if let Some((a, b)) = self.preview_range {
                let na = a.clamp(0.0, dur);
                let nb = b.clamp(0.0, dur);
                self.preview_range = (nb > na + 0.02).then_some((na, nb));
            }
            return;
        }
        let min_span = (dur * 0.04).min(0.10).max(0.03);
        let span = (self.view_t_max - self.view_t_min).clamp(min_span, dur);
        self.view_t_min = self.view_t_min.clamp(0.0, (dur - span).max(0.0));
        self.view_t_max = (self.view_t_min + span).min(dur);
    }

    // 复位时间轴缩放以显示整段动画
    pub fn fit_all(&mut self, duration: f32) {
        let dur = duration.max(0.1);
        self.view_t_min = 0.0;
        self.view_t_max = dur;
    }

    // 围绕指定时间点缩放时间轴视野（factor < 1 放大局部，> 1 缩小看全局）
    pub fn zoom_around(&mut self, center_t: f32, factor: f32, duration: f32) {
        let dur = duration.max(0.1);
        let cur_span = (self.view_t_max - self.view_t_min).max(1e-4);
        let min_span = (dur * 0.04).min(0.10).max(0.03);
        let new_span = (cur_span * factor).clamp(min_span, dur);
        let ratio = ((center_t - self.view_t_min) / cur_span).clamp(0.0, 1.0);
        let mut lo = center_t - new_span * ratio;
        lo = lo.clamp(0.0, (dur - new_span).max(0.0));
        self.view_t_min = lo;
        self.view_t_max = (lo + new_span).min(dur);
    }

    // 沿时间轴平移当前缩放视野（正数向右看更晚时间，负数向左看更早时间）
    pub fn pan_by_time(&mut self, dt: f32, duration: f32) {
        let dur = duration.max(0.1);
        let span = (self.view_t_max - self.view_t_min).clamp(0.03, dur);
        let lo = (self.view_t_min + dt).clamp(0.0, (dur - span).max(0.0));
        self.view_t_min = lo;
        self.view_t_max = (lo + span).min(dur);
    }

    // 返回当前横向缩放百分比（100% 表示完整时长全览）
    pub fn zoom_percent(&self, duration: f32) -> u32 {
        let dur = duration.max(0.1);
        let span = (self.view_t_max - self.view_t_min).max(1e-4);
        ((dur / span) * 100.0).round().clamp(100.0, 9999.0) as u32
    }

    // 时间转屏幕 X 坐标
    pub fn time_to_x(&self, t: f32, track_left: f32, track_w: f32) -> f32 {
        let span = (self.view_t_max - self.view_t_min).max(1e-4);
        track_left + ((t - self.view_t_min) / span) * track_w
    }

    // 屏幕 X 坐标转时间（允许超边界前先裁剪到 [0, duration]）
    pub fn x_to_time(&self, x: f32, track_left: f32, track_w: f32, duration: f32) -> f32 {
        let span = (self.view_t_max - self.view_t_min).max(1e-4);
        let frac = (x - track_left) / track_w.max(1.0);
        (self.view_t_min + frac * span).clamp(0.0, duration)
    }

    // 依据帧吸附设置将时间对齐到整数帧
    pub fn snap_frame_time(&self, t: f32, fps: u32, duration: f32) -> f32 {
        if !self.snap_frames {
            return t.clamp(0.0, duration);
        }
        let f = fps.max(1) as f32;
        ((t * f).round() / f).clamp(0.0, duration)
    }

    // 返回当前选中关键帧的时间跨度（至少 2 个不同时间点时用于绘制选区缩放括号）
    pub fn selected_time_span(&self) -> Option<(f32, f32)> {
        if self.selected_keys.len() < 2 {
            return None;
        }
        let mut min_ms = i64::MAX;
        let mut max_ms = i64::MIN;
        for k in &self.selected_keys {
            min_ms = min_ms.min(k.time_ms);
            max_ms = max_ms.max(k.time_ms);
        }
        if max_ms - min_ms >= 10 {
            Some((min_ms as f32 / 1000.0, max_ms as f32 / 1000.0))
        } else {
            None
        }
    }

    // 判断指定轨道在时间 t 附近的关键帧是否已被选中
    pub fn is_key_selected(&self, target: DopeKeyTarget, t: f32) -> bool {
        self.selected_keys.contains(&DopeKeyId::new(target, t))
    }
}

// 判断给定关键帧集合是否覆盖某条叶子轨道在时间 t 处的关键帧（兼容 Summary 整列与 BoneHeader 折叠选区）
fn matches_selection(keys: &SelectedTimes, leaf: DopeKeyTarget, t: f32) -> bool {
    track_selection(keys, leaf)(t)
}

//按轨道索引选区，批量编辑时每个关键帧只查本通道、所属骨骼和总览行。
pub(super) type SelectedTimes = HashMap<DopeKeyTarget, HashSet<i64>>;

pub(super) fn index_selected_times(keys: &[DopeKeyId]) -> SelectedTimes {
    let mut times = SelectedTimes::new();
    for key in keys {
        times.entry(key.target).or_default().insert(key.time_ms);
    }
    times
}

fn track_selection(times: &SelectedTimes, target: DopeKeyTarget) -> impl Fn(f32) -> bool + '_ {
    let header = match target {
        DopeKeyTarget::BoneChannel { bone_idx, .. } => times.get(&DopeKeyTarget::BoneHeader { bone_idx }),
        _ => None,
    };
    let columns = [times.get(&target), header, times.get(&DopeKeyTarget::Summary)];
    move |t| {
        let stamp = quantize_ms(t);
        columns.iter().flatten().any(|column| column.contains(&stamp))
    }
}

//只还原并排序当前选区涉及的轨道，拖过其他帧再拖回时保持原载荷。
fn remap_vec_keys<T: Clone, G, S>(
    src: &[T],
    dst: &mut [T],
    keys: &SelectedTimes,
    leaf: DopeKeyTarget,
    get_t: G,
    set_t: S,
    remap: &dyn Fn(f32) -> f32,
) where
    G: Fn(&T) -> f32,
    S: Fn(&mut T, f32),
{
    let selected = track_selection(keys, leaf);
    if !src.iter().any(|key| selected(get_t(key))) {
        return;
    }
    dst.clone_from_slice(src);
    for d in dst.iter_mut() {
        let t = get_t(d);
        if selected(t) {
            set_t(d, remap(t));
        }
    }
    dst.sort_by(|a, b| get_t(a).total_cmp(&get_t(b)));
}

// 从拖拽起始快照无漂移地批量重定时所有选中关键帧（同时服务于批量平移、总览整列拖动与边缘缩放）
pub fn apply_batch_retime(
    orig: &Animation,
    dst: &mut Animation,
    selection: &[DopeKeyId],
    remap: impl Fn(f32) -> f32,
) -> Vec<DopeKeyId> {
    let orig_keys = &index_selected_times(selection);
    for (tr_s, tr_d) in orig.bone_tracks.iter().zip(dst.bone_tracks.iter_mut()) {
        let bi = tr_s.bone_index;
        remap_vec_keys(
            &tr_s.translate,
            &mut tr_d.translate,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Translate },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.translate_x,
            &mut tr_d.translate_x,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Translate },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.translate_y,
            &mut tr_d.translate_y,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Translate },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.rotate,
            &mut tr_d.rotate,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Rotate },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.scale,
            &mut tr_d.scale,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Scale },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.scale_x,
            &mut tr_d.scale_x,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Scale },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.scale_y,
            &mut tr_d.scale_y,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Scale },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.shear,
            &mut tr_d.shear,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Shear },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.shear_x,
            &mut tr_d.shear_x,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Shear },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
        remap_vec_keys(
            &tr_s.shear_y,
            &mut tr_d.shear_y,
            orig_keys,
            DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Shear },
            |k| k.time,
            |k, nt| k.time = nt,
            &remap,
        );
    }
    for (s, d) in orig.ik_tracks.iter().zip(dst.ik_tracks.iter_mut()) {
        remap_vec_keys(&s.keys, &mut d.keys, orig_keys, DopeKeyTarget::IkTrack { constraint_idx: s.constraint_index }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.transform_tracks.iter().zip(dst.transform_tracks.iter_mut()) {
        remap_vec_keys(&s.keys, &mut d.keys, orig_keys, DopeKeyTarget::TransformTrack { constraint_idx: s.constraint_index }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.path_tracks.iter().zip(dst.path_tracks.iter_mut()) {
        let target = DopeKeyTarget::PathTrack { constraint_idx: s.constraint_index };
        remap_vec_keys(&s.position, &mut d.position, orig_keys, target, |k| k.time, |k, nt| k.time = nt, &remap);
        remap_vec_keys(&s.spacing, &mut d.spacing, orig_keys, target, |k| k.time, |k, nt| k.time = nt, &remap);
        remap_vec_keys(&s.mix, &mut d.mix, orig_keys, target, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.physics_tracks.iter().zip(dst.physics_tracks.iter_mut()) {
        remap_vec_keys(&s.keys, &mut d.keys, orig_keys, DopeKeyTarget::PhysicsTrack { constraint_idx: s.constraint_index }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.slot_tracks.iter().zip(dst.slot_tracks.iter_mut()) {
        let si = s.slot_index;
        remap_vec_keys(&s.color, &mut d.color, orig_keys, DopeKeyTarget::SlotColor { slot_idx: si }, |k| k.time, |k, nt| k.time = nt, &remap);
        remap_vec_keys(&s.dark_color, &mut d.dark_color, orig_keys, DopeKeyTarget::SlotColor { slot_idx: si }, |k| k.time, |k, nt| k.time = nt, &remap);
        remap_vec_keys(&s.visible, &mut d.visible, orig_keys, DopeKeyTarget::SlotVisible { slot_idx: si }, |k| k.time, |k, nt| k.time = nt, &remap);
        remap_vec_keys(&s.attachment, &mut d.attachment, orig_keys, DopeKeyTarget::SlotAttachment { slot_idx: si }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.deform_tracks.iter().zip(dst.deform_tracks.iter_mut()) {
        remap_vec_keys(&s.keys, &mut d.keys, orig_keys, DopeKeyTarget::DeformTrack { slot_idx: s.slot_index }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.particle_tracks.iter().zip(dst.particle_tracks.iter_mut()) {
        let si = s.slot_index;
        remap_vec_keys(&s.rate_scale, &mut d.rate_scale, orig_keys, DopeKeyTarget::ParticleRate { slot_idx: si }, |k| k.time, |k, nt| k.time = nt, &remap);
        remap_vec_keys(&s.burst, &mut d.burst, orig_keys, DopeKeyTarget::ParticleBurst { slot_idx: si }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.trail_tracks.iter().zip(dst.trail_tracks.iter_mut()) {
        let si = s.slot_index;
        remap_vec_keys(&s.active, &mut d.active, orig_keys, DopeKeyTarget::TrailActive { slot_idx: si }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    for (s, d) in orig.blend_pad_tracks.iter().zip(dst.blend_pad_tracks.iter_mut()) {
        let pi = s.pad_index;
        remap_vec_keys(&s.xy, &mut d.xy, orig_keys, DopeKeyTarget::BlendPadXY { pad_idx: pi }, |k| k.time, |k, nt| k.time = nt, &remap);
    }
    remap_vec_keys(&orig.draw_order, &mut dst.draw_order, orig_keys, DopeKeyTarget::DrawOrder, |k| k.time, |k, nt| k.time = nt, &remap);
    // 总览行整列拖动时同步重定时该时刻的动画事件
    if orig_keys.contains_key(&DopeKeyTarget::Summary) {
        remap_vec_keys(&orig.events, &mut dst.events, orig_keys, DopeKeyTarget::Summary, |k| k.time, |k, nt| k.time = nt, &remap);
    }

    selection
        .iter()
        .map(|k| DopeKeyId::new(k.target, remap(k.time_sec())))
        .collect()
}

// 复制当前所有选中关键帧到摄影表剪贴板（记录相对最早选中帧的时间偏移）
pub fn copy_selected_keys(anim: &Animation, keys: &[DopeKeyId]) -> Vec<DopeClipboardEntry> {
    if keys.is_empty() {
        return Vec::new();
    }
    let selected = index_selected_times(keys);
    let min_t = keys
        .iter()
        .map(|k| k.time_sec())
        .fold(f32::INFINITY, f32::min);
    let mut out = Vec::new();

    for tr in &anim.bone_tracks {
        let bi = tr.bone_index;
        for (channel, axes) in [
            (BoneChannelKind::Translate, [&tr.translate_x, &tr.translate_y]),
            (BoneChannelKind::Scale, [&tr.scale_x, &tr.scale_y]),
            (BoneChannelKind::Shear, [&tr.shear_x, &tr.shear_y]),
        ] {
            let matches = track_selection(&selected, DopeKeyTarget::BoneChannel { bone_idx: bi, channel });
            for (axis, keys) in axes.into_iter().enumerate() {
                for &key in keys.iter().filter(|k| matches(k.time)) {
                    out.push(DopeClipboardEntry::BoneAxis {
                        bone_idx: bi, channel, y: axis == 1, rel_time: key.time - min_t, key,
                    });
                }
            }
        }
        for k in &tr.translate {
            if matches_selection(&selected, DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Translate }, k.time) {
                out.push(DopeClipboardEntry::BoneTranslate { bone_idx: bi, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.rotate {
            if matches_selection(&selected, DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Rotate }, k.time) {
                out.push(DopeClipboardEntry::BoneRotate { bone_idx: bi, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.scale {
            if matches_selection(&selected, DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Scale }, k.time) {
                out.push(DopeClipboardEntry::BoneScale { bone_idx: bi, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.shear {
            if matches_selection(&selected, DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Shear }, k.time) {
                out.push(DopeClipboardEntry::BoneShear { bone_idx: bi, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for tr in &anim.ik_tracks {
        for k in &tr.keys {
            if matches_selection(&selected, DopeKeyTarget::IkTrack { constraint_idx: tr.constraint_index }, k.time) {
                out.push(DopeClipboardEntry::Ik { constraint_idx: tr.constraint_index, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for tr in &anim.transform_tracks {
        for k in &tr.keys {
            if matches_selection(&selected, DopeKeyTarget::TransformTrack { constraint_idx: tr.constraint_index }, k.time) {
                out.push(DopeClipboardEntry::Transform { constraint_idx: tr.constraint_index, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for tr in &anim.path_tracks {
        let target = DopeKeyTarget::PathTrack { constraint_idx: tr.constraint_index };
        for k in &tr.position {
            if matches_selection(&selected, target, k.time) {
                out.push(DopeClipboardEntry::PathPos { constraint_idx: tr.constraint_index, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.spacing {
            if matches_selection(&selected, target, k.time) {
                out.push(DopeClipboardEntry::PathSpacing { constraint_idx: tr.constraint_index, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.mix {
            if matches_selection(&selected, target, k.time) {
                out.push(DopeClipboardEntry::PathMix { constraint_idx: tr.constraint_index, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for tr in &anim.physics_tracks {
        for k in &tr.keys {
            if matches_selection(&selected, DopeKeyTarget::PhysicsTrack { constraint_idx: tr.constraint_index }, k.time) {
                out.push(DopeClipboardEntry::Physics { constraint_idx: tr.constraint_index, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for tr in &anim.slot_tracks {
        let si = tr.slot_index;
        for k in &tr.color {
            if matches_selection(&selected, DopeKeyTarget::SlotColor { slot_idx: si }, k.time) {
                out.push(DopeClipboardEntry::SlotColor { slot_idx: si, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.dark_color {
            if matches_selection(&selected, DopeKeyTarget::SlotColor { slot_idx: si }, k.time) {
                out.push(DopeClipboardEntry::SlotDarkColor { slot_idx: si, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.visible {
            if matches_selection(&selected, DopeKeyTarget::SlotVisible { slot_idx: si }, k.time) {
                out.push(DopeClipboardEntry::SlotVisible { slot_idx: si, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.attachment {
            if matches_selection(&selected, DopeKeyTarget::SlotAttachment { slot_idx: si }, k.time) {
                out.push(DopeClipboardEntry::SlotAttachment { slot_idx: si, rel_time: k.time - min_t, key: k.clone() });
            }
        }
    }
    for tr in &anim.deform_tracks {
        for k in &tr.keys {
            if matches_selection(&selected, DopeKeyTarget::DeformTrack { slot_idx: tr.slot_index }, k.time) {
                out.push(DopeClipboardEntry::Deform {
                    slot_idx: tr.slot_index,
                    attachment_name: tr.attachment_name.clone(),
                    skin_name: tr.skin_name.clone(),
                    rel_time: k.time - min_t,
                    key: k.clone(),
                });
            }
        }
    }
    for tr in &anim.particle_tracks {
        let si = tr.slot_index;
        for k in &tr.rate_scale {
            if matches_selection(&selected, DopeKeyTarget::ParticleRate { slot_idx: si }, k.time) {
                out.push(DopeClipboardEntry::ParticleRate { slot_idx: si, rel_time: k.time - min_t, key: *k });
            }
        }
        for k in &tr.burst {
            if matches_selection(&selected, DopeKeyTarget::ParticleBurst { slot_idx: si }, k.time) {
                out.push(DopeClipboardEntry::ParticleBurst { slot_idx: si, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for tr in &anim.trail_tracks {
        let si = tr.slot_index;
        for k in &tr.active {
            if matches_selection(&selected, DopeKeyTarget::TrailActive { slot_idx: si }, k.time) {
                out.push(DopeClipboardEntry::TrailActive { slot_idx: si, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for tr in &anim.blend_pad_tracks {
        let pi = tr.pad_index;
        for k in &tr.xy {
            if matches_selection(&selected, DopeKeyTarget::BlendPadXY { pad_idx: pi }, k.time) {
                out.push(DopeClipboardEntry::BlendPadXY { pad_idx: pi, rel_time: k.time - min_t, key: *k });
            }
        }
    }
    for k in &anim.draw_order {
        if matches_selection(&selected, DopeKeyTarget::DrawOrder, k.time) {
            out.push(DopeClipboardEntry::DrawOrder { rel_time: k.time - min_t, key: k.clone() });
        }
    }
    if keys.iter().any(|k| k.target == DopeKeyTarget::Summary) {
        for k in &anim.events {
            if matches_selection(&selected, DopeKeyTarget::Summary, k.time) {
                out.push(DopeClipboardEntry::Event { rel_time: k.time - min_t, key: k.clone() });
            }
        }
    }
    out
}

fn upsert_key_by_time<T, G>(vec: &mut Vec<T>, item: T, get_t: G)
where
    G: Fn(&T) -> f32,
{
    let t = get_t(&item);
    if let Some(existing) = vec.iter_mut().find(|k| (get_t(k) - t).abs() <= crate::app::KEY_EPS) {
        *existing = item;
    } else {
        vec.push(item);
        vec.sort_by(|a, b| get_t(a).total_cmp(&get_t(b)));
    }
}

// 将剪贴板中的所有关键帧以播放头时间为起点批量粘贴并选中新帧
pub fn paste_clipboard_keys(
    anim: &mut Animation,
    entries: &[DopeClipboardEntry],
    paste_at: f32,
    duration: f32,
) -> Vec<DopeKeyId> {
    let mut pasted = Vec::new();
    let mut seen = HashSet::new();
    let mut record = |target: DopeKeyTarget, t: f32| {
        let id = DopeKeyId::new(target, t);
        if seen.insert((target, id.time_ms)) {
            pasted.push(id);
        }
    };

    for entry in entries {
        match entry {
            DopeClipboardEntry::BoneAxis { bone_idx, channel, y, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let tr = find_or_push_bone_track(anim, *bone_idx);
                let axes = match channel {
                    BoneChannelKind::Translate => {
                        tr.separate_translate();
                        [&mut tr.translate_x, &mut tr.translate_y]
                    }
                    BoneChannelKind::Scale => {
                        tr.separate_scale();
                        [&mut tr.scale_x, &mut tr.scale_y]
                    }
                    BoneChannelKind::Shear => {
                        tr.separate_shear();
                        [&mut tr.shear_x, &mut tr.shear_y]
                    }
                    BoneChannelKind::Rotate => unreachable!("旋转没有分轴"),
                };
                upsert_key_by_time(axes[usize::from(*y)], KeyframeF32 { time: t, ..*key }, |x| x.time);
                record(DopeKeyTarget::BoneChannel { bone_idx: *bone_idx, channel: *channel }, t);
            }
            DopeClipboardEntry::BoneTranslate { bone_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_bone_track(anim, *bone_idx);
                if tr.has_separate_translate() {
                    upsert_key_by_time(&mut tr.translate_x, KeyframeF32 { time: t, value: k.x, curve: k.curve }, |x| x.time);
                    upsert_key_by_time(&mut tr.translate_y, KeyframeF32 { time: t, value: k.y, curve: k.curve }, |x| x.time);
                } else {
                    upsert_key_by_time(&mut tr.translate, k, |x| x.time);
                }
                record(DopeKeyTarget::BoneChannel { bone_idx: *bone_idx, channel: BoneChannelKind::Translate }, t);
            }
            DopeClipboardEntry::BoneRotate { bone_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_bone_track(anim, *bone_idx);
                upsert_key_by_time(&mut tr.rotate, k, |x| x.time);
                record(DopeKeyTarget::BoneChannel { bone_idx: *bone_idx, channel: BoneChannelKind::Rotate }, t);
            }
            DopeClipboardEntry::BoneScale { bone_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_bone_track(anim, *bone_idx);
                if tr.has_separate_scale() {
                    upsert_key_by_time(&mut tr.scale_x, KeyframeF32 { time: t, value: k.x, curve: k.curve }, |x| x.time);
                    upsert_key_by_time(&mut tr.scale_y, KeyframeF32 { time: t, value: k.y, curve: k.curve }, |x| x.time);
                } else {
                    upsert_key_by_time(&mut tr.scale, k, |x| x.time);
                }
                record(DopeKeyTarget::BoneChannel { bone_idx: *bone_idx, channel: BoneChannelKind::Scale }, t);
            }
            DopeClipboardEntry::BoneShear { bone_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_bone_track(anim, *bone_idx);
                if tr.has_separate_shear() {
                    upsert_key_by_time(&mut tr.shear_x, KeyframeF32 { time: t, value: k.x, curve: k.curve }, |x| x.time);
                    upsert_key_by_time(&mut tr.shear_y, KeyframeF32 { time: t, value: k.y, curve: k.curve }, |x| x.time);
                } else {
                    upsert_key_by_time(&mut tr.shear, k, |x| x.time);
                }
                record(DopeKeyTarget::BoneChannel { bone_idx: *bone_idx, channel: BoneChannelKind::Shear }, t);
            }
            DopeClipboardEntry::Ik { constraint_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = match anim.ik_tracks.iter_mut().find(|x| x.constraint_index == *constraint_idx) {
                    Some(x) => x,
                    None => {
                        anim.ik_tracks.push(IkTrack { constraint_index: *constraint_idx, keys: Vec::new() });
                        anim.ik_tracks.last_mut().unwrap()
                    }
                };
                upsert_key_by_time(&mut tr.keys, k, |x| x.time);
                record(DopeKeyTarget::IkTrack { constraint_idx: *constraint_idx }, t);
            }
            DopeClipboardEntry::Transform { constraint_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = match anim.transform_tracks.iter_mut().find(|x| x.constraint_index == *constraint_idx) {
                    Some(x) => x,
                    None => {
                        anim.transform_tracks.push(TransformTrack { constraint_index: *constraint_idx, keys: Vec::new() });
                        anim.transform_tracks.last_mut().unwrap()
                    }
                };
                upsert_key_by_time(&mut tr.keys, k, |x| x.time);
                record(DopeKeyTarget::TransformTrack { constraint_idx: *constraint_idx }, t);
            }
            DopeClipboardEntry::PathPos { constraint_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_path_track(anim, *constraint_idx);
                upsert_key_by_time(&mut tr.position, k, |x| x.time);
                record(DopeKeyTarget::PathTrack { constraint_idx: *constraint_idx }, t);
            }
            DopeClipboardEntry::PathSpacing { constraint_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_path_track(anim, *constraint_idx);
                upsert_key_by_time(&mut tr.spacing, k, |x| x.time);
                record(DopeKeyTarget::PathTrack { constraint_idx: *constraint_idx }, t);
            }
            DopeClipboardEntry::PathMix { constraint_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_path_track(anim, *constraint_idx);
                upsert_key_by_time(&mut tr.mix, k, |x| x.time);
                record(DopeKeyTarget::PathTrack { constraint_idx: *constraint_idx }, t);
            }
            DopeClipboardEntry::Physics { constraint_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = match anim.physics_tracks.iter_mut().find(|x| x.constraint_index == *constraint_idx) {
                    Some(x) => x,
                    None => {
                        anim.physics_tracks.push(PhysicsTrack { constraint_index: *constraint_idx, keys: Vec::new() });
                        anim.physics_tracks.last_mut().unwrap()
                    }
                };
                upsert_key_by_time(&mut tr.keys, k, |x| x.time);
                record(DopeKeyTarget::PhysicsTrack { constraint_idx: *constraint_idx }, t);
            }
            DopeClipboardEntry::SlotColor { slot_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_slot_track(anim, *slot_idx);
                upsert_key_by_time(&mut tr.color, k, |x| x.time);
                record(DopeKeyTarget::SlotColor { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::SlotDarkColor { slot_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_slot_track(anim, *slot_idx);
                upsert_key_by_time(&mut tr.dark_color, k, |x| x.time);
                record(DopeKeyTarget::SlotColor { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::SlotVisible { slot_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_slot_track(anim, *slot_idx);
                upsert_key_by_time(&mut tr.visible, k, |x| x.time);
                record(DopeKeyTarget::SlotVisible { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::SlotAttachment { slot_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = key.clone();
                k.time = t;
                let tr = find_or_push_slot_track(anim, *slot_idx);
                upsert_key_by_time(&mut tr.attachment, k, |x| x.time);
                record(DopeKeyTarget::SlotAttachment { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::Deform { slot_idx, attachment_name, skin_name, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = key.clone();
                k.time = t;
                let tr = match anim.deform_tracks.iter_mut().find(|x| {
                    x.slot_index == *slot_idx
                        && x.attachment_name == *attachment_name
                        && x.skin_name == *skin_name
                }) {
                    Some(x) => x,
                    None => {
                        anim.deform_tracks.push(DeformTrack {
                            slot_index: *slot_idx,
                            attachment_name: attachment_name.clone(),
                            skin_name: skin_name.clone(),
                            keys: Vec::new(),
                        });
                        anim.deform_tracks.last_mut().unwrap()
                    }
                };
                upsert_key_by_time(&mut tr.keys, k, |x| x.time);
                record(DopeKeyTarget::DeformTrack { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::ParticleRate { slot_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_particle_track(anim, *slot_idx);
                upsert_key_by_time(&mut tr.rate_scale, k, |x| x.time);
                record(DopeKeyTarget::ParticleRate { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::ParticleBurst { slot_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = find_or_push_particle_track(anim, *slot_idx);
                upsert_key_by_time(&mut tr.burst, k, |x| x.time);
                record(DopeKeyTarget::ParticleBurst { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::TrailActive { slot_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = match anim.trail_tracks.iter_mut().find(|x| x.slot_index == *slot_idx) {
                    Some(x) => x,
                    None => {
                        anim.trail_tracks.push(seric_core::TrailTrack { slot_index: *slot_idx, active: Vec::new() });
                        anim.trail_tracks.last_mut().unwrap()
                    }
                };
                upsert_key_by_time(&mut tr.active, k, |x| x.time);
                record(DopeKeyTarget::TrailActive { slot_idx: *slot_idx }, t);
            }
            DopeClipboardEntry::BlendPadXY { pad_idx, rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = *key;
                k.time = t;
                let tr = match anim.blend_pad_tracks.iter_mut().find(|x| x.pad_index == *pad_idx) {
                    Some(x) => x,
                    None => {
                        anim.blend_pad_tracks.push(seric_core::BlendPadTrack { pad_index: *pad_idx, xy: Vec::new() });
                        anim.blend_pad_tracks.last_mut().unwrap()
                    }
                };
                upsert_key_by_time(&mut tr.xy, k, |x| x.time);
                record(DopeKeyTarget::BlendPadXY { pad_idx: *pad_idx }, t);
            }
            DopeClipboardEntry::DrawOrder { rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = key.clone();
                k.time = t;
                upsert_key_by_time(&mut anim.draw_order, k, |x| x.time);
                record(DopeKeyTarget::DrawOrder, t);
            }
            DopeClipboardEntry::Event { rel_time, key } => {
                let t = (paste_at + *rel_time).clamp(0.0, duration);
                let mut k = key.clone();
                k.time = t;
                anim.events.push(k);
                anim.events.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
        }
    }
    pasted
}

fn find_or_push_bone_track(anim: &mut Animation, bone_idx: usize) -> &mut BoneTrack {
    if let Some(pos) = anim.bone_tracks.iter().position(|t| t.bone_index == bone_idx) {
        return &mut anim.bone_tracks[pos];
    }
    anim.bone_tracks.push(BoneTrack { bone_index: bone_idx, ..Default::default() });
    anim.bone_tracks.last_mut().unwrap()
}

fn find_or_push_particle_track(anim: &mut Animation, slot_idx: usize) -> &mut ParticleTrack {
    if let Some(pos) = anim.particle_tracks.iter().position(|t| t.slot_index == slot_idx) {
        return &mut anim.particle_tracks[pos];
    }
    anim.particle_tracks.push(ParticleTrack { slot_index: slot_idx, ..Default::default() });
    anim.particle_tracks.last_mut().unwrap()
}

fn find_or_push_path_track(anim: &mut Animation, constraint_idx: usize) -> &mut PathTrack {
    if let Some(pos) = anim.path_tracks.iter().position(|t| t.constraint_index == constraint_idx) {
        return &mut anim.path_tracks[pos];
    }
    anim.path_tracks.push(PathTrack { constraint_index: constraint_idx, ..Default::default() });
    anim.path_tracks.last_mut().unwrap()
}

fn find_or_push_slot_track(anim: &mut Animation, slot_idx: usize) -> &mut SlotTrack {
    if let Some(pos) = anim.slot_tracks.iter().position(|t| t.slot_index == slot_idx) {
        return &mut anim.slot_tracks[pos];
    }
    anim.slot_tracks.push(SlotTrack { slot_index: slot_idx, ..Default::default() });
    anim.slot_tracks.last_mut().unwrap()
}

// 批量删除当前选中的所有摄影表关键帧，返回实际删除条数
pub fn delete_selected_dope_keys(anim: &mut Animation, keys: &[DopeKeyId]) -> usize {
    if keys.is_empty() {
        return 0;
    }
    let selected = index_selected_times(keys);
    let mut removed = 0usize;
    let mut purge = |vec_len: usize, new_len: usize| removed += vec_len.saturating_sub(new_len);

    for tr in &mut anim.bone_tracks {
        let bi = tr.bone_index;
        let tr_t = DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Translate };
        let b = tr.translate.len();
        tr.translate.retain(|k| !matches_selection(&selected, tr_t, k.time));
        purge(b, tr.translate.len());
        let b = tr.translate_x.len();
        tr.translate_x.retain(|k| !matches_selection(&selected, tr_t, k.time));
        purge(b, tr.translate_x.len());
        let b = tr.translate_y.len();
        tr.translate_y.retain(|k| !matches_selection(&selected, tr_t, k.time));
        purge(b, tr.translate_y.len());
        let b = tr.rotate.len();
        tr.rotate.retain(|k| !matches_selection(&selected, DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Rotate }, k.time));
        purge(b, tr.rotate.len());
        let sc_t = DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Scale };
        let b = tr.scale.len();
        tr.scale.retain(|k| !matches_selection(&selected, sc_t, k.time));
        purge(b, tr.scale.len());
        let b = tr.scale_x.len();
        tr.scale_x.retain(|k| !matches_selection(&selected, sc_t, k.time));
        purge(b, tr.scale_x.len());
        let b = tr.scale_y.len();
        tr.scale_y.retain(|k| !matches_selection(&selected, sc_t, k.time));
        purge(b, tr.scale_y.len());
        let sh_t = DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Shear };
        let b = tr.shear.len();
        tr.shear.retain(|k| !matches_selection(&selected, sh_t, k.time));
        purge(b, tr.shear.len());
        let b = tr.shear_x.len();
        tr.shear_x.retain(|k| !matches_selection(&selected, sh_t, k.time));
        purge(b, tr.shear_x.len());
        let b = tr.shear_y.len();
        tr.shear_y.retain(|k| !matches_selection(&selected, sh_t, k.time));
        purge(b, tr.shear_y.len());
    }
    for tr in &mut anim.ik_tracks {
        let b = tr.keys.len();
        tr.keys.retain(|k| !matches_selection(&selected, DopeKeyTarget::IkTrack { constraint_idx: tr.constraint_index }, k.time));
        purge(b, tr.keys.len());
    }
    for tr in &mut anim.transform_tracks {
        let b = tr.keys.len();
        tr.keys.retain(|k| !matches_selection(&selected, DopeKeyTarget::TransformTrack { constraint_idx: tr.constraint_index }, k.time));
        purge(b, tr.keys.len());
    }
    for tr in &mut anim.path_tracks {
        let target = DopeKeyTarget::PathTrack { constraint_idx: tr.constraint_index };
        let b = tr.position.len();
        tr.position.retain(|k| !matches_selection(&selected, target, k.time));
        purge(b, tr.position.len());
        let b = tr.spacing.len();
        tr.spacing.retain(|k| !matches_selection(&selected, target, k.time));
        purge(b, tr.spacing.len());
        let b = tr.mix.len();
        tr.mix.retain(|k| !matches_selection(&selected, target, k.time));
        purge(b, tr.mix.len());
    }
    for tr in &mut anim.physics_tracks {
        let b = tr.keys.len();
        tr.keys.retain(|k| !matches_selection(&selected, DopeKeyTarget::PhysicsTrack { constraint_idx: tr.constraint_index }, k.time));
        purge(b, tr.keys.len());
    }
    for tr in &mut anim.slot_tracks {
        let si = tr.slot_index;
        let b = tr.color.len();
        tr.color.retain(|k| !matches_selection(&selected, DopeKeyTarget::SlotColor { slot_idx: si }, k.time));
        purge(b, tr.color.len());
        let b = tr.dark_color.len();
        tr.dark_color.retain(|k| !matches_selection(&selected, DopeKeyTarget::SlotColor { slot_idx: si }, k.time));
        purge(b, tr.dark_color.len());
        let b = tr.visible.len();
        tr.visible.retain(|k| !matches_selection(&selected, DopeKeyTarget::SlotVisible { slot_idx: si }, k.time));
        purge(b, tr.visible.len());
        let b = tr.attachment.len();
        tr.attachment.retain(|k| !matches_selection(&selected, DopeKeyTarget::SlotAttachment { slot_idx: si }, k.time));
        purge(b, tr.attachment.len());
    }
    for tr in &mut anim.deform_tracks {
        let b = tr.keys.len();
        tr.keys.retain(|k| !matches_selection(&selected, DopeKeyTarget::DeformTrack { slot_idx: tr.slot_index }, k.time));
        purge(b, tr.keys.len());
    }
    for tr in &mut anim.particle_tracks {
        let si = tr.slot_index;
        let b = tr.rate_scale.len();
        tr.rate_scale.retain(|k| !matches_selection(&selected, DopeKeyTarget::ParticleRate { slot_idx: si }, k.time));
        purge(b, tr.rate_scale.len());
        let b = tr.burst.len();
        tr.burst.retain(|k| !matches_selection(&selected, DopeKeyTarget::ParticleBurst { slot_idx: si }, k.time));
        purge(b, tr.burst.len());
    }
    for tr in &mut anim.trail_tracks {
        let si = tr.slot_index;
        let b = tr.active.len();
        tr.active.retain(|k| !matches_selection(&selected, DopeKeyTarget::TrailActive { slot_idx: si }, k.time));
        purge(b, tr.active.len());
    }
    for tr in &mut anim.blend_pad_tracks {
        let pi = tr.pad_index;
        let b = tr.xy.len();
        tr.xy.retain(|k| !matches_selection(&selected, DopeKeyTarget::BlendPadXY { pad_idx: pi }, k.time));
        purge(b, tr.xy.len());
    }
    let b = anim.draw_order.len();
    anim.draw_order.retain(|k| !matches_selection(&selected, DopeKeyTarget::DrawOrder, k.time));
    purge(b, anim.draw_order.len());
    if keys.iter().any(|k| k.target == DopeKeyTarget::Summary) {
        let b = anim.events.len();
        anim.events.retain(|k| !matches_selection(&selected, DopeKeyTarget::Summary, k.time));
        purge(b, anim.events.len());
    }
    removed
}

fn wrap_shift_vec<T, G, S>(vec: &mut [T], delta_t: f32, dur: f32, get_t: G, set_t: S) -> usize
where
    G: Fn(&T) -> f32,
    S: Fn(&mut T, f32),
{
    if vec.is_empty() || dur <= 1e-4 {
        return 0;
    }
    for k in vec.iter_mut() {
        let shifted = (get_t(k) + delta_t).rem_euclid(dur);
        set_t(k, shifted);
    }
    vec.sort_by(|a, b| get_t(a).total_cmp(&get_t(b)));
    vec.len()
}

// Spine 风格循环偏移（Offset）：将选中轨道或整段动画关键帧按 delta_t 模时长循环平移（做头发/肢体错拍滞后）
pub fn offset_cycle_tracks(
    anim: &mut Animation,
    selected: &[DopeKeyId],
    delta_t: f32,
    duration: f32,
) -> usize {
    let dur = duration.max(1e-3);
    let all = selected.is_empty() || selected.iter().any(|k| k.target == DopeKeyTarget::Summary);
    let has_target = |leaf: DopeKeyTarget| -> bool {
        if all {
            return true;
        }
        selected.iter().any(|k| match (k.target, leaf) {
            (DopeKeyTarget::BoneHeader { bone_idx: a }, DopeKeyTarget::BoneChannel { bone_idx: b, .. }) => a == b,
            (a, b) => a == b,
        })
    };

    let mut count = 0usize;
    for tr in &mut anim.bone_tracks {
        let bi = tr.bone_index;
        if has_target(DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Translate }) {
            count += wrap_shift_vec(&mut tr.translate, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.translate_x, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.translate_y, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
        if has_target(DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Rotate }) {
            count += wrap_shift_vec(&mut tr.rotate, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
        if has_target(DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Scale }) {
            count += wrap_shift_vec(&mut tr.scale, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.scale_x, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.scale_y, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
        if has_target(DopeKeyTarget::BoneChannel { bone_idx: bi, channel: BoneChannelKind::Shear }) {
            count += wrap_shift_vec(&mut tr.shear, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.shear_x, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.shear_y, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.ik_tracks {
        if has_target(DopeKeyTarget::IkTrack { constraint_idx: tr.constraint_index }) {
            count += wrap_shift_vec(&mut tr.keys, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.transform_tracks {
        if has_target(DopeKeyTarget::TransformTrack { constraint_idx: tr.constraint_index }) {
            count += wrap_shift_vec(&mut tr.keys, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.path_tracks {
        if has_target(DopeKeyTarget::PathTrack { constraint_idx: tr.constraint_index }) {
            count += wrap_shift_vec(&mut tr.position, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.spacing, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.mix, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.physics_tracks {
        if has_target(DopeKeyTarget::PhysicsTrack { constraint_idx: tr.constraint_index }) {
            count += wrap_shift_vec(&mut tr.keys, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.slot_tracks {
        let si = tr.slot_index;
        if has_target(DopeKeyTarget::SlotColor { slot_idx: si }) {
            count += wrap_shift_vec(&mut tr.color, delta_t, dur, |k| k.time, |k, t| k.time = t);
            count += wrap_shift_vec(&mut tr.dark_color, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
        if has_target(DopeKeyTarget::SlotVisible { slot_idx: si }) {
            count += wrap_shift_vec(&mut tr.visible, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
        if has_target(DopeKeyTarget::SlotAttachment { slot_idx: si }) {
            count += wrap_shift_vec(&mut tr.attachment, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.deform_tracks {
        if has_target(DopeKeyTarget::DeformTrack { slot_idx: tr.slot_index }) {
            count += wrap_shift_vec(&mut tr.keys, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.particle_tracks {
        let si = tr.slot_index;
        if has_target(DopeKeyTarget::ParticleRate { slot_idx: si }) {
            count += wrap_shift_vec(&mut tr.rate_scale, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
        if has_target(DopeKeyTarget::ParticleBurst { slot_idx: si }) {
            count += wrap_shift_vec(&mut tr.burst, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.trail_tracks {
        let si = tr.slot_index;
        if has_target(DopeKeyTarget::TrailActive { slot_idx: si }) {
            count += wrap_shift_vec(&mut tr.active, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    for tr in &mut anim.blend_pad_tracks {
        let pi = tr.pad_index;
        if has_target(DopeKeyTarget::BlendPadXY { pad_idx: pi }) {
            count += wrap_shift_vec(&mut tr.xy, delta_t, dur, |k| k.time, |k, t| k.time = t);
        }
    }
    if has_target(DopeKeyTarget::DrawOrder) {
        count += wrap_shift_vec(&mut anim.draw_order, delta_t, dur, |k| k.time, |k, t| k.time = t);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use seric_core::Curve;

    fn sample_anim() -> Animation {
        Animation {
            name: "test".to_string(),
            duration: 2.0,
            bone_tracks: vec![BoneTrack {
                bone_index: 1,
                translate: vec![
                    KeyframeVec2 { time: 0.2, x: 10.0, y: 0.0, curve: Curve::Linear },
                    KeyframeVec2 { time: 0.8, x: 50.0, y: 0.0, curve: Curve::EASE_IN_OUT },
                ],
                rotate: vec![
                    KeyframeF32 { time: 0.2, value: 15.0, curve: Curve::Linear },
                    KeyframeF32 { time: 1.4, value: 90.0, curve: Curve::Linear },
                ],
                scale: Vec::new(),
                shear: Vec::new(),
                ..Default::default()
            }],
            path_tracks: vec![PathTrack {
                constraint_index: 0,
                position: vec![
                    KeyframeF32 { time: 0.2, value: 0.0, curve: Curve::Linear },
                    KeyframeF32 { time: 1.0, value: 1.0, curve: Curve::Linear },
                ],
                spacing: Vec::new(),
                mix: Vec::new(),
            }],
            slot_tracks: Vec::new(),
            deform_tracks: Vec::new(),
            draw_order: Vec::new(),
            events: Vec::new(),
            ik_tracks: Vec::new(),
            transform_tracks: Vec::new(),
            physics_tracks: Vec::new(),
            particle_tracks: Vec::new(),
            trail_tracks: Vec::new(),
            blend_pad_tracks: Vec::new(),
        }
    }

    //分数帧拖动后仍能精确循环，保留邻帧、碰撞位置和动画末尾。
    #[test]
    fn repeat_dragged_keys_to_end() {
        let frame = 1.0 / 24.0;
        let target = DopeKeyTarget::BoneChannel { bone_idx: 1, channel: BoneChannelKind::Translate };
        let key = |time, x| KeyframeVec2 { time, x, y: 0.0, curve: Curve::Linear };
        let mut anim = sample_anim();
        anim.duration = 5.0 * frame;
        anim.bone_tracks[0].translate = vec![key(0.0, 1.0), key(frame, 2.0), key(frame + 0.003, 9.0), key(4.0 * frame, 8.0)];
        let original = anim.clone();
        let keys = [DopeKeyId::new(target, 0.0), DopeKeyId::new(target, frame)];
        let moved = apply_batch_retime(&original, &mut anim, &keys, |t| t + frame);
        assert_eq!(repeat_selected_to_end(&mut anim, &moved), Some(2));
        let values: Vec<_> = anim.bone_tracks[0].translate.iter().map(|k| (quantize_ms(k.time), k.x)).collect();
        assert_eq!(values, vec![(42, 1.0), (45, 9.0), (83, 2.0), (125, 1.0), (167, 8.0), (208, 1.0)]);
        assert_eq!(repeat_selected_to_end(&mut anim, &moved), Some(0));
    }

    #[test]
    fn dopesheet_multi_move_scale_copy_paste_delete_and_offset() {
        let orig = sample_anim();
        let mut anim = orig.clone();

        // 1. 总览行整列拖动（0.2s -> 0.5s）：骨骼位移/旋转与路径进度一起平移
        let col_sel = vec![DopeKeyId::new(DopeKeyTarget::Summary, 0.2)];
        let moved = apply_batch_retime(&orig, &mut anim, &col_sel, |t| (t + 0.3).clamp(0.0, 2.0));
        assert_eq!(moved[0].time_ms, 500);
        assert!((anim.bone_tracks[0].translate[0].time - 0.5).abs() < 1e-3);
        assert!((anim.bone_tracks[0].rotate[0].time - 0.5).abs() < 1e-3);
        assert!((anim.path_tracks[0].position[0].time - 0.5).abs() < 1e-3);

        // 2. 多帧缩放（把 translate 0.5..0.8 以 0.5 为锚点拉伸 2 倍到 0.5..1.1）
        let t_target = DopeKeyTarget::BoneChannel { bone_idx: 1, channel: BoneChannelKind::Translate };
        let scale_sel = vec![DopeKeyId::new(t_target, 0.5), DopeKeyId::new(t_target, 0.8)];
        let before_scale = anim.clone();
        apply_batch_retime(&before_scale, &mut anim, &scale_sel, |t| (0.5 + (t - 0.5) * 2.0).clamp(0.0, 2.0));
        assert!((anim.bone_tracks[0].translate[0].time - 0.5).abs() < 1e-3);
        assert!((anim.bone_tracks[0].translate[1].time - 1.1).abs() < 1e-3);

        // 3. 复制后在 1.2s 处粘贴，保留相对间隔与数值
        let copy_sel = vec![DopeKeyId::new(t_target, 0.5), DopeKeyId::new(t_target, 1.1)];
        let clip = copy_selected_keys(&anim, &copy_sel);
        assert_eq!(clip.len(), 2);
        let pasted = paste_clipboard_keys(&mut anim, &clip, 1.2, 2.0);
        assert_eq!(pasted.len(), 2);
        assert_eq!(anim.bone_tracks[0].translate.len(), 4);
        assert!((anim.bone_tracks[0].translate[3].time - 1.8).abs() < 1e-3);

        // 4. 批量删除刚粘贴的 2 个关键帧
        assert_eq!(delete_selected_dope_keys(&mut anim, &pasted), 2);
        assert_eq!(anim.bone_tracks[0].translate.len(), 2);

        // 5. 循环偏移（Offset +1.0s，1.1s 应回卷到 0.1s）
        let shifted = offset_cycle_tracks(&mut anim, &[DopeKeyId::new(t_target, 0.5)], 1.0, 2.0);
        assert_eq!(shifted, 2);
        assert!((anim.bone_tracks[0].translate[0].time - 0.1).abs() < 1e-3);
        assert!((anim.bone_tracks[0].translate[1].time - 1.5).abs() < 1e-3);

        // 6. 围绕锚点缩放与平移视野
        let mut st = DopesheetState::default();
        st.sync_view_bounds(Some(0), 2.0);
        assert_eq!(st.zoom_percent(2.0), 100);
        st.zoom_around(0.5, 0.5, 2.0);
        assert_eq!(st.zoom_percent(2.0), 200);
        assert!((st.view_t_min - 0.25).abs() < 1e-3);
        assert!((st.view_t_max - 1.25).abs() < 1e-3);
        st.pan_by_time(0.4, 2.0);
        assert!((st.view_t_min - 0.65).abs() < 1e-3);
        assert!((st.view_t_max - 1.65).abs() < 1e-3);
    }
}
