// Unreal Engine 5 SericComponent 实现：加载 .srb、解算骨骼、按批次构建 UProceduralMeshComponent 多图集网格并暴露挂点与碰撞框

#include "SericComponent.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/FileHelper.h"
#include "Engine/Texture2D.h"

USericComponent::USericComponent(const FObjectInitializer& ObjectInitializer)
    : Super(ObjectInitializer)
{
    PrimaryComponentTick.bCanEverTick = true;
    bUseAsyncCooking = false;
}

void USericComponent::BeginPlay()
{
    Super::BeginPlay();
    if (Character)
    {
        LoadCharacter(Character);
    }
    else if (!SrbAssetPath.IsEmpty())
    {
        LoadSrbFromFile(SrbAssetPath);
    }
}

void USericComponent::EndPlay(const EEndPlayReason::Type EndPlayReason)
{
    ReleasePose();
    Super::EndPlay(EndPlayReason);
}

//编辑器预览与游戏退出共用释放入口。
void USericComponent::ReleasePose()
{
    if (Instance) { seric_instance_free(Instance); Instance = nullptr; }
    if (Skeleton) { seric_skeleton_free(Skeleton); Skeleton = nullptr; }
    MaterialCache.Empty();
    RuntimePages.Reset();
    CustomMaterialById.Reset();
    NextCustomMaterialId = 1;
}

bool USericComponent::LoadSrbFromFile(const FString& AbsolutePath)
{
    TArray<uint8> Bytes;
    if (!FFileHelper::LoadFileToArray(Bytes, *AbsolutePath))
    {
        UE_LOG(LogTemp, Error, TEXT("Seric 无法读取骨架 %s"), *AbsolutePath);
        return false;
    }
    if (!LoadBytes(Bytes)) return false;
    Character = NewObject<USericCharacterAsset>(this, NAME_None, RF_Transient);
    Character->Bytes = MoveTemp(Bytes);
    Character->Pages = AtlasTextures;
    auto ReadNames = [this](uint32 Kind, uint32 Count, TArray<FString>& Names)
    {
        TArray<char> Utf8;
        Names.Reserve(Count);
        for (uint32 I = 0; I < Count; ++I)
        {
            Utf8.SetNumUninitialized(int32(seric_skeleton_name(Skeleton, Kind, I, nullptr, 0)) + 1);
            seric_skeleton_name(Skeleton, Kind, I, Utf8.GetData(), Utf8.Num());
            Names.Emplace(UTF8_TO_TCHAR(Utf8.GetData()));
        }
    };
    ReadNames(SERIC_BONE, seric_skeleton_bone_count(Skeleton), Character->Bones);
    ReadNames(SERIC_SLOT, seric_skeleton_slot_count(Skeleton), Character->Slots);
    ReadNames(SERIC_ANIMATION, seric_skeleton_animation_count(Skeleton), Character->Animations);
    ReadNames(SERIC_SKIN, seric_skeleton_skin_count(Skeleton), Character->Skins);
    for (int32 I = 0; I < Character->Slots.Num(); ++I)
        Character->SlotBones.Add(seric_skeleton_parent(Skeleton, SERIC_SLOT, I));
    ApplyConfiguredSlotMaterials();
    Seek(0.f);
    return true;
}

//完整解析新骨架后再替换正在渲染的角色。
bool USericComponent::LoadBytes(const TArray<uint8>& Bytes)
{
    SericSkeleton* Next = seric_skeleton_load_srb(Bytes.GetData(), static_cast<size_t>(Bytes.Num()));
    if (!Next) { UE_LOG(LogTemp, Error, TEXT("Seric 骨架无效：%s"), UTF8_TO_TCHAR(seric_last_error())); return false; }
    SericInstance* Pose = seric_instance_create(Next);
    if (!Pose) { seric_skeleton_free(Next); UE_LOG(LogTemp, Error, TEXT("Seric 无法创建运行实例")); return false; }
    if (Instance) seric_instance_free(Instance);
    if (Skeleton) seric_skeleton_free(Skeleton);
    RuntimePages.Reset();
    CustomMaterialById.Reset();
    NextCustomMaterialId = 1;
    Skeleton = Next;
    Instance = Pose;
    PreviousPhysicsLocation = GetComponentLocation();
    HighlightedSlot.Reset();
    IndexTexturePages();
    return true;
}

//记录图集纹理的实际 ID，以资源表顺序匹配组件上的纹理列表。
void USericComponent::IndexTexturePages()
{
    TexturePages.Reset();
    for (uint32 i = 0; i < seric_skeleton_texture_count(Skeleton); ++i)
    {
        uint32 Id;
        if (seric_skeleton_texture_info(Skeleton, i, &Id, nullptr, nullptr, nullptr, 0)) TexturePages.Add(Id, int32(i));
    }
}

