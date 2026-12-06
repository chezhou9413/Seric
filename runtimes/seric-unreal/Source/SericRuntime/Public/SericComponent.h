// Unreal Engine 5 蓝图可用 Seric 完整骨骼渲染组件（基于 UProceduralMeshComponent，支持多图集、混合模式、多皮肤与挂点碰撞框）
#pragma once

#include "CoreMinimal.h"
#include "ProceduralMeshComponent.h"
#include "SericCharacterAsset.h"
#include "seric.h"
#include "SericComponent.generated.h"

DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FOnSericEventSignature, const FString&, EventName);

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

    //清除指定动画轨道。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    void ClearTrack(int32 Track);

    //跳转主轨道并立即刷新网格与挂点。
    UFUNCTION(BlueprintCallable, Category="Seric|Animation")
    void Seek(float Seconds);

    //配置角色物理驱动。
    UFUNCTION(BlueprintCallable, Category="Seric|Physics")
    void SetSericPhysics(bool bEnabled, float Wind = 0.f, float Gravity = 1.f);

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
    UMaterialInstanceDynamic* ResolveBatchMaterial(int32 Section, uint32 TextureId, uint32 BlendMode, const FLinearColor& DarkColor);
    void IndexTexturePages();

    SericSkeleton* Skeleton = nullptr;
    SericInstance* Instance = nullptr;
    int32 LastSectionCount = 0;

    UPROPERTY(Transient)
    TArray<TObjectPtr<UMaterialInstanceDynamic>> MaterialCache;
    TMap<uint32, int32> TexturePages;
};
