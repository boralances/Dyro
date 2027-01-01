mod shader;
pub mod html;
pub mod cargo;
pub mod rust;
pub mod server;
pub mod ssr;
pub mod utility_css;
pub mod wasm;
pub mod unreal;

pub use cargo::{build_with_cargo, generate_cargo_project};
pub use rust::{compile_to_native, emit_rust, emit_rust_program, emit_rust_test_harness};
pub use wasm::{build_wasm, emit_wasm_rust, generate_wasm_cargo_project};

pub const DYRO_JSON_RUNTIME: &str = r#"
mod __dyro_json {
    fn skip_ws(b: &[u8], i: &mut usize) {
        while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\r' | b'\n') {
            *i += 1;
        }
    }
    fn parse_str(b: &[u8], i: &mut usize) -> Option<String> {
        skip_ws(b, i);
        if *i >= b.len() || b[*i] != b'"' { return None; }
        *i += 1;
        let mut out = String::new();
        while *i < b.len() {
            let c = b[*i];
            *i += 1;
            if c == b'"' { return Some(out); }
            if c == b'\\' && *i < b.len() {
                let esc = b[*i];
                *i += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    other => out.push(other as char),
                }
            } else {
                out.push(c as char);
            }
        }
        None
    }
    fn skip_val(b: &[u8], i: &mut usize) -> Option<(usize, usize)> {
        skip_ws(b, i);
        if *i >= b.len() { return None; }
        let start = *i;
        match b[*i] {
            b'"' => { parse_str(b, i)?; Some((start, *i)) }
            b'{' => {
                *i += 1;
                skip_ws(b, i);
                if *i < b.len() && b[*i] == b'}' { *i += 1; return Some((start, *i)); }
                loop {
                    parse_str(b, i)?;
                    skip_ws(b, i);
                    if *i >= b.len() || b[*i] != b':' { return None; }
                    *i += 1;
                    skip_val(b, i)?;
                    skip_ws(b, i);
                    if *i < b.len() && b[*i] == b',' { *i += 1; continue; }
                    if *i < b.len() && b[*i] == b'}' { *i += 1; return Some((start, *i)); }
                    return None;
                }
            }
            b'[' => {
                *i += 1;
                skip_ws(b, i);
                if *i < b.len() && b[*i] == b']' { *i += 1; return Some((start, *i)); }
                loop {
                    skip_val(b, i)?;
                    skip_ws(b, i);
                    if *i < b.len() && b[*i] == b',' { *i += 1; continue; }
                    if *i < b.len() && b[*i] == b']' { *i += 1; return Some((start, *i)); }
                    return None;
                }
            }
            _ => {
                while *i < b.len() && !matches!(b[*i], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                    *i += 1;
                }
                Some((start, *i))
            }
        }
    }
    fn lookup<'a>(json: &'a str, path: &str) -> Option<&'a str> {
        let mut cur = json.trim();
        if path.is_empty() { return Some(cur); }
        for seg in path.split('.') {
            let b = cur.as_bytes();
            let mut i = 0;
            skip_ws(b, &mut i);
            if i >= b.len() { return None; }
            if b[i] == b'{' {
                i += 1;
                let mut found = None;
                loop {
                    skip_ws(b, &mut i);
                    if i < b.len() && b[i] == b'}' { break; }
                    let k = parse_str(b, &mut i)?;
                    skip_ws(b, &mut i);
                    if i >= b.len() || b[i] != b':' { return None; }
                    i += 1;
                    let (vs, ve) = skip_val(b, &mut i)?;
                    if k == seg { found = Some(&cur[vs..ve]); break; }
                    skip_ws(b, &mut i);
                    if i < b.len() && b[i] == b',' { i += 1; continue; }
                    break;
                }
                cur = found?;
            } else if b[i] == b'[' {
                let target_idx: usize = seg.parse().ok()?;
                i += 1;
                let mut idx = 0usize;
                let mut found = None;
                loop {
                    skip_ws(b, &mut i);
                    if i < b.len() && b[i] == b']' { break; }
                    let (vs, ve) = skip_val(b, &mut i)?;
                    if idx == target_idx { found = Some(&cur[vs..ve]); break; }
                    idx += 1;
                    skip_ws(b, &mut i);
                    if i < b.len() && b[i] == b',' { i += 1; continue; }
                    break;
                }
                cur = found?;
            } else {
                return None;
            }
        }
        Some(cur)
    }
    pub fn get_str(json: &str, path: &str) -> Option<String> {
        let raw = lookup(json, path)?;
        let mut i = 0;
        parse_str(raw.as_bytes(), &mut i)
    }
    pub fn get_int(json: &str, path: &str) -> Option<i64> {
        lookup(json, path)?.trim().parse::<i64>().ok()
    }
    pub fn get_float(json: &str, path: &str) -> Option<f64> {
        lookup(json, path)?.trim().parse::<f64>().ok()
    }
    pub fn get_bool(json: &str, path: &str) -> Option<bool> {
        match lookup(json, path)?.trim() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }
    pub fn array_len(json: &str, path: &str) -> i64 {
        let Some(raw) = lookup(json, path) else { return 0; };
        let b = raw.as_bytes();
        let mut i = 0;
        skip_ws(b, &mut i);
        if i >= b.len() || b[i] != b'[' { return 0; }
        i += 1;
        let mut count = 0i64;
        loop {
            skip_ws(b, &mut i);
            if i < b.len() && b[i] == b']' { break; }
            if skip_val(b, &mut i).is_none() { break; }
            count += 1;
            skip_ws(b, &mut i);
            if i < b.len() && b[i] == b',' { i += 1; continue; }
            break;
        }
        count
    }
}
"#;
