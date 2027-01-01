use crate::ir::*;

pub fn emit_dyh(module: &Module) -> String {
    let mut out = String::new();
    let mut has_prev = false;

    if !module.imports.is_empty() {
        for imp in &module.imports {
            out.push_str(&format!("import {}\n", imp.path.join("::")));
        }
        has_prev = true;
    }

    if !module.extern_crates.is_empty() {
        if has_prev {
            out.push('\n');
        }
        for ec in &module.extern_crates {
            out.push_str(&format!(
                "extern crate {} = {}",
                ec.name,
                escape_str(&ec.version)
            ));
            if !ec.features.is_empty() {
                out.push_str(" features [");
                for (i, feat) in ec.features.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&escape_str(feat));
                }
                out.push(']');
            }
            out.push('\n');
        }
        has_prev = true;
    }

    if !module.extern_fns.is_empty() {
        if has_prev {
            out.push('\n');
        }
        for ef in &module.extern_fns {
            out.push_str(&format!("extern fn {}(", ef.path.join("::")));
            for (i, p) in ef.params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                match p.mode {
                    PassMode::MutRef => out.push_str("mut "),
                    PassMode::Own => out.push_str("own "),
                    PassMode::Ref => {}
                }
                out.push_str(&format!("{}: {}", p.name, p.ty.format_dyh()));
            }
            out.push(')');
            if ef.ret_type != Type::Void {
                out.push_str(&format!(" -> {}", ef.ret_type.format_dyh()));
            }
            if ef.effect == Effect::Io {
                out.push_str(" !io");
            }
            out.push('\n');
        }
        has_prev = true;
    }

    if !module.extern_c_fns.is_empty() {
        if has_prev {
            out.push('\n');
        }
        for ecf in &module.extern_c_fns {
            out.push_str("extern \"C\" ");
            if let Some(lib) = &ecf.lib {
                out.push_str(&format!("from {} ", escape_str(lib)));
            }
            out.push_str(&format!("fn {}(", ecf.name));
            for (i, p) in ecf.params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if p.mode == PassMode::MutRef {
                    out.push_str("mut ");
                }
                out.push_str(&format!("{}: {}", p.name, p.ty.format_dyh()));
            }
            out.push(')');
            if ecf.ret_type != Type::Void {
                out.push_str(&format!(" -> {}", ecf.ret_type.format_dyh()));
            }
            if ecf.effect == Effect::Io {
                out.push_str(" !io");
            }
            out.push('\n');
        }
        has_prev = true;
    }

    if !module.extern_js_fns.is_empty() {
        if has_prev {
            out.push('\n');
        }
        for ejf in &module.extern_js_fns {
            out.push_str(&format!(
                "extern js from {} fn {}(",
                escape_str(&ejf.module),
                ejf.name
            ));
            for (i, p) in ejf.params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                match p.mode {
                    PassMode::MutRef => out.push_str("mut "),
                    PassMode::Own => out.push_str("own "),
                    PassMode::Ref => {}
                }
                out.push_str(&format!("{}: {}", p.name, p.ty.format_dyh()));
            }
            out.push(')');
            if ejf.ret_type != Type::Void {
                out.push_str(&format!(" -> {}", ejf.ret_type.format_dyh()));
            }
            out.push('\n');
        }
        has_prev = true;
    }

    if !module.states.is_empty() {
        if has_prev {
            out.push('\n');
        }
        for st in &module.states {
            if needs_annotation(&st.init) {
                out.push_str(&format!("state {}: {} = ", st.name, st.ty.format_dyh()));
            } else {
                out.push_str(&format!("state {} = ", st.name));
            }
            emit_expr(&st.init, 0, &mut out);
            out.push('\n');
        }
        has_prev = true;
    }

    for sty in &module.styles {
        if has_prev {
            out.push('\n');
        }
        out.push_str("style:\n");
        for r in &sty.rules {
            out.push_str(&format!("    {}\n", r));
        }
        has_prev = true;
    }

    for s in &module.structs {
        if has_prev {
            out.push('\n');
        }
        emit_struct(s, &mut out);
        has_prev = true;
    }

    for e in &module.enums {
        if has_prev {
            out.push('\n');
        }
        emit_enum(e, &mut out);
        has_prev = true;
    }

    for f in &module.functions {
        if has_prev {
            out.push('\n');
        }
        emit_fn(f, &mut out);
        has_prev = true;
    }

    for v in &module.views {
        if has_prev {
            out.push('\n');
        }
        emit_view(v, &mut out);
        has_prev = true;
    }

    out
}

