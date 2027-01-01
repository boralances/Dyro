use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::backend::{build_wasm, compile_to_native, emit_rust};
use crate::diag::Diagnostic;
use crate::frontend::{dya, dyh};
use crate::loader::Program;
use crate::lsp::{parse_json, JsonValue};
use crate::{compile_source_to_ir, View};

const INDEX_HTML: &str = include_str!("../studio/index.html");
const STYLE_CSS: &str = include_str!("../studio/style.css");
const APP_JS: &str = include_str!("../studio/app.js");

const EX_SUM_EVEN: &str = include_str!("../examples/sum_even.dyh");
const EX_COUNTER_TODO: &str = include_str!("../examples/counter_todo.dyh");
const EX_COIN_COLLECTOR: &str = include_str!("../examples/coin_collector.dyh");

const EX_MAP_CLOSURES: &str = r#"import std::math

struct Box<T>:
    value: T

fn first<T>(items: list[T]) -> Option[T]:
    if items.len() == 0:
        return None
    return Some(items[0])

fn main():
    scores = {"alice": 10, "bob": 25}
    scores.insert("carol", 40)
    print(scores["bob"])

    nums = [1, 2, 3, 4, 5]
    doubled = nums.filter(|x| x > 2).map(|x| x * 10)
    print(doubled)
    print(first(doubled))
    print(std::math::sqrt(144.0))
"#;

pub fn bind_studio(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port))
}

pub fn serve_listener(listener: TcpListener) -> io::Result<()> {
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                thread::spawn(move || {
                    let _ = handle_connection(s);
                });
            }
            Err(_) => break,
        }
    }
    Ok(())
}

pub fn run_studio(port: u16) -> io::Result<()> {
    let listener = bind_studio(port)?;
    let addr = listener.local_addr()?;
    println!("Dyro Studio v0.8.0 running at http://{}", addr);
    println!("Press Ctrl+C to stop.");
    serve_listener(listener)
}

fn write_http(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn write_json(stream: &mut TcpStream, status: &str, val: &JsonValue) -> io::Result<()> {
    let s = val.to_json_string();
    write_http(stream, status, "application/json; charset=utf-8", s.as_bytes())
}

fn diags_to_json(diags: &[Diagnostic]) -> JsonValue {
    let items: Vec<JsonValue> = diags
        .iter()
        .map(|d| {
            JsonValue::Object(vec![
                ("code".to_string(), JsonValue::Str(d.code.clone())),
                (
                    "severity".to_string(),
                    JsonValue::Str(d.severity.as_str().to_string()),
                ),
                ("line".to_string(), JsonValue::Num(d.span.line as f64)),
                ("col".to_string(), JsonValue::Num(d.span.col as f64)),
                ("end_col".to_string(), JsonValue::Num(d.span.end_col as f64)),
                ("message".to_string(), JsonValue::Str(d.message.clone())),
                (
                    "hint".to_string(),
                    match &d.hint {
                        Some(h) => JsonValue::Str(h.clone()),
                        None => JsonValue::Null,
                    },
                ),
            ])
        })
        .collect();
    JsonValue::Array(items)
}

fn parse_view_str(s: &str) -> View {
    if s == "dya" {
        View::Ai
    } else {
        View::Human
    }
}

fn handle_connection(mut stream: TcpStream) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return write_http(&mut stream, "400 Bad Request", "text/plain", b"Bad Request");
    }
    let method = parts[0];
    let path = parts[1].split('?').next().unwrap_or(parts[1]);

    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse::<usize>().unwrap_or(0);
            }
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }
    let body_str = String::from_utf8_lossy(&body).to_string();

    match (method, path) {
        ("GET", "/") => write_http(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            INDEX_HTML.as_bytes(),
        ),
        ("GET", "/style.css") => write_http(
            &mut stream,
            "200 OK",
            "text/css; charset=utf-8",
            STYLE_CSS.as_bytes(),
        ),
        ("GET", "/app.js") => write_http(
            &mut stream,
            "200 OK",
            "application/javascript; charset=utf-8",
            APP_JS.as_bytes(),
        ),
        ("GET", "/api/examples") => handle_examples(&mut stream),
        ("POST", "/api/project") => handle_project(&mut stream, &body_str),
        ("POST", "/api/format") => handle_format(&mut stream, &body_str),
        ("POST", "/api/run") => handle_run(&mut stream, &body_str),
        ("POST", "/api/build-wasm") => handle_build_wasm(&mut stream, &body_str),
        ("GET", p) if p.starts_with("/preview/") => handle_preview_asset(&mut stream, p),
        _ => write_http(&mut stream, "404 Not Found", "text/plain", b"Not Found"),
    }
}

