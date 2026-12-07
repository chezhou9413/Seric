#pragma once
#include "CoreMinimal.h"
#include "SericPlaybackEvent.generated.h"

//动作条目与作者设置的关键帧参数，可在蓝图中拆分读取。
USTRUCT(BlueprintType)
struct SERICRUNTIME_API FSericPlaybackEvent
{
    GENERATED_BODY()
    UPROPERTY(BlueprintReadOnly, Category="Seric") FString Kind;
    UPROPERTY(BlueprintReadOnly, Category="Seric") int32 Track = 0;
    UPROPERTY(BlueprintReadOnly, Category="Seric") int64 Entry = 0;
    UPROPERTY(BlueprintReadOnly, Category="Seric") int32 Animation = 0;
    UPROPERTY(BlueprintReadOnly, Category="Seric") float Seconds = 0.f;
    UPROPERTY(BlueprintReadOnly, Category="Seric") FString Marker;
    UPROPERTY(BlueprintReadOnly, Category="Seric") int32 Integer = 0;
    UPROPERTY(BlueprintReadOnly, Category="Seric") float Number = 0.f;
    UPROPERTY(BlueprintReadOnly, Category="Seric") FString Text;
};
