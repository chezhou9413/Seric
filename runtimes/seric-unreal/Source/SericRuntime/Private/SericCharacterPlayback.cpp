#include "SericComponent.h"
#include "Engine/World.h"
#include "GameFramework/Actor.h"

//进入编辑器世界时展示角色首帧。
void USericComponent::OnRegister()
{
    Super::OnRegister();
    if (Character && GetWorld() && !GetWorld()->IsGameWorld())
    {
        const FString Saved = HighlightedSlot;
        if (LoadCharacter(Character) && !Saved.IsEmpty()) HighlightSlot(Saved);
    }
}

//预览组件移除时归还原生骨架。
void USericComponent::OnUnregister()
{
    if (GetWorld() && !GetWorld()->IsGameWorld()) ReleasePose();
    Super::OnUnregister();
}

//绑定引擎资产并立即构建首帧，纹理和字节都能随工程烘焙。
bool USericComponent::LoadCharacter(USericCharacterAsset* Asset)
{
    if (!Asset || !LoadBytes(Asset->Bytes)) return false;
    Character = Asset;
    AtlasTextures = Asset->Pages;
    MaterialCache.Reset();
    ApplyConfiguredSlotMaterials();
    seric_instance_evaluate(Instance, Skeleton, 0.f);
    seric_instance_build_render(Instance, Skeleton);
    RebuildProceduralMesh();
    return true;
}

//按原名查找动作，缺失时保留当前播放状态。
bool USericComponent::PlayAnimationByName(const FString& Name, bool bLoop, float MixDuration, int32 Track, float Alpha)
{
    int32 I = Character ? Character->Animations.IndexOfByKey(Name) : INDEX_NONE;
    if (!Instance || I == INDEX_NONE || Track < 0) return false;
    PlayAnimation(I, bLoop, MixDuration, Track, Alpha);
    return true;
}

//最后一套皮肤优先覆盖同一插槽。
bool USericComponent::SetSkinsByName(const TArray<FString>& Names)
{
    if (!Character || !Instance) return false;
    TArray<int32> Ids;
    for (const auto& Name : Names)
    {
        int32 Id = Character->Skins.IndexOfByKey(Name);
        if (Id == INDEX_NONE) return false;
        Ids.Add(Id);
    }
    SetSkins(Ids);
    return true;
}

//插槽和骨骼分别使用前缀，在 UE 挂接菜单中允许同名。
int32 USericComponent::FindSocketBone(FName Socket) const
{
    if (!Character) return INDEX_NONE;
    FString Name = Socket.ToString();
    if (Name.RemoveFromStart(TEXT("Bone."))) return Character->Bones.IndexOfByKey(Name);
    if (!Name.RemoveFromStart(TEXT("Slot."))) return INDEX_NONE;
    const int32 I = Character->Slots.IndexOfByKey(Name);
    return Character->SlotBones.IsValidIndex(I) ? Character->SlotBones[I] : INDEX_NONE;
}

//向引擎报告当前骨架是否有可用挂点。
bool USericComponent::HasAnySockets() const { return (Character && !Character->Bones.IsEmpty()) || Super::HasAnySockets(); }

//验证蓝图中使用的 socket 名称。
bool USericComponent::DoesSocketExist(FName Name) const { return FindSocketBone(Name) >= 0 || Super::DoesSocketExist(Name); }

//列出可直接用于 Attach Component To Component 的名称。
void USericComponent::QuerySupportedSockets(TArray<FComponentSocketDescription>& Out) const
{
    Super::QuerySupportedSockets(Out);
    if (!Character) return;
    for (const auto& Name : Character->Bones) Out.Emplace(FName(*(FString(TEXT("Bone.")) + Name)), EComponentSocketType::Bone);
    for (const auto& Name : Character->Slots) Out.Emplace(FName(*(FString(TEXT("Slot.")) + Name)), EComponentSocketType::Socket);
}

//将角色二维仿射矩阵的平移、旋转、带符号缩放转换到组件的 XZ 绘制平面。
FTransform USericComponent::GetSocketTransform(FName Name, ERelativeTransformSpace Space) const
{
    const int32 Index = FindSocketBone(Name);
    SericBoneTransform M{};
    if (!Instance || Index < 0 || !seric_instance_bone_world(Instance, Index, &M)) return Super::GetSocketTransform(Name, Space);
    const float Unit = FMath::Max(0.01f, PixelsPerUnit), XScale = FMath::Sqrt(M.a * M.a + M.c * M.c);
    const float ZScale = XScale > SMALL_NUMBER ? (M.a * M.d - M.b * M.c) / XScale : FMath::Sqrt(M.b * M.b + M.d * M.d);
    FTransform Local(FQuat(FVector(0, 1, 0), -FMath::Atan2(M.c, M.a)), FVector(M.tx / Unit, 0, M.ty / Unit), FVector(XScale, 1, ZScale));
    if (Space == RTS_Component || Space == RTS_ParentBoneSpace) return Local;
    FTransform World = Local * GetComponentTransform();
    return Space == RTS_Actor && GetOwner() ? World.GetRelativeTransform(GetOwner()->GetActorTransform()) : World;
}
