using Microsoft.Win32.SafeHandles;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Seric.Runtime;

//持久纹理 ID 和相对路径供宿主加载并绑定每张图集。
public readonly record struct SericTexturePage(uint Id, string Name, string Path, uint Width, uint Height);

//只读骨架资源可被多个独立的播放器共享。
public sealed class SericSkeleton : IDisposable
{
    private readonly SkeletonHandle _native;
    internal nint Handle => _native.DangerousGetHandle();
    internal void Retain(ref bool obtained) => _native.DangerousAddRef(ref obtained);
    internal void Release() => _native.DangerousRelease();
    public IReadOnlyList<string> BoneNames { get; }
    public IReadOnlyList<string> SlotNames { get; }
    public IReadOnlyList<string> AnimationNames { get; }
    public IReadOnlyList<float> AnimationDurations { get; }
    public IReadOnlyList<string> SkinNames { get; }
    public IReadOnlyList<string> ConstraintNames { get; }
    public IReadOnlyList<string> BlendPadNames { get; }
    public IReadOnlyList<int> BoneParents { get; }
    public IReadOnlyList<int> SlotBones { get; }
    public uint BoneCount => (uint)BoneNames.Count;
    public uint SlotCount => (uint)SlotNames.Count;
    public uint AnimationCount => (uint)AnimationNames.Count;
    public uint SkinCount => (uint)SkinNames.Count;
    public uint ConstraintCount => (uint)ConstraintNames.Count;
    public uint BlendPadCount => (uint)BlendPadNames.Count;
    public uint TextureCount { get; }
    public IReadOnlyList<SericTexturePage> Textures { get; }

    //载入时复制名称与索引，游戏循环可以直接读取托管数据。
    private unsafe SericSkeleton(nint handle)
    {
        if (handle == 0) throw new InvalidOperationException(Marshal.PtrToStringUTF8(NativeMethods.seric_last_error()) ?? "无法加载 Seric 骨架");
        _native = new SkeletonHandle(handle);
        BoneNames = Names(0, NativeMethods.seric_skeleton_bone_count(handle));
        SlotNames = Names(1, NativeMethods.seric_skeleton_slot_count(handle));
        AnimationNames = Names(2, NativeMethods.seric_skeleton_animation_count(handle));
        var durations = new float[AnimationNames.Count];
        for (int i = 0; i < durations.Length; i++)
            durations[i] = NativeMethods.seric_skeleton_animation_duration(handle, (uint)i);
        AnimationDurations = Array.AsReadOnly(durations);
        SkinNames = Names(3, NativeMethods.seric_skeleton_skin_count(handle));
        ConstraintNames = Names(6, NativeMethods.seric_skeleton_constraint_count(handle));
        BlendPadNames = Names(7, NativeMethods.seric_skeleton_blend_pad_count(handle));
        TextureCount = NativeMethods.seric_skeleton_texture_count(handle);
        var paths = Names(4, TextureCount);
        var labels = Names(5, TextureCount);
        var pages = new SericTexturePage[TextureCount];
        for (int i = 0; i < pages.Length; i++)
        {
            NativeMethods.seric_skeleton_texture_info(handle, (uint)i, out uint id, out uint width, out uint height, null, 0);
            pages[i] = new SericTexturePage(id, labels[i], paths[i], width, height);
        }
        Textures = Array.AsReadOnly(pages);
        BoneParents = Array.AsReadOnly(Enumerable.Range(0, BoneNames.Count).Select(i => NativeMethods.seric_skeleton_parent(handle, 0, (uint)i)).ToArray());
        SlotBones = Array.AsReadOnly(Enumerable.Range(0, SlotNames.Count).Select(i => NativeMethods.seric_skeleton_parent(handle, 1, (uint)i)).ToArray());
    }

