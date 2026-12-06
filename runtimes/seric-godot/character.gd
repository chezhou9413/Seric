@tool
extends Node2D

@export_storage var srb_bytes: PackedByteArray
@export_storage var bone_paths: Array[NodePath] = []
@export_storage var slot_paths: Array[NodePath] = []
@export_storage var bone_names: PackedStringArray
@export_storage var slot_names: PackedStringArray
@export_storage var slot_bones: PackedInt32Array
@export_storage var animation_names: PackedStringArray
@export_storage var skin_names: PackedStringArray
@export_storage var update_order: PackedInt32Array
var mounts: Array[Node2D] = []
var followers: Dictionary = {}
var highlighted_slot := ""
signal slot_selected(slot_name: String)
signal seric_event(event_name: String)
@onready var player: SericNode2D = $Player

# 场景实例使用内嵌骨架与导入时选定的图集，编辑器只展示首帧。
func _ready() -> void:
	if not player.load_srb_bytes(srb_bytes):
		return
	for path in bone_paths:
		mounts.append(get_node(path))
	_sync_mounts()
	if Engine.is_editor_hint():
		player.set_process(false)
	player.pose_updated.connect(_sync_mounts)
	player.seric_event.connect(func(event_name: String): seric_event.emit(event_name))

# 父节点先更新，保留运行时的镜像和斜切。
func _sync_mounts() -> void:
	if not mounts.is_empty():
		for i in update_order:
			mounts[i].global_transform = player.global_transform * player.get_bone_transform(i)
	for key in followers.keys():
		var entry: Dictionary = followers[key]
		if is_instance_valid(entry.node):
			entry.node.transform = player.transform * player.get_bone_transform(entry.bone)
		else:
			followers.erase(key)

# 按角色工程的动作名播放。
func play_animation(clip: String, looping := true, mix := 0.2, track := 0, alpha := 1.0) -> bool:
	var i := animation_names.find(clip)
	if i < 0: return false
	return player.set_track(track, i, looping, alpha, mix)

# 只有每个名称都存在时才切换装扮。
func set_skins(names: PackedStringArray) -> bool:
	var ids := PackedInt32Array()
	for skin in names:
		var i := skin_names.find(skin)
		if i < 0: return false
		ids.append(i)
	player.set_skins(ids)
	return true

# 通过导出时的插槽原名取得挂接节点。
func find_slot(slot: String) -> Node2D:
	var i := slot_names.find(slot)
	if i < 0: return null
	return get_node(slot_paths[i]) if not slot_paths.is_empty() else _follower("Slot · " + slot, slot_bones[i])

# 获取可挂接的骨骼，紧凑模式仅创建用到的节点。
func find_bone(bone: String) -> Node2D:
	var i := bone_names.find(bone)
	if i < 0: return null
	return mounts[i] if not mounts.is_empty() else _follower("Bone · " + bone, i)

# 动态挂点的完整仿射矩阵由每次姿态更新同步。
func _follower(key: String, bone: int) -> Node2D:
	if followers.has(key) and is_instance_valid(followers[key].node): return followers[key].node
	var node := Node2D.new()
	node.name = key.validate_node_name()
	add_child(node, true)
	node.transform = player.transform * player.get_bone_transform(bone)
	followers[key] = {"node": node, "bone": bone}
	return node

# 输入角色局部坐标，返回从前到后的插槽原名。
func pick_slots(local_point: Vector2) -> PackedStringArray:
	var result := PackedStringArray()
	for i in player.pick_slots(player.transform.affine_inverse() * local_point):
		result.append(slot_names[i])
	return result

# 传空字符串清除选择，未知名称保留当前高亮。
func highlight_slot(slot: String) -> bool:
	var i := -1 if slot.is_empty() else slot_names.find(slot)
	if i < 0 and not slot.is_empty(): return false
	if not player.highlight_slot(i): return false
	if highlighted_slot != slot:
		highlighted_slot = slot
		slot_selected.emit(slot)
	return true

# 关闭指定动作轨道。
func clear_track(track: int) -> bool: return player.set_track(track, -1, false, 1.0, 0.0)

# 跳转主轨道并刷新画面与挂点。
func seek(seconds: float) -> void: player.seek(seconds)

# 设置物理约束的风力偏移和重力倍数。
func set_physics(enabled: bool, wind := 0.0, gravity := 1.0) -> void: player.set_physics(enabled, wind, gravity)

# 清除角色瞬移前的物理状态。
func reset_physics() -> void: player.reset_physics()
