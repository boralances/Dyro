use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::ir::*;
use crate::loader::Program;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BindingMode {
    Value,
    Ref,
    MutRef,
    State,
}

pub fn emit_rust(module: &Module) -> String {
    let program = Program {
        entry: module.clone(),
        modules: Vec::new(),
        extra_crates: Vec::new(),
    };
    emit_rust_program(&program)
}

pub fn emit_rust_test_harness(program: &Program, test_fns: &[String]) -> String {
    let mut trimmed = program.clone();
    trimmed.entry.functions.retain(|f| f.name != "main");
    let mut out = emit_rust_program(&trimmed);
    out.push_str("fn main() {\n");
    out.push_str("    let mut __failed = 0usize;\n");
    for tf in test_fns {
        out.push_str(&format!(
            "    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{ {}(); }})) {{\n",
            tf
        ));
        out.push_str(&format!(
            "        Ok(()) => println!(\"__DYRO_PASS__:{}\"),\n",
            tf
        ));
        out.push_str("        Err(__e) => {\n");
        out.push_str("            __failed += 1;\n");
        out.push_str("            let __msg = if let Some(s) = __e.downcast_ref::<&str>() { s.to_string() } else if let Some(s) = __e.downcast_ref::<String>() { s.clone() } else { String::from(\"assertion failed\") };\n");
        out.push_str(&format!(
            "            println!(\"__DYRO_FAIL__:{}:{{}}\", __msg.replace('\\n', \" \"));\n",
            tf
        ));
        out.push_str("        }\n");
        out.push_str("    }\n");
    }
    out.push_str("    if __failed > 0 { std::process::exit(1); }\n");
    out.push_str("}\n");
    out
}

