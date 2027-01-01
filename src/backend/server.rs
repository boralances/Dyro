//! Embedded zero-dependency native runtimes for `std::auth`, `std::db`, and `std::http`.

pub const DYRO_AUTH_RUNTIME: &str = r#"
mod __dyro_auth {
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
        0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
        0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
        0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
        0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2,
    ];
    fn sha256(data: &[u8]) -> [u8; 32] {
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
            0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
        ];
        let mut msg = data.to_vec();
        let bit_len = (data.len() as u64) * 8;
        msg.push(0x80);
        while (msg.len() % 64) != 56 { msg.push(0); }
        msg.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in msg.chunks_exact(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([chunk[4*i], chunk[4*i+1], chunk[4*i+2], chunk[4*i+3]]);
            }
            for i in 16..64 {
                let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
                let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
                w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
            }
            let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
                (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g; g = f; f = e; e = d.wrapping_add(t1);
                d = c; c = b; b = a; a = t1.wrapping_add(t2);
            }
            h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
        }
        let mut out = [0u8; 32];
        for (i, v) in h.iter().enumerate() {
            out[4*i..4*i+4].copy_from_slice(&v.to_be_bytes());
        }
        out
    }
    fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
        let mut k = [0u8; 64];
        if key.len() > 64 {
            k[..32].copy_from_slice(&sha256(key));
        } else {
            k[..key.len()].copy_from_slice(key);
        }
        let mut ipad = [0x36u8; 64];
        let mut opad = [0x5cu8; 64];
        for i in 0..64 { ipad[i] ^= k[i]; opad[i] ^= k[i]; }
        let mut inner = Vec::with_capacity(64 + data.len());
        inner.extend_from_slice(&ipad);
        inner.extend_from_slice(data);
        let ih = sha256(&inner);
        let mut outer = Vec::with_capacity(96);
        outer.extend_from_slice(&opad);
        outer.extend_from_slice(&ih);
        sha256(&outer)
    }
    fn hex(bytes: &[u8]) -> String {
        const H: &[u8] = b"0123456789abcdef";
        let mut s = String::with_capacity(bytes.len() * 2);
        for &b in bytes { s.push(H[(b >> 4) as usize] as char); s.push(H[(b & 15) as usize] as char); }
        s
    }
    fn ct_eq(a: &str, b: &str) -> bool {
        let (ab, bb) = (a.as_bytes(), b.as_bytes());
        if ab.len() != bb.len() { return false; }
        let mut diff = 0u8;
        for i in 0..ab.len() { diff |= ab[i] ^ bb[i]; }
        diff == 0
    }
    fn b64url_encode(data: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for c in data.chunks(3) {
            let n = ((c[0] as u32) << 16)
                | (if c.len() > 1 { (c[1] as u32) << 8 } else { 0 })
                | (if c.len() > 2 { c[2] as u32 } else { 0 });
            out.push(T[((n >> 18) & 63) as usize] as char);
            out.push(T[((n >> 12) & 63) as usize] as char);
            if c.len() > 1 { out.push(T[((n >> 6) & 63) as usize] as char); }
            if c.len() > 2 { out.push(T[(n & 63) as usize] as char); }
        }
        out
    }
    fn b64url_decode(s: &str) -> Option<Vec<u8>> {
        let val = |c: u8| -> Option<u32> {
            match c {
                b'A'..=b'Z' => Some((c - b'A') as u32),
                b'a'..=b'z' => Some((c - b'a' + 26) as u32),
                b'0'..=b'9' => Some((c - b'0' + 52) as u32),
                b'-' => Some(62),
                b'_' => Some(63),
                _ => None,
            }
        };
        let b = s.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            let v0 = val(b[i])?;
            let v1 = if i + 1 < b.len() { val(b[i + 1])? } else { return None };
            out.push(((v0 << 2) | (v1 >> 4)) as u8);
            if i + 2 < b.len() {
                let v2 = val(b[i + 2])?;
                out.push((((v1 & 15) << 4) | (v2 >> 2)) as u8);
                if i + 3 < b.len() {
                    let v3 = val(b[i + 3])?;
                    out.push((((v2 & 3) << 6) | v3) as u8);
                }
            }
            i += 4;
        }
        Some(out)
    }
    pub fn hash_password(password: &str, salt: &str) -> String {
        let mut acc = hmac_sha256(salt.as_bytes(), password.as_bytes());
        for _ in 0..1000 {
            acc = hmac_sha256(&acc, salt.as_bytes());
        }
        hex(&acc)
    }
    pub fn verify_password(password: &str, salt: &str, expected: &str) -> bool {
        ct_eq(&hash_password(password, salt), expected)
    }
    pub fn sign_token(payload: &str, secret: &str) -> String {
        let enc = b64url_encode(payload.as_bytes());
        let sig = hex(&hmac_sha256(secret.as_bytes(), enc.as_bytes()));
        format!("{}.{}", enc, sig)
    }
    pub fn verify_token(token: &str, secret: &str) -> Option<String> {
        let (enc, sig) = token.split_once('.')?;
        let expected = hex(&hmac_sha256(secret.as_bytes(), enc.as_bytes()));
        if !ct_eq(sig, &expected) { return None; }
        let bytes = b64url_decode(enc)?;
        String::from_utf8(bytes).ok()
    }
}
"#;

