using System;
using System.Runtime.InteropServices;

namespace Seric.Unity
{
    //封装 Unity 播放和检查骨架所需的 C ABI。
    internal static unsafe class SericNative
    {
#if UNITY_EDITOR_WIN || (UNITY_STANDALONE_WIN && !UNITY_EDITOR)
        private const string Dll = "seric_unity";
#else
        private const string Dll = "seric_ffi";
#endif

        [StructLayout(LayoutKind.Sequential)]
        public struct Vertex { public float x, y, u, v, r, g, b, a; }

        [StructLayout(LayoutKind.Sequential)]
        public struct Command { public uint textureId, blendMode, indexOffset, indexCount; }

        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_set_bone_target(IntPtr instance, uint bone, uint flags, float x, float y, float degrees);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_set_slot_attachment(IntPtr instance, IntPtr skeleton, uint slot, [MarshalAs(UnmanagedType.LPUTF8Str)] string name);
        [DllImport(Dll)] public static extern uint seric_skeleton_texture_count(IntPtr skeleton);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_skeleton_texture_info(IntPtr skeleton, uint index, out uint id, out uint width, out uint height, byte* name, UIntPtr nameLen);
        [DllImport(Dll)] public static extern IntPtr seric_skeleton_load_srb(byte* data, UIntPtr len);
        [DllImport(Dll)] public static extern void seric_skeleton_free(IntPtr skeleton);
        [DllImport(Dll)] public static extern IntPtr seric_instance_create(IntPtr skeleton);
        [DllImport(Dll)] public static extern void seric_instance_free(IntPtr instance);
        [DllImport(Dll)] public static extern void seric_instance_set_skin(IntPtr inst, IntPtr skel, int skinIndex);
        [DllImport(Dll)] public static extern void seric_instance_set_skins(IntPtr inst, IntPtr skel, int* skinIndices, uint count);
        [DllImport(Dll)] public static extern void seric_instance_set_track(IntPtr inst, IntPtr skel, uint track, int anim, [MarshalAs(UnmanagedType.I1)] bool loop, float alpha, float mix);
        [DllImport(Dll)] public static extern void seric_instance_update(IntPtr inst, IntPtr skel, float dt);
        [DllImport(Dll)] public static extern void seric_instance_build_render(IntPtr inst, IntPtr skel);
        [DllImport(Dll)] public static extern void seric_instance_render_slot_ranges(IntPtr inst, IntPtr skel, int* ranges, uint slotCount);
        [DllImport(Dll)] public static extern uint seric_instance_event_count(IntPtr inst);
        [DllImport(Dll)] public static extern UIntPtr seric_instance_event_name(IntPtr inst, uint idx, byte* buf, UIntPtr len);
        [DllImport(Dll)] public static extern Vertex* seric_instance_vertices(IntPtr inst, out uint count);
        [DllImport(Dll)] public static extern uint* seric_instance_indices(IntPtr inst, out uint count);
        [DllImport(Dll)] public static extern Command* seric_instance_commands(IntPtr inst, out uint count);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_command_dark_color(IntPtr inst, uint cmdIndex, out float r, out float g, out float b);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_set_slot_material(IntPtr inst, uint slotIndex, uint materialId);
        [DllImport(Dll)] public static extern void seric_instance_clear_slot_materials(IntPtr inst);
        [DllImport(Dll)] public static extern uint seric_instance_command_material(IntPtr inst, uint cmdIndex);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_point_world(IntPtr inst, IntPtr skel, uint slotIndex, out float x, out float y, out float rotDeg);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_bounding_box_hit_test(IntPtr inst, IntPtr skel, uint slotIndex, float wx, float wy);

        [StructLayout(LayoutKind.Sequential)]
        public struct BoneMatrix { public float a, b, c, d, tx, ty; }

        [DllImport(Dll)] public static extern IntPtr seric_last_error();
        [DllImport(Dll)] public static extern IntPtr seric_runtime_command(IntPtr inst, IntPtr skel, [MarshalAs(UnmanagedType.LPUTF8Str)] string request, byte* rgba, UIntPtr length);
        [DllImport(Dll)] public static extern IntPtr seric_reply_json(IntPtr reply);
        [DllImport(Dll)] public static extern IntPtr seric_reply_pixels(IntPtr reply, out UIntPtr length);
        [DllImport(Dll)] public static extern void seric_reply_free(IntPtr reply);
        [DllImport(Dll)] public static extern UIntPtr seric_playback_event_count(IntPtr inst);
        [DllImport(Dll)] public static extern void seric_instance_refresh(IntPtr inst, IntPtr skel);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_sample_track(IntPtr inst, IntPtr skel, uint track, int animation, float time, float alpha);
        [DllImport(Dll)] public static extern void seric_instance_evaluate(IntPtr inst, IntPtr skel, float seconds);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)] public static extern bool seric_instance_bone_world(IntPtr inst, uint bone, out BoneMatrix matrix);
        [DllImport(Dll)] public static extern void seric_instance_reset_physics(IntPtr inst);
        [DllImport(Dll)] [return: MarshalAs(UnmanagedType.I1)]
        public static extern bool seric_instance_translate_physics(IntPtr inst, float dx, float dy);
        [DllImport(Dll)] public static extern void seric_instance_set_physics_params(IntPtr inst, [MarshalAs(UnmanagedType.I1)] bool enabled, float windOffset, float gravityScale);
        [DllImport(Dll)] public static extern uint seric_instance_bounding_box_vertices(IntPtr inst, IntPtr skel, uint slot, float* xy, uint capacity);
    }
}