pub fn emit_rust_program(program: &Program) -> String {
    if program.entry.uses_browser_media() || program.modules.iter().any(|(_, m)| m.uses_browser_media()) {
        return "compile_error!(\"std::three, std::audio and std::web require dyro build --target wasm or html\");\n".into();
    }
    let mut extern_result_str_fns = HashSet::new();
    let mut extern_c_fns = HashSet::new();
    for (_, m) in &program.modules {
        collect_extern_result_str_fns(m, &mut extern_result_str_fns);
        for ecf in &m.extern_c_fns {
            extern_c_fns.insert(ecf.name.clone());
        }
    }
    collect_extern_result_str_fns(&program.entry, &mut extern_result_str_fns);
    for ecf in &program.entry.extern_c_fns {
        extern_c_fns.insert(ecf.name.clone());
    }

    let uses_game = program.uses_game();
    let mut state_names = HashSet::new();
    for st in &program.entry.states {
        state_names.insert(st.name.clone());
    }
    let mut cg = Codegen {
        out: String::new(),
        scopes: Vec::new(),
        state_names,
        extern_result_str_fns,
        extern_c_fns,
        uses_game,
    };
    cg.out.push_str(
        "#![allow(unused_variables, unused_mut, dead_code, unused_parens, clippy::all)]\n\n",
    );
    if program.entry.imports_std("json")
        || program.modules.iter().any(|(_, m)| m.imports_std("json"))
    {
        cg.out.push_str(crate::backend::DYRO_JSON_RUNTIME);
        cg.out.push('\n');
    }
    if program.entry.imports_std("auth")
        || program.modules.iter().any(|(_, m)| m.imports_std("auth"))
    {
        cg.out.push_str(crate::backend::server::DYRO_AUTH_RUNTIME);
        cg.out.push('\n');
    }
    if program.entry.imports_std("db")
        || program.modules.iter().any(|(_, m)| m.imports_std("db"))
    {
        cg.out.push_str(crate::backend::server::DYRO_DB_RUNTIME);
        cg.out.push('\n');
    }
    if program.entry.imports_std("sql")
        || program.modules.iter().any(|(_, m)| m.imports_std("sql"))
    {
        cg.out.push_str(crate::backend::server::DYRO_SQL_RUNTIME);
        cg.out.push('\n');
    }
    if program.entry.imports_std("http")
        || program.modules.iter().any(|(_, m)| m.imports_std("http"))
    {
        cg.out.push_str(crate::backend::server::DYRO_HTTP_RUNTIME);
        cg.out.push('\n');
    }
    if program.entry.imports_std("ue")
        || program.modules.iter().any(|(_, m)| m.imports_std("ue"))
    {
        cg.out.push_str(crate::backend::unreal::DYRO_UE_HOST_RUNTIME);
        cg.out.push('\n');
    }
    if !program.entry.states.is_empty() {
        cg.out.push_str("struct __DyroState {\n");
        for st in &program.entry.states {
            cg.out.push_str(&format!(
                "    pub {}: {},\n",
                st.name,
                Codegen::rust_type(&st.ty)
            ));
        }
        cg.out.push_str("}\nimpl __DyroState {\n    fn new() -> Self {\n        Self {\n");
        for st in &program.entry.states {
            cg.out.push_str(&format!("            {}: ", st.name));
            cg.emit_expr(&st.init);
            cg.out.push_str(",\n");
        }
        cg.out.push_str("        }\n    }\n}\n");
        cg.out.push_str("static __DYRO_STATE_CELL: std::sync::OnceLock<std::sync::Mutex<__DyroState>> = std::sync::OnceLock::new();\n");
        cg.out.push_str("fn __dyro_state() -> &'static std::sync::Mutex<__DyroState> {\n    __DYRO_STATE_CELL.get_or_init(|| std::sync::Mutex::new(__DyroState::new()))\n}\n\n");
    }

    if uses_game {
        cg.out.push_str("fn __dyro_key_down(key: &str) -> bool {\n");
        cg.out.push_str("    use macroquad::prelude::{is_key_down, KeyCode};\n");
        cg.out.push_str("    match key {\n");
        cg.out.push_str("        \"left\" => is_key_down(KeyCode::Left),\n");
        cg.out.push_str("        \"right\" => is_key_down(KeyCode::Right),\n");
        cg.out.push_str("        \"up\" => is_key_down(KeyCode::Up),\n");
        cg.out.push_str("        \"down\" => is_key_down(KeyCode::Down),\n");
        cg.out.push_str("        \"w\" => is_key_down(KeyCode::W),\n");
        cg.out.push_str("        \"a\" => is_key_down(KeyCode::A),\n");
        cg.out.push_str("        \"s\" => is_key_down(KeyCode::S),\n");
        cg.out.push_str("        \"d\" => is_key_down(KeyCode::D),\n");
        cg.out.push_str("        \"space\" => is_key_down(KeyCode::Space),\n");
        cg.out.push_str("        \"escape\" => is_key_down(KeyCode::Escape),\n");
        cg.out.push_str("        _ => false,\n");
        cg.out.push_str("    }\n");
        cg.out.push_str("}\n\n");
        cg.out.push_str("fn __dyro_key_pressed(key: &str) -> bool {\n");
        cg.out.push_str("    use macroquad::prelude::{is_key_pressed, KeyCode};\n");
        cg.out.push_str("    match key {\n");
        cg.out.push_str("        \"left\" => is_key_pressed(KeyCode::Left),\n");
        cg.out.push_str("        \"right\" => is_key_pressed(KeyCode::Right),\n");
        cg.out.push_str("        \"up\" => is_key_pressed(KeyCode::Up),\n");
        cg.out.push_str("        \"down\" => is_key_pressed(KeyCode::Down),\n");
        cg.out.push_str("        \"w\" => is_key_pressed(KeyCode::W),\n");
        cg.out.push_str("        \"a\" => is_key_pressed(KeyCode::A),\n");
        cg.out.push_str("        \"s\" => is_key_pressed(KeyCode::S),\n");
        cg.out.push_str("        \"d\" => is_key_pressed(KeyCode::D),\n");
        cg.out.push_str("        \"space\" => is_key_pressed(KeyCode::Space),\n");
        cg.out.push_str("        \"escape\" => is_key_pressed(KeyCode::Escape),\n");
        cg.out.push_str("        _ => false,\n");
        cg.out.push_str("    }\n");
        cg.out.push_str("}\n\n");
        cg.out.push_str("fn __dyro_mouse_down(btn: &str) -> bool {\n");
        cg.out.push_str("    use macroquad::prelude::{is_mouse_button_down, MouseButton};\n");
        cg.out.push_str("    match btn {\n");
        cg.out.push_str("        \"left\" => is_mouse_button_down(MouseButton::Left),\n");
        cg.out.push_str("        \"right\" => is_mouse_button_down(MouseButton::Right),\n");
        cg.out.push_str("        \"middle\" => is_mouse_button_down(MouseButton::Middle),\n");
        cg.out.push_str("        _ => false,\n");
        cg.out.push_str("    }\n");
        cg.out.push_str("}\n\n");
    }

    for (mod_name, m) in &program.modules {
        cg.out.push_str(&format!("pub mod {} {{\n", mod_name));
        cg.emit_module_items(m, 1, true);
        cg.out.push_str("}\n\n");
    }

    cg.emit_module_items(&program.entry, 0, false);
    cg.out
}

fn collect_extern_result_str_fns(m: &Module, out: &mut HashSet<String>) {
    for ef in &m.extern_fns {
        if let Type::Result(_, err_ty) = &ef.ret_type {
            if **err_ty == Type::Str {
                out.insert(ef.path.join("::"));
            }
        }
    }
}

