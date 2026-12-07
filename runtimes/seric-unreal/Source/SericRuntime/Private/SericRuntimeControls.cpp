#include "SericComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/Texture2D.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"
#include "Misc/ScopeExit.h"

//Sequencer 设置时间属性时，在没有游戏 Tick 的编辑器内也能立即看到姿态。
void USericComponent::SetSampleSeconds(float Seconds)
{
    SampleSeconds = Seconds;
    if (bExternalClock) Seek(Seconds);
}

//直接采样一条轨道并同步角色插槽。
bool USericComponent::SampleTrack(int32 Track, int32 Animation, float Seconds, float Alpha)
{
    if (Track < 0 || !seric_instance_sample_track(Instance, Skeleton, Track, Animation, Seconds, Alpha)) return false;
    seric_instance_build_render(Instance, Skeleton);
    RebuildProceduralMesh();
    UpdateChildTransforms(EUpdateTransformFlags::OnlyUpdateIfUsingSocket);
    return true;
}

//先序列化动作名，中文和引号均由 JSON 写入器处理。
bool USericComponent::QueueAnimation(const FString& Animation, int32 Track, bool bLoop, float Delay, float Mix, float Alpha)
{
    TSharedRef<FJsonObject> Command = MakeShared<FJsonObject>();
    Command->SetStringField(TEXT("op"), TEXT("queue"));
    Command->SetStringField(TEXT("animation"), Animation);
    Command->SetNumberField(TEXT("track"), Track);
    Command->SetBoolField(TEXT("looping"), bLoop);
    Command->SetNumberField(TEXT("delay"), Delay);
    Command->SetNumberField(TEXT("mix"), Mix);
    Command->SetNumberField(TEXT("alpha"), Alpha);
    FString Request, Result;
    TArray<uint8> Output;
    FJsonSerializer::Serialize(Command, TJsonWriterFactory<>::Create(&Request));
    return RuntimeCommand(Request, {}, Result, Output);
}

//保持纹理在角色使用期间存活，解除绑定后交由引擎回收。
void USericComponent::BindRuntimePage(int64 Page, UTexture2D* Texture)
{
    if (Page <= 0 || Page > MAX_uint32) { UE_LOG(LogTemp, Error, TEXT("Seric 图集页编号越界")); return; }
    if (Texture) RuntimePages.Add(Page, Texture);
    else RuntimePages.Remove(Page);
}

//将固定的共享协议暴露给 C++ 和蓝图，生成的像素直接写入纹理页。
bool USericComponent::RuntimeCommand(const FString& Request, const TArray<uint8>& Pixels, FString& ResultJson, TArray<uint8>& ResultPixels)
{
    SericReply* Reply = seric_runtime_command(Instance, Skeleton, TCHAR_TO_UTF8(*Request), Pixels.GetData(), Pixels.Num());
    ResultPixels.Reset();
    if (!Reply)
    {
        ResultJson = UTF8_TO_TCHAR(seric_last_error());
        UE_LOG(LogTemp, Error, TEXT("Seric %s"), *ResultJson);
        return false;
    }
    ON_SCOPE_EXIT { seric_reply_free(Reply); };
    ResultJson = UTF8_TO_TCHAR(seric_reply_json(Reply));
    TSharedPtr<FJsonObject> Command;
    if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Request), Command)) return false;
    const FString Op = Command->GetStringField(TEXT("op"));
    if (Op == TEXT("events") || Op == TEXT("getTrack") || Op == TEXT("getQueue") || Op == TEXT("clearQueue"))
        return true;
    size_t Length = 0;
    const uint8* Data = seric_reply_pixels(Reply, &Length);
    if (Length)
    {
        TSharedPtr<FJsonObject> Atlas;
        if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(ResultJson), Atlas)) return false;
        const int32 Width = Atlas->GetIntegerField(TEXT("width"));
        const int32 Height = Atlas->GetIntegerField(TEXT("height"));
        auto* Texture = UTexture2D::CreateTransient(Width, Height, PF_R8G8B8A8);
        if (!Texture) { ResultJson = TEXT("无法创建运行时图集纹理"); return false; }
        auto& Bulk = Texture->GetPlatformData()->Mips[0].BulkData;
        void* Dest = Bulk.Lock(LOCK_READ_WRITE);
        FMemory::Memcpy(Dest, Data, Length);
        Bulk.Unlock();
        Texture->AddressX = Texture->AddressY = TA_Clamp;
        Texture->UpdateResource();
        BindRuntimePage(static_cast<int64>(Atlas->GetNumberField(TEXT("page"))), Texture);
        ResultPixels.Append(Data, static_cast<int32>(Length));
    }
    seric_instance_build_render(Instance, Skeleton);
    RebuildProceduralMesh();
    UpdateChildTransforms(EUpdateTransformFlags::OnlyUpdateIfUsingSocket);
    return true;
}

//先从原生数据复制整帧，再允许蓝图回调修改角色。
TArray<FSericPlaybackEvent> USericComponent::ReadPlaybackEvents() const
{
    TArray<FSericPlaybackEvent> Events;
    if (!seric_playback_event_count(Instance)) return Events;
    SericReply* Reply = seric_runtime_command(Instance, Skeleton, R"({"op":"events"})", nullptr, 0);
    if (!Reply) return Events;
    ON_SCOPE_EXIT { seric_reply_free(Reply); };
    TArray<TSharedPtr<FJsonValue>> Items;
    if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(FString(UTF8_TO_TCHAR(seric_reply_json(Reply)))), Items)) return Events;
    for (const auto& Item : Items)
    {
        const auto& Row = Item->AsObject();
        auto& Event = Events.AddDefaulted_GetRef();
        Event.Kind = Row->GetStringField(TEXT("kind"));
        Event.Track = Row->GetIntegerField(TEXT("track"));
        Event.Entry = static_cast<int64>(Row->GetNumberField(TEXT("entry")));
        Event.Animation = Row->GetIntegerField(TEXT("animation"));
        Event.Seconds = Row->GetNumberField(TEXT("time"));
        const TSharedPtr<FJsonObject>* Marker;
        if (Row->TryGetObjectField(TEXT("marker"), Marker))
        {
            Event.Marker = (*Marker)->GetStringField(TEXT("name"));
            Event.Integer = (*Marker)->GetIntegerField(TEXT("int_value"));
            Event.Number = (*Marker)->GetNumberField(TEXT("float_value"));
            Event.Text = (*Marker)->GetStringField(TEXT("string_value"));
        }
    }
    return Events;
}
