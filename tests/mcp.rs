use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use dyro::lsp::parse_json;

fn send_line(writer: &mut impl Write, json: &str) {
    writeln!(writer, "{}", json).unwrap();
    writer.flush().unwrap();
}

fn read_line(reader: &mut impl BufRead) -> String {
    let mut line = String::new();
    let n = reader.read_line(&mut line).unwrap();
    assert!(n > 0, "unexpected EOF from dyro mcp");
    line
}

#[test]
fn mcp_handshake_tools_and_spec_resource() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dyro"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn dyro mcp");

    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    // 1. initialize (echoes client protocolVersion)
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
    );
    let init = parse_json(&read_line(&mut stdout)).unwrap();
    assert_eq!(
        init.get("result")
            .and_then(|r| r.get("protocolVersion"))
            .and_then(|v| v.as_str()),
        Some("2025-06-18")
    );
    assert_eq!(
        init.get("result")
            .and_then(|r| r.get("serverInfo"))
            .and_then(|s| s.get("name"))
            .and_then(|v| v.as_str()),
        Some("dyro-mcp")
    );

    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}"#,
    );

    // 2. tools/list
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
    );
    let tools = parse_json(&read_line(&mut stdout)).unwrap();
    let tool_arr = tools
        .get("result")
        .and_then(|r| r.get("tools"))
        .and_then(|t| t.as_array())
        .unwrap();
    assert!(tool_arr
        .iter()
        .any(|t| t.get("name").and_then(|n| n.as_str()) == Some("dyro_capabilities")));
    assert!(tool_arr.len() >= 6);

    // 3. tools/call: dyro_check (valid .dyh)
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"dyro_check","arguments":{"view":"dyh","code":"fn add(a: int, b: int) -> int:\n    return a + b\n"}}}"#,
    );
    let chk_ok = parse_json(&read_line(&mut stdout)).unwrap();
    let chk_ok_text = chk_ok
        .get("result")
        .and_then(|r| r.get("content"))
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.get("text"))
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(chk_ok_text.contains("\"ok\":true"));

    for (options, expected) in [
        (r#""target":"html""#, "WEB001"),
        (r#""target":"native","roundtrip":true"#, "\"ok\":true"),
        (r#""roundtrip":"false""#, "CLI001"),
        (r#""target":"bogus""#, "TARGET001"),
    ] {
        let msg=r#"{"jsonrpc":"2.0","id":37,"method":"tools/call","params":{"name":"dyro_check","arguments":{"view":"dyh","code":"fn main():\n    print(1)\n",OPTIONS}}}"#.replace("OPTIONS",options);
        send_line(&mut stdin, &msg);
        let reply = parse_json(&read_line(&mut stdout)).unwrap();
        let text = reply
            .get("result")
            .unwrap()
            .get("content")
            .unwrap()
            .as_array()
            .unwrap()[0]
            .get("text")
            .unwrap()
            .as_str()
            .unwrap();
        assert!(text.contains(expected), "{text}");
    }

    // 4. tools/call: dyro_check (broken .dya -> E0106)
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"dyro_check","arguments":{"view":"dya","code":"fn bad(x: ref int) -> void !pure { print(ref x); }"}}}"#,
    );
    let chk_err = parse_json(&read_line(&mut stdout)).unwrap();
    let chk_err_text = chk_err
        .get("result")
        .and_then(|r| r.get("content"))
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.get("text"))
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(chk_err_text.contains("\"ok\":false"));
    assert!(chk_err_text.contains("E0106"));

    // 5. tools/call: dyro_project (.dyh -> .dya)
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"dyro_project","arguments":{"view":"dyh","code":"fn sq(x: int) -> int:\n    return x * x\n"}}}"#,
    );
    let proj = parse_json(&read_line(&mut stdout)).unwrap();
    let proj_text = proj
        .get("result")
        .and_then(|r| r.get("content"))
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.get("text"))
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(proj_text.contains("fn sq(x: ref int) -> int !pure"));

    // 6. tools/call: dyro_run
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"dyro_run","arguments":{"view":"dyh","code":"fn main():\n    print(21 * 2)\n"}}}"#,
    );
    let run_resp = parse_json(&read_line(&mut stdout)).unwrap();
    let run_text = run_resp
        .get("result")
        .and_then(|r| r.get("content"))
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.get("text"))
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(run_text.contains("\"ok\":true"));
    assert!(run_text.contains("42"));

    // 7. resources/read: dyro://spec
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":7,"method":"resources/read","params":{"uri":"dyro://spec"}}"#,
    );
    let spec_resp = parse_json(&read_line(&mut stdout)).unwrap();
    let spec_text = spec_resp
        .get("result")
        .and_then(|r| r.get("contents"))
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.get("text"))
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(spec_text.contains("DYRO_SPEC.md"));
    assert!(spec_text.contains("E0106"));
    assert!(spec_text.contains("!pure"));

    // 8. ping, resources/templates/list, prompts/list, unknown method
    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":8,"method":"ping","params":{}}"#,
    );
    let ping_resp = parse_json(&read_line(&mut stdout)).unwrap();
    assert!(ping_resp.get("result").is_some());
    assert!(ping_resp.get("error").is_none());

    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":9,"method":"resources/templates/list","params":{}}"#,
    );
    let tmpl_resp = parse_json(&read_line(&mut stdout)).unwrap();
    assert_eq!(
        tmpl_resp
            .get("result")
            .and_then(|r| r.get("resourceTemplates"))
            .and_then(|a| a.as_array())
            .map(|a| a.len()),
        Some(0)
    );

    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":10,"method":"prompts/list","params":{}}"#,
    );
    let prompts_resp = parse_json(&read_line(&mut stdout)).unwrap();
    assert_eq!(
        prompts_resp
            .get("result")
            .and_then(|r| r.get("prompts"))
            .and_then(|a| a.as_array())
            .map(|a| a.len()),
        Some(0)
    );

    send_line(
        &mut stdin,
        r#"{"jsonrpc":"2.0","id":11,"method":"unknown/method","params":{}}"#,
    );
    let err_resp = parse_json(&read_line(&mut stdout)).unwrap();
    assert!(err_resp.get("error").is_some());
    assert!(err_resp.get("result").is_none());

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());
}