fn handle_examples(stream: &mut TcpStream) -> io::Result<()> {
    let make_ex = |title: &str, dyh: &str, has_view: bool| {
        JsonValue::Object(vec![
            ("title".to_string(), JsonValue::Str(title.to_string())),
            ("dyh".to_string(), JsonValue::Str(dyh.to_string())),
            ("has_view".to_string(), JsonValue::Bool(has_view)),
        ])
    };
    let payload = JsonValue::Object(vec![(
        "examples".to_string(),
        JsonValue::Array(vec![
            make_ex("CLI / Sum Even", EX_SUM_EVEN, false),
            make_ex("Map, Generics & Closures", EX_MAP_CLOSURES, false),
            make_ex("Counter + Todo (WASM Web App)", EX_COUNTER_TODO, true),
            make_ex("Orbit / Three.js + Web Audio", include_str!("../examples/projects/orbit/src/main.dyh"), true),
            make_ex("Coin Collector (60 FPS Game)", EX_COIN_COLLECTOR, false),
        ]),
    )]);
    write_json(stream, "200 OK", &payload)
}

fn handle_project(stream: &mut TcpStream, body: &str) -> io::Result<()> {
    let req = match parse_json(body) {
        Ok(v) => v,
        Err(e) => {
            return write_json(
                stream,
                "400 Bad Request",
                &JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(false)),
                    ("error".to_string(), JsonValue::Str(e)),
                ]),
            );
        }
    };
    let view_str = req.get("view").and_then(|v| v.as_str()).unwrap_or("dyh");
    let code = req.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let view = parse_view_str(view_str);
    let opposite = match view {
        View::Human => "dya",
        View::Ai => "dyh",
    };
    let file_name = if view == View::Human {
        "studio.dyh"
    } else {
        "studio.dya"
    };

    match compile_source_to_ir(code, view, Some(file_name)) {
        Ok(ir) => {
            let projected = match view {
                View::Human => dya::emit_dya(&ir),
                View::Ai => dyh::emit_dyh(&ir),
            };
            let has_view = !ir.views.is_empty();
            let summary = format!(
                "{} fn, {} struct, {} state, {} view",
                ir.functions.len(),
                ir.structs.len(),
                ir.states.len(),
                ir.views.len()
            );
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(true)),
                (
                    "opposite_view".to_string(),
                    JsonValue::Str(opposite.to_string()),
                ),
                ("projected_code".to_string(), JsonValue::Str(projected)),
                ("diagnostics".to_string(), JsonValue::Array(vec![])),
                ("has_view".to_string(), JsonValue::Bool(has_view)),
                ("ir_summary".to_string(), JsonValue::Str(summary)),
            ]);
            write_json(stream, "200 OK", &resp)
        }
        Err(diags) => {
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(false)),
                (
                    "opposite_view".to_string(),
                    JsonValue::Str(opposite.to_string()),
                ),
                ("projected_code".to_string(), JsonValue::Null),
                ("diagnostics".to_string(), diags_to_json(&diags)),
                ("has_view".to_string(), JsonValue::Bool(false)),
                ("ir_summary".to_string(), JsonValue::Str("error".to_string())),
            ]);
            write_json(stream, "200 OK", &resp)
        }
    }
}

