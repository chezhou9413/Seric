// 关键帧曲线采样与插值计算（标量、向量、颜色与布尔开关）

use crate::math::{Color, Vec2};
use crate::model::{
    Curve, KeyframeAttachment, KeyframeBool, KeyframeColor, KeyframeDeform, KeyframeF32,
    KeyframeIk, KeyframePhysics, KeyframeTransform, KeyframeVec2,
};
use crate::runtime::PhysicsOverride;

// 根据归一化时间 t（0..=1）计算缓动进度
pub fn sample_curve(curve: Curve, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match curve {
        Curve::Linear => t,
        Curve::Step => {
            if t < 1.0 {
                0.0
            } else {
                1.0
            }
        }
        Curve::Bezier { cx1, cy1, cx2, cy2 } => sample_cubic_bezier(cx1, cy1, cx2, cy2, t),
    }
}

// 用牛顿迭代（辅以二分回退）高速求解三次贝塞尔 x(u) = target_x 对应的 y(u)
#[inline]
fn sample_cubic_bezier(cx1: f32, cy1: f32, cx2: f32, cy2: f32, target_x: f32) -> f32 {
    let u = solve_unit_bezier_u_for_x(cx1.clamp(0.0, 1.0), cx2.clamp(0.0, 1.0), target_x);
    eval_cubic_scalar(0.0, cy1, cy2, 1.0, u)
}

