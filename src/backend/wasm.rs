use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::backend::cargo::sanitize_crate_name;
use crate::ir::*;
use crate::diag::{Diagnostic,Span};
use crate::loader::Program;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BindingMode {
    Value,
    Ref,
    MutRef,
    State,
}

pub fn detect_wasm_bindgen_version() -> String {
    if let Ok(out) = Command::new("wasm-bindgen").arg("--version").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            // Format: "wasm-bindgen 0.2.100"
            if let Some(ver) = s.split_whitespace().nth(1) {
                return format!("={}", ver.trim());
            }
        }
    }
    "0.2".to_string()
}

pub fn emit_wasm_rust(program: &Program) -> String {
    checked_source(program).unwrap_or_else(|err| format!("compile_error!({:?});", err.format_human()))
}

// Validation and lowering use the same exhaustive walk, including nested UI expressions.
// Discard the buffer on the first unsupported construct. No partial source is published.
pub fn checked_source(program: &Program) -> Result<String, Diagnostic> {
    let mut state_names = HashSet::new();
    let mut state_types = HashMap::new();
    for st in &program.entry.states {
        state_names.insert(st.name.clone());
        state_types.insert(st.name.clone(), st.ty.clone());
    }

    let mut functions: HashSet<String> = program.entry.functions.iter().map(|f| f.name.clone()).collect();
    let mut async_functions: HashSet<String> = program
        .entry
        .functions
        .iter()
        .filter(|f| f.is_async)
        .map(|f| f.name.clone())
        .collect();
    for (mname, mmod) in &program.modules {
        for f in &mmod.functions {
            functions.insert(format!("{mname}::{}", f.name));
            if f.is_async {
                async_functions.insert(format!("{mname}::{}", f.name));
            }
        }
    }

    let uses_async = !async_functions.is_empty();
    let uses_json = program.entry.imports_std("json")
        || program.modules.iter().any(|(_, m)| m.imports_std("json"));
    let uses_auth = program.entry.imports_std("auth")
        || program.modules.iter().any(|(_, m)| m.imports_std("auth"));
    for ejf in &program.entry.extern_js_fns {
        functions.insert(ejf.name.clone());
    }

    let mut cg = WasmCodegen {
        out: String::new(),
        scopes: Vec::new(),
        state_names,
        state_types,
        shaders: program.entry.functions.iter().filter(|f|f.name.starts_with("shader_"))
            .map(|f|(f.name.clone(),super::shader::lower(f))).collect(),
        functions,
        async_functions,
        error: None,
        input_counter: 0,
    };

    cg.out.push_str(
        "#![allow(unused_variables, unused_mut, dead_code, unused_parens, clippy::all)]\n\n",
    );
    cg.out.push_str("use std::cell::RefCell;\n");
    cg.out.push_str("use wasm_bindgen::prelude::*;\n");
    cg.out.push_str("use wasm_bindgen::JsCast;\n\n");

    if program.entry.uses_browser_media() {
        cg.out.push_str("#[wasm_bindgen]\nextern \"C\" {\n");
        for api in crate::media::bindings().iter().filter(|b| program.entry.imports_std(b.module)) {
            let params = api.params.iter().map(|(name, _, ty)| {
                let abi = match ty {
                    Type::Str => "&str",
                    Type::Float => "f64",
                    Type::Bool => "bool",
                    Type::Int => "i64",
                    _ => unreachable!("invalid browser ABI"),
                };
                format!("{name}: {abi}")
            }).collect::<Vec<_>>().join(", ");
            let result = match api.result {
                Type::Void => "",
                Type::Float => " -> f64",
                Type::Bool => " -> bool",
                Type::Str => " -> String",
                _ => unreachable!(),
            };
            cg.out.push_str(&format!("    #[wasm_bindgen(js_namespace = dyroMedia)]\n    fn {}({params}){result};\n", api.symbol()));
        }
        if uses_async && program.entry.imports_std("web") {
            cg.out.push_str("    #[wasm_bindgen(js_namespace = dyroMedia)]\n    fn dyro_web_fetch_get(url: &str) -> js_sys::Promise;\n");
            cg.out.push_str("    #[wasm_bindgen(js_namespace = dyroMedia)]\n    fn dyro_web_fetch_post(url: &str, body: &str, content_type: &str) -> js_sys::Promise;\n");
        }
        cg.out.push_str("}\n\n");
        if uses_async && program.entry.imports_std("web") {
            cg.out.push_str(
                "async fn __dyro_fetch_get(url: &str) -> Result<String, String> {\n\
                 \x20   let v = wasm_bindgen_futures::JsFuture::from(dyro_web_fetch_get(url)).await\n\
                 \x20       .map_err(|e| format!(\"{:?}\", e))?;\n\
                 \x20   let s = v.as_string().unwrap_or_default();\n\
                 \x20   if let Some(rest) = s.strip_prefix(\"OK:\") { Ok(rest.to_string()) }\n\
                 \x20   else if let Some(err) = s.strip_prefix(\"ERR:\") { Err(err.to_string()) }\n\
                 \x20   else { Ok(s) }\n\
                 }\n\
                 async fn __dyro_fetch_post(url: &str, body: &str, content_type: &str) -> Result<String, String> {\n\
                 \x20   let v = wasm_bindgen_futures::JsFuture::from(dyro_web_fetch_post(url, body, content_type)).await\n\
                 \x20       .map_err(|e| format!(\"{:?}\", e))?;\n\
                 \x20   let s = v.as_string().unwrap_or_default();\n\
                 \x20   if let Some(rest) = s.strip_prefix(\"OK:\") { Ok(rest.to_string()) }\n\
                 \x20   else if let Some(err) = s.strip_prefix(\"ERR:\") { Err(err.to_string()) }\n\
                 \x20   else { Ok(s) }\n\
                 }\n\n",
            );
        }
    }
    if uses_json {
        cg.out.push_str(crate::backend::DYRO_JSON_RUNTIME);
        cg.out.push('\n');
    }
    if uses_auth {
        cg.out.push_str(crate::backend::server::DYRO_AUTH_RUNTIME);
        cg.out.push('\n');
    }
    if !program.entry.extern_js_fns.is_empty() {
        cg.out.push_str("#[wasm_bindgen]\nextern \"C\" {\n");
        for ejf in &program.entry.extern_js_fns {
            let params = ejf
                .params
                .iter()
                .map(|p| {
                    let abi = match p.ty {
                        Type::Str => "&str",
                        Type::Float => "f64",
                        Type::Bool => "bool",
                        Type::Int => "i64",
                        _ => "&str",
                    };
                    format!("{}: {}", p.name, abi)
                })
                .collect::<Vec<_>>()
                .join(", ");
            let ret = match ejf.ret_type {
                Type::Void => "",
                Type::Float => " -> f64",
                Type::Bool => " -> bool",
                Type::Int => " -> i64",
                Type::Str => " -> String",
                _ => "",
            };
            cg.out.push_str(&format!(
                "    #[wasm_bindgen(js_namespace = dyroJsExtern)]\n    fn {}({}){};\n",
                ejf.name, params, ret
            ));
        }
        cg.out.push_str("}\n\n");
    }

    // Emit reactive state store
    cg.out.push_str("#[derive(Debug)]\nstruct __DyroState {\n");
    for st in &program.entry.states {
        cg.out.push_str(&format!(
            "    pub {}: {},\n",
            st.name,
            WasmCodegen::rust_type(&st.ty)
        ));
    }
    cg.out.push_str("}\n\n");

    cg.out.push_str("impl __DyroState {\n");
    cg.out.push_str("    fn new() -> Self {\n");
    cg.out.push_str("        Self {\n");
    for st in &program.entry.states {
        cg.out.push_str(&format!("            {}: ", st.name));
        cg.emit_expr(&st.init);
        cg.out.push_str(",\n");
    }
    cg.out.push_str("        }\n");
    cg.out.push_str("    }\n");
    cg.out.push_str("}\n\n");

    cg.out.push_str("thread_local! {\n");
    cg.out.push_str("    static __STATE: RefCell<__DyroState> = RefCell::new(__DyroState::new());\n");
    cg.out.push_str("    static __CLOSURES: RefCell<Vec<Closure<dyn FnMut(web_sys::Event)>>> = RefCell::new(Vec::new());\n");
    cg.out.push_str("}\n\n");

    // Emit structs, enums, and functions
    for s in &program.entry.structs {
        cg.emit_struct(s);
        cg.out.push('\n');
    }
    for e in &program.entry.enums {
        cg.emit_enum(e);
        cg.out.push('\n');
    }
    if !program.entry.extern_fns.is_empty() || !program.entry.extern_c_fns.is_empty() {
        cg.unsupported("native FFI");
    }
    for (mname, mmod) in &program.modules {
        cg.out.push_str(&format!("pub mod {} {{\n", mname));
        for s in &mmod.structs {
            cg.emit_struct_pub(s);
        }
        for e in &mmod.enums {
            cg.emit_enum_pub(e);
        }
        for f in &mmod.functions {
            cg.emit_fn_pub(f, true);
        }
        cg.out.push_str("}\n\n");
    }
    let root_view = program
        .entry
        .views
        .iter()
        .find(|v| v.name == "app")
        .or_else(|| program.entry.views.iter().find(|v| v.params.is_empty()))
        .or_else(|| program.entry.views.first());
    let root_name = root_view.map(|v| v.name.clone()).unwrap_or_default();
    for f in &program.entry.functions {
        cg.emit_fn(f);
        cg.out.push('\n');
    }
    for v in &program.entry.views {
        if v.name == root_name && v.params.is_empty() {
            continue;
        }
        cg.emit_view_helper(v);
        cg.out.push('\n');
    }

    // Emit __render() from root view
    cg.out.push_str("fn __render() {\n");
    cg.out.push_str("    let window = web_sys::window().expect(\"no global window\");\n");
    cg.out.push_str("    let document = window.document().expect(\"no document\");\n");
    cg.out.push_str("    let root = document.create_element(\"div\").unwrap();\n    root.set_id(\"app\");\n");
    cg.out.push_str("    __CLOSURES.with(|c| c.borrow_mut().clear());\n");

    if let Some(view) = root_view {
        cg.scopes.push(HashMap::new());
        for st in &program.entry.states {
            cg.scopes
                .last_mut()
                .unwrap()
                .insert(st.name.clone(), (BindingMode::State, st.ty.clone()));
        }
        for node in &view.body {
            cg.emit_ui_node(node, "root", 1);
        }
        cg.scopes.pop();
    }

    cg.out.push_str("    dyroPatch(&root);\n}\n");
    cg.out.push_str("#[wasm_bindgen]\npub fn dyro_debug_state() -> String {\n    __STATE.with(|__s| format!(\"{:#?}\", *__s.borrow()))\n}\n");
    cg.out.push_str(r#"#[wasm_bindgen]
extern "C" {
    fn dyroPatch(root: &web_sys::Element);
    fn dyroEvent(node: &web_sys::Element, key: &str, callback: &JsValue);
    fn dyroNow() -> i64;
}
"#);
    cg.out.push_str("#[wasm_bindgen(start)]\npub fn start() {\n");
    if cg.functions.contains("on_start") { cg.out.push_str("    on_start();\n"); }
    cg.out.push_str("    __render();\n}\n");
    for f in &program.entry.functions {
        use Type::*;
        let (params,ret,names,signature) = match f.name.as_str() {
            "on_start" | "on_dispose" => (vec![], Void, vec![], ""),
            "on_resize" => (vec![Int, Int], Void, vec!["w","h"], "w:i64,h:i64"),
            "on_visibility" => (vec![Bool], Void, vec!["visible"], "visible:bool"),
            "on_frame" if f.params.len()==1 => (vec![Int],Bool,vec!["local"],"wall:i64,elapsed:f64,dt:f64,local:i64"),
            "on_frame" => (vec![Int,Float,Float],Bool,vec!["wall","elapsed","dt"],"wall:i64,elapsed:f64,dt:f64,local:i64"),
            _ => continue,
        };
        if f.ret_type!=ret || f.params.len()!=params.len() || f.params.iter().zip(&params).any(|(p,t)| p.ty!=*t || p.mode==PassMode::MutRef) || f.is_async {
            return Err(Diagnostic::error("WEB003",format!("invalid {} signature",f.name),Span::default())
                .with_hint(format!("Expected own or ref parameters {params:?} and return type {ret:?}.")));
        }
        if f.name=="on_start" { continue; }
        let args=f.params.iter().zip(names).map(|(p,n)|format!("{}{n}",if p.mode==PassMode::Ref {"&"}else{""})).collect::<Vec<_>>().join(",");
        let call=format!("{}({args})",f.name);
        let body=match f.name.as_str(){
            "on_frame"=>format!("if {call} {{ __render(); }}"),
            "on_dispose"=>format!("{call};"),
            _=>format!("{call}; __render();"),
        };
        cg.out.push_str(&format!("#[wasm_bindgen]\npub fn dyro_{}({signature}) {{ {body} }}\n",&f.name[3..]));
    }
    if let Some(error) = cg.error { return Err(error); }
    Ok(cg.out)
}

pub fn generate_wasm_cargo_project(
    program: &Program,
    project_name: &str,
    dir: &Path,
) -> Result<(), String> {
    let crate_name = sanitize_crate_name(project_name);
    let src_dir = dir.join("src");
    fs::create_dir_all(&src_dir)
        .map_err(|e| format!("failed to create WASM Cargo project directory: {}", e))?;

    let rs_code = checked_source(program).map_err(|e|e.format_human())?;
    let wb_ver = detect_wasm_bindgen_version();
    let mut toml = String::new();
    toml.push_str("[package]\n");
    toml.push_str(&format!("name = \"{}\"\n", crate_name));
    toml.push_str("version = \"0.1.0\"\n");
    toml.push_str("edition = \"2021\"\n\n");
    toml.push_str("[lib]\n");
    toml.push_str("crate-type = [\"cdylib\"]\n\n");
    toml.push_str("[dependencies]\n");
    toml.push_str(&format!("wasm-bindgen = {:?}\n", wb_ver));
    toml.push_str("web-sys = { version = \"0.3\", features = [\"Document\", \"Element\", \"Event\", \"EventTarget\", \"HtmlElement\", \"HtmlInputElement\", \"Node\", \"Text\", \"Window\", \"console\"] }\n");
    let uses_async = program.entry.functions.iter().any(|f| f.is_async)
        || program.modules.iter().any(|(_, m)| m.functions.iter().any(|f| f.is_async));
    if uses_async {
        toml.push_str("js-sys = \"0.3\"\n");
        toml.push_str("wasm-bindgen-futures = \"0.4\"\n");
    }
    for ec in program.all_extern_crates() {
        if ec.features.is_empty() {
            toml.push_str(&format!("{} = {:?}\n", ec.name, ec.version));
        } else {
            let feats: Vec<String> = ec.features.iter().map(|f| format!("{:?}", f)).collect();
            toml.push_str(&format!(
                "{} = {{ version = {:?}, features = [{}] }}\n",
                ec.name,
                ec.version,
                feats.join(", ")
            ));
        }
    }
    toml.push_str("\n[profile.release]\n");
    toml.push_str("opt-level = \"z\"\n");
    toml.push_str("lto = true\n");
    toml.push_str("codegen-units = 1\n");
    toml.push_str("panic = \"abort\"\n");
    toml.push_str("strip = true\n");

    let cargo_toml_path = dir.join("Cargo.toml");
    let needs_toml_write = match fs::read_to_string(&cargo_toml_path) {
        Ok(existing) => existing != toml,
        Err(_) => true,
    };
    if needs_toml_write {
        fs::write(&cargo_toml_path, &toml)
            .map_err(|e| format!("failed to write WASM Cargo.toml: {}", e))?;
    }


    fs::write(src_dir.join("lib.rs"), &rs_code)
        .map_err(|e| format!("failed to write WASM src/lib.rs: {}", e))?;

    Ok(())
}

pub fn build_wasm(program: &Program, project_name: &str, dist_dir: &Path) -> Result<(), String> {
    build_wasm_with_options(program, project_name, dist_dir, false)
}

pub fn build_wasm_with_options(
    program: &Program,
    project_name: &str,
    dist_dir: &Path,
    dev_mode: bool,
) -> Result<(), String> {
    let crate_name = sanitize_crate_name(project_name);
    // Serialize writers per project while allowing cargo's dependency cache to stay warm.
    use std::hash::{Hash, Hasher};
    let mut key = std::collections::hash_map::DefaultHasher::new();
    std::env::current_dir().map_err(|e| e.to_string())?.hash(&mut key);
    env!("CARGO_PKG_VERSION").hash(&mut key);
    let cache_dir = std::env::temp_dir()
        .join("dyro_wasm_cache")
        .join(format!("{crate_name}-{:016x}",key.finish()));
    fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new().create(true).truncate(false).write(true).read(true)
        .open(cache_dir.join(".build-lock")).map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;

    generate_wasm_cargo_project(program, &crate_name, &cache_dir)?;

    let cargo_out = Command::new("cargo")
        .arg("build")
        .arg("--release")
        .arg("--target")
        .arg("wasm32-unknown-unknown")
        .current_dir(&cache_dir)
        .output()
        .map_err(|e| format!("failed to invoke cargo for wasm32 target: {}", e))?;

    if !cargo_out.status.success() {
        let stderr = String::from_utf8_lossy(&cargo_out.stderr);
        return Err(format!("cargo wasm32 build failed:\n{}", stderr));
    }

    let wasm_path = cache_dir
        .join("target")
        .join("wasm32-unknown-unknown")
        .join("release")
        .join(format!("{}.wasm", crate_name));

    fs::create_dir_all(dist_dir)
        .map_err(|e| format!("failed to create dist directory `{}`: {}", dist_dir.display(), e))?;

    let wb_out = Command::new("wasm-bindgen")
        .arg("--target")
        .arg("web")
        .arg("--out-dir")
        .arg(dist_dir)
        .arg("--no-typescript")
        .arg(&wasm_path)
        .output()
        .map_err(|e| {
            format!(
                "failed to invoke `wasm-bindgen` (install via `cargo install wasm-bindgen-cli`): {}",
                e
            )
        })?;

    if !wb_out.status.success() {
        let stderr = String::from_utf8_lossy(&wb_out.stderr);
        return Err(format!("wasm-bindgen failed:\n{}", stderr));
    }

    let mut css = crate::backend::utility_css::generate_utility_css(program);
    for sty in &program.entry.styles {
        for r in &sty.rules {
            css.push_str("    ");
            css.push_str(r);
            css.push('\n');
        }
    }

    // Keep the renderer outside the reactive root. Re-rendering a button must
    // never replace the WebGL canvas or recreate its animation loop.
    let mut host = String::new();
    let mut imports = String::new();
    let mut asset = |name: &str, source: &str| -> Result<(), String> {
        if name == format!("{crate_name}.js") {
            return Err(format!("reserved browser runtime name: {name}"));
        }
        fs::write(dist_dir.join(name), source).map_err(|e| format!("{name}: {e}"))?;
        imports.push_str(&format!("import './{name}';\n"));
        Ok(())
    };
    if program.entry.imports_std("three") {
        for (name, source) in [
            ("three.core.min.js", include_str!("../../vendor/three/three.core.min.js")),
            ("three.module.min.js", include_str!("../../vendor/three/three.module.min.js")),
            ("three.LICENSE.txt", include_str!("../../vendor/three/LICENSE")),
        ] {
            fs::write(dist_dir.join(name), source).map_err(|e| format!("{name}: {e}"))?;
        }
        host.push_str("<canvas id=\"dyro-stage\" aria-label=\"Interactive 3D scene\" style=\"width:100%;height:54vh;display:block;touch-action:none\"></canvas>\n");
        asset("dyro-three.js", concat!(include_str!("../../runtime/dyro-three.js"), "\n", include_str!("../../runtime/dyro-pipeline.js")))?;
    }
    if program.entry.imports_std("audio") {
        asset("dyro-audio.js", include_str!("../../runtime/dyro-audio.js"))?;
    }
    let web = std::env::current_dir()
        .ok()
        .and_then(|d| crate::manifest::Manifest::find_nearest(&d))
        .and_then(|p| crate::manifest::Manifest::load(&p).ok())
        .map(|m| m.web)
        .unwrap_or_default();
    let lang = web.lang.as_deref().unwrap_or("en");
    let head_tags = crate::backend::ssr::render_head_tags(project_name, &web);
    let initial_html = crate::backend::ssr::render_initial_html(program);
    let mut extern_js_boot = String::new();
    if !program.entry.extern_js_fns.is_empty() {
        extern_js_boot.push_str("globalThis.dyroJsExtern = globalThis.dyroJsExtern || {};\n");
        for (idx, ejf) in program.entry.extern_js_fns.iter().enumerate() {
            extern_js_boot.push_str(&format!(
                "try {{ const __m{idx} = await import({:?}); globalThis.dyroJsExtern[{:?}] = __m{idx}[{:?}] ?? __m{idx}.default; }} catch (e) {{ console.warn('extern js import failed:', e); }}\n",
                ejf.module, ejf.name, ejf.name
            ));
        }
    }
    let dev_block = if dev_mode {
        let dyh_src = crate::frontend::dyh::emit_dyh(&program.entry);
        let dya_src = crate::frontend::dya::emit_dya(&program.entry);
        let dyh_js = crate::lsp::JsonValue::Str(dyh_src).to_json_string().replace('<', "\\u003c");
        let dya_js = crate::lsp::JsonValue::Str(dya_src).to_json_string().replace('<', "\\u003c");
        format!(
            "<script>globalThis.__dyroDevSources={{dyh:{dyh_js},dya:{dya_js}}};</script>\n<script>{}</script>\n",
            include_str!("../../runtime/dyro-devtools.js")
        )
    } else {
        String::new()
    };
    let html = format!(
        "<!DOCTYPE html>\n\
         <html lang=\"{lang}\">\n\
         <head>\n\
           <meta charset=\"UTF-8\" />\n\
           <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />\n\
           <link rel=\"icon\" href=\"data:,\">\n\
         {head_tags}\
           <style>\n\
         {css}\
           </style>\n\
         </head>\n\
         <body>\n\
           {host}<div id=\"app\">{initial_html}</div>\n\
           <script>{runtime}</script>\n{dev_block}<script type=\"module\">\n\
             {imports}{extern_js_boot}import * as app from './{crate_name}.js';\n\
             await app.default(); globalThis.dyroClock.start(app);\n\
           </script>\n\
         </body>\n\
         </html>\n",
        runtime = include_str!("../../runtime/dyro-browser.js"),
        css = css,
        crate_name = crate_name
    );

    fs::write(dist_dir.join("index.html"), html)
        .map_err(|e| format!("failed to write index.html: {}", e))?;

    Ok(())
}

struct WasmCodegen {
    out: String,
    scopes: Vec<HashMap<String, (BindingMode, Type)>>,
    state_names: HashSet<String>,
    state_types: HashMap<String, Type>,
    error: Option<Diagnostic>,
    functions: HashSet<String>,
    async_functions: HashSet<String>,
    shaders: HashMap<String,Result<super::shader::Shader,String>>,
    input_counter: usize,
}

impl WasmCodegen {
    fn unsupported(&mut self, node: &str) {
        self.error.get_or_insert_with(|| Diagnostic::error("WEB001",
            format!("unsupported browser construct: {node}"),Span::default())
            .with_hint("Use a supported expression, move this logic to native, or simplify the browser view."));
    }
    fn is_state(&self, name: &str) -> bool {
        matches!(self.lookup(name), Some((BindingMode::State, _)))
    }
    fn lookup(&self, name: &str) -> Option<(BindingMode, Type)> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn indent(&mut self, level: usize) {
        for _ in 0..level {
            self.out.push_str("    ");
        }
    }

    fn rust_type(ty: &Type) -> String {
        match ty {
            Type::Int => "i64".to_string(),
            Type::Float => "f64".to_string(),
            Type::Bool => "bool".to_string(),
            Type::Str => "String".to_string(),
            Type::Void => "()".to_string(),
            Type::List(inner) => format!("Vec<{}>", Self::rust_type(inner)),
            Type::Map(k, v) => format!(
                "std::collections::HashMap<{}, {}>",
                Self::rust_type(k),
                Self::rust_type(v)
            ),
            Type::Option(inner) => format!("Option<{}>", Self::rust_type(inner)),
            Type::Result(ok, err) => {
                format!("Result<{}, {}>", Self::rust_type(ok), Self::rust_type(err))
            }
            Type::Struct(name) | Type::Enum(name) | Type::TypeParam(name) => name.clone(),
            Type::GenericStruct(name, args) => {
                let rargs: Vec<String> = args.iter().map(Self::rust_type).collect();
                format!("{}<{}>", name, rargs.join(", "))
            }
            Type::Fn { .. } => "Box<dyn Fn()>".to_string(),
        }
    }

    fn emit_struct(&mut self, s: &StructDecl) {
        self.emit_struct_inner(s, false);
    }

    fn emit_struct_pub(&mut self, s: &StructDecl) {
        self.emit_struct_inner(s, true);
    }

    fn emit_struct_inner(&mut self, s: &StructDecl, is_pub: bool) {
        self.out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
        let vis = if is_pub { "pub " } else { "" };
        if s.type_params.is_empty() {
            self.out.push_str(&format!("{}struct {} {{\n", vis, s.name));
        } else {
            let tps: Vec<String> = s
                .type_params
                .iter()
                .map(|t| format!("{}: Clone + std::fmt::Debug", t))
                .collect();
            self.out
                .push_str(&format!("{}struct {}<{}> {{\n", vis, s.name, tps.join(", ")));
        }
        for f in &s.fields {
            self.out
                .push_str(&format!("    pub {}: {},\n", f.name, Self::rust_type(&f.ty)));
        }
        self.out.push_str("}\n");
    }

    fn emit_enum(&mut self, e: &EnumDecl) {
        self.emit_enum_inner(e, false);
    }

    fn emit_enum_pub(&mut self, e: &EnumDecl) {
        self.emit_enum_inner(e, true);
    }

    fn emit_enum_inner(&mut self, e: &EnumDecl, is_pub: bool) {
        self.out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
        let vis = if is_pub { "pub " } else { "" };
        self.out.push_str(&format!("{}enum {} {{\n", vis, e.name));
        for v in &e.variants {
            if v.fields.is_empty() {
                self.out.push_str(&format!("    {},\n", v.name));
            } else {
                let fts: Vec<String> = v.fields.iter().map(Self::rust_type).collect();
                self.out.push_str(&format!("    {}({}),\n", v.name, fts.join(", ")));
            }
        }
        self.out.push_str("}\n");
    }

    fn emit_fn(&mut self, f: &FnDecl) {
        self.emit_fn_pub(f, false);
    }

    fn emit_fn_pub(&mut self, f: &FnDecl, is_pub: bool) {
        self.scopes.push(HashMap::new());
        if !is_pub {
            for sname in &self.state_names {
                let sty = self.state_types.get(sname).cloned().unwrap_or(Type::Void);
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(sname.clone(), (BindingMode::State, sty));
            }
        }
        let vis = if is_pub { "pub " } else { "" };
        let async_kw = if f.is_async { "async " } else { "" };
        if f.type_params.is_empty() {
            self.out.push_str(&format!("{}{}fn {}(", vis, async_kw, f.name));
        } else {
            let tps: Vec<String> = f
                .type_params
                .iter()
                .map(|t| format!("{}: Clone + std::fmt::Debug + Eq + std::hash::Hash", t))
                .collect();
            self.out.push_str(&format!(
                "{}{}fn {}<{}>(",
                vis,
                async_kw,
                f.name,
                tps.join(", ")
            ));
        }
        for (i, p) in f.params.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            let rty = Self::rust_type(&p.ty);
            let (bmode, param_str) = match p.mode {
                PassMode::Own => (BindingMode::Value, format!("mut {}: {}", p.name, rty)),
                PassMode::Ref => (BindingMode::Ref, format!("{}: &{}", p.name, rty)),
                PassMode::MutRef => (BindingMode::MutRef, format!("{}: &mut {}", p.name, rty)),
            };
            self.out.push_str(&param_str);
            self.scopes
                .last_mut()
                .unwrap()
                .insert(p.name.clone(), (bmode, p.ty.clone()));
        }
        self.out.push(')');
        if f.ret_type != Type::Void {
            self.out
                .push_str(&format!(" -> {}", Self::rust_type(&f.ret_type)));
        }
        self.out.push_str(" {\n");
        for stmt in &f.body {
            self.emit_stmt(stmt, 1);
        }
        self.out.push_str("}\n");
        self.scopes.pop();
    }

    fn emit_stmt(&mut self, stmt: &Stmt, level: usize) {
        match stmt {
            Stmt::Let {
                name,
                mutability,
                ty,
                init,
            } => {
                self.indent(level);
                let mut_kw = if *mutability == Mutability::Mut {
                    "mut "
                } else {
                    ""
                };
                self.out.push_str(&format!(
                    "let {}{}: {} = ",
                    mut_kw,
                    name,
                    Self::rust_type(ty)
                ));
                self.emit_expr(init);
                self.out.push_str(";\n");
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(name.clone(), (BindingMode::Value, ty.clone()));
            }
            Stmt::Assign { target, op, value } => {
                self.indent(level);
                match target {
                    AssignTarget::Var(name) => {
                        if self.is_state(name) {
                            self.out.push_str("let __val = ");
                            self.emit_expr(value);
                            self.out.push_str(&format!(
                                "; __STATE.with(|__s| {{ __s.borrow_mut().{} {} __val; }});\n",
                                name,
                                op.as_str()
                            ));
                            return;
                        }
                        if matches!(self.lookup(name), Some((BindingMode::MutRef, _))) {
                            self.out.push_str(&format!("(*{})", name));
                        } else {
                            self.out.push_str(name);
                        }
                    }
                    AssignTarget::Field { object, field } => {
                        self.out.push_str(&format!("{}.{}", object, field));
                    }
                    AssignTarget::Index { list, index } => {
                        if self.is_state(list) {
                            let is_map = matches!(self.state_types.get(list), Some(Type::Map(_, _)));
                            self.out.push_str("{ let __idx = ");
                            self.emit_expr(index);
                            self.out.push_str("; let __val = ");
                            self.emit_expr(value);
                            if is_map {
                                self.out.push_str(&format!(
                                    "; __STATE.with(|__s| {{ __s.borrow_mut().{}.insert(__idx, __val); }}); }}\n",
                                    list
                                ));
                            } else {
                                self.out.push_str(&format!(
                                    "; __STATE.with(|__s| {{ __s.borrow_mut().{}[__idx as usize] {} __val; }}); }}\n",
                                    list,
                                    op.as_str()
                                ));
                            }
                            return;
                        }
                        if matches!(self.lookup(list), Some((_, Type::Map(_, _)))) {
                            self.out.push_str(&format!("{}.insert(", list));
                            self.emit_expr(index);
                            self.out.push_str(", ");
                            self.emit_expr(value);
                            self.out.push_str(");\n");
                            return;
                        }
                        self.out.push_str(list);
                        self.out.push('[');
                        self.emit_expr(index);
                        self.out.push_str(" as usize]");
                    }
                }
                self.out.push_str(&format!(" {} ", op.as_str()));
                self.emit_expr(value);
                self.out.push_str(";\n");
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                self.indent(level);
                self.out.push_str("if ");
                self.emit_expr(cond);
                self.out.push_str(" {\n");
                self.scopes.push(HashMap::new());
                for s in then_body {
                    self.emit_stmt(s, level + 1);
                }
                self.scopes.pop();
                self.indent(level);
                if else_body.is_empty() {
                    self.out.push_str("}\n");
                } else {
                    self.out.push_str("} else {\n");
                    self.scopes.push(HashMap::new());
                    for s in else_body {
                        self.emit_stmt(s, level + 1);
                    }
                    self.scopes.pop();
                    self.indent(level);
                    self.out.push_str("}\n");
                }
            }
            Stmt::ForIn {
                var,
                var_mode,
                var_ty,
                iter,
                body,
            } => {
                self.indent(level);
                self.out.push_str(&format!("for {} in (", var));
                self.emit_expr(iter);
                match var_mode {
                    PassMode::Ref => self.out.push_str(").iter() {\n"),
                    PassMode::MutRef => self.out.push_str(").iter_mut() {\n"),
                    PassMode::Own => self.out.push_str(").into_iter() {\n"),
                }
                self.scopes.push(HashMap::new());
                let bmode = match var_mode {
                    PassMode::Ref => BindingMode::Ref,
                    PassMode::MutRef => BindingMode::MutRef,
                    PassMode::Own => BindingMode::Value,
                };
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(var.clone(), (bmode, var_ty.clone()));
                for s in body {
                    self.emit_stmt(s, level + 1);
                }
                self.scopes.pop();
                self.indent(level);
                self.out.push_str("}\n");
            }
            Stmt::While { cond, body } => {
                self.indent(level);
                self.out.push_str("while ");
                self.emit_expr(cond);
                self.out.push_str(" {\n");
                self.scopes.push(HashMap::new());
                for s in body {
                    self.emit_stmt(s, level + 1);
                }
                self.scopes.pop();
                self.indent(level);
                self.out.push_str("}\n");
            }
            Stmt::Return(expr) => {
                self.indent(level);
                if let Some(e) = expr {
                    self.out.push_str("return ");
                    self.emit_expr(e);
                    self.out.push_str(";\n");
                } else {
                    self.out.push_str("return;\n");
                }
            }
            Stmt::ExprStmt(expr) => {
                self.indent(level);
                self.emit_expr(expr);
                self.out.push_str(";\n");
            }
            Stmt::Match {
                scrutinee,
                scrutinee_mode,
                arms,
            } => {
                self.indent(level);
                self.out.push_str("match ");
                if scrutinee.ty == Type::Str {
                    self.out.push_str("(");
                    self.emit_expr(scrutinee);
                    self.out.push_str(").as_str()");
                } else {
                    match scrutinee_mode {
                        PassMode::Ref => {
                            self.out.push_str("&(");
                            self.emit_expr(scrutinee);
                            self.out.push(')');
                        }
                        PassMode::MutRef => {
                            self.out.push_str("&mut (");
                            self.emit_expr(scrutinee);
                            self.out.push(')');
                        }
                        PassMode::Own => {
                            self.emit_expr(scrutinee);
                        }
                    }
                }
                self.out.push_str(" {\n");
                for arm in arms {
                    self.indent(level + 1);
                    self.scopes.push(HashMap::new());
                    let bind_mode = |m: PassMode| match m {
                        PassMode::Ref => BindingMode::Ref,
                        PassMode::MutRef => BindingMode::MutRef,
                        PassMode::Own => BindingMode::Value,
                    };
                    match &arm.pattern {
                        Pattern::Wildcard => self.out.push('_'),
                        Pattern::None => self.out.push_str("None"),
                        Pattern::Some { var, mode, ty } => {
                            self.out.push_str(&format!("Some({})", var));
                            self.scopes.last_mut().unwrap().insert(var.clone(), (bind_mode(*mode), ty.clone()));
                        }
                        Pattern::Ok { var, mode, ty } => {
                            self.out.push_str(&format!("Ok({})", var));
                            self.scopes.last_mut().unwrap().insert(var.clone(), (bind_mode(*mode), ty.clone()));
                        }
                        Pattern::Err { var, mode, ty } => {
                            self.out.push_str(&format!("Err({})", var));
                            self.scopes.last_mut().unwrap().insert(var.clone(), (bind_mode(*mode), ty.clone()));
                        }
                        Pattern::EnumVariant { enum_name, variant, bindings } => {
                            self.out.push_str(&format!("{}::{}", enum_name, variant));
                            if !bindings.is_empty() {
                                self.out.push('(');
                                for (i, (bvar, bmode, bty)) in bindings.iter().enumerate() {
                                    if i > 0 { self.out.push_str(", "); }
                                    self.out.push_str(bvar);
                                    self.scopes.last_mut().unwrap().insert(bvar.clone(), (bind_mode(*bmode), bty.clone()));
                                }
                                self.out.push(')');
                            }
                        }
                        Pattern::IntLit(v) => self.out.push_str(&format!("{}i64", v)),
                        Pattern::BoolLit(b) => self.out.push_str(if *b { "true" } else { "false" }),
                        Pattern::StrLit(s) => self.out.push_str(&format!("{:?}", s)),
                    }
                    self.out.push_str(" => {\n");
                    for s in &arm.body {
                        self.emit_stmt(s, level + 2);
                    }
                    self.scopes.pop();
                    self.indent(level + 1);
                    self.out.push_str("}\n");
                }
                self.indent(level);
                self.out.push_str("}\n");
            }
        }
    }

    fn emit_view_helper(&mut self, v: &ViewDecl) {
        self.scopes.push(HashMap::new());
        for sname in &self.state_names {
            let sty = self.state_types.get(sname).cloned().unwrap_or(Type::Void);
            self.scopes
                .last_mut()
                .unwrap()
                .insert(sname.clone(), (BindingMode::State, sty));
        }
        self.out.push_str(&format!(
            "fn __view_{}(document: &web_sys::Document, __parent: &web_sys::Element, __slot: &dyn Fn(&web_sys::Document, &web_sys::Element)",
            v.name
        ));
        for p in &v.params {
            let rty = Self::rust_type(&p.ty);
            let (bmode, param_str) = match p.mode {
                PassMode::Own => (BindingMode::Value, format!(", mut {}: {}", p.name, rty)),
                PassMode::Ref => (BindingMode::Ref, format!(", {}: &{}", p.name, rty)),
                PassMode::MutRef => (BindingMode::MutRef, format!(", {}: &mut {}", p.name, rty)),
            };
            self.out.push_str(&param_str);
            self.scopes
                .last_mut()
                .unwrap()
                .insert(p.name.clone(), (bmode, p.ty.clone()));
        }
        self.out.push_str(") {\n");
        for node in &v.body {
            self.emit_ui_node(node, "__parent", 1);
        }
        self.out.push_str("}\n");
        self.scopes.pop();
    }

    fn emit_ui_node(&mut self, node: &UiNode, parent: &str, level: usize) {
        match node {
            UiNode::Element {
                tag,
                attrs,
                events,
                children,
            } => {
                self.indent(level);
                self.out.push_str("{\n");
                self.indent(level + 1);
                self.out.push_str(&format!(
                    "let __parent = &{};\n{}let __el = document.create_element({:?}).unwrap();\n",
                    parent, "    ".repeat(level + 1), tag
                ));
                if tag == "input" {
                    let id = self.input_counter;
                    self.input_counter += 1;
                    self.indent(level + 1);
                    self.out.push_str(&format!(
                        "let _ = __el.set_attribute(\"data-dyro-input\", \"in_{}\");\n",
                        id
                    ));
                }
                for a in attrs {
                    self.indent(level + 1);
                    if tag == "input" && a.name == "value" {
                        self.out.push_str("if let Ok(__inp) = __el.clone().dyn_into::<web_sys::HtmlInputElement>() { __inp.set_value(&format!(\"{}\", ");
                        self.emit_expr(&a.value);
                        self.out.push_str(")); }\n");
                    } else {
                        let attr_name = if a.name == "key" { "data-dyro-key" } else { a.name.as_str() };
                        self.out.push_str(&format!(
                            "let _ = __el.set_attribute({:?}, &format!(\"{{}}\", ",
                            attr_name
                        ));
                        self.emit_expr(&a.value);
                        self.out.push_str("));\n");
                    }
                }
                for ev in events {
                    self.indent(level + 1);
                    let is_async_handler = self.async_functions.contains(&ev.handler);
                    if ev.event == "on_click" {
                        if is_async_handler {
                            self.out.push_str(&format!(
                                "let __cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {{ wasm_bindgen_futures::spawn_local(async move {{ {}().await; __render(); }}); }});\n",
                                ev.handler
                            ));
                        } else {
                            self.out.push_str(&format!(
                                "let __cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {{ {}(); __render(); }});\n",
                                ev.handler
                            ));
                        }
                        self.indent(level + 1);
                        self.out.push_str(
                            "dyroEvent(&__el, \"click\", __cb.as_ref());\n",
                        );
                        self.indent(level + 1);
                        self.out.push_str("__CLOSURES.with(|c| c.borrow_mut().push(__cb));\n");
                    } else if ev.event == "on_submit" {
                        if is_async_handler {
                            self.out.push_str(&format!(
                                "let __cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {{ e.prevent_default(); wasm_bindgen_futures::spawn_local(async move {{ {}().await; __render(); }}); }});\n",
                                ev.handler
                            ));
                        } else {
                            self.out.push_str(&format!(
                                "let __cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {{ e.prevent_default(); {}(); __render(); }});\n",
                                ev.handler
                            ));
                        }
                        self.indent(level + 1);
                        self.out.push_str(
                            "dyroEvent(&__el, \"submit\", __cb.as_ref());\n",
                        );
                        self.indent(level + 1);
                        self.out.push_str("__CLOSURES.with(|c| c.borrow_mut().push(__cb));\n");
                    } else if ev.event == "on_input" {
                        self.out.push_str(&format!(
                            "let __cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {{ if let Some(t) = e.target() {{ if let Ok(inp) = t.dyn_into::<web_sys::HtmlInputElement>() {{ let __v = inp.value(); {}(&__v); __render(); }} }} }});\n",
                            ev.handler
                        ));
                        self.indent(level + 1);
                        self.out.push_str(
                            "dyroEvent(&__el, \"input\", __cb.as_ref());\n",
                        );
                        self.indent(level + 1);
                        self.out.push_str("__CLOSURES.with(|c| c.borrow_mut().push(__cb));\n");
                    }
                }
                for c in children {
                    self.emit_ui_node(c, "__el", level + 1);
                }
                self.indent(level + 1);
                self.out.push_str("__parent.append_child(&__el).expect(\"append Dyro element\");\n");
                self.indent(level);
                self.out.push_str("}\n");
            }
            UiNode::Text(expr) => {
                self.indent(level);
                self.out.push_str(&format!(
                    "let _ = {}.append_child(&document.create_text_node(&format!(\"{{}}\", ",
                    parent
                ));
                self.emit_expr(expr);
                self.out.push_str(")));\n");
            }
            UiNode::For {
                var,
                var_mode,
                var_ty,
                iter,
                body,
            } => {
                self.indent(level);
                self.out.push_str(&format!("for {} in (", var));
                self.emit_expr(iter);
                self.out.push_str(").iter() {\n");
                self.scopes.push(HashMap::new());
                let bmode = match var_mode {
                    PassMode::Ref => BindingMode::Ref,
                    PassMode::MutRef => BindingMode::MutRef,
                    PassMode::Own => BindingMode::Value,
                };
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(var.clone(), (bmode, var_ty.clone()));
                for c in body {
                    self.emit_ui_node(c, parent, level + 1);
                }
                self.scopes.pop();
                self.indent(level);
                self.out.push_str("}\n");
            }
            UiNode::If {
                cond,
                then_nodes,
                else_nodes,
            } => {
                self.indent(level);
                self.out.push_str("if ");
                self.emit_expr(cond);
                self.out.push_str(" {\n");
                for c in then_nodes {
                    self.emit_ui_node(c, parent, level + 1);
                }
                self.indent(level);
                if else_nodes.is_empty() {
                    self.out.push_str("}\n");
                } else {
                    self.out.push_str("} else {\n");
                    for c in else_nodes {
                        self.emit_ui_node(c, parent, level + 1);
                    }
                    self.indent(level);
                    self.out.push_str("}\n");
                }
            }
            UiNode::Slot => {
                self.indent(level);
                self.out.push_str(&format!("__slot(&document, &{});\n", parent));
            }
            UiNode::ComponentCall { name, args, children } => {
                self.indent(level);
                match name.as_str() {
                    "ui_badge" if args.len() == 2 => {
                        self.out.push_str("{ let __lbl = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __tone = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str(&format!(
                            "; let (__bg, __fg) = match __tone.as_str() {{ \"emerald\" => (\"rgba(16,185,129,0.18)\", \"#34d399\"), \"amber\" => (\"rgba(245,158,11,0.18)\", \"#fbbf24\"), \"rose\" => (\"rgba(244,63,94,0.18)\", \"#fb7185\"), \"slate\" => (\"rgba(148,163,184,0.18)\", \"#cbd5e1\"), _ => (\"rgba(6,182,212,0.18)\", \"#22d3ee\") }}; let __ui = document.create_element(\"span\").unwrap(); let _ = __ui.set_attribute(\"style\", &format!(\"display:inline-block;padding:2px 10px;border-radius:9999px;font-size:12px;font-weight:700;background:{{}};color:{{}}\", __bg, __fg)); let _ = __ui.append_child(&document.create_text_node(&__lbl)); let _ = {}.append_child(&__ui); }}\n",
                            parent
                        ));
                    }
                    "ui_progress" if args.len() == 3 => {
                        self.out.push_str("{ let __val = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __max = (");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str(").max(0.0001); let __tone = ");
                        self.emit_expr(&args[2].expr);
                        self.out.push_str(&format!(
                            "; let __fg = match __tone.as_str() {{ \"emerald\" => \"#34d399\", \"amber\" => \"#fbbf24\", \"rose\" => \"#fb7185\", \"slate\" => \"#cbd5e1\", _ => \"#22d3ee\" }}; let __pct = ((__val / __max) * 100.0).clamp(0.0, 100.0); let __wrap = document.create_element(\"div\").unwrap(); let _ = __wrap.set_attribute(\"style\", \"width:100%;height:10px;background:#1e293b;border-radius:9999px;overflow:hidden\"); let __bar = document.create_element(\"div\").unwrap(); let _ = __bar.set_attribute(\"style\", &format!(\"width:{{:.1}}%;height:100%;background:{{}}\", __pct, __fg)); let _ = __wrap.append_child(&__bar); let _ = {}.append_child(&__wrap); }}\n",
                            parent
                        ));
                    }
                    "ui_bar_chart" if args.len() == 3 => {
                        self.out.push_str("{ let __vals = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __labs = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str("; let __col = ");
                        self.emit_expr(&args[2].expr);
                        self.out.push_str(&format!(
                            "; let __ns = Some(\"http://www.w3.org/2000/svg\"); let __svg = document.create_element_ns(__ns, \"svg\").unwrap(); let _ = __svg.set_attribute(\"viewBox\", \"0 0 400 185\"); let _ = __svg.set_attribute(\"style\", \"width:100%;height:auto;display:block\"); let __max = __vals.iter().copied().fold(1.0f64, f64::max); let __n = __vals.len().max(1) as f64; let __step = 400.0 / __n; let __bw = __step * 0.68; for (__i, __v) in __vals.iter().enumerate() {{ let __bh = (__v / __max).clamp(0.0, 1.0) * 140.0; let __x = (__i as f64) * __step + (__step - __bw) * 0.5; let __y = 160.0 - __bh; let __r = document.create_element_ns(__ns, \"rect\").unwrap(); let _ = __r.set_attribute(\"x\", &format!(\"{{:.1}}\", __x)); let _ = __r.set_attribute(\"y\", &format!(\"{{:.1}}\", __y)); let _ = __r.set_attribute(\"width\", &format!(\"{{:.1}}\", __bw)); let _ = __r.set_attribute(\"height\", &format!(\"{{:.1}}\", __bh)); let _ = __r.set_attribute(\"rx\", \"6\"); let _ = __r.set_attribute(\"fill\", &__col); let _ = __svg.append_child(&__r); let __t = document.create_element_ns(__ns, \"text\").unwrap(); let _ = __t.set_attribute(\"x\", &format!(\"{{:.1}}\", __x + __bw * 0.5)); let _ = __t.set_attribute(\"y\", \"178\"); let _ = __t.set_attribute(\"text-anchor\", \"middle\"); let _ = __t.set_attribute(\"fill\", \"#94a3b8\"); let _ = __t.set_attribute(\"font-size\", \"11\"); let __lbl = __labs.get(__i).cloned().unwrap_or_default(); let _ = __t.append_child(&document.create_text_node(&__lbl)); let _ = __svg.append_child(&__t); }} let _ = {}.append_child(&__svg); }}\n",
                            parent
                        ));
                    }
                    "ui_sparkline" if args.len() == 2 => {
                        self.out.push_str("{ let __vals = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __col = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str(&format!(
                            "; let __ns = Some(\"http://www.w3.org/2000/svg\"); let __svg = document.create_element_ns(__ns, \"svg\").unwrap(); let _ = __svg.set_attribute(\"viewBox\", \"0 0 240 60\"); let _ = __svg.set_attribute(\"style\", \"width:100%;height:auto;display:block\"); let __max = __vals.iter().copied().fold(1.0f64, f64::max); let __min = __vals.iter().copied().fold(__max, f64::min); let __span = (__max - __min).max(0.0001); let __n = __vals.len().max(2) as f64; let mut __pts = String::new(); for (__i, __v) in __vals.iter().enumerate() {{ let __x = (__i as f64 / (__n - 1.0)) * 240.0; let __y = 52.0 - ((__v - __min) / __span) * 44.0; if __i > 0 {{ __pts.push(' '); }} __pts.push_str(&format!(\"{{:.1}},{{:.1}}\", __x, __y)); }} let __pl = document.create_element_ns(__ns, \"polyline\").unwrap(); let _ = __pl.set_attribute(\"fill\", \"none\"); let _ = __pl.set_attribute(\"stroke\", &__col); let _ = __pl.set_attribute(\"stroke-width\", \"2.5\"); let _ = __pl.set_attribute(\"points\", &__pts); let _ = __svg.append_child(&__pl); let _ = {}.append_child(&__svg); }}\n",
                            parent
                        ));
                    }
                    "ui_alert" if args.len() == 3 => {
                        self.out.push_str("{ let __t = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __b = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str("; let __tone = ");
                        self.emit_expr(&args[2].expr);
                        self.out.push_str(&format!(
                            "; let (__bg, __fg) = match __tone.as_str() {{ \"emerald\" => (\"rgba(16,185,129,0.18)\", \"#34d399\"), \"amber\" => (\"rgba(245,158,11,0.18)\", \"#fbbf24\"), \"rose\" => (\"rgba(244,63,94,0.18)\", \"#fb7185\"), _ => (\"rgba(6,182,212,0.18)\", \"#22d3ee\") }}; let __ui = document.create_element(\"div\").unwrap(); let _ = __ui.set_attribute(\"role\", \"alert\"); let _ = __ui.set_attribute(\"style\", &format!(\"padding:14px 18px;border-radius:12px;background:{{}};border:1px solid {{}};color:#f8fafc\", __bg, __fg)); let __s = document.create_element(\"strong\").unwrap(); let _ = __s.append_child(&document.create_text_node(&__t)); let __p = document.create_element(\"div\").unwrap(); let _ = __p.append_child(&document.create_text_node(&__b)); let _ = __ui.append_child(&__s); let _ = __ui.append_child(&__p); let _ = {}.append_child(&__ui); }}\n",
                            parent
                        ));
                    }
                    "ui_stat" if args.len() == 4 => {
                        self.out.push_str("{ let __l = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __v = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str("; let __d = ");
                        self.emit_expr(&args[2].expr);
                        self.out.push_str("; let __tone = ");
                        self.emit_expr(&args[3].expr);
                        self.out.push_str(&format!(
                            "; let __ui = document.create_element(\"div\").unwrap(); let _ = __ui.set_attribute(\"style\", \"padding:18px;border-radius:14px;background:#0f172a;border:1px solid #1e293b\"); let __h = document.create_element(\"div\").unwrap(); let _ = __h.set_attribute(\"style\", \"font-size:11px;letter-spacing:0.12em;text-transform:uppercase;color:#94a3b8;font-weight:700\"); let _ = __h.append_child(&document.create_text_node(&format!(\"{{}} ({{}})\", __l, __d))); let __val = document.create_element(\"div\").unwrap(); let _ = __val.set_attribute(\"style\", \"font-size:28px;font-weight:900;color:#fff;margin-top:6px\"); let _ = __val.append_child(&document.create_text_node(&__v)); let _ = __ui.append_child(&__h); let _ = __ui.append_child(&__val); let _ = {}.append_child(&__ui); }}\n",
                            parent
                        ));
                    }
                    "ui_table" if args.len() == 2 => {
                        self.out.push_str("{ let __hs = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __rs = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str(&format!(
                            "; let __tbl = document.create_element(\"table\").unwrap(); let _ = __tbl.set_attribute(\"style\", \"width:100%;border-collapse:collapse;font-size:14px\"); let __tr = document.create_element(\"tr\").unwrap(); for __h in &__hs {{ let __th = document.create_element(\"th\").unwrap(); let _ = __th.append_child(&document.create_text_node(__h)); let _ = __tr.append_child(&__th); }} let _ = __tbl.append_child(&__tr); for __r in &__rs {{ let __row = document.create_element(\"tr\").unwrap(); for __c in __r {{ let __td = document.create_element(\"td\").unwrap(); let _ = __td.append_child(&document.create_text_node(__c)); let _ = __row.append_child(&__td); }} let _ = __tbl.append_child(&__row); }} let _ = {}.append_child(&__tbl); }}\n",
                            parent
                        ));
                    }
                    "ui_modal" if args.len() == 3 => {
                        self.out.push_str("{ if ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str(" { let __t = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str("; let __b = ");
                        self.emit_expr(&args[2].expr);
                        self.out.push_str(&format!(
                            "; let __ov = document.create_element(\"div\").unwrap(); let _ = __ov.set_attribute(\"role\", \"dialog\"); let _ = __ov.set_attribute(\"style\", \"position:fixed;inset:0;display:flex;align-items:center;justify-content:center;background:rgba(2,6,23,0.75);z-index:50\"); let __box = document.create_element(\"div\").unwrap(); let _ = __box.set_attribute(\"style\", \"max-width:440px;width:90%;padding:24px;border-radius:16px;background:#0f172a;border:1px solid #334155;color:#f8fafc\"); let __h = document.create_element(\"h3\").unwrap(); let _ = __h.append_child(&document.create_text_node(&__t)); let __p = document.create_element(\"p\").unwrap(); let _ = __p.append_child(&document.create_text_node(&__b)); let _ = __box.append_child(&__h); let _ = __box.append_child(&__p); let _ = __ov.append_child(&__box); let _ = {}.append_child(&__ov); }} }}\n",
                            parent
                        ));
                    }
                    "ui_toast" if args.len() == 3 => {
                        self.out.push_str("{ if ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str(" { let __m = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str("; let __tone = ");
                        self.emit_expr(&args[2].expr);
                        self.out.push_str(&format!(
                            "; let __ui = document.create_element(\"div\").unwrap(); let _ = __ui.set_attribute(\"role\", \"status\"); let _ = __ui.set_attribute(\"style\", \"position:fixed;right:20px;bottom:20px;padding:12px 18px;border-radius:12px;background:#0f172a;border:1px solid #22d3ee;color:#fff;font-weight:600;z-index:60\"); let _ = __ui.append_child(&document.create_text_node(&__m)); let _ = {}.append_child(&__ui); }} }}\n",
                            parent
                        ));
                    }
                    _ => {
                        self.out.push_str(&format!("__view_{}(&document, &{}, &|document, __slot_parent| {{\n", name, parent));
                        for c in children {
                            self.emit_ui_node(c, "__slot_parent", level + 1);
                        }
                        self.indent(level);
                        self.out.push('}');
                        for a in args {
                            self.out.push_str(", ");
                            match a.mode {
                                PassMode::Own => self.emit_expr(&a.expr),
                                PassMode::Ref => {
                                    self.out.push_str("&(");
                                    self.emit_expr(&a.expr);
                                    self.out.push(')');
                                }
                                PassMode::MutRef => {
                                    self.out.push_str("&mut (");
                                    self.emit_expr(&a.expr);
                                    self.out.push(')');
                                }
                            }
                        }
                        self.out.push_str(");\n");
                    }
                }
            }
        }
    }

    fn emit_push(&mut self, receiver: &TypedExpr, value: &TypedExpr) {
        if let ExprKind::Var(name) = &receiver.kind {
            if self.is_state(name) {
                // Finish reading the value before borrowing reactive state mutably.
                self.out.push_str("{ let __v = ");
                self.emit_expr(value);
                self.out.push_str(&format!(
                    "; __STATE.with(|__s| __s.borrow_mut().{}.push(__v)); }}", name
                ));
                return;
            }
        }
        self.emit_expr(receiver);
        self.out.push_str(".push(");
        self.emit_expr(value);
        self.out.push(')');
    }

    fn emit_method_call(&mut self, receiver: &TypedExpr, method: &str, args: &[CallArg]) {
        match (&receiver.ty, method) {
            (_, "len") => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".len() as i64)");
            }
            (Type::List(_), "push") if args.len() == 1 => {
                self.emit_push(receiver, &args[0].expr);
            }
            (Type::List(_), "pop") => {
                if let ExprKind::Var(name) = &receiver.kind {
                    if self.is_state(name) {
                        self.out.push_str(&format!("__STATE.with(|__s| __s.borrow_mut().{}.pop())", name));
                        return;
                    }
                }
                self.emit_expr(receiver);
                self.out.push_str(".pop()");
            }
            (Type::List(_), "contains") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".contains(&(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")))");
            }
            (Type::List(_), "join") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".join(&(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")))");
            }
            (Type::List(_), "map") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".iter().cloned().map(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(").collect::<Vec<_>>())");
            }
            (Type::List(_), "filter") if args.len() == 1 => {
                self.out.push_str("{ let __f = ");
                self.emit_expr(&args[0].expr);
                self.out.push_str("; ");
                self.emit_expr(receiver);
                self.out.push_str(".iter().cloned().filter(|__x| __f(__x.clone())).collect::<Vec<_>>() }");
            }
            (Type::List(_), "any") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".iter().cloned().any(");
                self.emit_expr(&args[0].expr);
                self.out.push_str("))");
            }
            (Type::List(_), "all") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".iter().cloned().all(");
                self.emit_expr(&args[0].expr);
                self.out.push_str("))");
            }
            (Type::Str, "trim") => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".trim().to_string())");
            }
            (Type::Str, "to_upper") => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".to_uppercase())");
            }
            (Type::Str, "to_lower") => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".to_lowercase())");
            }
            (Type::Str, "split") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".split(&*(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")).map(|__s| __s.to_string()).collect::<Vec<String>>())");
            }
            (Type::Str, "contains") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".contains(&*(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")))");
            }
            (Type::Str, "starts_with") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".starts_with(&*(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")))");
            }
            (Type::Str, "ends_with") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".ends_with(&*(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")))");
            }
            (Type::Str, "replace") if args.len() == 2 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".replace(&*(");
                self.emit_expr(&args[0].expr);
                self.out.push_str("), &*(");
                self.emit_expr(&args[1].expr);
                self.out.push_str(")))");
            }
            (Type::Str, "parse_int") => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".trim().parse::<i64>().map_err(|e| e.to_string()))");
            }
            (Type::Map(_, _), "get") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".get(&(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")).cloned())");
            }
            (Type::Map(_, _), "contains_key") if args.len() == 1 => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".contains_key(&(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")))");
            }
            (Type::Map(_, _), "keys") => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".keys().cloned().collect::<Vec<_>>())");
            }
            (Type::Map(_, _), "insert") if args.len() == 2 => {
                if let ExprKind::Var(name) = &receiver.kind {
                    if self.is_state(name) {
                        self.out.push_str("{ let __k = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("; let __v = ");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str(&format!("; __STATE.with(|__s| __s.borrow_mut().{}.insert(__k, __v)); }}", name));
                        return;
                    }
                }
                self.out.push_str("{ let _ = ");
                self.emit_expr(receiver);
                self.out.push_str(".insert(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(", ");
                self.emit_expr(&args[1].expr);
                self.out.push_str("); }");
            }
            (Type::Map(_, _), "remove") if args.len() == 1 => {
                if let ExprKind::Var(name) = &receiver.kind {
                    if self.is_state(name) {
                        self.out.push_str("{ let __k = ");
                        self.emit_expr(&args[0].expr);
                        self.out.push_str(&format!("; __STATE.with(|__s| __s.borrow_mut().{}.remove(&__k)) }}", name));
                        return;
                    }
                }
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".remove(&(");
                self.emit_expr(&args[0].expr);
                self.out.push_str(")))");
            }
            _ => self.unsupported(&format!("method .{method}()")),
        }
    }

    fn emit_expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            ExprKind::IntLit(v) => self.out.push_str(&format!("{}i64", v)),
            ExprKind::FloatLit(v) => {
                let s = v.0.to_string();
                if s.contains('.') {
                    self.out.push_str(&format!("{}f64", s));
                } else {
                    self.out.push_str(&format!("{}.0f64", s));
                }
            }
            ExprKind::BoolLit(b) => self.out.push_str(if *b { "true" } else { "false" }),
            ExprKind::StrLit(s) => {
                self.out.push_str("String::from(");
                self.out.push_str(&format!("{:?}", s));
                self.out.push(')');
            }
            ExprKind::Var(name) => {
                if self.is_state(name) {
                    self.out
                        .push_str(&format!("__STATE.with(|__s| __s.borrow().{}.clone())", name));
                } else if let Some((bmode, ty)) = self.lookup(name) {
                    if (bmode == BindingMode::Ref || bmode == BindingMode::MutRef) && ty.is_copy() {
                        self.out.push_str(&format!("(*{})", name));
                    } else if bmode == BindingMode::Ref && !ty.is_copy() {
                        self.out.push_str(&format!("{}.clone()", name));
                    } else {
                        self.out.push_str(name);
                    }
                } else {
                    self.out.push_str(name);
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.out.push('(');
                self.emit_expr(left);
                self.out.push_str(&format!(" {} ", op.as_str()));
                self.emit_expr(right);
                self.out.push(')');
            }
            ExprKind::Unary { op, expr } => {
                self.out.push('(');
                match op {
                    UnaryOp::Neg => self.out.push('-'),
                    UnaryOp::Not => self.out.push('!'),
                }
                self.emit_expr(expr);
                self.out.push(')');
            }
            ExprKind::Call { callee, args, .. } => {
                if let Some(op) = super::shader::intrinsic(callee) {
                    self.out.push_str("f64::");
                    self.out.push_str(if op=="pow" {"powf"}else{op});
                    self.out.push('(');
                    for (i,a) in args.iter().enumerate(){
                        if i>0 {self.out.push_str(", ");}
                        self.emit_expr(&a.expr);
                    }
                    self.out.push(')');
                    return;
                }
                if let Some(api) = crate::media::bindings().iter().find(|b| b.path() == *callee) {
                    self.out.push_str(&api.symbol());
                    self.out.push('(');
                    for (i, arg) in args.iter().enumerate() {
                        if i != 0 { self.out.push_str(", "); }
                        if let Some((inputs,vector))=super::shader::contract(callee,i) {
                            let shader=match &arg.expr.kind {
                                ExprKind::StrLit(name)=>self.shaders.get(name).cloned()
                                    .unwrap_or_else(||Err(format!("missing shader function {name}"))),
                                _=>Err("the shader name must be a string literal".into()),
                            };
                            match shader {
                                Ok(s) if (s.inputs,s.vector)==(inputs,vector)=>self.out.push_str(&format!("{:?}",s.body)),
                                other=>{
                                    let message=other.err().unwrap_or_else(||format!("incompatible shader for {callee}"));
                                    let output=if vector {"a four-float list"} else {"a float"};
                                    self.error.get_or_insert_with(|| Diagnostic::error("WEB007",message,Span::default())
                                        .with_hint(format!("Use a literal shader_ function name with {inputs} float inputs returning {output}.")));
                                }
                            }
                            continue;
                        }
                        if arg.expr.ty == Type::Str { self.out.push('&'); }
                        self.emit_expr(&arg.expr);
                    }
                    self.out.push(')');
                    return;
                }
                if callee == "std::web::log" && args.len() == 1 {
                    self.out.push_str("web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(&format!(\"{}\", ");
                    self.emit_expr(&args[0].expr);
                    self.out.push_str(")))");
                    return;
                }
                if callee == "std::web::fetch_get" && args.len() == 1 {
                    self.out.push_str("__dyro_fetch_get(&(");
                    self.emit_expr(&args[0].expr);
                    self.out.push_str("))");
                    return;
                }
                if callee == "std::web::fetch_post" && args.len() == 3 {
                    self.out.push_str("__dyro_fetch_post(&(");
                    self.emit_expr(&args[0].expr);
                    self.out.push_str("), &(");
                    self.emit_expr(&args[1].expr);
                    self.out.push_str("), &(");
                    self.emit_expr(&args[2].expr);
                    self.out.push_str("))");
                    return;
                }
                if let Some(jfn) = callee.strip_prefix("std::json::") {
                    if args.len() == 2 {
                        self.out.push_str(&format!("__dyro_json::{}(&(", jfn));
                        self.emit_expr(&args[0].expr);
                        self.out.push_str("), &(");
                        self.emit_expr(&args[1].expr);
                        self.out.push_str("))");
                        return;
                    }
                }
                if callee == "len" && args.len() == 1 {
                    self.out.push('(');
                    self.emit_expr(&args[0].expr);
                    self.out.push_str(".len() as i64)");
                    return;
                }
                if callee == "push" && args.len() == 2 {
                    self.emit_push(&args[0].expr, &args[1].expr);
                    return;
                }
                if let Some(afn) = callee.strip_prefix("std::auth::") {
                    self.out.push_str(&format!("__dyro_auth::{}(", afn));
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.out.push_str("&(");
                        self.emit_expr(&a.expr);
                        self.out.push(')');
                    }
                    self.out.push(')');
                    return;
                }
                if callee == "std::time::sleep_ms" {
                    self.error.get_or_insert_with(|| Diagnostic::error("WEB002","sleep_ms blocks the browser",Span::default()).with_hint("Use on_frame to schedule work."));
                    return;
                }
                if callee == "std::time::now_ms" {
                    self.out.push_str("dyroNow()");
                    return;
                }
                if !self.functions.contains(callee) {
                    self.unsupported(&format!("call to {callee}"));
                    return;
                }
                self.out.push_str(callee);
                self.out.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    match a.mode {
                        PassMode::Own => self.emit_expr(&a.expr),
                        PassMode::Ref => {
                            self.out.push_str("(&(");
                            self.emit_expr(&a.expr);
                            self.out.push_str("))");
                        }
                        PassMode::MutRef => {
                            self.out.push_str("(&mut (");
                            self.emit_expr(&a.expr);
                            self.out.push_str("))");
                        }
                    }
                }
                self.out.push(')');
            }
            ExprKind::ListLit(items) => {
                if items.is_empty() {
                    self.out.push_str("Vec::new()");
                } else {
                    self.out.push_str("vec![");
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            self.out.push_str(", ");
                        }
                        self.emit_expr(item);
                    }
                    self.out.push(']');
                }
            }
            ExprKind::Index { list, index } => {
                self.out.push('(');
                self.emit_expr(list);
                if matches!(list.ty, Type::Map(_, _)) {
                    self.out.push_str("[&(");
                    self.emit_expr(index);
                    self.out.push_str(")]");
                } else {
                    self.out.push('[');
                    self.emit_expr(index);
                    self.out.push_str(" as usize]");
                }
                if !expr.ty.is_copy() {
                    self.out.push_str(".clone()");
                }
                self.out.push(')');
            }
            ExprKind::FieldAccess { object, field } => {
                self.out.push('(');
                self.emit_expr(object);
                self.out.push('.');
                self.out.push_str(field);
                self.out.push(')');
            }
            ExprKind::StructLit { name, fields, .. } => {
                self.out.push_str(name);
                self.out.push_str(" { ");
                for (i, (fname, fval)) in fields.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    self.out.push_str(fname);
                    self.out.push_str(": ");
                    self.emit_expr(fval);
                }
                self.out.push_str(" }");
            }
            ExprKind::MapLit(entries) => {
                if entries.is_empty() {
                    self.out.push_str("std::collections::HashMap::new()");
                } else {
                    self.out.push_str("std::collections::HashMap::from([");
                    for (i, (k, v)) in entries.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.out.push('(');
                        self.emit_expr(k);
                        self.out.push_str(", ");
                        self.emit_expr(v);
                        self.out.push(')');
                    }
                    self.out.push_str("])");
                }
            }
            ExprKind::MethodCall { receiver, method, args } => {
                self.emit_method_call(receiver, method, args);
            }
            ExprKind::Closure { params, ret_type, body, .. } => {
                self.out.push_str("move |");
                self.scopes.push(HashMap::new());
                for (i, p) in params.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.out.push_str(&format!("{}: {}", p.name, Self::rust_type(&p.ty)));
                    self.scopes.last_mut().unwrap().insert(p.name.clone(), (BindingMode::Value, p.ty.clone()));
                }
                self.out.push_str(&format!("| -> {} {{\n", Self::rust_type(ret_type)));
                for s in body {
                    self.emit_stmt(s, 1);
                }
                self.scopes.pop();
                self.out.push('}');
            }
            ExprKind::Some(inner) => {
                self.out.push_str("Some(");
                self.emit_expr(inner);
                self.out.push(')');
            }
            ExprKind::None => self.out.push_str("None"),
            ExprKind::Ok(inner) => {
                self.out.push_str("Ok(");
                self.emit_expr(inner);
                self.out.push(')');
            }
            ExprKind::Err(inner) => {
                self.out.push_str("Err(");
                self.emit_expr(inner);
                self.out.push(')');
            }
            ExprKind::EnumLit {
                enum_name,
                variant,
                args,
            } => {
                self.out.push_str(&format!("{}::{}", enum_name, variant));
                if !args.is_empty() {
                    self.out.push('(');
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 {
                            self.out.push_str(", ");
                        }
                        self.emit_expr(a);
                    }
                    self.out.push(')');
                }
            }
            ExprKind::Await(inner) => {
                self.out.push('(');
                self.emit_expr(inner);
                self.out.push_str(").await");
            }
        }
    }
}
