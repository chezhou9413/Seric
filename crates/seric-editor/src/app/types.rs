// 编辑器顶层画面、工作模式、交互工具与属性分页枚举定义

// 顶层主画面（开始欢迎页 / 主编辑器工作区）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppScreen {
    Start,
    Editor,
}

// 视口选择目标过滤（混合选骨+图 / 仅选骨骼 / 仅选图像）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectMode {
    Both,
    BonesOnly,
    ImagesOnly,
}

// 网格与蒙皮权重编辑子工具（调点变形 / 钢笔描边构网 / 钢笔细分切刀 / 晶格拉伸变形 / 自由控制点 / 权重笔刷）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshEditTool {
    MoveVertex,
    PenTrace,
    Subdivide,
    LatticeDeform,
    ControlPoints,
    WeightPaint,
}

// 大纲面板顶部视图标签（骨骼与插槽层级树 / 图层绘制顺序栈）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlinerTab {
    Hierarchy,
    DrawOrder,
}

// 四大隔离的编辑器工作模式（独立主题色、独立左侧工具条与独立视口浮条）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkMode {
    Setup,
    Animate,
    MeshEdit,
    WeightPaint,
}

// 权重模式工具（选点 / 点绑硬权重 / 涂增 / 擦减 / 橡皮擦 / 衰减 / 定值 / 平滑 / 锐化 / 渐变 / 切刀细分）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightPaintTool {
    Select,
    HardBind,
    Add,
    Subtract,
    Erase,
    Decay,
    Replace,
    Smooth,
    Sharpen,
    Gradient,
    Knife,
}

impl WeightPaintTool {
    // 判断当前蒙皮工具是否为笔刷绘制类
    pub fn is_brush(self) -> bool {
        !matches!(self, Self::Select | Self::HardBind | Self::Knife)
    }
}

// 视口变换工具（选择 / 移动 / 旋转 / 缩放 / 斜切 / 临时姿势链）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformTool {
    Select,
    Move,
    Rotate,
    Scale,
    Shear,
    Pose,
}

// 视口变换坐标系（局部骨轴 / 父骨轴 / 世界坐标轴）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransformSpace {
    #[default]
    Local,
    Parent,
    World,
}

// 多骨变换枢轴模式（各自枢轴 / 共同质心枢轴）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PivotMode {
    #[default]
    Individual,
    Common,
}

// 属性面板竖排图标分类页（骨骼 / 图像 / IK / 物理 / 其他约束与换装 / 曲线与事件）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyTab {
    Bone,
    Slot,
    Ik,
    Physics,
    Rig,
    Curve,
}