// 求解单位三次贝塞尔时间方程 B(0, cx1, cx2, 1; u) = target_x 对应的参数 u in [0, 1]
#[inline]
pub fn solve_unit_bezier_u_for_x(cx1: f32, cx2: f32, target_x: f32) -> f32 {
    let target_x = target_x.clamp(0.0, 1.0);
    let ax = 3.0 * cx1 - 3.0 * cx2 + 1.0;
    let bx = 3.0 * cx2 - 6.0 * cx1;
    let cx = 3.0 * cx1;

    let mut u = target_x;
    for _ in 0..5 {
        let x = ((ax * u + bx) * u + cx) * u - target_x;
        if x.abs() < 1e-5 {
            return u;
        }
        let dx = (3.0 * ax * u + 2.0 * bx) * u + cx;
        if dx.abs() < 1e-5 {
            break;
        }
        u = (u - x / dx).clamp(0.0, 1.0);
    }

    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..12 {
        let mid = 0.5 * (lo + hi);
        if eval_cubic_scalar(0.0, cx1, cx2, 1.0, mid) < target_x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

// 计算一维三次贝塞尔曲线 B(p0, p1, p2, p3; u) 的标量值
#[inline]
pub fn eval_cubic_scalar(p0: f32, p1: f32, p2: f32, p3: f32, u: f32) -> f32 {
    let inv = 1.0 - u;
    let inv2 = inv * inv;
    let u2 = u * u;
    inv2 * inv * p0 + 3.0 * inv2 * u * p1 + 3.0 * inv * u2 * p2 + u2 * u * p3
}

// 采样标量关键帧序列
pub fn sample_f32(keys: &[KeyframeF32], time: f32) -> Option<f32> {
    if keys.is_empty() {
        return None;
    }
    if time <= keys[0].time {
        return Some(keys[0].value);
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        return Some(keys[last].value);
    }

    let idx = keys.partition_point(|k| k.time <= time);
    let a = keys[idx - 1];
    let b = keys[idx];
    let span = b.time - a.time;
    if span <= 1e-6 {
        return Some(b.value);
    }
    let alpha = sample_curve(a.curve, (time - a.time) / span);
    Some(a.value + (b.value - a.value) * alpha)
}

// 采样二维向量关键帧序列
pub fn sample_vec2(keys: &[KeyframeVec2], time: f32) -> Option<Vec2> {
    if keys.is_empty() {
        return None;
    }
    if time <= keys[0].time {
        return Some(Vec2::new(keys[0].x, keys[0].y));
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        return Some(Vec2::new(keys[last].x, keys[last].y));
    }

    let idx = keys.partition_point(|k| k.time <= time);
    let a = keys[idx - 1];
    let b = keys[idx];
    let span = b.time - a.time;
    if span <= 0.0 {
        return Some(Vec2::new(b.x, b.y));
    }
    let alpha = sample_curve(a.curve, (time - a.time) / span);
    Some(Vec2::new(a.x, a.y).lerp(Vec2::new(b.x, b.y), alpha))
}

// 采样插槽颜色与透明度关键帧序列
pub fn sample_color(keys: &[KeyframeColor], time: f32) -> Option<Color> {
    if keys.is_empty() {
        return None;
    }
    if time <= keys[0].time {
        return Some(keys[0].color);
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        return Some(keys[last].color);
    }

    let idx = keys.partition_point(|k| k.time <= time);
    let a = keys[idx - 1];
    let b = keys[idx];
    let span = b.time - a.time;
    if span <= 1e-6 {
        return Some(b.color);
    }
    let alpha = sample_curve(a.curve, (time - a.time) / span);
    Some(a.color.lerp(b.color, alpha))
}

// 采样阶梯型布尔关键帧（返回最近一个 <= time 的开关值）
pub fn sample_bool(keys: &[KeyframeBool], time: f32) -> Option<bool> {
    if keys.is_empty() || time < keys[0].time {
        return None;
    }
    let idx = keys.partition_point(|k| k.time <= time);
    Some(keys[idx.saturating_sub(1)].visible)
}

// 采样插槽附件切换关键帧（未到首帧时间时不覆写默认附件）
pub fn sample_attachment(keys: &[KeyframeAttachment], time: f32) -> Option<Option<&str>> {
    if keys.is_empty() || time < keys[0].time {
        return None;
    }
    let idx = keys.partition_point(|k| k.time <= time);
    Some(keys[idx.saturating_sub(1)].name.as_deref())
}

// 采样 IK 约束权重、软度、弯曲方向与压缩/拉伸开关关键帧
pub fn sample_ik(keys: &[KeyframeIk], time: f32) -> Option<(f32, f32, bool, bool, bool)> {
    if keys.is_empty() {
        return None;
    }
    if time <= keys[0].time {
        let k = keys[0];
        return Some((k.mix, k.softness, k.bend_positive, k.compress, k.stretch));
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        let k = keys[last];
        return Some((k.mix, k.softness, k.bend_positive, k.compress, k.stretch));
    }
    let idx = keys.partition_point(|k| k.time <= time);
    let a = keys[idx - 1];
    let b = keys[idx];
    let span = b.time - a.time;
    if span <= 1e-6 {
        return Some((b.mix, b.softness, b.bend_positive, b.compress, b.stretch));
    }
    let alpha = sample_curve(a.curve, (time - a.time) / span);
    Some((
        a.mix + (b.mix - a.mix) * alpha,
        a.softness + (b.softness - a.softness) * alpha,
        a.bend_positive,
        a.compress,
        a.stretch,
    ))
}

// 采样 Transform 约束混合权重关键帧（旋转 / 位移 / 缩放 / 斜切）
pub fn sample_transform(keys: &[KeyframeTransform], time: f32) -> Option<(f32, f32, f32, f32)> {
    if keys.is_empty() {
        return None;
    }
    if time <= keys[0].time {
        let k = keys[0];
        return Some((k.rotate_mix, k.translate_mix, k.scale_mix, k.shear_mix));
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        let k = keys[last];
        return Some((k.rotate_mix, k.translate_mix, k.scale_mix, k.shear_mix));
    }
    let idx = keys.partition_point(|k| k.time <= time);
    let a = keys[idx - 1];
    let b = keys[idx];
    let span = b.time - a.time;
    if span <= 1e-6 {
        return Some((b.rotate_mix, b.translate_mix, b.scale_mix, b.shear_mix));
    }
    let alpha = sample_curve(a.curve, (time - a.time) / span);
    Some((
        a.rotate_mix + (b.rotate_mix - a.rotate_mix) * alpha,
        a.translate_mix + (b.translate_mix - a.translate_mix) * alpha,
        a.scale_mix + (b.scale_mix - a.scale_mix) * alpha,
        a.shear_mix + (b.shear_mix - a.shear_mix) * alpha,
    ))
}

// 采样物理约束总权重、风力与重力关键帧
// 采样物理约束全通道关键帧（未单独写入的可选字段自动回退到基准参数，风向走最短弧插值）
pub fn sample_physics(
    keys: &[KeyframePhysics],
    base: PhysicsOverride,
    time: f32,
) -> Option<PhysicsOverride> {
    if keys.is_empty() {
        return None;
    }
    let from_key = |k: KeyframePhysics| PhysicsOverride {
        mix: k.mix,
        wind: k.wind,
        wind_angle: k.wind_angle.unwrap_or(base.wind_angle),
        gravity: k.gravity,
        inertia: k.inertia.unwrap_or(base.inertia),
        strength: k.strength.unwrap_or(base.strength),
        damping: k.damping.unwrap_or(base.damping),
        mass: k.mass.unwrap_or(base.mass),
    };
    if time <= keys[0].time {
        return Some(from_key(keys[0]));
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        return Some(from_key(keys[last]));
    }
    let idx = keys.partition_point(|k| k.time <= time);
    let a = keys[idx - 1];
    let b = keys[idx];
    let span = b.time - a.time;
    if span <= 1e-6 {
        return Some(from_key(b));
    }
    let alpha = sample_curve(a.curve, (time - a.time) / span);
    let pa = from_key(a);
    let pb = from_key(b);
    Some(pa.lerp(pb, alpha))
}

// 原地采样并混合 FFD 自由网格顶点偏移，零堆分配复用目标缓冲区容量
pub fn sample_deform_into(keys: &[KeyframeDeform], time: f32, dst: &mut Vec<Vec2>, alpha: f32) {
    if keys.is_empty() {
        return;
    }
    let full = alpha >= 1.0 - 1e-6;
    if time <= keys[0].time {
        let src = &keys[0].offsets;
        if full {
            dst.clear();
            dst.extend_from_slice(src);
        } else {
            if dst.len() < src.len() {
                dst.resize(src.len(), Vec2::ZERO);
            }
            for (d, s) in dst.iter_mut().zip(src.iter()) {
                *d = d.lerp(*s, alpha);
            }
        }
        return;
    }
    let last = keys.len() - 1;
    if time >= keys[last].time {
        let src = &keys[last].offsets;
        if full {
            dst.clear();
            dst.extend_from_slice(src);
        } else {
            if dst.len() < src.len() {
                dst.resize(src.len(), Vec2::ZERO);
            }
            for (d, s) in dst.iter_mut().zip(src.iter()) {
                *d = d.lerp(*s, alpha);
            }
        }
        return;
    }

    let idx = keys.partition_point(|k| k.time <= time);
    let a = &keys[idx - 1];
    let b = &keys[idx];
    let span = b.time - a.time;
    if span <= 1e-6 {
        let src = &b.offsets;
        if full {
            dst.clear();
            dst.extend_from_slice(src);
        } else {
            if dst.len() < src.len() {
                dst.resize(src.len(), Vec2::ZERO);
            }
            for (d, s) in dst.iter_mut().zip(src.iter()) {
                *d = d.lerp(*s, alpha);
            }
        }
        return;
    }
    let t = sample_curve(a.curve, (time - a.time) / span);
    let len = a.offsets.len().max(b.offsets.len());
    if full {
        dst.clear();
        dst.reserve(len.saturating_sub(dst.capacity()));
        for i in 0..len {
            let va = a.offsets.get(i).copied().unwrap_or(Vec2::ZERO);
            let vb = b.offsets.get(i).copied().unwrap_or(Vec2::ZERO);
            dst.push(va.lerp(vb, t));
        }
    } else {
        if dst.len() < len {
            dst.resize(len, Vec2::ZERO);
        }
        for (i, d) in dst.iter_mut().take(len).enumerate() {
            let va = a.offsets.get(i).copied().unwrap_or(Vec2::ZERO);
            let vb = b.offsets.get(i).copied().unwrap_or(Vec2::ZERO);
            *d = d.lerp(va.lerp(vb, t), alpha);
        }
    }
}
