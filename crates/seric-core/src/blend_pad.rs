// 2.5D 二维姿态混合盘系统：基于散点逆距离平滑插值，联动骨骼变换、网格形变与绘制顺序

use crate::math::Vec2;
use crate::model::{BonePose, KeyframeVec2, SkeletonData};
use serde::{Deserialize, Serialize};

// 单个姿态点记录的一根骨骼相对装配姿态的增量
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BlendPadBoneDelta {
    pub bone_index: usize,
    pub pose_delta: BonePose,
}

// 单个姿态点记录的一个插槽网格顶点位移增量
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlendPadDeformDelta {
    pub slot_index: usize,
    pub offsets: Vec<Vec2>,
}

// 二维混合盘上的一个标定姿态采样点（x, y ∈ [-1, 1]）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlendPadSample {
    pub name: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub bone_deltas: Vec<BlendPadBoneDelta>,
    #[serde(default)]
    pub slot_deforms: Vec<BlendPadDeformDelta>,
    // 当角色转头/转身需要交换前后遮挡时可选记录绘制顺序
    #[serde(default)]
    pub draw_order: Option<Vec<usize>>,
}

// 2.5D 二维姿态混合盘配置（随骨架与 SRB 持久化）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlendPad2D {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    // 当前混合盘摇杆 X/Y 坐标（-1.0..=1.0）
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    // 编辑器或运行时是否跟随鼠标视线自动追踪
    #[serde(default)]
    pub follow_cursor: bool,
    // 跟随平滑速率（值越大响应越快）
    #[serde(default = "default_smooth")]
    pub smooth_speed: f32,
    #[serde(default)]
    pub samples: Vec<BlendPadSample>,
}

fn default_true() -> bool {
    true
}
fn default_smooth() -> f32 {
    10.0
}

impl Default for BlendPad2D {
    fn default() -> Self {
        Self::new("2.5D 朝向盘")
    }
}

impl BlendPad2D {
    // 创建一个空白的 2.5D 二维姿态混合盘（默认包含中心零点）
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            enabled: true,
            x: 0.0,
            y: 0.0,
            follow_cursor: false,
            smooth_speed: 10.0,
            samples: vec![BlendPadSample {
                name: "正面中心".to_string(),
                x: 0.0,
                y: 0.0,
                bone_deltas: Vec::new(),
                slot_deforms: Vec::new(),
                draw_order: None,
            }],
        }
    }

    // 预置 5 点标准 2.5D 转向框架（中心 + 左/右/上/下），用户可逐点微调并覆盖录制
    pub fn preset_five_point(name: impl Into<String>) -> Self {
        let mut pad = Self::new(name);
        for (lbl, x, y) in [
            ("左转", -1.0, 0.0),
            ("右转", 1.0, 0.0),
            ("抬头", 0.0, 1.0),
            ("低头", 0.0, -1.0),
        ] {
            pad.samples.push(BlendPadSample {
                name: lbl.to_string(),
                x,
                y,
                bone_deltas: Vec::new(),
                slot_deforms: Vec::new(),
                draw_order: None,
            });
        }
        pad
    }
}

// 动画中的 2.5D 混合盘 XY 坐标关键帧轨道
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlendPadTrack {
    pub pad_index: usize,
    #[serde(default)]
    pub xy: Vec<KeyframeVec2>,
}

// 计算任意 (x, y) 坐标对各采样点的归一化平滑权重（命中采样点时严格精确复现该点姿态）
pub fn compute_blend_pad_weights(samples: &[BlendPadSample], x: f32, y: f32, out: &mut Vec<f32>) {
    out.clear();
    if samples.is_empty() {
        return;
    }
    out.resize(samples.len(), 0.0);
    if samples.len() == 1 {
        out[0] = 1.0;
        return;
    }

    let mut sum = 0.0_f32;
    for (i, s) in samples.iter().enumerate() {
        let dx = x - s.x;
        let dy = y - s.y;
        let d2 = dx * dx + dy * dy;
        if d2 < 1e-6 {
            out.fill(0.0);
            out[i] = 1.0;
            return;
        }
        // 立方反距离衰减（1 / d^3），兼顾平滑过渡与局部主导性
        let w = 1.0 / (d2 * d2.sqrt());
        out[i] = w;
        sum += w;
    }
    if sum > 1e-8 {
        let inv = 1.0 / sum;
        for w in out.iter_mut() {
            *w *= inv;
        }
    } else {
        out[0] = 1.0;
    }
}

