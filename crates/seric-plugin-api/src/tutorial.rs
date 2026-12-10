// 可配置、解耦的交互式教程协议（供外部 tutorials/*.json 与多语言插件共同声明自定义教学章节）

use serde::{Deserialize, Serialize};

// 教程章节难度星级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorialDifficulty {
    #[default]
    Beginner,
    Intermediate,
    Advanced,
}

// 教程沙箱预设环境（进入章节自动备份当前工程并切入隔离沙箱，退出无损还原）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SandboxPreset {
    // 沿用当前画面，不重置工程
    None,
    // 空白根骨画布
    Blank,
    // 双足角色 + 2-Bone IK 预设
    HumanoidIk,
    // 二次元飘带多节物理链预设
    PhysicsPortrait,
    //只提供素材和骨骼，约束由学员逐项绑定。
    RibbonRigging,
    IkRigging,
    SkinningPractice,
    // 可细分软体网格 + 蒙皮练习预设
    MeshPractice,
    // 进阶换装、链接网格、碰撞框与属性驱动综合演示
    ProStudio,
    // 跨骨架动作重定向双角色练习沙箱（主骨架为双足冒险家，自动载入丝线剑士作为对照源骨架）
    RetargetLab,
    //保留挥剑动作，隐藏成品剑光供学员从零挂载特效。
    SwordEffects,
    // 丝线灵偶完整演示工程
    #[default]
    DemoFull,
}

//特效教程在指定时间要求写入的关键帧类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKeyAction {
    StopEmission,
    Burst,
    StartTrail,
    CutTrail,
}

//教程指定的特效创建预设。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectCreationPreset {
    Sparks,
    SwordSlash,
}

// 单个交互步骤的自动判定条件（纯声明式，支持按钮点击与快捷键双通道判定）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TutorialGoal {
    // 阅读说明后手动点击「我懂了，下一步」
    ClickNext,
    // 进入主编辑器画布
    EnterEditor,
    // 切换变换工具（select / move / rotate / scale）
    SelectTool { tool: String },
    // 切换四大隔离工作模式（setup / animate / mesh_edit / weight_paint）
    SwitchWorkMode { mode: String },
    // 打开右侧指定属性专页（bone / slot / ik / physics / rig / curve）
    OpenPropertyTab { tab: String },
    // 切换选中任意另一根骨骼
    SelectDifferentBone,
    //按原始名称识别学员选中的骨骼与练习结果。
    BoneSelected { bone: String },
    PhysicsOnBone { bone: String },
    //确认当前笔刷使用指定骨骼。
    BrushBone { bone: String },
    PhysicsParameter { bone: String, field: String, min: f32, max: f32 },
    IkBound { first: String, second: String, target: String },
    BonePositionKeys {
        bone: String,
        count: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<f32>,
    },
    // 新建至少一根子骨骼
    BoneCountIncreased,
    // 调整任意骨骼位移/旋转/缩放（含视口拖拽或底部精确数值输入）
    BoneTransformed {
        #[serde(default)]
        channel: Option<String>,
    },
    // 写入至少一个新的关键帧
    KeyframeCountIncreased,
    //骨骼姿态已写入当前动作，覆盖已有帧也算完成。
    BonePoseKeyed,
    // 切换动画播放状态（播放或暂停）
    TogglePlayback,
    //回放进入步骤时选中的动作。
    PlayCurrentClip,
    // 打开曲线编辑器窗口
    OpenCurveEditor,
    // 平移/缩放或复位视口相机
    CameraAdjusted,
    // 切换背景网格或网格线框显隐（Shift+G / Shift+M）
    ToggleGridOrWireframe,
    // 在网格模式下修改顶点数/面数或移动顶点
    MeshModified,
    // 在权重模式下涂抹或自动绑定/平滑权重
    WeightPainted,
    // 新建 IK 或物理约束（kind 可选 "ik" / "physics"）
    ConstraintCountIncreased {
        #[serde(default)]
        kind: Option<String>,
    },
    // 打开指定工具窗口（export / preferences / projects / texture_tool / curve）
    OpenPopup { popup: String },
    // 开启洋葱皮残影
    ToggleOnionSkin,
    // 执行一次撤销操作
    UndoTriggered,
    //在时间标尺给出的位置为当前粒子或刀光插槽打帧。
    EffectKey { action: EffectKeyAction, time: f32 },
    //在指定骨骼上用给定预设新建特效插槽。
    EffectCreated { bone: String, preset: EffectCreationPreset },
    //在指定时刻记录范围内的路径进度。
    PathPositionKey { time: f32, min: f32, max: f32 },
    // 通用自定义动作事件（用于新建/导入或插件扩展触发）
    ActionEvent { event: String },
}

// 教程步骤配套的动画示范类型（缺省时根据目标自动推断）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorialDemo {
    // 精准指向并点击按钮或菜单入口
    ClickTarget,
    // 滚轮缩放与拖动平移画布
    PanZoom,
    // 在画布或大纲中切换选中骨骼
    SelectBone,
    // 在当前骨骼下新建子骨骼
    AddBone,
    // 撤回上一步操作
    Undo,
    // 拖拽移动骨骼
    DragMove,
    // 沿旋转环拖动旋转骨骼
    DragRotate,
    // 沿轴向拖动缩放骨骼
    DragScale,
    // 拖动时间轴并打下关键帧
    ScrubAndKey,
    // 播放或暂停动作预览
    PlayAnim,
    // 开启洋葱皮查看前后帧残影
    OnionSkin,
    // 拖动网格顶点与细分
    MeshEdit,
    // 切换隐藏或显示网格线框
    WireframeToggle,
    // 权重笔刷沿网格涂抹热力图
    WeightPaint,
    // 物理风场驱动飘带摆动
    PhysicsWind,
    // 创建并拖动 IK 目标骨反解肢体
    CreateIk,
}

