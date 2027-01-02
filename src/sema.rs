use std::collections::{HashMap, HashSet};

use crate::ast;
use crate::diag::{Diagnostic, Span};
use crate::ir::{
    self, AssignOp, BinOp, Effect, Mutability, OrderedFloat, PassMode, Type, UnaryOp,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    StrictDya,
    InferDyh,
}

#[derive(Debug, Clone)]
struct FnSig {
    #[allow(dead_code)]
    is_async: bool,
    type_params: Vec<String>,
    params: Vec<(String, PassMode, Type)>,
    ret_type: Type,
    effect: Effect,
}

#[derive(Debug, Clone)]
struct StructInfo {
    type_params: Vec<String>,
    fields: Vec<(String, Type)>,
}

#[derive(Debug, Clone)]
struct VarInfo {
    ty: Type,
    mutability: Mutability,
    pass_mode: PassMode,
    moved: bool,
}

pub fn check_dya(module: &ast::Module, file: Option<&str>) -> Result<ir::Module, Vec<Diagnostic>> {
    check_dya_with_imports(module, file, &HashMap::new())
}

pub fn lower_dyh(module: &ast::Module, file: Option<&str>) -> Result<ir::Module, Vec<Diagnostic>> {
    lower_dyh_with_imports(module, file, &HashMap::new())
}

pub fn check_dya_with_imports(
    module: &ast::Module,
    file: Option<&str>,
    imported: &HashMap<String, ir::Module>,
) -> Result<ir::Module, Vec<Diagnostic>> {
    analyze(module, Mode::StrictDya, file, imported)
}

pub fn lower_dyh_with_imports(
    module: &ast::Module,
    file: Option<&str>,
    imported: &HashMap<String, ir::Module>,
) -> Result<ir::Module, Vec<Diagnostic>> {
    analyze(module, Mode::InferDyh, file, imported)
}

fn analyze(
    module: &ast::Module,
    mode: Mode,
    file: Option<&str>,
    imported: &HashMap<String, ir::Module>,
) -> Result<ir::Module, Vec<Diagnostic>> {
    let mut analyzer = Analyzer {
        mode,
        file: file.map(|s| s.to_string()),
        structs: HashMap::new(),
        enums: HashMap::new(),
        fns: HashMap::new(),
        views: HashMap::new(),
        states: HashMap::new(),
        active_type_params: HashSet::new(),
        imported_std: HashSet::new(),
        imported_game: false,
        diags: Vec::new(),
    };
    let ir_mod = analyzer.analyze_module(module, imported);
    if analyzer.diags.is_empty() {
        Ok(ir_mod)
    } else {
        Err(analyzer.diags)
    }
}

struct Analyzer {
    mode: Mode,
    file: Option<String>,
    structs: HashMap<String, StructInfo>,
    enums: HashMap<String, Vec<(String, Vec<Type>)>>,
    fns: HashMap<String, FnSig>,
    views: HashMap<String, Vec<ir::Param>>,
    states: HashMap<String, Type>,
    active_type_params: HashSet<String>,
    imported_std: HashSet<String>,
    imported_game: bool,
    diags: Vec<Diagnostic>,
}

impl Analyzer {
    fn error(&mut self, code: &str, msg: impl Into<String>, span: Span, hint: Option<&str>) {
        let mut d = Diagnostic::error(code, msg, span).with_file(self.file.as_deref());
        if let Some(h) = hint {
            d = d.with_hint(h);
        }
        self.diags.push(d);
    }

    fn resolve_type(&mut self, ty: &Type, span: Span) -> Type {
        match ty {
            Type::List(inner) => Type::List(Box::new(self.resolve_type(inner, span))),
            Type::Map(k, v) => {
                let rk = self.resolve_type(k, span);
                let rv = self.resolve_type(v, span);
                self.check_hashable_key(&rk, span);
                Type::Map(Box::new(rk), Box::new(rv))
            }
            Type::Option(inner) => Type::Option(Box::new(self.resolve_type(inner, span))),
            Type::Result(ok, err) => Type::Result(
                Box::new(self.resolve_type(ok, span)),
                Box::new(self.resolve_type(err, span)),
            ),
            Type::Struct(name) => {
                if self.active_type_params.contains(name) {
                    Type::TypeParam(name.clone())
                } else if self.structs.contains_key(name) {
                    Type::Struct(name.clone())
                } else if self.enums.contains_key(name) {
                    Type::Enum(name.clone())
                } else {
                    self.error("E0102", format!("undefined type `{}`", name), span, None);
                    Type::Struct(name.clone())
                }
            }
            Type::GenericStruct(name, args) => {
                let rargs: Vec<Type> = args.iter().map(|a| self.resolve_type(a, span)).collect();
                match self.structs.get(name) {
                    Some(info) => {
                        if info.type_params.len() != rargs.len() {
                            self.error(
                                "E0101",
                                format!(
                                    "struct `{}` expects {} type argument(s), got {}",
                                    name,
                                    info.type_params.len(),
                                    rargs.len()
                                ),
                                span,
                                None,
                            );
                        }
                    }
                    None => {
                        self.error("E0102", format!("undefined generic struct `{}`", name), span, None);
                    }
                }
                Type::GenericStruct(name.clone(), rargs)
            }
            Type::Enum(name) => {
                if !self.enums.contains_key(name) {
                    self.error("E0102", format!("undefined enum `{}`", name), span, None);
                }
                Type::Enum(name.clone())
            }
            other => other.clone(),
        }
    }

    fn check_hashable_key(&mut self, ty: &Type, span: Span) {
        if !matches!(ty, Type::Int | Type::Bool | Type::Str | Type::TypeParam(_)) {
            self.error(
                "E0101",
                format!("`Map` key type `{}` is not hashable (use `int`, `bool`, or `str`)", ty),
                span,
                None,
            );
        }
    }

