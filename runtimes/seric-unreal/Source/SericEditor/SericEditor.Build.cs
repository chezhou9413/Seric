using UnrealBuildTool;

//角色导入和材质创建只在编辑器模块中编译。
public class SericEditor : ModuleRules
{
    public SericEditor(ReadOnlyTargetRules Target) : base(Target)
    {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PrivateDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "UnrealEd", "AssetTools",
            "AssetRegistry", "Json", "MaterialEditor", "EditorFramework", "InputCore", "SlateCore", "SericRuntime" });
    }
}
