// 高性能 2D 内置粒子系统：确定性解析求值、世界空间拖尾池、预设模板与合批顶点展开

use crate::curve::sample_f32;
use crate::math::{Affine2D, Color, Vec2};
use crate::model::{BlendMode, KeyframeF32, SequenceConfig};
use crate::render::RenderVertex;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

// 粒子上限硬限制，防止异常配置拖垮编辑器或运行帧率
pub const MAX_PARTICLES_LIMIT: u32 = 2000;
const MAX_SAFE_EMIT_RATE: f32 = 2000.0;
const MAX_SAFE_LIFETIME: f32 = 60.0;
const MAX_SAFE_EMIT_OVER_DIST: f32 = 5.0;
const MAX_SAFE_NOISE_STRENGTH: f32 = 400.0;

// 预计算单位圆/星芒查找表，热循环零 sin_cos 开销
const GLOW_UNIT: [(f32, f32); 10] = [
    (1.0, 0.0),
    (0.809017, 0.58778524),
    (0.309017, 0.95105654),
    (-0.309017, 0.95105654),
    (-0.809017, 0.58778524),
    (-1.0, 0.0),
    (-0.809017, -0.58778524),
    (-0.309017, -0.95105654),
    (0.309017, -0.95105654),
    (0.809017, -0.58778524),
];

const SPARKLE_UNIT: [(f32, f32, bool); 8] = [
    (1.0, 0.0, true),
    (0.16970563, 0.16970563, false),
    (0.0, 1.0, true),
    (-0.16970563, 0.16970563, false),
    (-1.0, 0.0, true),
    (-0.16970563, -0.16970563, false),
    (0.0, -1.0, true),
    (0.16970563, -0.16970563, false),
];

const RING_UNIT: [(f32, f32); 12] = [
    (1.0, 0.0),
    (0.8660254, 0.5),
    (0.5, 0.8660254),
    (0.0, 1.0),
    (-0.5, 0.8660254),
    (-0.8660254, 0.5),
    (-1.0, 0.0),
    (-0.8660254, -0.5),
    (-0.5, -0.8660254),
    (0.0, -1.0),
    (0.5, -0.8660254),
    (0.8660254, -0.5),
];

// 粒子发射区域形状
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ParticleEmitterShape {
    Point,
    Circle { radius: f32 },
    Ring { radius: f32 },
    Line { half_length: f32 },
    Box { half_width: f32, half_height: f32 },
}

impl Default for ParticleEmitterShape {
    fn default() -> Self {
        Self::Point
    }
}

// 无外部贴图时使用的内置程序化粒子外形（通过顶点色 Alpha 渐隐实现零贴图柔光）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ParticleSoftShape {
    #[default]
    SoftGlow = 0,
    Quad = 1,
    Sparkle = 2,
    Ring = 3,
}

impl ParticleSoftShape {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Quad,
            2 => Self::Sparkle,
            3 => Self::Ring,
            _ => Self::SoftGlow,
        }
    }
}

// 编辑器开箱即用的内置粒子风格预设
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticlePreset {
    Sparks,
    GlowDust,
    Smoke,
    Petals,
    BurstRing,
    MagicTrail,
}

impl ParticlePreset {
    pub const ALL: [Self; 6] = [
        Self::Sparks,
        Self::GlowDust,
        Self::Smoke,
        Self::Petals,
        Self::BurstRing,
        Self::MagicTrail,
    ];

    pub fn recommended_blend(self) -> BlendMode {
        match self {
            Self::Smoke | Self::Petals => BlendMode::Normal,
            Self::Sparks | Self::GlowDust | Self::BurstRing | Self::MagicTrail => BlendMode::Additive,
        }
    }
}

fn default_seed() -> u32 { 1337 }
fn default_max_particles() -> u32 { 160 }
fn default_emit_rate() -> f32 { 28.0 }
fn default_lifetime() -> f32 { 1.1 }
fn default_size_start() -> f32 { 14.0 }
fn default_size_end() -> f32 { 2.0 }
fn default_fade_in() -> f32 { 0.12 }
fn default_fade_out() -> f32 { 0.35 }
fn default_noise_frequency() -> f32 { 1.8 }
fn default_color_start() -> Color { Color::new(1.0, 0.92, 0.62, 1.0) }
fn default_color_mid() -> Color { Color::new(1.0, 0.56, 0.22, 0.9) }
fn default_color_end() -> Color { Color::new(0.85, 0.2, 0.08, 0.0) }
fn default_unit_uv() -> [f32; 4] { [0.0, 0.0, 1.0, 1.0] }

// 内置粒子发射器附件（挂载于插槽下，复用现有绘制顺序、混合模式、裁剪与 SRB 导出）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParticleAttachment {
    pub name: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default)]
    pub shape: ParticleEmitterShape,
    #[serde(default)]
    pub soft_shape: ParticleSoftShape,
    #[serde(default)]
    pub texture_id: u32,
    #[serde(default = "default_unit_uv")]
    pub uv: [f32; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<SequenceConfig>,
    #[serde(default)]
    pub world_space: bool,
    #[serde(default)]
    pub prewarm: bool,
    #[serde(default = "default_seed")]
    pub seed: u32,
    #[serde(default = "default_max_particles")]
    pub max_particles: u32,
    #[serde(default = "default_emit_rate")]
    pub emit_rate: f32,
    // 按发射器世界位移距离追加发射（颗/像素，适合武器挥斩拖尾，静止不堆叠）
    #[serde(default)]
    pub emit_over_distance: f32,
    #[serde(default)]
    pub burst_count: u32,
    #[serde(default = "default_lifetime")]
    pub lifetime: f32,
    #[serde(default)]
    pub lifetime_var: f32,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub speed_var: f32,
    #[serde(default)]
    pub angle_deg: f32,
    #[serde(default)]
    pub spread_deg: f32,
    #[serde(default)]
    pub gravity_x: f32,
    #[serde(default)]
    pub gravity_y: f32,
    #[serde(default)]
    pub drag: f32,
    // 轻量正弦涡旋扰动强度（像素/秒²，0 关闭）
    #[serde(default)]
    pub noise_strength: f32,
    // 涡旋扰动频率（Hz）
    #[serde(default = "default_noise_frequency")]
    pub noise_frequency: f32,
    #[serde(default = "default_size_start")]
    pub size_start: f32,
    #[serde(default = "default_size_end")]
    pub size_end: f32,
    #[serde(default)]
    pub size_var: f32,
    #[serde(default)]
    pub spin_deg: f32,
    #[serde(default)]
    pub spin_var: f32,
    #[serde(default)]
    pub align_to_velocity: bool,
    #[serde(default = "default_color_start")]
    pub color_start: Color,
    #[serde(default = "default_color_mid")]
    pub color_mid: Color,
    #[serde(default = "default_color_end")]
    pub color_end: Color,
    #[serde(default = "default_fade_in")]
    pub fade_in: f32,
    #[serde(default = "default_fade_out")]
    pub fade_out: f32,
}

