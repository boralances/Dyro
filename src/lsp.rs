use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};

use crate::diag::Diagnostic;
use crate::frontend::{dya, dyh};
use crate::ir::{self, Mutability, Pattern, Stmt};
use crate::{compile_source_to_ir, View};

#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        if let JsonValue::Object(entries) = self {
            entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let JsonValue::Str(s) = self {
            Some(s.as_str())
        } else {
            None
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        if let JsonValue::Num(n) = self {
            Some(*n as u64)
        } else {
            None
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        if let JsonValue::Array(arr) = self {
            Some(arr.as_slice())
        } else {
            None
        }
    }

    pub fn to_json_string(&self) -> String {
        match self {
            JsonValue::Null => "null".to_string(),
            JsonValue::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            JsonValue::Num(n) => {
                if n.fract() == 0.0 && *n >= i64::MIN as f64 && *n <= i64::MAX as f64 {
                    format!("{}", *n as i64)
                } else {
                    format!("{}", n)
                }
            }
            JsonValue::Str(s) => escape_json_str(s),
            JsonValue::Array(items) => {
                let mut out = String::from("[");
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&item.to_json_string());
                }
                out.push(']');
                out
            }
            JsonValue::Object(entries) => {
                let mut out = String::from("{");
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&escape_json_str(k));
                    out.push(':');
                    out.push_str(&v.to_json_string());
                }
                out.push('}');
                out
            }
        }
    }
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_lit("null", JsonValue::Null),
            Some(b't') => self.parse_lit("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_lit("false", JsonValue::Bool(false)),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            other => Err(format!("unexpected JSON byte: {:?}", other)),
        }
    }

    fn parse_lit(&mut self, lit: &str, val: JsonValue) -> Result<JsonValue, String> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("expected `{}`", lit))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err("expected `\"`".to_string());
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                if self.pos >= self.bytes.len() {
                    return Err("unterminated escape".to_string());
                }
                let esc = self.bytes[self.pos];
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.pos + 4 > self.bytes.len() {
                            return Err("truncated \\u escape".to_string());
                        }
                        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                            .map_err(|_| "invalid utf8 in \\u")?;
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| "invalid hex in \\u")?;
                        self.pos += 4;
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                    other => out.push(other as char),
                }
            } else {
                // UTF-8 decode chunk
                let start = self.pos - 1;
                while self.pos < self.bytes.len()
                    && self.bytes[self.pos] != b'"'
                    && self.bytes[self.pos] != b'\\'
                {
                    self.pos += 1;
                }
                let s = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|_| "invalid utf8 in string")?;
                out.push_str(s);
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') = self.peek() {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "utf8")?;
        let n = s
            .parse::<f64>()
            .map_err(|_| format!("invalid number `{}`", s))?;
        Ok(JsonValue::Num(n))
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("expected `,` or `]` in JSON array".to_string()),
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err("expected `:` in JSON object".to_string());
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("expected `,` or `}` in JSON object".to_string()),
            }
        }
        Ok(JsonValue::Object(entries))
    }
}

pub fn parse_json(src: &str) -> Result<JsonValue, String> {
    let mut p = JsonParser {
        bytes: src.as_bytes(),
        pos: 0,
    };
    p.parse_value()
}

fn read_message(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse::<usize>().ok();
            }
        }
    }
    let len = match content_length {
        Some(l) => l,
        None => return Ok(None),
    };
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    let s = String::from_utf8_lossy(&buf).to_string();
    Ok(Some(s))
}

fn write_message(writer: &mut impl Write, payload: &str) -> io::Result<()> {
    write!(
        writer,
        "Content-Length: {}\r\n\r\n{}",
        payload.len(),
        payload
    )?;
    writer.flush()
}

fn view_from_uri(uri: &str) -> Option<View> {
    if uri.ends_with(".dyh") {
        Some(View::Human)
    } else if uri.ends_with(".dya") {
        Some(View::Ai)
    } else {
        None
    }
}

fn diag_to_lsp(d: &Diagnostic) -> JsonValue {
    let line = d.span.line.saturating_sub(1) as f64;
    let start_col = d.span.col.saturating_sub(1) as f64;
    let end_col = d.span.end_col.max(d.span.col) as f64;
    let mut msg = d.message.clone();
    if let Some(hint) = &d.hint {
        msg.push_str(&format!(" (hint: {})", hint));
    }
    JsonValue::Object(vec![
        (
            "range".to_string(),
            JsonValue::Object(vec![
                (
                    "start".to_string(),
                    JsonValue::Object(vec![
                        ("line".to_string(), JsonValue::Num(line)),
                        ("character".to_string(), JsonValue::Num(start_col)),
                    ]),
                ),
                (
                    "end".to_string(),
                    JsonValue::Object(vec![
                        ("line".to_string(), JsonValue::Num(line)),
                        ("character".to_string(), JsonValue::Num(end_col)),
                    ]),
                ),
            ]),
        ),
        ("severity".to_string(), JsonValue::Num(1.0)),
        ("code".to_string(), JsonValue::Str(d.code.clone())),
        ("source".to_string(), JsonValue::Str("dyro".to_string())),
        ("message".to_string(), JsonValue::Str(msg)),
    ])
}

