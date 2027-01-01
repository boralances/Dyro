use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;

use dyro::lsp::parse_json;
use dyro::studio::{bind_studio, serve_listener};

fn http_request(addr: &str, method: &str, path: &str, body: Option<&str>) -> (String, String) {
    let mut stream = TcpStream::connect(addr).expect("failed to connect to studio server");
    let body_bytes = body.unwrap_or("").as_bytes();
    let req = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        method,
        path,
        addr,
        body_bytes.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).unwrap();
    }
    stream.flush().unwrap();

    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (headers, resp_body) = raw.split_once("\r\n\r\n").expect("malformed HTTP response");
    (headers.to_string(), resp_body.to_string())
}

#[test]
fn studio_server_serves_ui_examples_project_format_and_run() {
    let listener = bind_studio(0).expect("failed to bind ephemeral studio port");
    let addr = listener.local_addr().unwrap().to_string();
    thread::spawn(move || {
        let _ = serve_listener(listener);
    });

    // 1. GET / serves Studio HTML
    let (h_idx, b_idx) = http_request(&addr, "GET", "/", None);
    assert!(h_idx.starts_with("HTTP/1.1 200 OK"));
    assert!(b_idx.contains("Dyro Studio"));

    // 2. GET /api/examples returns 5 examples including Orbit
    let (h_ex, b_ex) = http_request(&addr, "GET", "/api/examples", None);
    assert!(h_ex.starts_with("HTTP/1.1 200 OK"));
    let ex_json = parse_json(&b_ex).unwrap();
    assert_eq!(
        ex_json
            .get("examples")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(5)
    );

    // 3. POST /api/project (.dyh -> .dya)
    let proj_body = r#"{"view":"dyh","code":"fn sum_even(nums: list[int]) -> int:\n    total = 0\n    for n in nums:\n        if n % 2 == 0:\n            total += n\n    return total\n"}"#;
    let (_, b_proj) = http_request(&addr, "POST", "/api/project", Some(proj_body));
    let proj_json = parse_json(&b_proj).unwrap();
    assert_eq!(proj_json.get("ok"), Some(&dyro::lsp::JsonValue::Bool(true)));
    assert_eq!(
        proj_json.get("opposite_view").and_then(|v| v.as_str()),
        Some("dya")
    );
    let projected = proj_json
        .get("projected_code")
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(projected.contains("fn sum_even(nums: ref list<int>) -> int !pure"));

    // 4. POST /api/project with error -> E0106 diagnostic
    let bad_body = r#"{"view":"dya","code":"fn bad(x: ref int) -> void !pure {\n  print(ref x);\n}\n"}"#;
    let (_, b_bad) = http_request(&addr, "POST", "/api/project", Some(bad_body));
    let bad_json = parse_json(&b_bad).unwrap();
    assert_eq!(bad_json.get("ok"), Some(&dyro::lsp::JsonValue::Bool(false)));
    let code = bad_json
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|d| d.get("code"))
        .and_then(|v| v.as_str());
    assert_eq!(code, Some("E0106"));

    // 5. POST /api/format
    let fmt_body = r#"{"view":"dya","code":"fn add(a: own int, b: own int) -> int !pure { return a + b; }"}"#;
    let (_, b_fmt) = http_request(&addr, "POST", "/api/format", Some(fmt_body));
    let fmt_json = parse_json(&b_fmt).unwrap();
    assert_eq!(fmt_json.get("ok"), Some(&dyro::lsp::JsonValue::Bool(true)));
    let formatted = fmt_json
        .get("formatted_code")
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(formatted.contains("return (a + b);"));

    // 6. POST /api/run
    let run_body = r#"{"view":"dyh","code":"fn sum_even(nums: list[int]) -> int:\n    total = 0\n    for n in nums:\n        if n % 2 == 0:\n            total += n\n    return total\n\nfn main():\n    print(sum_even([1, 2, 3, 4, 5, 6]))\n"}"#;
    let (_, b_run) = http_request(&addr, "POST", "/api/run", Some(run_body));
    let run_json = parse_json(&b_run).unwrap();
    assert_eq!(run_json.get("ok"), Some(&dyro::lsp::JsonValue::Bool(true)));
    assert_eq!(
        run_json.get("stdout").and_then(|v| v.as_str()).map(|s| s.trim()),
        Some("12")
    );
}
