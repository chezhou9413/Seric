// 基础二维数学结构与仿射矩阵运算

use serde::{Deserialize, Serialize};

// 二维向量
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };
    pub const ONE: Self = Self { x: 1.0, y: 1.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

// 一组点的算术平均质心，空集返回 None
pub fn centroid(points: impl IntoIterator<Item = Vec2>) -> Option<Vec2> {
    let (sum, n) = points
        .into_iter()
        .fold((Vec2::ZERO, 0usize), |(s, n), p| (Vec2::new(s.x + p.x, s.y + p.y), n + 1));
    (n > 0).then(|| Vec2::new(sum.x / n as f32, sum.y / n as f32))
}

// 线性归一化 RGBA 颜色
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    pub const BLACK_ZERO: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    // 逐分量相乘混合颜色
    pub fn mul(self, other: Self) -> Self {
        Self {
            r: self.r * other.r,
            g: self.g * other.g,
            b: self.b * other.b,
            a: self.a * other.a,
        }
    }

    // 线性插值颜色
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    // 转换为 8 位整型颜色通道
    pub fn to_rgba8(self) -> [u8; 4] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::WHITE
    }
}

// 二维仿射矩阵（右手坐标系：X 向右，Y 向上，逆时针旋转为正）
// 变换公式：x' = a*x + b*y + tx，y' = c*x + d*y + ty
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine2D {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Affine2D {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    // 由平移、旋转（角度制）与缩放构造矩阵
    pub fn from_trs(tx: f32, ty: f32, rotation_deg: f32, scale_x: f32, scale_y: f32) -> Self {
        Self::from_trs_shear(tx, ty, rotation_deg, scale_x, scale_y, 0.0, 0.0)
    }

    // 由平移、旋转、缩放与斜切（角度制）构造矩阵
    pub fn from_trs_shear(
        tx: f32,
        ty: f32,
        rotation_deg: f32,
        scale_x: f32,
        scale_y: f32,
        shear_x_deg: f32,
        shear_y_deg: f32,
    ) -> Self {
        let rx = (rotation_deg + shear_x_deg).to_radians();
        let ry = (rotation_deg + 90.0 + shear_y_deg).to_radians();
        let (sin_x, cos_x) = rx.sin_cos();
        let (sin_y, cos_y) = ry.sin_cos();
        Self {
            a: cos_x * scale_x,
            b: cos_y * scale_y,
            c: sin_x * scale_x,
            d: sin_y * scale_y,
            tx,
            ty,
        }
    }

    // 组合父子变换：先应用 child，再应用 self
    pub fn mul(self, child: Self) -> Self {
        Self {
            a: self.a * child.a + self.b * child.c,
            b: self.a * child.b + self.b * child.d,
            c: self.c * child.a + self.d * child.c,
            d: self.c * child.b + self.d * child.d,
            tx: self.a * child.tx + self.b * child.ty + self.tx,
            ty: self.c * child.tx + self.d * child.ty + self.ty,
        }
    }

    // 变换二维点
    pub fn transform_point(self, p: Vec2) -> Vec2 {
        Vec2 {
            x: self.a * p.x + self.b * p.y + self.tx,
            y: self.c * p.x + self.d * p.y + self.ty,
        }
    }

    // 变换方向向量（忽略平移）
    pub fn transform_vector(self, v: Vec2) -> Vec2 {
        Vec2 {
            x: self.a * v.x + self.b * v.y,
            y: self.c * v.x + self.d * v.y,
        }
    }

    // 求逆矩阵，退化矩阵返回 None
    pub fn inverse(self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-8 {
            return None;
        }
        let inv = 1.0 / det;
        let a = self.d * inv;
        let b = -self.b * inv;
        let c = -self.c * inv;
        let d = self.a * inv;
        let tx = -(a * self.tx + b * self.ty);
        let ty = -(c * self.tx + d * self.ty);
        Some(Self { a, b, c, d, tx, ty })
    }

    // 提取世界空间朝向角度（角度制）
    pub fn world_rotation_deg(self) -> f32 {
        self.c.atan2(self.a).to_degrees()
    }
}

impl Default for Affine2D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

// 计算两个角度（角度制）之间的最短有符号差值（范围 -180..=180）
#[inline]
pub fn shortest_angle_diff(from_deg: f32, to_deg: f32) -> f32 {
    let mut d = (to_deg - from_deg) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d
}

// 计算二维三点有向面积的两倍：(b - a) × (c - a)
#[inline]
pub(crate) fn cross2(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

// 计算点 p 在二维三角形 (a, b, c) 下的原始重心坐标，行列式绝对值不足阈值时返回 None
#[inline]
pub(crate) fn barycentric_unclamped(
    p: Vec2,
    a: Vec2,
    b: Vec2,
    c: Vec2,
    min_det: f32,
) -> Option<[f32; 3]> {
    let denom = cross2(a, b, c);
    if denom.abs() < min_det || denom == 0.0 {
        return None;
    }
    let inv = 1.0 / denom;
    let w1 = cross2(a, p, c) * inv;
    let w2 = cross2(a, b, p) * inv;
    let w0 = 1.0 - w1 - w2;
    Some([w0, w1, w2])
}

// 按给定最小行列式与边界容差计算三角形内归一化重心坐标
#[inline]
pub fn barycentric_2d_strict(
    p: Vec2,
    a: Vec2,
    b: Vec2,
    c: Vec2,
    min_det: f32,
    tol: f32,
) -> Option<[f32; 3]> {
    let [w0, w1, w2] = barycentric_unclamped(p, a, b, c, min_det)?;
    if w0 >= -tol && w1 >= -tol && w2 >= -tol {
        let c0 = w0.max(0.0);
        let c1 = w1.max(0.0);
        let c2 = w2.max(0.0);
        let s = (c0 + c1 + c2).max(1e-6);
        Some([
            (c0 / s).clamp(0.0, 1.0),
            (c1 / s).clamp(0.0, 1.0),
            (c2 / s).clamp(0.0, 1.0),
        ])
    } else {
        None
    }
}

// 计算点 p 在二维三角形 (a, b, c) 内的归一化重心坐标（边界容差 1e-4）
#[inline]
pub fn barycentric_2d(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Option<[f32; 3]> {
    barycentric_2d_strict(p, a, b, c, 1e-5, 1e-4)
}

// 将二维仿射矩阵分解为骨骼局部姿态（含反射翻转与 Y 轴斜切提取）
pub fn decompose_affine_to_pose(m: Affine2D) -> crate::BonePose {
    let sx = m.a.hypot(m.c);
    let sy_mag = m.b.hypot(m.d);
    let det = m.a * m.d - m.b * m.c;
    let sy = if det < 0.0 { -sy_mag } else { sy_mag };
    let rot = if sx >= 1e-6 {
        m.c.atan2(m.a).to_degrees()
    } else {
        0.0
    };
    let shear_y = if sy_mag >= 1e-6 {
        let (bx, by) = if det < 0.0 { (-m.b, -m.d) } else { (m.b, m.d) };
        let ry = by.atan2(bx).to_degrees();
        let sh = shortest_angle_diff(rot + 90.0, ry);
        if sh.abs() < 0.05 { 0.0 } else { sh }
    } else {
        0.0
    };
    crate::BonePose {
        x: m.tx,
        y: m.ty,
        rotation: rot,
        scale_x: if sx < 1e-6 { 1.0 } else { sx },
        scale_y: if sy_mag < 1e-6 { 1.0 } else { sy },
        shear_x: 0.0,
        shear_y,
    }
}
