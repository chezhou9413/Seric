#pragma once
#include "CoreMinimal.h"
class UMaterialInterface;

//返回可由项目编辑并随角色一起烘焙的默认混合材质。
UMaterialInterface* SericBlendMaterial(int32 Mode);