impl Default for ParticleAttachment {
    fn default() -> Self {
        Self::from_preset("particles", ParticlePreset::Sparks)
    }
}

impl ParticleAttachment {
    // 根据风格预设生成平衡好看的初始发射器配置
    pub fn from_preset(name: impl Into<String>, preset: ParticlePreset) -> Self {
        let name = name.into();
        match preset {
            ParticlePreset::Sparks => Self {
                name,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                shape: ParticleEmitterShape::Circle { radius: 8.0 },
                soft_shape: ParticleSoftShape::SoftGlow,
                texture_id: 0,
                uv: default_unit_uv(),
                sequence: None,
                world_space: true,
                prewarm: true,
                seed: 1337,
                max_particles: 180,
                emit_rate: 38.0,
                emit_over_distance: 0.0,
                burst_count: 0,
                lifetime: 0.95,
                lifetime_var: 0.35,
                speed: 135.0,
                speed_var: 0.4,
                angle_deg: 90.0,
                spread_deg: 72.0,
                gravity_x: 0.0,
                gravity_y: -140.0,
                drag: 0.6,
                noise_strength: 0.0,
                noise_frequency: 1.8,
                size_start: 11.0,
                size_end: 2.0,
                size_var: 0.35,
                spin_deg: 0.0,
                spin_var: 0.0,
                align_to_velocity: false,
                color_start: Color::new(1.0, 0.96, 0.72, 1.0),
                color_mid: Color::new(1.0, 0.52, 0.16, 0.95),
                color_end: Color::new(0.82, 0.14, 0.06, 0.0),
                fade_in: 0.06,
                fade_out: 0.4,
            },
            ParticlePreset::GlowDust => Self {
                name,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                shape: ParticleEmitterShape::Circle { radius: 52.0 },
                soft_shape: ParticleSoftShape::Sparkle,
                texture_id: 0,
                uv: default_unit_uv(),
                sequence: None,
                world_space: false,
                prewarm: true,
                seed: 2026,
                max_particles: 120,
                emit_rate: 18.0,
                emit_over_distance: 0.0,
                burst_count: 0,
                lifetime: 2.2,
                lifetime_var: 0.35,
                speed: 22.0,
                speed_var: 0.45,
                angle_deg: 90.0,
                spread_deg: 180.0,
                gravity_x: 0.0,
                gravity_y: 12.0,
                drag: 0.35,
                noise_strength: 28.0,
                noise_frequency: 1.2,
                size_start: 14.0,
                size_end: 5.0,
                size_var: 0.45,
                spin_deg: 36.0,
                spin_var: 0.5,
                align_to_velocity: false,
                color_start: Color::new(0.68, 0.95, 1.0, 0.95),
                color_mid: Color::new(0.42, 0.82, 1.0, 0.85),
                color_end: Color::new(0.55, 0.65, 1.0, 0.0),
                fade_in: 0.25,
                fade_out: 0.4,
            },
            ParticlePreset::Smoke => Self {
                name,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                shape: ParticleEmitterShape::Circle { radius: 14.0 },
                soft_shape: ParticleSoftShape::SoftGlow,
                texture_id: 0,
                uv: default_unit_uv(),
                sequence: None,
                world_space: true,
                prewarm: true,
                seed: 4096,
                max_particles: 120,
                emit_rate: 16.0,
                emit_over_distance: 0.0,
                burst_count: 0,
                lifetime: 1.9,
                lifetime_var: 0.25,
                speed: 44.0,
                speed_var: 0.25,
                angle_deg: 90.0,
                spread_deg: 36.0,
                gravity_x: 10.0,
                gravity_y: 26.0,
                drag: 0.45,
                noise_strength: 38.0,
                noise_frequency: 1.1,
                size_start: 20.0,
                size_end: 62.0,
                size_var: 0.25,
                spin_deg: 24.0,
                spin_var: 0.6,
                align_to_velocity: false,
                color_start: Color::new(0.76, 0.8, 0.86, 0.42),
                color_mid: Color::new(0.58, 0.62, 0.68, 0.32),
                color_end: Color::new(0.42, 0.45, 0.5, 0.0),
                fade_in: 0.18,
                fade_out: 0.5,
            },
            ParticlePreset::Petals => Self {
                name,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                shape: ParticleEmitterShape::Line { half_length: 90.0 },
                soft_shape: ParticleSoftShape::Quad,
                texture_id: 0,
                uv: default_unit_uv(),
                sequence: None,
                world_space: false,
                prewarm: true,
                seed: 7777,
                max_particles: 100,
                emit_rate: 12.0,
                emit_over_distance: 0.0,
                burst_count: 0,
                lifetime: 2.8,
                lifetime_var: 0.3,
                speed: 38.0,
                speed_var: 0.35,
                angle_deg: -72.0,
                spread_deg: 46.0,
                gravity_x: 18.0,
                gravity_y: -26.0,
                drag: 0.5,
                noise_strength: 65.0,
                noise_frequency: 1.6,
                size_start: 11.0,
                size_end: 8.5,
                size_var: 0.35,
                spin_deg: 96.0,
                spin_var: 0.6,
                align_to_velocity: false,
                color_start: Color::new(1.0, 0.78, 0.88, 0.95),
                color_mid: Color::new(0.98, 0.64, 0.78, 0.9),
                color_end: Color::new(0.96, 0.72, 0.84, 0.0),
                fade_in: 0.15,
                fade_out: 0.3,
            },
            ParticlePreset::BurstRing => Self {
                name,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                shape: ParticleEmitterShape::Ring { radius: 10.0 },
                soft_shape: ParticleSoftShape::Ring,
                texture_id: 0,
                uv: default_unit_uv(),
                sequence: None,
                world_space: false,
                prewarm: false,
                seed: 8888,
                max_particles: 120,
                emit_rate: 6.0,
                emit_over_distance: 0.0,
                burst_count: 28,
                lifetime: 0.75,
                lifetime_var: 0.2,
                speed: 170.0,
                speed_var: 0.28,
                angle_deg: 0.0,
                spread_deg: 360.0,
                gravity_x: 0.0,
                gravity_y: 0.0,
                drag: 2.4,
                noise_strength: 0.0,
                noise_frequency: 1.8,
                size_start: 16.0,
                size_end: 4.0,
                size_var: 0.25,
                spin_deg: 0.0,
                spin_var: 0.0,
                align_to_velocity: true,
                color_start: Color::new(1.0, 0.95, 0.72, 1.0),
                color_mid: Color::new(0.45, 0.9, 1.0, 0.9),
                color_end: Color::new(0.28, 0.56, 1.0, 0.0),
                fade_in: 0.04,
                fade_out: 0.45,
            },
            ParticlePreset::MagicTrail => Self {
                name,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                shape: ParticleEmitterShape::Circle { radius: 6.0 },
                soft_shape: ParticleSoftShape::SoftGlow,
                texture_id: 0,
                uv: default_unit_uv(),
                sequence: None,
                world_space: true,
                prewarm: true,
                seed: 9527,
                max_particles: 240,
                emit_rate: 18.0,
                emit_over_distance: 0.16,
                burst_count: 0,
                lifetime: 0.65,
                lifetime_var: 0.2,
                speed: 18.0,
                speed_var: 0.4,
                angle_deg: 0.0,
                spread_deg: 360.0,
                gravity_x: 0.0,
                gravity_y: 8.0,
                drag: 1.4,
                noise_strength: 16.0,
                noise_frequency: 2.0,
                size_start: 18.0,
                size_end: 2.0,
                size_var: 0.2,
                spin_deg: 45.0,
                spin_var: 0.4,
                align_to_velocity: false,
                color_start: Color::new(0.86, 0.72, 1.0, 0.95),
                color_mid: Color::new(0.48, 0.84, 1.0, 0.8),
                color_end: Color::new(0.24, 0.52, 1.0, 0.0),
                fade_in: 0.05,
                fade_out: 0.55,
            },
        }
    }

