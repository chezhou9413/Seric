#pragma once
#include "CoreMinimal.h"
#include "SericTrackOptions.generated.h"

//勾选需要写入的通道，其余参数继续使用当前条目的值。
USTRUCT(BlueprintType)
struct SERICRUNTIME_API FSericTrackOptions
{
    GENERATED_BODY()
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") bool bSetSpeed = false;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") float Speed = 1;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") bool bSetAlpha = false;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") float Alpha = 1;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") bool bSetRange = false;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") float Start = 0;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") float End = 0;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") bool bSetTime = false;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") float Seconds = 0;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") bool bSetLooping = false;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") bool bLooping = false;
};

//输入图块顺序与上传的 RGBA8 数据顺序相同。
USTRUCT(BlueprintType)
struct SERICRUNTIME_API FSericAtlasPart
{
    GENERATED_BODY()
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") FString Slot;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") FString Attachment;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") int32 Width = 0;
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Seric") int32 Height = 0;
};
