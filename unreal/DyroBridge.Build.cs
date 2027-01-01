using UnrealBuildTool;

public class DyroBridge : ModuleRules
{
    public DyroBridge(ReadOnlyTargetRules Target) : base(Target)
    {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PublicDependencyModuleNames.AddRange(new[] {
            "Core", "CoreUObject", "Engine",
            "UMG", "Slate", "SlateCore",
            "GameplayAbilities", "GameplayTags", "GameplayTasks"
        });
        PrivateDependencyModuleNames.Add("Projects");

        if (Target.Platform == UnrealTargetPlatform.Win64)
        {
            RuntimeDependencies.Add("$(PluginDir)/ThirdParty/Win64/DyroLogic.dll", StagedFileType.NonUFS);
        }
        else if (Target.Platform == UnrealTargetPlatform.Linux)
        {
            RuntimeDependencies.Add("$(PluginDir)/ThirdParty/Linux/libDyroLogic.so", StagedFileType.NonUFS);
        }
        else if (Target.Platform == UnrealTargetPlatform.Mac)
        {
            RuntimeDependencies.Add("$(PluginDir)/ThirdParty/Mac/libDyroLogic.dylib", StagedFileType.NonUFS);
        }
    }
}
