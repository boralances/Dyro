use std::fs;
use std::process::Command;

use dyro::backend::{compile_to_native, emit_rust};
use dyro::{compile_source_to_ir, View};

#[test]
fn v13_sql_rich_where_like_and_http_query_param() {
    let sql_path = std::env::temp_dir()
        .join(format!("dyro_v13_sql_{}.sql", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let _ = fs::remove_file(&sql_path);
    let src = format!(
        r#"import std::sql
import std::http
import std::json

fn main():
    assert_eq(std::http::query_param("/api/items?q=hello%20world&page=2", "q"), "hello world")
    assert_eq(std::http::query_param("/api/items?q=hello%20world&page=2", "page"), "2")

    _o = std::sql::open("{sql_path}")
    _m = std::sql::migrate(1, "CREATE TABLE items (name, price, tag)")
    _idx = std::sql::exec("CREATE INDEX idx_tag ON items(tag)")
    _1 = std::sql::exec("INSERT INTO items (name, price, tag) VALUES ('Pro Keyboard', '120', 'gear')")
    _2 = std::sql::exec("INSERT INTO items (name, price, tag) VALUES ('Studio Mouse', '60', 'gear')")
    _3 = std::sql::exec("INSERT INTO items (name, price, tag) VALUES ('Desk Lamp', '45', 'home')")

    # Numeric > AND LIKE
    match std::sql::query_json("SELECT name FROM items WHERE price > 50 AND name LIKE '%Key%'"):
        Ok(j):
            assert_eq(std::json::array_len(j, ""), 1)
            match std::json::get_str(j, "0.name"):
                Some(n):
                    assert_eq(n, "Pro Keyboard")
                None:
                    assert(false)
        Err(_e):
            assert(false)

    # OR + !=
    match std::sql::query_json("SELECT name FROM items WHERE price < 50 OR price >= 120"):
        Ok(j):
            assert_eq(std::json::array_len(j, ""), 2)
        Err(_e):
            assert(false)

    print("V13_PROD_OK")
"#
    );
    let ir = compile_source_to_ir(&src, View::Human, Some("v13.dyh")).unwrap();
    let rs = emit_rust(&ir);
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let bin = std::env::temp_dir().join(format!("dyro_v13_bin_{}{}", std::process::id(), ext));
    compile_to_native(&rs, &bin).expect("native compile failed");
    let out = Command::new(&bin).output().expect("run failed");
    let _ = fs::remove_file(&bin);
    let _ = fs::remove_file(&sql_path);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "V13_PROD_OK");
}

#[test]
fn v13_dyro_add_sqlite_and_postgres_presets() {
    let tmp = std::env::temp_dir().join(format!("dyro_v13_add_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::write(
        tmp.join("dyro.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nentry = \"src/main.dyh\"\ntarget = \"native\"\n\n[dependencies]\n",
    )
    .unwrap();

    for preset in ["sqlite", "postgres"] {
        let out = Command::new(env!("CARGO_BIN_EXE_dyro"))
            .args(["add", preset])
            .current_dir(&tmp)
            .output()
            .unwrap();
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    }
    let toml = fs::read_to_string(tmp.join("dyro.toml")).unwrap();
    assert!(toml.contains("rusqlite"));
    assert!(toml.contains("bundled"));
    assert!(toml.contains("sqlx"));
    assert!(toml.contains("postgres"));
    let _ = fs::remove_dir_all(&tmp);
}
