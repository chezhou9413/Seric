// Unreal Engine 5 插件构建配置：链接 seric_ffi 原生库并引入 seric.h 头文件

using System.IO;
using UnrealBuildTool;

public class SericRuntime : ModuleRules
{
    public SericRuntime(ReadOnlyTargetRules Target) : base(Target)
    {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;

        PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "RenderCore", "RHI", "ProceduralMeshComponent" });

        PrivateDependencyModuleNames.Add("Json");
        string ThirdPartyRoot = Path.Combine(ModuleDirectory, "ThirdParty", "Seric");
        PublicIncludePaths.Add(Path.Combine(ThirdPartyRoot, "include"));

        if (Target.Platform == UnrealTargetPlatform.Win64)
        {
            string LibPath = Path.Combine(ThirdPartyRoot, "lib", "Win64", "seric_ffi.dll.lib");
            string DllPath = Path.Combine(ThirdPartyRoot, "bin", "Win64", "seric_ffi.dll");
            PublicAdditionalLibraries.Add(LibPath);
            RuntimeDependencies.Add("$(TargetOutputDir)/seric_ffi.dll", DllPath);
            PublicDelayLoadDLLs.Add("seric_ffi.dll");
        }
        else if (Target.Platform == UnrealTargetPlatform.Mac ||
                 Target.Platform == UnrealTargetPlatform.Linux || Target.Platform == UnrealTargetPlatform.LinuxArm64)
        {
            bool mac = Target.Platform == UnrealTargetPlatform.Mac;
            string platform = mac ? "Mac" : Target.Platform.ToString();
            string name = mac ? "libseric_ffi.dylib" : "libseric_ffi.so";
            string library = Path.Combine(ThirdPartyRoot, "bin", platform, name);
            PublicAdditionalLibraries.Add(library);
            RuntimeDependencies.Add("$(TargetOutputDir)/" + name, library);
        }
    }
}
