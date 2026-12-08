// Godot 4 SericNode2D 实现：按 RenderCommand 分批绑定多图集页与混合模式，支持多皮肤叠加、挂点与碰撞框检测

#include "SericNode2D.h"
#include <godot_cpp/classes/file_access.hpp>
#include <godot_cpp/classes/rendering_server.hpp>
#include <godot_cpp/core/class_db.hpp>
#include <godot_cpp/variant/utility_functions.hpp>
#include <algorithm>
#include <cmath>

using namespace godot;

void SericNode2D::_bind_methods() {
    ClassDB::bind_method(D_METHOD("load_srb_file", "res_path"), &SericNode2D::load_srb_file);
    ClassDB::bind_method(D_METHOD("load_srb_bytes", "bytes"), &SericNode2D::load_srb_bytes);
    ClassDB::bind_method(D_METHOD("get_bone_transform", "index"), &SericNode2D::get_bone_transform);
    ClassDB::bind_method(D_METHOD("play_animation", "anim_idx", "loop", "mix_duration"), &SericNode2D::play_animation);
    ClassDB::bind_method(D_METHOD("set_track", "track", "animation", "loop", "alpha", "mix"), &SericNode2D::set_track);
    ClassDB::bind_method(D_METHOD("seek", "seconds"), &SericNode2D::seek);
    ClassDB::bind_method(D_METHOD("set_physics", "enabled", "wind", "gravity"), &SericNode2D::set_physics);
    ClassDB::bind_method(D_METHOD("reset_physics"), &SericNode2D::reset_physics);
    ClassDB::bind_method(D_METHOD("translate_physics", "dx", "dy"), &SericNode2D::translate_physics);
    ClassDB::bind_method(D_METHOD("pick_slots", "local_position"), &SericNode2D::pick_slots);
    ClassDB::bind_method(D_METHOD("highlight_slot", "slot"), &SericNode2D::highlight_slot);
    ClassDB::bind_method(D_METHOD("set_slot_material", "slot_name", "material"), &SericNode2D::set_slot_material);
    ClassDB::bind_method(D_METHOD("set_slot_material_index", "slot_idx", "material"), &SericNode2D::set_slot_material_index);
    ClassDB::bind_method(D_METHOD("clear_slot_materials"), &SericNode2D::clear_slot_materials);
    ClassDB::bind_method(D_METHOD("set_skin", "skin_idx"), &SericNode2D::set_skin);
    ClassDB::bind_method(D_METHOD("set_skins", "skin_indices"), &SericNode2D::set_skins);
    ClassDB::bind_method(D_METHOD("set_atlas_texture", "texture"), &SericNode2D::set_atlas_texture);
    ClassDB::bind_method(D_METHOD("get_atlas_texture"), &SericNode2D::get_atlas_texture);
    ClassDB::bind_method(D_METHOD("set_atlas_textures", "textures"), &SericNode2D::set_atlas_textures);
    ClassDB::bind_method(D_METHOD("get_atlas_textures"), &SericNode2D::get_atlas_textures);
    ClassDB::bind_method(D_METHOD("get_point_world", "slot_idx"), &SericNode2D::get_point_world);
    ClassDB::bind_method(D_METHOD("hit_test_bounding_box", "slot_idx", "local_pos"), &SericNode2D::hit_test_bounding_box);
    ClassDB::bind_method(D_METHOD("hit_test_bounding_box_world", "slot_idx", "world_pos"), &SericNode2D::hit_test_bounding_box_world);
    ADD_PROPERTY(PropertyInfo(Variant::OBJECT, "atlas_texture", PROPERTY_HINT_RESOURCE_TYPE, "Texture2D"), "set_atlas_texture", "get_atlas_texture");
    ADD_PROPERTY(PropertyInfo(Variant::ARRAY, "atlas_textures", PROPERTY_HINT_ARRAY_TYPE, "Texture2D"), "set_atlas_textures", "get_atlas_textures");
    ADD_SIGNAL(MethodInfo("seric_event", PropertyInfo(Variant::STRING, "event_name")));
    ClassDB::bind_method(D_METHOD("runtime_control", "request", "rgba"), &SericNode2D::runtime_control, DEFVAL(PackedByteArray()));
    ClassDB::bind_method(D_METHOD("bind_runtime_page", "page", "texture"), &SericNode2D::bind_runtime_page);
    ClassDB::bind_method(D_METHOD("set_external_clock", "enabled"), &SericNode2D::set_external_clock);
    ClassDB::bind_method(D_METHOD("get_external_clock"), &SericNode2D::get_external_clock);
    ClassDB::bind_method(D_METHOD("set_sample_seconds", "seconds"), &SericNode2D::set_sample_seconds);
    ClassDB::bind_method(D_METHOD("get_sample_seconds"), &SericNode2D::get_sample_seconds);
    ADD_PROPERTY(PropertyInfo(Variant::BOOL, "external_clock"), "set_external_clock", "get_external_clock");
    ADD_PROPERTY(PropertyInfo(Variant::FLOAT, "sample_seconds"), "set_sample_seconds", "get_sample_seconds");
    ADD_SIGNAL(MethodInfo("playback_event", PropertyInfo(Variant::DICTIONARY, "event")));
    ClassDB::bind_method(D_METHOD("sample_track", "track", "animation", "seconds", "alpha"), &SericNode2D::sample_track, DEFVAL(1.0f));
    ClassDB::bind_method(D_METHOD("set_receive_lights", "enabled"), &SericNode2D::set_receive_lights);
    ClassDB::bind_method(D_METHOD("get_receive_lights"), &SericNode2D::get_receive_lights);
    ADD_PROPERTY(PropertyInfo(Variant::BOOL, "receive_lights"), "set_receive_lights", "get_receive_lights");
    ADD_SIGNAL(MethodInfo("pose_updated"));
}

