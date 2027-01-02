use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::backend::{compile_to_native, emit_rust};
use crate::diag::Diagnostic;
use crate::frontend::{dya, dyh};
use crate::lsp::{parse_json, JsonValue};
use crate::{compile_source_to_ir, View};

const DYRO_SPEC: &str = include_str!("../DYRO_SPEC.md");

fn parse_view(s: &str) -> View {
    if s == "dya" {
        View::Ai
    } else {
        View::Human
    }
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

fn tool_schema(name: &str, desc: &str) -> JsonValue {
    let mut properties = vec![
        (
            "view".to_string(),
            JsonValue::Object(vec![
                ("type".to_string(), JsonValue::Str("string".to_string())),
                (
                    "enum".to_string(),
                    JsonValue::Array(vec![
                        JsonValue::Str("dyh".to_string()),
                        JsonValue::Str("dya".to_string()),
                    ]),
                ),
            ]),
        ),
        (
            "code".to_string(),
            JsonValue::Object(vec![(
                "type".to_string(),
                JsonValue::Str("string".to_string()),
            )]),
        ),
    ];
    if name == "dyro_check" {
        properties.push((
            "target".into(),
            parse_json(r#"{"type":"string","enum":["native","wasm","html","static","unreal"]}"#)
                .unwrap(),
        ));
        properties.push(("roundtrip".into(),parse_json(r#"{"type":"boolean","description":"Verify both canonical projections and typed IR equality."}"#).unwrap()));
    }
    JsonValue::Object(vec![
        ("name".to_string(), JsonValue::Str(name.to_string())),
        ("description".to_string(), JsonValue::Str(desc.to_string())),
        (
            "inputSchema".to_string(),
            JsonValue::Object(vec![
                ("type".to_string(), JsonValue::Str("object".to_string())),
                ("properties".to_string(), JsonValue::Object(properties)),
                (
                    "required".to_string(),
                    JsonValue::Array(vec![
                        JsonValue::Str("view".to_string()),
                        JsonValue::Str("code".to_string()),
                    ]),
                ),
            ]),
        ),
    ])
}

fn call_tool(name: &str, args: &JsonValue) -> (JsonValue, bool) {
    if name == "dyro_capabilities" {
        return (
            parse_json(&crate::media::capabilities(false, false))
                .expect("compiler capability JSON"),
            false,
        );
    }
    let view_str = args.get("view").and_then(|v| v.as_str()).unwrap_or("");
    let bad_input = |message: &str| {
        let diag = Diagnostic::error("CLI001", message, crate::diag::Span::point(1, 1));
        (
            JsonValue::Object(vec![
                ("ok".into(), JsonValue::Bool(false)),
                ("diagnostics".into(), diags_to_json(&[diag])),
            ]),
            false,
        )
    };
    if !matches!(view_str, "dyh" | "dya") || args.get("code").and_then(JsonValue::as_str).is_none()
    {
        return bad_input("Provide view (dyh or dya) and a source string in code.");
    }
    if name == "dyro_check"
        && (!matches!(args.get("roundtrip"), None | Some(JsonValue::Bool(_)))
            || !matches!(args.get("target"), None | Some(JsonValue::Str(_))))
    {
        return bad_input("Expected a string target and a boolean roundtrip option.");
    }
    let code = args.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let view = parse_view(view_str);
    let file_name = if view == View::Human {
        "mcp.dyh"
    } else {
        "mcp.dya"
    };

    match name {
        "dyro_check" => match compile_source_to_ir(code, view, Some(file_name)).and_then(|entry| {
            let program = crate::loader::Program {
                entry,
                modules: vec![],
                extra_crates: vec![],
            };
            if let Some(target) = args.get("target").and_then(JsonValue::as_str) {
                crate::validation::validate_target(
                    &program,
                    target,
                    std::path::Path::new(file_name),
                )?;
            }
            if matches!(args.get("roundtrip"), Some(JsonValue::Bool(true))) {
                crate::validation::roundtrip(&program, file_name)?;
            }
            Ok(())
        }) {
            Ok(_) => (
                JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(true)),
                    ("diagnostics".to_string(), JsonValue::Array(vec![])),
                ]),
                false,
            ),
            Err(diags) => (
                JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(false)),
                    ("diagnostics".to_string(), diags_to_json(&diags)),
                ]),
                false,
            ),
        },
        "dyro_project" => {
            let opposite = if view == View::Human { "dya" } else { "dyh" };
            match compile_source_to_ir(code, view, Some(file_name)) {
                Ok(ir) => {
                    let projected = if view == View::Human {
                        dya::emit_dya(&ir)
                    } else {
                        dyh::emit_dyh(&ir)
                    };
                    (
                        JsonValue::Object(vec![
                            ("ok".to_string(), JsonValue::Bool(true)),
                            (
                                "opposite_view".to_string(),
                                JsonValue::Str(opposite.to_string()),
                            ),
                            ("projected_code".to_string(), JsonValue::Str(projected)),
                            ("diagnostics".to_string(), JsonValue::Array(vec![])),
                        ]),
                        false,
                    )
                }
                Err(diags) => (
                    JsonValue::Object(vec![
                        ("ok".to_string(), JsonValue::Bool(false)),
                        (
                            "opposite_view".to_string(),
                            JsonValue::Str(opposite.to_string()),
                        ),
                        ("projected_code".to_string(), JsonValue::Null),
                        ("diagnostics".to_string(), diags_to_json(&diags)),
                    ]),
                    false,
                ),
            }
        }
        "dyro_format" => match compile_source_to_ir(code, view, Some(file_name)) {
            Ok(ir) => {
                let formatted = if view == View::Human {
                    dyh::emit_dyh(&ir)
                } else {
                    dya::emit_dya(&ir)
                };
                (
                    JsonValue::Object(vec![
                        ("ok".to_string(), JsonValue::Bool(true)),
                        ("formatted_code".to_string(), JsonValue::Str(formatted)),
                        ("diagnostics".to_string(), JsonValue::Array(vec![])),
                    ]),
                    false,
                )
            }
            Err(diags) => (
                JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(false)),
                    ("formatted_code".to_string(), JsonValue::Null),
                    ("diagnostics".to_string(), diags_to_json(&diags)),
                ]),
                false,
            ),
        },
        "dyro_ir" => match compile_source_to_ir(code, view, Some(file_name)) {
            Ok(ir) => (
                JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(true)),
                    ("ir".to_string(), JsonValue::Str(format!("{:#?}", ir))),
                    ("diagnostics".to_string(), JsonValue::Array(vec![])),
                ]),
                false,
            ),
            Err(diags) => (
                JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(false)),
                    ("ir".to_string(), JsonValue::Null),
                    ("diagnostics".to_string(), diags_to_json(&diags)),
                ]),
                false,
            ),
        },
        "dyro_run" => {
            let t_compile = Instant::now();
            let ir = match compile_source_to_ir(code, view, Some(file_name)) {
                Ok(m) => m,
                Err(diags) => {
                    return (
                        JsonValue::Object(vec![
                            ("ok".to_string(), JsonValue::Bool(false)),
                            ("stdout".to_string(), JsonValue::Str(String::new())),
                            (
                                "stderr".to_string(),
                                JsonValue::Str("check failed".to_string()),
                            ),
                            ("compile_ms".to_string(), JsonValue::Num(0.0)),
                            ("run_ms".to_string(), JsonValue::Num(0.0)),
                            ("diagnostics".to_string(), diags_to_json(&diags)),
                        ]),
                        false,
                    );
                }
            };
            let rs_code = emit_rust(&ir);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let ext = if cfg!(windows) { ".exe" } else { "" };
            let temp_bin = std::env::temp_dir().join(format!(
                "dyro_mcp_run_{}_{}{}",
                std::process::id(),
                nanos,
                ext
            ));
            if let Err(e) = compile_to_native(&rs_code, &temp_bin) {
                return (
                    JsonValue::Object(vec![
                        ("ok".to_string(), JsonValue::Bool(false)),
                        ("stdout".to_string(), JsonValue::Str(String::new())),
                        ("stderr".to_string(), JsonValue::Str(e)),
                        (
                            "compile_ms".to_string(),
                            JsonValue::Num(t_compile.elapsed().as_millis() as f64),
                        ),
                        ("run_ms".to_string(), JsonValue::Num(0.0)),
                    ]),
                    false,
                );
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
                    return (
                        JsonValue::Object(vec![
                            ("ok".to_string(), JsonValue::Bool(false)),
                            ("stdout".to_string(), JsonValue::Str(String::new())),
                            ("stderr".to_string(), JsonValue::Str(e.to_string())),
                            ("compile_ms".to_string(), JsonValue::Num(compile_ms)),
                            ("run_ms".to_string(), JsonValue::Num(0.0)),
                        ]),
                        false,
                    );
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
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
            let out = child.wait_with_output();
            let run_ms = t_run.elapsed().as_millis() as f64;
            let _ = fs::remove_file(&temp_bin);
            let (ok, stdout, stderr) = match out {
                Ok(o) => {
                    let s_out = String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n");
                    let mut s_err = String::from_utf8_lossy(&o.stderr).replace("\r\n", "\n");
                    if timed_out {
                        s_err.push_str("\nExecution timed out after 5s.");
                    }
                    (!timed_out && o.status.success(), s_out, s_err)
                }
                Err(e) => (false, String::new(), e.to_string()),
            };
            (
                JsonValue::Object(vec![
                    ("ok".to_string(), JsonValue::Bool(ok)),
                    ("stdout".to_string(), JsonValue::Str(stdout)),
                    ("stderr".to_string(), JsonValue::Str(stderr)),
                    ("compile_ms".to_string(), JsonValue::Num(compile_ms)),
                    ("run_ms".to_string(), JsonValue::Num(run_ms)),
                ]),
                false,
            )
        }
        other => (
            JsonValue::Object(vec![
                ("ok".to_string(), JsonValue::Bool(false)),
                (
                    "error".to_string(),
                    JsonValue::Str(format!("unknown tool `{}`", other)),
                ),
            ]),
            true,
        ),
    }
}

