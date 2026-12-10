using System.Text.Json.Serialization;

namespace Seric.Runtime;

// 单根骨骼的逐实例比例微调配置（保留原有动画缩放、挤压拉伸与镜像翻转）
public sealed record SericBoneProportion(
    string Bone,
    float[]? Offset = null,
    float? Rotation = null,
    float[]? Scale = null,
    float? LengthScale = null,
    float[]? MotionScale = null);

// 单个插槽的局部附件变换配置（不影响骨骼层级与子骨骼）
public sealed record SericSlotTransform(
    string Slot,
    float[]? Offset = null,
    float? Rotation = null,
    float[]? Scale = null);

// 一次批量应用的实例体型比例预设
public sealed record SericRigProportions(
    float[]? Scale = null,
    SericBoneProportion[]? Bones = null,
    SericSlotTransform[]? Slots = null);

// 运行时跨骨架重定向的手动骨骼映射条目
public sealed record SericRetargetBoneMap(
    string Source,
    string Target,
    bool FlipRotation = false);

// 运行时跨骨架动作重定向选项
public sealed record SericRetargetOptions(
    string[]? Animations = null,
    bool AutoMap = true,
    SericRetargetBoneMap[]? BoneMap = null,
    bool ScaleRootTranslation = true,
    float? CustomScale = null,
    bool TransferScaleShear = true,
    bool CopyEvents = true,
    string NameSuffix = "",
    bool Overwrite = false);

// 自动映射预览中的单对骨骼映射
public sealed record SericRetargetPair(
    [property: JsonPropertyName("sourceIndex")] int SourceIndex,
    [property: JsonPropertyName("sourceName")] string SourceName,
    [property: JsonPropertyName("targetIndex")] int TargetIndex,
    [property: JsonPropertyName("targetName")] string TargetName,
    [property: JsonPropertyName("role")] string? Role,
    [property: JsonPropertyName("flipRotation")] bool FlipRotation);

// 两个骨架之间自动映射与估算身高比例预览结果
public sealed record SericRetargetPreview(
    [property: JsonPropertyName("heightRatio")] float HeightRatio,
    [property: JsonPropertyName("pairs")] SericRetargetPair[] Pairs);

public sealed partial class SericPlayer
{
    // 设置实例整体缩放（作用于全部根骨及根位移，保留水平/垂直镜像方向）
    public void SetRigScale(float sx, float sy) => Apply(new { op = "rigScale", scale = new[] { sx, sy } });

    // 等比设置实例整体身高/尺寸缩放
    public void SetRigScale(float uniformScale) => SetRigScale(uniformScale, uniformScale);

    // 清除实例整体缩放并恢复默认比例
    public void ClearRigScale() => Apply(new { op = "rigScale", scale = (float[]?)null });

    // 按名称微调单根骨骼的位移偏移、旋转偏移、局部缩放、有效骨长和动画位移幅度
    public void SetBoneProportion(
        string bone,
        float[]? offset = null,
        float? rotation = null,
        float[]? scale = null,
        float? lengthScale = null,
        float[]? motionScale = null) =>
        Apply(new { op = "boneProportion", bone, offset, rotation, scale, lengthScale, motionScale });

    // 清除单根骨骼的比例覆盖
    public void ClearBoneProportion(string bone) => SetBoneProportion(bone);

    // 按名称设置单个插槽的局部附件偏移、旋转与缩放（不影响骨骼层级）
    public void SetSlotTransform(
        string slot,
        float[]? offset = null,
        float? rotation = null,
        float[]? scale = null) =>
        Apply(new { op = "slotTransform", slot, offset, rotation, scale });

    // 清除单个插槽的局部变换覆盖
    public void ClearSlotTransform(string slot) => SetSlotTransform(slot);

    // 原子化批量应用整体缩放、骨骼比例和插槽局部变换
    public void SetProportions(SericRigProportions proportions, bool clearExisting = true) =>
        Apply(new
        {
            op = "setProportions",
            scale = proportions.Scale,
            bones = proportions.Bones,
            slots = proportions.Slots,
            clearExisting,
        });

    // 清除实例上全部整体缩放、骨骼比例和插槽局部变换
    public void ClearProportions() => Apply(new { op = "clearProportions" });
}
