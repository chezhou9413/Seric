//合并外部动画的独立分轴缓动。
use seric_core::{Curve, KeyframeVec2};

//按时间采样独立通道，在首帧之前保持基础值。
pub(super) fn sample_axis(keys: &[(f32, f32, Curve)], time: f32, base: f32) -> f32 {
    let end = keys.partition_point(|k| k.0 <= time);
    if end == 0 {
        return base;
    }
    let (start, value, curve) = keys[end - 1];
    let Some(&(next, target, _)) = keys.get(end) else {
        return value;
    };
    let alpha = seric_core::curve::sample_curve(curve, (time - start) / (next - start));
    value + (target - value) * alpha
}

//两个通道在同一时间段使用不同缓动时，按曲率细分成共同的线性段。
fn refine(
    sample: &impl Fn(f32) -> KeyframeVec2,
    a: KeyframeVec2,
    b: KeyframeVec2,
    remaining: usize,
    out: &mut Vec<KeyframeVec2>,
) {
    let at = |fraction: f32| sample(a.time + (b.time - a.time) * fraction);
    let mid = at(0.5);
    let needs_subdivision = |k: KeyframeVec2, alpha: f32| {
        let dx = (k.x - (a.x + (b.x - a.x) * alpha)).abs();
        let dy = (k.y - (a.y + (b.y - a.y) * alpha)).abs();
        dx.max(dy) > 0.0001 + 0.0001 * (b.x - a.x).abs().max((b.y - a.y).abs())
    };
    if remaining > 0
        && a.time < mid.time
        && mid.time < b.time
        && (needs_subdivision(mid, 0.5)
            || needs_subdivision(at(0.25), 0.25)
            || needs_subdivision(at(0.75), 0.75))
    {
        refine(sample, a, mid, remaining - 1, out);
        refine(sample, mid, b, remaining - 1, out);
    } else {
        out.push(b);
    }
}

//共用时间和曲线时直接保留贝塞尔手柄，否则依据两轴的实际值重采样。
pub(super) fn combine(
    x: &[(f32, f32, Curve)],
    y: &[(f32, f32, Curve)],
    base_x: f32,
    base_y: f32,
) -> Vec<KeyframeVec2> {
    if x.is_empty() && y.is_empty() {
        return Vec::new();
    }
    let synchronized = x.len() == y.len() && x.iter().zip(y).all(|(a, b)| a.0 == b.0 && a.2 == b.2);
    let sample = |time| KeyframeVec2 {
        time,
        x: sample_axis(x, time, base_x),
        y: sample_axis(y, time, base_y),
        curve: Curve::Linear,
    };
    if x.is_empty() || y.is_empty() || synchronized {
        let source = if x.is_empty() { y } else { x };
        let mut out: Vec<_> = source
            .iter()
            .map(|&(time, _, curve)| KeyframeVec2 {
                curve,
                ..sample(time)
            })
            .collect();
        if out[0].time > 0.0 {
            out.insert(
                0,
                KeyframeVec2 {
                    time: 0.0,
                    x: base_x,
                    y: base_y,
                    curve: Curve::Step,
                },
            );
        }
        return out;
    }
    let mut times = vec![0.0];
    for axis in [x, y] {
        for (index, &(time, _, _)) in axis.iter().enumerate() {
            if time > 0.0 && (index == 0 || axis[index - 1].2 == Curve::Step) {
                times.push(time.next_down());
            }
            times.push(time);
        }
    }
    times.sort_by(f32::total_cmp);
    times.dedup();
    let mut out = vec![sample(times[0])];
    for pair in times.windows(2) {
        let a = sample(pair[0]);
        let b = sample(pair[1]);
        refine(&sample, a, b, 8, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    //同时间的阶跃和平滑移动应各用自己的曲线。
    #[test]
    fn independent_axes_keep_step_and_continuous_motion() {
        let x = [(0.0, 0.0, Curve::Step), (1.0, 8.0, Curve::Linear)];
        let y = [(0.0, 0.0, Curve::Linear), (1.0, 10.0, Curve::Linear)];
        let keys = combine(&x, &y, 0.0, 0.0);
        let p = seric_core::curve::sample_vec2(&keys, 0.75).unwrap();
        assert_eq!(p.x, 0.0);
        assert!((p.y - 7.5).abs() < 0.001);
        assert_eq!(seric_core::curve::sample_vec2(&keys, 1.0).unwrap().x, 8.0);
    }
}