pub fn compile_to_native(rs_code: &str, out_path: &Path) -> Result<(), String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_rs = std::env::temp_dir().join(format!(
        "dyro_build_{}_{}.rs",
        std::process::id(),
        nanos
    ));
    fs::write(&temp_rs, rs_code)
        .map_err(|e| format!("failed to write temporary Rust file: {}", e))?;

    let output = Command::new("rustc")
        .arg("-C")
        .arg("opt-level=3")
        .arg(&temp_rs)
        .arg("-o")
        .arg(out_path)
        .output()
        .map_err(|e| format!("failed to invoke rustc: {}", e))?;

    let _ = fs::remove_file(&temp_rs);

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("rustc compilation failed:\n{}", stderr))
    }
}

struct Codegen {
    out: String,
    scopes: Vec<HashMap<String, (BindingMode, Type)>>,
    state_names: HashSet<String>,
    extern_result_str_fns: HashSet<String>,
    extern_c_fns: HashSet<String>,
    uses_game: bool,
}

impl Codegen {
    fn emit_module_items(&mut self, module: &Module, base_indent: usize, is_pub: bool) {
        for ecf in &module.extern_c_fns {
            if let Some(lib) = &ecf.lib {
                self.indent(base_indent);
                self.out.push_str(&format!("#[link(name = {:?})]\n", lib));
            }
            self.indent(base_indent);
            self.out.push_str("extern \"C\" {\n");
            self.indent(base_indent + 1);
            self.out.push_str(&format!("fn {}(", ecf.name));
            for (i, p) in ecf.params.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                self.out
                    .push_str(&format!("{}: {}", p.name, Self::rust_type(&p.ty)));
            }
            self.out.push(')');
            if ecf.ret_type != Type::Void {
                self.out
                    .push_str(&format!(" -> {}", Self::rust_type(&ecf.ret_type)));
            }
            self.out.push_str(";\n");
            self.indent(base_indent);
            self.out.push_str("}\n\n");
        }
        for s in &module.structs {
            self.emit_struct(s, base_indent, is_pub);
            self.out.push('\n');
        }
        for e in &module.enums {
            self.emit_enum(e, base_indent, is_pub);
            self.out.push('\n');
        }
        for f in &module.functions {
            self.emit_fn(f, base_indent, is_pub);
            self.out.push('\n');
        }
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

    fn type_param_is_map_key_in_type(tp: &str, ty: &Type) -> bool {
        match ty {
            Type::Map(k, v) => {
                matches!(k.as_ref(), Type::TypeParam(n) if n == tp)
                    || Self::type_param_is_map_key_in_type(tp, k)
                    || Self::type_param_is_map_key_in_type(tp, v)
            }
            Type::List(t) | Type::Option(t) => Self::type_param_is_map_key_in_type(tp, t),
            Type::Result(a, b) => {
                Self::type_param_is_map_key_in_type(tp, a)
                    || Self::type_param_is_map_key_in_type(tp, b)
            }
            Type::GenericStruct(_, args) => args
                .iter()
                .any(|a| Self::type_param_is_map_key_in_type(tp, a)),
            _ => false,
        }
    }

    fn format_type_params(type_params: &[String], map_key_params: &HashSet<String>) -> String {
        if type_params.is_empty() {
            return String::new();
        }
        let parts: Vec<String> = type_params
            .iter()
            .map(|tp| {
                if map_key_params.contains(tp) {
                    format!("{}: Clone + std::fmt::Debug + PartialEq + Eq + std::hash::Hash", tp)
                } else {
                    format!("{}: Clone + std::fmt::Debug + PartialEq", tp)
                }
            })
            .collect();
        format!("<{}>", parts.join(", "))
    }

    fn emit_struct(&mut self, s: &StructDecl, level: usize, is_pub: bool) {
        let vis = if is_pub { "pub " } else { "" };
        let mut map_keys = HashSet::new();
        for tp in &s.type_params {
            if s.fields
                .iter()
                .any(|f| Self::type_param_is_map_key_in_type(tp, &f.ty))
            {
                map_keys.insert(tp.clone());
            }
        }
        self.indent(level);
        self.out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
        self.indent(level);
        self.out.push_str(&format!(
            "{}struct {}{} {{\n",
            vis,
            s.name,
            Self::format_type_params(&s.type_params, &map_keys)
        ));
        for f in &s.fields {
            self.indent(level + 1);
            self.out
                .push_str(&format!("pub {}: {},\n", f.name, Self::rust_type(&f.ty)));
        }
        self.indent(level);
        self.out.push_str("}\n");
    }

    fn emit_enum(&mut self, e: &EnumDecl, level: usize, is_pub: bool) {
        let vis = if is_pub { "pub " } else { "" };
        self.indent(level);
        self.out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
        self.indent(level);
        self.out.push_str(&format!("{}enum {} {{\n", vis, e.name));
        for v in &e.variants {
            self.indent(level + 1);
            if v.fields.is_empty() {
                self.out.push_str(&format!("{},\n", v.name));
            } else {
                let fts: Vec<String> = v.fields.iter().map(Self::rust_type).collect();
                self.out.push_str(&format!("{}({}),\n", v.name, fts.join(", ")));
            }
        }
        self.indent(level);
        self.out.push_str("}\n");
    }

