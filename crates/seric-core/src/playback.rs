use crate::{Animation, EventKeyframe, SkeletonData, SkeletonInstance, TrackEntry};
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};

//一次播放的生命周期或动画作者设置的带参数标记。
#[derive(Clone, Debug, Serialize)]
pub struct PlaybackEvent {
    pub kind: &'static str,
    pub track: usize,
    pub entry: u64,
    pub animation: usize,
    pub time: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker: Option<EventKeyframe>,
}

impl PlaybackEvent {
    //记录产生通知的条目，即使同一轨道随后已经换了动作也能区分。
    pub(crate) fn new(kind: &'static str, track: usize, e: &TrackEntry) -> Self {
        Self {
            kind,
            track,
            entry: e.id,
            animation: e.anim_index,
            time: e.time,
            marker: None,
        }
    }
}

//将退场和释放通知相邻发送。
pub(crate) fn finish(mut event: PlaybackEvent, out: &mut Vec<PlaybackEvent>) {
    event.kind = "end";
    out.push(event.clone());
    event.kind = "dispose";
    out.push(event);
}

//队列项的延迟以相对前一动作结束或下一圈末尾的秒数表示。
#[derive(Debug, Clone, Serialize)]
pub struct QueuedClip {
    pub animation: usize,
    pub looping: bool,
    pub alpha: f32,
    pub mix: f32,
    pub delay: f32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ClipQueue {
    remaining: f64,
    clips: VecDeque<QueuedClip>,
}

impl ClipQueue {
    //在宿主主动定位后按当前片段重算接播时刻。
    pub(crate) fn retime(&mut self, entry: Option<&TrackEntry>) {
        if let Some(next) = self.clips.front() {
            self.remaining = until_transition(entry, next.delay);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PlaybackState {
    pub queues: BTreeMap<usize, ClipQueue>,
    pub next_id: u64,
    pub pending: Vec<PlaybackEvent>,
    frame: Vec<PlaybackEvent>,
}

impl SkeletonInstance {
    //按轨道排队，保留跨帧余量；空轨支持延迟起播。
    pub fn queue_clip(
        &mut self,
        data: &SkeletonData,
        track: usize,
        clip: QueuedClip,
    ) -> Result<(), &'static str> {
        if clip.animation >= data.animations.len()
            || !clip.delay.is_finite()
            || !clip.mix.is_finite()
            || clip.mix < 0.0
            || !unit(clip.alpha)
        {
            return Err("队列动作或混合参数无效");
        }
        if !self.tracks.contains_key(&track)
            && !self.playback.queues.contains_key(&track)
            && clip.delay <= 0.0
        {
            self.switch_track(
                data,
                track,
                Some(clip.animation),
                clip.looping,
                clip.alpha,
                clip.mix,
            );
            return Ok(());
        }
        let queue = self.playback.queues.entry(track).or_default();
        if queue.clips.is_empty() {
            queue.remaining = until_transition(self.tracks.get(&track), clip.delay);
        }
        queue.clips.push_back(clip);
        Ok(())
    }

    //编辑正在播放的条目，未提供的字段保持原值。定位本身不补发事件。
    pub fn configure_track(
        &mut self,
        data: &SkeletonData,
        track: usize,
        options: TrackOptions,
    ) -> Result<(), &'static str> {
        let entry = self
            .tracks
            .get_mut(&track)
            .ok_or("轨道没有正在播放的动作")?;
        let duration = data.animations[entry.anim_index].duration;
        let start = options.start.unwrap_or(entry.start);
        let end = options.end.unwrap_or(entry.end);
        let speed = options.speed.unwrap_or(entry.speed);
        let alpha = options.alpha.unwrap_or(entry.alpha);
        if !start.is_finite()
            || !end.is_finite()
            || start < 0.0
            || end < start
            || end > duration
            || !speed.is_finite()
            || speed < 0.0
            || !unit(alpha)
            || options
                .time
                .is_some_and(|t| !t.is_finite() || t < start || t > end)
        {
            return Err("轨道范围、时间、速度或权重无效");
        }
        let reposition = options.time.is_some() || start != entry.start || end != entry.end;
        entry.start = start;
        entry.end = end;
        entry.speed = speed;
        entry.alpha = alpha;
        entry.looping = options.looping.unwrap_or(entry.looping);
        if reposition {
            entry.time = options.time.unwrap_or(entry.time.clamp(start, end));
            entry.completed = false;
            entry.fresh = false;
            if let Some(q) = self.playback.queues.get_mut(&track) {
                q.remaining = until_transition(Some(entry), q.clips[0].delay);
            }
        }
        if track == 0 {
            self.time = entry.time;
            self.looping = entry.looping;
        }
        self.refresh_pose(data);
        Ok(())
    }

    //读取本次推进的生命周期和完整关键帧参数。
    pub fn playback_events(&self) -> &[PlaybackEvent] {
        &self.playback.frame
    }

    //按实际的接播顺序返回队列，空闲轨道也可以有等待启动的动作。
    pub fn queued_clips(&self, track: usize) -> impl Iterator<Item = &QueuedClip> {
        self.playback
            .queues
            .get(&track)
            .into_iter()
            .flat_map(|q| q.clips.iter())
    }

    //取消后续接播并保留当前条目的时间与混合。
    pub fn clear_queue(&mut self, track: usize) {
        self.playback.queues.remove(&track);
    }

    //读取后续队列的长度。
    pub fn queued_count(&self, track: usize) -> usize {
        self.playback
            .queues
            .get(&track)
            .map_or(0, |q| q.clips.len())
    }

    //换装和姿态修改使用零步长求解，保留上一帧事件和队列。
    pub fn refresh_pose(&mut self, data: &SkeletonData) {
        self.apply_animation(data);
        self.update_world_transforms_with_dt(data, 0.0);
    }

    //直接切换时中断旧条目，淡出条目在混合结束时释放。
    pub(crate) fn retire_track(&mut self, track: usize, mixing: bool) -> Option<PlaybackEvent> {
        let e = self.tracks.get_mut(&track)?;
        let out = &mut self.playback.pending;
        if let Some(old) = e.retiring.take() {
            finish(old, out);
        }
        if !e.completed || e.looping {
            out.push(PlaybackEvent::new("interrupt", track, e));
        }
        let last = PlaybackEvent::new("end", track, e);
        if mixing {
            Some(last)
        } else {
            finish(last, out);
            None
        }
    }

    //按所有轨道中最早的切换点分段，过渡快照取自边界的真实姿态。
    pub(crate) fn advance_playback(&mut self, data: &SkeletonData, dt: f32) {
        self.last_dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.triggered_events.clear();
        self.playback.frame.clear();
        self.playback.frame.append(&mut self.playback.pending);
        if let Some(main) = self.tracks.get_mut(&0) {
            main.looping = self.looping;
        }
        let mut left = f64::from(self.last_dt);
        loop {
            let mut step = left;
            for (&track, q) in &self.playback.queues {
                let speed = self.tracks.get(&track).map_or(1.0, |e| f64::from(e.speed));
                if q.remaining <= 0.0 {
                    step = 0.0;
                    break;
                }
                if speed > 0.0 {
                    step = step.min(q.remaining / speed);
                }
            }
            for (&track, entry) in &mut self.tracks {
                if let Some(anim) = data.animations.get(entry.anim_index) {
                    advance_entry(
                        track,
                        entry,
                        anim,
                        step,
                        &mut self.playback.frame,
                        &mut self.triggered_events,
                    );
                }
                if let Some((prev, time)) = &mut entry.mix_from {
                    let duration = data.animations.get(*prev).map_or(0.0, |a| a.duration);
                    *time = if duration > 0.0 {
                        (*time + step as f32).rem_euclid(duration)
                    } else {
                        0.0
                    };
                    entry.mix_time += step as f32;
                    if entry.mix_time >= entry.mix_duration {
                        entry.mix_from = None;
                        if let Some(old) = entry.retiring.take() {
                            finish(old, &mut self.playback.frame);
                        }
                    }
                }
            }
            for (&track, q) in &mut self.playback.queues {
                q.remaining -= step * self.tracks.get(&track).map_or(1.0, |e| f64::from(e.speed));
            }
            if let Some(main) = self.tracks.get(&0) {
                self.time = main.time;
                self.current_animation = Some(main.anim_index);
                if main.mix_from.is_none() {
                    self.mix_snapshot.valid = false;
                }
            }
            self.apply_animation(data);
            self.update_world_transforms_with_dt(data, step as f32);
            left = (left - step).max(0.0);
            let due = self
                .playback
                .queues
                .iter()
                .find(|(_, q)| q.remaining <= 1e-9)
                .map(|(&i, _)| i);
            if let Some(track) = due {
                let mut queue = self.playback.queues.remove(&track).unwrap();
                let clip = queue.clips.pop_front().unwrap();
                self.switch_track(
                    data,
                    track,
                    Some(clip.animation),
                    clip.looping,
                    clip.alpha,
                    clip.mix,
                );
                self.playback.frame.append(&mut self.playback.pending);
                if let Some(next) = queue.clips.front() {
                    queue.remaining = until_transition(self.tracks.get(&track), next.delay);
                    self.playback.queues.insert(track, queue);
                }
                continue;
            }
            if left <= 0.0 {
                break;
            }
        }
    }
}

//播放中的各项参数可以独立修改。
#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackOptions {
    pub speed: Option<f32>,
    pub alpha: Option<f32>,
    pub start: Option<f32>,
    pub end: Option<f32>,
    pub time: Option<f32>,
    pub looping: Option<bool>,
}

//计算当前片段距下一次换入还有多少轨道秒。
pub(crate) fn until_transition(entry: Option<&TrackEntry>, delay: f32) -> f64 {
    f64::from((entry.map_or(0.0, |e| (e.end - e.time).max(0.0)) + delay).max(0.0))
}

//验证归一化参数。
fn unit(x: f32) -> bool {
    (0.0..=1.0).contains(&x)
}

//在一个连续区间内按时间顺序发送标记，保留旧版事件名接口。
fn markers(
    track: usize,
    e: &TrackEntry,
    anim: &Animation,
    from: f32,
    to: f32,
    include_start: bool,
    events: &mut Vec<PlaybackEvent>,
    legacy: &mut Vec<EventKeyframe>,
) {
    let start = anim.events.partition_point(|key| key.time < from || (!include_start && key.time == from));
    for key in anim.events[start..].iter().take_while(|key| key.time <= to) {
        legacy.push(key.clone());
        let mut event = PlaybackEvent::new("event", track, e);
        event.time = key.time;
        event.marker = Some(key.clone());
        events.push(event);
    }
}

//跨越循环边界时依次触发标记和完成通知，零时长动作只完成一次。
fn advance_entry(
    track: usize,
    e: &mut TrackEntry,
    anim: &Animation,
    step: f64,
    events: &mut Vec<PlaybackEvent>,
    legacy: &mut Vec<EventKeyframe>,
) {
    if step == 0.0 || e.speed == 0.0 || (e.completed && !e.looping) {
        return;
    }
    let mut left = step * f64::from(e.speed);
    if e.end <= e.start {
        if !e.completed {
            markers(track, e, anim, e.start, e.start, e.fresh, events, legacy);
            events.push(PlaybackEvent::new("complete", track, e));
            e.completed = true;
            e.fresh = false;
        }
        return;
    }
    e.time = e.time.clamp(e.start, e.end);
    while left > 0.0 {
        let distance = f64::from(e.end) - f64::from(e.time);
        let consumed = left.min(distance);
        let next = if consumed >= distance {
            e.end
        } else {
            e.time + consumed as f32
        };
        markers(track, e, anim, e.time, next, e.fresh, events, legacy);
        e.fresh = false;
        e.time = next;
        if consumed < distance {
            break;
        }
        events.push(PlaybackEvent::new("complete", track, e));
        if !e.looping {
            e.completed = true;
            break;
        }
        e.time = e.start;
        markers(track, e, anim, e.start, e.start, true, events, legacy);
        left -= consumed;
    }
}
