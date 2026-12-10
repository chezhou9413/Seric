// 骨架、插槽、多类型附件、网格权重、皮肤、五大约束与动效轨道数据模型

use crate::math::{Color, Vec2};
use serde::{Deserialize, Serialize};

// 渲染混合模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u32)]
pub enum BlendMode {
    #[default]
    Normal = 0,
    Additive = 1,
    Multiply = 2,
    Screen = 3,
}

impl BlendMode {
    pub fn from_u32(v: u32) -> Result<Self, String> {
        match v {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Additive),
            2 => Ok(Self::Multiply),
            3 => Ok(Self::Screen),
            _ => Err(format!("无效的混合模式编号: {v}")),
        }
    }
}

// 骨骼变换继承模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum InheritMode {
    #[default]
    Normal = 0,
    OnlyTranslation = 1,
    NoRotation = 2,
    NoScale = 3,
    NoScaleOrReflection = 4,
}

impl InheritMode {
    pub fn from_u8(v: u8) -> Result<Self, String> {
        match v {
            0 => Ok(Self::Normal),
            1 => Ok(Self::OnlyTranslation),
            2 => Ok(Self::NoRotation),
            3 => Ok(Self::NoScale),
            4 => Ok(Self::NoScaleOrReflection),
            _ => Err(format!("无效的继承模式编号: {v}")),
        }
    }
}

// 关键帧缓动曲线类型
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Curve {
    #[default]
    Linear,
    Step,
    Bezier {
        cx1: f32,
        cy1: f32,
        cx2: f32,
        cy2: f32,
    },
}

impl Curve {
    pub const EASE_IN_OUT: Self = Self::Bezier { cx1: 0.42, cy1: 0.0, cx2: 0.58, cy2: 1.0 };
    pub const EASE_OUT: Self = Self::Bezier { cx1: 0.16, cy1: 1.0, cx2: 0.3, cy2: 1.0 };
    pub const OVERSHOOT: Self = Self::Bezier { cx1: 0.34, cy1: 1.35, cx2: 0.64, cy2: 1.0 };
}

// 骨骼局部姿态（含斜切 Shear）
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BonePose {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    #[serde(default)]
    pub shear_x: f32,
    #[serde(default)]
    pub shear_y: f32,
}

impl Default for BonePose {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            shear_x: 0.0,
            shear_y: 0.0,
        }
    }
}

impl BonePose {
    // 姿态插值（混合阶段自动按最短弧插值旋转，避免跨 360° 甩骨弹跳）
    pub fn lerp(self, other: Self, alpha: f32) -> Self {
        self.lerp_with_mode(other, alpha, true)
    }

    // 支持可选最短弧或线性角插值（shortest_rotation=false 用于多圈连续旋转）
    pub fn lerp_with_mode(self, other: Self, alpha: f32, shortest_rotation: bool) -> Self {
        if alpha >= 1.0 - 1e-6 {
            return other;
        }
        if alpha <= 1e-6 {
            return self;
        }
        let drot = if shortest_rotation {
            let mut d = (other.rotation - self.rotation) % 360.0;
            if d > 180.0 {
                d -= 360.0;
            } else if d < -180.0 {
                d += 360.0;
            }
            d
        } else {
            other.rotation - self.rotation
        };
        Self {
            x: self.x + (other.x - self.x) * alpha,
            y: self.y + (other.y - self.y) * alpha,
            rotation: self.rotation + drot * alpha,
            scale_x: self.scale_x + (other.scale_x - self.scale_x) * alpha,
            scale_y: self.scale_y + (other.scale_y - self.scale_y) * alpha,
            shear_x: self.shear_x + (other.shear_x - self.shear_x) * alpha,
            shear_y: self.shear_y + (other.shear_y - self.shear_y) * alpha,
        }
    }
}

// 控制骨视口外观形状（区分控制骨与普通蒙皮骨）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BoneControlShape {
    #[default]
    Bone,
    Circle,
    Diamond,
    Box,
    Crosshair,
    SliderH,
    SliderV,
}

// 控制骨局部变换限位（在动画模式拖拽与属性编辑中实时约束范围）
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct BoneLimits {
    #[serde(default)]
    pub lock_x: bool,
    #[serde(default)]
    pub lock_y: bool,
    #[serde(default)]
    pub lock_rotation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_range: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y_range: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_range: Option<[f32; 2]>,
}

