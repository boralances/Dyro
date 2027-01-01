use std::fs;
use std::process::Command;

use dyro::backend::ssr::{build_static_html, is_purely_static};
use dyro::backend::wasm::{build_wasm_with_options, checked_source};
use dyro::backend::{compile_to_native, emit_rust};
use dyro::loader::Program;
use dyro::manifest::WebConfig;
use dyro::{compile_source_to_ir, convert_source, View};

#[test]
fn v10_roundtrip_components_charts_extern_js() {
    let src = r##"extern js from "https://esm.sh/canvas-confetti@1.9.3" fn confetti() -> void

state series: list[float] = [12.0, 28.0, 19.0, 42.0]
state labels: list[str] = ["Q1", "Q2", "Q3", "Q4"]

fn celebrate():
    confetti()

view StatCard(title: str, value: str):
    div(class="p-4 rounded-xl bg-slate-900 border border-slate-800"):
        p(class="text-xs text-slate-400"):
            text(title)
        p(class="text-2xl font-bold text-cyan-400"):
            text(value)

view app():
    main(class="min-h-screen bg-slate-950 text-white p-6"):
        StatCard("Revenue", "$48,200")
        ui_badge("LIVE", "emerald")
        ui_progress(75.0, 100.0, "cyan")
        ui_bar_chart(series, labels, "#22d3ee")
        ui_sparkline(series, "#34d399")
        button(on_click=celebrate):
            text("Celebrate")
"##;
    let ir1 = compile_source_to_ir(src, View::Human, Some("v10.dyh")).unwrap();
    let dya = convert_source(src, View::Human, Some("v10.dyh")).unwrap();
    let ir2 = compile_source_to_ir(&dya, View::Ai, Some("v10.dya")).unwrap();
    let dyh2 = convert_source(&dya, View::Ai, Some("v10.dyh")).unwrap();
    let ir3 = compile_source_to_ir(&dyh2, View::Human, Some("v10.dyh")).unwrap();
    assert_eq!(ir1, ir2);
    assert_eq!(ir2, ir3);

    let prog = Program {
        entry: ir1,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let rs = checked_source(&prog).expect("v1.0 WASM codegen should succeed");
    assert!(rs.contains("fn __view_StatCard("));
    assert!(rs.contains("dyroJsExtern"));
    assert!(rs.contains("http://www.w3.org/2000/svg"));
    assert!(rs.contains("pub fn dyro_debug_state()"));
}

#[test]
fn v10_static_ssr_renders_components_and_svg_charts() {
    let src = r##"state vals: list[float] = [10.0, 30.0, 20.0]
state labs: list[str] = ["A", "B", "C"]

view Metric(name: str, num: str):
    div(class="p-4 bg-slate-900 rounded-xl"):
        span:
            text(name)
        strong:
            text(num)

view app():
    div(class="p-6 bg-slate-950 text-white"):
        Metric("Uptime", "99.9%")
        ui_badge("STABLE", "emerald")
        ui_bar_chart(vals, labs, "#22d3ee")
        ui_sparkline(vals, "#34d399")
"##;
    let ir = compile_source_to_ir(src, View::Human, Some("ssr_v10.dyh")).unwrap();
    let prog = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    assert!(is_purely_static(&prog));
    let html = build_static_html(&prog, "Charts", &WebConfig::default());
    assert!(html.contains("Uptime"));
    assert!(html.contains("99.9%"));
    assert!(html.contains("STABLE"));
    assert!(html.contains("<svg"));
    assert!(html.contains("<rect"));
    assert!(html.contains("<polyline"));
    assert!(!html.contains("<script"));
}

#[test]
fn v10_native_std_auth_and_std_db_end_to_end() {
    let db_path = std::env::temp_dir()
        .join(format!("dyro_v10_db_{}.db", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let src = format!(
        r#"import std::auth
import std::db

fn main():
    h = std::auth::hash_password("hunter2", "salt123")
    assert(std::auth::verify_password("hunter2", "salt123", h))
    assert(not std::auth::verify_password("wrong", "salt123", h))

    tok = std::auth::sign_token("user:42", "top_secret")
    match std::auth::verify_token(tok, "top_secret"):
        Some(p):
            assert_eq(p, "user:42")
        None:
            assert(false)
    match std::auth::verify_token(tok, "bad_secret"):
        Some(_p):
            assert(false)
        None:
            assert(true)

    _o = std::db::open("{db_path}")
    _s1 = std::db::set("user:1", "Alice")
    _s2 = std::db::set("user:2", "Bob")
    match std::db::get("user:1"):
        Some(v):
            assert_eq(v, "Alice")
        None:
            assert(false)
    ks = std::db::keys("user:")
    assert_eq(ks.len(), 2)
    assert(std::db::delete("user:2"))
    assert_eq(std::db::keys("user:").len(), 1)
    print("AUTH_DB_OK")
"#
    );
    let ir = compile_source_to_ir(&src, View::Human, Some("auth_db.dyh")).unwrap();
    let rs = emit_rust(&ir);
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let bin = std::env::temp_dir().join(format!("dyro_v10_auth_db_{}{}", std::process::id(), ext));
    compile_to_native(&rs, &bin).expect("native compile failed");
    let out = Command::new(&bin).output().expect("run failed");
    let _ = fs::remove_file(&bin);
    let _ = fs::remove_file(&db_path);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "AUTH_DB_OK");
}

#[test]
fn v10_dev_mode_injects_devtools_panel() {
    let src = r#"state count = 0
fn inc():
    count += 1
view app():
    button(on_click=inc):
        text(count)
"#;
    let ir = compile_source_to_ir(src, View::Human, Some("dev.dyh")).unwrap();
    let prog = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let dist = std::env::temp_dir().join(format!("dyro_v10_dev_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dist);
    build_wasm_with_options(&prog, "dev_demo", &dist, true).expect("dev wasm build failed");
    let html = fs::read_to_string(dist.join("index.html")).unwrap();
    assert!(html.contains("__dyroDevSources"));
    assert!(html.contains("DYRO DEV"));
    let _ = fs::remove_dir_all(&dist);
}