    // 计算发射器在骨骼世界矩阵上的局部变换矩阵
    pub fn emitter_world(&self, bone_world: Affine2D) -> Affine2D {
        let rad = self.rotation.to_radians();
        let (s, c) = rad.sin_cos();
        let local = Affine2D {
            a: c,
            b: -s,
            c: s,
            d: c,
            tx: self.x,
            ty: self.y,
        };
        bone_world.mul(local)
    }
}

// 单颗世界空间模拟粒子状态（预分配复用池，热循环零堆分配）
#[derive(Debug, Clone, Copy, Default)]
pub struct WorldParticle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub age: f32,
    pub max_life: f32,
    pub size_start: f32,
    pub size_end: f32,
    pub rot_rad: f32,
    pub spin_rad: f32,
    pub seed: u32,
}

//单插槽的世界粒子池和运行时触发的局部粒子。
#[derive(Debug, Clone, Default)]
pub struct ParticleSlotSim {
    pub particles: Vec<WorldParticle>,
    //局部粒子只需要种子、年龄与寿命，渲染时跟随当前骨骼。
    local_bursts: Vec<(u32, f32, f32)>,
    pub emit_accum: f32,
    pub dist_accum: f32,
    pub last_emitter_pos: Vec2,
    pub has_last_pos: bool,
    pub next_id: u32,
    pub last_time: f32,
    pub initialized: bool,
    pub last_seed: u32,
}

impl ParticleSlotSim {
    // 复位粒子池并清空残余状态
    pub fn clear(&mut self) {
        self.particles.clear();
        self.local_bursts.clear();
        self.last_time = 0.0;
        self.emit_accum = 0.0;
        self.dist_accum = 0.0;
        self.has_last_pos = false;
        self.next_id = 0;
        self.initialized = false;
    }

    //外部触发的局部爆发随实际步长老化，渲染或刷新姿态不消耗时间。
    pub(crate) fn advance_local_bursts(&mut self, emitter: &ParticleAttachment, dt: f32) {
        if self.initialized || self.last_seed != emitter.seed {
            self.clear();
            self.last_seed = emitter.seed;
        }
        if dt > 0.0 {
            self.local_bursts.retain_mut(|(_, age, life)| {
                *age += dt;
                *age < *life
            });
        }
    }

    //与普通发射共享粒子上限。
    pub(crate) fn burst_local(&mut self, emitter: &ParticleAttachment, count: u32) {
        self.advance_local_bursts(emitter, 0.0);
        let cap = emitter.max_particles.clamp(1, MAX_PARTICLES_LIMIT) as usize;
        for _ in 0..(count as usize).min(cap.saturating_sub(self.local_bursts.len())) {
            let seed = hash_u32(emitter.seed ^ self.next_id ^ 0x6A09_E667);
            self.next_id = self.next_id.wrapping_add(1);
            self.local_bursts.push((seed, 0.0, sample_spawn(emitter, seed).life));
        }
    }