SericNode2D::~SericNode2D() {
    resize_batches(0);
    if (instance) seric_instance_free(instance);
    if (skeleton) seric_skeleton_free(skeleton);
}

bool SericNode2D::load_srb_file(const String& res_path) {
    PackedByteArray bytes = FileAccess::get_file_as_bytes(res_path);
    if (bytes.is_empty()) { UtilityFunctions::push_error("无法读取 Seric 骨架：", res_path); return false; }
    return load_srb_bytes(bytes);
}

//从导入场景内嵌的 SRB 初始化，导出 PCK 后无需打开源文件。
bool SericNode2D::load_srb_bytes(const PackedByteArray& bytes) {
    auto* next = seric_skeleton_load_srb(bytes.ptr(), static_cast<size_t>(bytes.size()));
    if (!next) { UtilityFunctions::push_error("Seric 骨架格式无效：", seric_last_error()); return false; }
    auto* pose = seric_instance_create(next);
    if (!pose) { seric_skeleton_free(next); UtilityFunctions::push_error("无法创建 Seric 播放实例"); return false; }
    if (instance) seric_instance_free(instance);
    if (skeleton) seric_skeleton_free(skeleton);
    skeleton = next;
    instance = pose;
    if (is_inside_tree()) previous_physics_position = get_global_position();
    runtime_pages.clear();
    custom_materials.clear();
    next_custom_material_id = 1;
    index_texture_pages();
    play_animation(animation_index, looping, 0.0f);
    seric_instance_evaluate(instance, skeleton, 0.0f);
    seric_instance_build_render(instance, skeleton);
    queue_redraw();
    return true;
}

//把原生骨骼矩阵转换为 Godot 向下为正的二维坐标。
Transform2D SericNode2D::get_bone_transform(int32_t index) const {
    SericBoneTransform m{};
    if (!instance || index < 0 || !seric_instance_bone_world(instance, static_cast<uint32_t>(index), &m)) return Transform2D();
    return Transform2D(Vector2(m.a, -m.c), Vector2(-m.b, m.d), Vector2(m.tx, -m.ty));
}

void SericNode2D::play_animation(int32_t anim_idx, bool loop, float mix_duration) {
    set_track(0, anim_idx, loop, 1.0f, mix_duration);
}

void SericNode2D::set_skin(int32_t skin_idx) {
    if (instance && skeleton) {
        seric_instance_set_skin(instance, skeleton, skin_idx);
    }
}

void SericNode2D::set_skins(const PackedInt32Array& skin_indices) {
    if (instance && skeleton) {
        seric_instance_set_skins(
            instance, skeleton,
            skin_indices.is_empty() ? nullptr : skin_indices.ptr(),
            static_cast<uint32_t>(skin_indices.size())
        );
        seric_instance_refresh(instance, skeleton);
        seric_instance_build_render(instance, skeleton);
        emit_signal("pose_updated");
        queue_redraw();
    }
}