void USericComponent::PlayAnimation(int32 AnimIndex, bool bLoop, float MixDuration, int32 Track, float Alpha)
{
    if (Track >= 0 && Instance && Skeleton)
    {
        seric_instance_set_track(Instance, Skeleton, static_cast<uint32>(Track), AnimIndex, bLoop, Alpha, MixDuration);
    }
}

void USericComponent::SetSkin(int32 SkinIndex)
{
    TArray<int32> Skins;
    if (SkinIndex >= 0) Skins.Add(SkinIndex);
    SetSkins(Skins);
}

void USericComponent::SetSkins(const TArray<int32>& SkinIndices)
{
    if (Instance && Skeleton)
    {
        seric_instance_set_skins(
            Instance, Skeleton,
            SkinIndices.IsEmpty() ? nullptr : SkinIndices.GetData(),
            static_cast<uint32>(SkinIndices.Num())
        );
        seric_instance_refresh(Instance, Skeleton);
        seric_instance_build_render(Instance, Skeleton);
        RebuildProceduralMesh();
        UpdateChildTransforms(EUpdateTransformFlags::OnlyUpdateIfUsingSocket);
    }
}

bool USericComponent::GetBoneWorldLocation(int32 BoneIndex, FVector& OutLocation) const
{
    if (!Instance || BoneIndex < 0) return false;
    SericBoneTransform M{};
    if (!seric_instance_bone_world(Instance, static_cast<uint32>(BoneIndex), &M)) return false;
    const float Scale = FMath::Max(0.01f, PixelsPerUnit);
    OutLocation = GetComponentTransform().TransformPosition(FVector(M.tx / Scale, 0.0f, M.ty / Scale));
    return true;
}

bool USericComponent::GetPointWorldTransform(int32 SlotIndex, FVector& OutLocation, float& OutRotationDeg) const
{
    if (!Instance || !Skeleton || SlotIndex < 0) return false;
    float X = 0.0f, Y = 0.0f, Rot = 0.0f;
    if (!seric_instance_point_world(Instance, Skeleton, static_cast<uint32>(SlotIndex), &X, &Y, &Rot)) return false;
    const float Scale = FMath::Max(0.01f, PixelsPerUnit);
    OutLocation = GetComponentTransform().TransformPosition(FVector(X / Scale, 0.0f, Y / Scale));
    const float Angle = FMath::DegreesToRadians(Rot);
    const FVector Axis = GetComponentTransform().TransformVector(FVector(FMath::Cos(Angle), 0, FMath::Sin(Angle)));
    OutRotationDeg = FMath::RadiansToDegrees(FMath::Atan2(Axis.Z, Axis.X));
    return true;
}

bool USericComponent::HitTestBoundingBox(int32 SlotIndex, FVector WorldLocation) const
{
    if (!Instance || !Skeleton || SlotIndex < 0) return false;
    const FVector Local = GetComponentTransform().InverseTransformPosition(WorldLocation);
    const float Scale = FMath::Max(0.01f, PixelsPerUnit);
    return seric_instance_bounding_box_hit_test(Instance, Skeleton, static_cast<uint32>(SlotIndex), Local.X * Scale, Local.Z * Scale);
}

UMaterialInstanceDynamic* USericComponent::ResolveBatchMaterial(int32 Section, uint32 TextureId, uint32 BlendMode, uint32 MaterialId, const FLinearColor& DarkColor)
{
    UMaterialInterface* Base = nullptr;
    if (MaterialId != 0)
    {
        if (const TObjectPtr<UMaterialInterface>* Custom = CustomMaterialById.Find(MaterialId))
            Base = Custom->Get();
    }
    if (!Base)
    {
        Base = BlendMode == 1 ? AdditiveMaterial.Get() : BlendMode == 2 ? MultiplyMaterial.Get()
            : BlendMode == 3 ? ScreenMaterial.Get() : NormalMaterial.Get();
    }
    if (!Base && Character && Character->BlendMaterials.IsValidIndex(BlendMode))
        Base = Character->BlendMaterials[BlendMode].Get();
    if (!Base) Base = NormalMaterial;
    if (!Base) return nullptr;

    UMaterialInstanceDynamic* Mid = MaterialCache[Section];
    if (!Mid || Mid->Parent != Base)
    {
        Mid = UMaterialInstanceDynamic::Create(Base, this);
        MaterialCache[Section] = Mid;
    }
    if (Mid)
    {
        const int32* Page = TexturePages.Find(TextureId);
        UTexture* Texture = TextureId && Page && AtlasTextures.IsValidIndex(*Page) ? AtlasTextures[*Page].Get() : nullptr;
        if (const auto* Runtime = RuntimePages.Find(TextureId)) Texture = Runtime->Get();
        Mid->SetTextureParameterValue(TEXT("MainTex"), Texture);
        Mid->SetVectorParameterValue(TEXT("DarkColor"), DarkColor);
    }
    return Mid;
}

