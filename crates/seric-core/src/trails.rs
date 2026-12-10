// 内置动态刀光与丝带拖尾系统：支持单骨丝带、双挂点剑刃刀光、Catmull-Rom 弧线平滑细分与全端内置导出

use crate::math::{Affine2D, Color, Vec2};
use crate::model::KeyframeF32;
use crate::render::RenderVertex;
use serde::{Deserialize, Serialize};

#[inline]
fn dist_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}

// 单条拖尾允许保留的最大采样点数（防止极端高帧率或长寿命占用过高内存）
pub const MAX_TRAIL_SAMPLES: usize = 128;
// 相邻采样点之间的最大样条细分段数
pub const MAX_TRAIL_SUBDIVISIONS: u32 = 8;

// 开箱即用的内置刀光与丝带风格预设
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrailPreset {
    SwordSlash,
    SilkRibbon,
    EnergyArc,
    CometFlame,
}

impl TrailPreset {
    pub const ALL: [Self; 4] = [
        Self::SwordSlash,
        Self::SilkRibbon,
        Self::EnergyArc,
        Self::CometFlame,
    ];
}

// 刀光与丝带拖尾附件配置（随骨架与 SRB 二进制持久化）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrailAttachment {
    pub name: String,
    // true = 双挂点刀光（沿 tip_a..tip_b 刀刃扫出弧面）；false = 单骨居中丝带
    #[serde(default = "default_true")]
    pub dual_edge: bool,
    // 局部挂点 A（刀柄端，或单骨丝带挂点偏移）
    #[serde(default)]
    pub tip_a: Vec2,
    // 局部挂点 B（刀尖端，仅双挂点刀光使用）
    #[serde(default = "default_tip_b")]
    pub tip_b: Vec2,
    // 单骨丝带模式起点宽度（像素）
    #[serde(default = "default_width_start")]
    pub width_start: f32,
    // 单骨丝带模式末端宽度（像素）
    #[serde(default = "default_width_end")]
    pub width_end: f32,
    // 拖尾存活时长（秒）
    #[serde(default = "default_lifetime")]
    pub lifetime: f32,
    // 产生新采样点的最小位移距离（像素）
    #[serde(default = "default_min_step")]
    pub min_step: f32,
    // 相邻采样间 Catmull-Rom 弧线细分段数（1..=8）
    #[serde(default = "default_subdivisions")]
    pub subdivisions: u32,
    // 头部、中段、尾部三段渐变颜色
    #[serde(default = "default_color_start")]
    pub color_start: Color,
    #[serde(default = "default_color_mid")]
    pub color_mid: Color,
    #[serde(default = "default_color_end")]
    pub color_end: Color,
    // 头部淡入与尾部淡出比例（0..=0.5）
    #[serde(default = "default_fade_in")]
    pub fade_in: f32,
    #[serde(default = "default_fade_out")]
    pub fade_out: f32,
    // 0 = 使用内置程序化柔边高亮带；>0 = 采样指定贴图 ID
    #[serde(default)]
    pub texture_id: u32,
    // 沿拖尾长度方向的 UV 平铺倍率
    #[serde(default = "default_one")]
    pub uv_tile: f32,
    // 导出循环动画时预热一圈以无缝衔接
    #[serde(default)]
    pub prewarm: bool,
    // 默认是否处于发射拖尾状态（可由时间轴 TrailTrack 动态开关）
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}
fn default_tip_b() -> Vec2 {
    Vec2::new(0.0, 88.0)
}
fn default_width_start() -> f32 {
    18.0
}
fn default_width_end() -> f32 {
    2.0
}
fn default_lifetime() -> f32 {
    0.26
}
fn default_min_step() -> f32 {
    2.5
}
fn default_subdivisions() -> u32 {
    4
}
fn default_color_start() -> Color {
    Color::new(0.92, 0.99, 1.0, 1.0)
}
fn default_color_mid() -> Color {
    Color::new(0.30, 0.78, 1.0, 0.86)
}
fn default_color_end() -> Color {
    Color::new(0.16, 0.36, 1.0, 0.0)
}
fn default_fade_in() -> f32 {
    0.04
}
fn default_fade_out() -> f32 {
    0.55
}
fn default_one() -> f32 {
    1.0
}

impl Default for TrailAttachment {
    fn default() -> Self {
        Self::from_preset("trail", TrailPreset::SwordSlash)
    }
}

