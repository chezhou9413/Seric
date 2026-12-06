// Godot 4 GDExtension 2D 节点：多图集分批绘制、多皮肤叠加、挂点与碰撞框查询
#pragma once

#include <godot_cpp/classes/node2d.hpp>
#include <godot_cpp/classes/texture2d.hpp>
#include <godot_cpp/variant/typed_array.hpp>
#include <godot_cpp/classes/shader.hpp>
#include <godot_cpp/classes/shader_material.hpp>
#include <unordered_map>
#include <vector>
#include "seric.h"

namespace godot {

class SericNode2D : public Node2D {
    GDCLASS(SericNode2D, Node2D)

private:
    SericSkeleton* skeleton = nullptr;
    SericInstance* instance = nullptr;
    Ref<Texture2D> atlas_texture;
    TypedArray<Texture2D> atlas_textures;
    struct Batch { RID item; Ref<ShaderMaterial> material; };
    std::vector<Batch> batches;
    Ref<Shader> shaders[4];
    std::unordered_map<uint32_t, int> texture_pages;
    void resize_batches(size_t count);
    void index_texture_pages();
    Ref<Shader> shader_for(uint32_t blend);
    int32_t animation_index = 0;
    bool looping = true;

protected:
    static void _bind_methods();

public:
    SericNode2D() = default;
    ~SericNode2D() override;

    void _process(double delta) override;
    void _draw() override;

    bool load_srb_file(const String& res_path);
    bool load_srb_bytes(const PackedByteArray& bytes);
    Transform2D get_bone_transform(int32_t index) const;
    void play_animation(int32_t anim_idx, bool loop, float mix_duration);
    bool set_track(int32_t track, int32_t animation, bool loop, float alpha, float mix);
    void seek(double time);
    void set_physics(bool enabled, float wind, float gravity);
    void reset_physics();
    PackedInt32Array pick_slots(const Vector2& local_pos) const;
    bool highlight_slot(int32_t slot);
    void set_skin(int32_t skin_idx);
    void set_skins(const PackedInt32Array& skin_indices);
    void set_atlas_texture(const Ref<Texture2D>& tex);
    Ref<Texture2D> get_atlas_texture() const;
    void set_atlas_textures(const TypedArray<Texture2D>& textures);
    TypedArray<Texture2D> get_atlas_textures() const;
    Dictionary get_point_world(int32_t slot_idx) const;
    bool hit_test_bounding_box(int32_t slot_idx, const Vector2& local_pos) const;
    bool hit_test_bounding_box_world(int32_t slot_idx, const Vector2& world_pos) const;
};

} // namespace godot
