use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use dyro::diag::format_json_report;
use dyro::loader::load_program_from_file;
use dyro::{compile_source_to_ir, View};

#[test]
fn dya_rejects_missing_type_annotation() {
    let src = r#"fn f() -> int !pure {
  let x = 5;
  return x;
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("bad.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0107"), "expected E0107, got {:?}", err);
}

#[test]
fn dya_rejects_missing_effect_annotation() {
    let src = r#"fn f() -> int {
  return 1;
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("bad.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0107"), "expected E0107, got {:?}", err);
}

#[test]
fn dya_rejects_missing_param_mode() {
    let src = r#"fn f(x: int) -> int !pure {
  return x;
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("bad.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0107"), "expected E0107, got {:?}", err);
}

#[test]
fn dya_rejects_io_in_pure_fn() {
    let src = r#"fn f(x: ref int) -> void !pure {
  print(ref x);
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("bad.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0106"), "expected E0106, got {:?}", err);
}

#[test]
fn dya_rejects_immutable_mutation() {
    let src = r#"fn f() -> int !pure {
  let x: int = 1;
  x += 2;
  return x;
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("bad.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0103"), "expected E0103, got {:?}", err);
}

#[test]
fn dya_rejects_use_after_move() {
    let src = r#"fn consume(s: own str) -> void !io {
  print(ref s);
}

fn main() -> void !io {
  let msg: str = "hello";
  consume(own msg);
  print(ref msg);
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("move.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0104"), "expected E0104, got {:?}", err);
}

#[test]
fn json_diagnostic_report_is_deterministic() {
    let src = r#"fn f() -> int !pure {
  let x: int = "wrong";
  return x;
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("type.dya")).unwrap_err();
    let json = format_json_report(false, &err);
    assert!(json.starts_with("{\"ok\":false,\"diagnostics\":[{"));
    assert!(json.contains("\"code\":\"E0101\""));
    assert!(json.contains("\"file\":\"type.dya\""));
    assert!(json.contains("\"severity\":\"error\""));

    let ok_json = format_json_report(true, &[]);
    assert_eq!(ok_json, "{\"ok\":true,\"diagnostics\":[]}");
}

#[test]
fn match_rejects_non_exhaustive_option() {
    let src = r#"fn f(x: Option[int]) -> int:
    match x:
        Some(v):
            return v
    return 0
"#;
    let err = compile_source_to_ir(src, View::Human, Some("match.dyh")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0109"), "expected E0109, got {:?}", err);
}

#[test]
fn dya_rejects_missing_type_args_on_none_and_ok() {
    let src = r#"fn f() -> Option<int> !pure {
  return None;
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("none.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0107"), "expected E0107, got {:?}", err);
}

#[test]
fn rejects_unimported_std_fs() {
    let src = r#"fn main():
    _r = std::fs::exists("foo.txt")
"#;
    let err = compile_source_to_ir(src, View::Human, Some("fs.dyh")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0111"), "expected E0111, got {:?}", err);
    let json = format_json_report(false, &err);
    assert!(json.contains("\"code\":\"E0111\""));
}

#[test]
fn rejects_std_fs_in_pure_dya_fn() {
    let src = r#"use std::fs;

fn check(p: ref str) -> bool !pure {
  return std::fs::exists(ref p);
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("pure_fs.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0106"), "expected E0106, got {:?}", err);
}

#[test]
fn detects_circular_module_import() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dyro_cycle_{}_{}", std::process::id(), nanos));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.dyh"), "import b\nfn fa() -> int:\n    return 1\n").unwrap();
    fs::write(dir.join("b.dyh"), "import a\nfn fb() -> int:\n    return 2\n").unwrap();

    let err = load_program_from_file(&dir.join("a.dyh")).unwrap_err();
    let _ = fs::remove_dir_all(&dir);
    assert!(err.iter().any(|d| d.code == "E0110"), "expected E0110, got {:?}", err);
}

#[test]
fn dya_rejects_state_mutation_in_pure_fn() {
    let src = r#"state count: int = 0;

fn bad() -> void !pure {
  count += 1;
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("dom.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0106"), "expected E0106, got {:?}", err);
    let json = format_json_report(false, &err);
    assert!(json.contains("\"code\":\"E0106\""));
}

#[test]
fn dya_rejects_view_without_dom_effect() {
    let src = r#"view app() !pure {
  el div() {
    text("hi");
  }
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("view.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0107"), "expected E0107, got {:?}", err);
}

#[test]
fn rejects_undefined_on_click_handler() {
    let src = r#"view app():
    button(on_click=missing_fn):
        text("Click")
"#;
    let err = compile_source_to_ir(src, View::Human, Some("click.dyh")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0102"), "expected E0102, got {:?}", err);
}

#[test]
fn rejects_await_in_pure_fn() {
    let src = r#"use game;

fn bad() -> void !pure {
  await game::next_frame();
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("await.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0106"), "expected E0106, got {:?}", err);
    let json = format_json_report(false, &err);
    assert!(json.contains("\"code\":\"E0106\""));
}

#[test]
fn rejects_unimported_game_module() {
    let src = r#"async fn main():
    await game::next_frame()
"#;
    let err = compile_source_to_ir(src, View::Human, Some("nogame.dyh")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0111"), "expected E0111, got {:?}", err);
}

#[test]
fn rejects_float_map_key() {
    let src = r#"fn f() -> void !pure {
  let m: Map<float, int> = Map<float, int>{};
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("map.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0101"), "expected E0101, got {:?}", err);
    let json = format_json_report(false, &err);
    assert!(json.contains("\"code\":\"E0101\""));
}

#[test]
fn rejects_generic_type_mismatch() {
    let src = r#"fn first<T>(items: ref list<T>) -> Option<T> !pure {
  return None<T>;
}

fn bad() -> Option<str> !pure {
  let nums: list<int> = [1, 2];
  return first<int>(ref nums);
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("gen.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0101"), "expected E0101, got {:?}", err);
}

#[test]
fn rejects_io_closure_in_pure_fn() {
    let src = r#"fn bad(nums: ref list<int>) -> list<int> !pure {
  return nums.map(own |x: own int| -> int !io { print(ref x); return x; });
}"#;
    let err = compile_source_to_ir(src, View::Ai, Some("clos.dya")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0106"), "expected E0106, got {:?}", err);
}

#[test]
fn rejects_unimported_std_math() {
    let src = r#"fn f() -> float:
    return std::math::sqrt(4.0)
"#;
    let err = compile_source_to_ir(src, View::Human, Some("math.dyh")).unwrap_err();
    assert!(err.iter().any(|d| d.code == "E0111"), "expected E0111, got {:?}", err);
}