pub const DYRO_DB_RUNTIME: &str = r#"
mod __dyro_db {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};

    struct Store {
        path: PathBuf,
        data: BTreeMap<String, String>,
    }
    static DB: OnceLock<Mutex<Option<Store>>> = OnceLock::new();

    fn escape(s: &str) -> String {
        s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
    }
    fn unescape(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('\\') => out.push('\\'),
                    Some(other) => out.push(other),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        out
    }
    fn flush(store: &Store) -> Result<(), String> {
        let mut buf = String::new();
        for (k, v) in &store.data {
            buf.push_str(&escape(k));
            buf.push('\t');
            buf.push_str(&escape(v));
            buf.push('\n');
        }
        let tmp = store.path.with_extension("dyrodb.tmp");
        fs::write(&tmp, buf).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &store.path).map_err(|e| e.to_string())
    }
    pub fn open(path: &str) -> Result<(), String> {
        let p = PathBuf::from(path);
        let mut data = BTreeMap::new();
        if p.exists() {
            let text = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('\t') {
                    data.insert(unescape(k), unescape(v));
                }
            }
        }
        let cell = DB.get_or_init(|| Mutex::new(None));
        let mut guard = cell.lock().map_err(|e| e.to_string())?;
        *guard = Some(Store { path: p, data });
        Ok(())
    }
    pub fn get(key: &str) -> Option<String> {
        let cell = DB.get()?;
        let guard = cell.lock().ok()?;
        guard.as_ref()?.data.get(key).cloned()
    }
    pub fn set(key: &str, val: &str) -> Result<(), String> {
        let cell = DB.get().ok_or_else(|| "database not opened (call std::db::open)".to_string())?;
        let mut guard = cell.lock().map_err(|e| e.to_string())?;
        let store = guard.as_mut().ok_or_else(|| "database not opened".to_string())?;
        store.data.insert(key.to_string(), val.to_string());
        flush(store)
    }
    pub fn delete(key: &str) -> bool {
        let Some(cell) = DB.get() else { return false; };
        let Ok(mut guard) = cell.lock() else { return false; };
        let Some(store) = guard.as_mut() else { return false; };
        let removed = store.data.remove(key).is_some();
        if removed { let _ = flush(store); }
        removed
    }
    pub fn keys(prefix: &str) -> Vec<String> {
        let Some(cell) = DB.get() else { return Vec::new(); };
        let Ok(guard) = cell.lock() else { return Vec::new(); };
        let Some(store) = guard.as_ref() else { return Vec::new(); };
        store.data.keys().filter(|k| k.starts_with(prefix)).cloned().collect()
    }
}
"#;

pub const DYRO_HTTP_RUNTIME: &str = r#"
mod __dyro_http {
    use std::collections::{HashMap, VecDeque};
    use std::fs;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::Path;
    use std::sync::{Arc, Condvar, Mutex, OnceLock};
    use std::thread;

    static SSE_BUS: OnceLock<Mutex<HashMap<String, Vec<TcpStream>>>> = OnceLock::new();

