use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use dyro::lsp::parse_json;

fn send_lsp(writer: &mut impl Write, payload: &str) {
    write!(
        writer,
        "Content-Length: {}\r\n\r\n{}",
        payload.len(),
        payload
    )
    .unwrap();
    writer.flush().unwrap();
}

fn read_lsp(reader: &mut impl BufRead) -> String {
    let mut len: usize = 0;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).unwrap();
        assert!(n > 0, "unexpected EOF from dyro lsp");
        let t = line.trim();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap();
            }
        }
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).unwrap();
    String::from_utf8(buf).unwrap()
}

#[test]
fn lsp_initialize_diagnostics_hover_formatting_and_project_view() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dyro"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn dyro lsp");

    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    // 1. initialize
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
    );
    let init_resp = parse_json(&read_lsp(&mut stdout)).unwrap();
    assert_eq!(init_resp.get("id").and_then(|v| v.as_u64()), Some(1));
    assert!(init_resp
        .get("result")
        .and_then(|r| r.get("capabilities"))
        .and_then(|c| c.get("hoverProvider"))
        .is_some());

    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#,
    );

    // 2. didOpen valid .dyh -> 0 diagnostics
    let dyh_uri = "file:///sum_even.dyh";
    let dyh_text = "fn sum_even(nums: list[int]) -> int:\n    total = 0\n    for n in nums:\n        if n % 2 == 0:\n            total += n\n    return total\n";
    let open_dyh = format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":{{"uri":"{}","languageId":"dyro-human","version":1,"text":"{}"}}}}}}"#,
        dyh_uri,
        dyh_text.replace('\n', "\\n")
    );
    send_lsp(&mut stdin, &open_dyh);
    let diag1 = parse_json(&read_lsp(&mut stdout)).unwrap();
    assert_eq!(
        diag1.get("method").and_then(|v| v.as_str()),
        Some("textDocument/publishDiagnostics")
    );
    assert_eq!(
        diag1
            .get("params")
            .and_then(|p| p.get("diagnostics"))
            .and_then(|d| d.as_array())
            .map(|a| a.len()),
        Some(0)
    );

    // 3. hover on `sum_even` (line 0, char 4) -> inferred `ref list<int>` and `!pure`
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///sum_even.dyh"},"position":{"line":0,"character":4}}}"#,
    );
    let hover1 = parse_json(&read_lsp(&mut stdout)).unwrap();
    let hover_val = hover1
        .get("result")
        .and_then(|r| r.get("contents"))
        .and_then(|c| c.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        hover_val.contains("ref list<int>") && hover_val.contains("!pure"),
        "unexpected hover for sum_even: {}",
        hover_val
    );

    // 4. hover on `total` (line 1, char 5) -> inferred `mut total: int`
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///sum_even.dyh"},"position":{"line":1,"character":5}}}"#,
    );
    let hover2 = parse_json(&read_lsp(&mut stdout)).unwrap();
    let hover2_val = hover2
        .get("result")
        .and_then(|r| r.get("contents"))
        .and_then(|c| c.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(
        hover2_val.contains("mut total: int"),
        "unexpected hover for total: {}",
        hover2_val
    );

    // 5. formatting
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///sum_even.dyh"}}}"#,
    );
    let fmt_resp = parse_json(&read_lsp(&mut stdout)).unwrap();
    let new_text = fmt_resp
        .get("result")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .and_then(|e| e.get("newText"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(new_text.contains("fn sum_even(nums: list[int]) -> int:"));

    // 6. dyro/projectView (.dyh -> .dya)
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":5,"method":"dyro/projectView","params":{"uri":"file:///sum_even.dyh"}}"#,
    );
    let proj_resp = parse_json(&read_lsp(&mut stdout)).unwrap();
    let projected = proj_resp
        .get("result")
        .and_then(|r| r.get("projected"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert!(projected.contains("fn sum_even(nums: ref list<int>) -> int !pure"));
    assert!(projected.contains("mut total: int = 0;"));

    // 7. didOpen invalid .dya -> E0106 diagnostic
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///bad.dya","languageId":"dyro-ai","version":1,"text":"fn bad(x: ref int) -> void !pure {\n  print(ref x);\n}\n"}}}"#,
    );
    let diag2 = parse_json(&read_lsp(&mut stdout)).unwrap();
    let code = diag2
        .get("params")
        .and_then(|p| p.get("diagnostics"))
        .and_then(|d| d.as_array())
        .and_then(|a| a.first())
        .and_then(|d| d.get("code"))
        .and_then(|v| v.as_str());
    assert_eq!(code, Some("E0106"));

    // 8. shutdown & exit
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":6,"method":"shutdown","params":null}"#,
    );
    let _ = read_lsp(&mut stdout);
    send_lsp(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"exit","params":null}"#,
    );
    drop(stdin);

    let status = child.wait().unwrap();
    assert!(status.success());
}
