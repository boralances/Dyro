use crate::diag::Span;
use crate::ir::{AssignOp, BinOp, Effect, Mutability, PassMode, Type, UnaryOp};

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
pub struct StateDecl {
    pub name: String,
    pub ty: Option<Type>,
    pub init: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StyleDecl {
    pub rules: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ViewDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Vec<UiNode>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UiAttr {
    pub name: String,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UiEvent {
    pub event: String,
    pub handler: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UiNode {
    pub kind: UiNodeKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum UiNodeKind {
    Element {
        tag: String,
        attrs: Vec<UiAttr>,
        events: Vec<UiEvent>,
        children: Vec<UiNode>,
    },
    Text(Expr),
    For {
        var: String,
        var_mode: Option<PassMode>,
        var_ty: Option<Type>,
        iter: Expr,
        body: Vec<UiNode>,
    },
    If {
        cond: Expr,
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

#[derive(Debug, Clone)]
pub struct ImportDecl {
    pub path: Vec<String>,
    pub span: Span,
}

impl ImportDecl {
    pub fn standard_module(&self) -> Option<&str> {
        match self.path.as_slice() {
            [root, name] if root == "std" => Some(name),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExternCrateDecl {
    pub name: String,
    pub version: String,
    pub features: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternFnDecl {
    pub path: Vec<String>,
    pub params: Vec<Param>,
    pub ret_type: Option<Type>,
    pub effect: Option<Effect>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternCFnDecl {
    pub lib: Option<String>,
    pub name: String,
    pub params: Vec<Param>,
    pub ret_type: Option<Type>,
    pub effect: Option<Effect>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternJsFnDecl {
    pub module: String,
    pub name: String,
    pub params: Vec<Param>,
    pub ret_type: Option<Type>,
    pub effect: Option<Effect>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub variants: Vec<EnumVariant>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Vec<Type>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    pub is_async: bool,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub ret_type: Option<Type>,
    pub effect: Option<Effect>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub mode: Option<PassMode>,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Let {
        name: String,
        mutability: Option<Mutability>,
        ty: Option<Type>,
        init: Expr,
    },
    Assign {
        target: AssignTarget,
        op: AssignOp,
        value: Expr,
    },
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    Match {
        scrutinee: Expr,
        scrutinee_mode: Option<PassMode>,
        arms: Vec<MatchArm>,
    },
    ForIn {
        var: String,
        var_mode: Option<PassMode>,
        var_ty: Option<Type>,
        iter: Expr,
        body: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    ExprStmt(Expr),
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct PatternBinding {
    pub name: String,
    pub mode: Option<PassMode>,
    pub ty: Option<Type>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Pattern {
    Wildcard,
    None,
    Some(PatternBinding),
    Ok(PatternBinding),
    Err(PatternBinding),
    EnumVariant {
        enum_name: String,
        variant: String,
        bindings: Vec<PatternBinding>,
    },
    IntLit(i64),
    BoolLit(bool),
    StrLit(String),
}

#[derive(Debug, Clone)]
pub enum AssignTarget {
    Var(String),
    Field { object: String, field: String },
    Index { list: String, index: Expr },
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct CallArg {
    pub mode: Option<PassMode>,
    pub expr: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ClosureParam {
    pub name: String,
    pub mode: Option<PassMode>,
    pub ty: Option<Type>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLit(i64),
    FloatLit(f64),
    BoolLit(bool),
    StrLit(String),
    Var(String),
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Call {
        callee: String,
        type_args: Vec<Type>,
        args: Vec<CallArg>,
    },
    MethodCall {
        receiver: Box<Expr>,
        method: String,
        args: Vec<CallArg>,
    },
    ListLit(Vec<Expr>),
    MapLit {
        key_ty: Option<Type>,
        val_ty: Option<Type>,
        entries: Vec<(Expr, Expr)>,
    },
    Index {
        list: Box<Expr>,
        index: Box<Expr>,
    },
    FieldAccess {
        object: Box<Expr>,
        field: String,
    },
    StructLit {
        name: String,
        type_args: Vec<Type>,
        fields: Vec<(String, Expr)>,
    },
    Closure {
        params: Vec<ClosureParam>,
        ret_type: Option<Type>,
        effect: Option<Effect>,
        body: Vec<Stmt>,
    },
    Some(Box<Expr>),
    None {
        ty_arg: Option<Type>,
    },
    Ok {
        ok_ty: Option<Type>,
        err_ty: Option<Type>,
        expr: Box<Expr>,
    },
    Err {
        ok_ty: Option<Type>,
        err_ty: Option<Type>,
        expr: Box<Expr>,
    },
    Await(Box<Expr>),
}