fn emit_view(v: &ViewDecl, out: &mut String) {
    out.push_str(&format!("view {}(", v.name));
    for (i, p) in v.params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match p.mode {
            PassMode::MutRef => out.push_str("mut "),
            PassMode::Own if !p.ty.is_copy() => out.push_str("own "),
            _ => {}
        }
        out.push_str(&format!("{}: {}", p.name, p.ty.format_dyh()));
    }
    out.push_str("):\n");
    for node in &v.body {
        emit_ui_node(node, 1, out);
    }
}

fn emit_ui_node(node: &UiNode, level: usize, out: &mut String) {
    match node {
        UiNode::Element {
            tag,
            attrs,
            events,
            children,
        } => {
            indent(level, out);
            out.push_str(tag);
            let has_props = !attrs.is_empty() || !events.is_empty();
            if has_props || children.is_empty() {
                out.push('(');
                let mut first = true;
                for a in attrs {
                    if !first {
                        out.push_str(", ");
                    }
                    first = false;
                    out.push_str(&a.name);
                    out.push('=');
                    emit_expr(&a.value, 0, out);
                }
                for ev in events {
                    if !first {
                        out.push_str(", ");
                    }
                    first = false;
                    out.push_str(&format!("{}={}", ev.event, ev.handler));
                }
                out.push(')');
            }
            if children.is_empty() {
                out.push('\n');
            } else {
                out.push_str(":\n");
                for c in children {
                    emit_ui_node(c, level + 1, out);
                }
            }
        }
        UiNode::Text(expr) => {
            indent(level, out);
            out.push_str("text(");
            emit_expr(expr, 0, out);
            out.push_str(")\n");
        }
        UiNode::For {
            var, var_mode, iter, body, ..
        } => {
            indent(level, out);
            out.push_str(&format!("for {}{} in ", mode_prefix(*var_mode, PassMode::Ref), var));
            emit_expr(iter, 0, out);
            out.push_str(":\n");
            for c in body {
                emit_ui_node(c, level + 1, out);
            }
        }
        UiNode::If {
            cond,
            then_nodes,
            else_nodes,
        } => {
            indent(level, out);
            out.push_str("if ");
            emit_expr(cond, 0, out);
            out.push_str(":\n");
            for c in then_nodes {
                emit_ui_node(c, level + 1, out);
            }
            if !else_nodes.is_empty() {
                indent(level, out);
                out.push_str("else:\n");
                for c in else_nodes {
                    emit_ui_node(c, level + 1, out);
                }
            }
        }
        UiNode::ComponentCall { name, args, children } => {
            indent(level, out);
            let direct = name.starts_with("ui_")
                || name.chars().next().is_some_and(|c| c.is_ascii_uppercase());
            if direct {
                out.push_str(&format!("{}(", name));
            } else {
                out.push_str(&format!("render {}(", name));
            }
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_expr(&a.expr, 0, out);
            }
            if children.is_empty() {
                out.push_str(")\n");
            } else {
                out.push_str("):\n");
                for c in children {
                    emit_ui_node(c, level + 1, out);
                }
            }
        }
        UiNode::Slot => {
            indent(level, out);
            out.push_str("slot()\n");
        }
    }
}

