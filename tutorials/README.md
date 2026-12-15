# Seric 配置化交互教程开发指南

编辑器从 UTF-8 JSON 文件或插件清单读取教程章节。步骤可以使用现有的工具、沙箱和交互事件。

## 两种扩展方式

1. **外部教程包**：在「交互教程中心」点 **打开教程目录**，将 JSON 文件放入打开的目录，再点 **刷新课程列表**。随编辑器发行的官方课程由同目录下的 `official.txt` 列出。
2. **插件内置教程**：在插件 `plugin.json`（或 Rust `PluginManifest.tutorials`）中添加 `"tutorials": [ ... ]` 章节数组，加载插件时自动合并到教程中心。

## 配置文件结构（`tutorials/my_course.json`）

```json
{
  "pack_id": "community.my_course",
  "name": "我的特效小课堂",
  "author": "Author",
  "version": "0.0.1",
  "chapters": [
    {
      "id": "my_ch_01",
      "category": "进阶技巧",
      "difficulty": "intermediate",
      "order": 100,
      "icon": "physics",
      "title": "3 分钟学会披风飘动",
      "summary": "用沙箱演练披风弹簧物理与微风参数。",
      "sandbox": "physics_portrait",
      "complete_cheer": "太帅了！披风猎猎作响，主角光环拉满！",
      "steps": [
        {
          "id": "step_1",
          "title": "打开物理编辑面板",
          "instruction": "按 {OpenPhysicsPanel} 或点击右侧属性栏的「物理」页签。",
          "hint": "也可以从顶栏「视图 → 物理编辑面板」进入。",
          "shortcut": "{OpenPhysicsPanel}",
          "highlight_target": "prop_tab_physics",
          "goal": { "type": "open_property_tab", "tab": "physics" },
          "cheer": "精准直达！风场控制台已经向你敞开 🌪️"
        }
      ]
    }
  ]
}
```

## 可用沙箱预设（`sandbox`）

- `none` 在当前工程的练习副本上操作。
- `blank` 提供 root、body、悬浮小机器人的贴图和一段 Idle 动画。
- `humanoid_ik` 用背着小包的机器人偶演示双足 IK，可切换待机、行走和奔跑。
- `ik_rigging` 保留双足角色的腿和目标骨，供学员手动绑定 IK。
- `physics_portrait` 演示点头、摆臂和掌上飞行器的动作。两侧线缆各有三节骨骼。
- `ribbon_rigging` 只用动画带动风向袋的袋口，中段和末端由学员添加弹簧。
- `mesh_practice` 提供已绑定三节骨链的风向袋，可练习网格变形。
- `skinning_practice` 保留风向袋的网格和骨骼，供学员刷涂权重。
- `pro_studio` 可叠加「天线」和「红色外壳」两套皮肤，练习链接网格、碰撞框、挂点、绘制顺序组与属性驱动。
- `demo_full` 提供练习机器人的挥斩动作、披风和光刃特效，可练习状态机。
- `sword_effects` 保留挥剑动作并隐藏示例剑光，适合从空白效果开始练习粒子与刀光。
- `retarget_lab` 同时放置「跃起挥斩」源骨架和「双足行走与奔跑」目标骨架，供跨骨架重定向练习。

重置练习会重建沙箱并回到本章第一步。退出时可以还原原工程，选择留在练习工程后也可以从顶栏点「返回原工程」。

## 可用自动检测目标（`goal.type`）

