use std::fmt;

#[derive(Debug, Clone, Copy)]
pub struct OrderedFloat(pub f64);

impl PartialEq for OrderedFloat {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for OrderedFloat {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Int,
    Float,
    Bool,
    Str,
    Void,
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Option(Box<Type>),
    Result(Box<Type>, Box<Type>),
    Struct(String),
    GenericStruct(String, Vec<Type>),
    Enum(String),
    TypeParam(String),
    Fn {
        params: Vec<Type>,
        ret: Box<Type>,
        effect: Effect,
    },
}

impl Type {
    pub fn is_copy(&self) -> bool {
        match self {
            Type::Int | Type::Float | Type::Bool | Type::Void => true,
            Type::Option(inner) => inner.is_copy(),
            Type::Result(ok, err) => ok.is_copy() && err.is_copy(),
            Type::Str
            | Type::List(_)
            | Type::Map(_, _)
            | Type::Struct(_)
            | Type::GenericStruct(_, _)
            | Type::Enum(_)
            | Type::TypeParam(_)
            | Type::Fn { .. } => false,
        }
    }

    pub fn format_dya(&self) -> String {
        match self {
            Type::Int => "int".to_string(),
            Type::Float => "float".to_string(),
            Type::Bool => "bool".to_string(),
            Type::Str => "str".to_string(),
            Type::Void => "void".to_string(),
            Type::List(inner) => format!("list<{}>", inner.format_dya()),
            Type::Map(k, v) => format!("Map<{}, {}>", k.format_dya(), v.format_dya()),
            Type::Option(inner) => format!("Option<{}>", inner.format_dya()),
            Type::Result(ok, err) => format!("Result<{}, {}>", ok.format_dya(), err.format_dya()),
            Type::Struct(name) | Type::Enum(name) | Type::TypeParam(name) => name.clone(),
            Type::GenericStruct(name, args) => {
                let ts: Vec<String> = args.iter().map(|t| t.format_dya()).collect();
                format!("{}<{}>", name, ts.join(", "))
            }
            Type::Fn {
                params,
                ret,
                effect,
            } => {
                let ps: Vec<String> = params.iter().map(|t| t.format_dya()).collect();
                format!("fn({}) -> {} !{}", ps.join(", "), ret.format_dya(), effect.as_str())
            }
        }
    }

