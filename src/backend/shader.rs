//! Lower pure scalar and four-channel Dyro functions to GLSL.
//! Only generated identifiers and whitelisted operations reach the driver.
use crate::ir::*;
use std::collections::HashMap;

pub fn intrinsic(name: &str) -> Option<&str> {
    match name.strip_prefix("std::math::")? {
        op @ ("sin" | "cos" | "abs" | "sqrt" | "floor" | "ceil" | "pow" | "min" | "max") => {
            Some(op)
        }
        _ => None,
    }
}

fn expr(e: &TypedExpr, env: &HashMap<String, String>) -> Result<String, String> {
    if e.ty != Type::Float {
        return Err("use only float expressions".into());
    }
    let emit = |v: &TypedExpr| expr(v, env);
    Ok(match &e.kind {
        ExprKind::FloatLit(v) if v.0.is_finite() && (v.0 as f32).is_finite() => {
            format!("{:?}", v.0 as f32)
        }
        ExprKind::Var(name) => env
            .get(name)
            .ok_or_else(|| format!("unknown shader input {name}"))?
            .clone(),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } => format!("(-{})", emit(expr)?),
        ExprKind::Binary { op, left, right }
            if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div) =>
        {
            format!("({} {} {})", emit(left)?, op.as_str(), emit(right)?)
        }
        ExprKind::Call { callee, args, .. } => {
            let op =
                intrinsic(callee).ok_or_else(|| format!("unsupported shader call {callee}"))?;
            let args = args
                .iter()
                .map(|a| emit(&a.expr))
                .collect::<Result<Vec<_>, _>>()?;
            format!("{op}({})", args.join(", "))
        }
        _ => return Err("expected arithmetic or a supported std::math call".into()),
    })
}

#[derive(Clone)]
pub struct Shader {
    pub body: String,
    pub inputs: usize,
    pub vector: bool,
}

pub fn contract(callee: &str, index: usize) -> Option<(usize, bool)> {
    match (callee, index) {
        ("std::three::shade", 1) | ("std::three::trajectory", 1..=3) => Some((4, false)),
        ("std::three::bake", 1) => Some((4, true)),
        ("std::three::paint", 1) | ("std::three::simulate", 1) => Some((8, true)),
        _ => None,
    }
}

pub fn lower(f: &FnDecl) -> Result<Shader, String> {
    let vector = f.ret_type == Type::List(Box::new(Type::Float));
    if f.is_async
        || !f.type_params.is_empty()
        || f.effect != Effect::Pure
        || !matches!(f.params.len(), 4 | 8)
        || f.params
            .iter()
            .any(|p| p.ty != Type::Float || p.mode == PassMode::MutRef)
        || (!vector && f.ret_type != Type::Float)
    {
        return Err(
            "expected !pure with four or eight float inputs and a float or four-component list[float] result".into(),
        );
    }
    let mut env: HashMap<_, _> = f
        .params
        .iter()
        .zip([
            "uv.x", "uv.y", "seconds", "amount", "prior.x", "prior.y", "prior.z", "prior.w",
        ])
        .map(|(p, s)| (p.name.clone(), s.to_string()))
        .collect();
    let mut out = String::new();
    for (i, stmt) in f.body.iter().enumerate() {
        match stmt {
            Stmt::Let {
                name,
                mutability: Mutability::Immut,
                init,
                ..
            } => {
                let value = expr(init, &env)?;
                out.push_str(&format!("float dy{i} = {value};\n"));
                env.insert(name.clone(), format!("dy{i}"));
            }
            Stmt::Return(Some(e)) if i + 1 == f.body.len() => {
                let result = if vector {
                    let ExprKind::ListLit(parts) = &e.kind else {
                        return Err(
                            "return a literal [x, y, z, w] from a four-channel shader".into()
                        );
                    };
                    if parts.len() != 4 {
                        return Err("expected exactly four float components".into());
                    }
                    let values = parts
                        .iter()
                        .map(|part| expr(part, &env))
                        .collect::<Result<Vec<_>, _>>()?;
                    format!("vec4({})", values.join(", "))
                } else {
                    expr(e, &env)?
                };
                out.push_str(&format!("return {result};\n"));
                return Ok(Shader {
                    body: out,
                    inputs: f.params.len(),
                    vector,
                });
            }
            _ => return Err("use immutable float bindings followed by one return".into()),
        }
    }
    Err("missing shader return value".into())
}
