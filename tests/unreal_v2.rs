use std::fs;

use dyro::backend::unreal::{build_with_options, generate_v2};
use dyro::loader::Program;
use dyro::{compile_source_to_ir, convert_source, View};

#[test]
fn unreal_v2_roundtrip_rich_types_component_and_std_ue() {
    let src = include_str!("../examples/unreal/actor_component.dyh");
    let ir1 = compile_source_to_ir(src, View::Human, Some("actor_component.dyh")).unwrap();
    let dya = convert_source(src, View::Human, Some("actor_component.dyh")).unwrap();
    let ir2 = compile_source_to_ir(&dya, View::Ai, Some("actor_component.dya")).unwrap();
    let dyh2 = convert_source(&dya, View::Ai, Some("actor_component.dyh")).unwrap();
    let ir3 = compile_source_to_ir(&dyh2, View::Human, Some("actor_component.dyh")).unwrap();
    assert_eq!(ir1, ir2);
    assert_eq!(ir2, ir3);

    let prog = Program {
        entry: ir1,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let out = generate_v2(&prog).expect("UE5 v2 codegen should succeed");
    assert!(out.header.contains("UENUM(BlueprintType)"));
    assert!(out.header.contains("enum class EDyro_Team : uint8"));
    assert!(out.header.contains("USTRUCT(BlueprintType)"));
    assert!(out.header.contains("struct DYROBRIDGE_API FDyro_DamageReport"));
    assert!(out.header.contains("static FString Dyro_greet_player(const FString& In_name)"));
    assert!(out.header.contains("static FVector Dyro_scale_vec(FVector In_v, double In_factor)"));
    assert!(out.header.contains("static TArray<int64> Dyro_double_scores(const TArray<int64>& In_nums)"));
    assert!(out.header.contains("static bool Dyro_Reload()"));
    assert!(out.cpp.contains("LoadShadowCopy"));
    assert!(out.cpp.contains("Dyro.Reload"));

    let ch = out.comp_header.expect("expected UDyroComponent header");
    let cc = out.comp_cpp.expect("expected UDyroComponent cpp");
    assert!(ch.contains("class DYROBRIDGE_API UDyroComponent : public UActorComponent"));
    assert!(ch.contains("UPROPERTY(EditAnywhere, BlueprintReadWrite, Replicated, Category=\"Dyro\")"));
    assert!(ch.contains("GetLifetimeReplicatedProps"));
    assert!(cc.contains("DOREPLIFETIME(UDyroComponent, health)"));
    assert!(cc.contains("FDyroHostVTable"));
    assert!(cc.contains("CheckAutoReload"));
}

#[test]
fn unreal_v2_builds_win64_dll_and_pdb_with_dev_flag() {
    if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        return;
    }
    let src = include_str!("../examples/unreal/actor_component.dyh");
    let ir = compile_source_to_ir(src, View::Human, Some("actor_component.dyh")).unwrap();
    let prog = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let dir = std::env::temp_dir().join(format!("dyro_ue5_v2_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    build_with_options(&prog, &dir, true).expect("UE5 v2 DLL + PDB build failed");
    assert!(dir.join("ThirdParty/Win64/DyroLogic.dll").is_file());
    assert!(dir.join("ThirdParty/Win64/DyroLogic.pdb").is_file());
    assert!(dir.join("Source/DyroBridge/DyroLibrary.h").is_file());
    assert!(dir.join("Source/DyroBridge/DyroBridge.cpp").is_file());
    assert!(dir.join("Source/DyroBridge/DyroComponent.h").is_file());
    assert!(dir.join("Source/DyroBridge/DyroComponent.cpp").is_file());
    let _ = fs::remove_dir_all(&dir);
}
