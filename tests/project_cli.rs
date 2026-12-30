use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use dyro::manifest::Manifest;

fn temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{}_{}_{}", prefix, std::process::id(), nanos));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn dyro_bin() -> &'static str {
    env!("CARGO_BIN_EXE_dyro")
}

#[test]
fn cli_new_check_build_and_run_project_mode() {
    let root = temp_dir("dyro_v06_new");

    // Test all three templates (cli/dyh, web/dya, game/dyh)
    for (proj, tmpl, view) in [
        ("app_cli", "cli", "dyh"),
        ("app_web", "web", "dya"),
        ("app_game", "game", "dyh"),
    ] {
        let out = Command::new(dyro_bin())
            .args(["new", proj, "--template", tmpl, "--view", view])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "dyro new {} failed: {}",
            proj,
            String::from_utf8_lossy(&out.stderr)
        );

        let proj_dir = root.join(proj);
        assert!(proj_dir.join("dyro.toml").is_file());

        let chk = Command::new(dyro_bin())
            .args(["check", "--json"])
            .current_dir(&proj_dir)
            .output()
            .unwrap();
        assert!(
            chk.status.success(),
            "dyro check failed for {}: {}",
            proj,
            String::from_utf8_lossy(&chk.stdout)
        );
        assert_eq!(
            String::from_utf8_lossy(&chk.stdout).trim(),
            "{\"ok\":true,\"diagnostics\":[]}"
        );
    }

    // Project-wide `dyro build` and `dyro run` (no file path!)
    let cli_dir = root.join("app_cli");
    let build = Command::new(dyro_bin())
        .arg("build")
        .current_dir(&cli_dir)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "project dyro build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );

    let run = Command::new(dyro_bin())
        .args(["run", "--", "DyroV06"])
        .current_dir(&cli_dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "project dyro run failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "DyroV06");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_add_updates_dyro_toml() {
    let root = temp_dir("dyro_v06_add");
    let out = Command::new(dyro_bin())
        .args(["new", "pkg_demo"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success());

    let proj_dir = root.join("pkg_demo");
    let add1 = Command::new(dyro_bin())
        .args(["add", "serde_json", "--version", "1"])
        .current_dir(&proj_dir)
        .output()
        .unwrap();
    assert!(add1.status.success());

    let add2 = Command::new(dyro_bin())
        .args([
            "add",
            "reqwest@0.12",
            "--features",
            "blocking,json",
        ])
        .current_dir(&proj_dir)
        .output()
        .unwrap();
    assert!(add2.status.success());

    let manifest = Manifest::load(&proj_dir.join("dyro.toml")).unwrap();
    assert_eq!(manifest.dependencies.len(), 2);
    assert_eq!(manifest.dependencies[0].name, "serde_json");
    assert_eq!(manifest.dependencies[0].version, "1");
    assert_eq!(manifest.dependencies[1].name, "reqwest");
    assert_eq!(manifest.dependencies[1].version, "0.12");
    assert_eq!(
        manifest.dependencies[1].features,
        vec!["blocking".to_string(), "json".to_string()]
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_fmt_and_fmt_check() {
    let root = temp_dir("dyro_v06_fmt");
    let file = root.join("messy.dya");
    fs::write(
        &file,
        "fn add(a: own int, b: own int) -> int !pure { return a + b; }\n",
    )
    .unwrap();

    // --check should fail on unformatted file
    let chk1 = Command::new(dyro_bin())
        .args(["fmt", file.to_str().unwrap(), "--check"])
        .output()
        .unwrap();
    assert!(!chk1.status.success());

    // Format in place
    let fmt = Command::new(dyro_bin())
        .args(["fmt", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(fmt.status.success());

    // --check should now pass (idempotent)
    let chk2 = Command::new(dyro_bin())
        .args(["fmt", file.to_str().unwrap(), "--check"])
        .output()
        .unwrap();
    assert!(chk2.status.success());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cli_test_runner_and_json_output() {
    let root = temp_dir("dyro_v06_test");
    let ok_file = root.join("math_test.dyh");
    fs::write(
        &ok_file,
        "fn add(a: int, b: int) -> int:\n    return a + b\n\nfn test_add_ok():\n    assert_eq(add(2, 3), 5)\n\nfn test_bool_ok():\n    assert(10 > 2)\n",
    )
    .unwrap();

    let run_ok = Command::new(dyro_bin())
        .args(["test", ok_file.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(
        run_ok.status.success(),
        "dyro test failed: {}",
        String::from_utf8_lossy(&run_ok.stderr)
    );
    let stdout_ok = String::from_utf8_lossy(&run_ok.stdout);
    assert!(stdout_ok.contains("\"ok\":true"));
    assert!(stdout_ok.contains("\"passed\":2"));
    assert!(stdout_ok.contains("\"failed\":0"));
    assert!(stdout_ok.contains("\"name\":\"test_add_ok\""));

    let fail_file = root.join("fail_test.dyh");
    fs::write(
        &fail_file,
        "fn test_will_fail():\n    assert_eq(1, 2)\n",
    )
    .unwrap();
    let run_fail = Command::new(dyro_bin())
        .args(["test", fail_file.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(!run_fail.status.success());
    let stdout_fail = String::from_utf8_lossy(&run_fail.stdout);
    assert!(stdout_fail.contains("\"ok\":false"));
    assert!(stdout_fail.contains("\"failed\":1"));
    assert!(stdout_fail.contains("\"status\":\"failed\""));

    let _ = fs::remove_dir_all(&root);
}