fn write_line_json(writer: &mut impl Write, val: &JsonValue) -> io::Result<()> {
    writeln!(writer, "{}", val.to_json_string())?;
    writer.flush()
}

pub fn run_mcp_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();

    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let msg = match parse_json(trimmed) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let method = msg
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let id = msg.get("id").cloned();
        let params = msg.get("params");

        if id.is_none() {
            // Notification (e.g. notifications/initialized) — no response
            continue;
        }
        let id = id.unwrap();

        let resp = match method.as_str() {
            "initialize" => {
                let client_proto = params
                    .and_then(|p| p.get("protocolVersion"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("2024-11-05");
                let result = JsonValue::Object(vec![
                    (
                        "protocolVersion".to_string(),
                        JsonValue::Str(client_proto.to_string()),
                    ),
                    (
                        "capabilities".to_string(),
                        JsonValue::Object(vec![
                            ("tools".to_string(), JsonValue::Object(vec![])),
                            ("resources".to_string(), JsonValue::Object(vec![])),
                        ]),
                    ),
                    (
                        "serverInfo".to_string(),
                        JsonValue::Object(vec![
                            ("name".to_string(), JsonValue::Str("dyro-mcp".to_string())),
                            (
                                "version".to_string(),
                                JsonValue::Str(env!("CARGO_PKG_VERSION").to_string()),
                            ),
                        ]),
                    ),
                ]);
                JsonValue::Object(vec![
                    ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                    ("id".to_string(), id),
                    ("result".to_string(), result),
                ])
            }
            "ping" => JsonValue::Object(vec![
                ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                ("id".to_string(), id),
                ("result".to_string(), JsonValue::Object(vec![])),
            ]),
            "tools/list" => {
                let result = JsonValue::Object(vec![(
                    "tools".to_string(),
                    JsonValue::Array(vec![
                        parse_json(r#"{"name":"dyro_capabilities","description":"Discover compiler, browser ABI, media and installed build tools.","inputSchema":{"type":"object","properties":{},"additionalProperties":false}}"#).unwrap(),
                        tool_schema(
                            "dyro_check",
                            "Parse and type/borrow/effect-check Dyro (.dyh or .dya) code with optional target validation and roundtrip verification. Return structured diagnostics.",
                        ),
                        tool_schema(
                            "dyro_project",
                            "Losslessly project Dyro code 1-to-1 to the opposite view (.dyh <-> .dya).",
                        ),
                        tool_schema(
                            "dyro_format",
                            "Format Dyro (.dyh or .dya) code canonically through Core IR.",
                        ),
                        tool_schema(
                            "dyro_run",
                            "Compile and execute Dyro code natively (rustc -C opt-level=3) with a 5s timeout.",
                        ),
                        tool_schema(
                            "dyro_ir",
                            "Compile Dyro code and return the canonical Core IR dump.",
                        ),
                    ]),
                )]);
                JsonValue::Object(vec![
                    ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                    ("id".to_string(), id),
                    ("result".to_string(), result),
                ])
            }
            "tools/call" => {
                let tname = params
                    .and_then(|p| p.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let empty_obj = JsonValue::Object(vec![]);
                let targs = params
                    .and_then(|p| p.get("arguments"))
                    .unwrap_or(&empty_obj);
                let (payload, is_err) = call_tool(tname, targs);
                let result = JsonValue::Object(vec![
                    (
                        "content".to_string(),
                        JsonValue::Array(vec![JsonValue::Object(vec![
                            ("type".to_string(), JsonValue::Str("text".to_string())),
                            ("text".to_string(), JsonValue::Str(payload.to_json_string())),
                        ])]),
                    ),
                    ("isError".to_string(), JsonValue::Bool(is_err)),
                ]);
                JsonValue::Object(vec![
                    ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                    ("id".to_string(), id),
                    ("result".to_string(), result),
                ])
            }
            "resources/list" => {
                let result = JsonValue::Object(vec![(
                    "resources".to_string(),
                    JsonValue::Array(vec![JsonValue::Object(vec![
                        ("uri".to_string(), JsonValue::Str("dyro://spec".to_string())),
                        (
                            "name".to_string(),
                            JsonValue::Str("Dyro Language Specification".to_string()),
                        ),
                        (
                            "mimeType".to_string(),
                            JsonValue::Str("text/markdown".to_string()),
                        ),
                        (
                            "description".to_string(),
                            JsonValue::Str(
                                "Compact LLM grammar and error-code guide for Dyro (.dya and .dyh)."
                                    .to_string(),
                            ),
                        ),
                    ])]),
                )]);
                JsonValue::Object(vec![
                    ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                    ("id".to_string(), id),
                    ("result".to_string(), result),
                ])
            }
            "resources/templates/list" => JsonValue::Object(vec![
                ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                ("id".to_string(), id),
                (
                    "result".to_string(),
                    JsonValue::Object(vec![(
                        "resourceTemplates".to_string(),
                        JsonValue::Array(vec![]),
                    )]),
                ),
            ]),
            "prompts/list" => JsonValue::Object(vec![
                ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                ("id".to_string(), id),
                (
                    "result".to_string(),
                    JsonValue::Object(vec![("prompts".to_string(), JsonValue::Array(vec![]))]),
                ),
            ]),
            "resources/read" => {
                let uri = params
                    .and_then(|p| p.get("uri"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let result = if uri == "dyro://spec" {
                    JsonValue::Object(vec![(
                        "contents".to_string(),
                        JsonValue::Array(vec![JsonValue::Object(vec![
                            ("uri".to_string(), JsonValue::Str("dyro://spec".to_string())),
                            (
                                "mimeType".to_string(),
                                JsonValue::Str("text/markdown".to_string()),
                            ),
                            ("text".to_string(), JsonValue::Str(DYRO_SPEC.to_string())),
                        ])]),
                    )])
                } else {
                    JsonValue::Object(vec![("contents".to_string(), JsonValue::Array(vec![]))])
                };
                JsonValue::Object(vec![
                    ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                    ("id".to_string(), id),
                    ("result".to_string(), result),
                ])
            }
            _ => JsonValue::Object(vec![
                ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
                ("id".to_string(), id),
                (
                    "error".to_string(),
                    JsonValue::Object(vec![
                        ("code".to_string(), JsonValue::Num(-32601.0)),
                        (
                            "message".to_string(),
                            JsonValue::Str(format!("Method not found: {}", method)),
                        ),
                    ]),
                ),
            ]),
        };

        write_line_json(&mut writer, &resp)?;
    }

    Ok(())
}
