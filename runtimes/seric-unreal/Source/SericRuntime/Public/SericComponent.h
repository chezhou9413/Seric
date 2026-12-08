// Unreal Engine 5 蓝图可用 Seric 完整骨骼渲染组件（基于 UProceduralMeshComponent，支持多图集、混合模式、多皮肤与挂点碰撞框）
#pragma once

#include "CoreMinimal.h"
#include "ProceduralMeshComponent.h"
#include "SericCharacterAsset.h"
#include "seric.h"
#include "SericPlaybackEvent.h"
#include "SericTrackOptions.h"
#include "SericComponent.generated.h"

DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FOnSericEventSignature, const FString&, EventName);

DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FOnSericPlayback, const FSericPlaybackEvent&, Event);

UCLASS(ClassGroup=(Seric), meta=(BlueprintSpawnableComponent))
class SERICRUNTIME_API USericComponent : public UProceduralMeshComponent
{
    GENERATED_BODY()

public:
    USericComponent(const FObjectInitializer& ObjectInitializer);

    UPROPERTY(EditAnywhere, BlueprintReadOnly, Category="Seric")
    TObjectPtr<USericCharacterAsset> Character;

    //读取导入的角色，自动绑定图集和默认材质。
    UFUNCTION(BlueprintCallable, Category="Seric")
    bool LoadCharacter(USericCharacterAsset* Asset);

    //按动作名驱动角色。
    UFUNCTION(BlueprintCallable, Category="Seric")
    bool PlayAnimationByName(const FString& Name, bool bLoop = true, float MixDuration = 0.2f, int32 Track = 0, float Alpha = 1.0f);

    //整套装扮查找成功后一次应用。
    UFUNCTION(BlueprintCallable, Category="Seric")
    bool SetSkinsByName(const TArray<FString>& Names);

    //世界空间射线与角色的真实绘制平面相交，返回从前到后的可见插槽名称。
    UFUNCTION(BlueprintCallable, Category="Seric|Picking")
    TArray<FString> PickSlotsFromRay(FVector WorldOrigin, FVector WorldDirection) const;

    //直接在绘制面上用世界坐标查询插槽。
    UFUNCTION(BlueprintCallable, Category="Seric|Picking")
    TArray<FString> PickSlotsAtWorldLocation(FVector WorldLocation) const;

    //保持选中部件原色，空名称清除。可从蓝图或编辑器模式调用。
    UFUNCTION(BlueprintCallable, Category="Seric|Picking")
    bool HighlightSlot(const FString& SlotName);

    UPROPERTY(EditInstanceOnly, BlueprintReadOnly, Transient, Category="Seric|Picking", meta=(GetOptions="GetPreviewSlotOptions"))
    FString HighlightedSlot;

    //供 Details 的名称选择器列出可用插槽。
    UFUNCTION()
    TArray<FString> GetPreviewSlotOptions() const;

    //追加动作，负延迟从前一个动作的尾部提前混入。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    bool QueueAnimation(const FString& Animation, int32 Track = 0, bool bLoop = false, float Delay = 0.f, float Mix = 0.2f, float Alpha = 1.f);

    //对单轨道进行局部修改。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    bool SetTrackOptions(int32 Track, const FSericTrackOptions& Options);

    //在角色平面使用丝线局部缩放和斜切角。
    UFUNCTION(BlueprintCallable, Category="Seric|Rig")
    bool SetBoneChannels(const FString& Bone, bool bScale, FVector2D Scale, bool bShear, FVector2D Shear);

    //启用单个约束的混合覆盖，关闭后恢复动画。
    UFUNCTION(BlueprintCallable, Category="Seric|Rig")
    bool SetConstraintMix(const FString& Constraint, bool bOverride, float Mix);

    //只改变当前角色的插槽乘色。
    UFUNCTION(BlueprintCallable, Category="Seric|Rendering")
    bool SetSlotTint(const FString& Slot, bool bOverride, FLinearColor Tint);

    //用运行时纹理页重映射附件，设为零恢复原图。
    UFUNCTION(BlueprintCallable, Category="Seric|Rendering")
    bool RemapAttachment(const FString& Slot, const FString& Attachment, int64 Page, FVector2D TopLeft, FVector2D BottomRight);

    //自动打包、上传并绑定换装图集，输入行从上向下排列。
    UFUNCTION(BlueprintCallable, Category="Seric|Rendering")
    UTexture2D* PackRuntimeAtlas(int64 Page, const TArray<FSericAtlasPart>& Parts, const TArray<uint8>& Pixels, int32 MaxSize = 2048, int32 Padding = 1);

    //读写共享控制协议，合图像素使用单独的字节数组并自动上传。
    UFUNCTION(BlueprintCallable, Category="Seric", meta=(AutoCreateRefTerm="Pixels"))
    bool RuntimeCommand(const FString& Request, const TArray<uint8>& Pixels, FString& ResultJson, TArray<uint8>& ResultPixels);

    //注册游戏资源作为运行时附件的目标纹理页。
    UFUNCTION(BlueprintCallable, Category="Seric|Rendering")
    void BindRuntimePage(int64 Page, UTexture2D* Texture);

    //Sequencer 可以对采样秒数打关键帧。
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric|Animation")
    bool bExternalClock = false;

    UPROPERTY(EditAnywhere, Interp, BlueprintReadWrite, Category="Seric|Animation")
    float SampleSeconds = 0.f;

    //属性动画通过同名 setter 刷新编辑器和游戏中的画面。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    void SetSampleSeconds(float Seconds);

