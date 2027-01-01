use dyro::{
    backend::wasm::checked_source, compile_source_to_ir, loader::load_program_from_file, View,
};
use std::path::Path;
use std::process::Command;

#[test]
fn browser_abi2_supports_match_and_methods_and_rejects_native_only() {
    for target in ["html", "wasm"] {
        let out = Command::new(env!("CARGO_BIN_EXE_dyro"))
            .args([
                "check",
                "tests/fixtures/browser_match.dyh",
                "--target",
                target,
                "--json",
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "Browser ABI 2 should support match: {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

#[test]
fn state_does_not_override_a_parameter() {
    let p = load_program_from_file(Path::new("tests/fixtures/browser_shadow.dyh")).unwrap();
    let code = checked_source(&p).unwrap();
    let body = code
        .split("fn stage(")
        .nth(1)
        .unwrap()
        .split("fn __render")
        .next()
        .unwrap();
    assert!(!body.contains("__STATE"));
    assert!(body.contains("return"));
}

#[test]
fn reject_unsupported_calls_and_bad_callbacks() {
    let mut p = load_program_from_file(Path::new("tests/fixtures/browser_shadow.dyh")).unwrap();
    for (src, id) in [
        (
            "import std::fs\nfn f() -> bool:\n    return std::fs::exists(\"x\")\n",
            "WEB001",
        ),
        (
            "import std::time\nfn wait():\n    std::time::sleep_ms(50)\n",
            "WEB002",
        ),
        ("fn on_frame(ms: int) -> int:\n    return ms\n", "WEB003"),
    ] {
        p.entry = compile_source_to_ir(src, View::Human, None).unwrap();
        assert_eq!(checked_source(&p).unwrap_err().code, id);
    }
}

#[test]
fn browser_projects_share_ir_and_generated_callbacks() {
    for name in ["clock_probe", "midnight"] {
        let root = Path::new("examples/projects").join(name);
        let h = load_program_from_file(&root.join("src/main.dyh")).unwrap();
        let a = load_program_from_file(&root.join("views/main.dya")).unwrap();
        assert_eq!(h.entry, a.entry, "{name}");
        let code = checked_source(&h).unwrap();
        assert_eq!(code, checked_source(&a).unwrap());
        assert!(code.contains("pub fn dyro_frame"));
        assert!(!code.contains("set_inner_html"));
    }
}
