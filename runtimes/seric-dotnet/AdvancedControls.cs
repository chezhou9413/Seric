using System.Text;

namespace Seric.Runtime;

// 当前帧所有可见顶点在角色局部空间中的轴对齐包围盒
public readonly record struct SericBounds(float MinX, float MinY, float MaxX, float MaxY)
{
    public float Width => MaxX - MinX;
    public float Height => MaxY - MinY;
}

// 运行时动态挂载到任意插槽的自定义矩形贴图附件（不依赖模板预留占位图）
public sealed record SericRuntimeRegion(
    uint TextureId,
    float Width,
    float Height,
    float[]? Uv = null,
    float X = 0f,
    float Y = 0f,
    float Rotation = 0f,
    float[]? Color = null);

// 单根骨骼的运行时平滑限位瞄准配置
public sealed record SericBoneAim(
    float[] Target,
    float Mix = 1f,
    float? MinAngle = null,
    float? MaxAngle = null,
    float AngleOffset = 0f,
    float Damping = 0f);

public sealed partial class SericPlayer
{
    // 为指定轨道设置骨骼遮罩与混合模式（"override" 或 "additive"），跨动作切换持续生效
    public void SetTrackMask(uint track, string[]? bones = null, bool includeDescendants = true, string blendMode = "override") =>
        Apply(new { op = "trackMask", track, bones, includeDescendants, blendMode });

    // 清除指定轨道的骨骼遮罩与叠加模式
    public void ClearTrackMask(uint track) => SetTrackMask(track, null, false, "override");

    // 设置单插槽双色染色暗部 RGB（传 null 恢复动画/默认暗部色）
    public void SetSlotDarkColor(string slot, float[]? rgb) => Apply(new { op = "slotDarkColor", slot, color = rgb });

    // 按骨骼（默认连同全部后代）控制部位显隐
    public void SetBoneVisible(string bone, bool visible, bool includeDescendants = true) =>
        Apply(new { op = "boneVisible", bone, visible, includeDescendants });

    // 恢复全部骨骼可见
    public void ClearBoneVisibility() => Apply(new { op = "clearBoneVisibility" });

    // 覆盖运行时完整插槽绘制顺序（传 null 恢复动画/默认顺序）
    public void SetDrawOrder(string[]? slots) => Apply(new { op = "drawOrder", slots });

    // 向指定插槽动态注入自定义尺寸的矩形贴图附件（传 null 清除并恢复原附件）
    public void SetSlotCustomRegion(string slot, SericRuntimeRegion? region) =>
        Apply(new { op = "slotCustomRegion", slot, region });

    // 设置单根骨骼的运行时平滑限位瞄准（兼容水平镜像与骨骼自带旋转限位）
    public void SetBoneAim(string bone, SericBoneAim aim) =>
        Apply(new
        {
            op = "boneAim",
            bone,
            target = aim.Target,
            mix = aim.Mix,
            minAngle = aim.MinAngle,
            maxAngle = aim.MaxAngle,
            angleOffset = aim.AngleOffset,
            damping = aim.Damping,
        });

    // 清除单根骨骼的瞄准控制
    public void ClearBoneAim(string bone) => Apply(new { op = "boneAim", bone, target = (float[]?)null });

    // 向指定粒子插槽预约一次立即爆发
    public void TriggerParticleBurst(string slot, uint count) => Apply(new { op = "particleBurst", slot, count });

    // 覆盖指定插槽粒子发射倍率（传 null 恢复）
    public void SetSlotParticleRate(string slot, float? rateScale) => Apply(new { op = "slotParticleRate", slot, rateScale });

    // 覆盖指定插槽动态拖尾开关（传 null 恢复动画/默认）
    public void SetSlotTrailActive(string slot, bool? active) => Apply(new { op = "slotTrailActive", slot, active });

    // 清空世界空间粒子池与拖尾残影（瞬移或对象池复用时调用）
    public void ClearVfx(bool particles = true, bool trails = true)
    {
        if (particles && trails)
        {
            NativeMethods.seric_instance_clear_vfx(_instance);
            BuildRender();
        }
        else
        {
            Apply(new { op = "clearVfx", particles, trails });
        }
    }

    // 单独设置 2D 风向角度（度，0 向右，90 向上）
    public void SetPhysicsWindAngle(float angleDeg) => NativeMethods.seric_instance_set_physics_wind_angle(_instance, angleDeg);

    // 统一设置物理开关、风力偏移、2D 风向角与重力倍率
    public void SetPhysicsParams(bool? enabled = null, float? wind = null, float? windAngle = null, float? gravity = null) =>
        Command(new { op = "physicsParams", enabled, wind, windAngle, gravity });