impl BoneLimits {
    // 判断是否启用了任意一项轴向锁定或范围限位
    pub fn is_active(&self) -> bool {
        self.lock_x
            || self.lock_y
            || self.lock_rotation
            || self.x_range.is_some()
            || self.y_range.is_some()
            || self.rotation_range.is_some()
    }

    // 按锁定与区间限位裁剪目标局部姿态
    pub fn clamp_pose(&self, pose: &mut BonePose, setup: &BonePose) {
        if self.lock_x {
            pose.x = setup.x;
        } else if let Some([a, b]) = self.x_range {
            pose.x = pose.x.clamp(a.min(b), a.max(b));
        }
        if self.lock_y {
            pose.y = setup.y;
        } else if let Some([a, b]) = self.y_range {
            pose.y = pose.y.clamp(a.min(b), a.max(b));
        }
        if self.lock_rotation {
            pose.rotation = setup.rotation;
        } else if let Some([a, b]) = self.rotation_range {
            pose.rotation = pose.rotation.clamp(a.min(b), a.max(b));
        }
    }

    // 装配模式下平移控制骨时同步平移位移限位区间
    pub fn shift_translation_ranges(&mut self, dx: f32, dy: f32) {
        if let Some(r) = &mut self.x_range {
            r[0] += dx;
            r[1] += dx;
        }
        if let Some(r) = &mut self.y_range {
            r[0] += dy;
            r[1] += dy;
        }
    }
}

fn default_control_size() -> f32 {
    16.0
}

// 骨骼控制骨配置（自定义外观形状、单骨颜色、控制器尺寸与局部变换限位）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoneControl {
    #[serde(default)]
    pub shape: BoneControlShape,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default = "default_control_size")]
    pub size: f32,
    #[serde(default)]
    pub limits: BoneLimits,
}

impl Default for BoneControl {
    fn default() -> Self {
        Self {
            shape: BoneControlShape::Bone,
            color: None,
            size: default_control_size(),
            limits: BoneLimits::default(),
        }
    }
}

impl BoneControl {
    // 构造 IK 目标控制骨预设外观（青绿十字靶心）
    pub fn ik_target() -> Self {
        Self {
            shape: BoneControlShape::Crosshair,
            color: Some([56, 228, 198]),
            size: 15.0,
            limits: BoneLimits::default(),
        }
    }

    // 判断该控制配置是否完全为默认空状态（用于清理冗余配置）
    pub fn is_empty(&self) -> bool {
        self.shape == BoneControlShape::Bone && self.color.is_none() && !self.limits.is_active()
    }
}

// 骨骼静态定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoneData {
    pub name: String,
    pub parent: Option<usize>,
    pub length: f32,
    #[serde(default)]
    pub inherit: InheritMode,
    pub setup: BonePose,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<BoneControl>,
}

// 序列帧附件配置（在同一图集网格内按帧率轮播）
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SequenceConfig {
    pub cols: u32,
    pub rows: u32,
    pub frame_count: u32,
    pub fps: f32,
}

// 矩形区域附件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionAttachment {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub width: f32,
    pub height: f32,
    pub color: Color,
    pub texture_id: u32,
    pub uv: [f32; 4],
    #[serde(default)]
    pub sequence: Option<SequenceConfig>,
}

// 单个顶点的骨骼蒙皮权重项
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BoneWeight {
    pub bone_index: usize,
    pub weight: f32,
    // 顶点在该骨骼局部坐标系下的初始绑定坐标
    pub local_pos: Vec2,
}

// 跨插槽或同插槽链接网格引用（共享源网格的顶点、拓扑与权重，可选共享 FFD 变形）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedMeshRef {
    pub slot_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    pub attachment_name: String,
    #[serde(default = "default_true")]
    pub inherit_deform: bool,
}

