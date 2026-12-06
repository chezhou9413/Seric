@tool
extends EditorImportPlugin

# 向项目资源面板注册可实例化的角色场景。
func _get_importer_name() -> String: return "seric.character"
func _get_visible_name() -> String: return "Seric 角色"
func _get_recognized_extensions() -> PackedStringArray: return PackedStringArray(["srb"])
func _get_save_extension() -> String: return "scn"
func _get_resource_type() -> String: return "PackedScene"
func _get_preset_count() -> int: return 1
func _get_preset_name(_i: int) -> String: return "角色"
func _get_import_options(_path: String, _i: int) -> Array[Dictionary]:
	return [{"name": "full_hierarchy", "default_value": false}]
func _get_option_visibility(_path: String, _option: StringName, _options: Dictionary) -> bool: return true
func _get_import_order() -> int: return 1
func _get_priority() -> float: return 1.0

# 验证 SRB，按纹理表顺序绑定相对路径下的 Godot 纹理。
func _import(source: String, save_path: String, opts: Dictionary, _variants: Array[String], _files: Array[String]) -> Error:
	var bytes := FileAccess.get_file_as_bytes(source)
	if bytes.size() < 20 or bytes.decode_u32(0) != 0x425253: return ERR_FILE_UNRECOGNIZED
	var meta_len := bytes.decode_u32(4)
	var meta_raw_len := bytes.decode_u32(12)
	var body_len := bytes.decode_u32(16)
	var total := meta_len + body_len
	if total > bytes.size() - 20 or meta_raw_len == 0 or meta_raw_len > 67108864: return ERR_FILE_CORRUPT
	var checksum := 2166136261
	for i in range(20, 20 + total):
		checksum = ((checksum ^ bytes[i]) * 16777619) & 0xffffffff
	if checksum != bytes.decode_u32(8): return ERR_FILE_CORRUPT
	var meta_raw := bytes.slice(20, 20 + meta_len).decompress(meta_raw_len, FileAccess.COMPRESSION_DEFLATE)
	if meta_raw.size() != meta_raw_len: return ERR_FILE_CORRUPT
	var data = JSON.parse_string(meta_raw.get_string_from_utf8())
	if not data is Dictionary or not data.has_all(["textures", "bones", "slots", "animations", "skins", "update_order"]):
		return ERR_FILE_CORRUPT
	var textures: Array[Texture2D] = []
	for page in data.textures:
		var relative := str(page.path).replace("\\", "/")
		if relative.is_absolute_path(): return ERR_FILE_BAD_PATH
		var path := source.get_base_dir().path_join(relative).simplify_path()
		if not ResourceLoader.exists(path) and FileAccess.file_exists(path):
			append_import_external_resource(path)
		var tex := ResourceLoader.load(path, "Texture2D") as Texture2D
		if tex == null:
			push_error("Seric 图集缺失：" + path)
			return ERR_FILE_MISSING_DEPENDENCIES
		textures.append(tex)
	var root := preload("character.gd").new()
	root.name = source.get_file().get_basename().validate_node_name()
	root.srb_bytes = bytes
	var player := SericNode2D.new()
	player.name = "Player"
	root.add_child(player)
	player.owner = root
	player.atlas_textures = textures
	var full := bool(opts.get("full_hierarchy", false))
	var holder := _node(root, root, "Bones") if full else null
	var bones: Array[Node2D] = []
	bones.resize(data.bones.size())
	if full: root.bone_paths.resize(data.bones.size())
	root.bone_names.resize(data.bones.size())
	root.update_order = PackedInt32Array(data.update_order)
	for i in root.update_order:
		var b: Dictionary = data.bones[i]
		if full:
			var parent: Node2D = holder if b.parent == null else bones[int(b.parent)]
			bones[i] = _node(root, parent, b.name)
			root.bone_paths[i] = root.get_path_to(bones[i])
		root.bone_names[i] = b.name
	for s in data.slots:
		root.slot_names.append(s.name)
		root.slot_bones.append(int(s.bone_index))
		if full: root.slot_paths.append(root.get_path_to(_node(root, bones[int(s.bone_index)], "Slot · " + str(s.name))))
	for a in data.animations: root.animation_names.append(a.name)
	for s in data.skins: root.skin_names.append(s.name)
	var scene := PackedScene.new()
	var err := scene.pack(root)
	root.free()
	return ResourceSaver.save(scene, save_path + ".scn") if err == OK else err

# 引擎节点使用合法名称，脚本索引保留原工程的名称。
func _node(root: Node, parent: Node, display_name: String) -> Node2D:
	var node := Node2D.new()
	node.name = display_name.validate_node_name()
	parent.add_child(node, true)
	node.owner = root
	return node