    pub fn json_ok(body: &str) -> String {
        format!("200|application/json; charset=utf-8|{}", body)
    }
    pub fn json_err(status: i64, msg: &str) -> String {
        format!("{}|application/json; charset=utf-8|{{\"error\":{:?}}}", status, msg)
    }
    pub fn html_ok(body: &str) -> String {
        format!("200|text/html; charset=utf-8|{}", body)
    }
    pub fn text_ok(body: &str) -> String {
        format!("200|text/plain; charset=utf-8|{}", body)
    }
    fn url_decode(s: &str) -> String {
        let mut out = Vec::with_capacity(s.len());
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'+' {
                out.push(b' ');
                i += 1;
            } else if b[i] == b'%' && i + 2 < b.len() {
                if let Ok(hex) = std::str::from_utf8(&b[i+1..i+3]) {
                    if let Ok(v) = u8::from_str_radix(hex, 16) {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                }
                out.push(b[i]);
                i += 1;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    pub fn query_param(path: &str, key: &str) -> String {
        let Some((_, qs)) = path.split_once('?') else { return String::new(); };
        for pair in qs.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            if k == key { return url_decode(v); }
        }
        String::new()
    }
    pub fn sse_push(channel: &str, data: &str) {
        let bus = SSE_BUS.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(mut map) = bus.lock() {
            if let Some(subs) = map.get_mut(channel) {
                let frame = format!("data: {}\n\n", data.replace('\n', " "));
                subs.retain_mut(|s| s.write_all(frame.as_bytes()).is_ok() && s.flush().is_ok());
            }
        }
    }
    fn mime(path: &Path) -> &'static str {
        match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
            "html" | "htm" => "text/html; charset=utf-8",
            "js" | "mjs" => "application/javascript; charset=utf-8",
            "wasm" => "application/wasm",
            "css" => "text/css; charset=utf-8",
            "json" => "application/json; charset=utf-8",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            _ => "application/octet-stream",
        }
    }
    fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, String, String)> {
        let mut raw = Vec::with_capacity(4096);
        let mut tmp = [0u8; 4096];
        let mut head_end = None;
        while head_end.is_none() {
            let n = stream.read(&mut tmp).ok()?;
            if n == 0 { break; }
            raw.extend_from_slice(&tmp[..n]);
            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                head_end = Some(pos + 4);
            }
            if raw.len() > 65536 { break; }
        }
        let he = head_end?;
        let head = String::from_utf8_lossy(&raw[..he - 4]).into_owned();
        let mut content_len = 0usize;
        let mut auth = String::new();
        let mut lines = head.lines();
        let first = lines.next().unwrap_or("GET / HTTP/1.1");
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or("GET").to_string();
        let path = parts.next().unwrap_or("/").to_string();
        for l in lines {
            if let Some((k, v)) = l.split_once(':') {
                if k.eq_ignore_ascii_case("content-length") {
                    content_len = v.trim().parse::<usize>().unwrap_or(0);
                } else if k.eq_ignore_ascii_case("authorization") {
                    auth = v.trim().to_string();
                }
            }
        }
        while raw.len() < he + content_len && raw.len() < he + 4_194_304 {
            let n = stream.read(&mut tmp).ok()?;
            if n == 0 { break; }
            raw.extend_from_slice(&tmp[..n]);
        }
        let body = String::from_utf8_lossy(&raw[he..raw.len().min(he + content_len)]).into_owned();
        Some((method, path, body, auth))
    }
    pub fn serve<F>(port: i64, static_dir: &str, handler: F) -> Result<(), String>
    where
        F: Fn(String, String, String, String) -> String + Send + Sync + 'static,
    {
        let addr = format!("127.0.0.1:{}", port);
        let listener = TcpListener::bind(&addr).map_err(|e| format!("bind {}: {}", addr, e))?;
        println!("Dyro server listening on http://{}", addr);
        let handler = Arc::new(handler);
        let static_root = Arc::new(static_dir.to_string());
        let queue = Arc::new((Mutex::new(VecDeque::<TcpStream>::new()), Condvar::new()));
        for _ in 0..8 {
            let q = Arc::clone(&queue);
            let h = Arc::clone(&handler);
            let sdir = Arc::clone(&static_root);
            thread::spawn(move || loop {
                let mut stream = {
                    let (lock, cvar) = &*q;
                    let mut guard = lock.lock().unwrap();
                    while guard.is_empty() {
                        guard = cvar.wait(guard).unwrap();
                    }
                    guard.pop_front().unwrap()
                };
                let Some((method, path, body, auth)) = read_http_request(&mut stream) else { continue; };
                if method == "OPTIONS" {
                    let hdr = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nConnection: close\r\n\r\n";
                    let _ = stream.write_all(hdr.as_bytes());
                    continue;
                }
                let clean_path = path.split('?').next().unwrap_or(&path);
                if method == "GET" && clean_path.starts_with("/events/") {
                    let ch = clean_path.trim_start_matches("/events/").to_string();
                    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nAccess-Control-Allow-Origin: *\r\nConnection: keep-alive\r\n\r\n: connected\n\n";
                    if stream.write_all(hdr.as_bytes()).is_ok() && stream.flush().is_ok() {
                        let bus = SSE_BUS.get_or_init(|| Mutex::new(HashMap::new()));
                        if let Ok(mut map) = bus.lock() {
                            map.entry(ch).or_default().push(stream);
                        }
                    }
                    continue;
                }
                if !sdir.is_empty() && method == "GET" && !clean_path.starts_with("/api/") {
                    let rel = if clean_path == "/" { "index.html" } else { clean_path.trim_start_matches('/') };
                    if !rel.contains("..") {
                        let full = Path::new(sdir.as_str()).join(rel);
                        if full.is_file() {
                            if let Ok(bytes) = fs::read(&full) {
                                let hdr = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
                                    mime(&full),
                                    bytes.len()
                                );
                                let _ = stream.write_all(hdr.as_bytes());
                                let _ = stream.write_all(&bytes);
                                continue;
                            }
                        }
                    }
                }
                let resp = h(method, path, body, auth);
                let mut sp = resp.splitn(3, '|');
                let status = sp.next().unwrap_or("200");
                let ctype = sp.next().unwrap_or("text/plain; charset=utf-8");
                let rbody = sp.next().unwrap_or("");
                let hdr = format!(
                    "HTTP/1.1 {} OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
                    status, ctype, rbody.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(rbody.as_bytes());
            });
        }
        for stream in listener.incoming() {
            if let Ok(s) = stream {
                let (lock, cvar) = &*queue;
                lock.lock().unwrap().push_back(s);
                cvar.notify_one();
            }
        }
        Ok(())
    }
}
"#;