// 可变形多边形网格附件（支持骨骼蒙皮权重、FFD 自由顶点变形与跨插槽链接共享）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshAttachment {
    pub name: String,
    pub vertices: Vec<Vec2>,
    pub uvs: Vec<Vec2>,
    pub indices: Vec<u32>,
    // 空数组表示刚性绑定到插槽骨骼；非空则按每顶点权重列表蒙皮解算
    #[serde(default)]
    pub weights: Vec<Vec<BoneWeight>>,
    pub color: Color,
    pub texture_id: u32,
    // 非空时作为链接网格，几何与权重跟随源网格同步
    #[serde(default)]
    pub parent_mesh: Option<LinkedMeshRef>,
}

// 多边形裁剪遮罩附件（裁切自身之后直到 end_slot 为止的全部绘制内容，支持反向裁剪、权重蒙皮与 FFD 变形）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClippingAttachment {
    pub name: String,
    // 简单多边形顶点（插槽所属骨骼局部坐标）
    pub polygon: Vec<Vec2>,
    pub end_slot: Option<usize>,
    #[serde(default)]
    pub weights: Vec<Vec<BoneWeight>>,
    // 为 true 时执行反向裁剪，保留多边形外部画面、挖空内部区域
    #[serde(default)]
    pub inverted: bool,
}

// 贝塞尔路径附件（供路径约束驱动骨骼链移动与旋转，支持蒙皮权重绑定）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathAttachment {
    pub name: String,
    // 路径控制点序列（is_bezier=true 时按每 3 点 [入柄, 锚点, 出柄] 存储）
    pub points: Vec<Vec2>,
    pub closed: bool,
    #[serde(default)]
    pub weights: Vec<Vec<BoneWeight>>,
    #[serde(default)]
    pub is_bezier: bool,
}

fn default_bbox_color() -> Color {
    Color::new(0.28, 0.86, 0.48, 1.0)
}

fn default_point_color() -> Color {
    Color::new(0.98, 0.82, 0.28, 1.0)
}

// 独立碰撞框多边形附件（支持骨骼权重与 FFD 变形，供运行时命中检测与物理包围盒查询）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBoxAttachment {
    pub name: String,
    pub polygon: Vec<Vec2>,
    #[serde(default)]
    pub weights: Vec<Vec<BoneWeight>>,
    #[serde(default = "default_bbox_color")]
    pub color: Color,
}

// 独立挂点附件（供引擎挂载特效、武器、命中点或发射口）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PointAttachment {
    pub name: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "default_point_color")]
    pub color: Color,
}

// 附件统一类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Attachment {
    Region(RegionAttachment),
    Mesh(MeshAttachment),
    Clipping(ClippingAttachment),
    Path(PathAttachment),
    BoundingBox(BoundingBoxAttachment),
    Point(PointAttachment),
    Particle(crate::particles::ParticleAttachment),
    Trail(crate::trails::TrailAttachment),
}

impl Attachment {
    pub fn name(&self) -> &str {
        match self {
            Self::Region(r) => &r.name,
            Self::Mesh(m) => &m.name,
            Self::Clipping(c) => &c.name,
            Self::Path(p) => &p.name,
            Self::BoundingBox(b) => &b.name,
            Self::Point(pt) => &pt.name,
            Self::Particle(ptl) => &ptl.name,
            Self::Trail(tr) => &tr.name,
        }
    }
}

fn default_true() -> bool {
    true
}

// 外部贴图资源描述
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextureAsset {
    //角色包保存图集里透明与可点像素的切换位置，从左到右逐行计数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick_alpha_edges: Option<Vec<u32>>,
    pub id: u32,
    pub name: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
}

// 插槽静态定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotData {
    pub name: String,
    pub bone_index: usize,
    pub color: Color,
    #[serde(default)]
    pub dark_color: Color,
    pub blend_mode: BlendMode,
    #[serde(default = "default_true")]
    pub visible: bool,
    pub attachment: Option<Attachment>,
    // 同插槽下的备选附件（用于眨眼、表情、武器等运行时动态切换）
    #[serde(default)]
    pub extra_attachments: Vec<Attachment>,
}

// 单套皮肤覆写条目（同一骨架可快速切换或混搭多套皮肤）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinEntry {
    pub slot_index: usize,
    pub attachment: Attachment,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skin {
    pub name: String,
    pub entries: Vec<SkinEntry>,
    // 皮肤专属骨骼（仅在启用该皮肤时视作激活）
    #[serde(default)]
    pub bones: Vec<usize>,
    // 皮肤专属约束（被任意皮肤纳入的约束仅在对应皮肤启用时生效）
    #[serde(default)]
    pub constraints: Vec<usize>,
}