void USericComponent::RebuildProceduralMesh()
{
    uint32 VCount = 0, ICount = 0, CCount = 0;
    const SericVertex* Verts = seric_instance_vertices(Instance, &VCount);
    const uint32* Indices = seric_instance_indices(Instance, &ICount);
    const SericRenderCommand* Cmds = seric_instance_commands(Instance, &CCount);
    if (VCount == 0 || ICount == 0 || CCount == 0)
    {
        ClearAllMeshSections();
        for (int32 i=0; i<LastSectionCount; ++i) SetMaterial(i, nullptr);
        MaterialCache.Reset();
        LastSectionCount = 0;
        return;
    }

    const float InvScale = 1.0f / FMath::Max(0.01f, PixelsPerUnit);
    TArray<FVector> Positions;
    TArray<FVector> Normals;
    TArray<FVector2D> UVs;
    TArray<FLinearColor> Colors;
    TArray<FProcMeshTangent> Tangents;
    TArray<int32> Tris;
    MaterialCache.SetNum(CCount);
    for (uint32 c = 0; c < CCount; ++c)
    {
        const auto& Cmd = Cmds[c];
        uint32 Lo = VCount, Hi = 0;
        for (uint32 k = 0; k < Cmd.index_count; ++k)
        {
            const uint32 Idx = Indices[Cmd.index_offset+k];
            Lo = FMath::Min(Lo,Idx); Hi = FMath::Max(Hi,Idx);
        }
        if (Lo > Hi || Hi >= VCount) { ClearMeshSection(c); continue; }
        const uint32 Count = Hi-Lo+1;
        Positions.SetNumUninitialized(Count); Normals.SetNumUninitialized(Count);
        UVs.SetNumUninitialized(Count); Colors.SetNumUninitialized(Count);
        for (uint32 i=0; i<Count; ++i)
        {
            const auto& V = Verts[Lo+i];
            Positions[i] = FVector(V.x*InvScale,0,V.y*InvScale);
            Normals[i] = FVector(0,-1,0); UVs[i] = FVector2D(V.u,V.v);
            Colors[i] = FLinearColor(V.r,V.g,V.b,V.a);
        }
        Tris.SetNumUninitialized(Cmd.index_count);
        const FProcMeshSection* Existing = GetProcMeshSection(c);
        bool SameTopology = Existing && Existing->ProcVertexBuffer.Num() == int32(Count)
            && Existing->ProcIndexBuffer.Num() == int32(Cmd.index_count);
        for (uint32 k=0; k<Cmd.index_count; ++k)
        {
            Tris[k] = int32(Indices[Cmd.index_offset+k]-Lo);
            SameTopology = SameTopology && Existing->ProcIndexBuffer[k] == uint32(Tris[k]);
        }
        if (SameTopology) UpdateMeshSection_LinearColor(c, Positions, Normals, UVs, Colors, Tangents);
        else CreateMeshSection_LinearColor(c, Positions, Tris, Normals, UVs, Colors, Tangents, false);
        float DR = 0.0f, DG = 0.0f, DB = 0.0f;
        seric_instance_command_dark_color(Instance, c, &DR, &DG, &DB);
        const uint32 MaterialId = seric_instance_command_material(Instance, c);
        UMaterialInstanceDynamic* Mid = ResolveBatchMaterial(int32(c), Cmd.texture_id, Cmd.blend_mode, MaterialId, FLinearColor(DR, DG, DB, 1.0f));
        if (GetMaterial(c) != Mid) SetMaterial(c, Mid);
    }
    for (int32 old = static_cast<int32>(CCount); old < LastSectionCount; ++old)
    {
        ClearMeshSection(old);
        SetMaterial(old, nullptr);
    }
    LastSectionCount = static_cast<int32>(CCount);
}

void USericComponent::TickComponent(float DeltaTime, ELevelTick TickType, FActorComponentTickFunction* ThisTickFunction)
{
    Super::TickComponent(DeltaTime, TickType, ThisTickFunction);
    if (!Instance || !Skeleton) return;

    if (bExternalClock) { Seek(SampleSeconds); return; }
    const FVector Location = GetComponentLocation();
    const FVector Movement = Location - PreviousPhysicsLocation;
    PreviousPhysicsLocation = Location;
    if (DeltaTime > 0.f && !Movement.IsZero())
    {
        const FVector Local = GetComponentTransform().InverseTransformVector(Movement) * FMath::Max(0.01f, PixelsPerUnit);
        TranslatePhysics(Local.X, Local.Z);
    }
    seric_instance_update(Instance, Skeleton, DeltaTime);
    const auto Events = ReadPlaybackEvents();
    seric_instance_build_render(Instance, Skeleton);
    RebuildProceduralMesh();
    UpdateChildTransforms(EUpdateTransformFlags::OnlyUpdateIfUsingSocket);
    for (const auto& Event : Events)
    {
        OnPlaybackEvent.Broadcast(Event);
        if (Event.Kind == TEXT("event")) OnSericEvent.Broadcast(Event.Marker);
    }
}
