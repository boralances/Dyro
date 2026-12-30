use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use dyro::backend::{
    build_wasm, build_with_cargo, compile_to_native, emit_rust, generate_cargo_project,
    generate_wasm_cargo_project,
};
use dyro::frontend::dya::emit_dya;
use dyro::loader::{load_program_from_file, Program};
use dyro::{compile_source_to_ir, View};

fn run_native(src: &str, view: View, tag: &str) -> String {
    let ir = compile_source_to_ir(src, view, Some(tag)).expect("compile to IR failed");
    let rs = emit_rust(&ir);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let out_bin = std::env::temp_dir().join(format!(
        "dyro_test_{}_{}_{}{}",
        tag,
        std::process::id(),
        nanos,
        ext
    ));
    compile_to_native(&rs, &out_bin)
        .unwrap_or_else(|e| panic!("native compile failed for {}:\n{}\n{}", tag, rs, e));

    let output = Command::new(&out_bin)
        .output()
        .expect("failed to run native binary");
    let _ = fs::remove_file(&out_bin);

    assert!(
        output.status.success(),
        "binary exited with non-zero status: {:?}",
        output.status
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn run_program_via_cargo(program: &Program, tag: &str, args: &[&str]) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let out_bin = std::env::temp_dir().join(format!(
        "dyro_cargo_test_{}_{}_{}{}",
        tag,
        std::process::id(),
        nanos,
        ext
    ));
    build_with_cargo(program, tag, &out_bin).expect("cargo build failed");
    let output = Command::new(&out_bin)
        .args(args)
        .output()
        .expect("failed to run cargo-built binary");
    let _ = fs::remove_file(&out_bin);
    assert!(
        output.status.success(),
        "cargo-built binary failed: {:?}",
        output.status
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn native_exec_sum_even_dyh_and_dya_identical() {
    let dyh = include_str!("../examples/sum_even.dyh");
    let dya = include_str!("../examples/sum_even.dya");

    let out_dyh = run_native(dyh, View::Human, "sum_even_dyh");
    let out_dya = run_native(dya, View::Ai, "sum_even_dya");

    assert_eq!(out_dyh.trim(), "12");
    assert_eq!(out_dyh, out_dya);
}

#[test]
fn native_exec_structs_and_lists_identical() {
    let dyh = include_str!("../examples/structs_and_lists.dyh");
    let ir = compile_source_to_ir(dyh, View::Human, Some("structs.dyh")).unwrap();
    let dya = emit_dya(&ir);

    let out_dyh = run_native(dyh, View::Human, "structs_dyh");
    let out_dya = run_native(&dya, View::Ai, "structs_dya");

    assert_eq!(out_dyh, "15\n6\n50\n");
    assert_eq!(out_dyh, out_dya);
}

#[test]
fn native_exec_multi_file_imports_and_enums_via_cargo() {
    let entry = Path::new("examples/app_with_imports.dyh");
    let program = load_program_from_file(entry).expect("failed to load multi-file program");
    let out = run_program_via_cargo(&program, "app_with_imports", &[]);
    assert_eq!(out, "5\n7\n12\n");
}

#[test]
fn native_exec_mixed_dyh_importing_dya_via_cargo() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dyro_mixed_{}_{}", std::process::id(), nanos));
    fs::create_dir_all(&dir).unwrap();

    fs::write(
        dir.join("helper.dya"),
        "fn triple(x: ref int) -> int !pure {\n  return (x * 3);\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("main.dyh"),
        "import helper\n\nfn main():\n    print(helper::triple(14))\n",
    )
    .unwrap();

    let program = load_program_from_file(&dir.join("main.dyh")).unwrap();
    let out = run_program_via_cargo(&program, "mixed_dyh_dya", &[]);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(out.trim(), "42");
}

#[test]
fn native_exec_std_fs_and_env_via_cargo() {
    let entry = Path::new("examples/file_cli.dyh");
    let program = load_program_from_file(entry).expect("failed to load file_cli.dyh");
    let out = run_program_via_cargo(&program, "file_cli_test", &["hello_dyro_v02"]);
    assert_eq!(out.trim(), "hello_dyro_v02");
}

#[test]
fn cargo_project_generation_with_extern_crates() {
    let src = r#"extern crate serde_json = "1"
extern crate reqwest = "0.12" features ["blocking"]

extern fn serde_json::to_string(val: str) -> Result[str, str]

fn main():
    _r = serde_json::to_string("hi")
"#;
    let ir = compile_source_to_ir(src, View::Human, Some("ext.dyh")).unwrap();
    let program = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dyro_ext_proj_{}_{}", std::process::id(), nanos));
    generate_cargo_project(&program, "ext_demo", &dir).unwrap();

    let toml = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    let main_rs = fs::read_to_string(dir.join("src/main.rs")).unwrap();
    let _ = fs::remove_dir_all(&dir);

    assert!(toml.contains("serde_json = \"1\""));
    assert!(toml.contains("reqwest = { version = \"0.12\", features = [\"blocking\"] }"));
    assert!(main_rs.contains("serde_json::to_string"));
    assert!(main_rs.contains(".map_err(|e| e.to_string())"));
}

#[test]
fn wasm_project_generation_for_counter_todo() {
    let entry = Path::new("examples/counter_todo.dyh");
    let program = load_program_from_file(entry).expect("failed to load counter_todo.dyh");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dyro_wasm_proj_{}_{}", std::process::id(), nanos));
    generate_wasm_cargo_project(&program, "counter_todo", &dir).unwrap();

    let toml = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    let lib_rs = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    let _ = fs::remove_dir_all(&dir);

    assert!(toml.contains("crate-type = [\"cdylib\"]"));
    assert!(toml.contains("wasm-bindgen"));
    assert!(toml.contains("web-sys"));
    assert!(lib_rs.contains("#[wasm_bindgen(start)]"));
    assert!(lib_rs.contains("__DyroState"));
}

#[test]
fn wasm_build_counter_todo_dist() {
    let entry = Path::new("examples/counter_todo.dyh");
    let program = load_program_from_file(entry).expect("failed to load counter_todo.dyh");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dist = std::env::temp_dir().join(format!("dyro_wasm_dist_{}_{}", std::process::id(), nanos));
    build_wasm(&program, "counter_todo", &dist).expect("wasm build failed");

    let html = fs::read_to_string(dist.join("index.html")).expect("missing index.html");
    assert!(html.contains("<div id=\"app\"></div>"));
    assert!(html.contains("counter_todo.js"));
    assert!(dist.join("counter_todo.js").exists(), "missing counter_todo.js");
    assert!(
        dist.join("counter_todo_bg.wasm").exists(),
        "missing counter_todo_bg.wasm"
    );
    let _ = fs::remove_dir_all(&dist);
}

#[test]
fn native_exec_extern_c_ffi_fabs() {
    let src = r#"extern "C" fn fabs(x: float) -> float

fn main():
    print(fabs(-42.5))
"#;
    let out = run_native(src, View::Human, "extern_c_fabs");
    assert_eq!(out.trim(), "42.5");
}

#[test]
fn extern_c_link_attribute_codegen() {
    let src = r#"extern "C" from "SDL2" fn SDL_Init(flags: int) -> int !io

fn main():
    _r = SDL_Init(0)
"#;
    let ir = compile_source_to_ir(src, View::Human, Some("sdl.dyh")).unwrap();
    let rs = emit_rust(&ir);
    assert!(rs.contains("#[link(name = \"SDL2\")]"));
    assert!(rs.contains("extern \"C\""));
    assert!(rs.contains("unsafe { SDL_Init(0i64) }"));
}

#[test]
fn native_exec_map_generics_closures_and_string_methods() {
    let src = r#"import std::math

struct Box<T>:
    value: T

fn first<T>(items: list[T]) -> Option[T]:
    if items.len() == 0:
        return None
    return Some(items[0])

fn main():
    scores = {"alice": 10, "bob": 20}
    scores.insert("carol", 30)
    scores["bob"] = 25
    print(scores["bob"])
    print(scores.contains_key("carol"))
    print(scores.len())

    b = Box { value: 99 }
    print(b.value)

    f = first([7, 8, 9])
    match f:
        Some(v):
            print(v)
        None:
            print(0)

    nums = [1, 2, 3, 4, 5]
    out = nums.filter(|x| x > 2).map(|x| x * 10)
    print(out.len())
    print(out[0])
    print(out.any(|x| x == 50))
    print(out.all(|x| x >= 30))

    raw = "  dyro,lang  "
    joined = raw.trim().to_upper().split(",").join("-")
    print(joined)

    parsed = "123".parse_int()
    match parsed:
        Ok(n):
            print(n)
        Err(e):
            print(e)

    print(std::math::sqrt(16.0))
"#;
    let out = run_native(src, View::Human, "v05_core");
    assert_eq!(out, "25\ntrue\n3\n99\n7\n3\n30\ntrue\ntrue\nDYRO-LANG\n123\n4\n");
}

#[test]
fn native_exec_std_fs_read_dir_and_env_current_dir() {
    let src = r#"import std::fs
import std::env

fn main():
    dir = "dyro_v05_fs_test_dir"
    _c = std::fs::create_dir_all(dir)
    print(std::fs::is_dir(dir))
    f = "dyro_v05_fs_test_dir/a.txt"
    _w = std::fs::write(f, "hi ")
    _a = std::fs::append(f, "there")
    r = std::fs::read_to_string(f)
    match r:
        Ok(s):
            print(s)
        Err(e):
            print(e)
    rd = std::fs::read_dir(dir)
    match rd:
        Ok(entries):
            print(entries.len())
        Err(e):
            print(e)
    _rm = std::fs::remove_file(f)
    cd = std::env::current_dir()
    match cd:
        Ok(p):
            print(p.len() > 0)
        Err(e):
            print(e)
"#;
    let out = run_native(src, View::Human, "v05_fs_env");
    let _ = fs::remove_dir_all("dyro_v05_fs_test_dir");
    assert_eq!(out, "true\nhi there\n1\ntrue\n");
}

#[test]
fn native_borrowed_keys_and_read_only_captures() {
    for (tag, src, expected) in [
        ("index", include_str!("../stress-v08/repro/index.dya"), ""),
        ("capture", include_str!("../stress-v08/repro/capture.dya"), "a\n"),
        ("mixed", r#"fn main() -> void !io {
            match (own Some(own 7)) {
                Some(n: ref int) => { print(ref (n + 1)); }
                None => {}
            }
        }"#, "8\n"),
        ("both", r#"fn main() -> void !io {
            mut counts: Map<str, int> = Map<str, int>{};
            counts.insert(own "red", own 3);
            let keys: list<str> = counts.keys();
            let top: list<str> = keys.filter(own |k: own str| -> bool !pure {
                return (counts[k] >= 3);
            });
            for (k: ref str in top) { print(ref counts[k]); }
        }"#, "3\n"),
    ] {
        assert_eq!(run_native(src, View::Ai, tag), expected);
    }
}
