#include "Modules/ModuleManager.h"
#include "EditorModeRegistry.h"
#include "SericPartMode.h"
#include "Textures/SlateIcon.h"

//把角色部件点选注册到关卡编辑器的模式菜单。
class FSericEditorModule : public IModuleInterface
{
public:
    //启动时登记模式，角色资源工厂由引擎反射发现。
    virtual void StartupModule() override
    {
        FEditorModeRegistry::Get().RegisterMode<FSericPartMode>(FSericPartMode::Id,
            NSLOCTEXT("Seric", "PartPicking", "Seric 部件点选"), FSlateIcon(), true, 600);
    }
    //编辑器模块卸载时撤销注册。
    virtual void ShutdownModule() override { FEditorModeRegistry::Get().UnregisterMode(FSericPartMode::Id); }
};
IMPLEMENT_MODULE(FSericEditorModule, SericEditor)
