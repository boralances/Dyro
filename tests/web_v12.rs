use std::fs;
use std::process::Command;

use dyro::backend::ssr::{build_static_html, is_purely_static};
use dyro::backend::utility_css::generate_utility_css;
use dyro::backend::wasm::checked_source;
use dyro::backend::{compile_to_native, emit_rust};
use dyro::loader::Program;
use dyro::manifest::WebConfig;
use dyro::{compile_source_to_ir, convert_source, View};

#[test]
fn v12_slot_roundtrip_ssr_wasm_and_arbitrary_utility_css() {
    let src = r#"state count = 0

fn inc():
    count += 1

view GlassCard(title: str):
    section(class="w-[360px] p-6 rounded-2xl bg-slate-900 border border-slate-800 shadow-xl"):
        h2(class="text-lg font-bold text-cyan-400"):
            text(title)
        slot()

view app():
    main(class="min-h-screen bg-slate-950 text-white p-8"):
        GlassCard("Interactive Slot"):
            p(class="text-sm text-slate-300"):
                text(count)
            button(class="bg-gradient-to-r from-cyan-500 to-blue-600 px-4 py-2 rounded-lg font-bold hover:scale-105 transition animate-pulse", on_click=inc):
                text("Increment")
"#;
    let ir1 = compile_source_to_ir(src, View::Human, Some("slot.dyh")).unwrap();
    let dya = convert_source(src, View::Human, Some("slot.dyh")).unwrap();
    let ir2 = compile_source_to_ir(&dya, View::Ai, Some("slot.dya")).unwrap();
    let dyh2 = convert_source(&dya, View::Ai, Some("slot.dyh")).unwrap();
    let ir3 = compile_source_to_ir(&dyh2, View::Human, Some("slot.dyh")).unwrap();
    assert_eq!(ir1, ir2);
    assert_eq!(ir2, ir3);

    let prog = Program {
        entry: ir1,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    assert!(!is_purely_static(&prog), "slotted button has on_click so must hydrate");
    let css = generate_utility_css(&prog);
    assert!(css.contains("width: 360px;"));
    assert!(css.contains("linear-gradient(to right"));
    assert!(css.contains("--dyro-from: #06b6d4;"));
    assert!(css.contains("--dyro-to: #2563eb;"));
    assert!(css.contains("@keyframes dyro-pulse"));

    let html = build_static_html(&prog, "Slot Demo", &WebConfig::default());
    assert!(html.contains("Interactive Slot"));
    assert!(html.contains("Increment"));

    let rs = checked_source(&prog).expect("slot WASM codegen should succeed");
    assert!(rs.contains("fn __view_GlassCard("));
    assert!(rs.contains("__slot(&document, &"));
}

#[test]
fn v12_std_sql_params_join_group_by_and_transactions() {
    let sql_path = std::env::temp_dir()
        .join(format!("dyro_v12_sql_{}.sql", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let _ = fs::remove_file(&sql_path);
    let src = format!(
        r#"import std::sql
import std::json

fn main():
    _o = std::sql::open("{sql_path}")
    _m1 = std::sql::migrate(1, "CREATE TABLE users (id, name)")
    _m2 = std::sql::migrate(2, "CREATE TABLE orders (id, user_id, amount)")

    # Parameterized insert (SQL injection payload treated as literal data)
    _p1 = std::sql::exec_params("INSERT INTO users (id, name) VALUES (?, ?)", ["1", "Alice"])
    _p2 = std::sql::exec_params("INSERT INTO users (id, name) VALUES (?, ?)", ["2", "Bob' OR 1=1 --"])

    # Transaction rollback test
    _b1 = std::sql::begin()
    _p3 = std::sql::exec_params("INSERT INTO users (id, name) VALUES (?, ?)", ["3", "Ghost"])
    assert_eq(std::sql::count("users"), 3)
    _rb = std::sql::rollback()
    assert_eq(std::sql::count("users"), 2)

    # Transaction commit test
    _b2 = std::sql::begin()
    _o1 = std::sql::exec("INSERT INTO orders (id, user_id, amount) VALUES ('10', '1', '50')")
    _o2 = std::sql::exec("INSERT INTO orders (id, user_id, amount) VALUES ('11', '1', '70')")
    _o3 = std::sql::exec("INSERT INTO orders (id, user_id, amount) VALUES ('12', '2', '30')")
    _cm = std::sql::commit()

    # INNER JOIN + GROUP BY + SUM + COUNT
    match std::sql::query_json("SELECT users.name AS customer, COUNT(*) AS cnt, SUM(amount) AS total FROM users INNER JOIN orders ON users.id = orders.user_id GROUP BY users.name ORDER BY customer ASC"):
        Ok(j):
            assert_eq(std::json::array_len(j, ""), 2)
            match std::json::get_str(j, "0.customer"):
                Some(n):
                    assert_eq(n, "Alice")
                None:
                    assert(false)
            match std::json::get_str(j, "0.total"):
                Some(t):
                    assert_eq(t, "120")
                None:
                    assert(false)
        Err(_e):
            assert(false)

    print("SQL_V12_OK")
"#
    );
    let ir = compile_source_to_ir(&src, View::Human, Some("sql_v12.dyh")).unwrap();
    let rs = emit_rust(&ir);
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let bin = std::env::temp_dir().join(format!("dyro_v12_sql_bin_{}{}", std::process::id(), ext));
    compile_to_native(&rs, &bin).expect("native compile failed");
    let out = Command::new(&bin).output().expect("run failed");
    let _ = fs::remove_file(&bin);
    let _ = fs::remove_file(&sql_path);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "SQL_V12_OK");
}
