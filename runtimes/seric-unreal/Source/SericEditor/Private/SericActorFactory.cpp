#include "SericActorFactory.h"
#include "AssetRegistry/AssetData.h"
#include "SericCharacterActor.h"

//默认创建包含 Seric 播放组件的 Actor。
USericActorFactory::USericActorFactory()
{
    DisplayName = FText::FromString(TEXT("Seric 角色"));
    NewActorClass = ASericCharacterActor::StaticClass();
}

//只接受 Seric 角色资产。
bool USericActorFactory::CanCreateActorFrom(const FAssetData& AssetData, FText& OutErrorMsg)
{
    return AssetData.IsValid() && AssetData.GetClass() && AssetData.GetClass()->IsChildOf(USericCharacterAsset::StaticClass());
}

//放入关卡时立即生成首帧。
void USericActorFactory::PostSpawnActor(UObject* Asset, AActor* NewActor)
{
    CastChecked<ASericCharacterActor>(NewActor)->Player->LoadCharacter(CastChecked<USericCharacterAsset>(Asset));
}

//由角色创建蓝图时，把硬引用保存到默认组件。
void USericActorFactory::PostCreateBlueprint(UObject* Asset, AActor* CDO)
{
    CastChecked<ASericCharacterActor>(CDO)->Player->Character = CastChecked<USericCharacterAsset>(Asset);
}
