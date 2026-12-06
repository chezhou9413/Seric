// Live2D Cubism .motion3.json 动画曲线解析与精确求值（Linear / Bezier / Stepped / InverseStepped）

use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveTarget {
    Parameter,
    PartOpacity,
    Other,
}

#[derive(Debug, Clone, Copy)]
pub enum MotionSegment {
    Linear {
        t0: f32,
        v0: f32,
        t1: f32,
        v1: f32,
    },
    Bezier {
        t0: f32,
        v0: f32,
        c1t: f32,
        c1v: f32,
        c2t: f32,
        c2v: f32,
        t1: f32,
        v1: f32,
    },
    Stepped {
        t0: f32,
        v0: f32,
        t1: f32,
        v1: f32,
    },
    InverseStepped {
        t0: f32,
        v0: f32,
        t1: f32,
        v1: f32,
    },
}

impl MotionSegment {
    fn t0(&self) -> f32 {
        match *self {
            Self::Linear { t0, .. }
            | Self::Bezier { t0, .. }
            | Self::Stepped { t0, .. }
            | Self::InverseStepped { t0, .. } => t0,
        }
    }

    fn t1(&self) -> f32 {
        match *self {
            Self::Linear { t1, .. }
            | Self::Bezier { t1, .. }
            | Self::Stepped { t1, .. }
            | Self::InverseStepped { t1, .. } => t1,
        }
    }

    fn v0(&self) -> f32 {
        match *self {
            Self::Linear { v0, .. }
            | Self::Bezier { v0, .. }
            | Self::Stepped { v0, .. }
            | Self::InverseStepped { v0, .. } => v0,
        }
    }

    fn v1(&self) -> f32 {
        match *self {
            Self::Linear { v1, .. }
            | Self::Bezier { v1, .. }
            | Self::Stepped { v1, .. }
            | Self::InverseStepped { v1, .. } => v1,
        }
    }

