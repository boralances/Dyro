use std::fs;
use std::process::Command;

use dyro::backend::ssr::{build_static_html, is_purely_static};
use dyro::backend::utility_css::generate_utility_css;
use dyro::backend::wasm::checked_source;
use dyro::loader::Program;
use dyro::manifest::{Manifest, WebConfig};
use dyro::{compile_source_to_ir, convert_source, View};

#[test]
fn abi2_roundtrip_json_web_fetch_and_keyed_view() {
    let src = r#"import std::web
import std::json

state status = "idle"
state items: list[str] = ["Alpha", "Beta"]

async fn load():
    res = await std::web::fetch_get("https://example.com/api")
    match res:
        Ok(body):
            match std::json::get_str(body, "name"):
                Some(n):
                    status = n
                None:
                    status = "empty"
        Err(e):
            status = e

fn save():
    std::web::local_set("status", status)
    res_js = std::web::js_call("track", "{}")
    std::web::log(res_js)

view app():
    div(class="min-h-screen bg-slate-950 text-white p-6"):
        h1(class="text-3xl font-bold"):
            text(status)
        button(class="bg-cyan-500 rounded-lg px-4 py-2", on_click=load):
            text("Fetch")
        button(on_click=save):
            text("Save")
        for item in items:
            div(key=item, class="p-2 border border-slate-700 rounded"):
                text(item)
"#;
    let ir1 = compile_source_to_ir(src, View::Human, Some("abi2.dyh")).unwrap();
    let dya = convert_source(src, View::Human, Some("abi2.dyh")).unwrap();
    let ir2 = compile_source_to_ir(&dya, View::Ai, Some("abi2.dya")).unwrap();
    let dyh2 = convert_source(&dya, View::Ai, Some("abi2.dya")).unwrap();
    let ir3 = compile_source_to_ir(&dyh2, View::Human, Some("abi2.dyh")).unwrap();
    assert_eq!(ir1, ir2);
    assert_eq!(ir2, ir3);

    let prog = Program {
        entry: ir1,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let rs = checked_source(&prog).expect("ABI 2 codegen should succeed");
    assert!(rs.contains("__dyro_fetch_get"));
    assert!(rs.contains("__dyro_json::get_str"));
    assert!(rs.contains("dyro_web_local_set"));
    assert!(rs.contains("dyro_web_js_call"));
    assert!(rs.contains("data-dyro-key"));
    assert!(rs.contains("wasm_bindgen_futures::spawn_local"));
}

#[test]
fn abi2_full_language_map_match_closures_methods_in_wasm() {
    let src = r#"state scores: Map[str, int] = {"alice": 10, "bob": 25}
state label = "ready"

fn compute():
    nums: list[int] = [1, 2, 3, 4]
    evens = nums.filter(|x| x % 2 == 0).map(|x| x * 10)
    scores["alice"] = evens[0]
    match scores.get("alice"):
        Some(v):
            if v == 20:
                label = "  ok  ".trim().to_upper()
        None:
            label = "none"

view app():
    div(class="flex flex-col gap-4 p-6 bg-slate-900 text-white"):
        span:
            text(label)
        button(on_click=compute):
            text("Run")
"#;
    let ir = compile_source_to_ir(src, View::Human, Some("full.dyh")).unwrap();
    let prog = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let rs = checked_source(&prog).expect("Map, match, closures, methods should compile in WASM");
    assert!(rs.contains("HashMap::from"));
    assert!(rs.contains(".trim().to_string()"));
    assert!(rs.contains(".to_uppercase()"));
    assert!(rs.contains("__s.borrow_mut().scores.insert"));
}

#[test]
fn abi2_zero_wasm_static_html_seo_and_utility_css() {
    let src = r#"state headline = "Ship Faster with Dyro"
state cards: list[str] = ["Zero-WASM Static", "Utility CSS", "Compile-Time SEO"]

view app():
    main(class="min-h-screen bg-slate-950 text-white p-8 md:p-12"):
        h1(class="text-4xl font-bold text-cyan-400"):
            text(headline)
        ul(class="grid grid-cols-3 gap-4 mt-6"):
            for f in cards:
                li(class="p-4 rounded-xl bg-slate-900 border border-slate-700 hover:bg-slate-800"):
                    text(f)
"#;
    let ir = compile_source_to_ir(src, View::Human, Some("landing.dyh")).unwrap();
    let prog = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    assert!(is_purely_static(&prog));
    let css = generate_utility_css(&prog);
    assert!(css.contains(".min-h-screen"));
    assert!(css.contains(".bg-slate-950"));
    assert!(css.contains(".grid-cols-3"));
    assert!(css.contains("@media (min-width: 768px)"));
    assert!(css.contains(":hover"));

    let web = WebConfig {
        title: Some("Dyro Landing".to_string()),
        description: Some("Ultra-light static HTML from Dyro.".to_string()),
        lang: Some("en".to_string()),
        og_image: Some("https://dyro.dev/og.png".to_string()),
        canonical: Some("https://dyro.dev/".to_string()),
        stylesheets: vec!["https://example.com/extra.css".to_string()],
        scripts: vec![],
    };
    let html = build_static_html(&prog, "fallback", &web);
    assert!(html.len() < 10_000, "static HTML should be tiny, got {} bytes", html.len());
    assert!(!html.contains("<script"), "zero-WASM static HTML must have no <script>");
    assert!(!html.contains(".wasm"), "zero-WASM static HTML must have no .wasm");
    assert!(html.contains("<title>Dyro Landing</title>"));
    assert!(html.contains("name=\"description\""));
    assert!(html.contains("og:image"));
    assert!(html.contains("Ship Faster with Dyro"));
    assert!(html.contains("Zero-WASM Static"));
    assert!(html.contains("Compile-Time SEO"));
}

#[test]
fn abi2_manifest_web_section_roundtrip() {
    let toml = r#"[package]
name = "saas"
version = "0.1.0"
entry = "src/main.dyh"
target = "html"

[web]
title = "SaaS App"
description = "Built with Dyro"
lang = "en"
og_image = "https://example.com/og.png"
canonical = "https://example.com/"
stylesheets = ["https://cdn.example.com/a.css"]
scripts = ["https://cdn.jsdelivr.net/npm/chart.js"]
"#;
    let m = Manifest::parse(toml).unwrap();
    assert_eq!(m.web.title.as_deref(), Some("SaaS App"));
    assert_eq!(m.web.description.as_deref(), Some("Built with Dyro"));
    assert_eq!(m.web.stylesheets, vec!["https://cdn.example.com/a.css"]);
    assert_eq!(m.web.scripts, vec!["https://cdn.jsdelivr.net/npm/chart.js"]);
    let re = Manifest::parse(&m.to_toml()).unwrap();
    assert_eq!(m, re);
}

#[test]
fn abi2_cli_static_target_exports_pure_html() {
    let tmp = std::env::temp_dir().join(format!("dyro_static_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let dyh_path = tmp.join("site.dyh");
    let out_html = tmp.join("site.html");
    fs::write(
        &dyh_path,
        "view app():\n    div(class=\"p-6 bg-slate-950 text-white\"):\n        h1(class=\"text-2xl font-bold\"):\n            text(\"Static Site\")\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_dyro"))
        .args([
            "build",
            dyh_path.to_str().unwrap(),
            "--target",
            "static",
            "-o",
            out_html.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "static build failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = fs::read_to_string(&out_html).unwrap();
    assert!(html.contains("Static Site"));
    assert!(html.contains(".bg-slate-950"));
    assert!(!html.contains("<script"));
    let _ = fs::remove_dir_all(&tmp);
}