fn emit_struct(s: &StructDecl, out: &mut String) {
    out.push_str(&format!("struct {}", s.name));
    if !s.type_params.is_empty() {
        out.push_str(&format!("<{}>", s.type_params.join(", ")));
    }
    out.push_str(":\n");
    for f in &s.fields {
        out.push_str(&format!("    {}: {}\n", f.name, f.ty.format_dyh()));
    }
}

fn emit_enum(e: &EnumDecl, out: &mut String) {
    out.push_str(&format!("enum {}:\n", e.name));
    for v in &e.variants {
        if v.fields.is_empty() {
            out.push_str(&format!("    {}\n", v.name));
        } else {
            let fields: Vec<String> = v.fields.iter().map(|t| t.format_dyh()).collect();
            out.push_str(&format!("    {}({})\n", v.name, fields.join(", ")));
        }
    }
}

fn emit_fn(f: &FnDecl, out: &mut String) {
    if f.is_async {
        out.push_str("async ");
    }
    out.push_str(&format!("fn {}", f.name));
    if !f.type_params.is_empty() {
        out.push_str(&format!("<{}>", f.type_params.join(", ")));
    }
    out.push('(');
    for (i, p) in f.params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match p.mode {
            PassMode::MutRef => out.push_str("mut "),
            PassMode::Own => out.push_str("own "),
            PassMode::Ref => {}
        }
        out.push_str(&format!("{}: {}", p.name, p.ty.format_dyh()));
    }
    out.push(')');
    if f.ret_type != Type::Void {
        out.push_str(&format!(" -> {}", f.ret_type.format_dyh()));
    }
    out.push_str(":\n");
    emit_block(&f.body, 1, out);
}

fn emit_block(body: &[Stmt], level: usize, out: &mut String) {
    if body.is_empty() {
        indent(level, out);
        out.push_str("pass\n");
    }
    for stmt in body {
        emit_stmt(stmt, level, out);
    }
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("    ");
    }
}

fn mode_prefix(mode: PassMode, default: PassMode) -> &'static str {
    if mode == default {
        return "";
    }
    match mode {
        PassMode::Own => "own ",
        PassMode::MutRef => "mut ",
        PassMode::Ref => "ref ",
    }
}

fn emit_pattern(pat: &Pattern, default: PassMode, out: &mut String) {
    match pat {
        Pattern::Wildcard => out.push('_'),
        Pattern::None => out.push_str("None"),
        Pattern::Some { var, mode, .. } => {
            out.push_str(&format!("Some({}{})", mode_prefix(*mode, default), var))
        }
        Pattern::Ok { var, mode, .. } => {
            out.push_str(&format!("Ok({}{})", mode_prefix(*mode, default), var))
        }
        Pattern::Err { var, mode, .. } => {
            out.push_str(&format!("Err({}{})", mode_prefix(*mode, default), var))
        }
        Pattern::EnumVariant {
            enum_name,
            variant,
            bindings,
        } => {
            out.push_str(&format!("{}::{}", enum_name, variant));
            if !bindings.is_empty() {
                let names: Vec<String> = bindings.iter()
                    .map(|(n, mode, _)| format!("{}{}", mode_prefix(*mode, default), n))
                    .collect();
                out.push_str(&format!("({})", names.join(", ")));
            }
        }
        Pattern::IntLit(v) => out.push_str(&v.to_string()),
        Pattern::BoolLit(b) => out.push_str(if *b { "true" } else { "false" }),
        Pattern::StrLit(s) => out.push_str(&escape_str(s)),
    }
}

// Constructors inside nonempty collections still need their enclosing type.
fn needs_annotation(expr: &TypedExpr) -> bool {
    match &expr.kind {
        ExprKind::ListLit(items) => items.is_empty() || items.iter().any(needs_annotation),
        ExprKind::MapLit(entries) => entries.is_empty()
            || entries.iter().any(|(k, v)| needs_annotation(k) || needs_annotation(v)),
        ExprKind::Some(_) | ExprKind::None | ExprKind::Ok(_) | ExprKind::Err(_) => true,
        _ => false,
    }
}