impl TrailAttachment {
    // 按预设快速构造刀光或丝带拖尾配置
    pub fn from_preset(name: impl Into<String>, preset: TrailPreset) -> Self {
        let name = name.into();
        match preset {
            TrailPreset::SwordSlash => Self {
                name,
                dual_edge: true,
                tip_a: Vec2::new(0.0, 8.0),
                tip_b: Vec2::new(0.0, 92.0),
                width_start: 20.0,
                width_end: 2.0,
                lifetime: 0.24,
                min_step: 2.5,
                subdivisions: 4,
                color_start: Color::new(0.94, 0.99, 1.0, 1.0),
                color_mid: Color::new(0.28, 0.78, 1.0, 0.88),
                color_end: Color::new(0.14, 0.34, 0.98, 0.0),
                fade_in: 0.03,
                fade_out: 0.52,
                texture_id: 0,
                uv_tile: 1.0,
                prewarm: false,
                enabled: true,
            },
            TrailPreset::SilkRibbon => Self {
                name,
                dual_edge: false,
                tip_a: Vec2::ZERO,
                tip_b: Vec2::new(0.0, 48.0),
                width_start: 16.0,
                width_end: 1.5,
                lifetime: 0.56,
                min_step: 2.5,
                subdivisions: 3,
                color_start: Color::new(1.0, 0.76, 0.88, 0.96),
                color_mid: Color::new(0.96, 0.46, 0.72, 0.78),
                color_end: Color::new(0.62, 0.36, 0.96, 0.0),
                fade_in: 0.06,
                fade_out: 0.65,
                texture_id: 0,
                uv_tile: 1.0,
                prewarm: true,
                enabled: true,
            },
            TrailPreset::EnergyArc => Self {
                name,
                dual_edge: true,
                tip_a: Vec2::new(0.0, 12.0),
                tip_b: Vec2::new(0.0, 82.0),
                width_start: 24.0,
                width_end: 3.0,
                lifetime: 0.28,
                min_step: 2.5,
                subdivisions: 5,
                color_start: Color::new(1.0, 0.97, 0.80, 1.0),
                color_mid: Color::new(1.0, 0.64, 0.20, 0.90),
                color_end: Color::new(0.86, 0.16, 0.18, 0.0),
                fade_in: 0.04,
                fade_out: 0.50,
                texture_id: 0,
                uv_tile: 1.0,
                prewarm: false,
                enabled: true,
            },
            TrailPreset::CometFlame => Self {
                name,
                dual_edge: false,
                tip_a: Vec2::ZERO,
                tip_b: Vec2::new(0.0, 40.0),
                width_start: 22.0,
                width_end: 0.0,
                lifetime: 0.42,
                min_step: 2.0,
                subdivisions: 3,
                color_start: Color::new(1.0, 0.98, 0.86, 1.0),
                color_mid: Color::new(1.0, 0.50, 0.14, 0.86),
                color_end: Color::new(0.58, 0.08, 0.06, 0.0),
                fade_in: 0.02,
                fade_out: 0.62,
                texture_id: 0,
                uv_tile: 1.0,
                prewarm: true,
                enabled: true,
            },
        }
    }

    // 保留当前名称与贴图，仅套用指定风格预设
    pub fn apply_preset(&mut self, preset: TrailPreset) {
        let name = self.name.clone();
        let tex = self.texture_id;
        *self = Self::from_preset(name, preset);
        self.texture_id = tex;
    }
}

// 动画里的拖尾启停关键帧轨道（>=0.5 为开启拖尾，<0.5 为断开截尾）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrailTrack {
    pub slot_index: usize,
    #[serde(default)]
    pub active: Vec<KeyframeF32>,
}

// 拖尾历史世界空间采样点
#[derive(Debug, Clone, Copy)]
pub struct TrailSample {
    pub p_a: Vec2,
    pub p_b: Vec2,
    pub birth_time: f32,
    // true 表示此采样为新一段的起点（与前一点之间不连面，避免断开重开时拉丝）
    pub break_before: bool,
}

// 单个插槽的实时世界空间拖尾缓冲
#[derive(Debug, Clone, Default)]
pub struct TrailSimState {
    pub samples: Vec<TrailSample>,
    pub sim_time: f32,
    pub last_anim_time: f32,
    pub was_active: bool,
    pub live_active: bool,
}

impl TrailSimState {
    // 清空拖尾残留采样点
    pub fn clear(&mut self) {
        self.samples.clear();
        self.was_active = false;
        self.live_active = false;
    }

