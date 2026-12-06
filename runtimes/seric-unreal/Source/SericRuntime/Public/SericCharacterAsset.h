#pragma once

#include "Engine/DataAsset.h"
#include "Engine/Texture2D.h"
#include "Materials/MaterialInterface.h"
#include "SericCharacterAsset.generated.h"

class UAssetImportData;

//烘焙后的角色保留骨架字节、图集和名称索引，可直接作为蓝图资源引用。
UCLASS(BlueprintType)
class SERICRUNTIME_API USericCharacterAsset : public UDataAsset
{
    GENERATED_BODY()
public:
    UPROPERTY() TArray<uint8> Bytes;
    UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category="Seric") TArray<TObjectPtr<UTexture2D>> Pages;
    UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category="Seric") TArray<FString> Animations;
    UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category="Seric") TArray<FString> Skins;
    UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category="Seric") TArray<FString> Bones;
    UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category="Seric") TArray<FString> Slots;
    UPROPERTY() TArray<int32> SlotBones;
    UPROPERTY() TArray<TObjectPtr<UMaterialInterface>> BlendMaterials;
#if WITH_EDITORONLY_DATA
    UPROPERTY(VisibleAnywhere, Instanced, Category="Import") TObjectPtr<UAssetImportData> AssetImportData;
#endif
};