fn handle_format(stream: &mut TcpStream, body: &str) -> io::Result<()> {
    let req = match parse_json(body) {
        Ok(v) => v,
        Err(e) => {
            return write_json(
                stream,
                "400 Bad Request",
                &JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(false)),
                    ("error".to_string(), JsonValue::Str(e)),
                ]),
            );
        }
    };
    let view_str = req.get("view").and_then(|v| v.as_str()).unwrap_or("dyh");
    let code = req.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let view = parse_view_str(view_str);
    let file_name = if view == View::Human {
        "studio.dyh"
    } else {
        "studio.dya"
    };

    match compile_source_to_ir(code, view, Some(file_name)) {
        Ok(ir) => {
            let formatted = match view {
                View::Human => dyh::emit_dyh(&ir),
                View::Ai => dya::emit_dya(&ir),
            };
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(true)),
                ("formatted_code".to_string(), JsonValue::Str(formatted)),
                ("diagnostics".to_string(), JsonValue::Array(vec![])),
            ]);
            write_json(stream, "200 OK", &resp)
        }
        Err(diags) => {
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(false)),
                ("formatted_code".to_string(), JsonValue::Null),
                ("diagnostics".to_string(), diags_to_json(&diags)),
            ]);
            write_json(stream, "200 OK", &resp)
        }
    }
}

fn handle_run(stream: &mut TcpStream, body: &str) -> io::Result<()> {
    let req = match parse_json(body) {
        Ok(v) => v,
        Err(e) => {
            return write_json(
                stream,
                "400 Bad Request",
                &JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(false)),
                    ("stderr".to_string(), JsonValue::Str(e)),
                ]),
            );
        }
    };
    let view_str = req.get("view").and_then(|v| v.as_str()).unwrap_or("dyh");
    let code = req.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let view = parse_view_str(view_str);
    let file_name = if view == View::Human {
        "studio.dyh"
    } else {
        "studio.dya"
    };

    let t_compile = Instant::now();
    let ir = match compile_source_to_ir(code, view, Some(file_name)) {
        Ok(m) => m,
        Err(diags) => {
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(false)),
                ("stdout".to_string(), JsonValue::Str(String::new())),
                (
                    "stderr".to_string(),
                    JsonValue::Str(
                        diags
                            .iter()
                            .map(|d| d.format_human())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ),
                ),
                ("compile_ms".to_string(), JsonValue::Num(0.0)),
                ("run_ms".to_string(), JsonValue::Num(0.0)),
                ("diagnostics".to_string(), diags_to_json(&diags)),
            ]);
            return write_json(stream, "200 OK", &resp);
        }
    };

    let rs_code = emit_rust(&ir);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let temp_bin = std::env::temp_dir().join(format!(
        "dyro_studio_run_{}_{}{}",
        std::process::id(),
        nanos,
        ext
    ));

    if let Err(e) = compile_to_native(&rs_code, &temp_bin) {
        let resp = JsonValue::Object(vec![
            ("ok".to_string(), JsonValue::Bool(false)),
            ("stdout".to_string(), JsonValue::Str(String::new())),
            ("stderr".to_string(), JsonValue::Str(e)),
            (
                "compile_ms".to_string(),
                JsonValue::Num(t_compile.elapsed().as_millis() as f64),
            ),
            ("run_ms".to_string(), JsonValue::Num(0.0)),
            ("diagnostics".to_string(), JsonValue::Array(vec![])),
        ]);
        return write_json(stream, "200 OK", &resp);
    }
    let compile_ms = t_compile.elapsed().as_millis() as f64;

    let t_run = Instant::now();
    let mut child = match Command::new(&temp_bin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(&temp_bin);
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(false)),
                ("stdout".to_string(), JsonValue::Str(String::new())),
                ("stderr".to_string(), JsonValue::Str(e.to_string())),
                ("compile_ms".to_string(), JsonValue::Num(compile_ms)),
                ("run_ms".to_string(), JsonValue::Num(0.0)),
                ("diagnostics".to_string(), JsonValue::Array(vec![])),
            ]);
            return write_json(stream, "200 OK", &resp);
        }
    };

    let timeout = Duration::from_secs(5);
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if t_run.elapsed() > timeout {
                    let _ = child.kill();
                    timed_out = true;
                    break;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => break,
        }
    }

    let output = child.wait_with_output();
    let run_ms = t_run.elapsed().as_millis() as f64;
    let _ = fs::remove_file(&temp_bin);

    let (ok, stdout, stderr) = match output {
        Ok(o) => {
            let out_s = String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n");
            let mut err_s = String::from_utf8_lossy(&o.stderr).replace("\r\n", "\n");
            if timed_out {
                err_s.push_str("\n[Dyro Studio] Execution timed out after 5s.");
            }
            (!timed_out && o.status.success(), out_s, err_s)
        }
        Err(e) => (false, String::new(), e.to_string()),
    };

    let resp = JsonValue::Object(vec![
        ("ok".to_string(), JsonValue::Bool(ok)),
        ("stdout".to_string(), JsonValue::Str(stdout)),
        ("stderr".to_string(), JsonValue::Str(stderr)),
        ("compile_ms".to_string(), JsonValue::Num(compile_ms)),
        ("run_ms".to_string(), JsonValue::Num(run_ms)),
        ("diagnostics".to_string(), JsonValue::Array(vec![])),
    ]);
    write_json(stream, "200 OK", &resp)
}

