// 教程步骤通关礼花粒子特效引擎（纯 GPU 矢量绘制、不阻挡鼠标交互、闲置零开销）

use eframe::egui::{self, Color32, Id, LayerId, Order, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy)]
enum ParticleShape {
    Ribbon,
    Circle,
    Diamond,
    Star,
}

#[derive(Debug, Clone, Copy)]
struct ConfettiParticle {
    pos: Pos2,
    vel: Vec2,
    angle: f32,
    spin: f32,
    size: f32,
    color: Color32,
    life: f32,
    max_life: f32,
    sway_phase: f32,
    sway_amp: f32,
    shape: ParticleShape,
}

// 轻量 60fps 礼花粒子系统
pub struct ConfettiSystem {
    particles: Vec<ConfettiParticle>,
    rng_state: u64,
}

impl Default for ConfettiSystem {
    fn default() -> Self {
        Self {
            particles: Vec::new(),
            rng_state: 0x5E21_C0FF_EE42_9A17,
        }
    }
}

const PALETTE: &[Color32] = &[
    Color32::from_rgb(255, 206, 72),  // 鎏金
    Color32::from_rgb(76, 224, 212),  // 丝青
    Color32::from_rgb(255, 112, 162), // 樱桃粉
    Color32::from_rgb(122, 178, 255), // 晴空蓝
    Color32::from_rgb(154, 242, 118), // 嫩芽绿
    Color32::from_rgb(255, 152, 86),  // 暖橘
    Color32::from_rgb(206, 146, 255), // 丁香紫
    Color32::from_rgb(255, 248, 224), // 星白
];

impl ConfettiSystem {
    fn next_u32(&mut self) -> u32 {
        // SplitMix64 伪随机步进（无需额外依赖）
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    fn rand_01(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }

    fn rand_range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand_01()
    }

    fn spawn_fan(&mut self, origin: Pos2, count: usize, dir_angle: f32, spread: f32, speed_scale: f32) {
        self.particles.reserve(count);
        for _ in 0..count {
            let a = dir_angle + self.rand_range(-spread, spread);
            let spd = self.rand_range(170.0, 560.0) * speed_scale;
            let shape = match self.next_u32() % 4 {
                0 => ParticleShape::Ribbon,
                1 => ParticleShape::Diamond,
                2 => ParticleShape::Star,
                _ => ParticleShape::Circle,
            };
            let color = PALETTE[(self.next_u32() as usize) % PALETTE.len()];
            let max_life = self.rand_range(1.25, 2.55);
            let dx = self.rand_range(-10.0, 10.0);
            let dy = self.rand_range(-6.0, 6.0);
            let angle = self.rand_range(0.0, TAU);
            let spin = self.rand_range(-11.0, 11.0);
            let size = self.rand_range(4.5, 9.5);
            let sway_phase = self.rand_range(0.0, TAU);
            let sway_amp = self.rand_range(26.0, 74.0);
            self.particles.push(ConfettiParticle {
                pos: origin + Vec2::new(dx, dy),
                vel: Vec2::new(a.cos() * spd, a.sin() * spd),
                angle,
                spin,
                size,
                color,
                life: 0.0,
                max_life,
                sway_phase,
                sway_amp,
                shape,
            });
        }
        // 避免连续快速跳步导致粒子无限堆积
        if self.particles.len() > 600 {
            let excess = self.particles.len() - 600;
            self.particles.drain(0..excess);
        }
    }

    // 单步完成时的喜庆礼花喷射
    pub fn burst(&mut self, origin: Pos2, count: usize) {
        self.spawn_fan(origin, count, -std::f32::consts::FRAC_PI_2, 1.35, 0.92);
    }

    // 整章通关时的左右双侧礼炮 + 顶部漫天彩带齐鸣
    pub fn burst_grand_celebration(&mut self, screen: Rect) {
        let left = Pos2::new(screen.left() + 64.0, screen.bottom() - 90.0);
        let right = Pos2::new(screen.right() - 64.0, screen.bottom() - 90.0);
        let top = Pos2::new(screen.center().x, screen.top() + 84.0);
        self.spawn_fan(left, 68, -1.02, 0.42, 1.38);
        self.spawn_fan(right, 68, -std::f32::consts::PI + 1.02, 0.42, 1.38);
        self.spawn_fan(top, 56, -std::f32::consts::FRAC_PI_2, 1.85, 0.95);
    }

    // 步进粒子物理（返回 true 表示仍有活跃粒子需要继续刷新）
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.particles.is_empty() {
            return false;
        }
        let dt = dt.clamp(0.001, 0.05);
        let drag = (-1.95 * dt).exp();
        let gravity = 560.0;
        for p in &mut self.particles {
            p.life += dt;
            p.vel.x *= drag;
            p.vel.y = p.vel.y * drag + gravity * dt;
            let sway = (p.sway_phase + p.life * 6.5).sin() * p.sway_amp * dt;
            p.pos.x += p.vel.x * dt + sway;
            p.pos.y += p.vel.y * dt;
            p.angle += p.spin * dt;
        }
        self.particles.retain(|p| p.life < p.max_life);
        !self.particles.is_empty()
    }

    // 在前景浮层绘制所有礼花，绝不拦截任何鼠标点击
    pub fn paint(&self, ctx: &egui::Context) {
        if self.particles.is_empty() {
            return;
        }
        // 使用最顶层纯绘制层，保证礼花位于所有弹窗之上且绝不阻挡鼠标点击
        let painter = ctx.layer_painter(LayerId::new(Order::Debug, Id::new("seric_confetti_fx")));
        for p in &self.particles {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            let alpha = if t > 0.72 {
                ((1.0 - (t - 0.72) / 0.28) * 255.0).clamp(0.0, 255.0) as u8
            } else {
                255
            };
            let col = Color32::from_rgba_unmultiplied(p.color.r(), p.color.g(), p.color.b(), alpha);
            // 模拟彩带在空中翻转时的 3D 透视压扁效果
            let flip = (p.angle * 1.4).cos().abs().max(0.24);
            let (s, c) = p.angle.sin_cos();
            let rot = |dx: f32, dy: f32| -> Pos2 {
                Pos2::new(p.pos.x + dx * c - dy * s, p.pos.y + dx * s + dy * c)
            };
            match p.shape {
                ParticleShape::Ribbon => {
                    let hw = p.size * 0.75;
                    let hh = p.size * 0.34 * flip;
                    let pts = vec![rot(-hw, -hh), rot(hw, -hh), rot(hw, hh), rot(-hw, hh)];
                    painter.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
                }
                ParticleShape::Diamond => {
                    let rx = p.size * 0.62;
                    let ry = p.size * 0.44 * flip;
                    let pts = vec![rot(0.0, -ry), rot(rx, 0.0), rot(0.0, ry), rot(-rx, 0.0)];
                    painter.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
                }
                ParticleShape::Circle => {
                    painter.circle_filled(p.pos, p.size * 0.36, col);
                }
                ParticleShape::Star => {
                    let r = p.size * 0.62;
                    let stroke = Stroke::new(1.8_f32, col);
                    painter.line_segment([rot(-r, 0.0), rot(r, 0.0)], stroke);
                    painter.line_segment([rot(0.0, -r), rot(0.0, r)], stroke);
                    let d = r * 0.62;
                    painter.line_segment([rot(-d, -d), rot(d, d)], Stroke::new(1.2_f32, col));
                    painter.line_segment([rot(-d, d), rot(d, -d)], Stroke::new(1.2_f32, col));
                }
            }
        }
    }
}