// IK 反向动力学约束（支持单骨瞄准、双骨解析 IK 及压缩/拉伸缩放）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IkConstraint {
    pub name: String,
    pub bones: Vec<usize>,
    pub target_bone: usize,
    pub mix: f32,
    pub bend_positive: bool,
    #[serde(default)]
    pub softness: f32,
    #[serde(default)]
    pub compress: bool,
    #[serde(default)]
    pub stretch: bool,
    #[serde(default)]
    pub uniform: bool,
    // 约束启用开关
    #[serde(default = "default_true")]
    pub enabled: bool,
}

// Transform 跨属性变换约束（支持世界/局部/相对模式与源属性映射）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformConstraint {
    pub name: String,
    pub source_bone: usize,
    pub target_bones: Vec<usize>,
    pub translate_mix: f32,
    pub rotate_mix: f32,
    pub scale_mix: f32,
    pub shear_mix: f32,
    // 允许用源骨骼水平位移驱动目标骨骼旋转（度/像素）
    #[serde(default)]
    pub translate_x_to_rotate: f32,
    #[serde(default)]
    pub offset_rotation: f32,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default)]
    pub offset_scale_x: f32,
    #[serde(default)]
    pub offset_scale_y: f32,
    #[serde(default)]
    pub offset_shear_y: f32,
    #[serde(default)]
    pub local: bool,
    #[serde(default)]
    pub relative: bool,
}

// 路径约束骨骼间距模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PathSpacingMode {
    #[default]
    Fixed,
    Percent,
    Length,
    Proportional,
}

// 路径约束骨骼朝向模式（切线、链式首尾对齐或链式拉伸对齐）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PathRotateMode {
    #[default]
    Tangent,
    Chain,
    ChainScale,
}

// Path 路径跟随约束
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathConstraint {
    pub name: String,
    pub path_slot: usize,
    pub bones: Vec<usize>,
    pub position: f32,
    pub spacing: f32,
    pub mix_position: f32,
    pub mix_rotate: f32,
    #[serde(default = "default_true")]
    pub position_percent: bool,
    #[serde(default)]
    pub spacing_mode: PathSpacingMode,
    #[serde(default)]
    pub rotate_mode: PathRotateMode,
    #[serde(default)]
    pub offset_rotation: f32,
}

// Physics 弹簧阻尼物理约束（自动飘动、风场与柔体动力学解算）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsConstraint {
    pub name: String,
    pub bone_index: usize,
    pub inertia: f32,
    pub strength: f32,
    pub damping: f32,
    pub gravity: f32,
    pub wind: f32,
    // 2D 风向角度（度，0°=向右，90°=向上，180°=向左，-90°=向下）
    #[serde(default)]
    pub wind_angle: f32,
    // 阵风湍流扰动强度（0=纯恒定稳风，1=强阵风波动）
    #[serde(default = "default_physics_turbulence")]
    pub wind_turbulence: f32,
    // 重力方向角度（度，默认 -90° 竖直向下）
    #[serde(default = "default_gravity_angle")]
    pub gravity_angle: f32,
    pub rotate_mix: f32,
    pub translate_mix: f32,
    // 垂直位移独立混合权重（None 时跟随 translate_mix）
    #[serde(default)]
    pub translate_y_mix: Option<f32>,
    // 轴向拉伸/挤压物理混合权重
    #[serde(default)]
    pub scale_x_mix: f32,
    // 切向柔体斜切物理混合权重
    #[serde(default)]
    pub shear_x_mix: f32,
    // 物理质量（越大越沉稳、加速响应越慢）
    #[serde(default = "default_one")]
    pub mass: f32,
    // 单帧瞬移限幅（像素，避免切换动画或快速拖动时甩爆）
    #[serde(default = "default_physics_limit")]
    pub limit: f32,
    // 最大旋转摆动幅度（度）
    #[serde(default = "default_physics_max_angle")]
    pub max_angle: f32,
    // 物理约束总混合权重（0..=1，支持关键帧动画控制）
    #[serde(default = "default_one")]
    pub mix: f32,
    // 固定子步积分间隔（秒，默认 1/60）
    #[serde(default = "default_physics_step")]
    pub step: f32,
    // 约束启用开关
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl PhysicsConstraint {
    // 创建一套适合丝带/头发的基础默认物理参数
    pub fn new_default(name: String, bone_index: usize) -> Self {
        Self {
            name,
            bone_index,
            inertia: 0.75,
            strength: 38.0,
            damping: 0.82,
            gravity: 0.45,
            wind: 0.25,
            wind_angle: 0.0,
            wind_turbulence: default_physics_turbulence(),
            gravity_angle: default_gravity_angle(),
            rotate_mix: 0.9,
            translate_mix: 0.18,
            translate_y_mix: None,
            scale_x_mix: 0.0,
            shear_x_mix: 0.0,
            mass: 1.0,
            limit: default_physics_limit(),
            max_angle: default_physics_max_angle(),
            mix: 1.0,
            step: default_physics_step(),
            enabled: true,
        }
    }

    // 获取实际生效的 Y 轴位移混合权重
    pub fn effective_y_mix(&self) -> f32 {
        self.translate_y_mix.unwrap_or(self.translate_mix)
    }
}

