use crate::ir::*;

pub fn emit_dya(module: &Module) -> String {
    let mut out = String::new();
    let mut has_prev = false;

    if !module.imports.is_empty() {
        for imp in &module.imports {
            out.push_str(&format!("use {};\n", imp.path.join("::")));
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
            out.push_str(";\n");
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
                out.push_str(&format!(
                    "{}: {} {}",
                    p.name,
                    p.mode.as_str(),
                    p.ty.format_dya()
                ));
            }
            out.push_str(&format!(
                ") -> {} !{};\n",
                ef.ret_type.format_dya(),
                ef.effect.as_str()
            ));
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
                out.push_str(&format!(
                    "{}: {} {}",
                    p.name,
                    p.mode.as_str(),
                    p.ty.format_dya()
                ));
            }
            out.push_str(&format!(
                ") -> {} !{};\n",
                ecf.ret_type.format_dya(),
                ecf.effect.as_str()
            ));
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
                out.push_str(&format!(
                    "{}: {} {}",
                    p.name,
                    p.mode.as_str(),
                    p.ty.format_dya()
                ));
            }
            out.push_str(&format!(
                ") -> {} !{};\n",
                ejf.ret_type.format_dya(),
                ejf.effect.as_str()
            ));
        }
        has_prev = true;
    }

    if !module.states.is_empty() {
        if has_prev {
            out.push('\n');
        }
        for st in &module.states {
            out.push_str(&format!("state {}: {} = ", st.name, st.ty.format_dya()));
            emit_expr(&st.init, &mut out);
            out.push_str(";\n");
        }
        has_prev = true;
    }

    for sty in &module.styles {
        if has_prev {
            out.push('\n');
        }
        out.push_str("style {\n");
        for r in &sty.rules {
            out.push_str(&format!("  {}\n", escape_str(r)));
        }
        out.push_str("}\n");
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
        out.push_str(&format!(
            "{}: {} {}",
            p.name,
            p.mode.as_str(),
            p.ty.format_dya()
        ));
    }
    out.push_str(") !dom {\n");
    for node in &v.body {
        emit_ui_node(node, 1, out);
    }
    out.push_str("}\n");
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
            out.push_str(&format!("el {}(", tag));
            let mut first = true;
            for a in attrs {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                out.push_str(&a.name);
                out.push('=');
                emit_expr(&a.value, out);
            }
            for ev in events {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                out.push_str(&format!("{}={}", ev.event, ev.handler));
            }
            if children.is_empty() {
                out.push_str(") {}\n");
            } else {
                out.push_str(") {\n");
                for c in children {
                    emit_ui_node(c, level + 1, out);
                }
                indent(level, out);
                out.push_str("}\n");
            }
        }
        UiNode::Text(expr) => {
            indent(level, out);
            out.push_str("text(");
            emit_expr(expr, out);
            out.push_str(");\n");
        }
        UiNode::For {
            var,
            var_mode,
            var_ty,
            iter,
            body,
        } => {
            indent(level, out);
            out.push_str(&format!(
                "for ({}: {} {} in ",
                var,
                var_mode.as_str(),
                var_ty.format_dya()
            ));
            emit_expr(iter, out);
            out.push_str(") {\n");
            for c in body {
                emit_ui_node(c, level + 1, out);
            }
            indent(level, out);
            out.push_str("}\n");
        }
        UiNode::If {
            cond,
            then_nodes,
            else_nodes,
        } => {
            indent(level, out);
            out.push_str("if (");
            emit_expr(cond, out);
            out.push_str(") {\n");
            for c in then_nodes {
                emit_ui_node(c, level + 1, out);
            }
            indent(level, out);
            if else_nodes.is_empty() {
                out.push_str("}\n");
            } else {
                out.push_str("} else {\n");
                for c in else_nodes {
                    emit_ui_node(c, level + 1, out);
                }
                indent(level, out);
                out.push_str("}\n");
            }
        }
        UiNode::ComponentCall { name, args, children } => {
            indent(level, out);
            out.push_str(&format!("render {}(", name));
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&format!("{} ", a.mode.as_str()));
                emit_expr(&a.expr, out);
            }
            if children.is_empty() {
                out.push_str(");\n");
            } else {
                out.push_str(") {\n");
                for c in children {
                    emit_ui_node(c, level + 1, out);
                }
                indent(level, out);
                out.push_str("}\n");
            }
        }
        UiNode::Slot => {
            indent(level, out);
            out.push_str("slot();\n");
        }
    }
}

fn emit_struct(s: &StructDecl, out: &mut String) {
    out.push_str(&format!("struct {}", s.name));
    if !s.type_params.is_empty() {
        out.push_str(&format!("<{}>", s.type_params.join(", ")));
    }
    out.push_str(" {\n");
    for f in &s.fields {
        out.push_str(&format!("  {}: {},\n", f.name, f.ty.format_dya()));
    }
    out.push_str("}\n");
}

