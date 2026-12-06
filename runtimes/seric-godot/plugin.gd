@tool
extends EditorPlugin

var importer := preload("srb_importer.gd").new()
const Character = preload("character.gd")
var actor: Character
var bar := HBoxContainer.new()
var tool := Button.new()
var search := LineEdit.new()
var layers := MenuButton.new()
var overlap := PackedStringArray()
var pressed := false
var press_at := Vector2.ZERO

# 注册 SRB 场景导入器。
func _enter_tree() -> void:
	add_import_plugin(importer)
	tool.text = "部件点选"
	tool.toggle_mode = true
	tool.tooltip_text = "单击图像选中部件，Shift 单击切换重叠图层"
	search.placeholder_text = "搜索插槽"
	search.custom_minimum_size.x = 130
	layers.text = "插槽"
	bar.add_child(tool)
	bar.add_child(search)
	bar.add_child(layers)
	add_control_to_container(CONTAINER_CANVAS_EDITOR_MENU, bar)
	bar.hide()
	layers.about_to_popup.connect(_fill_menu)
	layers.get_popup().id_pressed.connect(_choose)
	search.text_submitted.connect(_search)
	tool.toggled.connect(_toggle)

# 停用插件时撤销导入器注册。
func _exit_tree() -> void:
	remove_import_plugin(importer)
	remove_control_from_container(CONTAINER_CANVAS_EDITOR_MENU, bar)
	bar.free()

# 普通画布工具只在选中角色且打开点选时接管点击。
func _handles(object: Object) -> bool: return object is Character

# 切换角色时恢复旧角色的原色。
func _edit(object: Object) -> void:
	if is_instance_valid(actor) and actor.is_node_ready(): actor.highlight_slot("")
	actor = object as Character
	overlap.clear()
	search.clear()
	layers.text = "插槽"
	pressed = false

# 角色取消选中后隐藏工具条。
func _make_visible(visible: bool) -> void:
	bar.visible = visible
	if not visible:
		tool.button_pressed = false
		if is_instance_valid(actor) and actor.is_node_ready(): actor.highlight_slot("")

# 退出点选后恢复整图，保留编辑器的原生拖动工具。
func _toggle(active: bool) -> void:
	pressed = false
	if not active: _select("")

# 菜单默认列出点击处的重叠图层，输入文字后可搜索整个角色。
func _fill_menu() -> void:
	var menu := layers.get_popup()
	menu.clear()
	if not is_instance_valid(actor): return
	var filter := search.text.strip_edges()
	var names := overlap if filter.is_empty() and not overlap.is_empty() else actor.slot_names
	for name in names:
		if filter.is_empty() or name.containsn(filter):
			menu.add_item(name)

# 从菜单的实际文本解析插槽，保留角色原名。
func _choose(id: int) -> void:
	var menu := layers.get_popup()
	_select(menu.get_item_text(menu.get_item_index(id)))

# 完整匹配直接选中，部分匹配打开搜索结果。
func _search(term: String) -> void:
	if is_instance_valid(actor) and actor.slot_names.has(term): _select(term)
	else: layers.show_popup()

# 让插槽在角色图上高亮，并在工具条显示名称。
func _select(slot: String) -> void:
	if is_instance_valid(actor) and actor.is_node_ready() and actor.highlight_slot(slot):
		layers.text = slot if not slot.is_empty() else "插槽"

# 画布变换包含编辑器平移、缩放及角色自身的全部父级变换。
func _forward_canvas_gui_input(event: InputEvent) -> bool:
	if not tool.button_pressed or not is_instance_valid(actor) or not actor.is_node_ready(): return false
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			press_at = event.position
			pressed = true
			return true
		if not pressed: return false
		pressed = false
		if press_at.distance_to(event.position) > 4.0: return true
		var local: Vector2 = actor.get_global_transform_with_canvas().affine_inverse() * event.position
		overlap = actor.pick_slots(local)
		var i := 0
		if event.shift_pressed and not overlap.is_empty():
			i = (overlap.find(actor.highlighted_slot) + 1) % overlap.size()
		search.clear()
		_select("" if overlap.is_empty() else overlap[i])
		return true
	return false
