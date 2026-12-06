#pragma once

#include "GameFramework/Actor.h"
#include "SericComponent.h"
#include "SericCharacterActor.generated.h"

//角色资产拖入关卡后生成的蓝图可扩展 Actor。
UCLASS(Blueprintable)
class SERICRUNTIME_API ASericCharacterActor : public AActor
{
    GENERATED_BODY()
public:
    //根组件承担整套角色网格和挂点。
    ASericCharacterActor()
    {
        Player = CreateDefaultSubobject<USericComponent>(TEXT("SericPlayer"));
        SetRootComponent(Player);
    }
    UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category="Seric") TObjectPtr<USericComponent> Player;
};
