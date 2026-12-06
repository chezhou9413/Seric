#include "SericCharacterFactory.h"
#include "SericCharacterAsset.h"
#include "SericBlendMaterials.h"
#include "AssetImportTask.h"
#include "AssetToolsModule.h"
#include "IAssetTools.h"
#include "EditorFramework/AssetImportData.h"
#include "Dom/JsonObject.h"
#include "Misc/FileHelper.h"
#include "Misc/PackageName.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "seric.h"

//在 Content Browser 的导入对话框登记角色格式。
USericCharacterFactory::USericCharacterFactory()
{
    SupportedClass = USericCharacterAsset::StaticClass();
    bEditorImport = true;
    Formats.Add(TEXT("srb;Seric 角色"));
}

//验证骨架及所有图集来源后，使用 AssetTools 生成可烘焙的纹理引用。
UObject* USericCharacterFactory::FactoryCreateFile(UClass* InClass, UObject* InParent, FName InName, EObjectFlags Flags,
    const FString& Filename, const TCHAR* Parms, FFeedbackContext* Warn, bool& bOutOperationCanceled)
{
    bOutOperationCanceled = false;
    TArray<uint8> Bytes;
    if (!FFileHelper::LoadFileToArray(Bytes, *Filename)) return nullptr;
    SericSkeleton* Check = seric_skeleton_load_srb(Bytes.GetData(), static_cast<size_t>(Bytes.Num()));
    if (!Check) { UE_LOG(LogTemp, Error, TEXT("Seric 无法导入：%s"), UTF8_TO_TCHAR(seric_last_error())); return nullptr; }
    const size_t MetaLen = seric_skeleton_meta_json(Check, nullptr, 0);
    TArray<ANSICHAR> MetaBuf;
    MetaBuf.SetNumZeroed(static_cast<int32>(MetaLen) + 1);
    if (MetaLen == 0 || seric_skeleton_meta_json(Check, MetaBuf.GetData(), static_cast<size_t>(MetaBuf.Num())) != MetaLen)
    {
        seric_skeleton_free(Check);
        UE_LOG(LogTemp, Error, TEXT("Seric 读取骨架元数据失败"));
        return nullptr;
    }
    seric_skeleton_free(Check);
    FUTF8ToTCHAR Payload(MetaBuf.GetData(), static_cast<int32>(MetaLen));
    TSharedPtr<FJsonObject> Json;
    auto Reader = TJsonReaderFactory<>::Create(FString(Payload.Length(), Payload.Get()));
    if (!FJsonSerializer::Deserialize(Reader, Json) || !Json) return nullptr;
    const FString Folder = FPackageName::GetLongPackagePath(InParent->GetOutermost()->GetName()) + TEXT("/") + InName.ToString() + TEXT("_Textures");
    TArray<UAssetImportTask*> Tasks;
    for (const auto& Page : Json->GetArrayField(TEXT("textures")))
    {
        const auto& Obj = Page->AsObject();
        const FString Relative = Obj->GetStringField(TEXT("path"));
        FString Source = FPaths::ConvertRelativePathToFull(FPaths::GetPath(Filename), Relative);
        if (!FPaths::IsRelative(Relative) || !FPaths::FileExists(Source))
        {
            UE_LOG(LogTemp, Error, TEXT("Seric 图集需要可读取的相对路径：%s"), *Relative);
            return nullptr;
        }
        auto* Task = NewObject<UAssetImportTask>();
        Task->Filename = Source;
        Task->DestinationPath = Folder;
        Task->DestinationName = FString::Printf(TEXT("Page_%u"), uint32(Obj->GetNumberField(TEXT("id"))));
        Task->bAutomated = true;
        Task->bReplaceExisting = true;
        Tasks.Add(Task);
    }
    auto& Tools = FModuleManager::LoadModuleChecked<FAssetToolsModule>("AssetTools").Get();
    if (Tasks.Num()) Tools.ImportAssetTasks(Tasks);
    TArray<TObjectPtr<UTexture2D>> Pages;
    for (auto* Task : Tasks)
    {
        UTexture2D* Texture = nullptr;
        for (auto* Obj : Task->GetObjects()) if ((Texture = Cast<UTexture2D>(Obj))) break;
        if (!Texture) { UE_LOG(LogTemp, Error, TEXT("Seric 图集导入失败：%s"), *Task->Filename); return nullptr; }
        Pages.Add(Texture);
    }
    auto Asset = FindObject<USericCharacterAsset>(InParent, *InName.ToString());
    if (!Asset) Asset = NewObject<USericCharacterAsset>(InParent, InClass, InName, Flags);
    Asset->Modify();
    if (!Asset->AssetImportData) Asset->AssetImportData = NewObject<UAssetImportData>(Asset);
    Asset->AssetImportData->Update(Filename);
    Asset->Bytes = MoveTemp(Bytes);
    Asset->Pages = MoveTemp(Pages);
    auto Names = [&Json](const TCHAR* Key, TArray<FString>& Out)
    {
        Out.Reset();
        for (const auto& Entry : Json->GetArrayField(Key)) Out.Add(Entry->AsObject()->GetStringField(TEXT("name")));
    };
    Names(TEXT("animations"), Asset->Animations);
    Names(TEXT("skins"), Asset->Skins);
    Names(TEXT("bones"), Asset->Bones);
    Names(TEXT("slots"), Asset->Slots);
    Asset->SlotBones.Reset();
    Asset->BlendMaterials.Reset();
    for (const auto& S : Json->GetArrayField(TEXT("slots"))) Asset->SlotBones.Add(int32(S->AsObject()->GetNumberField(TEXT("bone_index"))));
    for (int32 Mode = 0; Mode < 4; Mode++) Asset->BlendMaterials.Add(SericBlendMaterial(Mode));
    return Asset;
}

//让内容浏览器从该资产记录的源 SRB 重导。
bool USericCharacterFactory::CanReimport(UObject* Obj, TArray<FString>& Filenames)
{
    auto* Asset = Cast<USericCharacterAsset>(Obj);
    if (!Asset || !Asset->AssetImportData) return false;
    Asset->AssetImportData->ExtractFilenames(Filenames);
    return true;
}

//用户迁移源目录时更新重导来源。
void USericCharacterFactory::SetReimportPaths(UObject* Obj, const TArray<FString>& Paths)
{
    auto* Asset = Cast<USericCharacterAsset>(Obj);
    if (Asset && Asset->AssetImportData && Paths.Num() == 1) Asset->AssetImportData->UpdateFilenameOnly(Paths[0]);
}

//复用同一角色资产，使关卡和蓝图中的硬引用继续有效。
EReimportResult::Type USericCharacterFactory::Reimport(UObject* Obj)
{
    auto* Asset = Cast<USericCharacterAsset>(Obj);
    if (!Asset || !Asset->AssetImportData) return EReimportResult::Failed;
    bool Canceled = false;
    if (!FactoryCreateFile(Asset->GetClass(), Asset->GetOuter(), Asset->GetFName(), Asset->GetFlags(),
        Asset->AssetImportData->GetFirstFilename(), nullptr, GWarn, Canceled)) return EReimportResult::Failed;
    Asset->PostEditChange();
    Asset->MarkPackageDirty();
    return EReimportResult::Succeeded;
}