// 从当前骨架运行姿态与装配姿态做差，捕获为可复用的混合盘姿态采样点
pub fn capture_blend_pad_sample(
    data: &SkeletonData,
    name: impl Into<String>,
    x: f32,
    y: f32,
    current_poses: &[BonePose],
    current_deforms: &[Vec<Vec2>],
    current_draw_order: &[usize],
    include_draw_order: bool,
) -> BlendPadSample {
    let mut bone_deltas = Vec::new();
    for (i, bone) in data.bones.iter().enumerate() {
        let Some(&cur) = current_poses.get(i) else {
            continue;
        };
        let s = bone.setup;
        let d = BonePose {
            x: cur.x - s.x,
            y: cur.y - s.y,
            rotation: cur.rotation - s.rotation,
            scale_x: cur.scale_x - s.scale_x,
            scale_y: cur.scale_y - s.scale_y,
            shear_x: cur.shear_x - s.shear_x,
            shear_y: cur.shear_y - s.shear_y,
        };
        let eps = 1e-4;
        if d.x.abs() > eps
            || d.y.abs() > eps
            || d.rotation.abs() > eps
            || d.scale_x.abs() > eps
            || d.scale_y.abs() > eps
            || d.shear_x.abs() > eps
            || d.shear_y.abs() > eps
        {
            bone_deltas.push(BlendPadBoneDelta {
                bone_index: i,
                pose_delta: d,
            });
        }
    }

    let mut slot_deforms = Vec::new();
    for (si, defs) in current_deforms.iter().enumerate() {
        if defs.iter().any(|v| v.x * v.x + v.y * v.y > 1e-6) {
            slot_deforms.push(BlendPadDeformDelta {
                slot_index: si,
                offsets: defs.clone(),
            });
        }
    }

    let draw_order = if include_draw_order
        && current_draw_order.len() == data.slots.len()
        && current_draw_order.iter().enumerate().any(|(i, &s)| i != s)
    {
        Some(current_draw_order.to_vec())
    } else {
        None
    };

    BlendPadSample {
        name: name.into(),
        x: x.clamp(-1.0, 1.0),
        y: y.clamp(-1.0, 1.0),
        bone_deltas,
        slot_deforms,
        draw_order,
    }
}

// 将骨架上全部启用的 2.5D 姿态混合盘叠加到局部姿态、网格变形与绘制顺序上
pub fn apply_blend_pads(
    pads: &[BlendPad2D],
    coords_override: &[Option<Vec2>],
    local_poses: &mut [BonePose],
    slot_deforms: &mut [Vec<Vec2>],
    draw_order: &mut Vec<usize>,
    slot_count: usize,
) {
    let mut weights = Vec::new();
    for (pi, pad) in pads.iter().enumerate() {
        if !pad.enabled || pad.samples.is_empty() {
            continue;
        }
        let pos = coords_override
            .get(pi)
            .copied()
            .flatten()
            .unwrap_or_else(|| Vec2::new(pad.x, pad.y));
        let x = pos.x.clamp(-1.0, 1.0);
        let y = pos.y.clamp(-1.0, 1.0);
        compute_blend_pad_weights(&pad.samples, x, y, &mut weights);

        let mut best_do: Option<(f32, &Vec<usize>)> = None;
        for (sample, &w) in pad.samples.iter().zip(weights.iter()) {
            if w <= 1e-5 {
                continue;
            }
            for bd in &sample.bone_deltas {
                if let Some(pose) = local_poses.get_mut(bd.bone_index) {
                    pose.x += bd.pose_delta.x * w;
                    pose.y += bd.pose_delta.y * w;
                    pose.rotation += bd.pose_delta.rotation * w;
                    pose.scale_x += bd.pose_delta.scale_x * w;
                    pose.scale_y += bd.pose_delta.scale_y * w;
                    pose.shear_x += bd.pose_delta.shear_x * w;
                    pose.shear_y += bd.pose_delta.shear_y * w;
                }
            }
            for sd in &sample.slot_deforms {
                if let Some(dst) = slot_deforms.get_mut(sd.slot_index) {
                    if dst.len() < sd.offsets.len() {
                        dst.resize(sd.offsets.len(), Vec2::ZERO);
                    }
                    for (d, &o) in dst.iter_mut().zip(sd.offsets.iter()) {
                        d.x += o.x * w;
                        d.y += o.y * w;
                    }
                }
            }
            if let Some(ref ord) = sample.draw_order
                && ord.len() == slot_count
                && w >= 0.35
                && best_do.is_none_or(|(bw, _)| w > bw)
            {
                best_do = Some((w, ord));
            }
        }
        if let Some((_, ord)) = best_do {
            *draw_order = ord.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_pad_exact_corners_and_smooth_midpoint() {
        let mut pad = BlendPad2D::new("head");
        pad.samples[0].bone_deltas.push(BlendPadBoneDelta {
            bone_index: 0,
            pose_delta: BonePose {
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                scale_x: 0.0,
                scale_y: 0.0,
                shear_x: 0.0,
                shear_y: 0.0,
            },
        });
        pad.samples.push(BlendPadSample {
            name: "right".to_string(),
            x: 1.0,
            y: 0.0,
            bone_deltas: vec![BlendPadBoneDelta {
                bone_index: 0,
                pose_delta: BonePose {
                    x: 20.0,
                    y: 0.0,
                    rotation: 30.0,
                    scale_x: 0.0,
                    scale_y: 0.0,
                    shear_x: 0.0,
                    shear_y: 0.0,
                },
            }],
            slot_deforms: Vec::new(),
            draw_order: None,
        });

        let mut poses = vec![BonePose::default()];
        let mut defs = vec![Vec::new()];
        let mut order = Vec::new();
        apply_blend_pads(&[pad.clone()], &[Some(Vec2::new(1.0, 0.0))], &mut poses, &mut defs, &mut order, 0);
        assert!((poses[0].x - 20.0).abs() < 1e-3);
        assert!((poses[0].rotation - 30.0).abs() < 1e-3);

        let mut mid = vec![BonePose::default()];
        apply_blend_pads(&[pad], &[Some(Vec2::new(0.5, 0.0))], &mut mid, &mut defs, &mut order, 0);
        assert!((mid[0].x - 10.0).abs() < 1e-3);
        assert!((mid[0].rotation - 15.0).abs() < 1e-3);
    }
}