fn preview_root() -> PathBuf {
    std::env::temp_dir().join("dyro_studio_previews")
}

fn handle_build_wasm(stream: &mut TcpStream, body: &str) -> io::Result<()> {
    let req = match parse_json(body) {
        Ok(v) => v,
        Err(e) => {
            return write_json(
                stream,
                "400 Bad Request",
                &JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(false)),
                    ("stderr".to_string(), JsonValue::Str(e)),
                ]),
            );
        }
    };
    let view_str = req.get("view").and_then(|v| v.as_str()).unwrap_or("dyh");
    let code = req.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let view = parse_view_str(view_str);
    let file_name = if view == View::Human {
        "studio.dyh"
    } else {
        "studio.dya"
    };

    let t0 = Instant::now();
    let ir = match compile_source_to_ir(code, view, Some(file_name)) {
        Ok(m) => m,
        Err(diags) => {
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(false)),
                ("preview_url".to_string(), JsonValue::Null),
                ("stderr".to_string(), JsonValue::Str("Fix diagnostics before building WASM.".to_string())),
                ("diagnostics".to_string(), diags_to_json(&diags)),
            ]);
            return write_json(stream, "200 OK", &resp);
        }
    };

    let program = Program {
        entry: ir,
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let id = format!("p_{}", nanos);
    let dist_dir = preview_root().join(&id);

    match build_wasm(&program, "studio_app", &dist_dir) {
        Ok(()) => {
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(true)),
                (
                    "preview_url".to_string(),
                    JsonValue::Str(format!("/preview/{}/index.html", id)),
                ),
                (
                    "build_ms".to_string(),
                    JsonValue::Num(t0.elapsed().as_millis() as f64),
                ),
                ("diagnostics".to_string(), JsonValue::Array(vec![])),
            ]);
            write_json(stream, "200 OK", &resp)
        }
        Err(e) => {
            let resp = JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(false)),
                ("preview_url".to_string(), JsonValue::Null),
                ("stderr".to_string(), JsonValue::Str(e)),
                ("diagnostics".to_string(), JsonValue::Array(vec![])),
            ]);
            write_json(stream, "200 OK", &resp)
        }
    }
}

fn handle_preview_asset(stream: &mut TcpStream, path: &str) -> io::Result<()> {
    let rest = path.trim_start_matches("/preview/");
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() != 2
        || parts[0].contains("..")
        || parts[1].contains("..")
        || parts[0].contains('\\')
        || parts[1].contains('\\')
    {
        return write_http(stream, "400 Bad Request", "text/plain", b"Invalid preview path");
    }
    let file_path = preview_root().join(parts[0]).join(parts[1]);
    let bytes = match fs::read(&file_path) {
        Ok(b) => b,
        Err(_) => return write_http(stream, "404 Not Found", "text/plain", b"Not Found"),
    };
    let mime = if parts[1].ends_with(".html") {
        "text/html; charset=utf-8"
    } else if parts[1].ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if parts[1].ends_with(".wasm") {
        "application/wasm"
    } else if parts[1].ends_with(".css") {
        "text/css; charset=utf-8"
    } else {
        "application/octet-stream"
    };
    write_http(stream, "200 OK", mime, &bytes)
}
