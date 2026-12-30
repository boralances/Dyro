use std::process::Command;

use dyro::lsp::parse_json;

#[test]
fn cli_bench_json_runs_all_benchmarks() {
    let out = Command::new(env!("CARGO_BIN_EXE_dyro"))
        .args(["bench", "--json"])
        .output()
        .expect("failed to execute dyro bench --json");
    assert!(
        out.status.success(),
        "dyro bench --json failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let json = parse_json(stdout.trim()).expect("invalid JSON from dyro bench --json");
    assert_eq!(json.get("ok"), Some(&dyro::lsp::JsonValue::Bool(true)));
    let benches = json
        .get("benchmarks")
        .and_then(|v| v.as_array())
        .expect("missing benchmarks array");
    assert_eq!(benches.len(), 3);
}