void SericNode2D::set_atlas_texture(const Ref<Texture2D>& tex) { atlas_texture = tex; }
Ref<Texture2D> SericNode2D::get_atlas_texture() const { return atlas_texture; }
void SericNode2D::set_atlas_textures(const TypedArray<Texture2D>& textures) { atlas_textures = textures; }
TypedArray<Texture2D> SericNode2D::get_atlas_textures() const { return atlas_textures; }

Dictionary SericNode2D::get_point_world(int32_t slot_idx) const {
    Dictionary out;
    if (!instance || !skeleton || slot_idx < 0) return out;
    float x = 0.0f, y = 0.0f, rot = 0.0f;
    if (seric_instance_point_world(instance, skeleton, static_cast<uint32_t>(slot_idx), &x, &y, &rot)) {
        const float radians = -rot * 0.01745329252f;
        const Vector2 axis = get_global_transform().basis_xform(Vector2(std::cos(radians), std::sin(radians)));
        out["position"] = to_global(Vector2(x, -y));
        out["rotation_deg"] = axis.angle() * 57.29577951;
    }
    return out;
}

bool SericNode2D::hit_test_bounding_box(int32_t slot_idx, const Vector2& local_pos) const {
    if (!instance || !skeleton || slot_idx < 0) return false;
    return seric_instance_bounding_box_hit_test(instance, skeleton, static_cast<uint32_t>(slot_idx), local_pos.x, -local_pos.y);
}

//将全局坐标换算到与当前画布绘制相同的局部空间。
bool SericNode2D::hit_test_bounding_box_world(int32_t slot_idx, const Vector2& world_pos) const {
    return hit_test_bounding_box(slot_idx, to_local(world_pos));
}

//接口返回纹理表的顺序和持久 ID，两者不要求连续。
void SericNode2D::index_texture_pages() {
    texture_pages.clear();
    for (uint32_t i = 0; i < seric_skeleton_texture_count(skeleton); ++i) {
        uint32_t id;
        if (seric_skeleton_texture_info(skeleton, i, &id, nullptr, nullptr, nullptr, 0)) texture_pages[id] = int(i);
    }
}

//进树时记录出生位置，重新挂接父节点也从新位置开始。
void SericNode2D::_enter_tree() { previous_physics_position = get_global_position(); }

//将世界平移还原到角色像素平面，再按 Godot 的纵轴方向换算。
void SericNode2D::_process(double delta) {
    if (!instance || !skeleton) return;
    const Transform2D transform = get_global_transform();
    const Vector2 movement = transform.get_origin() - previous_physics_position;
    previous_physics_position = transform.get_origin();
    if (external_clock) return;
    if (delta > 0.0 && movement != Vector2() && transform.basis_determinant() != 0) {
        const Vector2 local = transform.affine_inverse().basis_xform(movement);
        translate_physics(local.x, -local.y);
    }
    seric_instance_update(instance, skeleton, static_cast<float>(delta));
    const Array events = playback_events();
    seric_instance_build_render(instance, skeleton);
    emit_signal("pose_updated");
    queue_redraw();
    for (int64_t i = 0; i < events.size(); ++i) {
        const Dictionary event = events[i];
        emit_signal("playback_event", event);
        if (event.has("marker")) {
            const Dictionary marker = event["marker"];
            emit_signal("seric_event", marker["name"]);
        }
    }
}

//每条命令保留自己的画布项和材质，在换装或清空时释放多余项。
void SericNode2D::resize_batches(size_t count) {
    auto* rs = RenderingServer::get_singleton();
    while (batches.size() > count) {
        if (rs) rs->free_rid(batches.back().item);
        batches.pop_back();
    }
    while (batches.size() < count) {
        Batch batch;
        batch.item = rs->canvas_item_create();
        batch.material.instantiate();
        rs->canvas_item_set_parent(batch.item, get_canvas_item());
        rs->canvas_item_set_draw_index(batch.item, int(batches.size()));
        rs->canvas_item_set_material(batch.item, batch.material->get_rid());
        batches.push_back(batch);
    }
}