fn emit_stmt(stmt: &Stmt, level: usize, out: &mut String) {
    match stmt {
        Stmt::Let { name, ty, init, .. } => {
            indent(level, out);
            if needs_annotation(init) {
                out.push_str(&format!("{}: {} = ", name, ty.format_dyh()));
            } else {
                out.push_str(&format!("{} = ", name));
            }
            emit_expr(init, 0, out);
            out.push('\n');
        }
        Stmt::Assign { target, op, value } => {
            indent(level, out);
            match target {
                AssignTarget::Var(name) => out.push_str(name),
                AssignTarget::Field { object, field } => {
                    out.push_str(&format!("{}.{}", object, field));
                }
                AssignTarget::Index { list, index } => {
                    out.push_str(list);
                    out.push('[');
                    emit_expr(index, 0, out);
                    out.push(']');
                }
            }
            out.push_str(&format!(" {} ", op.as_str()));
            emit_expr(value, 0, out);
            out.push('\n');
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            indent(level, out);
            out.push_str("if ");
            emit_expr(cond, 0, out);
            out.push_str(":\n");
            emit_block(then_body, level + 1, out);
            if !else_body.is_empty() {
                if else_body.len() == 1 {
                    if let Stmt::If { .. } = &else_body[0] {
                        emit_elif(&else_body[0], level, out);
                        return;
                    }
                }
                indent(level, out);
                out.push_str("else:\n");
                for s in else_body {
                    emit_stmt(s, level + 1, out);
                }
            }
        }
        Stmt::Match {
            scrutinee, scrutinee_mode, arms
        } => {
            indent(level, out);
            out.push_str("match ");
            out.push_str(mode_prefix(*scrutinee_mode, PassMode::Ref));
            emit_expr(scrutinee, 0, out);
            out.push_str(":\n");
            for arm in arms {
                indent(level + 1, out);
                emit_pattern(&arm.pattern, *scrutinee_mode, out);
                out.push_str(":\n");
                emit_block(&arm.body, level + 2, out);
            }
        }
        Stmt::ForIn {
            var, var_mode, iter, body, ..
        } => {
            indent(level, out);
            out.push_str(&format!("for {}{} in ", mode_prefix(*var_mode, PassMode::Ref), var));
            emit_expr(iter, 0, out);
            out.push_str(":\n");
            emit_block(body, level + 1, out);
        }
        Stmt::While { cond, body } => {
            indent(level, out);
            out.push_str("while ");
            emit_expr(cond, 0, out);
            out.push_str(":\n");
            emit_block(body, level + 1, out);
        }
        Stmt::Return(expr) => {
            indent(level, out);
            if let Some(e) = expr {
                out.push_str("return ");
                emit_expr(e, 0, out);
                out.push('\n');
            } else {
                out.push_str("return\n");
            }
        }
        Stmt::ExprStmt(expr) => {
            indent(level, out);
            emit_expr(expr, 0, out);
            out.push('\n');
        }
    }
}

fn emit_elif(stmt: &Stmt, level: usize, out: &mut String) {
    if let Stmt::If {
        cond,
        then_body,
        else_body,
    } = stmt
    {
        indent(level, out);
        out.push_str("elif ");
        emit_expr(cond, 0, out);
        out.push_str(":\n");
        emit_block(then_body, level + 1, out);
        if !else_body.is_empty() {
            if else_body.len() == 1 {
                if let Stmt::If { .. } = &else_body[0] {
                    emit_elif(&else_body[0], level, out);
                    return;
                }
            }
            indent(level, out);
            out.push_str("else:\n");
            for s in else_body {
                emit_stmt(s, level + 1, out);
            }
        }
    }
}

fn escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn binop_dyh(op: BinOp) -> &'static str {
    match op {
        BinOp::And => "and",
        BinOp::Or => "or",
        other => other.as_str(),
    }
}

