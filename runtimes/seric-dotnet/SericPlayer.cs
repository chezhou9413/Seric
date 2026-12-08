using System.Text;

namespace Seric.Runtime;

//每个角色有独立的播放时钟、几何缓冲和选中插槽。
public sealed partial class SericPlayer : IDisposable
{
    private readonly SericSkeleton _skeleton;
    private nint _instance;
    private bool _ownsAsset;
    private uint[]? _pickBuffer;
    public string? HighlightedSlot { get; private set; }

    public event Action<string>? OnEventTriggered;

    //持有模板的原生引用，多个播放器可以安全复用同一个角色。
    public SericPlayer(SericSkeleton skeleton)
    {
        _skeleton = skeleton;
        skeleton.Retain(ref _ownsAsset);
        try
        {
            _instance = NativeMethods.seric_instance_create(skeleton.Handle);
            if (_instance == 0) throw new InvalidOperationException("创建 Seric 播放实例失败");
            Seek(0);
        }
        catch { Dispose(); throw; }
    }

    //选择单套皮肤并同步当前画面。
    public void SetSkin(int skinIndex)
    {
        NativeMethods.seric_instance_set_skin(_instance, _skeleton.Handle, skinIndex);
        RefreshSkin();
    }

    // 同时叠加多套皮肤（按顺序覆盖冲突插槽并激活专属约束）
    public unsafe void SetSkins(ReadOnlySpan<int> skinIndices)
    {
        fixed (int* ptr = skinIndices)
        {
            NativeMethods.seric_instance_set_skins(_instance, _skeleton.Handle, ptr, (uint)skinIndices.Length);
        }
        RefreshSkin();
    }

    //换装不改变轨道时钟，挂点和网格立即应用新姿态。
    private void RefreshSkin()
    {
        NativeMethods.seric_instance_refresh(_instance, _skeleton.Handle);
        NativeMethods.seric_instance_build_render(_instance, _skeleton.Handle);
    }

    //按编号设置动作、轨道和混合权重。
    public void Play(int animIndex, bool looping = true, float mixDuration = 0.2f, uint track = 0, float alpha = 1.0f) =>
        NativeMethods.seric_instance_set_track(_instance, _skeleton.Handle, track, animIndex, looping, alpha, mixDuration);

    //推进并生成本帧几何，再把事件名称交给游戏回调。
    public unsafe void Update(float dt)
    {
        NativeMethods.seric_instance_update(_instance, _skeleton.Handle, dt);
        NativeMethods.seric_instance_build_render(_instance, _skeleton.Handle);
        uint evCount = NativeMethods.seric_instance_event_count(_instance);
        var listener = PlaybackEvent;
        var records = listener != null && NativeMethods.seric_playback_event_count(_instance) != 0 ? GetPlaybackEvents() : null;
        var dispatch = OnEventTriggered;
        if (evCount > 0 && dispatch is not null)
        {
            var names = new string[evCount];
            for (uint i = 0; i < evCount; i++)
            {
                int length = checked((int)NativeMethods.seric_instance_event_name(_instance, i, null, 0));
                var bytes = new byte[length + 1];
                fixed (byte* buf = bytes)
                {
                    NativeMethods.seric_instance_event_name(_instance, i, buf, (nuint)bytes.Length);
                }
                names[i] = Encoding.UTF8.GetString(bytes, 0, length);
            }
            foreach (string name in names) dispatch(name);
        }
        if (records != null) foreach (var record in records) listener!(record);
    }

    //按原名设置动作，未知名称保留当前动作。
    public bool TryPlay(string name, bool looping = true, float mixDuration = .2f, uint track = 0, float alpha = 1f)
    {
        int id = _skeleton.FindAnimation(name);
        if (id < 0 || _instance == 0) return false;
        Play(id, looping, mixDuration, track, alpha);
        return true;
    }

    //整套名称均存在时才换装，空数组恢复默认附件。
    public bool TrySetSkins(params string[] names)
    {
        var ids = Array.ConvertAll(names, _skeleton.FindSkin);
        if (_instance == 0 || Array.IndexOf(ids, -1) >= 0) return false;
        SetSkins(ids);
        return true;
    }

    //清除指定轨道。
    public void ClearTrack(uint track) => Play(-1, false, 0, track);

    //定位主轨，并同步生成可供选择和绘制的几何。
    public void Seek(float seconds)
    {
        ResetPhysics();
        NativeMethods.seric_instance_evaluate(_instance, _skeleton.Handle, seconds);
        NativeMethods.seric_instance_build_render(_instance, _skeleton.Handle);
    }

    //调整风力偏移和重力倍数。
    public void SetPhysics(bool enabled, float wind = 0, float gravity = 1) =>
        NativeMethods.seric_instance_set_physics_params(_instance, enabled, wind, gravity);

    //清除之前的物理积分。
    public void ResetPhysics() => NativeMethods.seric_instance_reset_physics(_instance);

    //把宿主在骨架平面内的像素位移传给下一次物理积分。
    public bool TranslatePhysics(float dx, float dy) => NativeMethods.seric_instance_translate_physics(_instance, dx, dy);