//正常和加色使用硬件混合，乘色与滤色读取该批次前的目标颜色。
Ref<Shader> SericNode2D::shader_for(uint32_t blend) {
    if (shaders[blend].is_valid()) return shaders[blend];
    const char* mode = blend==0 ? "blend_premul_alpha" : blend==1 ? "blend_add" : "blend_disabled";
    String source = String("shader_type canvas_item; render_mode ") + (receive_lights ? "" : "unshaded, ") + mode + ";\n";
    if (blend >= 2) source += "uniform sampler2D back : hint_screen_texture, repeat_disable, filter_nearest;\n";
    source += "uniform vec3 dark; varying vec4 tint; void vertex(){tint=COLOR;}\n"
              "void fragment(){vec4 t=texture(TEXTURE,UV); float a=t.a*tint.a;"
              "vec3 rgb=t.rgb*tint.rgb+(vec3(1.0)-t.rgb)*dark;";
    if (blend == 0) source += "COLOR=vec4(rgb*a,a);}";
    else if (blend == 1) source += "COLOR=vec4(rgb,a);}";
    else if (blend == 2) source += "vec4 d=texture(back,SCREEN_UV); COLOR=vec4(d.rgb*(rgb*a+1.0-a),d.a);}";
    else source += "vec4 d=texture(back,SCREEN_UV); vec3 s=rgb*a; COLOR=vec4(s+d.rgb*(vec3(1.0)-s),d.a);}";
    shaders[blend].instantiate();
    shaders[blend]->set_code(source);
    return shaders[blend];
}

//各批次只提交自己使用的顶点与索引。
void SericNode2D::_draw() {
    if (!instance) return;
    uint32_t v_count = 0, i_count = 0, c_count = 0;
    const auto* verts = seric_instance_vertices(instance, &v_count);
    const auto* indices = seric_instance_indices(instance, &i_count);
    const auto* cmds = seric_instance_commands(instance, &c_count);
    resize_batches(c_count);
    auto* rs = RenderingServer::get_singleton();
    for (uint32_t c = 0; c < c_count; ++c) {
        auto& batch = batches[c];
        const auto& cmd = cmds[c];
        rs->canvas_item_clear(batch.item);
        if (cmd.index_count == 0 || cmd.index_offset > i_count || cmd.index_count > i_count-cmd.index_offset) continue;
        const auto* first = indices + cmd.index_offset;
        const auto bounds = std::minmax_element(first, first+cmd.index_count);
        const uint32_t lo = *bounds.first, hi = *bounds.second;
        if (hi >= v_count) continue;
        PackedInt32Array tris;
        PackedVector2Array pts, uvs;
        PackedColorArray cols;
        tris.resize(cmd.index_count); pts.resize(hi-lo+1); uvs.resize(hi-lo+1); cols.resize(hi-lo+1);
        for (uint32_t j=0; j<cmd.index_count; ++j) tris.set(j, first[j]-lo);
        for (uint32_t i=lo; i<=hi; ++i) {
            const auto& v=verts[i];
            pts.set(i-lo, Vector2(v.x,-v.y)); uvs.set(i-lo, Vector2(v.u,v.v));
            cols.set(i-lo, Color(v.r,v.g,v.b,v.a));
        }
        RID texture;
        auto page = texture_pages.find(cmd.texture_id);
        auto runtime = runtime_pages.find(cmd.texture_id);
        if (runtime != runtime_pages.end()) texture = runtime->second->get_rid();
        else if (cmd.texture_id != 0 && page != texture_pages.end()) {
            Ref<Texture2D> t;
            if (page->second < atlas_textures.size()) t = atlas_textures[page->second];
            if (t.is_null() && page->second == 0) t = atlas_texture;
            if (t.is_valid()) texture = t->get_rid();
        }
        const uint32_t mat_id = seric_instance_command_material(instance, c);
        auto custom_it = mat_id != 0 ? custom_materials.find(mat_id) : custom_materials.end();
        if (custom_it != custom_materials.end() && custom_it->second.is_valid()) {
            rs->canvas_item_set_material(batch.item, custom_it->second->get_rid());
            rs->canvas_item_set_copy_to_backbuffer(batch.item, false, Rect2());
        } else {
            const uint32_t blend = std::min(cmd.blend_mode, 3u);
            if (batch.material->get_shader() != shader_for(blend)) batch.material->set_shader(shaders[blend]);
            float r = 0, g = 0, b = 0;
            seric_instance_command_dark_color(instance, c, &r, &g, &b);
            batch.material->set_shader_parameter("dark", Vector3(r, g, b));
            rs->canvas_item_set_material(batch.item, batch.material->get_rid());
            rs->canvas_item_set_copy_to_backbuffer(batch.item, blend >= 2, Rect2());
        }
        rs->canvas_item_add_triangle_array(batch.item,tris,pts,cols,uvs,PackedInt32Array(),PackedFloat32Array(),texture);
    }
}