    // 以固定上限子步推进世界空间粒子，保证播放、倒拖、循环爆发与离线导出均稳定可控
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        emitter: &ParticleAttachment,
        emitter_world: Affine2D,
        time: f32,
        dt: f32,
        rate_scale: f32,
        burst_trigger: u32,
        loop_wrapped: bool,
        visible: bool,
    ) {
        if !time.is_finite() || !dt.is_finite() {
            return;
        }
        let cap = emitter.max_particles.clamp(1, MAX_PARTICLES_LIMIT) as usize;
        let cur_pos = Vec2::new(emitter_world.tx, emitter_world.ty);
        if !self.initialized || self.last_seed != emitter.seed || dt < -1e-4 || dt > 0.35 {
            self.particles.clear();
            self.emit_accum = 0.0;
            self.dist_accum = 0.0;
            self.last_emitter_pos = cur_pos;
            self.has_last_pos = true;
            self.next_id = 0;
            self.last_seed = emitter.seed;
            self.initialized = true;
            if visible && emitter.prewarm {
                let warm_total = (emitter.lifetime.clamp(0.05, MAX_SAFE_LIFETIME)
                    * (1.0 + emitter.lifetime_var.clamp(0.0, 0.95)))
                    .clamp(0.1, 2.5);
                let step_dt = 1.0 / 60.0;
                let steps = (warm_total / step_dt).ceil() as usize;
                for _ in 0..steps {
                    self.advance_substep(emitter, emitter_world, step_dt, rate_scale, cap);
                }
            }
            if visible && emitter.burst_count > 0 && time <= 0.05 {
                let n = emitter.burst_count.min(cap as u32);
                for _ in 0..n {
                    self.spawn_one(emitter, emitter_world, cap);
                }
            }
        } else if visible && loop_wrapped && emitter.burst_count > 0 {
            let n = emitter.burst_count.min(cap as u32);
            for _ in 0..n {
                self.spawn_one(emitter, emitter_world, cap);
            }
        }

        // 按发射器世界位移距离沿轨迹线段插值发射，高速挥剑拖尾不产生断层
        let dist_rate = emitter.emit_over_distance.clamp(0.0, MAX_SAFE_EMIT_OVER_DIST)
            * rate_scale.clamp(0.0, 10.0);
        if visible && dt > 1e-5 && dist_rate > 1e-4 && self.has_last_pos && !loop_wrapped {
            let dx = cur_pos.x - self.last_emitter_pos.x;
            let dy = cur_pos.y - self.last_emitter_pos.y;
            let moved = dx.hypot(dy);
            if moved > 1e-3 && moved <= 800.0 {
                self.dist_accum += moved * dist_rate;
                let count = (self.dist_accum.floor() as usize).min(cap);
                self.dist_accum -= count as f32;
                for k in 0..count {
                    let frac = (k as f32 + 0.5) / count as f32;
                    let mut interp_ew = emitter_world;
                    interp_ew.tx = self.last_emitter_pos.x + dx * frac;
                    interp_ew.ty = self.last_emitter_pos.y + dy * frac;
                    self.spawn_one(emitter, interp_ew, cap);
                }
            }
        }
        self.last_emitter_pos = cur_pos;
        self.has_last_pos = true;

        if visible && burst_trigger > 0 {
            let n = burst_trigger.min(cap as u32);
            for _ in 0..n {
                self.spawn_one(emitter, emitter_world, cap);
            }
        }

        let mut rem = dt.clamp(0.0, 0.25);
        while rem > 1e-5 {
            let sub = rem.min(1.0 / 60.0);
            self.advance_substep(
                emitter,
                emitter_world,
                sub,
                if visible { rate_scale } else { 0.0 },
                cap,
            );
            rem -= sub;
        }
        self.last_time = time;
    }

    fn advance_substep(
        &mut self,
        emitter: &ParticleAttachment,
        emitter_world: Affine2D,
        dt: f32,
        rate_scale: f32,
        cap: usize,
    ) {
        let drag = emitter.drag.max(0.0);
        let damp = (-drag * dt).exp();
        let gx = emitter.gravity_x;
        let gy = emitter.gravity_y;
        let noise_str = emitter.noise_strength.clamp(0.0, MAX_SAFE_NOISE_STRENGTH);
        let noise_w = emitter.noise_frequency.clamp(0.1, 12.0) * TAU;
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.age += dt;
            if p.age >= p.max_life {
                self.particles.swap_remove(i);
                continue;
            }
            let (mut ax, mut ay) = (gx, gy);
            if noise_str > 1e-3 {
                let ph_x = rand01(p.seed, 10) * TAU;
                let ph_y = rand01(p.seed, 11) * TAU;
                ax += (p.age * noise_w + ph_x).sin() * noise_str;
                ay += (p.age * noise_w * 0.83 + ph_y).cos() * noise_str;
            }
            p.vel.x = (p.vel.x + ax * dt) * damp;
            p.vel.y = (p.vel.y + ay * dt) * damp;
            p.pos.x += p.vel.x * dt;
            p.pos.y += p.vel.y * dt;
            p.rot_rad += p.spin_rad * dt;
            i += 1;
        }

        let rate = (emitter.emit_rate.clamp(0.0, MAX_SAFE_EMIT_RATE) * rate_scale.clamp(0.0, 10.0)).max(0.0);
        if rate > 1e-4 {
            self.emit_accum += rate * dt;
            let count = (self.emit_accum.floor() as usize).min(cap);
            self.emit_accum -= count as f32;
            for _ in 0..count {
                self.spawn_one(emitter, emitter_world, cap);
            }
        }
    }

    fn spawn_one(&mut self, emitter: &ParticleAttachment, emitter_world: Affine2D, cap: usize) {
        let pid = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let h = hash_u32(emitter.seed ^ pid.wrapping_mul(0x9E37_79B9));
        let sample = sample_spawn(emitter, h);
        let world_pos = emitter_world.transform_point(sample.local_pos);
        // 用线性部分把局部速度映射到世界空间，保留发射骨骼的旋转与缩放方向
        let world_vel = Vec2::new(
            emitter_world.a * sample.local_vel.x + emitter_world.b * sample.local_vel.y,
            emitter_world.c * sample.local_vel.x + emitter_world.d * sample.local_vel.y,
        );
        let scale_mag = emitter_world.a.hypot(emitter_world.c).max(0.05);
        let wp = WorldParticle {
            pos: world_pos,
            vel: world_vel,
            age: 0.0,
            max_life: sample.life,
            size_start: sample.size_start * scale_mag,
            size_end: sample.size_end * scale_mag,
            rot_rad: sample.rot0 + emitter_world.c.atan2(emitter_world.a),
            spin_rad: sample.spin_rad,
            seed: h,
        };
        if self.particles.len() < cap {
            self.particles.push(wp);
        } else {
            let slot = (pid as usize) % cap;
            self.particles[slot] = wp;
        }
    }
}

struct SpawnSample {
    local_pos: Vec2,
    local_vel: Vec2,
    life: f32,
    size_start: f32,
    size_end: f32,
    rot0: f32,
    spin_rad: f32,
}

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

