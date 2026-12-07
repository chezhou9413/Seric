#include "SericComponent.h"
#include "Engine/Texture2D.h"
#include <initializer_list>
#include "Dom/JsonObject.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"

namespace
{
    //按 JSON 数组交付向量与颜色，避免分量名称随引擎坐标系变化。
    TArray<TSharedPtr<FJsonValue>> Numbers(std::initializer_list<double> Values)
    {
        TArray<TSharedPtr<FJsonValue>> Result;
        for (double Value : Values) Result.Add(MakeShared<FJsonValueNumber>(Value));
        return Result;
    }

    //蓝图节点与原生控制接口共享同一校验和错误信息。
    bool Send(USericComponent& Component, TSharedRef<FJsonObject> Cmd, const TArray<uint8>& Pixels = {})
    {
        FString Message, Result;
        TArray<uint8> Output;
        FJsonSerializer::Serialize(Cmd, TJsonWriterFactory<>::Create(&Message));
        return Component.RuntimeCommand(Message, Pixels, Result, Output);
    }
}

//只发送蓝图明确勾选的字段，保留其他轨道设置。
bool USericComponent::SetTrackOptions(int32 Track, const FSericTrackOptions& Value)
{
    auto Options = MakeShared<FJsonObject>();
    if (Value.bSetRange) { Options->SetNumberField(TEXT("start"), Value.Start); Options->SetNumberField(TEXT("end"), Value.End); }
    if (Value.bSetSpeed) Options->SetNumberField(TEXT("speed"), Value.Speed);
    if (Value.bSetAlpha) Options->SetNumberField(TEXT("alpha"), Value.Alpha);
    if (Value.bSetTime) Options->SetNumberField(TEXT("time"), Value.Seconds);
    if (Value.bSetLooping) Options->SetBoolField(TEXT("looping"), Value.bLooping);
    auto Cmd = MakeShared<FJsonObject>();
    Cmd->SetStringField(TEXT("op"), TEXT("setTrackOptions"));
    Cmd->SetNumberField(TEXT("track"), Track);
    Cmd->SetObjectField(TEXT("options"), Options);
    return Send(*this, Cmd);
}

//覆盖选定的骨骼局部通道。
bool USericComponent::SetBoneChannels(const FString& Bone, bool bScale, FVector2D Scale, bool bShear, FVector2D Shear)
{
    auto Cmd = MakeShared<FJsonObject>();
    Cmd->SetStringField(TEXT("op"), TEXT("boneChannels"));
    Cmd->SetStringField(TEXT("bone"), Bone);
    if (bScale) Cmd->SetArrayField(TEXT("scale"), Numbers({Scale.X, Scale.Y}));
    if (bShear) Cmd->SetArrayField(TEXT("shear"), Numbers({Shear.X, Shear.Y}));
    return Send(*this, Cmd);
}

//传入覆盖值或恢复该约束的关键帧混合。
bool USericComponent::SetConstraintMix(const FString& Constraint, bool bOverride, float Mix)
{
    auto Cmd = MakeShared<FJsonObject>();
    Cmd->SetStringField(TEXT("op"), TEXT("constraintMix"));
    Cmd->SetStringField(TEXT("constraint"), Constraint);
    if (bOverride) Cmd->SetNumberField(TEXT("mix"), Mix);
    return Send(*this, Cmd);
}

//按线性 RGBA 为插槽乘色。
bool USericComponent::SetSlotTint(const FString& Slot, bool bOverride, FLinearColor Tint)
{
    auto Cmd = MakeShared<FJsonObject>();
    Cmd->SetStringField(TEXT("op"), TEXT("slotTint"));
    Cmd->SetStringField(TEXT("slot"), Slot);
    if (bOverride) Cmd->SetArrayField(TEXT("color"), Numbers({Tint.R, Tint.G, Tint.B, Tint.A}));
    return Send(*this, Cmd);
}

//沿用原附件的顶点和权重，把采样位置移动到目标页。
bool USericComponent::RemapAttachment(const FString& Slot, const FString& Attachment, int64 Page, FVector2D TopLeft, FVector2D BottomRight)
{
    auto Cmd = MakeShared<FJsonObject>();
    Cmd->SetStringField(TEXT("op"), TEXT("remap"));
    Cmd->SetStringField(TEXT("slot"), Slot);
    Cmd->SetStringField(TEXT("attachment"), Attachment);
    if (Page != 0) Cmd->SetNumberField(TEXT("page"), static_cast<double>(Page));
    Cmd->SetArrayField(TEXT("uv"), Numbers({TopLeft.X, TopLeft.Y, BottomRight.X, BottomRight.Y}));
    return Send(*this, Cmd);
}

//合图成功后返回已经被角色绑定的纹理。
UTexture2D* USericComponent::PackRuntimeAtlas(int64 Page, const TArray<FSericAtlasPart>& Parts, const TArray<uint8>& Pixels, int32 MaxSize, int32 Padding)
{
    auto Cmd = MakeShared<FJsonObject>();
    Cmd->SetStringField(TEXT("op"), TEXT("packAtlas"));
    Cmd->SetNumberField(TEXT("page"), static_cast<double>(Page));
    Cmd->SetNumberField(TEXT("maxSize"), MaxSize);
    Cmd->SetNumberField(TEXT("padding"), Padding);
    TArray<TSharedPtr<FJsonValue>> Items;
    for (const auto& Part : Parts)
    {
        auto Item = MakeShared<FJsonObject>();
        Item->SetStringField(TEXT("slot"), Part.Slot);
        Item->SetStringField(TEXT("attachment"), Part.Attachment);
        Item->SetNumberField(TEXT("width"), Part.Width);
        Item->SetNumberField(TEXT("height"), Part.Height);
        Items.Add(MakeShared<FJsonValueObject>(Item));
    }
    Cmd->SetArrayField(TEXT("parts"), Items);
    return Send(*this, Cmd, Pixels) ? RuntimePages.FindRef(Page).Get() : nullptr;
}
