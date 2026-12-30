use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::backend::cargo::sanitize_crate_name;
use crate::ir::*;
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
    let mut state_names = HashSet::new();
    for st in &program.entry.states {
        state_names.insert(st.name.clone());
    }

    let mut cg = WasmCodegen {
        out: String::new(),
        scopes: Vec::new(),
        state_names,
        input_counter: 0,
    };

    cg.out.push_str(
        "#![allow(unused_variables, unused_mut, dead_code, unused_parens, clippy::all)]\n\n",
    );
    cg.out.push_str("use std::cell::RefCell;\n");
    cg.out.push_str("use wasm_bindgen::prelude::*;\n");
    cg.out.push_str("use wasm_bindgen::JsCast;\n\n");

    // Emit reactive state store
    cg.out.push_str("struct __DyroState {\n");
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
    for f in &program.entry.functions {
        cg.emit_fn(f);
        cg.out.push('\n');
    }

    // Emit __render() from first view
    cg.out.push_str("fn __render() {\n");
    cg.out.push_str("    let window = web_sys::window().expect(\"no global window\");\n");
    cg.out.push_str("    let document = window.document().expect(\"no document\");\n");
    cg.out.push_str("    let root = document.get_element_by_id(\"app\").expect(\"missing #app\");\n");
    cg.out.push_str("    let mut focused_id: Option<String> = None;\n");
    cg.out.push_str("    let mut cursor_pos: Option<u32> = None;\n");
    cg.out.push_str("    if let Some(active) = document.active_element() {\n");
    cg.out.push_str("        if let Some(id) = active.get_attribute(\"data-dyro-input\") {\n");
    cg.out.push_str("            focused_id = Some(id);\n");
    cg.out.push_str("            if let Ok(inp) = active.dyn_into::<web_sys::HtmlInputElement>() {\n");
    cg.out.push_str("                cursor_pos = inp.selection_start().ok().flatten();\n");
    cg.out.push_str("            }\n");
    cg.out.push_str("        }\n");
    cg.out.push_str("    }\n");
    cg.out.push_str("    root.set_inner_html(\"\");\n");
    cg.out.push_str("    __CLOSURES.with(|c| c.borrow_mut().clear());\n");

    if let Some(view) = program.entry.views.first() {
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

    cg.out.push_str("    if let Some(id) = focused_id {\n");
    cg.out.push_str("        let sel = format!(\"[data-dyro-input='{}']\", id);\n");
    cg.out.push_str("        if let Ok(Some(el)) = document.query_selector(&sel) {\n");
    cg.out.push_str("            if let Ok(inp) = el.dyn_into::<web_sys::HtmlInputElement>() {\n");
    cg.out.push_str("                let _ = inp.focus();\n");
    cg.out.push_str("                if let Some(pos) = cursor_pos {\n");
    cg.out.push_str("                    let _ = inp.set_selection_range(pos, pos);\n");
    cg.out.push_str("                }\n");
    cg.out.push_str("            }\n");
    cg.out.push_str("        }\n");
    cg.out.push_str("    }\n");
    cg.out.push_str("}\n\n");

    cg.out.push_str("#[wasm_bindgen(start)]\n");
    cg.out.push_str("pub fn start() {\n");
    cg.out.push_str("    __render();\n");
    cg.out.push_str("}\n");

    cg.out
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
    toml.push_str("opt-level = \"s\"\n");
    toml.push_str("lto = true\n");

    let cargo_toml_path = dir.join("Cargo.toml");
    let needs_toml_write = match fs::read_to_string(&cargo_toml_path) {
        Ok(existing) => existing != toml,
        Err(_) => true,
    };
    if needs_toml_write {
        fs::write(&cargo_toml_path, &toml)
            .map_err(|e| format!("failed to write WASM Cargo.toml: {}", e))?;
    }

    let rs_code = emit_wasm_rust(program);
    fs::write(src_dir.join("lib.rs"), &rs_code)
        .map_err(|e| format!("failed to write WASM src/lib.rs: {}", e))?;

    Ok(())
}

