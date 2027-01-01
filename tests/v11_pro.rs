use std::fs;
use std::process::Command;

use dyro::backend::ssr::{build_static_html, is_purely_static};
use dyro::backend::unreal::{build_with_options, generate_v2};
use dyro::backend::wasm::checked_source;
use dyro::backend::{compile_to_native, emit_rust};
use dyro::loader::Program;
use dyro::manifest::WebConfig;
use dyro::{compile_source_to_ir, convert_source, View};

#[test]
fn v11_std_sql_migrations_crud_and_persistence() {
    let sql_path = std::env::temp_dir()
        .join(format!("dyro_v11_sql_{}.sql", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let _ = fs::remove_file(&sql_path);
    let src = format!(
        r#"import std::sql
import std::json

fn main():
    _o = std::sql::open("{sql_path}")
    match std::sql::migrate(1, "CREATE TABLE users (id, name, role)"):
        Ok(applied):
            assert(applied)
        Err(_e):
            assert(false)
    # Idempotent re-run of migration 1 returns false
    match std::sql::migrate(1, "CREATE TABLE users (id, name, role)"):
        Ok(applied):
            assert(not applied)
        Err(_e):
            assert(false)
    match std::sql::migrate(2, "ALTER TABLE users ADD COLUMN active"):
        Ok(applied):
            assert(applied)
        Err(_e):
            assert(false)

    _i1 = std::sql::exec("INSERT INTO users (id, name, role, active) VALUES ('1', 'Alice', 'admin', 'true')")
    _i2 = std::sql::exec("INSERT INTO users (id, name, role, active) VALUES ('2', 'Bob', 'dev', 'true')")
    assert_eq(std::sql::count("users"), 2)

    match std::sql::query_json("SELECT name, role FROM users WHERE role = 'admin' LIMIT 1"):
        Ok(j):
            assert_eq(std::json::array_len(j, ""), 1)
            match std::json::get_str(j, "0.name"):
                Some(n):
                    assert_eq(n, "Alice")
                None:
                    assert(false)
        Err(_e):
            assert(false)

    _u = std::sql::exec("UPDATE users SET role = 'lead' WHERE name = 'Bob'")
    _d = std::sql::exec("DELETE FROM users WHERE name = 'Alice'")
    assert_eq(std::sql::count("users"), 1)

    # Re-open from disk and verify persistence
    _o2 = std::sql::open("{sql_path}")
    assert_eq(std::sql::count("users"), 1)
    print("SQL_OK")
"#
    );
    let ir = compile_source_to_ir(&src, View::Human, Some("sql_test.dyh")).unwrap();
    let rs = emit_rust(&ir);
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let bin = std::env::temp_dir().join(format!("dyro_v11_sql_bin_{}{}", std::process::id(), ext));
    compile_to_native(&rs, &bin).expect("native compile failed");
    let out = Command::new(&bin).output().expect("run failed");
    let _ = fs::remove_file(&bin);
    let _ = fs::remove_file(&sql_path);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "SQL_OK");
}

#[test]
fn v11_ui_kit_roundtrip_ssr_and_wasm() {
    let src = r#"state headers: list[str] = ["User", "Plan"]
state rows: list[list[str]] = [["Alice", "Pro"], ["Bob", "Team"]]
state modal_open = true

view app():
    main(class="p-6 bg-slate-950 text-white"):
        ui_alert("Deployment Ready", "All checks passed.", "emerald")
        ui_stat("MRR", "$92,400", "+18%", "cyan")
        ui_table(headers, rows)
        ui_modal(modal_open, "Confirm Launch", "Proceed to production?")
        ui_toast(true, "Saved changes", "emerald")
"#;
    let ir1 = compile_source_to_ir(src, View::Human, Some("uikit.dyh")).unwrap();
    let dya = convert_source(src, View::Human, Some("uikit.dyh")).unwrap();
    let ir2 = compile_source_to_ir(&dya, View::Ai, Some("uikit.dya")).unwrap();
    assert_eq!(ir1, ir2);

    let prog = Program {
        entry: ir1,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    assert!(is_purely_static(&prog));
    let html = build_static_html(&prog, "UI Kit", &WebConfig::default());
    assert!(html.contains("role=\"alert\""));
    assert!(html.contains("Deployment Ready"));
    assert!(html.contains("$92,400"));
    assert!(html.contains("<table"));
    assert!(html.contains("role=\"dialog\""));
    assert!(html.contains("role=\"status\""));

    let rs = checked_source(&prog).expect("UI kit WASM codegen should succeed");
    assert!(rs.contains("create_element(\"table\")"));
}

#[test]
fn v11_unreal_v3_character_gas_umg_and_cross_platform() {
    let src = include_str!("../examples/unreal/actor_component.dyh");
    let ir = compile_source_to_ir(src, View::Human, Some("actor_component.dyh")).unwrap();
    let prog = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let out = generate_v2(&prog).expect("UE5 v3 generate failed");
    assert!(out.actor_header.as_deref().unwrap().contains("class DYROBRIDGE_API ADyroCharacter : public ACharacter"));
    assert!(out.gas_header.as_deref().unwrap().contains("class DYROBRIDGE_API UDyroAttributeSet : public UAttributeSet"));
    assert!(out.gas_header.as_deref().unwrap().contains("FGameplayAttributeData speed;"));
    assert!(out.gas_header.as_deref().unwrap().contains("class DYROBRIDGE_API UDyroGameplayAbility : public UGameplayAbility"));
    assert!(out.widget_header.as_deref().unwrap().contains("class DYROBRIDGE_API UDyroWidget : public UUserWidget"));

    let dir = std::env::temp_dir().join(format!("dyro_ue5_v3_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    build_with_options(&prog, &dir, true).expect("UE5 v3 build failed");
    assert!(dir.join("Source/DyroBridge/DyroActor.h").is_file());
    assert!(dir.join("Source/DyroBridge/DyroGAS.h").is_file());
    assert!(dir.join("Source/DyroBridge/DyroWidget.h").is_file());
    let build_cs = fs::read_to_string(dir.join("Source/DyroBridge/DyroBridge.Build.cs")).unwrap();
    assert!(build_cs.contains("UnrealTargetPlatform.Win64"));
    assert!(build_cs.contains("UnrealTargetPlatform.Linux"));
    assert!(build_cs.contains("UnrealTargetPlatform.Mac"));
    assert!(build_cs.contains("GameplayAbilities"));
    assert!(build_cs.contains("UMG"));
    let _ = fs::remove_dir_all(&dir);
}