fn default_one() -> f32 {
    1.0
}

fn default_physics_limit() -> f32 {
    500.0
}

fn default_physics_max_angle() -> f32 {
    65.0
}

fn default_physics_step() -> f32 {
    1.0 / 60.0
}

fn default_physics_turbulence() -> f32 {
    0.35
}

fn default_gravity_angle() -> f32 {
    -90.0
}

// 属性驱动器的输入属性通道
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DriverSource {
    #[default]
    Manual,
    BoneX,
    BoneY,
    BoneRotation,
    BoneScaleX,
    BoneScaleY,
}

// 通用属性驱动目标类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyTargetKind {
    BoneTranslateX,
    BoneTranslateY,
    BoneRotation,
    BoneScaleX,
    BoneScaleY,
    BoneShearX,
    SlotAlpha,
    IkMix,
    PhysicsWind,
    PhysicsStrength,
    PhysicsMix,
    PathPosition,
    TransformMix,
}

// 单条通用属性驱动规则（将归一化参数 0..=1 映射并施加到目标通道）
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PropertyDriverTarget {
    pub kind: PropertyTargetKind,
    pub target_index: usize,
    pub min_value: f32,
    pub max_value: f32,
    #[serde(default)]
    pub additive: bool,
    #[serde(default)]
    pub curve: Curve,
}

// Slider 滑块与通用属性驱动约束（支持控制动画混合及任意骨骼/插槽/约束属性）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SliderConstraint {
    pub name: String,
    pub animation_index: usize,
    pub value: f32,
    pub mix: f32,
    #[serde(default)]
    pub driver_bone: Option<usize>,
    #[serde(default)]
    pub driver_min_x: f32,
    #[serde(default = "default_driver_max")]
    pub driver_max_x: f32,
    #[serde(default)]
    pub driver_source: DriverSource,
    // 为 true 时只执行属性驱动目标，不采样动画轨道
    #[serde(default)]
    pub drive_properties_only: bool,
    #[serde(default)]
    pub targets: Vec<PropertyDriverTarget>,
}

fn default_driver_max() -> f32 {
    100.0
}

// 统一约束集合
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Constraint {
    Ik(IkConstraint),
    Transform(TransformConstraint),
    Path(PathConstraint),
    Physics(PhysicsConstraint),
    Slider(SliderConstraint),
}