pub fn build_wasm(program: &Program, project_name: &str, dist_dir: &Path) -> Result<(), String> {
    let crate_name = sanitize_crate_name(project_name);
    let cache_dir = std::env::temp_dir()
        .join("dyro_wasm_cache")
        .join(&crate_name);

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

    let mut css = String::new();
    for sty in &program.entry.styles {
        for r in &sty.rules {
            css.push_str("    ");
            css.push_str(r);
            css.push('\n');
        }
    }

    let html = format!(
        "<!DOCTYPE html>\n\
         <html lang=\"en\">\n\
         <head>\n\
           <meta charset=\"UTF-8\" />\n\
           <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />\n\
           <title>{title}</title>\n\
           <style>\n\
         {css}\
           </style>\n\
         </head>\n\
         <body>\n\
           <div id=\"app\"></div>\n\
           <script type=\"module\">\n\
             import init from './{crate_name}.js';\n\
             init();\n\
           </script>\n\
         </body>\n\
         </html>\n",
        title = project_name,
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
    input_counter: usize,
}

impl WasmCodegen {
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
        self.out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
        self.out.push_str(&format!("struct {} {{\n", s.name));
        for f in &s.fields {
            self.out
                .push_str(&format!("    pub {}: {},\n", f.name, Self::rust_type(&f.ty)));
        }
        self.out.push_str("}\n");
    }

    fn emit_enum(&mut self, e: &EnumDecl) {
        self.out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
        self.out.push_str(&format!("enum {} {{\n", e.name));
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
        self.scopes.push(HashMap::new());
        for sname in &self.state_names {
            self.scopes
                .last_mut()
                .unwrap()
                .insert(sname.clone(), (BindingMode::State, Type::Void));
        }
        self.out.push_str(&format!("fn {}(", f.name));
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
                        if self.state_names.contains(name) {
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
            Stmt::Match { .. } => {}
        }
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
                        self.out.push_str(&format!(
                            "let _ = __el.set_attribute({:?}, &format!(\"{{}}\", ",
                            a.name
                        ));
                        self.emit_expr(&a.value);
                        self.out.push_str("));\n");
                    }
                }
                for ev in events {
                    self.indent(level + 1);
                    if ev.event == "on_click" {
                        self.out.push_str(&format!(
                            "let __cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {{ {}(); __render(); }});\n",
                            ev.handler
                        ));
                        self.indent(level + 1);
                        self.out.push_str(
                            "let _ = __el.add_event_listener_with_callback(\"click\", __cb.as_ref().unchecked_ref());\n",
                        );
                        self.indent(level + 1);
                        self.out.push_str("__CLOSURES.with(|c| c.borrow_mut().push(__cb));\n");
                    } else if ev.event == "on_submit" {
                        self.out.push_str(&format!(
                            "let __cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {{ e.prevent_default(); {}(); __render(); }});\n",
                            ev.handler
                        ));
                        self.indent(level + 1);
                        self.out.push_str(
                            "let _ = __el.add_event_listener_with_callback(\"submit\", __cb.as_ref().unchecked_ref());\n",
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
                            "let _ = __el.add_event_listener_with_callback(\"input\", __cb.as_ref().unchecked_ref());\n",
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
        }
    }

    fn emit_push(&mut self, receiver: &TypedExpr, value: &TypedExpr) {
        if let ExprKind::Var(name) = &receiver.kind {
            if self.state_names.contains(name) {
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
                if self.state_names.contains(name) {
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
                if callee == "std::web::log" && args.len() == 1 {
                    self.out.push_str("web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(&format!(\"{}\", ");
                    self.emit_expr(&args[0].expr);
                    self.out.push_str(")))");
                    return;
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
                self.out.push('[');
                self.emit_expr(index);
                self.out.push_str(" as usize]");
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
            ExprKind::MethodCall { receiver, method, args }
                if method == "len" && args.is_empty() => {
                self.out.push('(');
                self.emit_expr(receiver);
                self.out.push_str(".len() as i64)");
            }
            ExprKind::MethodCall { receiver, method, args }
                if method == "push" && args.len() == 1 => {
                self.emit_push(receiver, &args[0].expr);
            }
            ExprKind::MapLit(_) | ExprKind::MethodCall { .. } | ExprKind::Closure { .. } => {
                self.out.push_str("()");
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