    // 按名称设置 2.5D 姿态混合盘坐标（-1..1）
    public void SetBlendPad(string pad, float x, float y) => Apply(new { op = "blendPad", pad, xy = new[] { x, y } });

    // 按索引设置 2.5D 姿态混合盘坐标（-1..1）
    public bool SetBlendPad(uint padIndex, float x, float y)
    {
        if (!NativeMethods.seric_instance_set_blend_pad(_instance, _skeleton.Handle, padIndex, x, y)) return false;
        RefreshSkin();
        return true;
    }

    // 按名称归还 2.5D 混合盘给动画轨道
    public void ClearBlendPad(string pad) => Apply(new { op = "blendPad", pad, xy = (float[]?)null });

    // 按索引归还 2.5D 混合盘给动画轨道
    public bool ClearBlendPad(uint padIndex)
    {
        if (!NativeMethods.seric_instance_clear_blend_pad(_instance, padIndex)) return false;
        RefreshSkin();
        return true;
    }

    // 设置内置状态机的浮点参数
    public bool SetStateMachineFloat(string param, float value) =>
        NativeMethods.seric_instance_sm_set_float(_instance, param, value);

    // 设置内置状态机的布尔参数
    public bool SetStateMachineBool(string param, bool value) =>
        NativeMethods.seric_instance_sm_set_bool(_instance, param, value);

    // 触发内置状态机的命名 Trigger
    public bool FireStateMachineTrigger(string trigger) =>
        NativeMethods.seric_instance_sm_fire_trigger(_instance, trigger);

    // 设置状态机水平朝向（<0 朝左、>0 朝右、0 取消覆盖）
    public void SetStateMachineFacing(int facingX) =>
        NativeMethods.seric_instance_sm_set_facing(_instance, facingX);

    // 重置状态机至默认入口状态
    public bool ResetStateMachine() => NativeMethods.seric_instance_sm_reset(_instance, _skeleton.Handle);

    // 推进内置状态机一帧（应在使用同一 dt 调用 Update 前执行）
    public bool StepStateMachine(float dt) => NativeMethods.seric_instance_sm_step(_instance, _skeleton.Handle, dt);

    // 查询状态机当前激活状态名称（无状态机或未初始化返回 null）
    public unsafe string? GetStateMachineActiveState()
    {
        int len = checked((int)NativeMethods.seric_instance_sm_active_state(_instance, _skeleton.Handle, null, 0));
        if (len == 0) return null;
        var bytes = new byte[len + 1];
        fixed (byte* ptr = bytes) NativeMethods.seric_instance_sm_active_state(_instance, _skeleton.Handle, ptr, (nuint)bytes.Length);
        return Encoding.UTF8.GetString(bytes, 0, len);
    }

    // 查询当前帧所有可见顶点的角色空间包围盒
    public bool TryGetRenderBounds(out SericBounds bounds)
    {
        if (NativeMethods.seric_instance_bounds(_instance, out float minX, out float minY, out float maxX, out float maxY))
        {
            bounds = new SericBounds(minX, minY, maxX, maxY);
            return true;
        }
        bounds = default;
        return false;
    }

    // 读取指定插槽碰撞框在角色空间中的多边形顶点 [x0, y0, x1, y1, ...]
    public unsafe float[] GetBoundingBoxVertices(uint slotIndex)
    {
        uint count = NativeMethods.seric_instance_bounding_box_vertices(_instance, _skeleton.Handle, slotIndex, null, 0);
        if (count == 0) return Array.Empty<float>();
        var xy = new float[count * 2];
        fixed (float* ptr = xy) NativeMethods.seric_instance_bounding_box_vertices(_instance, _skeleton.Handle, slotIndex, ptr, count);
        return xy;
    }

    // 在跳过渲染推进时钟后手动重建一次几何缓冲
    public void RebuildRender() => BuildRender();

    // 一键完全复位实例（轨道、换装、比例、特效、物理与状态机），适合对象池零残留复用
    public void Reset()
    {
        NativeMethods.seric_instance_reset(_instance, _skeleton.Handle);
        HighlightedSlot = null;
        BuildRender();
    }

    // 单次跨原生边界批量推进多个播放实例（镜头外可设 buildRender=false 跳过网格构建）
    public static unsafe uint BatchUpdate(ReadOnlySpan<SericPlayer> players, float dt, bool buildRender = true)
    {
        if (players.IsEmpty) return 0;
        var insts = new nint[players.Length];
        var skels = new nint[players.Length];
        for (int i = 0; i < players.Length; i++)
        {
            insts[i] = players[i]._instance;
            skels[i] = players[i]._skeleton.Handle;
        }
        fixed (nint* ip = insts)
        fixed (nint* sp = skels)
        {
            return NativeMethods.seric_batch_update(ip, sp, (uint)players.Length, dt, buildRender);
        }
    }
}