    fn evaluate(&self, t: f32) -> f32 {
        match *self {
            Self::Linear { t0, v0, t1, v1 } => {
                let dt = t1 - t0;
                if dt.abs() < 1e-6 {
                    return v1;
                }
                let u = ((t - t0) / dt).clamp(0.0, 1.0);
                v0 + (v1 - v0) * u
            }
            Self::Stepped { v0, t1, v1, .. } => {
                if t >= t1 - 1e-6 { v1 } else { v0 }
            }
            Self::InverseStepped { v1, .. } => v1,
            Self::Bezier { t0, v0, c1t, c1v, c2t, c2v, t1, v1 } => {
                let dt = t1 - t0;
                if dt.abs() < 1e-6 {
                    return v1;
                }
                let target_x = ((t - t0) / dt).clamp(0.0, 1.0);
                let u = seric_core::solve_unit_bezier_u_for_x(
                    (c1t - t0) / dt,
                    (c2t - t0) / dt,
                    target_x,
                );
                seric_core::eval_cubic_scalar(v0, c1v, c2v, v1, u)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct MotionCurve {
    pub target: CurveTarget,
    pub id: String,
    pub first_time: f32,
    pub first_value: f32,
    pub segments: Vec<MotionSegment>,
}

impl MotionCurve {
    // 计算指定时间点的曲线值
    pub fn evaluate(&self, t: f32) -> f32 {
        if self.segments.is_empty() || t <= self.first_time {
            return self.first_value;
        }
        let last = self.segments.last().unwrap();
        if t >= last.t1() {
            return last.v1();
        }
        let idx = self.segments.partition_point(|s| s.t1() < t);
        let seg = self.segments[idx.min(self.segments.len() - 1)];
        if t <= seg.t0() {
            return seg.v0();
        }
        seg.evaluate(t)
    }

    // 收集曲线上的节点时间，辅助确定采样帧
    pub fn push_key_times(&self, out: &mut Vec<f32>) {
        out.push(self.first_time);
        for seg in &self.segments {
            out.push(seg.t1());
        }
    }

    // 判断曲线在整个时长内是否真实发生变化（过滤恒定值曲线）
    pub fn is_varying(&self) -> bool {
        let mut min_v = self.first_value;
        let mut max_v = self.first_value;
        for seg in &self.segments {
            match *seg {
                MotionSegment::Linear { v1, .. }
                | MotionSegment::Stepped { v1, .. }
                | MotionSegment::InverseStepped { v1, .. } => {
                    min_v = min_v.min(v1);
                    max_v = max_v.max(v1);
                }
                MotionSegment::Bezier { c1v, c2v, v1, .. } => {
                    min_v = min_v.min(c1v).min(c2v).min(v1);
                    max_v = max_v.max(c1v).max(c2v).max(v1);
                }
            }
        }
        (max_v - min_v) > 1e-3
    }

    // 收集阶跃切换与极短跳变复位节点（保留 1/60s 瞬时复位与部件切换不拖影）
    pub fn push_discontinuity_times(&self, param_span: f32, out: &mut Vec<f32>) {
        let jump_thresh = (param_span * 0.2).max(0.15);
        for seg in &self.segments {
            match *seg {
                MotionSegment::Stepped { t0, t1, v0, v1 }
                | MotionSegment::InverseStepped { t0, t1, v0, v1 }
                    if (v1 - v0).abs() > 1e-3 =>
                {
                    out.push(t0);
                    if t1 - t0 > 0.004 {
                        out.push((t1 - 0.002).max(t0));
                    }
                    out.push(t1);
                }
                MotionSegment::Linear { t0, v0, t1, v1 }
                    if (t1 - t0) <= 0.04 && (v1 - v0).abs() >= jump_thresh =>
                {
                    out.push(t0);
                    out.push(t1);
                }
                _ => {}
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Motion3Clip {
    pub duration: f32,
    pub fps: f32,
    pub curves: Vec<MotionCurve>,
}

#[derive(Deserialize)]
struct Motion3Json {
    #[serde(rename = "Meta")]
    meta: Motion3MetaJson,
    #[serde(rename = "Curves", default)]
    curves: Vec<Motion3CurveJson>,
}

#[derive(Deserialize)]
struct Motion3MetaJson {
    #[serde(rename = "Duration", default)]
    duration: f32,
    #[serde(rename = "Fps", default = "default_fps")]
    fps: f32,
}

#[derive(Deserialize)]
struct Motion3CurveJson {
    #[serde(rename = "Target", default)]
    target: String,
    #[serde(rename = "Id", default)]
    id: String,
    #[serde(rename = "Segments", default)]
    segments: Vec<f32>,
}

fn default_fps() -> f32 {
    30.0
}

// 读取并解析 .motion3.json 动画文件
pub fn parse_motion3_file(path: &Path) -> Result<Motion3Clip, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("读取 {} 失败: {e}", path.display()))?;
    parse_motion3_str(&raw).map_err(|e| format!("{} ({})", e, path.display()))
}

// 从 JSON 字符串解析 .motion3.json 曲线数据
pub fn parse_motion3_str(raw: &str) -> Result<Motion3Clip, String> {
    let parsed: Motion3Json = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("解析 motion3.json 失败: {e}"))?;

    let mut curves = Vec::with_capacity(parsed.curves.len());
    for c in parsed.curves {
        if c.segments.len() < 2 {
            continue;
        }
        let target = match c.target.as_str() {
            "Parameter" => CurveTarget::Parameter,
            "PartOpacity" => CurveTarget::PartOpacity,
            _ => CurveTarget::Other,
        };
        let mut t0 = c.segments[0];
        let mut v0 = c.segments[1];
        let first_time = t0;
        let first_value = v0;
        let mut segments = Vec::new();
        let mut i = 2usize;
        while i < c.segments.len() {
            let seg_type = c.segments[i].round() as i32;
            i += 1;
            match seg_type {
                0 if i + 1 < c.segments.len() => {
                    let (t1, v1) = (c.segments[i], c.segments[i + 1]);
                    segments.push(MotionSegment::Linear { t0, v0, t1, v1 });
                    t0 = t1;
                    v0 = v1;
                    i += 2;
                }
                1 if i + 5 < c.segments.len() => {
                    let (c1t, c1v, c2t, c2v, t1, v1) = (
                        c.segments[i],
                        c.segments[i + 1],
                        c.segments[i + 2],
                        c.segments[i + 3],
                        c.segments[i + 4],
                        c.segments[i + 5],
                    );
                    segments.push(MotionSegment::Bezier {
                        t0,
                        v0,
                        c1t,
                        c1v,
                        c2t,
                        c2v,
                        t1,
                        v1,
                    });
                    t0 = t1;
                    v0 = v1;
                    i += 6;
                }
                2 if i + 1 < c.segments.len() => {
                    let (t1, v1) = (c.segments[i], c.segments[i + 1]);
                    segments.push(MotionSegment::Stepped { t0, v0, t1, v1 });
                    t0 = t1;
                    v0 = v1;
                    i += 2;
                }
                3 if i + 1 < c.segments.len() => {
                    let (t1, v1) = (c.segments[i], c.segments[i + 1]);
                    segments.push(MotionSegment::InverseStepped { t0, v0, t1, v1 });
                    t0 = t1;
                    v0 = v1;
                    i += 2;
                }
                _ => break,
            }
        }
        curves.push(MotionCurve {
            target,
            id: c.id,
            first_time,
            first_value,
            segments,
        });
    }

    let duration = if parsed.meta.duration > 1e-4 {
        parsed.meta.duration
    } else {
        curves
            .iter()
            .filter_map(|c| c.segments.last().map(MotionSegment::t1))
            .fold(0.0f32, f32::max)
    };

    Ok(Motion3Clip {
        duration,
        fps: parsed.meta.fps.clamp(1.0, 120.0),
        curves,
    })
}
