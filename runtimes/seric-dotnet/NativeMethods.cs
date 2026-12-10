// 丝线 Seric .NET P/Invoke 原生接口声明（对应 crates/seric-ffi/include/seric.h）

using System.Runtime.InteropServices;

namespace Seric.Runtime;

// 标准二维顶点布局
[StructLayout(LayoutKind.Sequential)]
public struct SericVertex
{
    public float X, Y;
    public float U, V;
    public float R, G, B, A;
}

// 合批绘制指令
[StructLayout(LayoutKind.Sequential)]
public struct SericRenderCommand
{
    public uint TextureId;
    public uint BlendMode;
    public uint IndexOffset;
    public uint IndexCount;
}

// 骨骼世界仿射矩阵
[StructLayout(LayoutKind.Sequential)]
public struct SericBoneTransform
{
    public float A, B, C, D;
    public float Tx, Ty;
}

internal static unsafe class NativeMethods
{
    private const string LibName = "seric_ffi";
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern nint seric_runtime_command(nint pose,nint data,[MarshalAs(UnmanagedType.LPUTF8Str)] string request, byte* pixels,nuint length);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern nint seric_skeleton_retarget_animations(nint source, nint target, [MarshalAs(UnmanagedType.LPUTF8Str)] string? optionsJson);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern nint seric_skeleton_retarget_preview(nint source, nint target);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern nint seric_reply_json(nint reply);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern nint seric_reply_pixels(nint reply,out nuint length);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern void seric_reply_free(nint reply);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern nuint seric_playback_event_count(nint pose);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] internal static extern void seric_instance_refresh(nint pose,nint data);
    [DllImport(LibName, CallingConvention=CallingConvention.Cdecl)] [return: MarshalAs(UnmanagedType.I1)]
    internal static extern bool seric_instance_sample_track(nint pose, nint data, uint track, int animation, float seconds, float alpha);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint seric_skeleton_name(nint skeleton, uint kind, uint index, byte* buffer, nuint capacity);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int seric_skeleton_parent(nint skeleton, uint kind, uint index);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_skeleton_texture_info(nint skeleton, uint index, out uint id, out uint width, out uint height, byte* buffer, nuint capacity);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_instance_pick_slots(nint instance, nint skeleton, float x, float y, uint* buffer, uint capacity);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_highlight_slot(nint instance, int slot);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_evaluate(nint instance, nint skeleton, float seconds);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_set_physics_params(nint instance, [MarshalAs(UnmanagedType.I1)] bool enabled, float wind, float gravity);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_set_physics_wind_angle(nint instance, float angleDeg);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_rotate_physics(nint instance, float originX, float originY, float degrees);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_set_empty_track(nint instance, nint skeleton, uint track, float mixDuration);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_set_time_scale(nint instance, float scale);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_set_flip(nint instance, [MarshalAs(UnmanagedType.I1)] bool flipX, [MarshalAs(UnmanagedType.I1)] bool flipY);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_set_premultiplied_alpha(nint instance, [MarshalAs(UnmanagedType.I1)] bool enabled);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_instance_command_part(nint instance, uint cmdIndex);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_reset_physics(nint instance);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_clear_vfx(nint instance);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_reset(nint instance, nint skeleton);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_bounds(nint instance, out float minX, out float minY, out float maxX, out float maxY);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_batch_update(nint* instances, nint* skeletons, uint count, float dt, [MarshalAs(UnmanagedType.I1)] bool buildRender);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_set_blend_pad(nint instance, nint skeleton, uint padIndex, float x, float y);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_clear_blend_pad(nint instance, uint padIndex);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_sm_set_float(nint instance, [MarshalAs(UnmanagedType.LPUTF8Str)] string param, float value);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_sm_set_bool(nint instance, [MarshalAs(UnmanagedType.LPUTF8Str)] string param, [MarshalAs(UnmanagedType.I1)] bool value);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_sm_fire_trigger(nint instance, [MarshalAs(UnmanagedType.LPUTF8Str)] string trigger);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_sm_step(nint instance, nint skeleton, float dt);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_sm_reset(nint instance, nint skeleton);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_sm_set_facing(nint instance, int facingX);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int seric_instance_sm_active_state_index(nint instance);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint seric_instance_sm_active_state(nint instance, nint skeleton, byte* buffer, nuint capacity);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_translate_physics(nint instance, float dx, float dy);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_command_dark_color(nint instance, uint command, out float r, out float g, out float b);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_set_slot_material(nint instance, uint slotIndex, uint materialId);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_clear_slot_materials(nint instance);
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_instance_command_material(nint instance, uint command);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nint seric_last_error();

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nint seric_skeleton_create_demo();

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nint seric_skeleton_load_srb(byte* data, nuint len);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nint seric_skeleton_load_json(byte* data, nuint len);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_skeleton_bone_count(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_skeleton_animation_count(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_skeleton_slot_count(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_skeleton_texture_count(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_skeleton_skin_count(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_skeleton_constraint_count(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_skeleton_blend_pad_count(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern float seric_skeleton_animation_duration(nint skeleton, uint animIndex);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_skeleton_free(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nint seric_instance_create(nint skeleton);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_free(nint instance);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_set_skin(nint instance, nint skeleton, int skinIndex);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_set_skins(nint instance, nint skeleton, int* skinIndices, uint count);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_set_track(
        nint instance, nint skeleton, uint trackIndex, int animIndex,
        [MarshalAs(UnmanagedType.I1)] bool looping, float alpha, float mixDuration);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_update(nint instance, nint skeleton, float dt);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void seric_instance_build_render(nint instance, nint skeleton);
    //在同一次几何生成中取得每个插槽的索引起点和数量。
    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    internal static extern void seric_instance_render_slot_ranges(nint instance, nint skeleton, uint* ranges, uint slotCount);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_instance_event_count(nint instance);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern nuint seric_instance_event_name(nint instance, uint eventIndex, byte* buf, nuint bufLen);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern SericVertex* seric_instance_vertices(nint instance, out uint outCount);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint* seric_instance_indices(nint instance, out uint outCount);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern SericRenderCommand* seric_instance_commands(nint instance, out uint outCount);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_bone_world(nint instance, uint boneIndex, out SericBoneTransform transform);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_point_world(nint instance, nint skeleton, uint slotIndex, out float x, out float y, out float rotationDeg);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    public static extern bool seric_instance_bounding_box_hit_test(nint instance, nint skeleton, uint slotIndex, float wx, float wy);

    [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint seric_instance_bounding_box_vertices(nint instance, nint skeleton, uint slotIndex, float* outXy, uint capacity);
}
