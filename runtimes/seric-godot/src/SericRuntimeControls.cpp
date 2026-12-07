#include "SericNode2D.h"
#include <godot_cpp/classes/image.hpp>
#include <godot_cpp/classes/image_texture.hpp>
#include <godot_cpp/classes/json.hpp>
#include <godot_cpp/variant/utility_functions.hpp>
#include <cstring>
#include <memory>

using namespace godot;
using Reply = std::unique_ptr<SericReply, decltype(&seric_reply_free)>;

//由 Godot 引用计数管理外部纹理，传空解除当前绑定。
void SericNode2D::bind_runtime_page(int64_t page, const Ref<Texture2D>& texture) {
    ERR_FAIL_COND_MSG(page <= 0 || page > UINT32_MAX, "图集页编号越界");
    if (texture.is_null()) runtime_pages.erase(static_cast<uint32_t>(page));
    else runtime_pages[static_cast<uint32_t>(page)] = texture;
    queue_redraw();
}

//请求成功返回结果字典，查询空轨道时 value 为空；错误信息保留在 error 中。
Variant SericNode2D::runtime_control(const Dictionary& request, const PackedByteArray& rgba) {
    const CharString message = JSON::stringify(request).utf8();
    Reply reply(seric_runtime_command(instance, skeleton, message.get_data(), rgba.ptr(), rgba.size()), seric_reply_free);
    Dictionary result;
    if (!reply) {
        result["error"] = String::utf8(seric_last_error());
        UtilityFunctions::push_error(result["error"]);
        return result;
    }
    const String op = request["op"];
    const Variant value = JSON::parse_string(String::utf8(seric_reply_json(reply.get())));
    result["value"] = value;
    if (op == "packAtlas") {
        const Dictionary atlas = value;
        size_t length = 0;
        const uint8_t* pixels = seric_reply_pixels(reply.get(), &length);
        PackedByteArray data;
        data.resize(length);
        std::memcpy(data.ptrw(), pixels, length);
        auto image = Image::create_from_data(int(atlas["width"]), int(atlas["height"]), false, Image::FORMAT_RGBA8, data);
        auto texture = ImageTexture::create_from_image(image);
        bind_runtime_page(int64_t(atlas["page"]), texture);
        result["texture"] = texture;
    }
    if (op != "events" && op != "getTrack" && op != "getQueue" && op != "clearQueue") {
        seric_instance_refresh(instance, skeleton);
        seric_instance_build_render(instance, skeleton);
        queue_redraw();
        emit_signal("pose_updated");
    }
    return result;
}

//在发信号之前复制整帧，回调可以立即更换骨架。
Array SericNode2D::playback_events() const {
    if (!seric_playback_event_count(instance)) return {};
    Reply reply(seric_runtime_command(instance, skeleton, R"({"op":"events"})", nullptr, 0), seric_reply_free);
    ERR_FAIL_NULL_V_MSG(reply.get(), Array(), String::utf8(seric_last_error()));
    return JSON::parse_string(String::utf8(seric_reply_json(reply.get())));
}

//外部时间轴能同时采样多个带权重的轨道，更新挂点与画布。
bool SericNode2D::sample_track(int32_t track, int32_t animation, double seconds, float alpha) {
    if (track < 0 || !seric_instance_sample_track(instance, skeleton, track, animation, float(seconds), alpha)) return false;
    seric_instance_build_render(instance, skeleton);
    queue_redraw();
    emit_signal("pose_updated");
    return true;
}

//切换是否接受 CanvasItem 的 Light2D 光照。
void SericNode2D::set_receive_lights(bool enabled) {
    if (receive_lights == enabled) return;
    receive_lights = enabled;
    for (auto& shader : shaders) shader.unref();
    queue_redraw();
}
//读取角色的受光状态。
bool SericNode2D::get_receive_lights() const { return receive_lights; }

//外部时钟允许 AnimationPlayer 对主轨道逐帧定位。
void SericNode2D::set_external_clock(bool enabled) { external_clock = enabled; }
//读取动画播放器对时钟的所有权。
bool SericNode2D::get_external_clock() const { return external_clock; }
//采样指定秒数并刷新节点。
void SericNode2D::set_sample_seconds(double seconds) { sample_seconds = seconds; if (external_clock) seek(seconds); }
//属性轨道和检查器使用同一采样位置。
double SericNode2D::get_sample_seconds() const { return sample_seconds; }