    fn emit_fn(&mut self, f: &FnDecl, level: usize, is_pub: bool) {
        let vis = if is_pub { "pub " } else { "" };
        self.scopes.push(HashMap::new());
        if f.name == "main" && f.is_async && !is_pub {
            self.indent(level);
            if self.uses_game {
                self.out.push_str("#[macroquad::main(\"Dyro Game\")]\n");
            } else {
                self.out.push_str("#[tokio::main]\n");
            }
        }
        self.indent(level);
        let async_kw = if f.is_async { "async " } else { "" };
        let mut map_keys = HashSet::new();
        for tp in &f.type_params {
            if f.params
                .iter()
                .any(|p| Self::type_param_is_map_key_in_type(tp, &p.ty))
                || Self::type_param_is_map_key_in_type(tp, &f.ret_type)
            {
                map_keys.insert(tp.clone());
            }
        }
        self.out.push_str(&format!(
            "{}{}fn {}{}(",
            vis,
            async_kw,
            f.name,
            Self::format_type_params(&f.type_params, &map_keys)
        ));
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
            self.emit_stmt(stmt, level + 1);
        }
        self.indent(level);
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
                        if self.lookup(name).is_none() && self.state_names.contains(name) {
                            self.out.push_str("{ let __val = ");
                            self.emit_expr(value);
                            self.out.push_str(&format!(
                                "; __dyro_state().lock().unwrap().{} {} __val; }}\n",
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
            Stmt::Match {
                scrutinee,
                scrutinee_mode,
                arms,
            } => {
                self.indent(level);
                self.out.push_str("match ");
                if scrutinee.ty == Type::Str {
                    self.emit_expr_by_mode(scrutinee, PassMode::Ref);
                    self.out.push_str(".as_str()");
                } else {
                    self.emit_expr_by_mode(scrutinee, *scrutinee_mode);
                }
                self.out.push_str(" {\n");
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    self.indent(level + 1);
                    self.emit_pattern(&arm.pattern, *scrutinee_mode);
                    self.out.push_str(" => {\n");
                    for s in &arm.body {
                        self.emit_stmt(s, level + 2);
                    }
                    self.indent(level + 1);
                    self.out.push_str("}\n");
                    self.scopes.pop();
                }
                self.indent(level);
                self.out.push_str("}\n");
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
        }
    }

    fn emit_pattern(&mut self, pat: &Pattern, scrutinee: PassMode) {
        // Rust infers borrowed bindings for borrowed scrutinees only.
        let prefix = |mode: PassMode| match (scrutinee, mode) {
            (PassMode::Own, PassMode::Ref) => "ref ",
            (PassMode::Own, PassMode::MutRef) => "ref mut ",
            _ => "",
        };
        match pat {
            Pattern::Wildcard => self.out.push('_'),
            Pattern::None => self.out.push_str("None"),
            Pattern::Some { var, mode, ty } => {
                self.out.push_str(&format!("Some({}{})", prefix(*mode), var));
                let bmode = match mode {
                    PassMode::Ref => BindingMode::Ref,
                    PassMode::MutRef => BindingMode::MutRef,
                    PassMode::Own => BindingMode::Value,
                };
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(var.clone(), (bmode, ty.clone()));
            }
            Pattern::Ok { var, mode, ty } => {
                self.out.push_str(&format!("Ok({}{})", prefix(*mode), var));
                let bmode = match mode {
                    PassMode::Ref => BindingMode::Ref,
                    PassMode::MutRef => BindingMode::MutRef,
                    PassMode::Own => BindingMode::Value,
                };
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(var.clone(), (bmode, ty.clone()));
            }
            Pattern::Err { var, mode, ty } => {
                self.out.push_str(&format!("Err({}{})", prefix(*mode), var));
                let bmode = match mode {
                    PassMode::Ref => BindingMode::Ref,
                    PassMode::MutRef => BindingMode::MutRef,
                    PassMode::Own => BindingMode::Value,
                };
                self.scopes
                    .last_mut()
                    .unwrap()
                    .insert(var.clone(), (bmode, ty.clone()));
            }
            Pattern::EnumVariant {
                enum_name,
                variant,
                bindings,
            } => {
                self.out.push_str(&format!("{}::{}", enum_name, variant));
                if !bindings.is_empty() {
                    self.out.push('(');
                    for (i, (bname, bmode, bty)) in bindings.iter().enumerate() {
                        if i > 0 {
                            self.out.push_str(", ");
                        }
                        self.out.push_str(prefix(*bmode));
                        self.out.push_str(bname);
                        let bm = match bmode {
                            PassMode::Ref => BindingMode::Ref,
                            PassMode::MutRef => BindingMode::MutRef,
                            PassMode::Own => BindingMode::Value,
                        };
                        self.scopes
                            .last_mut()
                            .unwrap()
                            .insert(bname.clone(), (bm, bty.clone()));
                    }
                    self.out.push(')');
                }
            }
            Pattern::IntLit(v) => self.out.push_str(&format!("{}i64", v)),
            Pattern::BoolLit(b) => self.out.push_str(if *b { "true" } else { "false" }),
            Pattern::StrLit(s) => self.out.push_str(&format!("{:?}", s)),
        }
    }

    fn emit_expr_by_mode(&mut self, expr: &TypedExpr, mode: PassMode) {
        match mode {
            PassMode::Own => self.emit_expr(expr),
            PassMode::Ref => {
                if let ExprKind::Var(name) = &expr.kind {
                    match self.lookup(name) {
                        Some((BindingMode::Ref, _)) => self.out.push_str(name),
                        Some((BindingMode::MutRef, _)) => {
                            self.out.push_str(&format!("(&*{})", name))
                        }
                        _ => self.out.push_str(&format!("(&{})", name)),
                    }
                } else {
                    self.out.push_str("(&(");
                    self.emit_expr(expr);
                    self.out.push_str("))");
                }
            }
            PassMode::MutRef => {
                if let ExprKind::Var(name) = &expr.kind {
                    match self.lookup(name) {
                        Some((BindingMode::MutRef, _)) => {
                            self.out.push_str(&format!("(&mut *{})", name))
                        }
                        _ => self.out.push_str(&format!("(&mut {})", name)),
                    }
                } else {
                    self.out.push_str("(&mut (");
                    self.emit_expr(expr);
                    self.out.push_str("))");
                }
            }
        }
    }

    fn emit_call_arg(&mut self, arg: &CallArg) {
        self.emit_expr_by_mode(&arg.expr, arg.mode);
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
                if let Some((bmode, ty)) = self.lookup(name) {
                    if bmode == BindingMode::State {
                        self.out.push_str(&format!("__dyro_state().lock().unwrap().{}.clone()", name));
                    } else if bmode != BindingMode::Value && ty.is_copy() {
                        self.out.push_str(&format!("(*{})", name));
                    } else {
                        self.out.push_str(name);
                    }
                } else if self.state_names.contains(name) {
                    self.out.push_str(&format!("__dyro_state().lock().unwrap().{}.clone()", name));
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
            ExprKind::Call {
                callee,
                type_args,
                args,
            } => {
                if callee == "assert" && args.len() == 1 {
                    self.out.push_str("assert!(");
                    self.emit_call_arg(&args[0]);
                    self.out.push(')');
                    return;
                }
                if callee == "assert_eq" && args.len() == 2 {
                    self.out.push_str("assert_eq!(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(", ");
                    self.emit_call_arg(&args[1]);
                    self.out.push(')');
                    return;
                }
                if callee == "print" && args.len() == 1 {
                    let arg = &args[0];
                    if matches!(
                        arg.expr.ty,
                        Type::List(_)
                            | Type::Map(_, _)
                            | Type::Struct(_)
                            | Type::GenericStruct(_, _)
                            | Type::Enum(_)
                            | Type::Option(_)
                            | Type::Result(_, _)
                            | Type::TypeParam(_)
                    ) {
                        self.out.push_str("println!(\"{:?}\", ");
                    } else {
                        self.out.push_str("println!(\"{}\", ");
                    }
                    self.emit_call_arg(arg);
                    self.out.push(')');
                    return;
                }
                if callee == "len" && args.len() == 1 {
                    self.out.push('(');
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(".len() as i64)");
                    return;
                }
                if callee == "push" && args.len() == 2 {
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(".push(");
                    self.emit_call_arg(&args[1]);
                    self.out.push(')');
                    return;
                }
                // Built-in std::fs & std::env lowering
                if callee == "std::fs::read_to_string" && args.len() == 1 {
                    self.out.push_str("std::fs::read_to_string(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").map_err(|e| e.to_string())");
                    return;
                }
                if callee == "std::fs::write" && args.len() == 2 {
                    self.out.push_str("std::fs::write(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(", ");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(").map_err(|e| e.to_string())");
                    return;
                }
                if callee == "std::fs::exists" && args.len() == 1 {
                    self.out.push_str("std::path::Path::new(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").exists()");
                    return;
                }
                if callee == "std::fs::remove_file" && args.len() == 1 {
                    self.out.push_str("std::fs::remove_file(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").map_err(|e| e.to_string())");
                    return;
                }
                if callee == "std::fs::append" && args.len() == 2 {
                    self.out.push_str("std::fs::OpenOptions::new().create(true).append(true).open(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").and_then(|mut __f| std::io::Write::write_all(&mut __f, (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(").as_bytes())).map_err(|e| e.to_string())");
                    return;
                }
                if callee == "std::fs::is_dir" && args.len() == 1 {
                    self.out.push_str("std::path::Path::new(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").is_dir()");
                    return;
                }
                if callee == "std::fs::create_dir_all" && args.len() == 1 {
                    self.out.push_str("std::fs::create_dir_all(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").map_err(|e| e.to_string())");
                    return;
                }
                if callee == "std::fs::read_dir" && args.len() == 1 {
                    self.out.push_str("std::fs::read_dir(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").map(|__rd| __rd.filter_map(|__e| __e.ok().map(|__x| __x.file_name().to_string_lossy().to_string())).collect::<Vec<String>>()).map_err(|e| e.to_string())");
                    return;
                }
                if callee == "std::env::args" && args.is_empty() {
                    self.out.push_str("std::env::args().collect::<Vec<String>>()");
                    return;
                }
                if callee == "std::env::var" && args.len() == 1 {
                    self.out.push_str("std::env::var(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").ok()");
                    return;
                }
                if callee == "std::env::current_dir" && args.is_empty() {
                    self.out.push_str("std::env::current_dir().map(|__p| __p.to_string_lossy().to_string()).map_err(|e| e.to_string())");
                    return;
                }
                if callee == "std::env::set_var" && args.len() == 2 {
                    self.out.push_str("unsafe { std::env::set_var(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(", ");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") }");
                    return;
                }
                if callee.starts_with("std::math::") {
                    let mfn = &callee["std::math::".len()..];
                    match mfn {
                        "sqrt" | "abs" | "sin" | "cos" | "floor" | "ceil" if args.len() == 1 => {
                            self.out.push('(');
                            self.emit_call_arg(&args[0]);
                            self.out.push_str(&format!(").{}()", mfn));
                            return;
                        }
                        "pow" if args.len() == 2 => {
                            self.out.push('(');
                            self.emit_call_arg(&args[0]);
                            self.out.push_str(").powf(");
                            self.emit_call_arg(&args[1]);
                            self.out.push(')');
                            return;
                        }
                        "min" | "max" if args.len() == 2 => {
                            self.out.push('(');
                            self.emit_call_arg(&args[0]);
                            self.out.push_str(&format!(").{}(", mfn));
                            self.emit_call_arg(&args[1]);
                            self.out.push(')');
                            return;
                        }
                        _ => {}
                    }
                }
                if let Some(jfn) = callee.strip_prefix("std::json::") {
                    if args.len() == 2 {
                        self.out.push_str(&format!("__dyro_json::{}(", jfn));
                        self.emit_call_arg(&args[0]);
                        self.out.push_str(", ");
                        self.emit_call_arg(&args[1]);
                        self.out.push(')');
                        return;
                    }
                }
                if let Some(afn) = callee.strip_prefix("std::auth::") {
                    self.out.push_str(&format!("__dyro_auth::{}(", afn));
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.emit_call_arg(a);
                    }
                    self.out.push(')');
                    return;
                }
                if let Some(sfn) = callee.strip_prefix("std::sql::") {
                    self.out.push_str(&format!("__dyro_sql::{}(", sfn));
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.emit_call_arg(a);
                    }
                    self.out.push(')');
                    return;
                }
                if let Some(dfn) = callee.strip_prefix("std::db::") {
                    self.out.push_str(&format!("__dyro_db::{}(", dfn));
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.emit_call_arg(a);
                    }
                    self.out.push(')');
                    return;
                }
                if let Some(ufn) = callee.strip_prefix("std::ue::") {
                    self.out.push_str(&format!("__dyro_ue::{}(", ufn));
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.emit_call_arg(a);
                    }
                    self.out.push(')');
                    return;
                }
                if let Some(hfn) = callee.strip_prefix("std::http::") {
                    self.out.push_str(&format!("__dyro_http::{}(", hfn));
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 { self.out.push_str(", "); }
                        self.emit_call_arg(a);
                    }
                    self.out.push(')');
                    return;
                }
                if callee == "std::time::now_ms" && args.is_empty() {
                    self.out.push_str("(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|__d| __d.as_millis() as i64).unwrap_or(0))");
                    return;
                }
                if callee == "std::time::sleep_ms" && args.len() == 1 {
                    self.out.push_str("std::thread::sleep(std::time::Duration::from_millis((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(") as u64))");
                    return;
                }
                // Built-in `game::*` (macroquad) lowering
                if callee == "game::next_frame" && args.is_empty() {
                    self.out.push_str("macroquad::prelude::next_frame()");
                    return;
                }
                if callee == "game::delta_time" && args.is_empty() {
                    self.out.push_str("(macroquad::prelude::get_frame_time() as f64)");
                    return;
                }
                if callee == "game::screen_width" && args.is_empty() {
                    self.out.push_str("(macroquad::prelude::screen_width() as f64)");
                    return;
                }
                if callee == "game::screen_height" && args.is_empty() {
                    self.out.push_str("(macroquad::prelude::screen_height() as f64)");
                    return;
                }
                if callee == "game::clear" && args.len() == 3 {
                    self.out.push_str("macroquad::prelude::clear_background(macroquad::prelude::Color::new((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[2]);
                    self.out.push_str(") as f32, 1.0))");
                    return;
                }
                if callee == "game::draw_rect" && args.len() == 7 {
                    self.out.push_str("macroquad::prelude::draw_rectangle((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[2]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[3]);
                    self.out.push_str(") as f32, macroquad::prelude::Color::new((");
                    self.emit_call_arg(&args[4]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[5]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[6]);
                    self.out.push_str(") as f32, 1.0))");
                    return;
                }
                if callee == "game::draw_circle" && args.len() == 6 {
                    self.out.push_str("macroquad::prelude::draw_circle((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[2]);
                    self.out.push_str(") as f32, macroquad::prelude::Color::new((");
                    self.emit_call_arg(&args[3]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[4]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[5]);
                    self.out.push_str(") as f32, 1.0))");
                    return;
                }
                if callee == "game::draw_text" && args.len() == 7 {
                    self.out.push_str("macroquad::prelude::draw_text((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str(), (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[2]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[3]);
                    self.out.push_str(") as f32, macroquad::prelude::Color::new((");
                    self.emit_call_arg(&args[4]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[5]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[6]);
                    self.out.push_str(") as f32, 1.0))");
                    return;
                }
                if callee == "game::draw_int" && args.len() == 7 {
                    self.out.push_str("macroquad::prelude::draw_text(&format!(\"{}\", ");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("), (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[2]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[3]);
                    self.out.push_str(") as f32, macroquad::prelude::Color::new((");
                    self.emit_call_arg(&args[4]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[5]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[6]);
                    self.out.push_str(") as f32, 1.0))");
                    return;
                }
                if callee == "game::key_down" && args.len() == 1 {
                    self.out.push_str("__dyro_key_down((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str())");
                    return;
                }
                if callee == "game::key_pressed" && args.len() == 1 {
                    self.out.push_str("__dyro_key_pressed((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str())");
                    return;
                }
                if callee == "game::mouse_x" && args.is_empty() {
                    self.out.push_str("(macroquad::prelude::mouse_position().0 as f64)");
                    return;
                }
                if callee == "game::mouse_y" && args.is_empty() {
                    self.out.push_str("(macroquad::prelude::mouse_position().1 as f64)");
                    return;
                }
                if callee == "game::mouse_down" && args.len() == 1 {
                    self.out.push_str("__dyro_mouse_down((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str())");
                    return;
                }
                if callee == "game::fps" && args.is_empty() {
                    self.out.push_str("(macroquad::prelude::get_fps() as i64)");
                    return;
                }
                if callee == "game::draw_line" && args.len() == 8 {
                    self.out.push_str("macroquad::prelude::draw_line((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[2]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[3]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[4]);
                    self.out.push_str(") as f32, macroquad::prelude::Color::new((");
                    self.emit_call_arg(&args[5]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[6]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[7]);
                    self.out.push_str(") as f32, 1.0))");
                    return;
                }
                if callee == "game::rand_range" && args.len() == 2 {
                    self.out.push_str("(macroquad::rand::gen_range((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(") as f32, (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(") as f32) as f64)");
                    return;
                }

                let is_extern_c = self.extern_c_fns.contains(callee);
                let needs_map_err = self.extern_result_str_fns.contains(callee);
                if is_extern_c {
                    self.out.push_str("unsafe { ");
                }
                if needs_map_err {
                    self.out.push('(');
                }
                self.out.push_str(callee);
                if !type_args.is_empty() {
                    let rargs: Vec<String> = type_args.iter().map(Self::rust_type).collect();
                    self.out.push_str(&format!("::<{}>", rargs.join(", ")));
                }
                self.out.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    self.emit_call_arg(a);
                }
                self.out.push(')');
                if needs_map_err {
                    self.out.push_str(").map_err(|e| e.to_string())");
                }
                if is_extern_c {
                    self.out.push_str(" }");
                }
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
            ExprKind::MethodCall {
                receiver,
                method,
                args,
            } => {
                self.emit_method_call(receiver, method, args);
            }
            ExprKind::MapLit(entries) => {
                if entries.is_empty() {
                    self.out.push_str("std::collections::HashMap::new()");
                } else {
                    self.out.push_str("{ let mut __m = std::collections::HashMap::new(); ");
                    for (k, v) in entries {
                        self.out.push_str("__m.insert(");
                        self.emit_expr(k);
                        self.out.push_str(", ");
                        self.emit_expr(v);
                        self.out.push_str("); ");
                    }
                    self.out.push_str("__m }");
                }
            }
            ExprKind::Closure {
                params,
                ret_type,
                body,
                ..
            } => {
                self.scopes.push(HashMap::new());
                // Synchronous list callbacks may borrow their environment.
                self.out.push('|');
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    let rty = Self::rust_type(&p.ty);
                    let (bmode, pstr) = match p.mode {
                        PassMode::Own => (BindingMode::Value, format!("{}: {}", p.name, rty)),
                        PassMode::Ref => (BindingMode::Ref, format!("{}: &{}", p.name, rty)),
                        PassMode::MutRef => (BindingMode::MutRef, format!("{}: &mut {}", p.name, rty)),
                    };
                    self.out.push_str(&pstr);
                    self.scopes
                        .last_mut()
                        .unwrap()
                        .insert(p.name.clone(), (bmode, p.ty.clone()));
                }
                self.out.push_str(&format!("| -> {} {{ ", Self::rust_type(ret_type)));
                for s in body {
                    self.emit_stmt(s, 0);
                }
                self.out.push('}');
                self.scopes.pop();
            }
            ExprKind::Index { list, index } => {
                if matches!(list.ty, Type::Map(_, _)) {
                    self.out.push('(');
                    self.emit_expr(list);
                    self.out.push('[');
                    self.emit_expr_by_mode(index, PassMode::Ref);
                    self.out.push(']');
                    if !expr.ty.is_copy() {
                        self.out.push_str(".clone()");
                    }
                    self.out.push(')');
                } else {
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
            }
            ExprKind::FieldAccess { object, field } => {
                self.out.push('(');
                self.emit_expr(object);
                self.out.push('.');
                self.out.push_str(field);
                self.out.push(')');
            }
            ExprKind::StructLit {
                name,
                type_args,
                fields,
            } => {
                self.out.push_str(name);
                if !type_args.is_empty() {
                    let rargs: Vec<String> = type_args.iter().map(Self::rust_type).collect();
                    self.out.push_str(&format!("::<{}>", rargs.join(", ")));
                }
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

    fn emit_method_call(&mut self, receiver: &TypedExpr, method: &str, args: &[CallArg]) {
        match &receiver.ty {
            Type::Str => match method {
                "len" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".len() as i64)");
                }
                "trim" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".trim().to_string())");
                }
                "to_upper" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".to_uppercase())");
                }
                "to_lower" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".to_lowercase())");
                }
                "parse_int" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".trim().parse::<i64>().map_err(|e| e.to_string()))");
                }
                "split" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".split((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str()).map(|__s| __s.to_string()).collect::<Vec<String>>())");
                }
                "contains" | "starts_with" | "ends_with" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(&format!(".{}((", method));
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str()))");
                }
                "replace" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".replace((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str(), (");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str(").as_str()))");
                }
                _ => {}
            },
            Type::List(_) => match method {
                "len" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".len() as i64)");
                }
                "push" => {
                    self.emit_expr(receiver);
                    self.out.push_str(".push(");
                    self.emit_call_arg(&args[0]);
                    self.out.push(')');
                }
                "pop" => {
                    self.emit_expr(receiver);
                    self.out.push_str(".pop()");
                }
                "contains" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".contains(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("))");
                }
                "join" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".join((");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").as_str()))");
                }
                "map" => {
                    self.out.push_str("({ let __f = ");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("; (");
                    self.emit_expr(receiver);
                    self.out.push_str(").iter().map(|__x| __f(__x.clone())).collect::<Vec<_>>() })");
                }
                "filter" => {
                    self.out.push_str("({ let __f = ");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("; (");
                    self.emit_expr(receiver);
                    self.out.push_str(").iter().filter(|__x| __f((*__x).clone())).cloned().collect::<Vec<_>>() })");
                }
                "any" => {
                    self.out.push_str("({ let __f = ");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("; (");
                    self.emit_expr(receiver);
                    self.out.push_str(").iter().any(|__x| __f(__x.clone())) })");
                }
                "all" => {
                    self.out.push_str("({ let __f = ");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("; (");
                    self.emit_expr(receiver);
                    self.out.push_str(").iter().all(|__x| __f(__x.clone())) })");
                }
                _ => {}
            },
            Type::Map(_, _) => match method {
                "len" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".len() as i64)");
                }
                "get" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".get(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(").cloned())");
                }
                "insert" => {
                    self.out.push_str("{ let _ = ");
                    self.emit_expr(receiver);
                    self.out.push_str(".insert(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str(", ");
                    self.emit_call_arg(&args[1]);
                    self.out.push_str("); }");
                }
                "remove" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".remove(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("))");
                }
                "contains_key" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".contains_key(");
                    self.emit_call_arg(&args[0]);
                    self.out.push_str("))");
                }
                "keys" => {
                    self.out.push('(');
                    self.emit_expr(receiver);
                    self.out.push_str(".keys().cloned().collect::<Vec<_>>())");
                }
                _ => {}
            },
            _ => {}
        }
    }
}
