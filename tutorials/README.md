# Seric 配置化交互教程开发指南

丝线（Seric）的交互式教程完全数据驱动并与编辑器核心解耦。无论你是社区创作者、团队导师还是插件开发者，只需编写一份 UTF-8 `.json` 配置文件即可为编辑器新增全新交互关卡与安全沙箱，无需修改一行 Rust 代码。

## 两种扩展方式

1. **外部教程包**：将 `*.json` 放入 `tutorials/` 目录，在编辑器「交互教程中心」点击 **热重载** 即可出现。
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
          "instruction": "按 F4 或点击右侧属性栏的「物理」图标。",
          "hint": "也可以从顶栏「视图 → 物理编辑面板」进入。",
          "shortcut": "F4",
          "highlight_target": "properties_rail",
          "goal": { "type": "open_property_tab", "tab": "physics" },
          "cheer": "精准直达！风场控制台已经向你敞开 🌪️"
        }
      ]
    }
  ]
}
```

## 可用沙箱预设（`sandbox`）

- `none`：保持当前工程不变
- `blank`：空白自由画布
- `humanoid_ik`：双足角色 2-Bone IK 骨架
- `ik_rigging`：双骨链手动绑定 IK 练习骨架
- `physics_portrait`：二次元双侧三节物理飘带立绘
- `ribbon_rigging`：多节丝带建骨与弹簧物理挂载练习
- `mesh_practice`：可细分软体网格 + 3 骨蒙皮练习
- `skinning_practice`：网格柔性蒙皮与多骨权重过渡刷涂练习
- `pro_studio`：双皮肤叠加、跨插槽链接网格、碰撞框、挂点、绘制顺序组与通用属性驱动演示
- `demo_full`：丝线灵偶完整动作演示

## 可用自动检测目标（`goal.type`）

- `click_next` / `enter_editor`
- `select_tool` (`tool`: `select` | `move` | `rotate` | `scale`)
- `switch_work_mode` (`mode`: `setup` | `animate` | `mesh_edit` | `weight_paint`)
- `open_property_tab` (`tab`: `bone` | `slot` | `ik` | `physics` | `rig` | `curve`)
- `select_different_bone` / `bone_selected` / `bone_count_increased`
- `bone_transformed` (`channel`: 可选 `translate` | `rotate` | `scale`)
- `bone_position_keys` / `keyframe_count_increased` / `toggle_playback` / `open_curve_editor` / `toggle_onion_skin`
- `camera_adjusted` / `toggle_grid_or_wireframe`
- `mesh_modified` / `brush_bone` / `weight_painted`
- `constraint_count_increased` (`kind`: 可选 `ik` | `physics`) / `ik_bound` / `physics_on_bone` / `physics_parameter`
- `open_popup` (`popup`: `export` | `preferences` | `projects` | `texture_tool` | `diagnostics` | `curve`)
- `undo_triggered` / `action_event` (`event`: 自定义事件名)

## 可用焦点聚焦目标（`highlight_target`）

支持精准按钮级与区域级聚焦（找不到具体按钮时会自动回退到所属区域）：

- 顶栏菜单：`topbar_file` · `topbar_edit`
- 模式切换：`topbar_modes` · `mode_setup` · `mode_animate` · `mode_mesh` · `mode_weight`
- 顶栏常用入口：`topbar_utils` · `btn_projects` · `btn_curve` · `btn_texture_tool` · `btn_diagnostics` · `btn_export` · `btn_preferences`
- 视口与工具条：`viewport_canvas` · `viewport_t_panel` · `tool_select` · `tool_move` · `tool_rotate` · `tool_scale` · `btn_add_bone` · `viewport_overlays` · `btn_grid` · `btn_wireframe` · `btn_onion_skin`
- 右侧面板：`outliner_panel` · `btn_scene_dup` · `btn_key_draw_order` · `properties_rail` · `prop_tab_bone` · `prop_tab_slot` · `prop_tab_ik` · `prop_tab_physics` · `prop_tab_rig` · `prop_tab_curve` · `btn_create_ik` · `manual_ik` · `single_physics` · `btn_add_bbox` · `btn_add_point`
- 时间轴：`timeline_bar` · `timeline_play` · `btn_add_audio`

## 可选动画示范类型（`demo`）

省略时会按 `goal` 自动匹配，也可显式指定：

`click_target` · `pan_zoom` · `select_bone` · `add_bone` · `undo` · `drag_move` · `drag_rotate` · `drag_scale` · `scrub_and_key` · `play_anim` · `onion_skin` · `mesh_edit` · `wireframe_toggle` · `weight_paint` · `physics_wind` · `create_ik`
