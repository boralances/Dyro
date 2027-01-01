//! Package the existing browser backend into one offline HTML document.
use crate::backend::cargo::sanitize_crate_name;
use crate::loader::Program;
use std::{fs, path::Path};

fn encode(data: &[u8]) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let mut buf = [0; 4];
        buf[1..=chunk.len()].copy_from_slice(chunk);
        let n = u32::from_be_bytes(buf);
        for i in 0..4 {
            out.push(if i > chunk.len() {
                '='
            } else {
                ABC[((n >> (18 - 6 * i)) & 63) as usize] as char
            });
        }
    }
    out
}

fn pack(dir: &Path, name: &str) -> Result<String, String> {
    let read = |file: &str| fs::read_to_string(dir.join(file)).map_err(|e| format!("{file}: {e}"));
    let page = read("index.html")?;
    let (head, _) = page
        .rsplit_once("<script type=\"module\">")
        .ok_or("missing web entry script")?;
    // Escape '<' even inside JS strings so an embedded closing tag cannot end the script.
    let js = |file: &str| {
        read(file).map(|s| {
            crate::lsp::JsonValue::Str(s)
                .to_json_string()
                .replace('<', "\\u003c")
        })
    };
    let mut html = head.to_owned();
    if dir.join("three.LICENSE.txt").exists() {
        html.push_str(&format!("<!--\n{}-->\n", read("three.LICENSE.txt")?));
    }
    html.push_str(
        r#"<script type="module">
const urls = [];
function moduleURL(source) {
    const url = URL.createObjectURL(new Blob([source], {type:'text/javascript'}));
    urls.push(url);
    return url;
}
try {
"#,
    );
    if dir.join("dyro-three.js").exists() {
        html.push_str(&format!(
            r#"const core = moduleURL({});
const three = moduleURL({}.replaceAll('./three.core.min.js', core));
await import(moduleURL({}.replaceAll('./three.module.min.js', three)));
"#,
            js("three.core.min.js")?,
            js("three.module.min.js")?,
            js("dyro-three.js")?
        ));
    }
    if dir.join("dyro-audio.js").exists() {
        html.push_str(&format!(
            "await import(moduleURL({}));\n",
            js("dyro-audio.js")?
        ));
    }
    let wasm = fs::read(dir.join(format!("{name}_bg.wasm"))).map_err(|e| e.to_string())?;
    html.push_str(&format!(
        r#"const app = await import(moduleURL({}));
const bytes = Uint8Array.from(atob('{}'), ch => ch.charCodeAt(0));
await app.default({{module_or_path:bytes}});
globalThis.dyroClock.start(app);
"#,
        js(&format!("{name}.js"))?,
        encode(&wasm)
    ));
    html.push_str(
        r#"} catch (error) {
    document.getElementById('app').textContent = 'Could not start Dyro app. ' + error;
    throw error;
} finally {
    urls.forEach(url => URL.revokeObjectURL(url));
}
</script>
</body>
</html>
"#,
    );
    Ok(html)
}

pub fn build(program: &Program, name: &str, output: &Path) -> Result<(), String> {
    build_with_options(program, name, output, false)
}

pub fn build_with_options(
    program: &Program,
    name: &str,
    output: &Path,
    dev_mode: bool,
) -> Result<(), String> {
    if program.entry.views.is_empty() {
        return Err("HTML export requires a web view. Try dyro new demo --template web".into());
    }
    if !matches!(output.extension().and_then(|e| e.to_str()), Some(e) if e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
    {
        return Err("use an HTML filename, e.g. -o index.html".into());
    }
    let web = std::env::current_dir()
        .ok()
        .and_then(|d| crate::manifest::Manifest::find_nearest(&d))
        .and_then(|p| crate::manifest::Manifest::load(&p).ok())
        .map(|m| m.web)
        .unwrap_or_default();
    if !dev_mode && crate::backend::ssr::is_purely_static(program) {
        let page = crate::backend::ssr::build_static_html(program, name, &web);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        return fs::write(output, page).map_err(|e| format!("{}: {e}", output.display()));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("dyro-html-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let page = crate::backend::wasm::build_wasm_with_options(program, name, &dir, dev_mode)
        .and_then(|_| pack(&dir, &sanitize_crate_name(name)));
    let _ = fs::remove_dir_all(&dir);
    let page = page?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(output, page).map_err(|e| format!("{}: {e}", output.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wasm_encoding_handles_all_tail_lengths() {
        assert_eq!(encode(b"f"), "Zg==");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert_eq!(encode(b"foo"), "Zm9v");
        assert_eq!(encode(&[255, 255, 255, 0]), "////AA==");
    }
}
