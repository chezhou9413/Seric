# Godot 4.3 角色导入

将含有当前平台 GDExtension 和原生库的整个目录复制到 `res://addons/seric/`。在 **Project Settings → Plugins** 启用 **Seric 角色导入**。在丝线导出“引擎角色包”，把导出目录整体放到 Godot 工程中。

0.0.3 SDK 内的 Godot 扩展提供 Windows x64、Linux x86_64 和 Linux ARM64 二进制。macOS 提供双架构 Seric 原生核心。在装有 Xcode 命令行工具、Python 3 和 SCons 的 Mac 上，从 SDK 根目录执行以下命令可构建 Apple Silicon 的 Godot 扩展。将 godot-cpp 参数替换成 Godot 4.3 对应的 godot-cpp 源码目录。Intel Mac 把两处 arm64 都改为 x86_64。

```sh
python3 seric-godot/build_unix.py --godot-cpp /path/to/godot-cpp-4.3 \
  --ffi native/macos-universal/libseric_ffi.dylib --out seric-godot/bin/macos-arm64 --arch arm64
```

将文件系统里的 `.srb` 拖进二维场景，或用 `preload("res://characters/Demo/Demo.srb").instantiate()` 创建实例。导入场景保存骨架字节和图集引用，打包 PCK 时会一并带上。默认按名称创建所需的挂点。在 Import 面板启用 **Full Hierarchy** 并重新导入，可生成完整的 Bones 节点树。

```gdscript
func _ready() -> void:
    var actor = $Demo
    actor.play_animation("跃起挥斩", false, 0.15)
    actor.seric_event.connect(_on_character_event)
    var mount = actor.find_slot("剑柄")
    if mount != null:
        mount.add_child(preload("res://equipment.tscn").instantiate())

func _on_character_event(event_name: String) -> void:
    print(event_name)
```

角色的 `animation_names`、`skin_names`、`bone_names` 和 `slot_names` 保留导出原名。`set_skins(PackedStringArray(["素体", "外衣"]))` 按顺序叠加皮肤。任一名称不存在则返回 false。访问插槽自身的 Point 或碰撞框附件时，可对 `Player` 调用 `get_point_world` 或 `hit_test_bounding_box_world`。

## 二维编辑器点选

在场景树选中角色根节点，点击二维视图工具栏的 **部件点选**。单击图像查看最前插槽，Shift 单击切换重叠图层。名称菜单显示此处所有候选；输入文字后通过菜单搜索整个角色。点击空白、关闭工具或切换角色可清除高亮。工具使用 Godot 画布的缩放与平移。[Godot 4.3 EditorPlugin](https://docs.godotengine.org/en/4.3/classes/class_editorplugin.html)

## GDScript API

| 根节点调用 | 结果 |
| --- | --- |
| `play_animation(name, looping, mix, track, alpha)`、`clear_track(track)` | 主轨为 0，过渡用秒。未知动作或无效轨道返回 false。 |
| `seek(seconds)`、`set_skins(names)` | 立即刷新网格与挂点。空皮肤列表恢复默认附件。 |
| `find_slot(name)`、`find_bone(name)` | 返回可挂接的 Node2D 或 null。同名查询复用一个节点，可用 global_transform 读取完整矩阵。 |
| `pick_slots(local_point)` | 参数为角色局部 Godot 坐标，Y 向下；返回从前到后的原始插槽名称，空白返回空数组。 |
| `highlight_slot(name)`、`highlighted_slot` | 传空字符串清除，未知名称返回 false 并保留选择。 |
| `slot_selected`、`seric_event` | 根节点信号分别传递选中插槽名和动画事件名。 |
| `set_physics(enabled,wind,gravity)`、`reset_physics()` | 动态调整物理或清除瞬移前积累的惯性。 |

```gdscript
# 挂在场景控制器上，Demo 是导入的角色实例。
func _unhandled_input(event: InputEvent) -> void:
    if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
        var actor = $Demo
        var hits: PackedStringArray = actor.pick_slots(actor.get_local_mouse_position())
        actor.highlight_slot("" if hits.is_empty() else hits[0])
        if not hits.is_empty(): get_viewport().set_input_as_handled()
```

新版角色包内置图集透明区间。早期 SRB 的命中范围为裁剪和变形后的三角形，可从原工程重新导出角色包取得像素覆盖。
