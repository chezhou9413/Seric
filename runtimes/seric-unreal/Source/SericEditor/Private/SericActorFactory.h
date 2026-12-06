#pragma once
#include "ActorFactories/ActorFactory.h"
#include "SericActorFactory.generated.h"

//将 Content Browser 中的角色资产拖放为关卡 Actor。
UCLASS()
class USericActorFactory : public UActorFactory
{
    GENERATED_BODY()
public:
    USericActorFactory();
    virtual bool CanCreateActorFrom(const FAssetData& AssetData, FText& OutErrorMsg) override;
    virtual void PostSpawnActor(UObject* Asset, AActor* NewActor) override;
    virtual void PostCreateBlueprint(UObject* Asset, AActor* CDO) override;
};