    //按当前帧前后顺序取得角色局部坐标下的可见插槽。
    public unsafe string[] PickSlots(float x, float y)
    {
        _pickBuffer ??= new uint[_skeleton.SlotCount];
        fixed (uint* ids = _pickBuffer)
        {
            uint count = NativeMethods.seric_instance_pick_slots(_instance, _skeleton.Handle, x, y, ids, (uint)_pickBuffer.Length);
            var names = new string[count];
            for (int i = 0; i < names.Length; i++) names[i] = _skeleton.SlotNames[(int)ids[i]];
            return names;
        }
    }

    //保留选中图块的原色，传 null 恢复正常显示。
    public bool HighlightSlot(string? name)
    {
        int id = name is null ? -1 : _skeleton.FindSlot(name);
        if ((name is not null && id < 0) || !NativeMethods.seric_instance_highlight_slot(_instance, id)) return false;
        HighlightedSlot = name;
        NativeMethods.seric_instance_build_render(_instance, _skeleton.Handle);
        return true;
    }

    //按原名读取骨骼在角色坐标系中的完整矩阵。
    public bool TryGetBoneWorld(string name, out SericBoneTransform transform) =>
        TryGetBoneWorld(unchecked((uint)_skeleton.FindBone(name)), out transform);

    //插槽的挂件跟随所属骨骼。
    public bool TryGetSlotTransform(string name, out SericBoneTransform transform)
    {
        int slot = _skeleton.FindSlot(name);
        transform = default;
        return slot >= 0 && TryGetBoneWorld((uint)_skeleton.SlotBones[slot], out transform);
    }

    //取得当前批次实际使用的暗部颜色。
    public bool TryGetDarkColor(uint index, out float r, out float g, out float b) =>
        NativeMethods.seric_instance_command_dark_color(_instance, index, out r, out g, out b);

    //按插槽编号绑定自定义材质 ID（0 恢复默认材质），并立即刷新绘制批次。
    public bool SetSlotMaterial(uint slotIndex, uint materialId)
    {
        if (_instance == 0 || !NativeMethods.seric_instance_set_slot_material(_instance, slotIndex, materialId)) return false;
        NativeMethods.seric_instance_build_render(_instance, _skeleton.Handle);
        return true;
    }

    //按插槽名称绑定自定义材质 ID（0 恢复默认材质），并立即刷新绘制批次。
    public bool SetSlotMaterial(string slotName, uint materialId)
    {
        int slot = _skeleton.FindSlot(slotName);
        return slot >= 0 && SetSlotMaterial((uint)slot, materialId);
    }

    //清除全部插槽的自定义材质覆盖并恢复默认合批。
    public void ClearSlotMaterials()
    {
        if (_instance == 0) return;
        NativeMethods.seric_instance_clear_slot_materials(_instance);
        NativeMethods.seric_instance_build_render(_instance, _skeleton.Handle);
    }

    //读取指定绘制批次对应的自定义材质 ID（0 为默认材质）。
    public uint GetCommandMaterial(uint index) =>
        _instance == 0 ? 0 : NativeMethods.seric_instance_command_material(_instance, index);

    //提供当前帧的顶点视图。
    public unsafe ReadOnlySpan<SericVertex> GetVertices()
    {
        SericVertex* ptr = NativeMethods.seric_instance_vertices(_instance, out uint count);
        return count == 0 ? ReadOnlySpan<SericVertex>.Empty : new ReadOnlySpan<SericVertex>(ptr, (int)count);
    }

    //提供当前帧的三角形索引。
    public unsafe ReadOnlySpan<uint> GetIndices()
    {
        uint* ptr = NativeMethods.seric_instance_indices(_instance, out uint count);
        return count == 0 ? ReadOnlySpan<uint>.Empty : new ReadOnlySpan<uint>(ptr, (int)count);
    }

    //取得带图集 ID、混合方式和范围的绘制批次。
    public unsafe ReadOnlySpan<SericRenderCommand> GetCommands()
    {
        SericRenderCommand* ptr = NativeMethods.seric_instance_commands(_instance, out uint count);
        return count == 0 ? ReadOnlySpan<SericRenderCommand>.Empty : new ReadOnlySpan<SericRenderCommand>(ptr, (int)count);
    }

    public bool TryGetBoneWorld(uint boneIndex, out SericBoneTransform transform) =>
        NativeMethods.seric_instance_bone_world(_instance, boneIndex, out transform);

    public bool TryGetPointWorld(uint slotIndex, out float x, out float y, out float rotationDeg) =>
        NativeMethods.seric_instance_point_world(_instance, _skeleton.Handle, slotIndex, out x, out y, out rotationDeg);

    public bool HitTestBoundingBox(uint slotIndex, float worldX, float worldY) =>
        NativeMethods.seric_instance_bounding_box_hit_test(_instance, _skeleton.Handle, slotIndex, worldX, worldY);

    //先释放实例，再归还对共享骨架的引用。
    public void Dispose()
    {
        if (_instance != 0)
        {
            NativeMethods.seric_instance_free(_instance);
            _instance = 0;
        }
        if (_ownsAsset) { _ownsAsset = false; _skeleton.Release(); }
        GC.SuppressFinalize(this);
    }

    ~SericPlayer() => Dispose();
}