    //从 UTF-8 字节读取完整名称，保留各语言字符。
    private unsafe IReadOnlyList<string> Names(uint kind, uint count)
    {
        var names = new string[count];
        for (uint i = 0; i < count; i++)
        {
            int n = checked((int)NativeMethods.seric_skeleton_name(Handle, kind, i, null, 0));
            var bytes = new byte[n + 1];
            fixed (byte* ptr = bytes) NativeMethods.seric_skeleton_name(Handle, kind, i, ptr, (nuint)bytes.Length);
            names[i] = Encoding.UTF8.GetString(bytes, 0, n);
        }
        return Array.AsReadOnly(names);
    }

    //加载角色包里的 SRB。
    public static unsafe SericSkeleton LoadSrb(ReadOnlySpan<byte> bytes)
    {
        fixed (byte* ptr = bytes) return new(NativeMethods.seric_skeleton_load_srb(ptr, (nuint)bytes.Length));
    }

    //加载 UTF-8 编码的 Seric JSON 骨架。
    public static unsafe SericSkeleton LoadJson(ReadOnlySpan<byte> utf8Bytes)
    {
        fixed (byte* ptr = utf8Bytes) return new(NativeMethods.seric_skeleton_load_json(ptr, (nuint)utf8Bytes.Length));
    }

    //创建内置演示骨架。
    public static SericSkeleton CreateDemo() => new(NativeMethods.seric_skeleton_create_demo());

    private static readonly JsonSerializerOptions RetargetJson = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
    };

    //将源骨架中的动画按骨骼映射与身高比例重定向并合并到当前骨架的新副本中（不修改原骨架）。
    public SericSkeleton RetargetAnimationsFrom(SericSkeleton source, SericRetargetOptions? options = null)
    {
        ArgumentNullException.ThrowIfNull(source);
        string? json = options is null ? null : JsonSerializer.Serialize(options, RetargetJson);
        nint merged = NativeMethods.seric_skeleton_retarget_animations(source.Handle, Handle, json);
        return new(merged);
    }

    //预览源骨架到当前骨架的自动骨骼映射与估算身高比例。
    public SericRetargetPreview PreviewRetargetFrom(SericSkeleton source)
    {
        ArgumentNullException.ThrowIfNull(source);
        nint reply = NativeMethods.seric_skeleton_retarget_preview(source.Handle, Handle);
        if (reply == 0)
            throw new InvalidOperationException(Marshal.PtrToStringUTF8(NativeMethods.seric_last_error()) ?? "预览跨骨架映射失败");
        try
        {
            string raw = Marshal.PtrToStringUTF8(NativeMethods.seric_reply_json(reply))!;
            return JsonSerializer.Deserialize<SericRetargetPreview>(raw, RetargetJson)!;
        }
        finally { NativeMethods.seric_reply_free(reply); }
    }
    //检查原始名称，使用序数比较并返回第一个匹配项。
    private static int Find(IReadOnlyList<string> names, string name)
    {
        for (int i = 0; i < names.Count; i++) if (names[i] == name) return i;
        return -1;
    }
    //查询骨骼索引。
    public int FindBone(string name) => Find(BoneNames, name);
    //查询插槽索引。
    public int FindSlot(string name) => Find(SlotNames, name);
    //查询动作索引。
    public int FindAnimation(string name) => Find(AnimationNames, name);
    //查询皮肤索引。
    public int FindSkin(string name) => Find(SkinNames, name);
    //查询约束索引。
    public int FindConstraint(string name) => Find(ConstraintNames, name);
    //查询 2.5D 混合盘索引。
    public int FindBlendPad(string name) => Find(BlendPadNames, name);
    //查询指定名称动画的时长（秒），未找到返回 0。
    public float GetAnimationDuration(string name)
    {
        int i = FindAnimation(name);
        return i >= 0 ? AnimationDurations[i] : 0f;
    }
    //最后一个播放器释放后归还原生模板。
    public void Dispose() => _native.Dispose();

    //原生模板的引用计数由 .NET SafeHandle 管理。
    private sealed class SkeletonHandle : SafeHandleZeroOrMinusOneIsInvalid
    {
        internal SkeletonHandle(nint ptr) : base(true) => SetHandle(ptr);
        protected override bool ReleaseHandle() { NativeMethods.seric_skeleton_free(handle); return true; }
    }
}
