// 官方示范插件：演示如何通过 seric-plugin-api 扩展丝线编辑器

use seric_core::{
    Animation, BoneTrack, Curve, KeyframeF32, KeyframeVec2, compile_skeleton, from_json_str,
    to_json_string,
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
            description: "演示读写工程数据：生成悬浮动画与骨架性能体检".to_string(),
            actions: vec![
                PluginAction {
                    id: "add_float_anim".to_string(),
                    label_zh: "生成悬浮律动动画".to_string(),
                    label_en: "Generate Float Animation".to_string(),
                    description: "自动新增一段 2 秒平滑起伏悬浮动画".to_string(),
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
                        PluginUiNode::icon_button("audit_report", "资产体检", "check"),
                    ]),
                ],
            }],
            tutorials: vec![TutorialChapter {
                id: "plugin.sample.quickstart".to_string(),
                category: "插件扩展课程".to_string(),
                difficulty: TutorialDifficulty::Intermediate,
                order: 90,
                icon: Some("plugin".to_string()),
                title: "示范插件：实战扩展面板与插件浮窗".to_string(),
                summary: "由官方示范插件自动注册的实战章节：亲手调用插件嵌入式面板、独立交互浮窗与一键动画生成。".to_string(),
                sandbox: SandboxPreset::HumanoidIk,
                steps: vec![
                    TutorialStep {
                        id: "open_bone_tab".to_string(),
                        title: "第一步：打开「骨骼」页签找到插件面板".to_string(),
                        instruction: "点右侧属性栏左缘竖排图标里的「骨骼」页签，向下滚动到底部就能看到「示范插件 · 骨骼快调」卡片。".to_string(),
                        hint: Some("插件可以把自定义控件直接挂进骨骼、图像、IK、物理等属性页，与原生控件无缝融合。".to_string()),
                        shortcut: None,
                        highlight_target: Some("prop_tab_bone".to_string()),
                        demo: Some(TutorialDemo::ClickTarget),
                        goal: TutorialGoal::OpenPropertyTab { tab: "bone".to_string() },
                        cheer: "已切到骨骼页签，向下滚即可看到插件嵌入的快调面板。".to_string(),
                    },
                    TutorialStep {
                        id: "run_plugin_rotate".to_string(),
                        title: "第二步：用插件面板的「应用旋转」按钮".to_string(),
                        instruction: "在右侧骨骼页签底部找到「示范插件 · 骨骼快调」，可先拖动「旋转步进」滑条，再点击插件按钮「应用旋转」直接转动当前骨骼。".to_string(),
                        hint: Some("按 {Undo} 可以撤销刚完成的编辑。".to_string()),
                        shortcut: None,
                        highlight_target: Some("plugin_panel_bone".to_string()),
                        demo: Some(TutorialDemo::ClickTarget),
                        goal: TutorialGoal::ActionEvent { event: "plugin_action:seric.official.sample:rotate_step".to_string() },
                        cheer: "插件成功旋转了当前骨骼，并自动记入撤销历史。".to_string(),
                    },
                    TutorialStep {
                        id: "open_plugin_toolkit".to_string(),
                        title: "第三步：从「插件」菜单打开独立浮窗".to_string(),
                        instruction: "点顶栏左上角的「插件 → 官方示范工具集 / Sample Toolkit → 打开示范浮窗工具箱」，弹出插件动态创建的悬浮窗口。".to_string(),
                        hint: Some("插件既可以嵌在属性栏里，也可以通过 PluginUiOp 随时弹出自己的独立交互浮窗。".to_string()),
                        shortcut: None,
                        highlight_target: Some("topbar_plugins".to_string()),
                        demo: Some(TutorialDemo::ClickTarget),
                        goal: TutorialGoal::ActionEvent { event: "plugin_action:seric.official.sample:open_toolkit_window".to_string() },
                        cheer: "插件独立浮窗已弹出。".to_string(),
                    },
                    TutorialStep {
                        id: "run_plugin_anim".to_string(),
                        title: "第四步：在插件浮窗一键生成动画".to_string(),
                        instruction: "在刚弹出的「示范插件 · 交互工具箱」浮窗里点击「悬浮动画」，让插件自动为当前角色生成一段 2 秒起伏动画（也可顺手点「执行资产体检」看统计）。".to_string(),
                        hint: Some("点播放或按 {PlayPause}".to_string()),
                        shortcut: None,
                        highlight_target: Some("plugin_floating_window".to_string()),
                        demo: Some(TutorialDemo::ClickTarget),
                        goal: TutorialGoal::ActionEvent { event: "plugin_action:seric.official.sample:add_float_anim".to_string() },
                        cheer: "插件已自动生成新的悬浮律动动画片段！".to_string(),
                    },
                ],
                complete_cheer: "示范插件实战完成！以后安装第三方或自制插件，都会按同样方式出现在属性页与「插件」菜单中。".to_string(),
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
                    particle_tracks: vec![],
                    trail_tracks: vec![],
                    blend_pad_tracks: vec![],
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