- `click_next` / `enter_editor`
- `select_tool` (`tool`: `select` | `move` | `rotate` | `scale`)
- `switch_work_mode` (`mode`: `setup` | `animate` | `mesh_edit` | `weight_paint`)
- `open_property_tab` (`tab`: `bone` | `slot` | `ik` | `physics` | `rig` | `curve`)
- `select_different_bone` / `bone_selected` / `bone_count_increased`
- `bone_transformed` (`channel`: 可选 `translate` | `rotate` | `scale`)
- `bone_pose_keyed` 在学员写入或覆盖骨骼关键帧后完成。键盘变换需要先确认。
- `bone_position_keys` 的 `bone` 指定骨骼，`count` 指定位移帧的不同时间数。X、Y 分轴在同一时间计为一帧。可选的 `time` 要求学员在指定秒数为这根骨骼实际写帧。
- `path_position_key` 用 `time` 指定秒数，用 `min` 和 `max` 指定路径进度范围，学员在该时刻写入范围内的进度后完成。
- `keyframe_count_increased` / `toggle_playback` / `open_curve_editor` / `toggle_onion_skin`
- `effect_created` 要求在 `bone` 指定的骨骼上新建特效，`preset` 可填 `sparks` 或 `sword_slash`。
- `play_current_clip` 要求播放进入该步骤时所选的动作，适合验证刚打帧或迁移的片段。
- `effect_key` 在选中的特效插槽写入指定关键帧。`action` 可填 `stop_emission`、`burst`、`start_trail` 或 `cut_trail`，`time` 以秒计。
- `camera_adjusted` / `toggle_grid_or_wireframe`
- `mesh_modified` / `brush_bone` / `weight_painted`
- `constraint_count_increased` (`kind`: 可选 `ik` | `path` | `physics`) / `ik_bound` / `physics_on_bone` / `physics_parameter`
- `open_popup` (`popup`: `export` | `preferences` | `projects` | `texture_tool` | `diagnostics` | `curve` | `lipsync` | `blend_pad` | `state_machine` | `retarget`)
- `undo_triggered` / `action_event` (`event`: 自定义事件名)

插件课程可以用 `plugin_action:插件ID:动作ID` 等待本插件的动作成功完成，配合 `plugin_panel_bone`、`plugin_floating_window` 或 `topbar_plugins` 定位操作入口。

步骤说明、提示和键帽都可使用动作占位符，例如 `{PlayPause}`、`{ToolRotate}` 和 `{OpenPhysicsPanel}`。编辑器会显示用户当前的键位。需要学员实际完成编辑时，选择对应的动作事件。例如，`deform_key_created` 检查变形关键帧写入，`blend_pad_center_captured` 检查中心姿态录制，`retarget_applied` 检查是否成功迁移动作。

## 可用焦点聚焦目标（`highlight_target`）

支持精准按钮级与区域级聚焦（找不到具体按钮时会自动回退到所属区域）：

- 顶栏菜单与工具入口：`topbar_file` · `topbar_edit` · `topbar_tools` · `btn_open_blend_pad` · `btn_open_state_machine` · `btn_open_retarget`
- 模式切换：`topbar_modes` · `mode_setup` · `mode_animate` · `mode_mesh` · `mode_weight`
- 顶栏常用入口：`topbar_utils` · `btn_projects` · `btn_curve` · `btn_texture_tool` · `btn_diagnostics` · `btn_export` · `btn_preferences`
- 视口与工具条：`viewport_canvas` · `viewport_t_panel` · `tool_select` · `tool_move` · `tool_rotate` · `tool_scale` · `btn_add_bone` · `viewport_overlays` · `btn_grid` · `btn_wireframe` · `btn_onion_skin`
- 右侧面板：`outliner_panel` · `btn_scene_dup` · `btn_key_draw_order` · `properties_rail` · `prop_tab_bone` · `prop_tab_slot` · `prop_tab_ik` · `prop_tab_physics` · `prop_tab_rig` · `prop_tab_curve` · `btn_create_ik` · `manual_ik` · `single_physics` · `btn_add_bbox` · `btn_add_point`
- 时间轴：`timeline_bar` · `timeline_play` · `btn_add_audio`

## 可选动画示范类型（`demo`）

操作步骤省略 `demo` 时会按目标匹配示范。阅读步骤使用 `click_next`，省略 `demo` 即可让学员自行观察并确认。可选类型如下。

`click_target` · `pan_zoom` · `select_bone` · `add_bone` · `undo` · `drag_move` · `drag_rotate` · `drag_scale` · `scrub_and_key` · `play_anim` · `onion_skin` · `mesh_edit` · `wireframe_toggle` · `weight_paint` · `physics_wind` · `create_ik`
