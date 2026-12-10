namespace Seric.Runtime;

// 对齐 Spine 4.2/4.3 的混合表、空轨淡出、全局倍速、整骨架染色/PMA/翻转、滑块驱动、物理旋转惯性与拆层渲染控制
public sealed partial class SericPlayer
{
    // 在 mixDuration 秒内平滑淡出清空指定轨道（负值走默认混合表）
    public void SetEmptyTrack(uint track, float mixDuration = -1f) =>
        Apply(new { op = "setEmptyTrack", track, mix = mixDuration });

    // 在当前轨道片段结束后平滑淡出清空该轨道
    public void QueueEmptyTrack(uint track, float mixDuration = -1f, float delay = 0f) =>
        Command(new { op = "queueEmpty", track, mix = mixDuration, delay });

    // 设置实例默认动作过渡混合时长（秒）
    public void SetDefaultMix(float duration) => Command(new { op = "defaultMix", duration });

    // 设置特定「源动作 -> 目标动作」的默认过渡时长（传 null 移除该条目）
    public void SetMixDuration(string fromAnimation, string toAnimation, float? duration) =>
        Command(new { op = "mixDuration", from = fromAnimation, to = toAnimation, duration });

    // 设置实例全局时间缩放倍率（0 为顿帧/冻结，0.25 为慢动作）
    public void SetTimeScale(float scale) => Command(new { op = "timeScale", scale });

    // 设置整骨架全局乘色与透明度（与所有插槽颜色相乘）
    public void SetSkeletonColor(float r, float g, float b, float a = 1f) =>
        Apply(new { op = "skeletonColor", color = new[] { r, g, b, a } });

    // 清除整骨架全局乘色并恢复纯白不透明
    public void ClearSkeletonColor() => Apply(new { op = "skeletonColor", color = (float[]?)null });

    // 切换构建顶点颜色时是否输出预乘 Alpha（PMA）
    public void SetPremultipliedAlpha(bool enabled)
    {
        NativeMethods.seric_instance_set_premultiplied_alpha(_instance, enabled);
        BuildRender();
    }

    // 设置独立的整骨架水平/垂直翻转开关
    public void SetFlip(bool flipX, bool flipY = false) => Apply(new { op = "flip", x = flipX, y = flipY });

    // 在运行时直接设置 Slider 滑块约束进度（0..1，传 null 归还默认或骨骼驱动）
    public void SetSliderValue(string constraint, float? value) =>
        Apply(new { op = "sliderValue", constraint, value });

    // 向物理模拟注入绕角色空间指定原点的旋转惯性（度）
    public bool RotatePhysics(float originX, float originY, float degrees) =>
        NativeMethods.seric_instance_rotate_physics(_instance, originX, originY, degrees);

    // 从任意皮肤借用单个插槽附件而不启用该皮肤其他部件（skin 传 null 恢复）
    public void SetSlotAttachmentFromSkin(string slot, string? skin, string? attachment = null) =>
        Apply(new { op = "slotAttachmentFromSkin", slot, skin, attachment });

    // 锁定指定插槽上序列帧附件的显示帧号（传 null 恢复按帧率自动轮播）
    public void SetSlotSequenceFrame(string slot, uint? frame) =>
        Apply(new { op = "slotSequenceFrame", slot, frame });

    // 设置插槽分段拆层点（传 null 清除拆层）
    public void SetRenderSeparators(string[]? slots) => Apply(new { op = "renderSeparators", slots });

    // 查询指定绘制批次所属的分层编号（从 0 开始，每经过一个拆层插槽加 1）
    public uint GetCommandPart(uint commandIndex) =>
        _instance == 0 ? 0 : NativeMethods.seric_instance_command_part(_instance, commandIndex);
}