fn publish_diagnostics(writer: &mut impl Write, uri: &str, diags: &[Diagnostic]) -> io::Result<()> {
    let lsp_diags: Vec<JsonValue> = diags.iter().map(diag_to_lsp).collect();
    let notif = JsonValue::Object(vec![
        ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
        (
            "method".to_string(),
            JsonValue::Str("textDocument/publishDiagnostics".to_string()),
        ),
        (
            "params".to_string(),
            JsonValue::Object(vec![
                ("uri".to_string(), JsonValue::Str(uri.to_string())),
                ("diagnostics".to_string(), JsonValue::Array(lsp_diags)),
            ]),
        ),
    ]);
    write_message(writer, &notif.to_json_string())
}

fn ident_at_position(text: &str, line: usize, character: usize) -> Option<String> {
    let target_line = text.lines().nth(line)?;
    let chars: Vec<char> = target_line.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let idx = character.min(chars.len().saturating_sub(1));
    let is_id = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if !is_id(chars[idx]) {
        return None;
    }
    let mut start = idx;
    while start > 0 && is_id(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_id(chars[end]) {
        end += 1;
    }
    Some(chars[start..end].iter().collect())
}

fn hover_in_stmts(stmts: &[Stmt], name: &str) -> Option<String> {
    for stmt in stmts {
        match stmt {
            Stmt::Let {
                name: vname,
                mutability,
                ty,
                ..
            } => {
                if vname == name {
                    let kw = if *mutability == Mutability::Mut {
                        "mut"
                    } else {
                        "let"
                    };
                    return Some(format!("{} {}: {}", kw, vname, ty.format_dya()));
                }
            }
            Stmt::ForIn {
                var,
                var_mode,
                var_ty,
                body,
                ..
            } => {
                if var == name {
                    return Some(format!(
                        "{}: {} {}",
                        var,
                        var_mode.as_str(),
                        var_ty.format_dya()
                    ));
                }
                if let Some(h) = hover_in_stmts(body, name) {
                    return Some(h);
                }
            }
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                if let Some(h) = hover_in_stmts(then_body, name) {
                    return Some(h);
                }
                if let Some(h) = hover_in_stmts(else_body, name) {
                    return Some(h);
                }
            }
            Stmt::While { body, .. } => {
                if let Some(h) = hover_in_stmts(body, name) {
                    return Some(h);
                }
            }
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    match &arm.pattern {
                        Pattern::Some { var, mode, ty }
                        | Pattern::Ok { var, mode, ty }
                        | Pattern::Err { var, mode, ty }
                            if var == name =>
                        {
                            return Some(format!(
                                "{}: {} {}",
                                var,
                                mode.as_str(),
                                ty.format_dya()
                            ));
                        }
                        Pattern::EnumVariant { bindings, .. } => {
                            for (bname, bmode, bty) in bindings {
                                if bname == name {
                                    return Some(format!(
                                        "{}: {} {}",
                                        bname,
                                        bmode.as_str(),
                                        bty.format_dya()
                                    ));
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Some(h) = hover_in_stmts(&arm.body, name) {
                        return Some(h);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn find_hover_info(module: &ir::Module, ident: &str) -> Option<String> {
    for f in &module.functions {
        if f.name == ident {
            let async_kw = if f.is_async { "async " } else { "" };
            let tps = if f.type_params.is_empty() {
                String::new()
            } else {
                format!("<{}>", f.type_params.join(", "))
            };
            let params: Vec<String> = f
                .params
                .iter()
                .map(|p| format!("{}: {} {}", p.name, p.mode.as_str(), p.ty.format_dya()))
                .collect();
            return Some(format!(
                "{}fn {}{}({}) -> {} !{}",
                async_kw,
                f.name,
                tps,
                params.join(", "),
                f.ret_type.format_dya(),
                f.effect.as_str()
            ));
        }
    }
    for st in &module.states {
        if st.name == ident {
            return Some(format!("state {}: {} !dom", st.name, st.ty.format_dya()));
        }
    }
    for s in &module.structs {
        if s.name == ident {
            let fields: Vec<String> = s
                .fields
                .iter()
                .map(|f| format!("{}: {}", f.name, f.ty.format_dya()))
                .collect();
            return Some(format!("struct {} {{ {} }}", s.name, fields.join(", ")));
        }
    }
    for e in &module.enums {
        if e.name == ident {
            let vars: Vec<String> = e.variants.iter().map(|v| v.name.clone()).collect();
            return Some(format!("enum {} {{ {} }}", e.name, vars.join(", ")));
        }
    }
    for f in &module.functions {
        for p in &f.params {
            if p.name == ident {
                return Some(format!(
                    "{}: {} {}",
                    p.name,
                    p.mode.as_str(),
                    p.ty.format_dya()
                ));
            }
        }
        if let Some(h) = hover_in_stmts(&f.body, ident) {
            return Some(h);
        }
    }
    None
}

fn send_response(writer: &mut impl Write, id: JsonValue, result: JsonValue) -> io::Result<()> {
    let resp = JsonValue::Object(vec![
        ("jsonrpc".to_string(), JsonValue::Str("2.0".to_string())),
        ("id".to_string(), id),
        ("result".to_string(), result),
    ]);
    write_message(writer, &resp.to_json_string())
}

pub fn run_lsp_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();
    let mut docs: HashMap<String, String> = HashMap::new();

    while let Some(raw) = read_message(&mut reader)? {
        let msg = match parse_json(&raw) {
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

        match method.as_str() {
            "initialize" => {
                if let Some(id) = id {
                    let result = JsonValue::Object(vec![
                        (
                            "capabilities".to_string(),
                            JsonValue::Object(vec![
                                ("textDocumentSync".to_string(), JsonValue::Num(1.0)),
                                ("hoverProvider".to_string(), JsonValue::Bool(true)),
                                (
                                    "documentFormattingProvider".to_string(),
                                    JsonValue::Bool(true),
                                ),
                            ]),
                        ),
                        (
                            "serverInfo".to_string(),
                            JsonValue::Object(vec![
                                ("name".to_string(), JsonValue::Str("dyro-lsp".to_string())),
                                ("version".to_string(), JsonValue::Str(env!("CARGO_PKG_VERSION").to_string())),
                            ]),
                        ),
                    ]);
                    send_response(&mut writer, id, result)?;
                }
            }
            "initialized" => {}
            "shutdown" => {
                if let Some(id) = id {
                    send_response(&mut writer, id, JsonValue::Null)?;
                }
            }
            "exit" => break,
            "textDocument/didOpen" => {
                if let Some(td) = params.and_then(|p| p.get("textDocument")) {
                    if let (Some(uri), Some(text)) = (
                        td.get("uri").and_then(|v| v.as_str()),
                        td.get("text").and_then(|v| v.as_str()),
                    ) {
                        docs.insert(uri.to_string(), text.to_string());
                        if let Some(view) = view_from_uri(uri) {
                            match compile_source_to_ir(text, view, Some(uri)) {
                                Ok(_) => publish_diagnostics(&mut writer, uri, &[])?,
                                Err(diags) => publish_diagnostics(&mut writer, uri, &diags)?,
                            }
                        }
                    }
                }
            }
            "textDocument/didChange" => {
                if let Some(p) = params {
                    if let Some(uri) = p
                        .get("textDocument")
                        .and_then(|td| td.get("uri"))
                        .and_then(|v| v.as_str())
                    {
                        if let Some(text) = p
                            .get("contentChanges")
                            .and_then(|c| c.as_array())
                            .and_then(|arr| arr.last())
                            .and_then(|item| item.get("text"))
                            .and_then(|v| v.as_str())
                        {
                            docs.insert(uri.to_string(), text.to_string());
                            if let Some(view) = view_from_uri(uri) {
                                match compile_source_to_ir(text, view, Some(uri)) {
                                    Ok(_) => publish_diagnostics(&mut writer, uri, &[])?,
                                    Err(diags) => publish_diagnostics(&mut writer, uri, &diags)?,
                                }
                            }
                        }
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params
                    .and_then(|p| p.get("textDocument"))
                    .and_then(|td| td.get("uri"))
                    .and_then(|v| v.as_str())
                {
                    docs.remove(uri);
                    publish_diagnostics(&mut writer, uri, &[])?;
                }
            }
            "textDocument/formatting" => {
                if let Some(id) = id {
                    let mut edits = Vec::new();
                    if let Some(uri) = params
                        .and_then(|p| p.get("textDocument"))
                        .and_then(|td| td.get("uri"))
                        .and_then(|v| v.as_str())
                    {
                        if let (Some(text), Some(view)) = (docs.get(uri), view_from_uri(uri)) {
                            if let Ok(ir) = compile_source_to_ir(text, view, Some(uri)) {
                                let formatted = match view {
                                    View::Human => dyh::emit_dyh(&ir),
                                    View::Ai => dya::emit_dya(&ir),
                                };
                                let line_count = text.lines().count() as f64 + 1.0;
                                edits.push(JsonValue::Object(vec![
                                    (
                                        "range".to_string(),
                                        JsonValue::Object(vec![
                                            (
                                                "start".to_string(),
                                                JsonValue::Object(vec![
                                                    ("line".to_string(), JsonValue::Num(0.0)),
                                                    ("character".to_string(), JsonValue::Num(0.0)),
                                                ]),
                                            ),
                                            (
                                                "end".to_string(),
                                                JsonValue::Object(vec![
                                                    ("line".to_string(), JsonValue::Num(line_count)),
                                                    ("character".to_string(), JsonValue::Num(0.0)),
                                                ]),
                                            ),
                                        ]),
                                    ),
                                    ("newText".to_string(), JsonValue::Str(formatted)),
                                ]));
                            }
                        }
                    }
                    send_response(&mut writer, id, JsonValue::Array(edits))?;
                }
            }
            "textDocument/hover" => {
                if let Some(id) = id {
                    let mut result = JsonValue::Null;
                    if let Some(p) = params {
                        let uri = p
                            .get("textDocument")
                            .and_then(|td| td.get("uri"))
                            .and_then(|v| v.as_str());
                        let line = p
                            .get("position")
                            .and_then(|pos| pos.get("line"))
                            .and_then(|v| v.as_u64());
                        let ch = p
                            .get("position")
                            .and_then(|pos| pos.get("character"))
                            .and_then(|v| v.as_u64());
                        if let (Some(uri), Some(line), Some(ch)) = (uri, line, ch) {
                            if let (Some(text), Some(view)) = (docs.get(uri), view_from_uri(uri)) {
                                if let Some(ident) =
                                    ident_at_position(text, line as usize, ch as usize)
                                {
                                    if let Ok(ir) = compile_source_to_ir(text, view, Some(uri)) {
                                        if let Some(sig) = find_hover_info(&ir, &ident) {
                                            result = JsonValue::Object(vec![(
                                                "contents".to_string(),
                                                JsonValue::Object(vec![
                                                    (
                                                        "kind".to_string(),
                                                        JsonValue::Str("markdown".to_string()),
                                                    ),
                                                    (
                                                        "value".to_string(),
                                                        JsonValue::Str(format!(
                                                            "```dyro\n{}\n```",
                                                            sig
                                                        )),
                                                    ),
                                                ]),
                                            )]);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    send_response(&mut writer, id, result)?;
                }
            }
            "dyro/projectView" => {
                if let Some(id) = id {
                    let uri = params
                        .and_then(|p| p.get("uri"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let text_owned = params
                        .and_then(|p| p.get("text"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| docs.get(uri).cloned())
                        .unwrap_or_default();
                    let result = match view_from_uri(uri) {
                        Some(view) => {
                            let target_view = match view {
                                View::Human => "dya",
                                View::Ai => "dyh",
                            };
                            match compile_source_to_ir(&text_owned, view, Some(uri)) {
                                Ok(ir) => {
                                    let projected = match view {
                                        View::Human => dya::emit_dya(&ir),
                                        View::Ai => dyh::emit_dyh(&ir),
                                    };
                                    JsonValue::Object(vec![
                                        ("ok".to_string(), JsonValue::Bool(true)),
                                        (
                                            "targetView".to_string(),
                                            JsonValue::Str(target_view.to_string()),
                                        ),
                                        ("projected".to_string(), JsonValue::Str(projected)),
                                        ("diagnostics".to_string(), JsonValue::Array(vec![])),
                                    ])
                                }
                                Err(diags) => JsonValue::Object(vec![
                                    ("ok".to_string(), JsonValue::Bool(false)),
                                    (
                                        "targetView".to_string(),
                                        JsonValue::Str(target_view.to_string()),
                                    ),
                                    ("projected".to_string(), JsonValue::Null),
                                    (
                                        "diagnostics".to_string(),
                                        JsonValue::Array(diags.iter().map(diag_to_lsp).collect()),
                                    ),
                                ]),
                            }
                        }
                        None => JsonValue::Object(vec![
                            ("ok".to_string(), JsonValue::Bool(false)),
                            ("targetView".to_string(), JsonValue::Null),
                            ("projected".to_string(), JsonValue::Null),
                            ("diagnostics".to_string(), JsonValue::Array(vec![])),
                        ]),
                    };
                    send_response(&mut writer, id, result)?;
                }
            }
            _ => {
                if let Some(id) = id {
                    send_response(&mut writer, id, JsonValue::Null)?;
                }
            }
        }
    }

    Ok(())
}