    pub fn format_dyh(&self) -> String {
        match self {
            Type::Int => "int".to_string(),
            Type::Float => "float".to_string(),
            Type::Bool => "bool".to_string(),
            Type::Str => "str".to_string(),
            Type::Void => "void".to_string(),
            Type::List(inner) => format!("list[{}]", inner.format_dyh()),
            Type::Map(k, v) => format!("Map[{}, {}]", k.format_dyh(), v.format_dyh()),
            Type::Option(inner) => format!("Option[{}]", inner.format_dyh()),
            Type::Result(ok, err) => format!("Result[{}, {}]", ok.format_dyh(), err.format_dyh()),
            Type::Struct(name) | Type::Enum(name) | Type::TypeParam(name) => name.clone(),
            Type::GenericStruct(name, args) => {
                let ts: Vec<String> = args.iter().map(|t| t.format_dyh()).collect();
                format!("{}[{}]", name, ts.join(", "))
            }
            Type::Fn { params, ret, .. } => {
                let ps: Vec<String> = params.iter().map(|t| t.format_dyh()).collect();
                format!("fn({}) -> {}", ps.join(", "), ret.format_dyh())
            }
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_dya())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mutability {
    Immut,
    Mut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassMode {
    Own,
    Ref,
    MutRef,
}

impl PassMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            PassMode::Own => "own",
            PassMode::Ref => "ref",
            PassMode::MutRef => "mutref",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Pure,
    Io,
    Dom,
    Async,
}

impl Effect {
    pub fn as_str(&self) -> &'static str {
        match self {
            Effect::Pure => "pure",
            Effect::Io => "io",
            Effect::Dom => "dom",
            Effect::Async => "async",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
    }

    pub fn precedence(&self) -> u8 {
        match self {
            BinOp::Or => 1,
            BinOp::And => 2,
            BinOp::Eq | BinOp::Ne => 3,
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 4,
            BinOp::Add | BinOp::Sub => 5,
            BinOp::Mul | BinOp::Div | BinOp::Mod => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
}

impl AssignOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            AssignOp::Assign => "=",
            AssignOp::AddAssign => "+=",
            AssignOp::SubAssign => "-=",
            AssignOp::MulAssign => "*=",
            AssignOp::DivAssign => "/=",
            AssignOp::ModAssign => "%=",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub imports: Vec<ImportDecl>,
    pub extern_crates: Vec<ExternCrateDecl>,
    pub extern_fns: Vec<ExternFnDecl>,
    pub extern_c_fns: Vec<ExternCFnDecl>,
    pub extern_js_fns: Vec<ExternJsFnDecl>,
    pub states: Vec<StateDecl>,
    pub styles: Vec<StyleDecl>,
    pub structs: Vec<StructDecl>,
    pub enums: Vec<EnumDecl>,
    pub functions: Vec<FnDecl>,
    pub views: Vec<ViewDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDecl {
    pub name: String,
    pub ty: Type,
    pub init: TypedExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleDecl {
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Vec<UiNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiAttr {
    pub name: String,
    pub value: TypedExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiEvent {
    pub event: String,
    pub handler: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiNode {
    Element {
        tag: String,
        attrs: Vec<UiAttr>,
        events: Vec<UiEvent>,
        children: Vec<UiNode>,
    },
    Text(TypedExpr),
    For {
        var: String,
        var_mode: PassMode,
        var_ty: Type,
        iter: TypedExpr,
        body: Vec<UiNode>,
    },
    If {
        cond: TypedExpr,
        then_nodes: Vec<UiNode>,
        else_nodes: Vec<UiNode>,
    },
    ComponentCall {
        name: String,
        args: Vec<CallArg>,
        children: Vec<UiNode>,
    },
    Slot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDecl {
    pub path: Vec<String>,
}

impl Module {
    pub fn imports_std(&self, module: &str) -> bool {
        self.imports.iter().any(|item| item.path == ["std", module])
    }

    pub fn uses_browser_media(&self) -> bool {
        self.imports_std("three")
            || self.imports_std("audio")
            || self.imports_std("web")
            || !self.extern_js_fns.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternCrateDecl {
    pub name: String,
    pub version: String,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternFnDecl {
    pub path: Vec<String>,
    pub params: Vec<Param>,
    pub ret_type: Type,
    pub effect: Effect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternCFnDecl {
    pub lib: Option<String>,
    pub name: String,
    pub params: Vec<Param>,
    pub ret_type: Type,
    pub effect: Effect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternJsFnDecl {
    pub module: String,
    pub name: String,
    pub params: Vec<Param>,
    pub ret_type: Type,
    pub effect: Effect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub fields: Vec<FieldDecl>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDecl {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDecl {
    pub name: String,
    pub variants: Vec<EnumVariant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Vec<Type>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnDecl {
    pub name: String,
    pub is_async: bool,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub ret_type: Type,
    pub effect: Effect,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub mode: PassMode,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let {
        name: String,
        mutability: Mutability,
        ty: Type,
        init: TypedExpr,
    },
    Assign {
        target: AssignTarget,
        op: AssignOp,
        value: TypedExpr,
    },
    If {
        cond: TypedExpr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    Match {
        scrutinee: TypedExpr,
        scrutinee_mode: PassMode,
        arms: Vec<MatchArm>,
    },
    ForIn {
        var: String,
        var_mode: PassMode,
        var_ty: Type,
        iter: TypedExpr,
        body: Vec<Stmt>,
    },
    While {
        cond: TypedExpr,
        body: Vec<Stmt>,
    },
    Return(Option<TypedExpr>),
    ExprStmt(TypedExpr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    Wildcard,
    None,
    Some {
        var: String,
        mode: PassMode,
        ty: Type,
    },
    Ok {
        var: String,
        mode: PassMode,
        ty: Type,
    },
    Err {
        var: String,
        mode: PassMode,
        ty: Type,
    },
    EnumVariant {
        enum_name: String,
        variant: String,
        bindings: Vec<(String, PassMode, Type)>,
    },
    IntLit(i64),
    BoolLit(bool),
    StrLit(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignTarget {
    Var(String),
    Field { object: String, field: String },
    Index { list: String, index: TypedExpr },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallArg {
    pub mode: PassMode,
    pub expr: TypedExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedExpr {
    pub kind: ExprKind,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprKind {
    IntLit(i64),
    FloatLit(OrderedFloat),
    BoolLit(bool),
    StrLit(String),
    Var(String),
    Binary {
        op: BinOp,
        left: Box<TypedExpr>,
        right: Box<TypedExpr>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<TypedExpr>,
    },
    Call {
        callee: String,
        type_args: Vec<Type>,
        args: Vec<CallArg>,
    },
    MethodCall {
        receiver: Box<TypedExpr>,
        method: String,
        args: Vec<CallArg>,
    },
    ListLit(Vec<TypedExpr>),
    MapLit(Vec<(TypedExpr, TypedExpr)>),
    Index {
        list: Box<TypedExpr>,
        index: Box<TypedExpr>,
    },
    FieldAccess {
        object: Box<TypedExpr>,
        field: String,
    },
    StructLit {
        name: String,
        type_args: Vec<Type>,
        fields: Vec<(String, TypedExpr)>,
    },
    Closure {
        params: Vec<Param>,
        ret_type: Type,
        effect: Effect,
        body: Vec<Stmt>,
    },
    Some(Box<TypedExpr>),
    None,
    Ok(Box<TypedExpr>),
    Err(Box<TypedExpr>),
    EnumLit {
        enum_name: String,
        variant: String,
        args: Vec<TypedExpr>,
    },
    Await(Box<TypedExpr>),
}
