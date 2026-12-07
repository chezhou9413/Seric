// 官方示范插件：演示如何通过 seric-plugin-api 扩展丝线编辑器

use seric_core::{
    Animation, BoneData, BonePose, BoneTrack, Curve, KeyframeF32, KeyframeVec2, compile_skeleton,
    from_json_str, to_json_string,
};
use seric_plugin_api::{
    PluginAction, PluginManifest, PluginRequest, PluginResponse, PluginUiMount, PluginUiNode,
    PluginUiOp, PluginUiPanel, SandboxPreset, SericPlugin, TutorialChapter, TutorialDemo,
    TutorialDifficulty, TutorialGoal, TutorialStep, export_seric_plugin,
};

#[derive(Default)]
pub struct SampleUtilityPlugin;

impl SericPlugin for SampleUtilityPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "seric.official.sample".to_string(),
            name: "官方示范工具集 / Sample Toolkit".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            author: "Seric Team".to_string(),
            description: "演示读写工程数据：生成悬浮动画、镜像骨骼与骨架性能体检".to_string(),
            actions: vec![
                PluginAction {
                    id: "add_float_anim".to_string(),
                    label_zh: "生成悬浮律动动画".to_string(),
                    label_en: "Generate Float Animation".to_string(),
                    description: "自动新增一段 2 秒平滑起伏悬浮动画".to_string(),
                },
                PluginAction {
                    id: "mirror_bone".to_string(),
                    label_zh: "镜像复制选中骨骼".to_string(),
                    label_en: "Mirror Selected Bone".to_string(),
                    description: "按 Y 轴水平镜像复制当前选中的非根骨骼".to_string(),
                },
                PluginAction {
                    id: "audit_report".to_string(),
                    label_zh: "资产性能体检".to_string(),
                    label_en: "Run Asset Audit".to_string(),
                    description: "统计当前工程骨骼、插槽、关键帧与外部贴图数量".to_string(),
                },
                PluginAction {
                    id: "open_toolkit_window".to_string(),
                    label_zh: "打开示范浮窗工具箱".to_string(),
                    label_en: "Open Sample UI Window".to_string(),
                    description: "演示通过插件 UI API 动态创建独立交互浮窗".to_string(),
                },
            ],
            ui_panels: vec![PluginUiPanel {
                id: "sample_bone_helper".to_string(),
                title: "示范插件 · 骨骼快调".to_string(),
                mount: PluginUiMount::PropertiesBone,
                open: true,
                width: None,
                height: None,
                widgets: vec![
                    PluginUiNode::slider("step_deg", "旋转步进", -90.0, 90.0, 15.0),
                    PluginUiNode::row(vec![
                        PluginUiNode::icon_button("rotate_step", "应用旋转", "rotate"),
                        PluginUiNode::icon_button("mirror_bone", "镜像骨骼", "copy"),
                    ]),
                ],
            }],
            tutorials: vec![TutorialChapter {
                id: "plugin.sample.quickstart".to_string(),
                category: "插件扩展课程".to_string(),
                difficulty: TutorialDifficulty::Intermediate,
                order: 90,
                icon: Some("plugin".to_string()),
                title: "示范插件：用扩展面板快调骨骼".to_string(),
                summary: "由示例插件自动注册的练习章节，看看插件怎么把自定义面板挂进编辑器并附带教学。".to_string(),
                sandbox: SandboxPreset::HumanoidIk,
                steps: vec![
                    TutorialStep {
                        id: "open_bone_tab".to_string(),
                        title: "找到插件挂到骨骼面板里的控件".to_string(),
                        instruction: "点右侧属性栏里的「骨骼」页签，往下滚一点就能看到示范插件追加的旋转滑条和快捷按钮。".to_string(),
                        hint: Some("插件可以把控件挂到骨骼、图像、IK、物理面板，也可以自己弹独立浮窗。".to_string()),
                        shortcut: None,
                        highlight_target: Some("prop_tab_bone".to_string()),
                        demo: Some(TutorialDemo::ClickTarget),
                        goal: TutorialGoal::OpenPropertyTab { tab: "bone".to_string() },
                        cheer: "找到了，插件控件就稳稳嵌在属性面板底下。".to_string(),
                    },
                    TutorialStep {
                        id: "rotate_bone".to_string(),
                        title: "用插件按钮或旋转工具转一下骨骼".to_string(),
                        instruction: "点一下插件里的「应用旋转」按钮，或者按 R 键转动当前选中的骨骼。".to_string(),
                        hint: Some("按 R 在画布拖，或者点底部旋转步进按钮都可以。".to_string()),
                        shortcut: Some("R".to_string()),
                        highlight_target: Some("viewport_canvas".to_string()),
                        demo: Some(TutorialDemo::DragRotate),
                        goal: TutorialGoal::BoneTransformed { channel: Some("rotate".to_string()) },
                        cheer: "漂亮，插件功能和原生工具配合得很顺手。".to_string(),
                    },
                ],
                complete_cheer: "示例插件课程完成。以后装了新插件，作者附带的上手教程也会自动出现在目录里。".to_string(),
            }],
        }
    }

    fn execute(&self, req: &PluginRequest) -> PluginResponse {
        let mut skeleton = match from_json_str(&req.project_json) {
            Ok(s) => s,
            Err(err) => return PluginResponse::err(format!("解析工程失败: {err}")),
        };
        let is_en = req.locale.starts_with("en");

        match req.action_id.as_str() {
            "add_float_anim" => {
                let target_bone = req.selected_bone.min(skeleton.bones.len().saturating_sub(1));
                let ease = Curve::EASE_IN_OUT;
                let anim_name = if is_en {
                    format!("Plugin_Float_{}", skeleton.animations.len() + 1)
                } else {
                    format!("插件悬浮_{}", skeleton.animations.len() + 1)
                };
                skeleton.animations.push(Animation {
                    name: anim_name.clone(),
                    duration: 2.0,
                    bone_tracks: vec![
                        BoneTrack {
                            bone_index: 0,
                            translate: vec![
                                KeyframeVec2 { time: 0.0, x: 0.0, y: 0.0, curve: ease },
                                KeyframeVec2 { time: 1.0, x: 0.0, y: 24.0, curve: ease },
                                KeyframeVec2 { time: 2.0, x: 0.0, y: 0.0, curve: Curve::Linear },
                            ],
                            ..Default::default()
                        },
                        BoneTrack {
                            bone_index: target_bone,
                            rotate: vec![
                                KeyframeF32 { time: 0.0, value: -10.0, curve: ease },
                                KeyframeF32 { time: 1.0, value: 12.0, curve: ease },
                                KeyframeF32 { time: 2.0, value: -10.0, curve: Curve::Linear },
                            ],
                            ..Default::default()
                        },
                    ],
                    slot_tracks: vec![],
                    deform_tracks: vec![],
                    ik_tracks: vec![],
                    transform_tracks: vec![],
                    path_tracks: vec![],
                    physics_tracks: vec![],
                    draw_order: vec![],
                    events: vec![],
                });
                if let Err(err) = compile_skeleton(&mut skeleton) {
                    return PluginResponse::err(err);
                }
                match to_json_string(&skeleton) {
                    Ok(json) => PluginResponse::updated(
                        if is_en {
                            format!("Created animation '{anim_name}'")
                        } else {
                            format!("已生成动画片段 '{anim_name}'")
                        },
                        json,
                    ),
                    Err(err) => PluginResponse::err(err),
                }
            }
            "mirror_bone" => {
                let idx = req.selected_bone;
                if idx == 0 || idx >= skeleton.bones.len() {
                    return PluginResponse::err(if is_en {
                        "Please select a non-root bone first"
                    } else {
                        "请先选中一根非根骨骼再执行镜像"
                    });
                }
                let src = skeleton.bones[idx].clone();
                let mirrored = BoneData {
                    name: format!("{}_镜像", src.name),
                    parent: src.parent,
                    length: src.length,
                    inherit: src.inherit,
                    setup: BonePose {
                        x: -src.setup.x,
                        y: src.setup.y,
                        rotation: 180.0 - src.setup.rotation,
                        scale_x: src.setup.scale_x,
                        scale_y: src.setup.scale_y,
                        shear_x: -src.setup.shear_x,
                        shear_y: -src.setup.shear_y,
                    },
                    control: src.control.clone(),
                };
                let new_name = mirrored.name.clone();
                skeleton.bones.push(mirrored);
                if let Err(err) = compile_skeleton(&mut skeleton) {
                    return PluginResponse::err(err);
                }
                match to_json_string(&skeleton) {
                    Ok(json) => PluginResponse::updated(
                        if is_en {
                            format!("Mirrored bone '{new_name}'")
                        } else {
                            format!("已镜像生成骨骼 '{new_name}'")
                        },
                        json,
                    ),
                    Err(err) => PluginResponse::err(err),
                }
            }
            "audit_report" => {
                let key_count: usize = skeleton
                    .animations
                    .iter()
                    .flat_map(|a| &a.bone_tracks)
                    .map(|t| t.translate.len() + t.rotate.len() + t.scale.len())
                    .sum();
                let visible_slots = skeleton.slots.iter().filter(|s| s.visible).count();
                let msg = if is_en {
                    format!(
                        "Audit OK | Bones: {}, Slots: {}/{} visible, Anims: {}, Keys: {}, Textures: {}",
                        skeleton.bones.len(),
                        visible_slots,
                        skeleton.slots.len(),
                        skeleton.animations.len(),
                        key_count,
                        skeleton.textures.len()
                    )
                } else {
                    format!(
                        "体检完成 | 骨骼 {}，可见插槽 {}/{}，动画 {}，关键帧总计 {}，外部贴图 {}",
                        skeleton.bones.len(),
                        visible_slots,
                        skeleton.slots.len(),
                        skeleton.animations.len(),
                        key_count,
                        skeleton.textures.len()
                    )
                };
                PluginResponse::info(msg)
            }
            "rotate_step" => {
                let idx = req.selected_bone.min(skeleton.bones.len().saturating_sub(1));
                let deg = req
                    .ui_state
                    .get("step_deg")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(15.0) as f32;
                skeleton.bones[idx].setup.rotation += deg;
                let bname = skeleton.bones[idx].name.clone();
                match to_json_string(&skeleton) {
                    Ok(json) => PluginResponse::updated(
                        format!("已将骨骼 '{bname}' 旋转 {deg:+.1}°"),
                        json,
                    ),
                    Err(err) => PluginResponse::err(err),
                }
            }
            "open_toolkit_window" => {
                let win = PluginUiPanel {
                    id: "sample_float_toolkit".to_string(),
                    title: "示范插件 · 交互工具箱".to_string(),
                    mount: PluginUiMount::FloatingWindow,
                    open: true,
                    width: Some(300.0),
                    height: Some(220.0),
                    widgets: vec![
                        PluginUiNode::muted_label("此窗口由插件通过 PluginUiOp 动态创建"),
                        PluginUiNode::slider("step_deg", "骨骼旋转角", -180.0, 180.0, 15.0),
                        PluginUiNode::row(vec![
                            PluginUiNode::icon_button("rotate_step", "应用旋转", "rotate"),
                            PluginUiNode::icon_button("add_float_anim", "悬浮动画", "animate"),
                        ]),
                        PluginUiNode::Separator,
                        PluginUiNode::icon_button("audit_report", "执行资产体检", "check"),
                    ],
                };
                PluginResponse::info("已打开示范插件交互工具窗").with_ui_ops(vec![
                    PluginUiOp::UpsertPanel { panel: win },
                ])
            }
            other => PluginResponse::err(format!("未知插件动作: {other}")),
        }
    }
}

export_seric_plugin!(SampleUtilityPlugin);