    //给外部动画图采样独立的角色轨道。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    bool SampleTrack(int32 Track, int32 Animation, float Seconds, float Alpha = 1.f);

    UPROPERTY(BlueprintAssignable, Category="Seric|Animation")
    FOnSericPlayback OnPlaybackEvent;

    //清除指定动画轨道。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    void ClearTrack(int32 Track);

    //跳转主轨道并立即刷新网格与挂点。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    void Seek(float Seconds);

    //配置角色物理驱动。
    UFUNCTION(BlueprintCallable, Category="Seric|Physics")
    void SetSericPhysics(bool bEnabled, float Wind = 0.f, float Gravity = 1.f);

    //提交额外的骨架像素位移，横轴和纵轴对应组件局部 X 和 Z。
    UFUNCTION(BlueprintCallable, Category="Seric|Physics")
    bool TranslatePhysics(float Dx, float Dy);

    //重置传送前积累的物理状态。
    UFUNCTION(BlueprintCallable, Category="Seric|Physics")
    void ResetSericPhysics();

    virtual bool DoesSocketExist(FName InSocketName) const override;
    virtual FTransform GetSocketTransform(FName InSocketName, ERelativeTransformSpace TransformSpace = RTS_World) const override;
    virtual void QuerySupportedSockets(TArray<FComponentSocketDescription>& OutSockets) const override;
    virtual bool HasAnySockets() const override;

    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric")
    FString SrbAssetPath;

    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric")
    float PixelsPerUnit = 1.0f;

    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric|Rendering")
    TArray<TObjectPtr<UTexture2D>> AtlasTextures;

    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric|Rendering")
    TObjectPtr<UMaterialInterface> NormalMaterial;

    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric|Rendering")
    TObjectPtr<UMaterialInterface> AdditiveMaterial;

    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric|Rendering")
    TObjectPtr<UMaterialInterface> MultiplyMaterial;

    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric|Rendering")
    TObjectPtr<UMaterialInterface> ScreenMaterial;

    // 按插槽原名绑定的自定义材质覆盖（如火焰/溶解/噪声置换材质），未配置插槽继续走默认合批。
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric|Rendering")
    TMap<FName, TObjectPtr<UMaterialInterface>> CustomSlotMaterials;

    UPROPERTY(BlueprintAssignable, Category="Seric")
    FOnSericEventSignature OnSericEvent;

    UFUNCTION(BlueprintCallable, Category="Seric")
    bool LoadSrbFromFile(const FString& AbsolutePath);

    UFUNCTION(BlueprintCallable, Category="Seric")
    void PlayAnimation(int32 AnimIndex, bool bLoop = true, float MixDuration = 0.2f, int32 Track = 0, float Alpha = 1.0f);

    UFUNCTION(BlueprintCallable, Category="Seric")
    void SetSkin(int32 SkinIndex);

    UFUNCTION(BlueprintCallable, Category="Seric")
    void SetSkins(const TArray<int32>& SkinIndices);

    UFUNCTION(BlueprintCallable, Category="Seric")
    bool GetBoneWorldLocation(int32 BoneIndex, FVector& OutLocation) const;

    UFUNCTION(BlueprintCallable, Category="Seric")
    bool GetPointWorldTransform(int32 SlotIndex, FVector& OutLocation, float& OutRotationDeg) const;

    UFUNCTION(BlueprintCallable, Category="Seric")
    bool HitTestBoundingBox(int32 SlotIndex, FVector WorldLocation) const;

    // 按插槽原名替换为自定义材质，传入空指针恢复默认合批。
    UFUNCTION(BlueprintCallable, Category="Seric|Rendering")
    bool SetSlotMaterial(FName SlotName, UMaterialInterface* Material);

    // 清除全部插槽的自定义材质覆盖并恢复默认合批。
    UFUNCTION(BlueprintCallable, Category="Seric|Rendering")
    void ClearSlotMaterials();

protected:
#if WITH_EDITOR
    virtual void PostEditChangeProperty(FPropertyChangedEvent& Event) override;
#endif
    virtual void OnRegister() override;
    virtual void OnUnregister() override;
    virtual void BeginPlay() override;
    virtual void EndPlay(const EEndPlayReason::Type EndPlayReason) override;
    virtual void TickComponent(float DeltaTime, ELevelTick TickType, FActorComponentTickFunction* ThisTickFunction) override;

private:
    bool LoadBytes(const TArray<uint8>& Bytes);
    int32 FindSocketBone(FName Socket) const;
    void ReleasePose();
    void RebuildProceduralMesh();
    UMaterialInstanceDynamic* ResolveBatchMaterial(int32 Section, uint32 TextureId, uint32 BlendMode, uint32 MaterialId, const FLinearColor& DarkColor);
    void IndexTexturePages();
    uint32 RegisterCustomMaterial(UMaterialInterface* Material);
    void ApplyConfiguredSlotMaterials();

    SericSkeleton* Skeleton = nullptr;
    SericInstance* Instance = nullptr;
    FVector PreviousPhysicsLocation = FVector::ZeroVector;
    int32 LastSectionCount = 0;

    UPROPERTY(Transient)
    TArray<TObjectPtr<UMaterialInstanceDynamic>> MaterialCache;
    TMap<uint32, int32> TexturePages;
    UPROPERTY(Transient)
    TMap<int64, TObjectPtr<UTexture2D>> RuntimePages;
    UPROPERTY(Transient)
    TMap<uint32, TObjectPtr<UMaterialInterface>> CustomMaterialById;
    uint32 NextCustomMaterialId = 1;
    TArray<FSericPlaybackEvent> ReadPlaybackEvents() const;
};