fn emit_expr(expr: &TypedExpr, parent_prec: u8, out: &mut String) {
    match &expr.kind {
        ExprKind::IntLit(v) => out.push_str(&v.to_string()),
        ExprKind::FloatLit(v) => {
            let s = v.0.to_string();
            if s.contains('.') {
                out.push_str(&s);
            } else {
                out.push_str(&format!("{}.0", s));
            }
        }
        ExprKind::BoolLit(b) => out.push_str(if *b { "true" } else { "false" }),
        ExprKind::StrLit(s) => out.push_str(&escape_str(s)),
        ExprKind::Var(name) => out.push_str(name),
        ExprKind::Binary { op, left, right } => {
            let prec = op.precedence();
            let need_parens = prec < parent_prec;
            if need_parens {
                out.push('(');
            }
            emit_expr(left, prec, out);
            out.push_str(&format!(" {} ", binop_dyh(*op)));
            emit_expr(right, prec + 1, out);
            if need_parens {
                out.push(')');
            }
        }
        ExprKind::Unary { op, expr } => {
            match op {
                UnaryOp::Neg => out.push('-'),
                UnaryOp::Not => out.push_str("not "),
            }
            emit_expr(expr, 7, out);
        }
        ExprKind::Call { callee, args, type_args } => {
            out.push_str(callee);
            emit_type_args(type_args, out);
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_expr(&a.expr, 0, out);
            }
            out.push(')');
        }
        ExprKind::MethodCall {
            receiver,
            method,
            args,
        } => {
            emit_expr(receiver, 8, out);
            out.push('.');
            out.push_str(method);
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_expr(&a.expr, 0, out);
            }
            out.push(')');
        }
        ExprKind::ListLit(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_expr(item, 0, out);
            }
            out.push(']');
        }
        ExprKind::MapLit(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
            } else {
                out.push('{');
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    emit_expr(k, 0, out);
                    out.push_str(": ");
                    emit_expr(v, 0, out);
                }
                out.push('}');
            }
        }
        ExprKind::Index { list, index } => {
            emit_expr(list, 8, out);
            out.push('[');
            emit_expr(index, 0, out);
            out.push(']');
        }
        ExprKind::FieldAccess { object, field } => {
            emit_expr(object, 8, out);
            out.push('.');
            out.push_str(field);
        }
        ExprKind::StructLit { name, fields, type_args } => {
            out.push_str(name);
            emit_type_args(type_args, out);
            out.push_str(" { ");
            for (i, (fname, fval)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(fname);
                out.push_str(": ");
                emit_expr(fval, 0, out);
            }
            out.push_str(" }");
        }
        ExprKind::Closure { params, body, .. } => {
            out.push('|');
            for (i, p) in params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&p.name);
            }
            out.push_str("| ");
            if let Some(Stmt::Return(Some(e))) = body.first() {
                emit_expr(e, 0, out);
            }
        }
        ExprKind::Some(inner) => {
            out.push_str("Some(");
            emit_expr(inner, 0, out);
            out.push(')');
        }
        ExprKind::None => out.push_str("None"),
        ExprKind::Ok(inner) => {
            out.push_str("Ok(");
            emit_expr(inner, 0, out);
            out.push(')');
        }
        ExprKind::Err(inner) => {
            out.push_str("Err(");
            emit_expr(inner, 0, out);
            out.push(')');
        }
        ExprKind::EnumLit {
            enum_name,
            variant,
            args,
        } => {
            out.push_str(&format!("{}::{}", enum_name, variant));
            if !args.is_empty() {
                out.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    emit_expr(a, 0, out);
                }
                out.push(')');
            }
        }
        ExprKind::Await(inner) => {
            out.push_str("await ");
            emit_expr(inner, 7, out);
        }
    }
}

fn emit_type_args(args: &[Type], out: &mut String) {
    if !args.is_empty() {
        out.push('<');
        out.push_str(&args.iter().map(Type::format_dyh).collect::<Vec<_>>().join(", "));
        out.push('>');
    }
}
