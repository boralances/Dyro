use dyro::{compile_source_to_ir, lsp::parse_json, View};
use std::{fs, process::Command};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyro"))
}

#[test]
fn check_arguments_report_json_even_when_invalid() {
    for args in [
        vec!["--target", "--json"],
        vec!["--json", "--typo"],
        vec!["--json", "--target", "html", "--target", "native"],
    ] {
        let out = cli().arg("check").args(args).output().unwrap();
        assert!(!out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        parse_json(&text).unwrap();
        assert!(text.contains("CLI001"));
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn both_views_verify_without_writing() {
    for file in [
        "examples/projects/tide/src/main.dyh",
        "examples/projects/tide/views/main.dya",
        "examples/sum_even.dyh",
    ] {
        let before = fs::read(file).unwrap();
        let out = cli()
            .args(["check", file, "--roundtrip", "--json"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{file}: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert_eq!(fs::read(file).unwrap(), before);
    }
}

#[test]
fn project_default_and_explicit_target_override() {
    let root = std::env::temp_dir().join(format!("dyro-preflight-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("dyro.toml"),
        "[package]\nname = \"preflight\"\nentry = \"main.dyh\"\ntarget = \"html\"\n",
    )
    .unwrap();
    fs::write(
        root.join("main.dyh"),
        "import helper\nfn main():\n    print(helper::value())\n",
    )
    .unwrap();
    fs::write(
        root.join("helper.dyh"),
        "fn value() -> int:\n    return 3\n",
    )
    .unwrap();
    let check = |extra: &[&str]| {
        cli()
            .current_dir(&root)
            .args(["check", "--json", "--roundtrip"])
            .args(extra)
            .output()
            .unwrap()
    };
    let fail = check(&[]);
    let ok = check(&["--target", "native"]);
    fs::remove_dir_all(root).unwrap();
    assert!(
        String::from_utf8_lossy(&fail.stdout).contains("WEB001"),
        "{fail:?}"
    );
    assert!(ok.status.success(), "{ok:?}");
}

#[test]
fn missing_files_do_not_silently_pass() {
    for command in ["fmt", "test"] {
        let out = cli()
            .args([command, "missing-file-234567.dyh"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("CLI002"));
    }
}

#[test]
fn typo_hints_are_scope_aware_and_unambiguous() {
    for (source, view) in [
        ("fn main():\n    total = 1\n    print(toatl)\n", View::Human),
        (
            "fn main() -> void !io { let total: int = 1; print(ref totl); }",
            View::Ai,
        ),
    ] {
        let ds = compile_source_to_ir(source, view, None).unwrap_err();
        assert!(
            ds.iter()
                .any(|d| d.hint.as_deref() == Some("Did you mean 'total'?")),
            "{ds:?}"
        );
    }
    let ds = compile_source_to_ir(
        "fn main():\n    cat = 1\n    car = 2\n    print(cap)\n",
        View::Human,
        None,
    )
    .unwrap_err();
    assert!(ds.iter().any(|d| d.code == "E0102" && d.hint.is_none()));
}

#[test]
fn formatting_is_deferred_until_all_sources_check() {
    let root = std::env::temp_dir().join(format!("dyro-format-preflight-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let source = "fn main():\n    print(  1  )\n";
    fs::write(root.join("a.dyh"), source).unwrap();
    fs::write(root.join("b.dyh"), "fn unfinished(\n").unwrap();
    let result = cli().arg("fmt").arg(&root).output().unwrap();
    let actual = fs::read_to_string(root.join("a.dyh")).unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(!result.status.success());
    assert_eq!(actual, source);
}

#[test]
fn native_build_rejects_browser_media_before_emitting_rust() {
    let out = cli()
        .args([
            "build",
            "examples/projects/tide/src/main.dyh",
            "--target",
            "native",
            "--emit-rs",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("WEB004"));
}
