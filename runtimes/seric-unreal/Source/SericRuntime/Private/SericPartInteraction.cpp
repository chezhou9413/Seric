#include "SericComponent.h"
#include "UObject/UnrealType.h"

//Details 可以按名称直接选中隐藏在其他图层后面的部件。
TArray<FString> USericComponent::GetPreviewSlotOptions() const
{
    TArray<FString> Names{ FString() };
    if (Character) Names.Append(Character->Slots);
    return Names;
}

#if WITH_EDITOR
//在编辑器里切换选择时立刻刷新当前网格。
void USericComponent::PostEditChangeProperty(FPropertyChangedEvent& Event)
{
    if (Event.GetPropertyName() == GET_MEMBER_NAME_CHECKED(USericComponent, HighlightedSlot))
        HighlightSlot(HighlightedSlot);
    Super::PostEditChangeProperty(Event);
}
#endif

//把相机射线变换到组件局部空间，在角色 XZ 平面上进行点选。
TArray<FString> USericComponent::PickSlotsFromRay(FVector Origin, FVector Direction) const
{
    const FTransform& Transform = GetComponentTransform();
    const FVector Start = Transform.InverseTransformPosition(Origin);
    const FVector Delta = Transform.InverseTransformVector(Direction);
    if (FMath::IsNearlyZero(Delta.Y)) return {};
    const double T = -Start.Y / Delta.Y;
    return T >= 0 ? PickSlotsAtWorldLocation(Origin + T * Direction) : TArray<FString>();
}

//按渲染顺序查询实际网格与图集覆盖，无需给每个插槽创建碰撞体。
TArray<FString> USericComponent::PickSlotsAtWorldLocation(FVector WorldLocation) const
{
    TArray<FString> Hits;
    if (!Instance || !Character) return Hits;
    const FVector Local = GetComponentTransform().InverseTransformPosition(WorldLocation);
    const float Unit = FMath::Max(.01f, PixelsPerUnit);
    TArray<uint32> Indices;
    Indices.SetNumUninitialized(Character->Slots.Num());
    const uint32 Count = seric_instance_pick_slots(Instance, Skeleton, Local.X*Unit, Local.Z*Unit, Indices.GetData(), Indices.Num());
    for (uint32 I = 0; I < Count; ++I) Hits.Add(Character->Slots[Indices[I]]);
    return Hits;
}

//刷新显示时保留播放时钟，不触发动画事件。
bool USericComponent::HighlightSlot(const FString& SlotName)
{
    if (!Character || !Instance) return false;
    const int32 Index = SlotName.IsEmpty() ? INDEX_NONE : Character->Slots.IndexOfByKey(SlotName);
    if (Index == INDEX_NONE && !SlotName.IsEmpty()) return false;
    if (!seric_instance_highlight_slot(Instance, Index)) return false;
    HighlightedSlot = SlotName;
    seric_instance_build_render(Instance, Skeleton);
    RebuildProceduralMesh();
    return true;
}

//移除一层动作，其他轨道继续播放。
void USericComponent::ClearTrack(int32 Track) { PlayAnimation(-1, false, 0, Track, 1); }

//绝对时间采样直接刷新当前画面及插槽挂件。
void USericComponent::Seek(float Seconds)
{
    if (!Instance || !FMath::IsFinite(Seconds)) return;
    ResetSericPhysics();
    seric_instance_evaluate(Instance, Skeleton, FMath::Max(0.f, Seconds));
    seric_instance_build_render(Instance, Skeleton);
    RebuildProceduralMesh();
    UpdateChildTransforms(EUpdateTransformFlags::OnlyUpdateIfUsingSocket);
}

//设置风力和重力后由下一次姿态求值应用。
void USericComponent::SetSericPhysics(bool bEnabled, float Wind, float Gravity)
{
    if (Instance) seric_instance_set_physics_params(Instance, bEnabled, Wind, Gravity);
}

//清除实时物理积分状态。
void USericComponent::ResetSericPhysics()
{
    PreviousPhysicsLocation = GetComponentLocation();
    if (Instance) seric_instance_reset_physics(Instance);
}

//把额外的骨架平面位移交给下一次物理积分。
bool USericComponent::TranslatePhysics(float Dx, float Dy)
{
    return Instance && seric_instance_translate_physics(Instance, Dx, Dy);
}