    // 推进拖尾历史采样队列（自动处理断尾、回拨重置与最小步长过滤）
    pub fn step(
        &mut self,
        cfg: &TrailAttachment,
        bone_world: Affine2D,
        dt: f32,
        active: bool,
        anim_time: f32,
    ) {
        if !dt.is_finite() || dt < 0.0 {
            self.clear();
            self.last_anim_time = anim_time;
            return;
        }
        // 时间轴大幅回跳或非循环跳帧时自动清理旧残影
        if anim_time + 1e-3 < self.last_anim_time && (self.last_anim_time - anim_time) > 0.25 {
            self.samples.clear();
            self.was_active = false;
        }
        self.last_anim_time = anim_time;

        let dt_clamped = dt.min(0.1);
        self.sim_time += dt_clamped;
        let life = cfg.lifetime.clamp(0.02, 5.0);
        let cutoff = self.sim_time - life;
        if !self.samples.is_empty() {
            let mut drop_n = 0usize;
            while drop_n < self.samples.len() && self.samples[drop_n].birth_time < cutoff {
                drop_n += 1;
            }
            if drop_n > 0 {
                self.samples.drain(..drop_n);
                if let Some(first) = self.samples.first_mut() {
                    first.break_before = true;
                }
            }
        }

        let emitting = active && cfg.enabled;
        self.live_active = emitting;
        if !emitting {
            self.was_active = false;
            return;
        }

        let p_a = bone_world.transform_point(cfg.tip_a);
        let p_b = bone_world.transform_point(cfg.tip_b);
        let min_step_sq = cfg.min_step.clamp(0.5, 80.0).powi(2);

        let need_break = !self.was_active || self.samples.is_empty();
        let should_push = if need_break {
            true
        } else if let Some(last) = self.samples.last() {
            let da = dist_sq(p_a, last.p_a);
            let db = if cfg.dual_edge {
                dist_sq(p_b, last.p_b)
            } else {
                0.0
            };
            da.max(db) >= min_step_sq || (self.sim_time - last.birth_time) >= (life * 0.18).max(0.025)
        } else {
            true
        };

        if should_push {
            self.samples.push(TrailSample {
                p_a,
                p_b,
                birth_time: self.sim_time,
                break_before: need_break,
            });
            if self.samples.len() > MAX_TRAIL_SAMPLES {
                let over = self.samples.len() - MAX_TRAIL_SAMPLES;
                self.samples.drain(..over);
                if let Some(first) = self.samples.first_mut() {
                    first.break_before = true;
                }
            }
        }
        self.was_active = true;
    }
}

// 计算拖尾在归一化寿命 u∈[0,1]（0=最新头部，1=最旧尾部）处的颜色与淡入淡出透明度
pub fn eval_trail_color(cfg: &TrailAttachment, u: f32) -> Color {
    let u = u.clamp(0.0, 1.0);
    let base = if u < 0.5 {
        let t = u * 2.0;
        Color::new(
            cfg.color_start.r + (cfg.color_mid.r - cfg.color_start.r) * t,
            cfg.color_start.g + (cfg.color_mid.g - cfg.color_start.g) * t,
            cfg.color_start.b + (cfg.color_mid.b - cfg.color_start.b) * t,
            cfg.color_start.a + (cfg.color_mid.a - cfg.color_start.a) * t,
        )
    } else {
        let t = (u - 0.5) * 2.0;
        Color::new(
            cfg.color_mid.r + (cfg.color_end.r - cfg.color_mid.r) * t,
            cfg.color_mid.g + (cfg.color_end.g - cfg.color_mid.g) * t,
            cfg.color_mid.b + (cfg.color_end.b - cfg.color_mid.b) * t,
            cfg.color_mid.a + (cfg.color_end.a - cfg.color_mid.a) * t,
        )
    };
    let mut alpha = base.a;
    if cfg.fade_in > 1e-4 && u < cfg.fade_in {
        alpha *= (u / cfg.fade_in).clamp(0.0, 1.0);
    }
    if cfg.fade_out > 1e-4 && u > (1.0 - cfg.fade_out) {
        alpha *= ((1.0 - u) / cfg.fade_out).clamp(0.0, 1.0);
    }
    Color::new(base.r, base.g, base.b, alpha.clamp(0.0, 1.0))
}

#[inline]
fn catmull_rom(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let t2 = t * t;
    let t3 = t2 * t;
    Vec2::new(
        0.5 * ((2.0 * p1.x)
            + (-p0.x + p2.x) * t
            + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
            + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3),
        0.5 * ((2.0 * p1.y)
            + (-p0.y + p2.y) * t
            + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
            + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3),
    )
}