#[inline]
fn rand01(seed: u32, channel: u32) -> f32 {
    let h = hash_u32(seed.wrapping_add(channel.wrapping_mul(0x9E37_79B1)));
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
fn rand_signed(seed: u32, channel: u32) -> f32 {
    rand01(seed, channel) * 2.0 - 1.0
}

fn sample_spawn(emitter: &ParticleAttachment, seed: u32) -> SpawnSample {
    let local_pos = match emitter.shape {
        ParticleEmitterShape::Point => Vec2::ZERO,
        ParticleEmitterShape::Circle { radius } => {
            let a = rand01(seed, 1) * TAU;
            let r = radius.max(0.0) * rand01(seed, 2).sqrt();
            Vec2::new(a.cos() * r, a.sin() * r)
        }
        ParticleEmitterShape::Ring { radius } => {
            let a = rand01(seed, 1) * TAU;
            let r = radius.max(0.0);
            Vec2::new(a.cos() * r, a.sin() * r)
        }
        ParticleEmitterShape::Line { half_length } => {
            Vec2::new(rand_signed(seed, 1) * half_length.max(0.0), 0.0)
        }
        ParticleEmitterShape::Box {
            half_width,
            half_height,
        } => Vec2::new(
            rand_signed(seed, 1) * half_width.max(0.0),
            rand_signed(seed, 2) * half_height.max(0.0),
        ),
    };

    let l_var = emitter.lifetime_var.clamp(0.0, 0.95);
    let life = (emitter.lifetime.clamp(0.05, MAX_SAFE_LIFETIME) * (1.0 + rand_signed(seed, 3) * l_var)).max(0.05);

    let s_var = emitter.speed_var.clamp(0.0, 0.95);
    let spd = (emitter.speed * (1.0 + rand_signed(seed, 4) * s_var)).max(0.0);
    let ang = (emitter.angle_deg + rand_signed(seed, 5) * emitter.spread_deg * 0.5).to_radians();
    let local_vel = Vec2::new(ang.cos() * spd, ang.sin() * spd);

    let sz_var = emitter.size_var.clamp(0.0, 0.95);
    let sz_mul = (1.0 + rand_signed(seed, 6) * sz_var).max(0.05);
    let size_start = emitter.size_start.max(0.5) * sz_mul;
    let size_end = emitter.size_end.max(0.0) * sz_mul;

    let rot0 = if emitter.align_to_velocity {
        ang
    } else {
        rand01(seed, 7) * TAU
    };
    let sp_var = emitter.spin_var.clamp(0.0, 1.0);
    let spin_rad = (emitter.spin_deg * (1.0 + rand_signed(seed, 8) * sp_var)).to_radians();

    SpawnSample {
        local_pos,
        local_vel,
        life,
        size_start,
        size_end,
        rot0,
        spin_rad,
    }
}

// 线性阻尼 + 常重力的闭式运动学解析解（任意时刻精确求值，无需历史积分）
#[inline]
fn eval_kinematics(p0: Vec2, v0: Vec2, g: Vec2, drag: f32, age: f32) -> (Vec2, Vec2) {
    if drag <= 1e-4 {
        let pos = Vec2::new(
            p0.x + v0.x * age + 0.5 * g.x * age * age,
            p0.y + v0.y * age + 0.5 * g.y * age * age,
        );
        let vel = Vec2::new(v0.x + g.x * age, v0.y + g.y * age);
        (pos, vel)
    } else {
        let e = (-drag * age).exp();
        let inv_d = 1.0 / drag;
        let vt_x = g.x * inv_d;
        let vt_y = g.y * inv_d;
        let k = (1.0 - e) * inv_d;
        let pos = Vec2::new(
            p0.x + (v0.x - vt_x) * k + vt_x * age,
            p0.y + (v0.y - vt_y) * k + vt_y * age,
        );
        let vel = Vec2::new(v0.x * e + vt_x * (1.0 - e), v0.y * e + vt_y * (1.0 - e));
        (pos, vel)
    }
}

// 按归一化生命期 t ∈ [0, 1] 插值三段色彩与淡入/淡出透明度
#[inline]
pub fn eval_particle_color(emitter: &ParticleAttachment, life_t: f32, slot_color: Color) -> Color {
    let t = life_t.clamp(0.0, 1.0);
    let base = if t < 0.5 {
        let k = t * 2.0;
        Color::new(
            emitter.color_start.r + (emitter.color_mid.r - emitter.color_start.r) * k,
            emitter.color_start.g + (emitter.color_mid.g - emitter.color_start.g) * k,
            emitter.color_start.b + (emitter.color_mid.b - emitter.color_start.b) * k,
            emitter.color_start.a + (emitter.color_mid.a - emitter.color_start.a) * k,
        )
    } else {
        let k = (t - 0.5) * 2.0;
        Color::new(
            emitter.color_mid.r + (emitter.color_end.r - emitter.color_mid.r) * k,
            emitter.color_mid.g + (emitter.color_end.g - emitter.color_mid.g) * k,
            emitter.color_mid.b + (emitter.color_end.b - emitter.color_mid.b) * k,
            emitter.color_mid.a + (emitter.color_end.a - emitter.color_mid.a) * k,
        )
    };
    let fi = emitter.fade_in.clamp(0.0, 0.49);
    let fo = emitter.fade_out.clamp(0.0, 0.49);
    let fade_a = if fi > 1e-4 && t < fi {
        t / fi
    } else if fo > 1e-4 && t > 1.0 - fo {
        (1.0 - t) / fo
    } else {
        1.0
    };
    Color::new(
        (base.r * slot_color.r).clamp(0.0, 1.0),
        (base.g * slot_color.g).clamp(0.0, 1.0),
        (base.b * slot_color.b).clamp(0.0, 1.0),
        (base.a * fade_a * slot_color.a).clamp(0.0, 1.0),
    )
}

// 计算粒子在当前生命期对应的 UV 子区域（支持图集 UV 偏移与序列帧翻页）
#[inline]
fn particle_uv_rect(base_uv: [f32; 4], seq: Option<&SequenceConfig>, life_t: f32) -> (f32, f32, f32, f32) {
    let [bu0, bv0, bu1, bv1] = base_uv;
    let Some(s) = seq else {
        return (bu0, bv0, bu1, bv1);
    };
    let cols = s.cols.max(1);
    let rows = s.rows.max(1);
    let total = (if s.frame_count > 0 { s.frame_count } else { cols * rows }).max(1);
    let idx = ((life_t.clamp(0.0, 0.9999) * total as f32).floor() as u32).min(total - 1);
    let c = idx % cols;
    let r = idx / cols;
    let du = bu1 - bu0;
    let dv = bv1 - bv0;
    let u0 = bu0 + (c as f32 / cols as f32) * du;
    let u1 = bu0 + ((c + 1) as f32 / cols as f32) * du;
    let v0 = bv0 + (r as f32 / rows as f32) * dv;
    let v1 = bv0 + ((r + 1) as f32 / rows as f32) * dv;
    (u0, v0, u1, v1)
}

// 渲染单颗粒子几何（有贴图输出 4 顶点四边形；无贴图输出程序化柔光圆/方片/星芒/光环）
#[allow(clippy::too_many_arguments)]
fn emit_single_particle(
    center: Vec2,
    size: f32,
    rot_rad: f32,
    col: Color,
    has_texture: bool,
    soft_shape: ParticleSoftShape,
    uv: (f32, f32, f32, f32),
    out_verts: &mut Vec<RenderVertex>,
    out_indices: &mut Vec<u32>,
) {
    if size <= 0.1 || col.a <= 1e-3 {
        return;
    }
    let half = size * 0.5;
    let (sn, cs) = rot_rad.sin_cos();
    let rot_pt = |lx: f32, ly: f32| -> (f32, f32) {
        (center.x + lx * cs - ly * sn, center.y + lx * sn + ly * cs)
    };
    let base = out_verts.len() as u32;

    if has_texture || soft_shape == ParticleSoftShape::Quad {
        let (u0, v0, u1, v1) = uv;
        let corners = [
            (-half, -half, u0, v1),
            (half, -half, u1, v1),
            (half, half, u1, v0),
            (-half, half, u0, v0),
        ];
        for (lx, ly, u, v) in corners {
            let (wx, wy) = rot_pt(lx, ly);
            out_verts.push(RenderVertex {
                x: wx,
                y: wy,
                u,
                v,
                r: col.r,
                g: col.g,
                b: col.b,
                a: col.a,
            });
        }
        out_indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        return;
    }

    match soft_shape {
        ParticleSoftShape::SoftGlow => {
            // 10 边柔光径向扇形：预计算单位圆表，零三角函数开销
            out_verts.push(RenderVertex {
                x: center.x,
                y: center.y,
                u: 0.5,
                v: 0.5,
                r: col.r,
                g: col.g,
                b: col.b,
                a: col.a,
            });
            for &(ca, sa) in &GLOW_UNIT {
                out_verts.push(RenderVertex {
                    x: center.x + ca * half,
                    y: center.y + sa * half,
                    u: 0.5,
                    v: 0.5,
                    r: col.r,
                    g: col.g,
                    b: col.b,
                    a: 0.0,
                });
            }
            for i in 0..GLOW_UNIT.len() {
                let next = (i + 1) % GLOW_UNIT.len();
                out_indices.extend_from_slice(&[base, base + 1 + i as u32, base + 1 + next as u32]);
            }
        }
        ParticleSoftShape::Sparkle => {
            // 8 顶点四角星芒：复用单次 sin_cos 旋转预计算星形表
            out_verts.push(RenderVertex {
                x: center.x,
                y: center.y,
                u: 0.5,
                v: 0.5,
                r: col.r,
                g: col.g,
                b: col.b,
                a: col.a,
            });
            for &(ux, uy, is_tip) in &SPARKLE_UNIT {
                let (wx, wy) = rot_pt(ux * half, uy * half);
                out_verts.push(RenderVertex {
                    x: wx,
                    y: wy,
                    u: 0.5,
                    v: 0.5,
                    r: col.r,
                    g: col.g,
                    b: col.b,
                    a: if is_tip { 0.0 } else { col.a * 0.42 },
                });
            }
            for i in 0..SPARKLE_UNIT.len() {
                let next = (i + 1) % SPARKLE_UNIT.len();
                out_indices.extend_from_slice(&[base, base + 1 + i as u32, base + 1 + next as u32]);
            }
        }
        ParticleSoftShape::Ring => {
            // 12 段发光空心圆环：预计算单位圆表，零三角函数开销
            let inner = half * 0.56;
            for &(ca, sa) in &RING_UNIT {
                out_verts.push(RenderVertex {
                    x: center.x + ca * inner,
                    y: center.y + sa * inner,
                    u: 0.5,
                    v: 0.5,
                    r: col.r,
                    g: col.g,
                    b: col.b,
                    a: col.a * 0.25,
                });
                out_verts.push(RenderVertex {
                    x: center.x + ca * half,
                    y: center.y + sa * half,
                    u: 0.5,
                    v: 0.5,
                    r: col.r,
                    g: col.g,
                    b: col.b,
                    a: col.a,
                });
            }
            for i in 0..RING_UNIT.len() {
                let next = (i + 1) % RING_UNIT.len();
                let i0 = base + (i * 2) as u32;
                let o0 = i0 + 1;
                let i1 = base + (next * 2) as u32;
                let o1 = i1 + 1;
                out_indices.extend_from_slice(&[i0, o0, o1, i0, o1, i1]);
            }
        }
        ParticleSoftShape::Quad => unreachable!(),
    }
}

// 为粒子附件生成当前帧的所有渲染顶点与索引，并返回本帧活跃粒子数量
#[allow(clippy::too_many_arguments)]
pub fn emit_particle_geometry(
    emitter: &ParticleAttachment,
    bone_world: Affine2D,
    slot_color: Color,
    time: f32,
    anim_duration: f32,
    rate_scale: f32,
    rate_track: Option<&[KeyframeF32]>,
    burst_track: Option<&[KeyframeF32]>,
    world_sim: Option<&ParticleSlotSim>,
    out_verts: &mut Vec<RenderVertex>,
    out_indices: &mut Vec<u32>,
) -> usize {
    if !time.is_finite() {
        return 0;
    }
    let has_tex = emitter.texture_id > 0;
    let (v_per_p, i_per_p) = if has_tex || emitter.soft_shape == ParticleSoftShape::Quad {
        (4usize, 6usize)
    } else {
        match emitter.soft_shape {
            ParticleSoftShape::SoftGlow => (11, 30),
            ParticleSoftShape::Sparkle => (9, 24),
            ParticleSoftShape::Ring => (24, 72),
            ParticleSoftShape::Quad => (4, 6),
        }
    };
    if emitter.world_space
        && let Some(sim) = world_sim
    {
        out_verts.reserve(sim.particles.len() * v_per_p);
        out_indices.reserve(sim.particles.len() * i_per_p);
        for p in &sim.particles {
            let life_t = (p.age / p.max_life).clamp(0.0, 1.0);
            let size = p.size_start + (p.size_end - p.size_start) * life_t;
            let rot = if emitter.align_to_velocity && (p.vel.x.abs() + p.vel.y.abs()) > 1e-3 {
                p.vel.y.atan2(p.vel.x)
            } else {
                p.rot_rad
            };
            let col = eval_particle_color(emitter, life_t, slot_color);
            let uv = particle_uv_rect(emitter.uv, emitter.sequence.as_ref(), life_t);
            emit_single_particle(
                p.pos,
                size,
                rot,
                col,
                has_tex,
                emitter.soft_shape,
                uv,
                out_verts,
                out_indices,
            );
        }
        return sim.particles.len();
    }

    // 本地空间：纯解析闭式求值，拖拽时间轴、倒放与循环预热均 100% 确定且零历史状态
    let ew = emitter.emitter_world(bone_world);
    let scale_mag = ew.a.hypot(ew.c).max(0.05);
    let ew_rot = ew.c.atan2(ew.a);
    let max_cap = emitter.max_particles.clamp(1, MAX_PARTICLES_LIMIT) as usize;
    let max_life = (emitter.lifetime.clamp(0.05, MAX_SAFE_LIFETIME)
        * (1.0 + emitter.lifetime_var.clamp(0.0, 0.95)))
        .max(0.05);
    let g = Vec2::new(emitter.gravity_x, emitter.gravity_y);
    let drag = emitter.drag.max(0.0);
    let noise_str = emitter.noise_strength.clamp(0.0, MAX_SAFE_NOISE_STRENGTH);
    let noise_w = emitter.noise_frequency.clamp(0.1, 12.0) * TAU;
    let mut emitted = 0usize;

    let mut emit_analytical = |seed: u32, age: f32| {
        if emitted >= max_cap || age < 0.0 {
            return;
        }
        let s = sample_spawn(emitter, seed);
        if age >= s.life {
            return;
        }
        let life_t = (age / s.life).clamp(0.0, 1.0);
        let (mut lpos, lvel) = eval_kinematics(s.local_pos, s.local_vel, g, drag, age);
        if noise_str > 1e-3 {
            let amp = noise_str * life_t.sqrt() * 0.25;
            let ph_x = rand01(seed, 10) * TAU;
            let ph_y = rand01(seed, 11) * TAU;
            lpos.x += (age * noise_w + ph_x).sin() * amp;
            lpos.y += (age * noise_w * 0.83 + ph_y).cos() * amp;
        }
        let wpos = ew.transform_point(lpos);
        let size = (s.size_start + (s.size_end - s.size_start) * life_t) * scale_mag;
        let rot = if emitter.align_to_velocity && (lvel.x.abs() + lvel.y.abs()) > 1e-3 {
            lvel.y.atan2(lvel.x) + ew_rot
        } else {
            s.rot0 + s.spin_rad * age + ew_rot
        };
        let col = eval_particle_color(emitter, life_t, slot_color);
        let uv = particle_uv_rect(emitter.uv, emitter.sequence.as_ref(), life_t);
        emit_single_particle(
            wpos,
            size,
            rot,
            col,
            has_tex,
            emitter.soft_shape,
            uv,
            out_verts,
            out_indices,
        );
        emitted += 1;
    };

    if let Some(sim) = world_sim {
        for &(seed, age, _) in &sim.local_bursts { emit_analytical(seed, age); }
    }

    // 1. 持续发射流（开启预热且动画有明确时长时按循环周期整数对齐，保证首尾无缝衔接）
    let base_rate = emitter.emit_rate.clamp(0.0, MAX_SAFE_EMIT_RATE);
    let has_rate_track = rate_track.is_some_and(|ks| !ks.is_empty());
    if base_rate > 1e-4 {
        if emitter.prewarm && anim_duration > 1e-3 {
            let per_loop = (base_rate * anim_duration).round().clamp(1.0, max_cap as f32) as u32;
            let step = anim_duration / per_loop as f32;
            let wraps = ((max_life / anim_duration).ceil() as u32).clamp(1, 4);
            for k in 0..per_loop {
                let t_base = (k as f32 + 0.5) * step;
                let base_age = (time - t_base).rem_euclid(anim_duration);
                let birth_rate = rate_track
                    .filter(|ks| !ks.is_empty())
                    .and_then(|ks| sample_f32(ks, t_base))
                    .unwrap_or(rate_scale)
                    .max(0.0);
                if birth_rate <= 0.01 {
                    continue;
                }
                for w in 0..wraps {
                    let age = base_age + w as f32 * anim_duration;
                    if age <= max_life {
                        let seed = hash_u32(
                            emitter.seed
                                ^ k.wrapping_mul(0x9E37_79B9)
                                ^ w.wrapping_mul(0x517C_C1B7),
                        );
                        if birth_rate < 1.0 && rand01(seed, 9) >= birth_rate {
                            continue;
                        }
                        emit_analytical(seed, age);
                    }
                }
            }
        } else {
            // 有发射倍率轨道时按基础速率采样出生点再按出生时刻过滤，保证停发后已飞出粒子自然走完寿命
            let sample_rate = if has_rate_track {
                base_rate
            } else {
                (base_rate * rate_scale.clamp(0.0, 10.0)).clamp(0.0, MAX_SAFE_EMIT_RATE)
            };
            if sample_rate > 1e-4 {
                let step = 1.0 / sample_rate;
                let clamped_t = time.clamp(0.0, 1_000_000.0);
                let start_t = if emitter.prewarm {
                    clamped_t - max_life
                } else {
                    (clamped_t - max_life).max(0.0)
                };
                //时间上限乘每秒最大发射数为 20 亿，含预热的发射序号可用有符号 32 位表示。
                let first_i = (start_t / step).floor() as i32;
                let last_i = (clamped_t / step).floor() as i32;
                let span_start = first_i.max(last_i.saturating_sub(max_cap as i32));
                for idx in span_start..=last_i {
                    let t_birth = idx as f32 * step;
                    let seed = hash_u32(emitter.seed ^ (idx as u32).wrapping_mul(0x9E37_79B9));
                    if let Some(ks) = rate_track
                        && !ks.is_empty()
                    {
                        if t_birth < 0.0 {
                            continue;
                        }
                        let birth_rate = sample_f32(ks, t_birth).unwrap_or(1.0).max(0.0);
                        if birth_rate <= 0.01 || (birth_rate < 1.0 && rand01(seed, 9) >= birth_rate) {
                            continue;
                        }
                    }
                    let age = clamped_t - t_birth;
                    emit_analytical(seed, age);
                }
            }
        }
    }

    // 2. 初始爆发（t = 0）
    if emitter.burst_count > 0 {
        let count = emitter.burst_count.min(max_cap as u32);
        let age = if emitter.prewarm && anim_duration > 1e-3 {
            time.rem_euclid(anim_duration)
        } else {
            time
        };
        if age >= 0.0 && age <= max_life {
            for k in 0..count {
                let seed = hash_u32(emitter.seed ^ 0xA5A5_1234 ^ k.wrapping_mul(0x7F4A_7C15));
                emit_analytical(seed, age);
            }
        }
    }

    // 3. 时间轴定点爆发关键帧
    if let Some(bursts) = burst_track {
        for (bi, kf) in bursts.iter().enumerate() {
            let count = (kf.value.round().max(0.0) as u32).min(max_cap as u32);
            if count == 0 {
                continue;
            }
            let age = if emitter.prewarm && anim_duration > 1e-3 {
                (time - kf.time).rem_euclid(anim_duration)
            } else {
                time - kf.time
            };
            if age < 0.0 || age > max_life {
                continue;
            }
            for k in 0..count {
                let seed = hash_u32(
                    emitter.seed
                        ^ 0x3C6E_F372
                        ^ (bi as u32).wrapping_mul(0x27D4_EB2D)
                        ^ k.wrapping_mul(0x1656_67B1),
                );
                emit_analytical(seed, age);
            }
        }
    }
    emitted
}

// 计算时间轴粒子发射器辅助预览几何所需的发射方向角（弧度）
pub fn emitter_cone_angles(emitter: &ParticleAttachment) -> (f32, f32) {
    let half = (emitter.spread_deg.clamp(0.0, 360.0) * 0.5).to_radians();
    let mid = emitter.angle_deg.to_radians();
    (mid - half, mid + half)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_analytical_particles_are_deterministic_and_loop_seamless() {
        let mut p = ParticleAttachment::from_preset("dust", ParticlePreset::GlowDust);
        p.world_space = false;
        p.prewarm = true;

        let mut v0 = Vec::new();
        let mut i0 = Vec::new();
        emit_particle_geometry(
            &p,
            Affine2D::IDENTITY,
            Color::WHITE,
            0.0,
            2.0,
            1.0,
            None,
            None,
            None,
            &mut v0,
            &mut i0,
        );

        let mut v_end = Vec::new();
        let mut i_end = Vec::new();
        emit_particle_geometry(
            &p,
            Affine2D::IDENTITY,
            Color::WHITE,
            2.0,
            2.0,
            1.0,
            None,
            None,
            None,
            &mut v_end,
            &mut i_end,
        );

        assert!(!v0.is_empty());
        assert_eq!(v0.len(), v_end.len());
        assert_eq!(i0, i_end);
        for (a, b) in v0.iter().zip(v_end.iter()) {
            assert!((a.x - b.x).abs() < 1e-3);
            assert!((a.y - b.y).abs() < 1e-3);
            assert!((a.a - b.a).abs() < 1e-3);
        }
    }

    #[test]
    fn world_space_particles_leave_trails_behind_moving_emitter() {
        let mut p = ParticleAttachment::from_preset("trail", ParticlePreset::MagicTrail);
        p.world_space = true;
        p.prewarm = false;
        p.emit_rate = 60.0;
        let mut sim = ParticleSlotSim::default();

        for step in 0..10 {
            let t = step as f32 / 60.0;
            let tf = Affine2D {
                tx: step as f32 * 20.0,
                ty: 0.0,
                ..Affine2D::IDENTITY
            };
            sim.step(&p, tf, t, 1.0 / 60.0, 1.0, 0, false, true);
        }
        assert!(sim.particles.len() >= 5);
        let min_x = sim.particles.iter().map(|pt| pt.pos.x).fold(f32::INFINITY, f32::min);
        let max_x = sim.particles.iter().map(|pt| pt.pos.x).fold(f32::NEG_INFINITY, f32::max);
        assert!(max_x - min_x > 40.0, "拖尾应横跨骨骼移动路径");
    }

    #[test]
    fn stopping_rate_track_keeps_existing_particles_alive_until_expiry() {
        let mut p = ParticleAttachment::from_preset("sparks", ParticlePreset::Sparks);
        p.world_space = false;
        p.prewarm = false;
        p.lifetime = 0.6;
        p.lifetime_var = 0.0;
        p.emit_rate = 20.0;
        let rate_keys = [
            KeyframeF32 { time: 0.0, value: 1.0, curve: crate::model::Curve::Step },
            KeyframeF32 { time: 0.4, value: 0.0, curve: crate::model::Curve::Step },
        ];
        // 在 0.55s 时，0.0..0.4s 期间发射的粒子应依然存活
        let mut v_mid = Vec::new();
        let mut i_mid = Vec::new();
        emit_particle_geometry(
            &p,
            Affine2D::IDENTITY,
            Color::WHITE,
            0.55,
            2.0,
            0.0,
            Some(&rate_keys),
            None,
            None,
            &mut v_mid,
            &mut i_mid,
        );
        assert!(!v_mid.is_empty(), "停发后已飞出粒子应继续走完寿命而非瞬间消失");

        // 在 1.2s 时，全部早期粒子均已超出 0.6s 寿命，画面清空
        let mut v_end = Vec::new();
        let mut i_end = Vec::new();
        emit_particle_geometry(
            &p,
            Affine2D::IDENTITY,
            Color::WHITE,
            1.2,
            2.0,
            0.0,
            Some(&rate_keys),
            None,
            None,
            &mut v_end,
            &mut i_end,
        );
        assert!(v_end.is_empty());
    }

    #[test]
    fn distance_emission_and_noise_work() {
        let mut p = ParticleAttachment::from_preset("dist", ParticlePreset::MagicTrail);
        p.world_space = true;
        p.prewarm = false;
        p.emit_rate = 0.0;
        p.emit_over_distance = 0.2;
        p.noise_strength = 45.0;
        let mut sim = ParticleSlotSim::default();

        // 静止时仅按距离发射应产生 0 颗粒子
        for step in 0..5 {
            sim.step(&p, Affine2D::IDENTITY, step as f32 / 60.0, 1.0 / 60.0, 1.0, 0, false, true);
        }
        assert_eq!(sim.particles.len(), 0);

        // 移动 100px 应按 0.2 颗/px 沿路径生成约 20 颗粒子
        let moved_tf = Affine2D { tx: 100.0, ty: 0.0, ..Affine2D::IDENTITY };
        sim.step(&p, moved_tf, 5.0 / 60.0, 1.0 / 60.0, 1.0, 0, false, true);
        assert!(sim.particles.len() >= 18, "按距离发射应生成连贯轨迹粒子");
    }
}