fn emit_enum(e: &EnumDecl, out: &mut String) {
    out.push_str(&format!("enum {} {{\n", e.name));
    for v in &e.variants {
        if v.fields.is_empty() {
            out.push_str(&format!("  {},\n", v.name));
        } else {
            let fields: Vec<String> = v.fields.iter().map(|t| t.format_dya()).collect();
            out.push_str(&format!("  {}({}),\n", v.name, fields.join(", ")));
        }
    }
    out.push_str("}\n");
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
        out.push_str(&format!(
            "{}: {} {}",
            p.name,
            p.mode.as_str(),
            p.ty.format_dya()
        ));
    }
    out.push_str(&format!(
        ") -> {} !{} {{\n",
        f.ret_type.format_dya(),
        f.effect.as_str()
    ));
    for stmt in &f.body {
        emit_stmt(stmt, 1, out);
    }
    out.push_str("}\n");
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn emit_pattern(pat: &Pattern, out: &mut String) {
    match pat {
        Pattern::Wildcard => out.push('_'),
        Pattern::None => out.push_str("None"),
        Pattern::Some { var, mode, ty } => {
            out.push_str(&format!("Some({}: {} {})", var, mode.as_str(), ty.format_dya()));
        }
        Pattern::Ok { var, mode, ty } => {
            out.push_str(&format!("Ok({}: {} {})", var, mode.as_str(), ty.format_dya()));
        }
        Pattern::Err { var, mode, ty } => {
            out.push_str(&format!("Err({}: {} {})", var, mode.as_str(), ty.format_dya()));
        }
        Pattern::EnumVariant {
            enum_name,
            variant,
            bindings,
        } => {
            out.push_str(&format!("{}::{}", enum_name, variant));
            if !bindings.is_empty() {
                out.push('(');
                for (i, (bname, bmode, bty)) in bindings.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&format!("{}: {} {}", bname, bmode.as_str(), bty.format_dya()));
                }
                out.push(')');
            }
        }
        Pattern::IntLit(v) => out.push_str(&v.to_string()),
        Pattern::BoolLit(b) => out.push_str(if *b { "true" } else { "false" }),
        Pattern::StrLit(s) => out.push_str(&escape_str(s)),
    }
}

