#pragma once
#include "Factories/Factory.h"
#include "EditorReimportHandler.h"
#include "SericCharacterFactory.generated.h"

//用 Unreal 原生导入流程接收 SRB 角色。
UCLASS()
class USericCharacterFactory : public UFactory, public FReimportHandler
{
    GENERATED_BODY()
public:
    USericCharacterFactory();
    virtual UObject* FactoryCreateFile(UClass* InClass, UObject* InParent, FName InName, EObjectFlags Flags,
        const FString& Filename, const TCHAR* Parms, FFeedbackContext* Warn, bool& bOutOperationCanceled) override;
    virtual bool CanReimport(UObject* Obj, TArray<FString>& Filenames) override;
    virtual void SetReimportPaths(UObject* Obj, const TArray<FString>& Paths) override;
    virtual EReimportResult::Type Reimport(UObject* Obj) override;
    virtual int32 GetPriority() const override { return ImportPriority; }
};