impl Constraint {
    pub fn name(&self) -> &str {
        match self {
            Self::Ik(c) => &c.name,
            Self::Transform(c) => &c.name,
            Self::Path(c) => &c.name,
            Self::Physics(c) => &c.name,
            Self::Slider(c) => &c.name,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyframeF32 {
    pub time: f32,
    pub value: f32,
    pub curve: Curve,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyframeVec2 {
    pub time: f32,
    pub x: f32,
    pub y: f32,
    pub curve: Curve,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyframeColor {
    pub time: f32,
    pub color: Color,
    pub curve: Curve,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyframeBool {
    pub time: f32,
    pub visible: bool,
}

// 插槽附件切换关键帧（None 表示隐藏该插槽附件）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyframeAttachment {
    pub time: f32,
    pub name: Option<String>,
}

// IK 约束参数关键帧（支持动画过程中动态开关 IK、翻转弯曲方向及压缩/拉伸）
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyframeIk {
    pub time: f32,
    pub mix: f32,
    #[serde(default)]
    pub softness: f32,
    pub bend_positive: bool,
    #[serde(default)]
    pub compress: bool,
    #[serde(default)]
    pub stretch: bool,
    pub curve: Curve,
}

// Transform 约束混合权重关键帧
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyframeTransform {
    pub time: f32,
    pub rotate_mix: f32,
    pub translate_mix: f32,
    pub scale_mix: f32,
    pub shear_mix: f32,
    pub curve: Curve,
}

// Physics 约束参数关键帧（支持总权重、风力、风向、重力、惯性、力度、阻尼与质量动态 K 帧）
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KeyframePhysics {
    pub time: f32,
    pub mix: f32,
    pub wind: f32,
    pub gravity: f32,
    #[serde(default)]
    pub inertia: Option<f32>,
    #[serde(default)]
    pub strength: Option<f32>,
    #[serde(default)]
    pub damping: Option<f32>,
    #[serde(default)]
    pub mass: Option<f32>,
    #[serde(default)]
    pub wind_angle: Option<f32>,
    pub curve: Curve,
}

// FFD 网格自由顶点变形关键帧
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyframeDeform {
    pub time: f32,
    //先保存逐顶点位移，必要时追加按绑定顺序排列的独立骨骼位移。
    pub offsets: Vec<Vec2>,
    pub curve: Curve,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BoneTrack {
    pub bone_index: usize,
    pub translate: Vec<KeyframeVec2>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub translate_x: Vec<KeyframeF32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub translate_y: Vec<KeyframeF32>,
    pub rotate: Vec<KeyframeF32>,
    pub scale: Vec<KeyframeVec2>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scale_x: Vec<KeyframeF32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scale_y: Vec<KeyframeF32>,
    #[serde(default)]
    pub shear: Vec<KeyframeVec2>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shear_x: Vec<KeyframeF32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shear_y: Vec<KeyframeF32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SlotTrack {
    pub slot_index: usize,
    #[serde(default)]
    pub color: Vec<KeyframeColor>,
    #[serde(default)]
    pub dark_color: Vec<KeyframeColor>,
    #[serde(default)]
    pub visible: Vec<KeyframeBool>,
    #[serde(default)]
    pub attachment: Vec<KeyframeAttachment>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IkTrack {
    pub constraint_index: usize,
    pub keys: Vec<KeyframeIk>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransformTrack {
    pub constraint_index: usize,
    pub keys: Vec<KeyframeTransform>,
}

// Path 约束参数轨道（位置进度、间距、以及 x=旋转混合 / y=位移混合）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PathTrack {
    pub constraint_index: usize,
    #[serde(default)]
    pub position: Vec<KeyframeF32>,
    #[serde(default)]
    pub spacing: Vec<KeyframeF32>,
    #[serde(default)]
    pub mix: Vec<KeyframeVec2>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhysicsTrack {
    pub constraint_index: usize,
    pub keys: Vec<KeyframePhysics>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeformTrack {
    pub slot_index: usize,
    // 指定生效附件名（None 表示作用于该插槽当前附件，Some 兼容同槽多附件各自独立 FFD）
    #[serde(default)]
    pub attachment_name: Option<String>,
    //同名附件按皮肤区分，空值表示轨道跟随当前附件。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin_name: Option<String>,
    pub keys: Vec<KeyframeDeform>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawOrderKeyframe {
    pub time: f32,
    pub order: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventKeyframe {
    pub time: f32,
    pub name: String,
    #[serde(default)]
    pub int_value: i32,
    #[serde(default)]
    pub float_value: f32,
    #[serde(default)]
    pub string_value: String,
}

// 粒子发射器时间轴轨道（控制发射速率倍率与定点瞬间爆发数量）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParticleTrack {
    pub slot_index: usize,
    #[serde(default)]
    pub rate_scale: Vec<KeyframeF32>,
    #[serde(default)]
    pub burst: Vec<KeyframeF32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Animation {
    pub name: String,
    pub duration: f32,
    pub bone_tracks: Vec<BoneTrack>,
    #[serde(default)]
    pub slot_tracks: Vec<SlotTrack>,
    #[serde(default)]
    pub deform_tracks: Vec<DeformTrack>,
    #[serde(default)]
    pub ik_tracks: Vec<IkTrack>,
    #[serde(default)]
    pub transform_tracks: Vec<TransformTrack>,
    #[serde(default)]
    pub path_tracks: Vec<PathTrack>,
    #[serde(default)]
    pub physics_tracks: Vec<PhysicsTrack>,
    #[serde(default)]
    pub particle_tracks: Vec<ParticleTrack>,
    #[serde(default)]
    pub trail_tracks: Vec<crate::trails::TrailTrack>,
    #[serde(default)]
    pub blend_pad_tracks: Vec<crate::blend_pad::BlendPadTrack>,
    #[serde(default)]
    pub draw_order: Vec<DrawOrderKeyframe>,
    #[serde(default)]
    pub events: Vec<EventKeyframe>,
}

fn default_bpm() -> f32 {
    120.0
}

fn default_hierarchy_group_color() -> [u8; 3] {
    [96, 178, 236]
}

// 绘制顺序文件夹分组（用于成组管理插槽层级并一键写入绘制顺序关键帧）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawOrderGroup {
    pub name: String,
    pub slots: Vec<usize>,
    #[serde(default)]
    pub color: [u8; 3],
    #[serde(default)]
    pub collapsed: bool,
}

// 大纲层级树分组文件夹（不改变骨骼父子运动学，用于分组折叠、批量显隐、整组选中与一键 K 帧）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HierarchyGroup {
    pub name: String,
    #[serde(default = "default_hierarchy_group_color")]
    pub color: [u8; 3],
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub bones: Vec<usize>,
    #[serde(default)]
    pub slots: Vec<usize>,
}

// 网格自由控制点 / 操控钉（用于在网格任意位置插点锚定、拉伸弯曲并录制 FFD 动画）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlPin {
    pub name: String,
    pub slot_index: usize,
    // 静态参考位置（插槽所属骨骼局部坐标）
    pub rest_pos: Vec2,
    // 影响半径（<= 0 表示按多点平滑归一化权重覆盖整网）
    #[serde(default)]
    pub radius: f32,
    // 锁定后作为固定锚点防止误拖，拖拽其他控制点时保持该区域稳定
    #[serde(default)]
    pub locked: bool,
}

// 时间轴参考音频轨道（用于配音对口型、动作节拍对齐与音频预览）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioClipTrack {
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub start_time: f32,
    #[serde(default = "default_one")]
    pub volume: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "default_bpm")]
    pub bpm: f32,
}

// 骨架只读静态模板
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkeletonData {
    pub name: String,
    pub bones: Vec<BoneData>,
    pub slots: Vec<SlotData>,
    pub animations: Vec<Animation>,
    #[serde(default)]
    pub skins: Vec<Skin>,
    #[serde(default)]
    pub constraints: Vec<Constraint>,
    #[serde(default)]
    pub textures: Vec<TextureAsset>,
    #[serde(default)]
    pub draw_order_groups: Vec<DrawOrderGroup>,
    #[serde(default)]
    pub hierarchy_groups: Vec<HierarchyGroup>,
    #[serde(default)]
    pub control_pins: Vec<ControlPin>,
    #[serde(default)]
    pub audio_tracks: Vec<AudioClipTrack>,
    // 2.5D 二维姿态混合盘列表（支持互动摇杆、视线追踪与时间轴动画）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blend_pads: Vec<crate::blend_pad::BlendPad2D>,
    // 可选内置动画状态机配置（支持节点编排、1D 混合树与试玩按键）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_machine: Option<crate::state_machine::StateMachineData>,
    // 记录当前工程上次使用的自动网格生成参数（随工程持久化）
    #[serde(default, skip_serializing_if = "crate::mesh_autofit::AutoMeshSettings::is_default")]
    pub auto_mesh_settings: crate::mesh_autofit::AutoMeshSettings,
    #[serde(default)]
    pub update_order: Vec<usize>,
    //编译完成的骨架拓扑代次，仅在内存中使用。
    #[serde(skip)]
    pub topology_revision: u64,
}