fn emit_stmt(stmt: &Stmt, level: usize, out: &mut String) {
    match stmt {
        Stmt::Let {
            name,
            mutability,
            ty,
            init,
        } => {
            indent(level, out);
            let kw = match mutability {
                Mutability::Immut => "let",
                Mutability::Mut => "mut",
            };
            out.push_str(&format!("{} {}: {} = ", kw, name, ty.format_dya()));
            emit_expr(init, out);
            out.push_str(";\n");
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
                    emit_expr(index, out);
                    out.push(']');
                }
            }
            out.push_str(&format!(" {} ", op.as_str()));
            emit_expr(value, out);
            out.push_str(";\n");
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            indent(level, out);
            out.push_str("if (");
            emit_expr(cond, out);
            out.push_str(") {\n");
            for s in then_body {
                emit_stmt(s, level + 1, out);
            }
            indent(level, out);
            if else_body.is_empty() {
                out.push_str("}\n");
            } else {
                out.push_str("} else {\n");
                for s in else_body {
                    emit_stmt(s, level + 1, out);
                }
                indent(level, out);
                out.push_str("}\n");
            }
        }
        Stmt::Match {
            scrutinee,
            scrutinee_mode,
            arms,
        } => {
            indent(level, out);
            out.push_str(&format!("match ({} ", scrutinee_mode.as_str()));
            emit_expr(scrutinee, out);
            out.push_str(") {\n");
            for arm in arms {
                indent(level + 1, out);
                emit_pattern(&arm.pattern, out);
                out.push_str(" => {\n");
                for s in &arm.body {
                    emit_stmt(s, level + 2, out);
                }
                indent(level + 1, out);
                out.push_str("}\n");
            }
            indent(level, out);
            out.push_str("}\n");
        }
        Stmt::ForIn {
            var,
            var_mode,
            var_ty,
            iter,
            body,
        } => {
            indent(level, out);
            out.push_str(&format!(
                "for ({}: {} {} in ",
                var,
                var_mode.as_str(),
                var_ty.format_dya()
            ));
            emit_expr(iter, out);
            out.push_str(") {\n");
            for s in body {
                emit_stmt(s, level + 1, out);
            }
            indent(level, out);
            out.push_str("}\n");
        }
        Stmt::While { cond, body } => {
            indent(level, out);
            out.push_str("while (");
            emit_expr(cond, out);
            out.push_str(") {\n");
            for s in body {
                emit_stmt(s, level + 1, out);
            }
            indent(level, out);
            out.push_str("}\n");
        }
        Stmt::Return(expr) => {
            indent(level, out);
            if let Some(e) = expr {
                out.push_str("return ");
                emit_expr(e, out);
                out.push_str(";\n");
            } else {
                out.push_str("return;\n");
            }
        }
        Stmt::ExprStmt(expr) => {
            indent(level, out);
            emit_expr(expr, out);
            out.push_str(";\n");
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

fn emit_expr(expr: &TypedExpr, out: &mut String) {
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
            out.push('(');
            emit_expr(left, out);
            out.push_str(&format!(" {} ", op.as_str()));
            emit_expr(right, out);
            out.push(')');
        }
        ExprKind::Unary { op, expr } => {
            match op {
                UnaryOp::Neg => out.push('-'),
                UnaryOp::Not => out.push('!'),
            }
            emit_expr(expr, out);
        }
        ExprKind::Call {
            callee,
            type_args,
            args,
        } => {
            out.push_str(callee);
            if !type_args.is_empty() {
                let ts: Vec<String> = type_args.iter().map(|t| t.format_dya()).collect();
                out.push_str(&format!("<{}>", ts.join(", ")));
            }
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(a.mode.as_str());
                out.push(' ');
                emit_expr(&a.expr, out);
            }
            out.push(')');
        }
        ExprKind::MethodCall {
            receiver,
            method,
            args,
        } => {
            emit_expr(receiver, out);
            out.push('.');
            out.push_str(method);
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(a.mode.as_str());
                out.push(' ');
                emit_expr(&a.expr, out);
            }
            out.push(')');
        }
        ExprKind::ListLit(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                emit_expr(item, out);
            }
            out.push(']');
        }
        ExprKind::MapLit(entries) => {
            if entries.is_empty() {
                if let Type::Map(k, v) = &expr.ty {
                    out.push_str(&format!("Map<{}, {}>{{}}", k.format_dya(), v.format_dya()));
                } else {
                    out.push_str("{}");
                }
            } else {
                out.push_str("{ ");
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    emit_expr(k, out);
                    out.push_str(": ");
                    emit_expr(v, out);
                }
                out.push_str(" }");
            }
        }
        ExprKind::Index { list, index } => {
            emit_expr(list, out);
            out.push('[');
            emit_expr(index, out);
            out.push(']');
        }
        ExprKind::FieldAccess { object, field } => {
            emit_expr(object, out);
            out.push('.');
            out.push_str(field);
        }
        ExprKind::StructLit {
            name,
            type_args,
            fields,
        } => {
            out.push_str(name);
            if !type_args.is_empty() {
                let ts: Vec<String> = type_args.iter().map(|t| t.format_dya()).collect();
                out.push_str(&format!("<{}>", ts.join(", ")));
            }
            out.push_str(" { ");
            for (i, (fname, fval)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(fname);
                out.push_str(": ");
                emit_expr(fval, out);
            }
            out.push_str(" }");
        }
        ExprKind::Closure {
            params,
            ret_type,
            effect,
            body,
        } => {
            out.push('|');
            for (i, p) in params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&format!(
                    "{}: {} {}",
                    p.name,
                    p.mode.as_str(),
                    p.ty.format_dya()
                ));
            }
            out.push_str(&format!(
                "| -> {} !{} {{ ",
                ret_type.format_dya(),
                effect.as_str()
            ));
            for s in body {
                let mut tmp = String::new();
                emit_stmt(s, 0, &mut tmp);
                out.push_str(tmp.trim());
                out.push(' ');
            }
            out.push('}');
        }
        ExprKind::Some(inner) => {
            out.push_str("Some(own ");
            emit_expr(inner, out);
            out.push(')');
        }
        ExprKind::None => {
            if let Type::Option(inner) = &expr.ty {
                out.push_str(&format!("None<{}>", inner.format_dya()));
            } else {
                out.push_str("None");
            }
        }
        ExprKind::Ok(inner) => {
            if let Type::Result(ok_ty, err_ty) = &expr.ty {
                out.push_str(&format!(
                    "Ok<{}, {}>(own ",
                    ok_ty.format_dya(),
                    err_ty.format_dya()
                ));
                emit_expr(inner, out);
                out.push(')');
            } else {
                out.push_str("Ok(own ");
                emit_expr(inner, out);
                out.push(')');
            }
        }
        ExprKind::Err(inner) => {
            if let Type::Result(ok_ty, err_ty) = &expr.ty {
                out.push_str(&format!(
                    "Err<{}, {}>(own ",
                    ok_ty.format_dya(),
                    err_ty.format_dya()
                ));
                emit_expr(inner, out);
                out.push(')');
            } else {
                out.push_str("Err(own ");
                emit_expr(inner, out);
                out.push(')');
            }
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
                    out.push_str("own ");
                    emit_expr(a, out);
                }
                out.push(')');
            }
        }
        ExprKind::Await(inner) => {
            out.push_str("await ");
            emit_expr(inner, out);
        }
    }
}