pub const DYRO_SQL_RUNTIME: &str = r#"
mod __dyro_sql {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};

    #[derive(Clone)]
    struct Table {
        cols: Vec<String>,
        rows: Vec<BTreeMap<String, String>>,
    }
    struct Engine {
        path: PathBuf,
        migrations: BTreeSet<i64>,
        tables: BTreeMap<String, Table>,
        tx_snapshot: Option<(BTreeSet<i64>, BTreeMap<String, Table>)>,
    }
    static SQL: OnceLock<Mutex<Option<Engine>>> = OnceLock::new();

    fn esc(s: &str) -> String {
        s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
    }
    fn unesc(s: &str) -> String {
        let mut out = String::new();
        let mut cs = s.chars();
        while let Some(c) = cs.next() {
            if c == '\\' {
                match cs.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('\\') => out.push('\\'),
                    Some(x) => out.push(x),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        out
    }
    fn json_esc(s: &str) -> String {
        let mut o = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => o.push_str("\\\""),
                '\\' => o.push_str("\\\\"),
                '\n' => o.push_str("\\n"),
                '\r' => o.push_str("\\r"),
                '\t' => o.push_str("\\t"),
                other => o.push(other),
            }
        }
        o.push('"');
        o
    }
    fn unquote(s: &str) -> String {
        let t = s.trim();
        if t.len() >= 2 && ((t.starts_with('\'') && t.ends_with('\'')) || (t.starts_with('"') && t.ends_with('"'))) {
            t[1..t.len()-1].to_string()
        } else {
            t.to_string()
        }
    }
    fn split_csv(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut in_q: Option<char> = None;
        for ch in s.chars() {
            if let Some(q) = in_q {
                if ch == q { in_q = None; }
                cur.push(ch);
            } else if ch == '\'' || ch == '"' {
                in_q = Some(ch);
                cur.push(ch);
            } else if ch == ',' {
                out.push(cur.trim().to_string());
                cur.clear();
            } else {
                cur.push(ch);
            }
        }
        if !cur.trim().is_empty() { out.push(cur.trim().to_string()); }
        out
    }
    fn flush(eng: &Engine) -> Result<(), String> {
        if eng.tx_snapshot.is_some() { return Ok(()); }
        let mut buf = String::new();
        for v in &eng.migrations {
            buf.push_str(&format!("M\t{}\n", v));
        }
        for (tname, tbl) in &eng.tables {
            let cols: Vec<String> = tbl.cols.iter().map(|c| esc(c)).collect();
            buf.push_str(&format!("T\t{}\t{}\n", esc(tname), cols.join(",")));
            for r in &tbl.rows {
                let vals: Vec<String> = tbl.cols.iter().map(|c| esc(r.get(c).map(|s| s.as_str()).unwrap_or(""))).collect();
                buf.push_str(&format!("R\t{}\t{}\n", esc(tname), vals.join("\t")));
            }
        }
        let tmp = eng.path.with_extension("dyrosql.tmp");
        fs::write(&tmp, buf).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &eng.path).map_err(|e| e.to_string())
    }
    pub fn open(path: &str) -> Result<(), String> {
        let p = PathBuf::from(path);
        let mut migrations = BTreeSet::new();
        let mut tables: BTreeMap<String, Table> = BTreeMap::new();
        if p.exists() {
            let text = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            for line in text.lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.is_empty() { continue; }
                match parts[0] {
                    "M" if parts.len() >= 2 => {
                        if let Ok(v) = parts[1].parse::<i64>() { migrations.insert(v); }
                    }
                    "T" if parts.len() >= 3 => {
                        let tname = unesc(parts[1]);
                        let cols = if parts[2].is_empty() { Vec::new() } else { parts[2].split(',').map(unesc).collect() };
                        tables.insert(tname, Table { cols, rows: Vec::new() });
                    }
                    "R" if parts.len() >= 2 => {
                        let tname = unesc(parts[1]);
                        if let Some(tbl) = tables.get_mut(&tname) {
                            let mut row = BTreeMap::new();
                            for (i, c) in tbl.cols.iter().enumerate() {
                                let v = parts.get(i + 2).map(|s| unesc(s)).unwrap_or_default();
                                row.insert(c.clone(), v);
                            }
                            tbl.rows.push(row);
                        }
                    }
                    _ => {}
                }
            }
        }
        let cell = SQL.get_or_init(|| Mutex::new(None));
        let mut g = cell.lock().map_err(|e| e.to_string())?;
        *g = Some(Engine { path: p, migrations, tables, tx_snapshot: None });
        Ok(())
    }
    fn like_match(text: &str, pat: &str) -> bool {
        let t: Vec<char> = text.to_lowercase().chars().collect();
        let p: Vec<char> = pat.to_lowercase().chars().collect();
        let (mut ti, mut pi, mut star, mut m) = (0usize, 0usize, None, 0usize);
        while ti < t.len() {
            if pi < p.len() && (p[pi] == '_' || p[pi] == t[ti]) {
                ti += 1; pi += 1;
            } else if pi < p.len() && p[pi] == '%' {
                star = Some(pi); m = ti; pi += 1;
            } else if let Some(sp) = star {
                pi = sp + 1; m += 1; ti = m;
            } else {
                return false;
            }
        }
        while pi < p.len() && p[pi] == '%' { pi += 1; }
        pi == p.len()
    }
    fn eval_atom(r: &BTreeMap<String, String>, atom: &str) -> bool {
        let a = atom.trim();
        let au = a.to_uppercase();
        if let Some(li) = au.find(" LIKE ") {
            let col = a[..li].trim();
            let pat = unquote(&a[li + 6..]);
            return like_match(r.get(col).map(|s| s.as_str()).unwrap_or(""), &pat);
        }
        for op in ["!=", "<=", ">=", "=", "<", ">"] {
            if let Some((lhs, rhs)) = a.split_once(op) {
                let col = lhs.trim();
                let rv = unquote(rhs);
                let lv = r.get(col).map(|s| s.as_str()).unwrap_or("");
                return match (lv.parse::<f64>(), rv.parse::<f64>()) {
                    (Ok(lf), Ok(rf)) => match op {
                        "=" => (lf - rf).abs() < 1e-9,
                        "!=" => (lf - rf).abs() >= 1e-9,
                        "<" => lf < rf,
                        ">" => lf > rf,
                        "<=" => lf <= rf,
                        ">=" => lf >= rf,
                        _ => false,
                    },
                    _ => match op {
                        "=" => lv == rv,
                        "!=" => lv != rv,
                        "<" => lv < rv.as_str(),
                        ">" => lv > rv.as_str(),
                        "<=" => lv <= rv.as_str(),
                        ">=" => lv >= rv.as_str(),
                        _ => false,
                    },
                };
            }
        }
        true
    }
    fn eval_where(r: &BTreeMap<String, String>, cond: &str) -> bool {
        for or_part in cond.split(" OR ").flat_map(|s| s.split(" or ")) {
            if or_part.split(" AND ").flat_map(|s| s.split(" and ")).all(|a| eval_atom(r, a)) {
                return true;
            }
        }
        false
    }
    fn exec_inner(eng: &mut Engine, sql: &str) -> Result<i64, String> {
        let s = sql.trim().trim_end_matches(';').trim();
        let up = s.to_uppercase();
        if up.starts_with("CREATE INDEX") {
            return Ok(0);
        }
        if up.starts_with("CREATE TABLE") {
            let rest = s[12..].trim();
            let rest = if rest.to_uppercase().starts_with("IF NOT EXISTS") { rest[13..].trim() } else { rest };
            let (tname, cols_part) = rest.split_once('(').ok_or("CREATE TABLE: expected (cols)")?;
            let tname = tname.trim().to_string();
            let cols_str = cols_part.trim().trim_end_matches(')');
            let cols: Vec<String> = split_csv(cols_str)
                .into_iter()
                .map(|c| c.split_whitespace().next().unwrap_or("").to_string())
                .filter(|c| !c.is_empty())
                .collect();
            eng.tables.entry(tname).or_insert(Table { cols, rows: Vec::new() });
            flush(eng)?;
            return Ok(0);
        }
        if up.starts_with("ALTER TABLE") {
            let parts: Vec<&str> = s.split_whitespace().collect();
            if parts.len() >= 6 && parts[3].eq_ignore_ascii_case("ADD") && parts[4].eq_ignore_ascii_case("COLUMN") {
                let tname = parts[2];
                let col = parts[5].to_string();
                let tbl = eng.tables.get_mut(tname).ok_or_else(|| format!("unknown table {tname}"))?;
                if !tbl.cols.contains(&col) {
                    tbl.cols.push(col);
                    flush(eng)?;
                }
                return Ok(0);
            }
            return Err("invalid ALTER TABLE syntax".into());
        }
        if up.starts_with("INSERT INTO") {
            let rest = s[11..].trim();
            let (tname, after_t) = rest.split_once('(').ok_or("INSERT: expected (cols)")?;
            let tname = tname.trim();
            let (cols_s, after_c) = after_t.split_once(')').ok_or("INSERT: expected )")?;
            let vals_idx = after_c.to_uppercase().find("VALUES").ok_or("INSERT: expected VALUES")?;
            let vals_s = after_c[vals_idx + 6..].trim().trim_start_matches('(').trim_end_matches(')');
            let cols = split_csv(cols_s);
            let vals = split_csv(vals_s);
            let tbl = eng.tables.get_mut(tname).ok_or_else(|| format!("unknown table {tname}"))?;
            let mut row = BTreeMap::new();
            for (c, v) in cols.into_iter().zip(vals.into_iter()) {
                row.insert(c, unquote(&v));
            }
            tbl.rows.push(row);
            flush(eng)?;
            return Ok(1);
        }
        if up.starts_with("UPDATE ") {
            let rest = s[7..].trim();
            let set_idx = rest.to_uppercase().find(" SET ").ok_or("UPDATE: expected SET")?;
            let tname = rest[..set_idx].trim();
            let after_set = &rest[set_idx + 5..];
            let (set_part, where_part) = if let Some(wi) = after_set.to_uppercase().find(" WHERE ") {
                (&after_set[..wi], Some(after_set[wi + 7..].trim()))
            } else {
                (after_set, None)
            };
            let (sc, sv) = set_part.split_once('=').ok_or("UPDATE: expected col=val")?;
            let (sc, sv) = (sc.trim().to_string(), unquote(sv));
            let pred = where_part.and_then(|w| w.split_once('=').map(|(k, v)| (k.trim().to_string(), unquote(v))));
            let tbl = eng.tables.get_mut(tname).ok_or_else(|| format!("unknown table {tname}"))?;
            let mut n = 0i64;
            for r in &mut tbl.rows {
                let matched = match &pred {
                    Some((k, v)) => r.get(k).map(|x| x == v).unwrap_or(false),
                    None => true,
                };
                if matched { r.insert(sc.clone(), sv.clone()); n += 1; }
            }
            flush(eng)?;
            return Ok(n);
        }
        if up.starts_with("DELETE FROM ") {
            let rest = s[12..].trim();
            let (tname, where_part) = if let Some(wi) = rest.to_uppercase().find(" WHERE ") {
                (rest[..wi].trim(), Some(rest[wi + 7..].trim()))
            } else {
                (rest, None)
            };
            let pred = where_part.and_then(|w| w.split_once('=').map(|(k, v)| (k.trim().to_string(), unquote(v))));
            let tbl = eng.tables.get_mut(tname).ok_or_else(|| format!("unknown table {tname}"))?;
            let before = tbl.rows.len();
            tbl.rows.retain(|r| match &pred {
                Some((k, v)) => r.get(k).map(|x| x != v).unwrap_or(true),
                None => false,
            });
            let removed = (before - tbl.rows.len()) as i64;
            flush(eng)?;
            return Ok(removed);
        }
        Err(format!("unsupported SQL statement: {s}"))
    }
    pub fn migrate(version: i64, sql: &str) -> Result<bool, String> {
        let cell = SQL.get().ok_or("SQL database not opened")?;
        let mut g = cell.lock().map_err(|e| e.to_string())?;
        let eng = g.as_mut().ok_or("SQL database not opened")?;
        if eng.migrations.contains(&version) { return Ok(false); }
        exec_inner(eng, sql)?;
        eng.migrations.insert(version);
        flush(eng)?;
        Ok(true)
    }
    pub fn exec(sql: &str) -> Result<i64, String> {
        let cell = SQL.get().ok_or("SQL database not opened")?;
        let mut g = cell.lock().map_err(|e| e.to_string())?;
        let eng = g.as_mut().ok_or("SQL database not opened")?;
        exec_inner(eng, sql)
    }
    fn bind_params(sql: &str, params: &[String]) -> Result<String, String> {
        let mut out = String::with_capacity(sql.len() + 32);
        let mut in_q: Option<char> = None;
        let mut p_idx = 0usize;
        for ch in sql.chars() {
            if let Some(q) = in_q {
                if ch == q { in_q = None; }
                out.push(ch);
            } else if ch == '\'' || ch == '"' {
                in_q = Some(ch);
                out.push(ch);
            } else if ch == '?' {
                let val = params.get(p_idx).ok_or_else(|| format!("missing SQL parameter at index {p_idx}"))?;
                p_idx += 1;
                out.push('\'');
                out.push_str(&val.replace('\'', "''"));
                out.push('\'');
            } else {
                out.push(ch);
            }
        }
        Ok(out)
    }
    pub fn begin() -> Result<(), String> {
        let cell = SQL.get().ok_or("SQL database not opened")?;
        let mut g = cell.lock().map_err(|e| e.to_string())?;
        let eng = g.as_mut().ok_or("SQL database not opened")?;
        if eng.tx_snapshot.is_some() { return Err("transaction already active".into()); }
        eng.tx_snapshot = Some((eng.migrations.clone(), eng.tables.clone()));
        Ok(())
    }
    pub fn commit() -> Result<(), String> {
        let cell = SQL.get().ok_or("SQL database not opened")?;
        let mut g = cell.lock().map_err(|e| e.to_string())?;
        let eng = g.as_mut().ok_or("SQL database not opened")?;
        if eng.tx_snapshot.is_none() { return Err("no active transaction".into()); }
        eng.tx_snapshot = None;
        flush(eng)
    }
    pub fn rollback() -> Result<(), String> {
        let cell = SQL.get().ok_or("SQL database not opened")?;
        let mut g = cell.lock().map_err(|e| e.to_string())?;
        let eng = g.as_mut().ok_or("SQL database not opened")?;
        let (m, t) = eng.tx_snapshot.take().ok_or("no active transaction")?;
        eng.migrations = m;
        eng.tables = t;
        Ok(())
    }
    pub fn exec_params(sql: &str, params: &Vec<String>) -> Result<i64, String> {
        let bound = bind_params(sql, params)?;
        exec(&bound)
    }
    pub fn query_params(sql: &str, params: &Vec<String>) -> Result<String, String> {
        let bound = bind_params(sql, params)?;
        query_json(&bound)
    }
    pub fn query_json(sql: &str) -> Result<String, String> {
        let cell = SQL.get().ok_or("SQL database not opened")?;
        let g = cell.lock().map_err(|e| e.to_string())?;
        let eng = g.as_ref().ok_or("SQL database not opened")?;
        let s = sql.trim().trim_end_matches(';').trim();
        let up = s.to_uppercase();
        if !up.starts_with("SELECT ") { return Err("query_json requires SELECT".into()); }
        let from_idx = up.find(" FROM ").ok_or("SELECT: expected FROM")?;
        let cols_part = s[7..from_idx].trim();
        let mut rest = s[from_idx + 6..].trim();
        let mut limit: Option<usize> = None;
        if let Some(li) = rest.to_uppercase().find(" LIMIT ") {
            limit = rest[li + 7..].trim().parse::<usize>().ok();
            rest = rest[..li].trim();
        }
        let mut order: Option<(String, bool)> = None;
        if let Some(oi) = rest.to_uppercase().find(" ORDER BY ") {
            let ob = rest[oi + 10..].trim();
            let mut op = ob.split_whitespace();
            let ocol = op.next().unwrap_or("").to_string();
            let desc = op.next().map(|d| d.eq_ignore_ascii_case("DESC")).unwrap_or(false);
            order = Some((ocol, desc));
            rest = rest[..oi].trim();
        }
        let mut group_by: Option<String> = None;
        if let Some(gi) = rest.to_uppercase().find(" GROUP BY ") {
            group_by = Some(rest[gi + 10..].trim().to_string());
            rest = rest[..gi].trim();
        }
        let (from_part, where_clause) = if let Some(wi) = rest.to_uppercase().find(" WHERE ") {
            (rest[..wi].trim(), Some(rest[wi + 7..].trim().to_string()))
        } else {
            (rest, None)
        };

        // Parse optional INNER JOIN / LEFT JOIN
        let from_up = from_part.to_uppercase();
        let (mut rows, default_cols): (Vec<BTreeMap<String, String>>, Vec<String>) = if let Some(ji) = from_up.find(" JOIN ") {
            let is_left = from_up[..ji].trim().ends_with("LEFT");
            let left_tbl_name = from_part[..ji].trim()
                .trim_end_matches("INNER").trim_end_matches("inner")
                .trim_end_matches("LEFT").trim_end_matches("left").trim();
            let after_join = from_part[ji + 6..].trim();
            let on_idx = after_join.to_uppercase().find(" ON ").ok_or("JOIN: expected ON")?;
            let right_tbl_name = after_join[..on_idx].trim();
            let on_expr = after_join[on_idx + 4..].trim();
            let (lk_raw, rk_raw) = on_expr.split_once('=').ok_or("JOIN ON: expected a = b")?;
            let lk = lk_raw.trim().split('.').last().unwrap_or("").to_string();
            let rk = rk_raw.trim().split('.').last().unwrap_or("").to_string();
            let lt = eng.tables.get(left_tbl_name).ok_or_else(|| format!("unknown table {left_tbl_name}"))?;
            let rt = eng.tables.get(right_tbl_name).ok_or_else(|| format!("unknown table {right_tbl_name}"))?;
            let mut joined = Vec::new();
            for lr in &lt.rows {
                let lv = lr.get(&lk).map(|x| x.as_str()).unwrap_or("");
                let mut matched_any = false;
                for rr in &rt.rows {
                    let rv = rr.get(&rk).map(|x| x.as_str()).unwrap_or("");
                    if lv == rv {
                        matched_any = true;
                        let mut m = BTreeMap::new();
                        for (k, v) in lr { m.insert(k.clone(), v.clone()); m.insert(format!("{left_tbl_name}.{k}"), v.clone()); }
                        for (k, v) in rr { m.entry(k.clone()).or_insert_with(|| v.clone()); m.insert(format!("{right_tbl_name}.{k}"), v.clone()); }
                        joined.push(m);
                    }
                }
                if is_left && !matched_any {
                    let mut m = BTreeMap::new();
                    for (k, v) in lr { m.insert(k.clone(), v.clone()); m.insert(format!("{left_tbl_name}.{k}"), v.clone()); }
                    for k in &rt.cols { m.entry(k.clone()).or_insert_with(String::new); m.insert(format!("{right_tbl_name}.{k}"), String::new()); }
                    joined.push(m);
                }
            }
            let mut dcols = lt.cols.clone();
            for c in &rt.cols { if !dcols.contains(c) { dcols.push(c.clone()); } }
            (joined, dcols)
        } else {
            let tbl = eng.tables.get(from_part).ok_or_else(|| format!("unknown table {from_part}"))?;
            (tbl.rows.clone(), tbl.cols.clone())
        };

        if let Some(wc) = &where_clause {
            rows.retain(|r| eval_where(r, wc));
        }

        let sel_items = if cols_part == "*" { default_cols.clone() } else { split_csv(cols_part) };
        let has_agg = sel_items.iter().any(|c| {
            let cu = c.to_uppercase();
            cu.starts_with("COUNT(") || cu.starts_with("SUM(") || cu.starts_with("AVG(") || cu.starts_with("MIN(") || cu.starts_with("MAX(")
        });

        let mut final_rows: Vec<BTreeMap<String, String>> = if group_by.is_some() || has_agg {
            let mut groups: BTreeMap<String, Vec<&BTreeMap<String, String>>> = BTreeMap::new();
            for r in &rows {
                let gkey = match &group_by {
                    Some(gc) => r.get(gc).cloned().unwrap_or_default(),
                    None => String::from("__all__"),
                };
                groups.entry(gkey).or_default().push(r);
            }
            let mut out_rows = Vec::new();
            for (_gk, grp) in groups {
                let mut m = BTreeMap::new();
                for item in &sel_items {
                    let (expr_part, alias) = if let Some(ai) = item.to_uppercase().find(" AS ") {
                        (item[..ai].trim(), item[ai + 4..].trim().to_string())
                    } else {
                        (item.as_str(), item.clone())
                    };
                    let eu = expr_part.to_uppercase();
                    if eu.starts_with("COUNT(") && eu.ends_with(')') {
                        m.insert(alias, grp.len().to_string());
                    } else if (eu.starts_with("SUM(") || eu.starts_with("AVG(") || eu.starts_with("MIN(") || eu.starts_with("MAX(")) && eu.ends_with(')') {
                        let col = expr_part[4..expr_part.len()-1].trim();
                        let nums: Vec<f64> = grp.iter().filter_map(|r| r.get(col).and_then(|v| v.parse::<f64>().ok())).collect();
                        let val = if nums.is_empty() {
                            0.0
                        } else if eu.starts_with("SUM(") {
                            nums.iter().sum()
                        } else if eu.starts_with("AVG(") {
                            nums.iter().sum::<f64>() / (nums.len() as f64)
                        } else if eu.starts_with("MIN(") {
                            nums.iter().copied().fold(f64::INFINITY, f64::min)
                        } else {
                            nums.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                        };
                        let s_val = if (val - val.round()).abs() < 1e-9 { format!("{}", val as i64) } else { format!("{:.2}", val) };
                        m.insert(alias, s_val);
                    } else {
                        let v = grp.first().and_then(|r| r.get(expr_part)).cloned().unwrap_or_default();
                        m.insert(alias, v);
                    }
                }
                out_rows.push(m);
            }
            out_rows
        } else {
            rows.into_iter().map(|r| {
                let mut m = BTreeMap::new();
                for item in &sel_items {
                    let (expr_part, alias) = if let Some(ai) = item.to_uppercase().find(" AS ") {
                        (item[..ai].trim(), item[ai + 4..].trim().to_string())
                    } else {
                        (item.as_str(), item.clone())
                    };
                    m.insert(alias, r.get(expr_part).cloned().unwrap_or_default());
                }
                m
            }).collect()
        };

        if let Some((ocol, desc)) = order {
            final_rows.sort_by(|a, b| {
                let va = a.get(&ocol).map(|s| s.as_str()).unwrap_or("");
                let vb = b.get(&ocol).map(|s| s.as_str()).unwrap_or("");
                let ord = va.cmp(vb);
                if desc { ord.reverse() } else { ord }
            });
        }
        if let Some(lim) = limit { final_rows.truncate(lim); }
        let mut out = String::from("[");
        for (ri, r) in final_rows.iter().enumerate() {
            if ri > 0 { out.push(','); }
            out.push('{');
            for (ci, (k, v)) in r.iter().enumerate() {
                if ci > 0 { out.push(','); }
                out.push_str(&json_esc(k));
                out.push(':');
                out.push_str(&json_esc(v));
            }
            out.push('}');
        }
        out.push(']');
        Ok(out)
    }
    pub fn count(table: &str) -> i64 {
        let Some(cell) = SQL.get() else { return 0; };
        let Ok(g) = cell.lock() else { return 0; };
        g.as_ref().and_then(|e| e.tables.get(table)).map(|t| t.rows.len() as i64).unwrap_or(0)
    }
}
"#;