    fn register_std_module(&mut self, std_mod: &str) {
        self.imported_std.insert(std_mod.to_string());
        let mk = |params: Vec<(&str, PassMode, Type)>, ret_type: Type, effect: Effect| FnSig {
            is_async: false,
            type_params: vec![],
            params: params
                .into_iter()
                .map(|(n, m, t)| (n.to_string(), m, t))
                .collect(),
            ret_type,
            effect,
        };
        match std_mod {
            "fs" => {
                self.fns.insert(
                    "std::fs::read_to_string".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Str), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::fs::write".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str), ("contents", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::fs::append".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str), ("contents", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::fs::exists".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str)], Type::Bool, Effect::Io),
                );
                self.fns.insert(
                    "std::fs::is_dir".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str)], Type::Bool, Effect::Io),
                );
                self.fns.insert(
                    "std::fs::remove_file".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::fs::create_dir_all".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::fs::read_dir".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::List(Box::new(Type::Str))), Box::new(Type::Str)), Effect::Io),
                );
            }
            "env" => {
                self.fns.insert(
                    "std::env::args".to_string(),
                    mk(vec![], Type::List(Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::env::var".to_string(),
                    mk(vec![("key", PassMode::Ref, Type::Str)], Type::Option(Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::env::current_dir".to_string(),
                    mk(vec![], Type::Result(Box::new(Type::Str), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::env::set_var".to_string(),
                    mk(vec![("key", PassMode::Ref, Type::Str), ("val", PassMode::Ref, Type::Str)], Type::Void, Effect::Io),
                );
            }
            "math" => {
                for name in ["sqrt", "abs", "sin", "cos", "floor", "ceil"] {
                    self.fns.insert(
                        format!("std::math::{}", name),
                        mk(vec![("x", PassMode::Own, Type::Float)], Type::Float, Effect::Pure),
                    );
                }
                for name in ["pow", "min", "max"] {
                    self.fns.insert(
                        format!("std::math::{}", name),
                        mk(vec![("a", PassMode::Own, Type::Float), ("b", PassMode::Own, Type::Float)], Type::Float, Effect::Pure),
                    );
                }
            }
            "time" => {
                self.fns.insert(
                    "std::time::now_ms".to_string(),
                    mk(vec![], Type::Int, Effect::Io),
                );
                self.fns.insert(
                    "std::time::sleep_ms".to_string(),
                    mk(vec![("ms", PassMode::Own, Type::Int)], Type::Void, Effect::Io),
                );
            }
            "sql" => {
                self.fns.insert(
                    "std::sql::open".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::sql::migrate".to_string(),
                    mk(vec![("version", PassMode::Own, Type::Int), ("sql", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Bool), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::sql::exec".to_string(),
                    mk(vec![("sql", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Int), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::sql::query_json".to_string(),
                    mk(vec![("sql", PassMode::Ref, Type::Str)], Type::Result(Box::new(Type::Str), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::sql::count".to_string(),
                    mk(vec![("table", PassMode::Ref, Type::Str)], Type::Int, Effect::Io),
                );
                self.fns.insert(
                    "std::sql::exec_params".to_string(),
                    mk(
                        vec![("sql", PassMode::Ref, Type::Str), ("params", PassMode::Ref, Type::List(Box::new(Type::Str)))],
                        Type::Result(Box::new(Type::Int), Box::new(Type::Str)),
                        Effect::Io,
                    ),
                );
                self.fns.insert(
                    "std::sql::query_params".to_string(),
                    mk(
                        vec![("sql", PassMode::Ref, Type::Str), ("params", PassMode::Ref, Type::List(Box::new(Type::Str)))],
                        Type::Result(Box::new(Type::Str), Box::new(Type::Str)),
                        Effect::Io,
                    ),
                );
                self.fns.insert(
                    "std::sql::begin".to_string(),
                    mk(vec![], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::sql::commit".to_string(),
                    mk(vec![], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
                self.fns.insert(
                    "std::sql::rollback".to_string(),
                    mk(vec![], Type::Result(Box::new(Type::Void), Box::new(Type::Str)), Effect::Io),
                );
            }
            "ue" => {
                self.fns.insert(
                    "std::ue::log".to_string(),
                    mk(vec![("msg", PassMode::Ref, Type::Str)], Type::Void, Effect::Io),
                );
                self.fns.insert(
                    "std::ue::hud_text".to_string(),
                    mk(vec![("msg", PassMode::Ref, Type::Str), ("seconds", PassMode::Own, Type::Float)], Type::Void, Effect::Io),
                );
                for n in [
                    "get_location_x", "get_location_y", "get_location_z",
                    "get_rotation_pitch", "get_rotation_yaw", "get_rotation_roll",
                ] {
                    self.fns.insert(format!("std::ue::{}", n), mk(vec![], Type::Float, Effect::Io));
                }
                self.fns.insert(
                    "std::ue::set_location".to_string(),
                    mk(vec![("x", PassMode::Own, Type::Float), ("y", PassMode::Own, Type::Float), ("z", PassMode::Own, Type::Float)], Type::Void, Effect::Io),
                );
                self.fns.insert(
                    "std::ue::add_offset".to_string(),
                    mk(vec![("dx", PassMode::Own, Type::Float), ("dy", PassMode::Own, Type::Float), ("dz", PassMode::Own, Type::Float)], Type::Void, Effect::Io),
                );
                self.fns.insert(
                    "std::ue::set_rotation".to_string(),
                    mk(vec![("pitch", PassMode::Own, Type::Float), ("yaw", PassMode::Own, Type::Float), ("roll", PassMode::Own, Type::Float)], Type::Void, Effect::Io),
                );
                self.fns.insert(
                    "std::ue::spawn_actor".to_string(),
                    mk(vec![("class_path", PassMode::Ref, Type::Str), ("x", PassMode::Own, Type::Float), ("y", PassMode::Own, Type::Float), ("z", PassMode::Own, Type::Float)], Type::Bool, Effect::Io),
                );
                self.fns.insert(
                    "std::ue::destroy_owner".to_string(),
                    mk(vec![], Type::Void, Effect::Io),
                );
                self.fns.insert(
                    "std::ue::line_trace".to_string(),
                    mk(
                        vec![
                            ("x1", PassMode::Own, Type::Float), ("y1", PassMode::Own, Type::Float), ("z1", PassMode::Own, Type::Float),
                            ("x2", PassMode::Own, Type::Float), ("y2", PassMode::Own, Type::Float), ("z2", PassMode::Own, Type::Float),
                        ],
                        Type::Bool,
                        Effect::Io,
                    ),
                );
                self.fns.insert(
                    "std::ue::apply_damage".to_string(),
                    mk(vec![("amount", PassMode::Own, Type::Float)], Type::Void, Effect::Io),
                );
                self.fns.insert(
                    "std::ue::is_server".to_string(),
                    mk(vec![], Type::Bool, Effect::Io),
                );
            }
            "http" => {
                let handler_ty = Type::Fn {
                    params: vec![Type::Str, Type::Str, Type::Str, Type::Str],
                    ret: Box::new(Type::Str),
                    effect: Effect::Io,
                };
                self.fns.insert(
                    "std::http::serve".to_string(),
                    mk(
                        vec![
                            ("port", PassMode::Own, Type::Int),
                            ("static_dir", PassMode::Ref, Type::Str),
                            ("handler", PassMode::Own, handler_ty),
                        ],
                        Type::Result(Box::new(Type::Void), Box::new(Type::Str)),
                        Effect::Io,
                    ),
                );
                self.fns.insert(
                    "std::http::json_ok".to_string(),
                    mk(vec![("body", PassMode::Ref, Type::Str)], Type::Str, Effect::Pure),
                );
                self.fns.insert(
                    "std::http::json_err".to_string(),
                    mk(
                        vec![("status", PassMode::Own, Type::Int), ("msg", PassMode::Ref, Type::Str)],
                        Type::Str,
                        Effect::Pure,
                    ),
                );
                self.fns.insert(
                    "std::http::html_ok".to_string(),
                    mk(vec![("body", PassMode::Ref, Type::Str)], Type::Str, Effect::Pure),
                );
                self.fns.insert(
                    "std::http::text_ok".to_string(),
                    mk(vec![("body", PassMode::Ref, Type::Str)], Type::Str, Effect::Pure),
                );
                self.fns.insert(
                    "std::http::query_param".to_string(),
                    mk(vec![("path", PassMode::Ref, Type::Str), ("key", PassMode::Ref, Type::Str)], Type::Str, Effect::Pure),
                );
                self.fns.insert(
                    "std::http::sse_push".to_string(),
                    mk(vec![("channel", PassMode::Ref, Type::Str), ("data", PassMode::Ref, Type::Str)], Type::Void, Effect::Io),
                );
            }
            "auth" => {
                self.fns.insert(
                    "std::auth::hash_password".to_string(),
                    mk(
                        vec![("password", PassMode::Ref, Type::Str), ("salt", PassMode::Ref, Type::Str)],
                        Type::Str,
                        Effect::Pure,
                    ),
                );
                self.fns.insert(
                    "std::auth::verify_password".to_string(),
                    mk(
                        vec![
                            ("password", PassMode::Ref, Type::Str),
                            ("salt", PassMode::Ref, Type::Str),
                            ("hash", PassMode::Ref, Type::Str),
                        ],
                        Type::Bool,
                        Effect::Pure,
                    ),
                );
                self.fns.insert(
                    "std::auth::sign_token".to_string(),
                    mk(
                        vec![("payload", PassMode::Ref, Type::Str), ("secret", PassMode::Ref, Type::Str)],
                        Type::Str,
                        Effect::Pure,
                    ),
                );
                self.fns.insert(
                    "std::auth::verify_token".to_string(),
                    mk(
                        vec![("token", PassMode::Ref, Type::Str), ("secret", PassMode::Ref, Type::Str)],
                        Type::Option(Box::new(Type::Str)),
                        Effect::Pure,
                    ),
                );
            }
            "db" => {
                self.fns.insert(
                    "std::db::open".to_string(),
                    mk(
                        vec![("path", PassMode::Ref, Type::Str)],
                        Type::Result(Box::new(Type::Void), Box::new(Type::Str)),
                        Effect::Io,
                    ),
                );
                self.fns.insert(
                    "std::db::get".to_string(),
                    mk(
                        vec![("key", PassMode::Ref, Type::Str)],
                        Type::Option(Box::new(Type::Str)),
                        Effect::Io,
                    ),
                );
                self.fns.insert(
                    "std::db::set".to_string(),
                    mk(
                        vec![("key", PassMode::Ref, Type::Str), ("val", PassMode::Ref, Type::Str)],
                        Type::Result(Box::new(Type::Void), Box::new(Type::Str)),
                        Effect::Io,
                    ),
                );
                self.fns.insert(
                    "std::db::delete".to_string(),
                    mk(vec![("key", PassMode::Ref, Type::Str)], Type::Bool, Effect::Io),
                );
                self.fns.insert(
                    "std::db::keys".to_string(),
                    mk(
                        vec![("prefix", PassMode::Ref, Type::Str)],
                        Type::List(Box::new(Type::Str)),
                        Effect::Io,
                    ),
                );
            }
            "json" => {
                self.fns.insert(
                    "std::json::get_str".to_string(),
                    mk(vec![("json", PassMode::Ref, Type::Str), ("path", PassMode::Ref, Type::Str)], Type::Option(Box::new(Type::Str)), Effect::Pure),
                );
                self.fns.insert(
                    "std::json::get_int".to_string(),
                    mk(vec![("json", PassMode::Ref, Type::Str), ("path", PassMode::Ref, Type::Str)], Type::Option(Box::new(Type::Int)), Effect::Pure),
                );
                self.fns.insert(
                    "std::json::get_float".to_string(),
                    mk(vec![("json", PassMode::Ref, Type::Str), ("path", PassMode::Ref, Type::Str)], Type::Option(Box::new(Type::Float)), Effect::Pure),
                );
                self.fns.insert(
                    "std::json::get_bool".to_string(),
                    mk(vec![("json", PassMode::Ref, Type::Str), ("path", PassMode::Ref, Type::Str)], Type::Option(Box::new(Type::Bool)), Effect::Pure),
                );
                self.fns.insert(
                    "std::json::array_len".to_string(),
                    mk(vec![("json", PassMode::Ref, Type::Str), ("path", PassMode::Ref, Type::Str)], Type::Int, Effect::Pure),
                );
            }
            "three" | "audio" | "web" => {
                for api in crate::media::bindings().iter().filter(|b| b.module == std_mod) {
                    self.fns.insert(api.path(), mk(api.params.clone(), api.result.clone(), Effect::Dom));
                }
                if std_mod == "web" {
                    self.fns.insert(
                        "std::web::log".to_string(),
                        mk(vec![("msg", PassMode::Ref, Type::Str)], Type::Void, Effect::Dom),
                    );
                    self.fns.insert(
                        "std::web::fetch_get".to_string(),
                        FnSig {
                            is_async: true,
                            type_params: vec![],
                            params: vec![("url".to_string(), PassMode::Ref, Type::Str)],
                            ret_type: Type::Result(Box::new(Type::Str), Box::new(Type::Str)),
                            effect: Effect::Async,
                        },
                    );
                    self.fns.insert(
                        "std::web::fetch_post".to_string(),
                        FnSig {
                            is_async: true,
                            type_params: vec![],
                            params: vec![
                                ("url".to_string(), PassMode::Ref, Type::Str),
                                ("body".to_string(), PassMode::Ref, Type::Str),
                                ("content_type".to_string(), PassMode::Ref, Type::Str),
                            ],
                            ret_type: Type::Result(Box::new(Type::Str), Box::new(Type::Str)),
                            effect: Effect::Async,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    fn register_game_module(&mut self) {
        self.imported_game = true;
        let f_own = |n: &str| (n.to_string(), PassMode::Own, Type::Float);
        let mut reg = |name: &str, is_async: bool, params: Vec<(String, PassMode, Type)>, ret_type: Type, effect: Effect| {
            self.fns.insert(
                name.to_string(),
                FnSig {
                    is_async,
                    type_params: vec![],
                    params,
                    ret_type,
                    effect,
                },
            );
        };
        reg("game::next_frame", true, vec![], Type::Void, Effect::Async);
        reg("game::delta_time", false, vec![], Type::Float, Effect::Pure);
        reg("game::screen_width", false, vec![], Type::Float, Effect::Pure);
        reg("game::screen_height", false, vec![], Type::Float, Effect::Pure);
        reg("game::fps", false, vec![], Type::Int, Effect::Pure);
        reg("game::mouse_x", false, vec![], Type::Float, Effect::Pure);
        reg("game::mouse_y", false, vec![], Type::Float, Effect::Pure);
        reg("game::mouse_down", false, vec![("btn".to_string(), PassMode::Ref, Type::Str)], Type::Bool, Effect::Pure);
        reg("game::clear", false, vec![f_own("r"), f_own("g"), f_own("b")], Type::Void, Effect::Io);
        reg("game::draw_rect", false, vec![f_own("x"), f_own("y"), f_own("w"), f_own("h"), f_own("r"), f_own("g"), f_own("b")], Type::Void, Effect::Io);
        reg("game::draw_circle", false, vec![f_own("x"), f_own("y"), f_own("radius"), f_own("r"), f_own("g"), f_own("b")], Type::Void, Effect::Io);
        reg("game::draw_line", false, vec![f_own("x1"), f_own("y1"), f_own("x2"), f_own("y2"), f_own("thickness"), f_own("r"), f_own("g"), f_own("b")], Type::Void, Effect::Io);
        reg("game::draw_text", false, vec![("msg".to_string(), PassMode::Ref, Type::Str), f_own("x"), f_own("y"), f_own("size"), f_own("r"), f_own("g"), f_own("b")], Type::Void, Effect::Io);
        reg("game::draw_int", false, vec![("val".to_string(), PassMode::Own, Type::Int), f_own("x"), f_own("y"), f_own("size"), f_own("r"), f_own("g"), f_own("b")], Type::Void, Effect::Io);
        reg("game::key_down", false, vec![("key".to_string(), PassMode::Ref, Type::Str)], Type::Bool, Effect::Pure);
        reg("game::key_pressed", false, vec![("key".to_string(), PassMode::Ref, Type::Str)], Type::Bool, Effect::Pure);
        reg("game::rand_range", false, vec![f_own("min"), f_own("max")], Type::Float, Effect::Io);
    }

    fn analyze_module(
        &mut self,
        module: &ast::Module,
        imported: &HashMap<String, ir::Module>,
    ) -> ir::Module {
        // Pass 0: register imports (virtual std::* and user modules)
        let mut ir_imports = Vec::new();
        for imp in &module.imports {
            if let Some(sub) = imp.standard_module() {
                if matches!(sub, "fs" | "env" | "math" | "time" | "json" | "http" | "auth" | "db" | "sql" | "ue" | "web" | "three" | "audio") {
                    self.register_std_module(sub);
                } else {
                    self.error(
                        "E0111",
                        format!("unknown standard library module `std::{}`", sub),
                        imp.span,
                        Some("available std modules: fs, env, math, time, web, three, audio"),
                    );
                }
            } else if imp.path.len() == 1 && imp.path[0] == "game" {
                self.register_game_module();
            } else if imp.path.len() == 1 {
                let mod_name = &imp.path[0];
                if let Some(dep) = imported.get(mod_name) {
                    for s in &dep.structs {
                        let qname = format!("{}::{}", mod_name, s.name);
                        let fields = s
                            .fields
                            .iter()
                            .map(|f| (f.name.clone(), f.ty.clone()))
                            .collect();
                        self.structs.insert(
                            qname,
                            StructInfo {
                                type_params: s.type_params.clone(),
                                fields,
                            },
                        );
                    }
                    for e in &dep.enums {
                        let qname = format!("{}::{}", mod_name, e.name);
                        let variants = e
                            .variants
                            .iter()
                            .map(|v| (v.name.clone(), v.fields.clone()))
                            .collect();
                        self.enums.insert(qname, variants);
                    }
                    for f in &dep.functions {
                        let qname = format!("{}::{}", mod_name, f.name);
                        self.fns.insert(
                            qname,
                            FnSig {
                                is_async: f.is_async,
                                type_params: f.type_params.clone(),
                                params: f
                                    .params
                                    .iter()
                                    .map(|p| (p.name.clone(), p.mode, p.ty.clone()))
                                    .collect(),
                                ret_type: f.ret_type.clone(),
                                effect: f.effect,
                            },
                        );
                    }
                }
            }
            ir_imports.push(ir::ImportDecl {
                path: imp.path.clone(),
            });
        }

        let ir_extern_crates: Vec<ir::ExternCrateDecl> = module
            .extern_crates
            .iter()
            .map(|ec| ir::ExternCrateDecl {
                name: ec.name.clone(),
                version: ec.version.clone(),
                features: ec.features.clone(),
            })
            .collect();

        // Pass 1: register local structs and enums
        for s in &module.structs {
            if self.structs.contains_key(&s.name) || self.enums.contains_key(&s.name) {
                self.error(
                    "E0102",
                    format!("duplicate type `{}`", s.name),
                    s.span,
                    None,
                );
                continue;
            }
            let fields: Vec<(String, Type)> = s
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.ty.clone()))
                .collect();
            self.structs.insert(
                s.name.clone(),
                StructInfo {
                    type_params: s.type_params.clone(),
                    fields,
                },
            );
        }

        for e in &module.enums {
            if self.structs.contains_key(&e.name) || self.enums.contains_key(&e.name) {
                self.error(
                    "E0102",
                    format!("duplicate type `{}`", e.name),
                    e.span,
                    None,
                );
                continue;
            }
            let variants: Vec<(String, Vec<Type>)> = e
                .variants
                .iter()
                .map(|v| (v.name.clone(), v.fields.clone()))
                .collect();
            self.enums.insert(e.name.clone(), variants);
        }

        // Resolve field types in structs & enums now that all local types are registered
        let mut ir_structs = Vec::new();
        for s in &module.structs {
            self.active_type_params = s.type_params.iter().cloned().collect();
            let mut resolved_fields = Vec::new();
            let mut map_fields = Vec::new();
            for f in &s.fields {
                let rty = self.resolve_type(&f.ty, f.span);
                map_fields.push((f.name.clone(), rty.clone()));
                resolved_fields.push(ir::FieldDecl {
                    name: f.name.clone(),
                    ty: rty,
                });
            }
            self.active_type_params.clear();
            self.structs.insert(
                s.name.clone(),
                StructInfo {
                    type_params: s.type_params.clone(),
                    fields: map_fields,
                },
            );
            ir_structs.push(ir::StructDecl {
                name: s.name.clone(),
                type_params: s.type_params.clone(),
                fields: resolved_fields,
            });
        }

        let mut ir_enums = Vec::new();
        for e in &module.enums {
            let mut resolved_variants = Vec::new();
            let mut map_variants = Vec::new();
            for v in &e.variants {
                let rfields: Vec<Type> = v
                    .fields
                    .iter()
                    .map(|t| self.resolve_type(t, v.span))
                    .collect();
                map_variants.push((v.name.clone(), rfields.clone()));
                resolved_variants.push(ir::EnumVariant {
                    name: v.name.clone(),
                    fields: rfields,
                });
            }
            self.enums.insert(e.name.clone(), map_variants);
            ir_enums.push(ir::EnumDecl {
                name: e.name.clone(),
                variants: resolved_variants,
            });
        }

        // Register extern fns
        let mut ir_extern_fns = Vec::new();
        for ef in &module.extern_fns {
            let qname = ef.path.join("::");
            let ret_type = ef
                .ret_type
                .as_ref()
                .map(|t| self.resolve_type(t, ef.span))
                .unwrap_or(Type::Void);
            let effect = ef.effect.unwrap_or(Effect::Pure);
            let mut params = Vec::new();
            let mut ir_params = Vec::new();
            for p in &ef.params {
                let rty = self.resolve_type(&p.ty, p.span);
                let pmode = p.mode.unwrap_or(PassMode::Ref);
                params.push((p.name.clone(), pmode, rty.clone()));
                ir_params.push(ir::Param {
                    name: p.name.clone(),
                    mode: pmode,
                    ty: rty,
                });
            }
            self.fns.insert(
                qname,
                FnSig {
                    is_async: false,
                    type_params: vec![],
                    params,
                    ret_type: ret_type.clone(),
                    effect,
                },
            );
            ir_extern_fns.push(ir::ExternFnDecl {
                path: ef.path.clone(),
                params: ir_params,
                ret_type,
                effect,
            });
        }

        // Register extern "C" fns
        let mut ir_extern_c_fns = Vec::new();
        for ecf in &module.extern_c_fns {
            let ret_type = ecf
                .ret_type
                .as_ref()
                .map(|t| self.resolve_type(t, ecf.span))
                .unwrap_or(Type::Void);
            let effect = ecf.effect.unwrap_or(Effect::Pure);
            let mut params = Vec::new();
            let mut ir_params = Vec::new();
            for p in &ecf.params {
                let rty = self.resolve_type(&p.ty, p.span);
                let pmode = p.mode.unwrap_or(PassMode::Own);
                params.push((p.name.clone(), pmode, rty.clone()));
                ir_params.push(ir::Param {
                    name: p.name.clone(),
                    mode: pmode,
                    ty: rty,
                });
            }
            self.fns.insert(
                ecf.name.clone(),
                FnSig {
                    is_async: false,
                    type_params: vec![],
                    params,
                    ret_type: ret_type.clone(),
                    effect,
                },
            );
            ir_extern_c_fns.push(ir::ExternCFnDecl {
                lib: ecf.lib.clone(),
                name: ecf.name.clone(),
                params: ir_params,
                ret_type,
                effect,
            });
        }

        // Register extern js fns
        let mut ir_extern_js_fns = Vec::new();
        for ejf in &module.extern_js_fns {
            let ret_type = ejf
                .ret_type
                .as_ref()
                .map(|t| self.resolve_type(t, ejf.span))
                .unwrap_or(Type::Void);
            let effect = ejf.effect.unwrap_or(Effect::Dom);
            let mut params = Vec::new();
            let mut ir_params = Vec::new();
            for p in &ejf.params {
                let rty = self.resolve_type(&p.ty, p.span);
                let pmode = p.mode.unwrap_or_else(|| {
                    if rty.is_copy() { PassMode::Own } else { PassMode::Ref }
                });
                params.push((p.name.clone(), pmode, rty.clone()));
                ir_params.push(ir::Param {
                    name: p.name.clone(),
                    mode: pmode,
                    ty: rty,
                });
            }
            self.fns.insert(
                ejf.name.clone(),
                FnSig {
                    is_async: false,
                    type_params: vec![],
                    params,
                    ret_type: ret_type.clone(),
                    effect,
                },
            );
            ir_extern_js_fns.push(ir::ExternJsFnDecl {
                module: ejf.module.clone(),
                name: ejf.name.clone(),
                params: ir_params,
                ret_type,
                effect,
            });
        }

        // Pass 1.5: register reactive `state` declarations
        let mut ir_states = Vec::new();
        let dummy_sig = FnSig {
            is_async: false,
            type_params: vec![],
            params: Vec::new(),
            ret_type: Type::Void,
            effect: Effect::Dom,
        };
        let mut empty_scopes = vec![HashMap::new()];
        for st in &module.states {
            if self.states.contains_key(&st.name) {
                self.error(
                    "E0102",
                    format!("duplicate state declaration `{}`", st.name),
                    st.span,
                    None,
                );
                continue;
            }
            let decl_ty = st.ty.as_ref().map(|t| self.resolve_type(t, st.span));
            if let Some(ir_init) =
                self.analyze_expr(&st.init, &mut empty_scopes, &dummy_sig, decl_ty.as_ref())
            {
                let resolved_ty = match decl_ty {
                    Some(t) => {
                        if t != ir_init.ty {
                            self.error(
                                "E0101",
                                format!(
                                    "type mismatch in state `{}`: declared `{}`, got `{}`",
                                    st.name, t, ir_init.ty
                                ),
                                st.span,
                                None,
                            );
                        }
                        t
                    }
                    None => ir_init.ty.clone(),
                };
                self.states.insert(st.name.clone(), resolved_ty.clone());
                ir_states.push(ir::StateDecl {
                    name: st.name.clone(),
                    ty: resolved_ty,
                    init: ir_init,
                });
            }
        }

        let ir_styles: Vec<ir::StyleDecl> = module
            .styles
            .iter()
            .map(|s| ir::StyleDecl {
                rules: s.rules.clone(),
            })
            .collect();

        // Pass 2: collect function signatures
        for f in &module.functions {
            if self.fns.contains_key(&f.name) {
                self.error(
                    "E0102",
                    format!("duplicate function `{}`", f.name),
                    f.span,
                    None,
                );
                continue;
            }
            self.active_type_params = f.type_params.iter().cloned().collect();
            let ret_type = f
                .ret_type
                .as_ref()
                .map(|t| self.resolve_type(t, f.span))
                .unwrap_or(Type::Void);

            let mut params = Vec::new();
            let mutated_names = collect_mutated_vars(&f.body);
            let moved_returns = collect_returned_vars(&f.body);

            for p in &f.params {
                let rty = self.resolve_type(&p.ty, p.span);
                let pass_mode = match p.mode {
                    Some(m) => m,
                    None => {
                        if mutated_names.contains(&p.name) {
                            PassMode::MutRef
                        } else if !rty.is_copy() && moved_returns.contains(&p.name) {
                            PassMode::Own
                        } else {
                            PassMode::Ref
                        }
                    }
                };
                params.push((p.name.clone(), pass_mode, rty));
            }
            self.active_type_params.clear();

            let effect = match f.effect {
                Some(e) => {
                    if f.is_async && e != Effect::Async {
                        self.error(
                            "E0106",
                            format!("`async fn {}` must have `!async` effect", f.name),
                            f.span,
                            None,
                        );
                    }
                    e
                }
                None => {
                    if f.is_async {
                        Effect::Async
                    } else {
                        Effect::Pure
                    }
                }
            };
            self.fns.insert(
                f.name.clone(),
                FnSig {
                    is_async: f.is_async,
                    type_params: f.type_params.clone(),
                    params,
                    ret_type,
                    effect,
                },
            );
        }

        // In .dyh mode, infer effects via fixed-point iteration
        if self.mode == Mode::InferDyh {
            let state_names: HashSet<String> = self.states.keys().cloned().collect();
            let mut changed = true;
            while changed {
                changed = false;
                for f in &module.functions {
                    if f.effect.is_some() || f.is_async {
                        continue;
                    }
                    let calls = collect_called_fns(&f.body);
                    let mut is_io = false;
                    let mut is_dom = touches_any_var(&f.body, &state_names);
                    for callee in calls {
                        if callee == "print" {
                            is_io = true;
                        }
                        if let Some(sig) = self.fns.get(&callee) {
                            if sig.effect == Effect::Io {
                                is_io = true;
                            } else if sig.effect == Effect::Dom {
                                is_dom = true;
                            }
                        }
                    }
                    let target_effect = if is_dom {
                        Effect::Dom
                    } else if is_io {
                        Effect::Io
                    } else {
                        Effect::Pure
                    };
                    if let Some(sig) = self.fns.get_mut(&f.name) {
                        if sig.effect != target_effect {
                            sig.effect = target_effect;
                            changed = true;
                        }
                    }
                }
            }

            let mut mode_changed = true;
            while mode_changed {
                mode_changed = false;
                for f in &module.functions {
                    let forwarded_mut = collect_mutref_forwarded_vars(&f.body, &self.fns);
                    if let Some(sig) = self.fns.get_mut(&f.name) {
                        for (idx, p) in f.params.iter().enumerate() {
                            if p.mode.is_none()
                                && forwarded_mut.contains(&p.name)
                                && sig.params[idx].1 != PassMode::MutRef
                            {
                                sig.params[idx].1 = PassMode::MutRef;
                                mode_changed = true;
                            }
                        }
                    }
                }
            }
        }

        // Pass 3: check & lower function bodies
        let mut ir_fns = Vec::new();
        for f in &module.functions {
            if let Some(ir_fn) = self.analyze_fn(f) {
                ir_fns.push(ir_fn);
            }
        }

        // Pass 4: register built-in UI/chart primitives & user view signatures, then check views
        self.views.insert(
            "ui_badge".to_string(),
            vec![
                ir::Param { name: "label".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "tone".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        self.views.insert(
            "ui_progress".to_string(),
            vec![
                ir::Param { name: "value".to_string(), mode: PassMode::Own, ty: Type::Float },
                ir::Param { name: "max".to_string(), mode: PassMode::Own, ty: Type::Float },
                ir::Param { name: "tone".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        self.views.insert(
            "ui_bar_chart".to_string(),
            vec![
                ir::Param { name: "values".to_string(), mode: PassMode::Ref, ty: Type::List(Box::new(Type::Float)) },
                ir::Param { name: "labels".to_string(), mode: PassMode::Ref, ty: Type::List(Box::new(Type::Str)) },
                ir::Param { name: "color".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        self.views.insert(
            "ui_sparkline".to_string(),
            vec![
                ir::Param { name: "values".to_string(), mode: PassMode::Ref, ty: Type::List(Box::new(Type::Float)) },
                ir::Param { name: "color".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        self.views.insert(
            "ui_alert".to_string(),
            vec![
                ir::Param { name: "title".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "body".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "tone".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        self.views.insert(
            "ui_stat".to_string(),
            vec![
                ir::Param { name: "label".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "value".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "delta".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "tone".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        self.views.insert(
            "ui_table".to_string(),
            vec![
                ir::Param { name: "headers".to_string(), mode: PassMode::Ref, ty: Type::List(Box::new(Type::Str)) },
                ir::Param { name: "rows".to_string(), mode: PassMode::Ref, ty: Type::List(Box::new(Type::List(Box::new(Type::Str)))) },
            ],
        );
        self.views.insert(
            "ui_modal".to_string(),
            vec![
                ir::Param { name: "open".to_string(), mode: PassMode::Own, ty: Type::Bool },
                ir::Param { name: "title".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "body".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        self.views.insert(
            "ui_toast".to_string(),
            vec![
                ir::Param { name: "visible".to_string(), mode: PassMode::Own, ty: Type::Bool },
                ir::Param { name: "message".to_string(), mode: PassMode::Ref, ty: Type::Str },
                ir::Param { name: "tone".to_string(), mode: PassMode::Ref, ty: Type::Str },
            ],
        );
        for v in &module.views {
            let mut vparams = Vec::new();
            for p in &v.params {
                let rty = self.resolve_type(&p.ty, p.span);
                let pmode = p.mode.unwrap_or_else(|| {
                    if rty.is_copy() { PassMode::Own } else { PassMode::Ref }
                });
                vparams.push(ir::Param {
                    name: p.name.clone(),
                    mode: pmode,
                    ty: rty,
                });
            }
            self.views.insert(v.name.clone(), vparams);
        }

        let mut ir_views = Vec::new();
        for v in &module.views {
            ir_views.push(self.analyze_view(v));
        }

        ir::Module {
            imports: ir_imports,
            extern_crates: ir_extern_crates,
            extern_fns: ir_extern_fns,
            extern_c_fns: ir_extern_c_fns,
            extern_js_fns: ir_extern_js_fns,
            states: ir_states,
            styles: ir_styles,
            structs: ir_structs,
            enums: ir_enums,
            functions: ir_fns,
            views: ir_views,
        }
    }

    fn analyze_view(&mut self, v: &ast::ViewDecl) -> ir::ViewDecl {
        let ir_params = self.views.get(&v.name).cloned().unwrap_or_default();
        let view_sig = FnSig {
            is_async: false,
            type_params: vec![],
            params: ir_params
                .iter()
                .map(|p| (p.name.clone(), p.mode, p.ty.clone()))
                .collect(),
            ret_type: Type::Void,
            effect: Effect::Dom,
        };
        let mut scopes: Vec<HashMap<String, VarInfo>> = vec![HashMap::new()];
        for (sname, sty) in &self.states {
            scopes[0].insert(
                sname.clone(),
                VarInfo {
                    ty: sty.clone(),
                    mutability: Mutability::Mut,
                    pass_mode: PassMode::Own,
                    moved: false,
                },
            );
        }
        scopes.push(HashMap::new());
        for p in &ir_params {
            scopes.last_mut().unwrap().insert(
                p.name.clone(),
                VarInfo {
                    ty: p.ty.clone(),
                    mutability: Mutability::Immut,
                    pass_mode: p.mode,
                    moved: false,
                },
            );
        }
        let body = self.analyze_ui_nodes(&v.body, &mut scopes, &view_sig);
        ir::ViewDecl {
            name: v.name.clone(),
            params: ir_params,
            body,
        }
    }

    fn analyze_ui_nodes(
        &mut self,
        nodes: &[ast::UiNode],
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        view_sig: &FnSig,
    ) -> Vec<ir::UiNode> {
        let mut out = Vec::new();
        for n in nodes {
            if let Some(ir_n) = self.analyze_ui_node(n, scopes, view_sig) {
                out.push(ir_n);
            }
        }
        out
    }

    fn analyze_ui_node(
        &mut self,
        node: &ast::UiNode,
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        view_sig: &FnSig,
    ) -> Option<ir::UiNode> {
        match &node.kind {
            ast::UiNodeKind::Element {
                tag,
                attrs,
                events,
                children,
            } => {
                let mut ir_attrs = Vec::new();
                for a in attrs {
                    let val = self.analyze_expr(&a.value, scopes, view_sig, None)?;
                    ir_attrs.push(ir::UiAttr {
                        name: a.name.clone(),
                        value: val,
                    });
                }
                let mut ir_events = Vec::new();
                for ev in events {
                    match self.fns.get(&ev.handler).cloned() {
                        None => {
                            self.error(
                                "E0102",
                                format!("undefined event handler `{}`", ev.handler),
                                ev.span,
                                None,
                            );
                        }
                        Some(hsig) => {
                            if hsig.effect != Effect::Dom && hsig.effect != Effect::Async {
                                self.error(
                                    "E0106",
                                    format!(
                                        "event handler `{}` must have `!dom` effect, found `!{}`",
                                        ev.handler,
                                        hsig.effect.as_str()
                                    ),
                                    ev.span,
                                    None,
                                );
                            }
                            if ev.event == "on_click" || ev.event == "on_submit" {
                                if !hsig.params.is_empty() || hsig.ret_type != Type::Void {
                                    self.error(
                                        "E0101",
                                        format!(
                                            "`{}` handler `{}` must have signature `() -> void`",
                                            ev.event, ev.handler
                                        ),
                                        ev.span,
                                        None,
                                    );
                                }
                            } else if ev.event == "on_input" {
                                let valid = hsig.params.len() == 1
                                    && hsig.params[0].2 == Type::Str
                                    && hsig.ret_type == Type::Void;
                                if !valid {
                                    self.error(
                                        "E0101",
                                        format!(
                                            "`on_input` handler `{}` must have signature `(val: ref str) -> void`",
                                            ev.handler
                                        ),
                                        ev.span,
                                        None,
                                    );
                                }
                            } else {
                                self.error(
                                    "E0101",
                                    format!("unsupported UI event `{}`", ev.event),
                                    ev.span,
                                    Some("supported events: `on_click`, `on_input`"),
                                );
                            }
                        }
                    }
                    ir_events.push(ir::UiEvent {
                        event: ev.event.clone(),
                        handler: ev.handler.clone(),
                    });
                }
                let ir_children = self.analyze_ui_nodes(children, scopes, view_sig);
                Some(ir::UiNode::Element {
                    tag: tag.clone(),
                    attrs: ir_attrs,
                    events: ir_events,
                    children: ir_children,
                })
            }
            ast::UiNodeKind::Text(expr) => {
                let ir_e = self.analyze_expr(expr, scopes, view_sig, None)?;
                if !matches!(ir_e.ty, Type::Str | Type::Int | Type::Float | Type::Bool) {
                    self.error(
                        "E0101",
                        format!("`text(...)` requires `str`, `int`, `float`, or `bool`, got `{}`", ir_e.ty),
                        node.span,
                        None,
                    );
                }
                Some(ir::UiNode::Text(ir_e))
            }
            ast::UiNodeKind::For {
                var,
                var_mode,
                var_ty,
                iter,
                body,
            } => {
                let ir_iter = self.analyze_expr(iter, scopes, view_sig, None)?;
                let elem_ty = match &ir_iter.ty {
                    Type::List(inner) => (**inner).clone(),
                    other => {
                        self.error(
                            "E0101",
                            format!("view `for` requires `list<T>`, got `{}`", other),
                            iter.span,
                            None,
                        );
                        return None;
                    }
                };
                let resolved_ty = match var_ty {
                    Some(t) => {
                        let rt = self.resolve_type(t, node.span);
                        if rt != elem_ty {
                            self.error(
                                "E0101",
                                format!("view `for` variable `{}` declared as `{}`, expected `{}`", var, rt, elem_ty),
                                node.span,
                                None,
                            );
                        }
                        rt
                    }
                    None => elem_ty,
                };
                let resolved_mode = var_mode.unwrap_or(PassMode::Ref);
                scopes.push(HashMap::new());
                scopes.last_mut().unwrap().insert(
                    var.clone(),
                    VarInfo {
                        ty: resolved_ty.clone(),
                        mutability: Mutability::Immut,
                        pass_mode: resolved_mode,
                        moved: false,
                    },
                );
                let ir_body = self.analyze_ui_nodes(body, scopes, view_sig);
                scopes.pop();
                Some(ir::UiNode::For {
                    var: var.clone(),
                    var_mode: resolved_mode,
                    var_ty: resolved_ty,
                    iter: ir_iter,
                    body: ir_body,
                })
            }
            ast::UiNodeKind::If {
                cond,
                then_nodes,
                else_nodes,
            } => {
                let ir_cond = self.analyze_expr(cond, scopes, view_sig, Some(&Type::Bool))?;
                if ir_cond.ty != Type::Bool {
                    self.error(
                        "E0101",
                        format!("view `if` condition must be `bool`, got `{}`", ir_cond.ty),
                        cond.span,
                        None,
                    );
                }
                scopes.push(HashMap::new());
                let ir_then = self.analyze_ui_nodes(then_nodes, scopes, view_sig);
                scopes.pop();
                scopes.push(HashMap::new());
                let ir_else = self.analyze_ui_nodes(else_nodes, scopes, view_sig);
                scopes.pop();
                Some(ir::UiNode::If {
                    cond: ir_cond,
                    then_nodes: ir_then,
                    else_nodes: ir_else,
                })
            }
            ast::UiNodeKind::Slot => Some(ir::UiNode::Slot),
            ast::UiNodeKind::ComponentCall { name, args, children } => {
                let Some(expected_params) = self.views.get(name).cloned() else {
                    self.error(
                        "E0102",
                        format!("undefined view component `{}`", name),
                        node.span,
                        None,
                    );
                    return None;
                };
                if args.len() != expected_params.len() {
                    self.error(
                        "E0101",
                        format!(
                            "component `{}` expects {} argument(s), got {}",
                            name,
                            expected_params.len(),
                            args.len()
                        ),
                        node.span,
                        None,
                    );
                    return None;
                }
                let mut ir_args = Vec::new();
                for (arg, param) in args.iter().zip(expected_params.iter()) {
                    let ir_e = self.analyze_expr(&arg.expr, scopes, view_sig, Some(&param.ty))?;
                    if ir_e.ty != param.ty {
                        self.error(
                            "E0101",
                            format!(
                                "component `{}` parameter `{}` expects `{}`, got `{}`",
                                name, param.name, param.ty, ir_e.ty
                            ),
                            arg.span,
                            None,
                        );
                    }
                    let mode = match arg.mode {
                        Some(m) => {
                            if m != param.mode {
                                self.error(
                                    "E0105",
                                    format!(
                                        "component `{}` parameter `{}` expects `{}` mode, got `{}`",
                                        name,
                                        param.name,
                                        param.mode.as_str(),
                                        m.as_str()
                                    ),
                                    arg.span,
                                    None,
                                );
                            }
                            m
                        }
                        None => param.mode,
                    };
                    ir_args.push(ir::CallArg { mode, expr: ir_e });
                }
                let ir_children = self.analyze_ui_nodes(children, scopes, view_sig);
                Some(ir::UiNode::ComponentCall {
                    name: name.clone(),
                    args: ir_args,
                    children: ir_children,
                })
            }
        }
    }

    fn analyze_fn(&mut self, f: &ast::FnDecl) -> Option<ir::FnDecl> {
        let sig = self.fns.get(&f.name)?.clone();
        self.active_type_params = f.type_params.iter().cloned().collect();
        let mut scopes: Vec<HashMap<String, VarInfo>> = vec![HashMap::new()];
        for (sname, sty) in &self.states {
            scopes[0].insert(
                sname.clone(),
                VarInfo {
                    ty: sty.clone(),
                    mutability: Mutability::Mut,
                    pass_mode: PassMode::Own,
                    moved: false,
                },
            );
        }
        let mut ir_params = Vec::new();

        for (pname, pmode, pty) in &sig.params {
            let mutability = match pmode {
                PassMode::MutRef => Mutability::Mut,
                PassMode::Ref | PassMode::Own => Mutability::Immut,
            };
            scopes[0].insert(
                pname.clone(),
                VarInfo {
                    ty: pty.clone(),
                    mutability,
                    pass_mode: *pmode,
                    moved: false,
                },
            );
            ir_params.push(ir::Param {
                name: pname.clone(),
                mode: *pmode,
                ty: pty.clone(),
            });
        }

        let mutated_in_fn = if self.mode == Mode::InferDyh {
            let mut m = collect_mutated_vars(&f.body);
            m.extend(collect_mutref_forwarded_vars(&f.body, &self.fns));
            m
        } else {
            HashSet::new()
        };

        let body = self.analyze_block(&f.body, &mut scopes, &sig, &mutated_in_fn);

        if sig.ret_type != Type::Void && !block_always_returns(&body) {
            self.error(
                "E0108",
                format!(
                    "function `{}` returns `{}` but not all control-flow paths return a value",
                    f.name, sig.ret_type
                ),
                f.span,
                Some("add a `return` statement covering all paths"),
            );
        }

        self.active_type_params.clear();
        Some(ir::FnDecl {
            name: f.name.clone(),
            is_async: f.is_async,
            type_params: f.type_params.clone(),
            params: ir_params,
            ret_type: sig.ret_type,
            effect: sig.effect,
            body,
        })
    }

    fn lookup_var<'a>(
        scopes: &'a [HashMap<String, VarInfo>],
        name: &str,
    ) -> Option<&'a VarInfo> {
        for scope in scopes.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v);
            }
        }
        None
    }

    fn lookup_var_mut<'a>(
        scopes: &'a mut [HashMap<String, VarInfo>],
        name: &str,
    ) -> Option<&'a mut VarInfo> {
        for scope in scopes.iter_mut().rev() {
            if let Some(v) = scope.get_mut(name) {
                return Some(v);
            }
        }
        None
    }

    fn analyze_block(
        &mut self,
        stmts: &[ast::Stmt],
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        fn_sig: &FnSig,
        mutated_in_fn: &HashSet<String>,
    ) -> Vec<ir::Stmt> {
        let mut out = Vec::new();
        for stmt in stmts {
            if let Some(ir_stmt) = self.analyze_stmt(stmt, scopes, fn_sig, mutated_in_fn) {
                out.push(ir_stmt);
            }
        }
        out
    }

    fn analyze_stmt(
        &mut self,
        stmt: &ast::Stmt,
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        fn_sig: &FnSig,
        mutated_in_fn: &HashSet<String>,
    ) -> Option<ir::Stmt> {
        match &stmt.kind {
            ast::StmtKind::Let {
                name,
                mutability,
                ty,
                init,
            } => {
                if self.mode == Mode::InferDyh
                    && mutability.is_none()
                    && ty.is_none()
                    && Self::lookup_var(scopes, name).is_some()
                {
                    let existing_ty = Self::lookup_var(scopes, name).unwrap().ty.clone();
                    let val = self.analyze_expr(init, scopes, fn_sig, Some(&existing_ty))?;
                    if val.ty != existing_ty {
                        self.error(
                            "E0101",
                            format!(
                                "cannot assign `{}` to variable `{}` of type `{}`",
                                val.ty, name, existing_ty
                            ),
                            stmt.span,
                            None,
                        );
                        return None;
                    }
                    if let Some(info) = Self::lookup_var_mut(scopes, name) {
                        if self.states.contains_key(name) && fn_sig.effect != Effect::Dom && fn_sig.effect != Effect::Async {
                            self.error(
                                "E0106",
                                format!(
                                    "cannot mutate reactive state `{}` inside `!{}` function",
                                    name,
                                    fn_sig.effect.as_str()
                                ),
                                stmt.span,
                                Some("mark the enclosing function as `!dom`"),
                            );
                        }
                        if info.mutability != Mutability::Mut {
                            self.error(
                                "E0103",
                                format!("cannot assign to immutable variable `{}`", name),
                                stmt.span,
                                None,
                            );
                        }
                        info.moved = false;
                    }
                    return Some(ir::Stmt::Assign {
                        target: ir::AssignTarget::Var(name.clone()),
                        op: AssignOp::Assign,
                        value: val,
                    });
                }

                let resolved_decl_ty = ty.as_ref().map(|t| self.resolve_type(t, stmt.span));
                let ir_init =
                    self.analyze_expr(init, scopes, fn_sig, resolved_decl_ty.as_ref())?;
                let resolved_ty = match resolved_decl_ty {
                    Some(t) => {
                        if t != ir_init.ty {
                            self.error(
                                "E0101",
                                format!(
                                    "type mismatch in binding `{}`: declared `{}`, got `{}`",
                                    name, t, ir_init.ty
                                ),
                                stmt.span,
                                None,
                            );
                        }
                        t
                    }
                    None => ir_init.ty.clone(),
                };

                let resolved_mut = match mutability {
                    Some(m) => *m,
                    None => {
                        if mutated_in_fn.contains(name) {
                            Mutability::Mut
                        } else {
                            Mutability::Immut
                        }
                    }
                };

                scopes.last_mut().unwrap().insert(
                    name.clone(),
                    VarInfo {
                        ty: resolved_ty.clone(),
                        mutability: resolved_mut,
                        pass_mode: PassMode::Own,
                        moved: false,
                    },
                );

                Some(ir::Stmt::Let {
                    name: name.clone(),
                    mutability: resolved_mut,
                    ty: resolved_ty,
                    init: ir_init,
                })
            }
            ast::StmtKind::Assign { target, op, value } => {
                match target {
                    ast::AssignTarget::Var(name) => {
                        let info = match Self::lookup_var(scopes, name) {
                            Some(v) => v.clone(),
                            None => {
                                self.error(
                                    "E0102",
                                    format!("undefined variable `{}`", name),
                                    stmt.span,
                                    None,
                                );
                                return None;
                            }
                        };
                        if self.states.contains_key(name) && fn_sig.effect != Effect::Dom && fn_sig.effect != Effect::Async {
                            self.error(
                                "E0106",
                                format!(
                                    "cannot mutate reactive state `{}` inside `!{}` function",
                                    name,
                                    fn_sig.effect.as_str()
                                ),
                                stmt.span,
                                Some("mark the enclosing function as `!dom`"),
                            );
                        }
                        if info.mutability != Mutability::Mut {
                            self.error(
                                "E0103",
                                format!("cannot assign to immutable variable `{}`", name),
                                stmt.span,
                                Some("declare the variable with `mut`"),
                            );
                        }
                        let ir_val = self.analyze_expr(value, scopes, fn_sig, Some(&info.ty))?;
                        if ir_val.ty != info.ty {
                            self.error(
                                "E0101",
                                format!(
                                    "type mismatch in assignment to `{}`: expected `{}`, got `{}`",
                                    name, info.ty, ir_val.ty
                                ),
                                stmt.span,
                                None,
                            );
                        }
                        if *op != AssignOp::Assign
                            && !matches!(info.ty, Type::Int | Type::Float)
                        {
                            self.error(
                                "E0101",
                                format!(
                                    "compound assignment `{}` is only valid on `int` or `float`, got `{}`",
                                    op.as_str(),
                                    info.ty
                                ),
                                stmt.span,
                                None,
                            );
                        }
                        if let Some(v) = Self::lookup_var_mut(scopes, name) {
                            v.moved = false;
                        }
                        Some(ir::Stmt::Assign {
                            target: ir::AssignTarget::Var(name.clone()),
                            op: *op,
                            value: ir_val,
                        })
                    }
                    ast::AssignTarget::Field { object, field } => {
                        let info = match Self::lookup_var(scopes, object) {
                            Some(v) => v.clone(),
                            None => {
                                self.error(
                                    "E0102",
                                    format!("undefined variable `{}`", object),
                                    stmt.span,
                                    None,
                                );
                                return None;
                            }
                        };
                        if self.states.contains_key(object) && fn_sig.effect != Effect::Dom && fn_sig.effect != Effect::Async {
                            self.error(
                                "E0106",
                                format!(
                                    "cannot mutate reactive state `{}` inside `!{}` function",
                                    object,
                                    fn_sig.effect.as_str()
                                ),
                                stmt.span,
                                Some("mark the enclosing function as `!dom`"),
                            );
                        }
                        if info.mutability != Mutability::Mut {
                            self.error(
                                "E0103",
                                format!(
                                    "cannot mutate field `{}` of immutable variable `{}`",
                                    field, object
                                ),
                                stmt.span,
                                Some("declare the variable with `mut` or pass as `mutref`"),
                            );
                        }
                        let field_ty = match &info.ty {
                            Type::Struct(sname) => {
                                match self
                                    .structs
                                    .get(sname)
                                    .and_then(|si| si.fields.iter().find(|(n, _)| n == field))
                                {
                                    Some((_, fty)) => fty.clone(),
                                    None => {
                                        self.error(
                                            "E0102",
                                            format!("struct `{}` has no field `{}`", sname, field),
                                            stmt.span,
                                            None,
                                        );
                                        return None;
                                    }
                                }
                            }
                            Type::GenericStruct(sname, targs) => {
                                match self.structs.get(sname).cloned() {
                                    Some(si) => {
                                        let subst: HashMap<String, Type> = si
                                            .type_params
                                            .iter()
                                            .cloned()
                                            .zip(targs.iter().cloned())
                                            .collect();
                                        match si.fields.iter().find(|(n, _)| n == field) {
                                            Some((_, fty)) => substitute_type(fty, &subst),
                                            None => {
                                                self.error(
                                                    "E0102",
                                                    format!("struct `{}` has no field `{}`", sname, field),
                                                    stmt.span,
                                                    None,
                                                );
                                                return None;
                                            }
                                        }
                                    }
                                    None => {
                                        self.error(
                                            "E0102",
                                            format!("undefined struct `{}`", sname),
                                            stmt.span,
                                            None,
                                        );
                                        return None;
                                    }
                                }
                            }
                            other => {
                                self.error(
                                    "E0101",
                                    format!(
                                        "cannot access field `{}` on non-struct type `{}`",
                                        field, other
                                    ),
                                    stmt.span,
                                    None,
                                );
                                return None;
                            }
                        };
                        let ir_val = self.analyze_expr(value, scopes, fn_sig, Some(&field_ty))?;
                        if ir_val.ty != field_ty {
                            self.error(
                                "E0101",
                                format!(
                                    "type mismatch assigning field `{}.{}`: expected `{}`, got `{}`",
                                    object, field, field_ty, ir_val.ty
                                ),
                                stmt.span,
                                None,
                            );
                        }
                        Some(ir::Stmt::Assign {
                            target: ir::AssignTarget::Field {
                                object: object.clone(),
                                field: field.clone(),
                            },
                            op: *op,
                            value: ir_val,
                        })
                    }
                    ast::AssignTarget::Index { list, index } => {
                        let info = match Self::lookup_var(scopes, list) {
                            Some(v) => v.clone(),
                            None => {
                                self.error(
                                    "E0102",
                                    format!("undefined variable `{}`", list),
                                    stmt.span,
                                    None,
                                );
                                return None;
                            }
                        };
                        if self.states.contains_key(list) && fn_sig.effect != Effect::Dom && fn_sig.effect != Effect::Async {
                            self.error(
                                "E0106",
                                format!(
                                    "cannot mutate reactive state `{}` inside `!{}` function",
                                    list,
                                    fn_sig.effect.as_str()
                                ),
                                stmt.span,
                                Some("mark the enclosing function as `!dom`"),
                            );
                        }
                        if info.mutability != Mutability::Mut {
                            self.error(
                                "E0103",
                                format!("cannot mutate index of immutable list `{}`", list),
                                stmt.span,
                                Some("declare the list with `mut` or pass as `mutref`"),
                            );
                        }
                        let (idx_expected_ty, elem_ty) = match &info.ty {
                            Type::List(inner) => (Type::Int, (**inner).clone()),
                            Type::Map(k, v) => ((**k).clone(), (**v).clone()),
                            other => {
                                self.error(
                                    "E0101",
                                    format!("cannot index into non-list/non-map type `{}`", other),
                                    stmt.span,
                                    None,
                                );
                                return None;
                            }
                        };
                        let ir_idx =
                            self.analyze_expr(index, scopes, fn_sig, Some(&idx_expected_ty))?;
                        if ir_idx.ty != idx_expected_ty {
                            self.error(
                                "E0101",
                                format!("index must be `{}`, got `{}`", idx_expected_ty, ir_idx.ty),
                                index.span,
                                None,
                            );
                        }
                        let ir_val = self.analyze_expr(value, scopes, fn_sig, Some(&elem_ty))?;
                        if ir_val.ty != elem_ty {
                            self.error(
                                "E0101",
                                format!(
                                    "type mismatch assigning list element: expected `{}`, got `{}`",
                                    elem_ty, ir_val.ty
                                ),
                                stmt.span,
                                None,
                            );
                        }
                        Some(ir::Stmt::Assign {
                            target: ir::AssignTarget::Index {
                                list: list.clone(),
                                index: ir_idx,
                            },
                            op: *op,
                            value: ir_val,
                        })
                    }
                }
            }
            ast::StmtKind::If {
                cond,
                then_body,
                else_body,
            } => {
                let ir_cond = self.analyze_expr(cond, scopes, fn_sig, Some(&Type::Bool))?;
                if ir_cond.ty != Type::Bool {
                    self.error(
                        "E0101",
                        format!("`if` condition must be `bool`, got `{}`", ir_cond.ty),
                        cond.span,
                        None,
                    );
                }
                scopes.push(HashMap::new());
                let ir_then = self.analyze_block(then_body, scopes, fn_sig, mutated_in_fn);
                scopes.pop();
                scopes.push(HashMap::new());
                let ir_else = self.analyze_block(else_body, scopes, fn_sig, mutated_in_fn);
                scopes.pop();
                Some(ir::Stmt::If {
                    cond: ir_cond,
                    then_body: ir_then,
                    else_body: ir_else,
                })
            }
            ast::StmtKind::Match {
                scrutinee,
                scrutinee_mode,
                arms,
            } => self.analyze_match(
                scrutinee,
                *scrutinee_mode,
                arms,
                stmt.span,
                scopes,
                fn_sig,
                mutated_in_fn,
            ),
            ast::StmtKind::ForIn {
                var,
                var_mode,
                var_ty,
                iter,
                body,
            } => {
                let ir_iter = self.analyze_expr(iter, scopes, fn_sig, None)?;
                let elem_ty = match &ir_iter.ty {
                    Type::List(inner) => (**inner).clone(),
                    other => {
                        self.error(
                            "E0101",
                            format!("`for` loop requires a `list<T>`, got `{}`", other),
                            iter.span,
                            None,
                        );
                        return None;
                    }
                };
                let resolved_ty = match var_ty {
                    Some(t) => {
                        let rt = self.resolve_type(t, stmt.span);
                        if rt != elem_ty {
                            self.error(
                                "E0101",
                                format!(
                                    "`for` loop variable `{}` declared as `{}`, but list element type is `{}`",
                                    var, rt, elem_ty
                                ),
                                stmt.span,
                                None,
                            );
                        }
                        rt
                    }
                    None => elem_ty,
                };
                let resolved_mode = var_mode.unwrap_or(PassMode::Ref);
                scopes.push(HashMap::new());
                scopes.last_mut().unwrap().insert(
                    var.clone(),
                    VarInfo {
                        ty: resolved_ty.clone(),
                        mutability: if resolved_mode == PassMode::MutRef {
                            Mutability::Mut
                        } else {
                            Mutability::Immut
                        },
                        pass_mode: resolved_mode,
                        moved: false,
                    },
                );
                let ir_body = self.analyze_block(body, scopes, fn_sig, mutated_in_fn);
                scopes.pop();
                Some(ir::Stmt::ForIn {
                    var: var.clone(),
                    var_mode: resolved_mode,
                    var_ty: resolved_ty,
                    iter: ir_iter,
                    body: ir_body,
                })
            }
            ast::StmtKind::While { cond, body } => {
                let ir_cond = self.analyze_expr(cond, scopes, fn_sig, Some(&Type::Bool))?;
                if ir_cond.ty != Type::Bool {
                    self.error(
                        "E0101",
                        format!("`while` condition must be `bool`, got `{}`", ir_cond.ty),
                        cond.span,
                        None,
                    );
                }
                scopes.push(HashMap::new());
                let ir_body = self.analyze_block(body, scopes, fn_sig, mutated_in_fn);
                scopes.pop();
                Some(ir::Stmt::While {
                    cond: ir_cond,
                    body: ir_body,
                })
            }
            ast::StmtKind::Return(expr_opt) => match expr_opt {
                None => {
                    if fn_sig.ret_type != Type::Void {
                        self.error(
                            "E0101",
                            format!("expected return value of type `{}`", fn_sig.ret_type),
                            stmt.span,
                            None,
                        );
                    }
                    Some(ir::Stmt::Return(None))
                }
                Some(e) => {
                    let ir_e = self.analyze_expr(e, scopes, fn_sig, Some(&fn_sig.ret_type))?;
                    if ir_e.ty != fn_sig.ret_type {
                        self.error(
                            "E0101",
                            format!(
                                "return type mismatch: expected `{}`, got `{}`",
                                fn_sig.ret_type, ir_e.ty
                            ),
                            stmt.span,
                            None,
                        );
                    }
                    if !ir_e.ty.is_copy() {
                        if let ast::ExprKind::Var(vname) = &e.kind {
                            if let Some(info) = Self::lookup_var_mut(scopes, vname) {
                                info.moved = true;
                            }
                        }
                    }
                    Some(ir::Stmt::Return(Some(ir_e)))
                }
            },
            ast::StmtKind::ExprStmt(expr) => {
                let ir_e = self.analyze_expr(expr, scopes, fn_sig, None)?;
                Some(ir::Stmt::ExprStmt(ir_e))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn analyze_match(
        &mut self,
        scrutinee: &ast::Expr,
        scrutinee_mode: Option<PassMode>,
        arms: &[ast::MatchArm],
        span: Span,
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        fn_sig: &FnSig,
        mutated_in_fn: &HashSet<String>,
    ) -> Option<ir::Stmt> {
        let ir_scrutinee = self.analyze_expr(scrutinee, scopes, fn_sig, None)?;
        let resolved_mode = scrutinee_mode.unwrap_or(PassMode::Ref);
        let scrut_ty = ir_scrutinee.ty.clone();

        let mut ir_arms = Vec::new();
        let mut has_wildcard = false;
        let mut seen_some = false;
        let mut seen_none = false;
        let mut seen_ok = false;
        let mut seen_err = false;
        let mut seen_true = false;
        let mut seen_false = false;
        let mut seen_variants: HashSet<String> = HashSet::new();

        for arm in arms {
            scopes.push(HashMap::new());
            let ir_pat = match &arm.pattern {
                ast::Pattern::Wildcard => {
                    has_wildcard = true;
                    ir::Pattern::Wildcard
                }
                ast::Pattern::None => {
                    if !matches!(scrut_ty, Type::Option(_)) {
                        self.error(
                            "E0101",
                            format!("`None` pattern cannot match type `{}`", scrut_ty),
                            arm.span,
                            None,
                        );
                    }
                    seen_none = true;
                    ir::Pattern::None
                }
                ast::Pattern::Some(binding) => {
                    let inner_ty = match &scrut_ty {
                        Type::Option(t) => (**t).clone(),
                        other => {
                            self.error(
                                "E0101",
                                format!("`Some` pattern cannot match type `{}`", other),
                                arm.span,
                                None,
                            );
                            Type::Void
                        }
                    };
                    seen_some = true;
                    let bmode = binding.mode.unwrap_or(resolved_mode);
                    let bty = match &binding.ty {
                        Some(t) => {
                            let rt = self.resolve_type(t, binding.span);
                            if rt != inner_ty {
                                self.error(
                                    "E0101",
                                    format!(
                                        "pattern binding `{}` declared as `{}`, expected `{}`",
                                        binding.name, rt, inner_ty
                                    ),
                                    binding.span,
                                    None,
                                );
                            }
                            rt
                        }
                        None => inner_ty,
                    };
                    scopes.last_mut().unwrap().insert(
                        binding.name.clone(),
                        VarInfo {
                            ty: bty.clone(),
                            mutability: if bmode == PassMode::MutRef {
                                Mutability::Mut
                            } else {
                                Mutability::Immut
                            },
                            pass_mode: bmode,
                            moved: false,
                        },
                    );
                    ir::Pattern::Some {
                        var: binding.name.clone(),
                        mode: bmode,
                        ty: bty,
                    }
                }
                ast::Pattern::Ok(binding) => {
                    let ok_ty = match &scrut_ty {
                        Type::Result(ok, _) => (**ok).clone(),
                        other => {
                            self.error(
                                "E0101",
                                format!("`Ok` pattern cannot match type `{}`", other),
                                arm.span,
                                None,
                            );
                            Type::Void
                        }
                    };
                    seen_ok = true;
                    let bmode = binding.mode.unwrap_or(resolved_mode);
                    let bty = match &binding.ty {
                        Some(t) => {
                            let rt = self.resolve_type(t, binding.span);
                            if rt != ok_ty {
                                self.error(
                                    "E0101",
                                    format!(
                                        "pattern binding `{}` declared as `{}`, expected `{}`",
                                        binding.name, rt, ok_ty
                                    ),
                                    binding.span,
                                    None,
                                );
                            }
                            rt
                        }
                        None => ok_ty,
                    };
                    scopes.last_mut().unwrap().insert(
                        binding.name.clone(),
                        VarInfo {
                            ty: bty.clone(),
                            mutability: if bmode == PassMode::MutRef {
                                Mutability::Mut
                            } else {
                                Mutability::Immut
                            },
                            pass_mode: bmode,
                            moved: false,
                        },
                    );
                    ir::Pattern::Ok {
                        var: binding.name.clone(),
                        mode: bmode,
                        ty: bty,
                    }
                }
                ast::Pattern::Err(binding) => {
                    let err_ty = match &scrut_ty {
                        Type::Result(_, err) => (**err).clone(),
                        other => {
                            self.error(
                                "E0101",
                                format!("`Err` pattern cannot match type `{}`", other),
                                arm.span,
                                None,
                            );
                            Type::Void
                        }
                    };
                    seen_err = true;
                    let bmode = binding.mode.unwrap_or(resolved_mode);
                    let bty = match &binding.ty {
                        Some(t) => {
                            let rt = self.resolve_type(t, binding.span);
                            if rt != err_ty {
                                self.error(
                                    "E0101",
                                    format!(
                                        "pattern binding `{}` declared as `{}`, expected `{}`",
                                        binding.name, rt, err_ty
                                    ),
                                    binding.span,
                                    None,
                                );
                            }
                            rt
                        }
                        None => err_ty,
                    };
                    scopes.last_mut().unwrap().insert(
                        binding.name.clone(),
                        VarInfo {
                            ty: bty.clone(),
                            mutability: if bmode == PassMode::MutRef {
                                Mutability::Mut
                            } else {
                                Mutability::Immut
                            },
                            pass_mode: bmode,
                            moved: false,
                        },
                    );
                    ir::Pattern::Err {
                        var: binding.name.clone(),
                        mode: bmode,
                        ty: bty,
                    }
                }
                ast::Pattern::EnumVariant {
                    enum_name,
                    variant,
                    bindings,
                } => {
                    match &scrut_ty {
                        Type::Enum(expected_enum) if expected_enum == enum_name => {}
                        other => {
                            self.error(
                                "E0101",
                                format!(
                                    "enum pattern `{}::{}` cannot match type `{}`",
                                    enum_name, variant, other
                                ),
                                arm.span,
                                None,
                            );
                        }
                    }
                    let field_tys = self
                        .enums
                        .get(enum_name)
                        .and_then(|vs| vs.iter().find(|(n, _)| n == variant))
                        .map(|(_, fts)| fts.clone());
                    let mut ir_bindings = Vec::new();
                    match field_tys {
                        Some(fts) => {
                            seen_variants.insert(variant.clone());
                            if bindings.len() != fts.len() {
                                self.error(
                                    "E0101",
                                    format!(
                                        "variant `{}::{}` has {} fields, pattern has {}",
                                        enum_name,
                                        variant,
                                        fts.len(),
                                        bindings.len()
                                    ),
                                    arm.span,
                                    None,
                                );
                            }
                            for (b, fty) in bindings.iter().zip(fts.iter()) {
                                let bmode = b.mode.unwrap_or(resolved_mode);
                                let bty = match &b.ty {
                                    Some(t) => {
                                        let rt = self.resolve_type(t, b.span);
                                        if rt != *fty {
                                            self.error(
                                                "E0101",
                                                format!(
                                                    "pattern binding `{}` declared as `{}`, expected `{}`",
                                                    b.name, rt, fty
                                                ),
                                                b.span,
                                                None,
                                            );
                                        }
                                        rt
                                    }
                                    None => fty.clone(),
                                };
                                scopes.last_mut().unwrap().insert(
                                    b.name.clone(),
                                    VarInfo {
                                        ty: bty.clone(),
                                        mutability: if bmode == PassMode::MutRef {
                                            Mutability::Mut
                                        } else {
                                            Mutability::Immut
                                        },
                                        pass_mode: bmode,
                                        moved: false,
                                    },
                                );
                                ir_bindings.push((b.name.clone(), bmode, bty));
                            }
                        }
                        None => {
                            self.error(
                                "E0102",
                                format!("enum `{}` has no variant `{}`", enum_name, variant),
                                arm.span,
                                None,
                            );
                        }
                    }
                    ir::Pattern::EnumVariant {
                        enum_name: enum_name.clone(),
                        variant: variant.clone(),
                        bindings: ir_bindings,
                    }
                }
                ast::Pattern::IntLit(v) => {
                    if scrut_ty != Type::Int {
                        self.error(
                            "E0101",
                            format!("integer pattern cannot match type `{}`", scrut_ty),
                            arm.span,
                            None,
                        );
                    }
                    ir::Pattern::IntLit(*v)
                }
                ast::Pattern::BoolLit(b) => {
                    if scrut_ty != Type::Bool {
                        self.error(
                            "E0101",
                            format!("bool pattern cannot match type `{}`", scrut_ty),
                            arm.span,
                            None,
                        );
                    }
                    if *b {
                        seen_true = true;
                    } else {
                        seen_false = true;
                    }
                    ir::Pattern::BoolLit(*b)
                }
                ast::Pattern::StrLit(s) => {
                    if scrut_ty != Type::Str {
                        self.error(
                            "E0101",
                            format!("string pattern cannot match type `{}`", scrut_ty),
                            arm.span,
                            None,
                        );
                    }
                    ir::Pattern::StrLit(s.clone())
                }
            };

            let ir_body = self.analyze_block(&arm.body, scopes, fn_sig, mutated_in_fn);
            scopes.pop();
            ir_arms.push(ir::MatchArm {
                pattern: ir_pat,
                body: ir_body,
            });
        }

        // Exhaustiveness check (E0109)
        if !has_wildcard {
            match &scrut_ty {
                Type::Option(_) => {
                    if !(seen_some && seen_none) {
                        self.error(
                            "E0109",
                            "non-exhaustive `match` on `Option`: must cover both `Some` and `None` (or `_`)",
                            span,
                            None,
                        );
                    }
                }
                Type::Result(_, _) => {
                    if !(seen_ok && seen_err) {
                        self.error(
                            "E0109",
                            "non-exhaustive `match` on `Result`: must cover both `Ok` and `Err` (or `_`)",
                            span,
                            None,
                        );
                    }
                }
                Type::Enum(ename) => {
                    if let Some(variants) = self.enums.get(ename) {
                        let missing: Vec<&str> = variants
                            .iter()
                            .filter(|(vname, _)| !seen_variants.contains(vname))
                            .map(|(vname, _)| vname.as_str())
                            .collect();
                        if !missing.is_empty() {
                            self.error(
                                "E0109",
                                format!(
                                    "non-exhaustive `match` on enum `{}`: missing variants {}",
                                    ename,
                                    missing.join(", ")
                                ),
                                span,
                                Some("add the missing variant arms or a `_` wildcard arm"),
                            );
                        }
                    }
                }
                Type::Bool => {
                    if !(seen_true && seen_false) {
                        self.error(
                            "E0109",
                            "non-exhaustive `match` on `bool`: must cover `true` and `false` (or `_`)",
                            span,
                            None,
                        );
                    }
                }
                _ => {
                    self.error(
                        "E0109",
                        format!("non-exhaustive `match` on `{}`: add a `_` wildcard arm", scrut_ty),
                        span,
                        None,
                    );
                }
            }
        }

        Some(ir::Stmt::Match {
            scrutinee: ir_scrutinee,
            scrutinee_mode: resolved_mode,
            arms: ir_arms,
        })
    }

    fn split_enum_variant(&self, path: &str) -> Option<(String, String, Vec<Type>)> {
        let idx = path.rfind("::")?;
        let enum_name = &path[..idx];
        let variant = &path[idx + 2..];
        let variants = self.enums.get(enum_name)?;
        let (_, fields) = variants.iter().find(|(n, _)| n == variant)?;
        Some((enum_name.to_string(), variant.to_string(), fields.clone()))
    }

    fn analyze_expr(
        &mut self,
        expr: &ast::Expr,
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        fn_sig: &FnSig,
        expected: Option<&Type>,
    ) -> Option<ir::TypedExpr> {
        match &expr.kind {
            ast::ExprKind::Await(inner) => {
                if fn_sig.effect != Effect::Async {
                    self.error(
                        "E0106",
                        format!(
                            "`await` is only allowed inside an `async fn` (`!async`), found `!{}`",
                            fn_sig.effect.as_str()
                        ),
                        expr.span,
                        Some("mark the enclosing function as `async fn`"),
                    );
                }
                let ir_inner = self.analyze_expr(inner, scopes, fn_sig, expected)?;
                let ty = ir_inner.ty.clone();
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Await(Box::new(ir_inner)),
                    ty,
                })
            }
            ast::ExprKind::IntLit(v) => Some(ir::TypedExpr {
                kind: ir::ExprKind::IntLit(*v),
                ty: Type::Int,
            }),
            ast::ExprKind::FloatLit(v) => Some(ir::TypedExpr {
                kind: ir::ExprKind::FloatLit(OrderedFloat(*v)),
                ty: Type::Float,
            }),
            ast::ExprKind::BoolLit(b) => Some(ir::TypedExpr {
                kind: ir::ExprKind::BoolLit(*b),
                ty: Type::Bool,
            }),
            ast::ExprKind::StrLit(s) => Some(ir::TypedExpr {
                kind: ir::ExprKind::StrLit(s.clone()),
                ty: Type::Str,
            }),
            ast::ExprKind::Some(inner) => {
                let expected_inner = match expected {
                    Some(Type::Option(t)) => Some((**t).clone()),
                    _ => None,
                };
                let ir_inner =
                    self.analyze_expr(inner, scopes, fn_sig, expected_inner.as_ref())?;
                self.mark_moved_if_own(inner, &ir_inner.ty, scopes);
                let ty = Type::Option(Box::new(ir_inner.ty.clone()));
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Some(Box::new(ir_inner)),
                    ty,
                })
            }
            ast::ExprKind::None { ty_arg } => {
                let inner_ty = match ty_arg {
                    Some(t) => self.resolve_type(t, expr.span),
                    None => match expected {
                        Some(Type::Option(t)) => (**t).clone(),
                        _ => {
                            self.error(
                                "E0101",
                                "cannot infer type argument for `None`",
                                expr.span,
                                Some("add a type annotation like `x: Option[int] = None`"),
                            );
                            return None;
                        }
                    },
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::None,
                    ty: Type::Option(Box::new(inner_ty)),
                })
            }
            ast::ExprKind::Ok {
                ok_ty,
                err_ty,
                expr: inner,
            } => {
                let (exp_ok, exp_err) = match (ok_ty, err_ty, expected) {
                    (Some(o), Some(e), _) => (
                        Some(self.resolve_type(o, expr.span)),
                        Some(self.resolve_type(e, expr.span)),
                    ),
                    (_, _, Some(Type::Result(o, e))) => (Some((**o).clone()), Some((**e).clone())),
                    _ => (None, None),
                };
                let ir_inner = self.analyze_expr(inner, scopes, fn_sig, exp_ok.as_ref())?;
                self.mark_moved_if_own(inner, &ir_inner.ty, scopes);
                let final_ok = match exp_ok {
                    Some(o) => {
                        if o != ir_inner.ty {
                            self.error(
                                "E0101",
                                format!("`Ok` value type mismatch: expected `{}`, got `{}`", o, ir_inner.ty),
                                expr.span,
                                None,
                            );
                        }
                        o
                    }
                    None => ir_inner.ty.clone(),
                };
                let final_err = match exp_err {
                    Some(e) => e,
                    None => {
                        self.error(
                            "E0101",
                            "cannot infer error type `E` for `Ok(...)`",
                            expr.span,
                            Some("add a `Result[T, E]` type annotation"),
                        );
                        return None;
                    }
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Ok(Box::new(ir_inner)),
                    ty: Type::Result(Box::new(final_ok), Box::new(final_err)),
                })
            }
            ast::ExprKind::Err {
                ok_ty,
                err_ty,
                expr: inner,
            } => {
                let (exp_ok, exp_err) = match (ok_ty, err_ty, expected) {
                    (Some(o), Some(e), _) => (
                        Some(self.resolve_type(o, expr.span)),
                        Some(self.resolve_type(e, expr.span)),
                    ),
                    (_, _, Some(Type::Result(o, e))) => (Some((**o).clone()), Some((**e).clone())),
                    _ => (None, None),
                };
                let ir_inner = self.analyze_expr(inner, scopes, fn_sig, exp_err.as_ref())?;
                self.mark_moved_if_own(inner, &ir_inner.ty, scopes);
                let final_err = match exp_err {
                    Some(e) => {
                        if e != ir_inner.ty {
                            self.error(
                                "E0101",
                                format!("`Err` value type mismatch: expected `{}`, got `{}`", e, ir_inner.ty),
                                expr.span,
                                None,
                            );
                        }
                        e
                    }
                    None => ir_inner.ty.clone(),
                };
                let final_ok = match exp_ok {
                    Some(o) => o,
                    None => {
                        self.error(
                            "E0101",
                            "cannot infer ok type `T` for `Err(...)`",
                            expr.span,
                            Some("add a `Result[T, E]` type annotation"),
                        );
                        return None;
                    }
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Err(Box::new(ir_inner)),
                    ty: Type::Result(Box::new(final_ok), Box::new(final_err)),
                })
            }
            ast::ExprKind::Var(name) => {
                if name.contains("::") {
                    if let Some((enum_name, variant, fields)) = self.split_enum_variant(name) {
                        if !fields.is_empty() {
                            self.error(
                                "E0101",
                                format!(
                                    "enum variant `{}::{}` requires {} payload argument(s)",
                                    enum_name,
                                    variant,
                                    fields.len()
                                ),
                                expr.span,
                                None,
                            );
                        }
                        return Some(ir::TypedExpr {
                            kind: ir::ExprKind::EnumLit {
                                enum_name: enum_name.clone(),
                                variant,
                                args: Vec::new(),
                            },
                            ty: Type::Enum(enum_name),
                        });
                    }
                }
                let info = match Self::lookup_var(scopes, name) {
                    Some(v) => v.clone(),
                    None => {
                        self.error(
                            "E0102",
                            format!("undefined variable `{}`", name),
                            expr.span,
                            crate::diag::name_hint(name, scopes.iter().flat_map(|scope|scope.keys())).as_deref(),
                        );
                        return None;
                    }
                };
                if self.states.contains_key(name) && fn_sig.effect != Effect::Dom && fn_sig.effect != Effect::Async {
                    self.error(
                        "E0106",
                        format!(
                            "cannot access reactive state `{}` inside `!{}` function",
                            name,
                            fn_sig.effect.as_str()
                        ),
                        expr.span,
                        Some("mark the enclosing function as `!dom`"),
                    );
                }
                if info.moved {
                    self.error(
                        "E0104",
                        format!("use of moved value `{}`", name),
                        expr.span,
                        Some("pass by `ref` instead of `own` if you need to use it again"),
                    );
                }
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Var(name.clone()),
                    ty: info.ty,
                })
            }
            ast::ExprKind::Unary { op, expr: inner } => {
                let ir_inner = self.analyze_expr(inner, scopes, fn_sig, None)?;
                let ty = match op {
                    UnaryOp::Neg => {
                        if !matches!(ir_inner.ty, Type::Int | Type::Float) {
                            self.error(
                                "E0101",
                                format!("unary `-` requires `int` or `float`, got `{}`", ir_inner.ty),
                                expr.span,
                                None,
                            );
                        }
                        ir_inner.ty.clone()
                    }
                    UnaryOp::Not => {
                        if ir_inner.ty != Type::Bool {
                            self.error(
                                "E0101",
                                format!("unary `!` requires `bool`, got `{}`", ir_inner.ty),
                                expr.span,
                                None,
                            );
                        }
                        Type::Bool
                    }
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Unary {
                        op: *op,
                        expr: Box::new(ir_inner),
                    },
                    ty,
                })
            }
            ast::ExprKind::Binary { op, left, right } => {
                let ir_left = self.analyze_expr(left, scopes, fn_sig, None)?;
                let ir_right = self.analyze_expr(right, scopes, fn_sig, Some(&ir_left.ty))?;
                let ty = match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                        if ir_left.ty != ir_right.ty
                            || !matches!(ir_left.ty, Type::Int | Type::Float)
                        {
                            self.error(
                                "E0101",
                                format!(
                                    "operator `{}` requires matching `int` or `float` operands, got `{}` and `{}`",
                                    op.as_str(),
                                    ir_left.ty,
                                    ir_right.ty
                                ),
                                expr.span,
                                None,
                            );
                        }
                        ir_left.ty.clone()
                    }
                    BinOp::Eq | BinOp::Ne => {
                        if ir_left.ty != ir_right.ty {
                            self.error(
                                "E0101",
                                format!(
                                    "operator `{}` requires matching operand types, got `{}` and `{}`",
                                    op.as_str(),
                                    ir_left.ty,
                                    ir_right.ty
                                ),
                                expr.span,
                                None,
                            );
                        }
                        Type::Bool
                    }
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        if ir_left.ty != ir_right.ty
                            || !matches!(ir_left.ty, Type::Int | Type::Float)
                        {
                            self.error(
                                "E0101",
                                format!(
                                    "comparison `{}` requires matching `int` or `float` operands, got `{}` and `{}`",
                                    op.as_str(),
                                    ir_left.ty,
                                    ir_right.ty
                                ),
                                expr.span,
                                None,
                            );
                        }
                        Type::Bool
                    }
                    BinOp::And | BinOp::Or => {
                        if ir_left.ty != Type::Bool || ir_right.ty != Type::Bool {
                            self.error(
                                "E0101",
                                format!(
                                    "logical `{}` requires `bool` operands, got `{}` and `{}`",
                                    op.as_str(),
                                    ir_left.ty,
                                    ir_right.ty
                                ),
                                expr.span,
                                None,
                            );
                        }
                        Type::Bool
                    }
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Binary {
                        op: *op,
                        left: Box::new(ir_left),
                        right: Box::new(ir_right),
                    },
                    ty,
                })
            }
            ast::ExprKind::ListLit(items) => {
                let expected_elem = match expected {
                    Some(Type::List(inner)) => Some((**inner).clone()),
                    _ => None,
                };
                if items.is_empty() {
                    let elem_ty = match expected_elem {
                        Some(t) => t,
                        None => {
                            self.error(
                                "E0101",
                                "cannot infer element type of empty list literal `[]`",
                                expr.span,
                                Some("add an explicit type annotation like `xs: list[int] = []`"),
                            );
                            return None;
                        }
                    };
                    return Some(ir::TypedExpr {
                        kind: ir::ExprKind::ListLit(Vec::new()),
                        ty: Type::List(Box::new(elem_ty)),
                    });
                }
                let mut ir_items = Vec::new();
                let first = self.analyze_expr(&items[0], scopes, fn_sig, expected_elem.as_ref())?;
                let elem_ty = first.ty.clone();
                ir_items.push(first);
                for item in &items[1..] {
                    let ir_item = self.analyze_expr(item, scopes, fn_sig, Some(&elem_ty))?;
                    if ir_item.ty != elem_ty {
                        self.error(
                            "E0101",
                            format!(
                                "list element type mismatch: expected `{}`, got `{}`",
                                elem_ty, ir_item.ty
                            ),
                            item.span,
                            None,
                        );
                    }
                    ir_items.push(ir_item);
                }
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::ListLit(ir_items),
                    ty: Type::List(Box::new(elem_ty)),
                })
            }
            ast::ExprKind::MapLit {
                key_ty,
                val_ty,
                entries,
            } => {
                let (exp_k, exp_v) = match (key_ty, val_ty, expected) {
                    (Some(k), Some(v), _) => (
                        Some(self.resolve_type(k, expr.span)),
                        Some(self.resolve_type(v, expr.span)),
                    ),
                    (_, _, Some(Type::Map(k, v))) => (Some((**k).clone()), Some((**v).clone())),
                    _ => (None, None),
                };
                if entries.is_empty() {
                    match (exp_k, exp_v) {
                        (Some(k), Some(v)) => {
                            self.check_hashable_key(&k, expr.span);
                            return Some(ir::TypedExpr {
                                kind: ir::ExprKind::MapLit(Vec::new()),
                                ty: Type::Map(Box::new(k), Box::new(v)),
                            });
                        }
                        _ => {
                            self.error(
                                "E0101",
                                "cannot infer key/value types of empty map literal `{}`",
                                expr.span,
                                Some("add a type annotation like `m: Map[str, int] = {}`"),
                            );
                            return None;
                        }
                    }
                }
                let mut ir_entries = Vec::new();
                let first_k = self.analyze_expr(&entries[0].0, scopes, fn_sig, exp_k.as_ref())?;
                let first_v = self.analyze_expr(&entries[0].1, scopes, fn_sig, exp_v.as_ref())?;
                let k_ty = exp_k.unwrap_or_else(|| first_k.ty.clone());
                let v_ty = exp_v.unwrap_or_else(|| first_v.ty.clone());
                self.check_hashable_key(&k_ty, entries[0].0.span);
                if first_k.ty != k_ty {
                    self.error("E0101", format!("map key type mismatch: expected `{}`, got `{}`", k_ty, first_k.ty), entries[0].0.span, None);
                }
                if first_v.ty != v_ty {
                    self.error("E0101", format!("map value type mismatch: expected `{}`, got `{}`", v_ty, first_v.ty), entries[0].1.span, None);
                }
                ir_entries.push((first_k, first_v));
                for (ke, ve) in &entries[1..] {
                    let ir_k = self.analyze_expr(ke, scopes, fn_sig, Some(&k_ty))?;
                    let ir_v = self.analyze_expr(ve, scopes, fn_sig, Some(&v_ty))?;
                    if ir_k.ty != k_ty {
                        self.error("E0101", format!("map key type mismatch: expected `{}`, got `{}`", k_ty, ir_k.ty), ke.span, None);
                    }
                    if ir_v.ty != v_ty {
                        self.error("E0101", format!("map value type mismatch: expected `{}`, got `{}`", v_ty, ir_v.ty), ve.span, None);
                    }
                    ir_entries.push((ir_k, ir_v));
                }
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::MapLit(ir_entries),
                    ty: Type::Map(Box::new(k_ty), Box::new(v_ty)),
                })
            }
            ast::ExprKind::Closure {
                params,
                ret_type,
                effect,
                body,
            } => {
                let (exp_params, exp_ret, exp_eff) = match expected {
                    Some(Type::Fn {
                        params: ep,
                        ret: er,
                        effect: ee,
                    }) => (Some(ep.clone()), Some((**er).clone()), Some(*ee)),
                    _ => (None, None, None),
                };
                let mut ir_params = Vec::new();
                let mut param_tys = Vec::new();
                scopes.push(HashMap::new());
                for (idx, cp) in params.iter().enumerate() {
                    let pty = match &cp.ty {
                        Some(t) => self.resolve_type(t, cp.span),
                        None => match exp_params.as_ref().and_then(|v| v.get(idx)) {
                            Some(t) => t.clone(),
                            None => {
                                self.error(
                                    "E0101",
                                    format!("cannot infer type of closure parameter `{}`", cp.name),
                                    cp.span,
                                    None,
                                );
                                Type::Int
                            }
                        },
                    };
                    let pmode = cp.mode.unwrap_or(PassMode::Own);
                    scopes.last_mut().unwrap().insert(
                        cp.name.clone(),
                        VarInfo {
                            ty: pty.clone(),
                            mutability: Mutability::Immut,
                            pass_mode: pmode,
                            moved: false,
                        },
                    );
                    param_tys.push(pty.clone());
                    ir_params.push(ir::Param {
                        name: cp.name.clone(),
                        mode: pmode,
                        ty: pty,
                    });
                }
                let resolved_eff = effect.or(exp_eff).unwrap_or(Effect::Pure);
                let decl_ret = ret_type
                    .as_ref()
                    .map(|t| self.resolve_type(t, expr.span))
                    .or(exp_ret);

                // Infer return type from single-return body if not yet known
                let closure_sig_ret = decl_ret.clone().unwrap_or(Type::Void);
                let mut ir_body = Vec::new();
                let mut inferred_ret = decl_ret.clone();
                let empty_mut = HashSet::new();
                if decl_ret.is_none() && body.len() == 1 {
                    if let ast::StmtKind::Return(Some(re)) = &body[0].kind {
                        let tmp_sig = FnSig {
                            is_async: false,
                            type_params: vec![],
                            params: vec![],
                            ret_type: Type::Void,
                            effect: resolved_eff,
                        };
                        if let Some(ir_re) = self.analyze_expr(re, scopes, &tmp_sig, None) {
                            inferred_ret = Some(ir_re.ty.clone());
                            ir_body.push(ir::Stmt::Return(Some(ir_re)));
                        }
                    }
                }
                if ir_body.is_empty() {
                    let closure_sig = FnSig {
                        is_async: false,
                        type_params: vec![],
                        params: vec![],
                        ret_type: inferred_ret.clone().unwrap_or(closure_sig_ret),
                        effect: resolved_eff,
                    };
                    ir_body = self.analyze_block(body, scopes, &closure_sig, &empty_mut);
                }
                scopes.pop();
                let final_ret = inferred_ret.unwrap_or(Type::Void);
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Closure {
                        params: ir_params,
                        ret_type: final_ret.clone(),
                        effect: resolved_eff,
                        body: ir_body,
                    },
                    ty: Type::Fn {
                        params: param_tys,
                        ret: Box::new(final_ret),
                        effect: resolved_eff,
                    },
                })
            }
            ast::ExprKind::MethodCall {
                receiver,
                method,
                args,
            } => self.analyze_method_call(receiver, method, args, expr.span, scopes, fn_sig),
            ast::ExprKind::Index { list, index } => {
                let ir_list = self.analyze_expr(list, scopes, fn_sig, None)?;
                let (idx_expected_ty, elem_ty) = match &ir_list.ty {
                    Type::List(inner) => (Type::Int, (**inner).clone()),
                    Type::Map(k, v) => ((**k).clone(), (**v).clone()),
                    other => {
                        self.error(
                            "E0101",
                            format!("cannot index into non-list/non-map type `{}`", other),
                            expr.span,
                            None,
                        );
                        return None;
                    }
                };
                let ir_idx = self.analyze_expr(index, scopes, fn_sig, Some(&idx_expected_ty))?;
                if ir_idx.ty != idx_expected_ty {
                    self.error(
                        "E0101",
                        format!("index must be `{}`, got `{}`", idx_expected_ty, ir_idx.ty),
                        index.span,
                        None,
                    );
                }
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::Index {
                        list: Box::new(ir_list),
                        index: Box::new(ir_idx),
                    },
                    ty: elem_ty,
                })
            }
            ast::ExprKind::FieldAccess { object, field } => {
                let ir_obj = self.analyze_expr(object, scopes, fn_sig, None)?;
                let field_ty = match &ir_obj.ty {
                    Type::Struct(sname) => {
                        match self
                            .structs
                            .get(sname)
                            .and_then(|si| si.fields.iter().find(|(n, _)| n == field))
                        {
                            Some((_, fty)) => fty.clone(),
                            None => {
                                self.error(
                                    "E0102",
                                    format!("struct `{}` has no field `{}`", sname, field),
                                    expr.span,
                                    None,
                                );
                                return None;
                            }
                        }
                    }
                    Type::GenericStruct(sname, targs) => {
                        match self.structs.get(sname).cloned() {
                            Some(si) => {
                                let subst: HashMap<String, Type> = si
                                    .type_params
                                    .iter()
                                    .cloned()
                                    .zip(targs.iter().cloned())
                                    .collect();
                                match si.fields.iter().find(|(n, _)| n == field) {
                                    Some((_, fty)) => substitute_type(fty, &subst),
                                    None => {
                                        self.error(
                                            "E0102",
                                            format!("struct `{}` has no field `{}`", sname, field),
                                            expr.span,
                                            None,
                                        );
                                        return None;
                                    }
                                }
                            }
                            None => {
                                self.error(
                                    "E0102",
                                    format!("undefined struct `{}`", sname),
                                    expr.span,
                                    None,
                                );
                                return None;
                            }
                        }
                    }
                    other => {
                        self.error(
                            "E0101",
                            format!("cannot access field `{}` on non-struct type `{}`", field, other),
                            expr.span,
                            None,
                        );
                        return None;
                    }
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::FieldAccess {
                        object: Box::new(ir_obj),
                        field: field.clone(),
                    },
                    ty: field_ty,
                })
            }
            ast::ExprKind::StructLit {
                name,
                type_args,
                fields,
            } => {
                let sinfo = match self.structs.get(name) {
                    Some(si) => si.clone(),
                    None => {
                        self.error(
                            "E0102",
                            format!("undefined struct `{}`", name),
                            expr.span,
                            None,
                        );
                        return None;
                    }
                };
                let mut subst: HashMap<String, Type> = HashMap::new();
                let mut resolved_targs: Vec<Type> = type_args
                    .iter()
                    .map(|t| self.resolve_type(t, expr.span))
                    .collect();
                if !sinfo.type_params.is_empty() {
                    if !resolved_targs.is_empty() {
                        if resolved_targs.len() != sinfo.type_params.len() {
                            self.error(
                                "E0101",
                                format!(
                                    "struct `{}` expects {} type argument(s), got {}",
                                    name,
                                    sinfo.type_params.len(),
                                    resolved_targs.len()
                                ),
                                expr.span,
                                None,
                            );
                        }
                        for (tp, ta) in sinfo.type_params.iter().zip(resolved_targs.iter()) {
                            subst.insert(tp.clone(), ta.clone());
                        }
                    } else if self.mode == Mode::StrictDya {
                        self.error(
                            "E0107",
                            format!("generic struct literal `{}` requires explicit type arguments in .dya", name),
                            expr.span,
                            None,
                        );
                    }
                }

                let mut provided: HashMap<String, ir::TypedExpr> = HashMap::new();
                for (fname, fval) in fields {
                    let expected_ty = sinfo
                        .fields
                        .iter()
                        .find(|(n, _)| n == fname)
                        .map(|(_, t)| substitute_type(t, &subst));
                    if expected_ty.is_none() {
                        self.error(
                            "E0102",
                            format!("struct `{}` has no field `{}`", name, fname),
                            fval.span,
                            None,
                        );
                        continue;
                    }
                    let hint_ty = expected_ty
                        .as_ref()
                        .filter(|t| !contains_type_param(t));
                    let ir_val = self.analyze_expr(fval, scopes, fn_sig, hint_ty)?;
                    if let Some(et) = &expected_ty {
                        if contains_type_param(et) {
                            unify_type_params(et, &ir_val.ty, &mut subst);
                        } else if ir_val.ty != *et {
                            self.error(
                                "E0101",
                                format!(
                                    "field `{}` of struct `{}` expects `{}`, got `{}`",
                                    fname, name, et, ir_val.ty
                                ),
                                fval.span,
                                None,
                            );
                        }
                    }
                    provided.insert(fname.clone(), ir_val);
                }
                if !sinfo.type_params.is_empty() && resolved_targs.is_empty() {
                    for tp in &sinfo.type_params {
                        if let Some(t) = subst.get(tp) {
                            resolved_targs.push(t.clone());
                        } else {
                            self.error(
                                "E0101",
                                format!("cannot infer type parameter `{}` for struct `{}`", tp, name),
                                expr.span,
                                None,
                            );
                        }
                    }
                }
                let mut ordered = Vec::new();
                for (fname, _) in &sinfo.fields {
                    if let Some(v) = provided.remove(fname) {
                        ordered.push((fname.clone(), v));
                    } else {
                        self.error(
                            "E0101",
                            format!("missing field `{}` in struct literal `{}`", fname, name),
                            expr.span,
                            None,
                        );
                    }
                }
                let ty = if resolved_targs.is_empty() {
                    Type::Struct(name.clone())
                } else {
                    Type::GenericStruct(name.clone(), resolved_targs.clone())
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::StructLit {
                        name: name.clone(),
                        type_args: resolved_targs,
                        fields: ordered,
                    },
                    ty,
                })
            }
            ast::ExprKind::Call {
                callee,
                type_args,
                args,
            } => {
                // Check if callee is an enum tuple variant constructor: Enum::Variant(...)
                if callee.contains("::") {
                    if let Some((enum_name, variant, field_tys)) = self.split_enum_variant(callee) {
                        if args.len() != field_tys.len() {
                            self.error(
                                "E0101",
                                format!(
                                    "enum variant `{}::{}` expects {} argument(s), got {}",
                                    enum_name,
                                    variant,
                                    field_tys.len(),
                                    args.len()
                                ),
                                expr.span,
                                None,
                            );
                            return None;
                        }
                        let mut ir_args = Vec::new();
                        for (arg, fty) in args.iter().zip(field_tys.iter()) {
                            if let Some(m) = arg.mode {
                                if m != PassMode::Own {
                                    self.error(
                                        "E0105",
                                        format!(
                                            "enum variant payload expects mode `own`, got `{}`",
                                            m.as_str()
                                        ),
                                        arg.span,
                                        None,
                                    );
                                }
                            }
                            let ir_e = self.analyze_expr(&arg.expr, scopes, fn_sig, Some(fty))?;
                            if ir_e.ty != *fty {
                                self.error(
                                    "E0101",
                                    format!(
                                        "enum variant `{}::{}` payload type mismatch: expected `{}`, got `{}`",
                                        enum_name, variant, fty, ir_e.ty
                                    ),
                                    arg.span,
                                    None,
                                );
                            }
                            self.mark_moved_if_own(&arg.expr, &ir_e.ty, scopes);
                            ir_args.push(ir_e);
                        }
                        return Some(ir::TypedExpr {
                            kind: ir::ExprKind::EnumLit {
                                enum_name: enum_name.clone(),
                                variant,
                                args: ir_args,
                            },
                            ty: Type::Enum(enum_name),
                        });
                    }
                }
                self.analyze_call(callee, type_args, args, expr.span, scopes, fn_sig)
            }
        }
    }

    fn analyze_method_call(
        &mut self,
        receiver: &ast::Expr,
        method: &str,
        args: &[ast::CallArg],
        span: Span,
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        fn_sig: &FnSig,
    ) -> Option<ir::TypedExpr> {
        let ir_recv = self.analyze_expr(receiver, scopes, fn_sig, None)?;
        let recv_ty = ir_recv.ty.clone();

        let check_mut_recv = |this: &mut Self, scopes: &[HashMap<String, VarInfo>]| {
            if let ast::ExprKind::Var(vname) = &receiver.kind {
                if let Some(info) = Self::lookup_var(scopes, vname) {
                    if info.mutability != Mutability::Mut {
                        this.error(
                            "E0103",
                            format!("cannot call mutating method `{}` on immutable variable `{}`", method, vname),
                            span,
                            Some("declare the variable with `mut`"),
                        );
                    }
                }
            }
        };

        let check_args = |this: &mut Self,
                          expected: &[(&str, PassMode, Type)],
                          scopes: &mut Vec<HashMap<String, VarInfo>>|
         -> Option<Vec<ir::CallArg>> {
            if args.len() != expected.len() {
                this.error(
                    "E0101",
                    format!(
                        "method `{}` expects {} argument(s), got {}",
                        method,
                        expected.len(),
                        args.len()
                    ),
                    span,
                    None,
                );
                return None;
            }
            let mut out = Vec::new();
            for (arg, (_, emode, ety)) in args.iter().zip(expected.iter()) {
                if let Some(amode) = arg.mode {
                    if amode != *emode {
                        this.error(
                            "E0105",
                            format!(
                                "method `{}` argument expects mode `{}`, got `{}`",
                                method,
                                emode.as_str(),
                                amode.as_str()
                            ),
                            arg.span,
                            None,
                        );
                    }
                }
                let ir_a = this.analyze_expr(&arg.expr, scopes, fn_sig, Some(ety))?;
                if ir_a.ty != *ety {
                    this.error(
                        "E0101",
                        format!(
                            "method `{}` argument type mismatch: expected `{}`, got `{}`",
                            method, ety, ir_a.ty
                        ),
                        arg.span,
                        None,
                    );
                }
                if *emode == PassMode::Own {
                    this.mark_moved_if_own(&arg.expr, &ir_a.ty, scopes);
                }
                out.push(ir::CallArg {
                    mode: *emode,
                    expr: ir_a,
                });
            }
            Some(out)
        };

        match &recv_ty {
            Type::Str => {
                let (ir_args, ret_ty) = match method {
                    "len" => (check_args(self, &[], scopes)?, Type::Int),
                    "trim" | "to_upper" | "to_lower" => (check_args(self, &[], scopes)?, Type::Str),
                    "parse_int" => (
                        check_args(self, &[], scopes)?,
                        Type::Result(Box::new(Type::Int), Box::new(Type::Str)),
                    ),
                    "split" => (
                        check_args(self, &[("sep", PassMode::Ref, Type::Str)], scopes)?,
                        Type::List(Box::new(Type::Str)),
                    ),
                    "contains" | "starts_with" | "ends_with" => (
                        check_args(self, &[("sub", PassMode::Ref, Type::Str)], scopes)?,
                        Type::Bool,
                    ),
                    "replace" => (
                        check_args(self, 
                            &[
                                ("from", PassMode::Ref, Type::Str),
                                ("to", PassMode::Ref, Type::Str),
                            ],
                            scopes,
                        )?,
                        Type::Str,
                    ),
                    _ => {
                        self.error("E0102", format!("type `str` has no method `{}`", method), span, None);
                        return None;
                    }
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::MethodCall {
                        receiver: Box::new(ir_recv),
                        method: method.to_string(),
                        args: ir_args,
                    },
                    ty: ret_ty,
                })
            }
            Type::List(elem_ty) => {
                let elem = (**elem_ty).clone();
                match method {
                    "len" => {
                        let ir_args = check_args(self, &[], scopes)?;
                        Some(ir::TypedExpr {
                            kind: ir::ExprKind::MethodCall {
                                receiver: Box::new(ir_recv),
                                method: method.to_string(),
                                args: ir_args,
                            },
                            ty: Type::Int,
                        })
                    }
                    "push" => {
                        check_mut_recv(self, scopes);
                        let ir_args = check_args(self, &[("val", PassMode::Own, elem)], scopes)?;
                        Some(ir::TypedExpr {
                            kind: ir::ExprKind::MethodCall {
                                receiver: Box::new(ir_recv),
                                method: method.to_string(),
                                args: ir_args,
                            },
                            ty: Type::Void,
                        })
                    }
                    "pop" => {
                        check_mut_recv(self, scopes);
                        let ir_args = check_args(self, &[], scopes)?;
                        Some(ir::TypedExpr {
                            kind: ir::ExprKind::MethodCall {
                                receiver: Box::new(ir_recv),
                                method: method.to_string(),
                                args: ir_args,
                            },
                            ty: Type::Option(Box::new(elem)),
                        })
                    }
                    "contains" => {
                        let ir_args = check_args(self, &[("val", PassMode::Ref, elem)], scopes)?;
                        Some(ir::TypedExpr {
                            kind: ir::ExprKind::MethodCall {
                                receiver: Box::new(ir_recv),
                                method: method.to_string(),
                                args: ir_args,
                            },
                            ty: Type::Bool,
                        })
                    }
                    "join" => {
                        if elem != Type::Str {
                            self.error("E0101", "`join` is only valid on `list<str>`", span, None);
                        }
                        let ir_args = check_args(self, &[("sep", PassMode::Ref, Type::Str)], scopes)?;
                        Some(ir::TypedExpr {
                            kind: ir::ExprKind::MethodCall {
                                receiver: Box::new(ir_recv),
                                method: method.to_string(),
                                args: ir_args,
                            },
                            ty: Type::Str,
                        })
                    }
                    "map" => {
                        if args.len() != 1 {
                            self.error("E0101", "`map` expects 1 closure argument", span, None);
                            return None;
                        }
                        let arg = &args[0];
                        if let Some(m) = arg.mode {
                            if m != PassMode::Own {
                                self.error("E0105", "`map` closure expects mode `own`", arg.span, None);
                            }
                        }
                        let hint = Type::Fn {
                            params: vec![elem],
                            ret: Box::new(Type::Void),
                            effect: Effect::Pure,
                        };
                        let ir_fn = if matches!(arg.expr.kind, ast::ExprKind::Closure { ret_type: None, .. }) {
                            // Infer return type from closure body
                            let mut tmp_hint = hint;
                            if let Type::Fn { ref mut params, .. } = tmp_hint {
                                let _ = params;
                            }
                            self.analyze_closure_with_param_types(&arg.expr, &[(*elem_ty).as_ref().clone()], None, scopes)?
                        } else {
                            self.analyze_expr(&arg.expr, scopes, fn_sig, Some(&hint))?
                        };
                        let out_elem = match &ir_fn.ty {
                            Type::Fn { ret, effect, .. } => {
                                if *effect != Effect::Pure && fn_sig.effect == Effect::Pure {
                                    self.error("E0106", "cannot pass non-pure closure to `map` inside `!pure` function", arg.span, None);
                                }
                                (**ret).clone()
                            }
                            other => {
                                self.error("E0101", format!("`map` expects a closure, got `{}`", other), arg.span, None);
                                return None;
                            }
                        };
                        Some(ir::TypedExpr {
                            kind: ir::ExprKind::MethodCall {
                                receiver: Box::new(ir_recv),
                                method: "map".to_string(),
                                args: vec![ir::CallArg {
                                    mode: PassMode::Own,
                                    expr: ir_fn,
                                }],
                            },
                            ty: Type::List(Box::new(out_elem)),
                        })
                    }
                    "filter" | "any" | "all" => {
                        if args.len() != 1 {
                            self.error("E0101", format!("`{}` expects 1 closure argument", method), span, None);
                            return None;
                        }
                        let arg = &args[0];
                        if let Some(m) = arg.mode {
                            if m != PassMode::Own {
                                self.error("E0105", format!("`{}` closure expects mode `own`", method), arg.span, None);
                            }
                        }
                        let hint = Type::Fn {
                            params: vec![elem.clone()],
                            ret: Box::new(Type::Bool),
                            effect: Effect::Pure,
                        };
                        let ir_fn = self.analyze_expr(&arg.expr, scopes, fn_sig, Some(&hint))?;
                        match &ir_fn.ty {
                            Type::Fn { ret, effect, .. } => {
                                if **ret != Type::Bool {
                                    self.error("E0101", format!("`{}` closure must return `bool`, got `{}`", method, ret), arg.span, None);
                                }
                                if *effect != Effect::Pure && fn_sig.effect == Effect::Pure {
                                    self.error("E0106", format!("cannot pass non-pure closure to `{}` inside `!pure` function", method), arg.span, None);
                                }
                            }
                            other => {
                                self.error("E0101", format!("`{}` expects a closure, got `{}`", method, other), arg.span, None);
                                return None;
                            }
                        }
                        let ret_ty = if method == "filter" {
                            Type::List(Box::new(elem))
                        } else {
                            Type::Bool
                        };
                        Some(ir::TypedExpr {
                            kind: ir::ExprKind::MethodCall {
                                receiver: Box::new(ir_recv),
                                method: method.to_string(),
                                args: vec![ir::CallArg {
                                    mode: PassMode::Own,
                                    expr: ir_fn,
                                }],
                            },
                            ty: ret_ty,
                        })
                    }
                    _ => {
                        self.error("E0102", format!("type `list<{}>` has no method `{}`", elem, method), span, None);
                        return None;
                    }
                }
            }
            Type::Map(k_ty, v_ty) => {
                let k = (**k_ty).clone();
                let v = (**v_ty).clone();
                let (ir_args, ret_ty) = match method {
                    "len" => (check_args(self, &[], scopes)?, Type::Int),
                    "get" => (check_args(self, &[("key", PassMode::Ref, k)], scopes)?, Type::Option(Box::new(v))),
                    "insert" => {
                        check_mut_recv(self, scopes);
                        (check_args(self, &[("key", PassMode::Own, k), ("val", PassMode::Own, v)], scopes)?, Type::Void)
                    }
                    "remove" => {
                        check_mut_recv(self, scopes);
                        (check_args(self, &[("key", PassMode::Ref, k)], scopes)?, Type::Option(Box::new(v)))
                    }
                    "contains_key" => (check_args(self, &[("key", PassMode::Ref, k)], scopes)?, Type::Bool),
                    "keys" => (check_args(self, &[], scopes)?, Type::List(Box::new(k))),
                    _ => {
                        self.error("E0102", format!("type `Map<{}, {}>` has no method `{}`", k, v, method), span, None);
                        return None;
                    }
                };
                Some(ir::TypedExpr {
                    kind: ir::ExprKind::MethodCall {
                        receiver: Box::new(ir_recv),
                        method: method.to_string(),
                        args: ir_args,
                    },
                    ty: ret_ty,
                })
            }
            other => {
                self.error("E0102", format!("type `{}` has no method `{}`", other, method), span, None);
                None
            }
        }
    }

    fn analyze_closure_with_param_types(
        &mut self,
        expr: &ast::Expr,
        param_tys: &[Type],
        expected_ret: Option<&Type>,
        scopes: &mut Vec<HashMap<String, VarInfo>>,
    ) -> Option<ir::TypedExpr> {
        let ast::ExprKind::Closure {
            params,
            ret_type,
            effect,
            body,
        } = &expr.kind
        else {
            return None;
        };
        let mut ir_params = Vec::new();
        let mut p_tys = Vec::new();
        scopes.push(HashMap::new());
        for (idx, cp) in params.iter().enumerate() {
            let pty = cp
                .ty
                .as_ref()
                .map(|t| self.resolve_type(t, cp.span))
                .or_else(|| param_tys.get(idx).cloned())
                .unwrap_or(Type::Int);
            let pmode = cp.mode.unwrap_or(PassMode::Own);
            scopes.last_mut().unwrap().insert(
                cp.name.clone(),
                VarInfo {
                    ty: pty.clone(),
                    mutability: Mutability::Immut,
                    pass_mode: pmode,
                    moved: false,
                },
            );
            p_tys.push(pty.clone());
            ir_params.push(ir::Param {
                name: cp.name.clone(),
                mode: pmode,
                ty: pty,
            });
        }
        let resolved_eff = effect.unwrap_or(Effect::Pure);
        let decl_ret = ret_type
            .as_ref()
            .map(|t| self.resolve_type(t, expr.span))
            .or_else(|| expected_ret.cloned());
        let mut ir_body = Vec::new();
        let mut final_ret = decl_ret.clone().unwrap_or(Type::Void);
        if decl_ret.is_none() && body.len() == 1 {
            if let ast::StmtKind::Return(Some(re)) = &body[0].kind {
                let tmp_sig = FnSig {
                    is_async: false,
                    type_params: vec![],
                    params: vec![],
                    ret_type: Type::Void,
                    effect: resolved_eff,
                };
                if let Some(ir_re) = self.analyze_expr(re, scopes, &tmp_sig, None) {
                    final_ret = ir_re.ty.clone();
                    ir_body.push(ir::Stmt::Return(Some(ir_re)));
                }
            }
        }
        if ir_body.is_empty() {
            let tmp_sig = FnSig {
                is_async: false,
                type_params: vec![],
                params: vec![],
                ret_type: final_ret.clone(),
                effect: resolved_eff,
            };
            let empty_mut = HashSet::new();
            ir_body = self.analyze_block(body, scopes, &tmp_sig, &empty_mut);
        }
        scopes.pop();
        Some(ir::TypedExpr {
            kind: ir::ExprKind::Closure {
                params: ir_params,
                ret_type: final_ret.clone(),
                effect: resolved_eff,
                body: ir_body,
            },
            ty: Type::Fn {
                params: p_tys,
                ret: Box::new(final_ret),
                effect: resolved_eff,
            },
        })
    }

    fn analyze_call(
        &mut self,
        callee: &str,
        type_args: &[Type],
        args: &[ast::CallArg],
        span: Span,
        scopes: &mut Vec<HashMap<String, VarInfo>>,
        fn_sig: &FnSig,
    ) -> Option<ir::TypedExpr> {
        if callee == "assert" {
            if args.len() != 1 {
                self.error(
                    "E0101",
                    format!("`assert` expects 1 argument, got {}", args.len()),
                    span,
                    None,
                );
                return None;
            }
            let arg = &args[0];
            if let Some(m) = arg.mode {
                if m != PassMode::Own {
                    self.error(
                        "E0105",
                        format!("`assert` expects mode `own`, got `{}`", m.as_str()),
                        arg.span,
                        None,
                    );
                }
            }
            let ir_arg = self.analyze_expr(&arg.expr, scopes, fn_sig, Some(&Type::Bool))?;
            if ir_arg.ty != Type::Bool {
                self.error(
                    "E0101",
                    format!("`assert` expects `bool`, got `{}`", ir_arg.ty),
                    arg.span,
                    None,
                );
            }
            return Some(ir::TypedExpr {
                kind: ir::ExprKind::Call {
                    callee: "assert".to_string(),
                    type_args: vec![],
                    args: vec![ir::CallArg {
                        mode: PassMode::Own,
                        expr: ir_arg,
                    }],
                },
                ty: Type::Void,
            });
        }

        if callee == "assert_eq" {
            if args.len() != 2 {
                self.error(
                    "E0101",
                    format!("`assert_eq` expects 2 arguments, got {}", args.len()),
                    span,
                    None,
                );
                return None;
            }
            let a0 = &args[0];
            let a1 = &args[1];
            for a in [a0, a1] {
                if let Some(m) = a.mode {
                    if m != PassMode::Ref {
                        self.error(
                            "E0105",
                            format!("`assert_eq` expects mode `ref`, got `{}`", m.as_str()),
                            a.span,
                            None,
                        );
                    }
                }
            }
            let ir0 = self.analyze_expr(&a0.expr, scopes, fn_sig, None)?;
            let ir1 = self.analyze_expr(&a1.expr, scopes, fn_sig, Some(&ir0.ty))?;
            if ir0.ty != ir1.ty {
                self.error(
                    "E0101",
                    format!(
                        "`assert_eq` requires matching types, got `{}` and `{}`",
                        ir0.ty, ir1.ty
                    ),
                    span,
                    None,
                );
            }
            return Some(ir::TypedExpr {
                kind: ir::ExprKind::Call {
                    callee: "assert_eq".to_string(),
                    type_args: vec![],
                    args: vec![
                        ir::CallArg {
                            mode: PassMode::Ref,
                            expr: ir0,
                        },
                        ir::CallArg {
                            mode: PassMode::Ref,
                            expr: ir1,
                        },
                    ],
                },
                ty: Type::Void,
            });
        }

        if callee == "print" {
            if fn_sig.effect == Effect::Pure {
                self.error(
                    "E0106",
                    "cannot call `!io` builtin `print` inside a `!pure` function",
                    span,
                    Some("mark the enclosing function as `!io`"),
                );
            }
            if args.len() != 1 {
                self.error(
                    "E0101",
                    format!("`print` expects 1 argument, got {}", args.len()),
                    span,
                    None,
                );
                return None;
            }
            let arg = &args[0];
            if let Some(m) = arg.mode {
                if m != PassMode::Ref {
                    self.error(
                        "E0105",
                        format!("`print` expects argument mode `ref`, got `{}`", m.as_str()),
                        arg.span,
                        Some("pass the argument with `ref`"),
                    );
                }
            }
            let ir_arg = self.analyze_expr(&arg.expr, scopes, fn_sig, None)?;
            return Some(ir::TypedExpr {
                kind: ir::ExprKind::Call {
                    callee: "print".to_string(),
                    type_args: vec![],
                    args: vec![ir::CallArg {
                        mode: PassMode::Ref,
                        expr: ir_arg,
                    }],
                },
                ty: Type::Void,
            });
        }

        if callee == "len" {
            if args.len() != 1 {
                self.error(
                    "E0101",
                    format!("`len` expects 1 argument, got {}", args.len()),
                    span,
                    None,
                );
                return None;
            }
            let arg = &args[0];
            if let Some(m) = arg.mode {
                if m != PassMode::Ref {
                    self.error(
                        "E0105",
                        format!("`len` expects argument mode `ref`, got `{}`", m.as_str()),
                        arg.span,
                        None,
                    );
                }
            }
            let ir_arg = self.analyze_expr(&arg.expr, scopes, fn_sig, None)?;
            if !matches!(ir_arg.ty, Type::List(_) | Type::Str) {
                self.error(
                    "E0101",
                    format!("`len` expects `list<T>` or `str`, got `{}`", ir_arg.ty),
                    arg.span,
                    None,
                );
            }
            return Some(ir::TypedExpr {
                kind: ir::ExprKind::Call {
                    callee: "len".to_string(),
                    type_args: vec![],
                    args: vec![ir::CallArg {
                        mode: PassMode::Ref,
                        expr: ir_arg,
                    }],
                },
                ty: Type::Int,
            });
        }

        if callee == "push" {
            if args.len() != 2 {
                self.error(
                    "E0101",
                    format!("`push` expects 2 arguments, got {}", args.len()),
                    span,
                    None,
                );
                return None;
            }
            let list_arg = &args[0];
            if let Some(m) = list_arg.mode {
                if m != PassMode::MutRef {
                    self.error(
                        "E0105",
                        format!(
                            "`push` first argument expects mode `mutref`, got `{}`",
                            m.as_str()
                        ),
                        list_arg.span,
                        None,
                    );
                }
            }
            self.check_mutref_arg(&list_arg.expr, scopes);
            let ir_list = self.analyze_expr(&list_arg.expr, scopes, fn_sig, None)?;
            let elem_ty = match &ir_list.ty {
                Type::List(inner) => (**inner).clone(),
                other => {
                    self.error(
                        "E0101",
                        format!("`push` first argument must be `list<T>`, got `{}`", other),
                        list_arg.span,
                        None,
                    );
                    return None;
                }
            };
            let val_arg = &args[1];
            if let Some(m) = val_arg.mode {
                if m != PassMode::Own {
                    self.error(
                        "E0105",
                        format!(
                            "`push` second argument expects mode `own`, got `{}`",
                            m.as_str()
                        ),
                        val_arg.span,
                        None,
                    );
                }
            }
            let ir_val = self.analyze_expr(&val_arg.expr, scopes, fn_sig, Some(&elem_ty))?;
            if ir_val.ty != elem_ty {
                self.error(
                    "E0101",
                    format!(
                        "`push` value type mismatch: expected `{}`, got `{}`",
                        elem_ty, ir_val.ty
                    ),
                    val_arg.span,
                    None,
                );
            }
            self.mark_moved_if_own(&val_arg.expr, &ir_val.ty, scopes);
            return Some(ir::TypedExpr {
                kind: ir::ExprKind::Call {
                    callee: "push".to_string(),
                    type_args: vec![],
                    args: vec![
                        ir::CallArg {
                            mode: PassMode::MutRef,
                            expr: ir_list,
                        },
                        ir::CallArg {
                            mode: PassMode::Own,
                            expr: ir_val,
                        },
                    ],
                },
                ty: Type::Void,
            });
        }

        for std_sub in ["fs", "env", "math", "time", "json", "http", "auth", "db", "sql", "ue", "web", "three", "audio"] {
            let prefix = format!("std::{}::", std_sub);
            if callee.starts_with(&prefix) && !self.imported_std.contains(std_sub) {
                self.error(
                    "E0111",
                    format!("cannot call `{}` without importing `std::{}`", callee, std_sub),
                    span,
                    Some(&format!(
                        "add `import std::{}` (in .dyh) or `use std::{};` (in .dya)",
                        std_sub, std_sub
                    )),
                );
                return None;
            }
        }

        if callee.starts_with("game::") && !self.imported_game {
            self.error(
                "E0111",
                format!("cannot call `{}` without importing `game`", callee),
                span,
                Some("add `import game` (in .dyh) or `use game;` (in .dya)"),
            );
            return None;
        }

        let target_sig = match self.fns.get(callee) {
            Some(s) => s.clone(),
            None => {
                self.error(
                    "E0102",
                    format!("undefined function `{}`", callee),
                    span,
                    crate::diag::name_hint(callee, self.fns.keys()).as_deref(),
                );
                return None;
            }
        };

        if target_sig.effect == Effect::Io
            && !(fn_sig.effect == Effect::Dom && (callee == "std::time::now_ms" || callee.starts_with("std::ue::")))
            && fn_sig.effect != Effect::Io
            && fn_sig.effect != Effect::Async
        {
            self.error(
                "E0106",
                format!(
                    "cannot call `!io` function `{}` inside `!{}` function",
                    callee,
                    fn_sig.effect.as_str()
                ),
                span,
                Some("mark the enclosing function as `!io` or `!async`"),
            );
        }
        if target_sig.effect == Effect::Async && fn_sig.effect != Effect::Async {
            self.error(
                "E0106",
                format!(
                    "cannot call `!async` function `{}` inside `!{}` function",
                    callee,
                    fn_sig.effect.as_str()
                ),
                span,
                Some("mark the enclosing function as `async fn` (`!async`)"),
            );
        }
        if target_sig.effect == Effect::Dom && fn_sig.effect != Effect::Dom && fn_sig.effect != Effect::Async {
            self.error(
                "E0106",
                format!(
                    "cannot call `!dom` function `{}` inside `!{}` function",
                    callee,
                    fn_sig.effect.as_str()
                ),
                span,
                Some("mark the enclosing function as `!dom`"),
            );
        }

        if args.len() != target_sig.params.len() {
            self.error(
                "E0101",
                format!(
                    "function `{}` expects {} arguments, got {}",
                    callee,
                    target_sig.params.len(),
                    args.len()
                ),
                span,
                None,
            );
            return None;
        }

        let mut subst: HashMap<String, Type> = HashMap::new();
        let mut resolved_targs: Vec<Type> = type_args
            .iter()
            .map(|t| self.resolve_type(t, span))
            .collect();
        if !target_sig.type_params.is_empty() {
            if !resolved_targs.is_empty() {
                if resolved_targs.len() != target_sig.type_params.len() {
                    self.error(
                        "E0101",
                        format!(
                            "function `{}` expects {} type argument(s), got {}",
                            callee,
                            target_sig.type_params.len(),
                            resolved_targs.len()
                        ),
                        span,
                        None,
                    );
                }
                for (tp, ta) in target_sig.type_params.iter().zip(resolved_targs.iter()) {
                    subst.insert(tp.clone(), ta.clone());
                }
            } else if self.mode == Mode::StrictDya {
                self.error(
                    "E0107",
                    format!("generic call `{}` requires explicit type arguments in .dya", callee),
                    span,
                    None,
                );
            }
        }

        let mut ir_args = Vec::new();
        for (arg, (pname, expected_mode, raw_expected_ty)) in
            args.iter().zip(target_sig.params.iter())
        {
            if let Some(actual_mode) = arg.mode {
                if actual_mode != *expected_mode {
                    self.error(
                        "E0105",
                        format!(
                            "borrow mode mismatch for parameter `{}` of `{}`: expected `{}`, got `{}`",
                            pname,
                            callee,
                            expected_mode.as_str(),
                            actual_mode.as_str()
                        ),
                        arg.span,
                        None,
                    );
                }
            }
            if *expected_mode == PassMode::MutRef {
                self.check_mutref_arg(&arg.expr, scopes);
            }
            let expected_ty = substitute_type(raw_expected_ty, &subst);
            let hint_ty = if contains_type_param(&expected_ty) {
                None
            } else {
                Some(&expected_ty)
            };
            let ir_expr = self.analyze_expr(&arg.expr, scopes, fn_sig, hint_ty)?;
            if contains_type_param(&expected_ty) {
                unify_type_params(&expected_ty, &ir_expr.ty, &mut subst);
            }
            let final_expected_ty = substitute_type(raw_expected_ty, &subst);
            if ir_expr.ty != final_expected_ty {
                self.error(
                    "E0101",
                    format!(
                        "argument type mismatch for parameter `{}` of `{}`: expected `{}`, got `{}`",
                        pname, callee, final_expected_ty, ir_expr.ty
                    ),
                    arg.span,
                    None,
                );
            }
            if *expected_mode == PassMode::Own {
                self.mark_moved_if_own(&arg.expr, &ir_expr.ty, scopes);
            }
            ir_args.push(ir::CallArg {
                mode: *expected_mode,
                expr: ir_expr,
            });
        }

        if !target_sig.type_params.is_empty() && resolved_targs.is_empty() {
            for tp in &target_sig.type_params {
                if let Some(t) = subst.get(tp) {
                    resolved_targs.push(t.clone());
                } else {
                    self.error(
                        "E0101",
                        format!("cannot infer type parameter `{}` for `{}`", tp, callee),
                        span,
                        None,
                    );
                }
            }
        }

        let ret_ty = substitute_type(&target_sig.ret_type, &subst);
        Some(ir::TypedExpr {
            kind: ir::ExprKind::Call {
                callee: callee.to_string(),
                type_args: resolved_targs,
                args: ir_args,
            },
            ty: ret_ty,
        })
    }

    fn check_mutref_arg(&mut self, expr: &ast::Expr, scopes: &[HashMap<String, VarInfo>]) {
        if let ast::ExprKind::Var(name) = &expr.kind {
            if let Some(info) = Self::lookup_var(scopes, name) {
                if info.mutability != Mutability::Mut {
                    self.error(
                        "E0103",
                        format!("cannot borrow immutable variable `{}` as `mutref`", name),
                        expr.span,
                        Some("declare the variable with `mut` or pass parameter as `mutref`"),
                    );
                }
            }
        } else {
            self.error(
                "E0105",
                "`mutref` argument must be a mutable variable",
                expr.span,
                None,
            );
        }
    }

    fn mark_moved_if_own(
        &mut self,
        expr: &ast::Expr,
        ty: &Type,
        scopes: &mut [HashMap<String, VarInfo>],
    ) {
        if !ty.is_copy() {
            if let ast::ExprKind::Var(name) = &expr.kind {
                if self.states.contains_key(name) {
                    return;
                }
                if let Some(info) = Self::lookup_var_mut(scopes, name) {
                    if info.pass_mode != PassMode::Own {
                        self.error(
                            "E0104",
                            format!("cannot move out of borrowed variable `{}`", name),
                            expr.span,
                            None,
                        );
                    } else {
                        info.moved = true;
                    }
                }
            }
        }
    }
}

fn block_always_returns(stmts: &[ir::Stmt]) -> bool {
    for stmt in stmts {
        match stmt {
            ir::Stmt::Return(_) => return true,
            ir::Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                if !else_body.is_empty()
                    && block_always_returns(then_body)
                    && block_always_returns(else_body)
                {
                    return true;
                }
            }
            ir::Stmt::Match { arms, .. } => {
                if !arms.is_empty() && arms.iter().all(|a| block_always_returns(&a.body)) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn collect_mutated_vars(stmts: &[ast::Stmt]) -> HashSet<String> {
    let mut declared: HashSet<String> = HashSet::new();
    let mut mutated: HashSet<String> = HashSet::new();
    collect_mutated_inner(stmts, &mut declared, &mut mutated);
    mutated
}

fn collect_mutated_inner(
    stmts: &[ast::Stmt],
    declared: &mut HashSet<String>,
    mutated: &mut HashSet<String>,
) {
    for stmt in stmts {
        match &stmt.kind {
            ast::StmtKind::Let {
                name,
                mutability,
                ty,
                init,
            } => {
                if mutability.is_none() && ty.is_none() && declared.contains(name) {
                    mutated.insert(name.clone());
                } else {
                    declared.insert(name.clone());
                }
                collect_push_mutated_expr(init, mutated);
            }
            ast::StmtKind::Assign { target, value, .. } => {
                match target {
                    ast::AssignTarget::Var(n)
                    | ast::AssignTarget::Field { object: n, .. }
                    | ast::AssignTarget::Index { list: n, .. } => {
                        mutated.insert(n.clone());
                    }
                }
                collect_push_mutated_expr(value, mutated);
            }
            ast::StmtKind::If {
                cond,
                then_body,
                else_body,
            } => {
                collect_push_mutated_expr(cond, mutated);
                let mut then_decl = declared.clone();
                collect_mutated_inner(then_body, &mut then_decl, mutated);
                let mut else_decl = declared.clone();
                collect_mutated_inner(else_body, &mut else_decl, mutated);
            }
            ast::StmtKind::Match {
                scrutinee, arms, ..
            } => {
                collect_push_mutated_expr(scrutinee, mutated);
                for arm in arms {
                    let mut arm_decl = declared.clone();
                    collect_mutated_inner(&arm.body, &mut arm_decl, mutated);
                }
            }
            ast::StmtKind::ForIn {
                var, iter, body, ..
            } => {
                collect_push_mutated_expr(iter, mutated);
                let mut body_decl = declared.clone();
                body_decl.insert(var.clone());
                collect_mutated_inner(body, &mut body_decl, mutated);
            }
            ast::StmtKind::While { cond, body } => {
                collect_push_mutated_expr(cond, mutated);
                let mut body_decl = declared.clone();
                collect_mutated_inner(body, &mut body_decl, mutated);
            }
            ast::StmtKind::Return(Some(e)) | ast::StmtKind::ExprStmt(e) => {
                collect_push_mutated_expr(e, mutated);
            }
            ast::StmtKind::Return(None) => {}
        }
    }
}

fn collect_push_mutated_expr(expr: &ast::Expr, mutated: &mut HashSet<String>) {
    match &expr.kind {
        ast::ExprKind::Call { callee, args, .. } => {
            if callee == "push" {
                if let Some(first) = args.first() {
                    if let ast::ExprKind::Var(n) = &first.expr.kind {
                        mutated.insert(n.clone());
                    }
                }
            }
            for a in args {
                collect_push_mutated_expr(&a.expr, mutated);
            }
        }
        ast::ExprKind::MethodCall {
            receiver,
            method,
            args,
        } => {
            if matches!(method.as_str(), "push" | "pop" | "insert" | "remove") {
                if let ast::ExprKind::Var(n) = &receiver.kind {
                    mutated.insert(n.clone());
                }
            }
            collect_push_mutated_expr(receiver, mutated);
            for a in args {
                collect_push_mutated_expr(&a.expr, mutated);
            }
        }
        ast::ExprKind::Binary { left, right, .. } => {
            collect_push_mutated_expr(left, mutated);
            collect_push_mutated_expr(right, mutated);
        }
        ast::ExprKind::Unary { expr, .. }
        | ast::ExprKind::Some(expr)
        | ast::ExprKind::Ok { expr, .. }
        | ast::ExprKind::Err { expr, .. } => collect_push_mutated_expr(expr, mutated),
        ast::ExprKind::ListLit(items) => {
            for i in items {
                collect_push_mutated_expr(i, mutated);
            }
        }
        ast::ExprKind::Index { list, index } => {
            collect_push_mutated_expr(list, mutated);
            collect_push_mutated_expr(index, mutated);
        }
        ast::ExprKind::FieldAccess { object, .. } => collect_push_mutated_expr(object, mutated),
        ast::ExprKind::StructLit { fields, .. } => {
            for (_, v) in fields {
                collect_push_mutated_expr(v, mutated);
            }
        }
        _ => {}
    }
}

fn collect_returned_vars(stmts: &[ast::Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    for stmt in stmts {
        match &stmt.kind {
            ast::StmtKind::Return(Some(e)) => {
                if let ast::ExprKind::Var(n) = &e.kind {
                    out.insert(n.clone());
                }
            }
            ast::StmtKind::If {
                then_body,
                else_body,
                ..
            } => {
                out.extend(collect_returned_vars(then_body));
                out.extend(collect_returned_vars(else_body));
            }
            ast::StmtKind::Match { arms, .. } => {
                for arm in arms {
                    out.extend(collect_returned_vars(&arm.body));
                }
            }
            ast::StmtKind::ForIn { body, .. } | ast::StmtKind::While { body, .. } => {
                out.extend(collect_returned_vars(body));
            }
            _ => {}
        }
    }
    out
}

fn collect_called_fns(stmts: &[ast::Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    for stmt in stmts {
        match &stmt.kind {
            ast::StmtKind::Let { init, .. }
            | ast::StmtKind::Assign { value: init, .. }
            | ast::StmtKind::ExprStmt(init) => collect_called_expr(init, &mut out),
            ast::StmtKind::Return(Some(e)) => collect_called_expr(e, &mut out),
            ast::StmtKind::Return(None) => {}
            ast::StmtKind::If {
                cond,
                then_body,
                else_body,
            } => {
                collect_called_expr(cond, &mut out);
                out.extend(collect_called_fns(then_body));
                out.extend(collect_called_fns(else_body));
            }
            ast::StmtKind::Match {
                scrutinee, arms, ..
            } => {
                collect_called_expr(scrutinee, &mut out);
                for arm in arms {
                    out.extend(collect_called_fns(&arm.body));
                }
            }
            ast::StmtKind::ForIn { iter, body, .. } => {
                collect_called_expr(iter, &mut out);
                out.extend(collect_called_fns(body));
            }
            ast::StmtKind::While { cond, body } => {
                collect_called_expr(cond, &mut out);
                out.extend(collect_called_fns(body));
            }
        }
    }
    out
}

fn collect_called_expr(expr: &ast::Expr, out: &mut HashSet<String>) {
    match &expr.kind {
        ast::ExprKind::Call { callee, args, .. } => {
            out.insert(callee.clone());
            for a in args {
                collect_called_expr(&a.expr, out);
            }
        }
        ast::ExprKind::MethodCall { receiver, args, .. } => {
            collect_called_expr(receiver, out);
            for a in args {
                collect_called_expr(&a.expr, out);
            }
        }
        ast::ExprKind::Binary { left, right, .. } => {
            collect_called_expr(left, out);
            collect_called_expr(right, out);
        }
        ast::ExprKind::Unary { expr, .. }
        | ast::ExprKind::Some(expr)
        | ast::ExprKind::Ok { expr, .. }
        | ast::ExprKind::Err { expr, .. } => collect_called_expr(expr, out),
        ast::ExprKind::ListLit(items) => {
            for i in items {
                collect_called_expr(i, out);
            }
        }
        ast::ExprKind::Index { list, index } => {
            collect_called_expr(list, out);
            collect_called_expr(index, out);
        }
        ast::ExprKind::FieldAccess { object, .. } => collect_called_expr(object, out),
        ast::ExprKind::StructLit { fields, .. } => {
            for (_, v) in fields {
                collect_called_expr(v, out);
            }
        }
        _ => {}
    }
}

fn collect_mutref_forwarded_vars(
    stmts: &[ast::Stmt],
    fns: &HashMap<String, FnSig>,
) -> HashSet<String> {
    let mut out = HashSet::new();
    for stmt in stmts {
        match &stmt.kind {
            ast::StmtKind::Let { init, .. }
            | ast::StmtKind::Assign { value: init, .. }
            | ast::StmtKind::ExprStmt(init) => collect_mutref_expr(init, fns, &mut out),
            ast::StmtKind::Return(Some(e)) => collect_mutref_expr(e, fns, &mut out),
            ast::StmtKind::Return(None) => {}
            ast::StmtKind::If {
                cond,
                then_body,
                else_body,
            } => {
                collect_mutref_expr(cond, fns, &mut out);
                out.extend(collect_mutref_forwarded_vars(then_body, fns));
                out.extend(collect_mutref_forwarded_vars(else_body, fns));
            }
            ast::StmtKind::Match {
                scrutinee, arms, ..
            } => {
                collect_mutref_expr(scrutinee, fns, &mut out);
                for arm in arms {
                    out.extend(collect_mutref_forwarded_vars(&arm.body, fns));
                }
            }
            ast::StmtKind::ForIn { iter, body, .. } => {
                collect_mutref_expr(iter, fns, &mut out);
                out.extend(collect_mutref_forwarded_vars(body, fns));
            }
            ast::StmtKind::While { cond, body } => {
                collect_mutref_expr(cond, fns, &mut out);
                out.extend(collect_mutref_forwarded_vars(body, fns));
            }
        }
    }
    out
}

fn collect_mutref_expr(
    expr: &ast::Expr,
    fns: &HashMap<String, FnSig>,
    out: &mut HashSet<String>,
) {
    match &expr.kind {
        ast::ExprKind::Call { callee, args, .. } => {
            if let Some(sig) = fns.get(callee) {
                for (arg, (_, mode, _)) in args.iter().zip(sig.params.iter()) {
                    if *mode == PassMode::MutRef {
                        if let ast::ExprKind::Var(n) = &arg.expr.kind {
                            out.insert(n.clone());
                        }
                    }
                }
            }
            for a in args {
                collect_mutref_expr(&a.expr, fns, out);
            }
        }
        ast::ExprKind::Binary { left, right, .. } => {
            collect_mutref_expr(left, fns, out);
            collect_mutref_expr(right, fns, out);
        }
        ast::ExprKind::Unary { expr, .. }
        | ast::ExprKind::Some(expr)
        | ast::ExprKind::Ok { expr, .. }
        | ast::ExprKind::Err { expr, .. } => collect_mutref_expr(expr, fns, out),
        ast::ExprKind::ListLit(items) => {
            for i in items {
                collect_mutref_expr(i, fns, out);
            }
        }
        ast::ExprKind::Index { list, index } => {
            collect_mutref_expr(list, fns, out);
            collect_mutref_expr(index, fns, out);
        }
        ast::ExprKind::FieldAccess { object, .. } => collect_mutref_expr(object, fns, out),
        ast::ExprKind::StructLit { fields, .. } => {
            for (_, v) in fields {
                collect_mutref_expr(v, fns, out);
            }
        }
        _ => {}
    }
}

fn touches_any_var(stmts: &[ast::Stmt], vars: &HashSet<String>) -> bool {
    if vars.is_empty() {
        return false;
    }
    for stmt in stmts {
        match &stmt.kind {
            ast::StmtKind::Let { name, init, .. } => {
                if vars.contains(name) || expr_touches_var(init, vars) {
                    return true;
                }
            }
            ast::StmtKind::Assign { target, value, .. } => {
                let tname = match target {
                    ast::AssignTarget::Var(n)
                    | ast::AssignTarget::Field { object: n, .. }
                    | ast::AssignTarget::Index { list: n, .. } => n,
                };
                if vars.contains(tname) || expr_touches_var(value, vars) {
                    return true;
                }
            }
            ast::StmtKind::If {
                cond,
                then_body,
                else_body,
            } => {
                if expr_touches_var(cond, vars)
                    || touches_any_var(then_body, vars)
                    || touches_any_var(else_body, vars)
                {
                    return true;
                }
            }
            ast::StmtKind::Match {
                scrutinee, arms, ..
            } => {
                if expr_touches_var(scrutinee, vars)
                    || arms.iter().any(|a| touches_any_var(&a.body, vars))
                {
                    return true;
                }
            }
            ast::StmtKind::ForIn { iter, body, .. } => {
                if expr_touches_var(iter, vars) || touches_any_var(body, vars) {
                    return true;
                }
            }
            ast::StmtKind::While { cond, body } => {
                if expr_touches_var(cond, vars) || touches_any_var(body, vars) {
                    return true;
                }
            }
            ast::StmtKind::Return(Some(e)) | ast::StmtKind::ExprStmt(e) => {
                if expr_touches_var(e, vars) {
                    return true;
                }
            }
            ast::StmtKind::Return(None) => {}
        }
    }
    false
}

fn expr_touches_var(expr: &ast::Expr, vars: &HashSet<String>) -> bool {
    match &expr.kind {
        ast::ExprKind::Var(n) => vars.contains(n),
        ast::ExprKind::Binary { left, right, .. } => {
            expr_touches_var(left, vars) || expr_touches_var(right, vars)
        }
        ast::ExprKind::Unary { expr, .. }
        | ast::ExprKind::Some(expr)
        | ast::ExprKind::Ok { expr, .. }
        | ast::ExprKind::Err { expr, .. } => expr_touches_var(expr, vars),
        ast::ExprKind::Call { args, .. } => args.iter().any(|a| expr_touches_var(&a.expr, vars)),
        ast::ExprKind::ListLit(items) => items.iter().any(|i| expr_touches_var(i, vars)),
        ast::ExprKind::Index { list, index } => {
            expr_touches_var(list, vars) || expr_touches_var(index, vars)
        }
        ast::ExprKind::FieldAccess { object, .. } => expr_touches_var(object, vars),
        ast::ExprKind::StructLit { fields, .. } => {
            fields.iter().any(|(_, v)| expr_touches_var(v, vars))
        }
        _ => false,
    }
}

fn contains_type_param(ty: &Type) -> bool {
    match ty {
        Type::TypeParam(_) => true,
        Type::List(t) | Type::Option(t) => contains_type_param(t),
        Type::Map(a, b) | Type::Result(a, b) => contains_type_param(a) || contains_type_param(b),
        Type::GenericStruct(_, args) => args.iter().any(contains_type_param),
        Type::Fn { params, ret, .. } => {
            params.iter().any(contains_type_param) || contains_type_param(ret)
        }
        _ => false,
    }
}

fn substitute_type(ty: &Type, subst: &HashMap<String, Type>) -> Type {
    match ty {
        Type::TypeParam(name) => subst.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Type::List(t) => Type::List(Box::new(substitute_type(t, subst))),
        Type::Option(t) => Type::Option(Box::new(substitute_type(t, subst))),
        Type::Map(k, v) => Type::Map(
            Box::new(substitute_type(k, subst)),
            Box::new(substitute_type(v, subst)),
        ),
        Type::Result(ok, err) => Type::Result(
            Box::new(substitute_type(ok, subst)),
            Box::new(substitute_type(err, subst)),
        ),
        Type::GenericStruct(name, args) => Type::GenericStruct(
            name.clone(),
            args.iter().map(|a| substitute_type(a, subst)).collect(),
        ),
        Type::Fn {
            params,
            ret,
            effect,
        } => Type::Fn {
            params: params.iter().map(|p| substitute_type(p, subst)).collect(),
            ret: Box::new(substitute_type(ret, subst)),
            effect: *effect,
        },
        other => other.clone(),
    }
}

fn unify_type_params(pattern: &Type, actual: &Type, subst: &mut HashMap<String, Type>) {
    match (pattern, actual) {
        (Type::TypeParam(name), concrete) => {
            subst.entry(name.clone()).or_insert_with(|| concrete.clone());
        }
        (Type::List(p), Type::List(a)) | (Type::Option(p), Type::Option(a)) => {
            unify_type_params(p, a, subst);
        }
        (Type::Map(pk, pv), Type::Map(ak, av)) => {
            unify_type_params(pk, ak, subst);
            unify_type_params(pv, av, subst);
        }
        (Type::Result(po, pe), Type::Result(ao, ae)) => {
            unify_type_params(po, ao, subst);
            unify_type_params(pe, ae, subst);
        }
        (Type::GenericStruct(pn, pargs), Type::GenericStruct(an, aargs)) if pn == an => {
            for (p, a) in pargs.iter().zip(aargs.iter()) {
                unify_type_params(p, a, subst);
            }
        }
        _ => {}
    }
}