#[inline]
fn make_v(pos: Vec2, u: f32, v: f32, c: Color) -> RenderVertex {
    RenderVertex {
        x: pos.x,
        y: pos.y,
        u,
        v,
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

// 为拖尾生成平滑样条三角条带几何（单次绘制调用），返回有效采样段数
pub fn emit_trail_geometry(
    cfg: &TrailAttachment,
    bone_world: Affine2D,
    slot_color: Color,
    sim: Option<&TrailSimState>,
    out_verts: &mut Vec<RenderVertex>,
    out_indices: &mut Vec<u32>,
) -> usize {
    let Some(sim) = sim else {
        return 0;
    };
    if sim.samples.is_empty() {
        return 0;
    }

    let life = cfg.lifetime.clamp(0.02, 5.0);
    let subdiv = cfg.subdivisions.clamp(1, MAX_TRAIL_SUBDIVISIONS) as usize;
    let uv_tile = cfg.uv_tile.clamp(0.05, 32.0);
    let has_tex = cfg.texture_id > 0;
    let live_a = bone_world.transform_point(cfg.tip_a);
    let live_b = bone_world.transform_point(cfg.tip_b);

    // 按 break_before 将采样切分为多条互不粘连的连续丝带段
    let mut run_start = 0usize;
    let total_samples = sim.samples.len();
    let mut total_emitted_pts = 0usize;
    let mut ctrl_buf: Vec<TrailSample> = Vec::with_capacity(total_samples + 1);
    let mut dense: Vec<(Vec2, Vec2, f32)> = Vec::new();

    while run_start < total_samples {
        let mut run_end = run_start + 1;
        while run_end < total_samples && !sim.samples[run_end].break_before {
            run_end += 1;
        }
        ctrl_buf.clear();
        ctrl_buf.extend_from_slice(&sim.samples[run_start..run_end]);

        // 最新一段且当前处于活跃状态时，把实时刀刃位置焊到头部消除 1 帧延迟
        if run_end == total_samples && sim.live_active && cfg.enabled {
            let last = ctrl_buf.last().copied();
            let dist_sq_v = last.map_or(f32::MAX, |l| {
                dist_sq(live_a, l.p_a).max(if cfg.dual_edge {
                    dist_sq(live_b, l.p_b)
                } else {
                    0.0
                })
            });
            if dist_sq_v > 0.25 {
                ctrl_buf.push(TrailSample {
                    p_a: live_a,
                    p_b: live_b,
                    birth_time: sim.sim_time,
                    break_before: false,
                });
            }
        }

        if ctrl_buf.len() >= 2 {
            dense.clear();
            let n = ctrl_buf.len();
            for i in 0..(n - 1) {
                let s0 = ctrl_buf[i.saturating_sub(1)];
                let s1 = ctrl_buf[i];
                let s2 = ctrl_buf[i + 1];
                let s3 = ctrl_buf[(i + 2).min(n - 1)];
                let steps = if i + 2 == n { subdiv + 1 } else { subdiv };
                for k in 0..steps {
                    let t = k as f32 / subdiv as f32;
                    let pa = catmull_rom(s0.p_a, s1.p_a, s2.p_a, s3.p_a, t);
                    let pb = if cfg.dual_edge {
                        catmull_rom(s0.p_b, s1.p_b, s2.p_b, s3.p_b, t)
                    } else {
                        pa
                    };
                    let birth = s1.birth_time + (s2.birth_time - s1.birth_time) * t;
                    let age01 = ((sim.sim_time - birth) / life).clamp(0.0, 1.0);
                    dense.push((pa, pb, age01));
                }
            }

            let m = dense.len();
            if m >= 2 {
                total_emitted_pts += m;
                let base_v = out_verts.len() as u32;
                let cols_per_row: u32 = if has_tex { 2 } else { 3 };

                for i in 0..m {
                    let (pa, pb, age01) = dense[i];
                    let col = eval_trail_color(cfg, age01).mul(slot_color);
                    let u = age01 * uv_tile;

                    let (edge0, mid, edge1) = if cfg.dual_edge {
                        let c = Vec2::new(
                            pa.x + (pb.x - pa.x) * 0.72,
                            pa.y + (pb.y - pa.y) * 0.72,
                        );
                        (pa, c, pb)
                    } else {
                        let prev = dense[i.saturating_sub(1)].0;
                        let next = dense[(i + 1).min(m - 1)].0;
                        let tang = Vec2::new(next.x - prev.x, next.y - prev.y);
                        let len = tang.length();
                        let normal = if len > 1e-4 {
                            Vec2::new(-tang.y / len, tang.x / len)
                        } else {
                            Vec2::new(0.0, 1.0)
                        };
                        let hw = (cfg.width_start + (cfg.width_end - cfg.width_start) * age01)
                            .max(0.0)
                            * 0.5;
                        (
                            Vec2::new(pa.x - normal.x * hw, pa.y - normal.y * hw),
                            pa,
                            Vec2::new(pa.x + normal.x * hw, pa.y + normal.y * hw),
                        )
                    };

                    if has_tex {
                        out_verts.push(make_v(edge0, u, 0.0, col));
                        out_verts.push(make_v(edge1, u, 1.0, col));
                    } else if cfg.dual_edge {
                        // 程序化双挂点刀光：刀柄柔化淡出，近刀锋处核芯高光，刀尖利落明亮
                        let hilt_col = Color::new(col.r, col.g, col.b, col.a * 0.08);
                        let core_col = Color::new(
                            (col.r * 1.12).min(1.0),
                            (col.g * 1.12).min(1.0),
                            (col.b * 1.12).min(1.0),
                            col.a,
                        );
                        let tip_col = Color::new(
                            (col.r * 1.18).min(1.0),
                            (col.g * 1.18).min(1.0),
                            (col.b * 1.18).min(1.0),
                            col.a * 0.92,
                        );
                        out_verts.push(make_v(edge0, u, 0.0, hilt_col));
                        out_verts.push(make_v(mid, u, 0.72, core_col));
                        out_verts.push(make_v(edge1, u, 1.0, tip_col));
                    } else {
                        // 程序化单骨丝带：两侧自然抗锯齿柔边，中轴饱满发光
                        let edge_col = Color::new(col.r, col.g, col.b, 0.0);
                        out_verts.push(make_v(edge0, u, 0.0, edge_col));
                        out_verts.push(make_v(mid, u, 0.5, col));
                        out_verts.push(make_v(edge1, u, 1.0, edge_col));
                    }
                }

                for i in 0..(m as u32 - 1) {
                    let r0 = base_v + i * cols_per_row;
                    let r1 = base_v + (i + 1) * cols_per_row;
                    if cols_per_row == 2 {
                        out_indices.extend_from_slice(&[r0, r0 + 1, r1 + 1, r0, r1 + 1, r1]);
                    } else {
                        out_indices.extend_from_slice(&[
                            r0,
                            r0 + 1,
                            r1 + 1,
                            r0,
                            r1 + 1,
                            r1,
                            r0 + 1,
                            r0 + 2,
                            r1 + 2,
                            r0 + 1,
                            r1 + 2,
                            r1 + 1,
                        ]);
                    }
                }
            }
        }
        run_start = run_end;
    }

    total_emitted_pts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_spline_builds_smooth_blade_strip_and_respects_cuts() {
        let cfg = TrailAttachment::from_preset("slash", TrailPreset::SwordSlash);
        let mut sim = TrailSimState::default();
        for i in 0..6 {
            let ang = (i as f32) * 0.35;
            let tf = Affine2D::from_trs(i as f32 * 18.0, (ang.sin()) * 20.0, ang.to_degrees(), 1.0, 1.0);
            sim.step(&cfg, tf, 0.02, true, i as f32 * 0.02);
        }
        // 断开再开启应产生独立段而不粘连
        let mid_tf = Affine2D::from_trs(120.0, 0.0, 45.0, 1.0, 1.0);
        sim.step(&cfg, mid_tf, 0.02, false, 0.12);
        sim.step(&cfg, Affine2D::from_trs(200.0, 30.0, 90.0, 1.0, 1.0), 0.02, true, 0.14);
        sim.step(&cfg, Affine2D::from_trs(230.0, 50.0, 110.0, 1.0, 1.0), 0.02, true, 0.16);

        let mut verts = Vec::new();
        let mut inds = Vec::new();
        let pts = emit_trail_geometry(&cfg, Affine2D::from_trs(240.0, 55.0, 115.0, 1.0, 1.0), Color::WHITE, Some(&sim), &mut verts, &mut inds);
        assert!(pts >= 10, "样条细分后应生成平滑密集采样点");
        assert!(!verts.is_empty() && inds.len() % 3 == 0);
        assert!(sim.samples.iter().any(|s| s.break_before));
    }
}