impl TutorialDemo {
    // 按步骤目标自动推断最贴切的动画示范，外部 JSON 不填 demo 也能正常播动画
    pub fn infer(goal: &TutorialGoal) -> Self {
        match goal {
            TutorialGoal::CameraAdjusted => Self::PanZoom,
            TutorialGoal::SelectDifferentBone => Self::SelectBone,
            TutorialGoal::BoneCountIncreased => Self::AddBone,
            TutorialGoal::UndoTriggered => Self::Undo,
            TutorialGoal::BoneTransformed { channel } => match channel.as_deref() {
                Some("translate" | "move") => Self::DragMove,
                Some("rotate") => Self::DragRotate,
                Some("scale") => Self::DragScale,
                _ => Self::DragMove,
            },
            TutorialGoal::KeyframeCountIncreased | TutorialGoal::BonePoseKeyed | TutorialGoal::PathPositionKey { .. } => Self::ScrubAndKey,
            TutorialGoal::TogglePlayback | TutorialGoal::PlayCurrentClip => Self::PlayAnim,
            TutorialGoal::ToggleOnionSkin => Self::OnionSkin,
            TutorialGoal::MeshModified => Self::MeshEdit,
            TutorialGoal::ToggleGridOrWireframe => Self::WireframeToggle,
            TutorialGoal::WeightPainted => Self::WeightPaint,
            TutorialGoal::ConstraintCountIncreased { kind } => match kind.as_deref() {
                Some("physics") => Self::PhysicsWind,
                _ => Self::CreateIk,
            },
            TutorialGoal::OpenPropertyTab { tab } if tab.eq_ignore_ascii_case("physics") => {
                Self::PhysicsWind
            }
            _ => Self::ClickTarget,
        }
    }
}

// 教程中的单个引导步骤
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TutorialStep {
    pub id: String,
    pub title: String,
    pub instruction: String,
    #[serde(default)]
    pub hint: Option<String>,
    #[serde(default)]
    pub shortcut: Option<String>,
    // 界面聚焦高亮目标 ID（支持具体按钮如 mode_setup / btn_projects 或区域如 viewport_canvas）
    #[serde(default)]
    pub highlight_target: Option<String>,
    // 可选动画示范类型（省略时根据 goal 自动推断）
    #[serde(default)]
    pub demo: Option<TutorialDemo>,
    pub goal: TutorialGoal,
    // 完成此步时的诙谐鼓励文案（配合礼花绽放显示）
    #[serde(default = "default_cheer")]
    pub cheer: String,
}

fn default_cheer() -> String {
    "漂亮！这波操作行云流水 ✨".to_string()
}

fn default_complete_cheer() -> String {
    "太强了！这一章你已经彻底拿捏，下一关继续起飞！".to_string()
}

// 单个可自由点选的教程章节
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TutorialChapter {
    pub id: String,
    pub category: String,
    #[serde(default)]
    pub difficulty: TutorialDifficulty,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub icon: Option<String>,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub sandbox: SandboxPreset,
    #[serde(default)]
    pub steps: Vec<TutorialStep>,
    #[serde(default = "default_complete_cheer")]
    pub complete_cheer: String,
}

// 外部 tutorials/*.json 文件顶层结构（一个文件可包含单个或多个教程章节）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TutorialPackFile {
    pub pack_id: String,
    pub name: String,
    #[serde(default = "default_pack_author")]
    pub author: String,
    #[serde(default = "default_pack_ver")]
    pub version: String,
    #[serde(default)]
    pub chapters: Vec<TutorialChapter>,
}

fn default_pack_author() -> String {
    "Community".to_string()
}

fn default_pack_ver() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tutorial_pack_json_roundtrip() {
        let pack = TutorialPackFile {
            pack_id: "demo.pack".to_string(),
            name: "测试教程包".to_string(),
            author: "Tester".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            chapters: vec![TutorialChapter {
                id: "ch1".to_string(),
                category: "基础启蒙".to_string(),
                difficulty: TutorialDifficulty::Beginner,
                order: 1,
                icon: Some("bone".to_string()),
                title: "认识骨骼".to_string(),
                summary: "三分钟入门".to_string(),
                sandbox: SandboxPreset::HumanoidIk,
                steps: vec![TutorialStep {
                    id: "s1".to_string(),
                    title: "切换移动工具".to_string(),
                    instruction: "按 G 切换到移动工具".to_string(),
                    hint: Some("也可点击左侧工具栏十字箭头".to_string()),
                    shortcut: Some("G".to_string()),
                    highlight_target: Some("tool_move".to_string()),
                    demo: Some(TutorialDemo::DragMove),
                    goal: TutorialGoal::SelectTool { tool: "move".to_string() },
                    cheer: "稳如老狗！".to_string(),
                }],
                complete_cheer: "大获全胜！".to_string(),
            }],
        };
        let txt = serde_json::to_string_pretty(&pack).unwrap();
        let parsed: TutorialPackFile = serde_json::from_str(&txt).unwrap();
        assert_eq!(parsed.chapters.len(), 1);
        assert_eq!(parsed.chapters[0].sandbox, SandboxPreset::HumanoidIk);
    }
}
