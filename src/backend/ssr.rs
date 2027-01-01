//! Compile-time SEO pre-rendering (SSR) and zero-WASM static HTML export.

use std::collections::HashMap;

use crate::backend::utility_css::generate_utility_css;
use crate::ir::{BinOp, ExprKind, TypedExpr, UiNode, UnaryOp};
use crate::loader::Program;
use crate::manifest::WebConfig;

pub fn is_purely_static(program: &Program) -> bool {
    if program.entry.views.is_empty() {
        return false;
    }
    if program.entry.imports_std("three")
        || program.entry.imports_std("audio")
        || program.entry.imports_std("web")
        || !program.entry.extern_js_fns.is_empty()
    {
        return false;
    }
    for f in &program.entry.functions {
        if matches!(
            f.name.as_str(),
            "on_start" | "on_frame" | "on_resize" | "on_visibility" | "on_dispose"
        ) {
            return false;
        }
    }
    !program.entry.views.iter().any(|v| nodes_have_events(&v.body))
}

fn nodes_have_events(nodes: &[UiNode]) -> bool {
    for n in nodes {
        match n {
            UiNode::Element {
                events, children, ..
            } => {
                if !events.is_empty() || nodes_have_events(children) {
                    return true;
                }
            }
            UiNode::For { body, .. } => {
                if nodes_have_events(body) {
                    return true;
                }
            }
            UiNode::If {
                then_nodes,
                else_nodes,
                ..
            } => {
                if nodes_have_events(then_nodes) || nodes_have_events(else_nodes) {
                    return true;
                }
            }
            UiNode::ComponentCall { children, .. } => {
                if nodes_have_events(children) {
                    return true;
                }
            }
            UiNode::Text(_) | UiNode::Slot => {}
        }
    }
    false
}

#[derive(Clone)]
enum Val {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    List(Vec<Val>),
    Struct(HashMap<String, Val>),
}

impl Val {
    fn to_text(&self) -> String {
        match self {
            Val::Int(v) => v.to_string(),
            Val::Float(v) => v.to_string(),
            Val::Bool(b) => b.to_string(),
            Val::Str(s) => s.clone(),
            Val::List(_) | Val::Struct(_) => String::new(),
        }
    }
}

fn eval_expr(expr: &TypedExpr, env: &HashMap<String, Val>) -> Option<Val> {
    match &expr.kind {
        ExprKind::IntLit(v) => Some(Val::Int(*v)),
        ExprKind::FloatLit(v) => Some(Val::Float(v.0)),
        ExprKind::BoolLit(b) => Some(Val::Bool(*b)),
        ExprKind::StrLit(s) => Some(Val::Str(s.clone())),
        ExprKind::Var(name) => env.get(name).cloned(),
        ExprKind::ListLit(items) => {
            let mut out = Vec::new();
            for it in items {
                out.push(eval_expr(it, env)?);
            }
            Some(Val::List(out))
        }
        ExprKind::StructLit { fields, .. } => {
            let mut map = HashMap::new();
            for (k, v) in fields {
                map.insert(k.clone(), eval_expr(v, env)?);
            }
            Some(Val::Struct(map))
        }
        ExprKind::FieldAccess { object, field } => {
            if let Val::Struct(map) = eval_expr(object, env)? {
                map.get(field).cloned()
            } else {
                None
            }
        }
        ExprKind::Unary { op, expr } => match (op, eval_expr(expr, env)?) {
            (UnaryOp::Not, Val::Bool(b)) => Some(Val::Bool(!b)),
            (UnaryOp::Neg, Val::Int(v)) => Some(Val::Int(-v)),
            (UnaryOp::Neg, Val::Float(v)) => Some(Val::Float(-v)),
            _ => None,
        },
        ExprKind::Binary { op, left, right } => {
            let l = eval_expr(left, env)?;
            let r = eval_expr(right, env)?;
            match (op, l, r) {
                (BinOp::Eq, Val::Int(a), Val::Int(b)) => Some(Val::Bool(a == b)),
                (BinOp::Ne, Val::Int(a), Val::Int(b)) => Some(Val::Bool(a != b)),
                (BinOp::Lt, Val::Int(a), Val::Int(b)) => Some(Val::Bool(a < b)),
                (BinOp::Gt, Val::Int(a), Val::Int(b)) => Some(Val::Bool(a > b)),
                (BinOp::Le, Val::Int(a), Val::Int(b)) => Some(Val::Bool(a <= b)),
                (BinOp::Ge, Val::Int(a), Val::Int(b)) => Some(Val::Bool(a >= b)),
                (BinOp::Eq, Val::Bool(a), Val::Bool(b)) => Some(Val::Bool(a == b)),
                (BinOp::Eq, Val::Str(a), Val::Str(b)) => Some(Val::Bool(a == b)),
                (BinOp::And, Val::Bool(a), Val::Bool(b)) => Some(Val::Bool(a && b)),
                (BinOp::Or, Val::Bool(a), Val::Bool(b)) => Some(Val::Bool(a || b)),
                (BinOp::Add, Val::Int(a), Val::Int(b)) => Some(Val::Int(a + b)),
                (BinOp::Sub, Val::Int(a), Val::Int(b)) => Some(Val::Int(a - b)),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render_nodes(
    nodes: &[UiNode],
    env: &HashMap<String, Val>,
    views: &HashMap<String, &crate::ir::ViewDecl>,
    slot_nodes: &[UiNode],
    out: &mut String,
) {
    for n in nodes {
        match n {
            UiNode::Element {
                tag,
                attrs,
                children,
                ..
            } => {
                out.push('<');
                out.push_str(tag);
                for a in attrs {
                    let attr_name = if a.name == "key" {
                        "data-dyro-key"
                    } else {
                        a.name.as_str()
                    };
                    if let Some(v) = eval_expr(&a.value, env) {
                        out.push(' ');
                        out.push_str(attr_name);
                        out.push_str("=\"");
                        out.push_str(&escape_html(&v.to_text()));
                        out.push('"');
                    }
                }
                if matches!(tag.as_str(), "input" | "img" | "br" | "hr" | "meta" | "link") {
                    out.push_str(" />");
                } else {
                    out.push('>');
                    render_nodes(children, env, views, slot_nodes, out);
                    out.push_str("</");
                    out.push_str(tag);
                    out.push('>');
                }
            }
            UiNode::Text(expr) => {
                if let Some(v) = eval_expr(expr, env) {
                    out.push_str(&escape_html(&v.to_text()));
                }
            }
            UiNode::If {
                cond,
                then_nodes,
                else_nodes,
            } => {
                if let Some(Val::Bool(b)) = eval_expr(cond, env) {
                    if b {
                        render_nodes(then_nodes, env, views, slot_nodes, out);
                    } else {
                        render_nodes(else_nodes, env, views, slot_nodes, out);
                    }
                }
            }
            UiNode::For {
                var, iter, body, ..
            } => {
                if let Some(Val::List(items)) = eval_expr(iter, env) {
                    for it in items {
                        let mut child_env = env.clone();
                        child_env.insert(var.clone(), it);
                        render_nodes(body, &child_env, views, slot_nodes, out);
                    }
                }
            }
            UiNode::Slot => {
                render_nodes(slot_nodes, env, views, &[], out);
            }
            UiNode::ComponentCall { name, args, children } => {
                let eval_args: Vec<Val> = args
                    .iter()
                    .filter_map(|a| eval_expr(&a.expr, env))
                    .collect();
                if eval_args.len() != args.len() {
                    continue;
                }
                match name.as_str() {
                    "ui_badge" if eval_args.len() == 2 => {
                        let label = escape_html(&eval_args[0].to_text());
                        let (bg, fg) = tone_colors(&eval_args[1].to_text());
                        out.push_str(&format!(
                            "<span style=\"display:inline-block;padding:2px 10px;border-radius:9999px;font-size:12px;font-weight:700;background:{bg};color:{fg}\">{label}</span>"
                        ));
                    }
                    "ui_progress" if eval_args.len() == 3 => {
                        let val = as_f64(&eval_args[0]);
                        let max = as_f64(&eval_args[1]).max(0.0001);
                        let pct = ((val / max) * 100.0).clamp(0.0, 100.0);
                        let (_, fg) = tone_colors(&eval_args[2].to_text());
                        out.push_str(&format!(
                            "<div style=\"width:100%;height:10px;background:#1e293b;border-radius:9999px;overflow:hidden\"><div style=\"width:{pct:.1}%;height:100%;background:{fg}\"></div></div>"
                        ));
                    }
                    "ui_bar_chart" if eval_args.len() == 3 => {
                        if let (Val::List(vals), Val::List(labs)) = (&eval_args[0], &eval_args[1]) {
                            let color = escape_html(&eval_args[2].to_text());
                            let nums: Vec<f64> = vals.iter().map(as_f64).collect();
                            let max_v = nums.iter().copied().fold(1.0_f64, f64::max);
                            let n = nums.len().max(1);
                            let w = 400.0;
                            let h = 160.0;
                            let bw = (w / n as f64) * 0.68;
                            let step = w / n as f64;
                            out.push_str("<svg viewBox=\"0 0 400 185\" style=\"width:100%;height:auto;display:block\">");
                            for (i, v) in nums.iter().enumerate() {
                                let bh = (v / max_v).clamp(0.0, 1.0) * (h - 20.0);
                                let x = i as f64 * step + (step - bw) * 0.5;
                                let y = h - bh;
                                let lbl = labs.get(i).map(|x| escape_html(&x.to_text())).unwrap_or_default();
                                out.push_str(&format!(
                                    "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bw:.1}\" height=\"{bh:.1}\" rx=\"6\" fill=\"{color}\" />"
                                ));
                                let tx = x + bw * 0.5;
                                out.push_str(&format!(
                                    "<text x=\"{tx:.1}\" y=\"178\" text-anchor=\"middle\" fill=\"#94a3b8\" font-size=\"11\">{lbl}</text>"
                                ));
                            }
                            out.push_str("</svg>");
                        }
                    }
                    "ui_sparkline" if eval_args.len() == 2 => {
                        if let Val::List(vals) = &eval_args[0] {
                            let color = escape_html(&eval_args[1].to_text());
                            let nums: Vec<f64> = vals.iter().map(as_f64).collect();
                            let max_v = nums.iter().copied().fold(1.0_f64, f64::max);
                            let min_v = nums.iter().copied().fold(max_v, f64::min);
                            let span = (max_v - min_v).max(0.0001);
                            let n = nums.len().max(2);
                            let mut pts = String::new();
                            for (i, v) in nums.iter().enumerate() {
                                let x = (i as f64 / (n - 1) as f64) * 240.0;
                                let y = 52.0 - ((v - min_v) / span) * 44.0;
                                if i > 0 { pts.push(' '); }
                                pts.push_str(&format!("{x:.1},{y:.1}"));
                            }
                            out.push_str(&format!(
                                "<svg viewBox=\"0 0 240 60\" style=\"width:100%;height:auto;display:block\"><polyline fill=\"none\" stroke=\"{color}\" stroke-width=\"2.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" points=\"{pts}\" /></svg>"
                            ));
                        }
                    }
                    "ui_alert" if eval_args.len() == 3 => {
                        let title = escape_html(&eval_args[0].to_text());
                        let body = escape_html(&eval_args[1].to_text());
                        let (bg, fg) = tone_colors(&eval_args[2].to_text());
                        out.push_str(&format!(
                            "<div role=\"alert\" style=\"padding:14px 18px;border-radius:12px;background:{bg};border:1px solid {fg};color:#f8fafc\"><strong style=\"color:{fg};display:block;margin-bottom:4px\">{title}</strong><span style=\"font-size:13px\">{body}</span></div>"
                        ));
                    }
                    "ui_stat" if eval_args.len() == 4 => {
                        let lbl = escape_html(&eval_args[0].to_text());
                        let val = escape_html(&eval_args[1].to_text());
                        let delta = escape_html(&eval_args[2].to_text());
                        let (bg, fg) = tone_colors(&eval_args[3].to_text());
                        out.push_str(&format!(
                            "<div style=\"padding:18px;border-radius:14px;background:#0f172a;border:1px solid #1e293b\"><div style=\"display:flex;justify-content:space-between;align-items:center\"><span style=\"font-size:11px;letter-spacing:0.12em;text-transform:uppercase;color:#94a3b8;font-weight:700\">{lbl}</span><span style=\"padding:2px 8px;border-radius:9999px;font-size:11px;font-weight:700;background:{bg};color:{fg}\">{delta}</span></div><div style=\"font-size:28px;font-weight:900;color:#fff;margin-top:6px\">{val}</div></div>"
                        ));
                    }
                    "ui_table" if eval_args.len() == 2 => {
                        if let (Val::List(hdrs), Val::List(rows)) = (&eval_args[0], &eval_args[1]) {
                            out.push_str("<table style=\"width:100%;border-collapse:collapse;font-size:14px\"><thead><tr>");
                            for h in hdrs {
                                out.push_str(&format!("<th style=\"text-align:left;padding:10px 12px;border-bottom:1px solid #334155;color:#94a3b8;font-size:11px;text-transform:uppercase\">{}</th>", escape_html(&h.to_text())));
                            }
                            out.push_str("</tr></thead><tbody>");
                            for r in rows {
                                if let Val::List(cells) = r {
                                    out.push_str("<tr>");
                                    for c in cells {
                                        out.push_str(&format!("<td style=\"padding:10px 12px;border-bottom:1px solid #1e293b;color:#e2e8f0\">{}</td>", escape_html(&c.to_text())));
                                    }
                                    out.push_str("</tr>");
                                }
                            }
                            out.push_str("</tbody></table>");
                        }
                    }
                    "ui_modal" if eval_args.len() == 3 => {
                        if matches!(eval_args[0], Val::Bool(true)) {
                            let title = escape_html(&eval_args[1].to_text());
                            let body = escape_html(&eval_args[2].to_text());
                            out.push_str(&format!(
                                "<div role=\"dialog\" aria-modal=\"true\" style=\"position:fixed;inset:0;display:flex;align-items:center;justify-content:center;background:rgba(2,6,23,0.75);z-index:50\"><div style=\"max-width:440px;width:90%;padding:24px;border-radius:16px;background:#0f172a;border:1px solid #334155;color:#f8fafc\"><h3 style=\"margin:0 0 8px\">{title}</h3><p style=\"margin:0;color:#cbd5e1;font-size:14px\">{body}</p></div></div>"
                            ));
                        }
                    }
                    "ui_toast" if eval_args.len() == 3 => {
                        if matches!(eval_args[0], Val::Bool(true)) {
                            let msg = escape_html(&eval_args[1].to_text());
                            let (bg, fg) = tone_colors(&eval_args[2].to_text());
                            out.push_str(&format!(
                                "<div role=\"status\" style=\"position:fixed;right:20px;bottom:20px;padding:12px 18px;border-radius:12px;background:{bg};border:1px solid {fg};color:#fff;font-weight:600;z-index:60\">{msg}</div>"
                            ));
                        }
                    }
                    _ => {
                        if let Some(target_view) = views.get(name) {
                            let mut child_env = env.clone();
                            for (p, v) in target_view.params.iter().zip(eval_args.into_iter()) {
                                child_env.insert(p.name.clone(), v);
                            }
                            render_nodes(&target_view.body, &child_env, views, children, out);
                        }
                    }
                }
            }
        }
    }
}

fn as_f64(v: &Val) -> f64 {
    match v {
        Val::Float(f) => *f,
        Val::Int(i) => *i as f64,
        _ => 0.0,
    }
}

fn tone_colors(tone: &str) -> (&'static str, &'static str) {
    match tone {
        "emerald" => ("rgba(16,185,129,0.18)", "#34d399"),
        "amber" => ("rgba(245,158,11,0.18)", "#fbbf24"),
        "rose" => ("rgba(244,63,94,0.18)", "#fb7185"),
        "slate" => ("rgba(148,163,184,0.18)", "#cbd5e1"),
        _ => ("rgba(6,182,212,0.18)", "#22d3ee"),
    }
}

pub fn render_initial_html(program: &Program) -> String {
    let root_view = program
        .entry
        .views
        .iter()
        .find(|v| v.name == "app")
        .or_else(|| program.entry.views.iter().find(|v| v.params.is_empty()))
        .or_else(|| program.entry.views.first());
    let Some(view) = root_view else {
        return String::new();
    };
    let mut views_map = HashMap::new();
    for v in &program.entry.views {
        views_map.insert(v.name.clone(), v);
    }
    let mut env = HashMap::new();
    for st in &program.entry.states {
        if let Some(v) = eval_expr(&st.init, &env) {
            env.insert(st.name.clone(), v);
        }
    }
    let mut out = String::new();
    render_nodes(&view.body, &env, &views_map, &[], &mut out);
    out
}

pub fn render_head_tags(default_title: &str, web: &WebConfig) -> String {
    let title = web.title.as_deref().unwrap_or(default_title);
    let mut out = String::new();
    out.push_str(&format!("  <title>{}</title>\n", escape_html(title)));
    if let Some(desc) = &web.description {
        let e = escape_html(desc);
        out.push_str(&format!("  <meta name=\"description\" content=\"{e}\" />\n"));
        out.push_str(&format!("  <meta property=\"og:title\" content=\"{}\" />\n", escape_html(title)));
        out.push_str(&format!("  <meta property=\"og:description\" content=\"{e}\" />\n"));
    }
    if let Some(og) = &web.og_image {
        out.push_str(&format!("  <meta property=\"og:image\" content=\"{}\" />\n", escape_html(og)));
    }
    if let Some(canon) = &web.canonical {
        out.push_str(&format!("  <link rel=\"canonical\" href=\"{}\" />\n", escape_html(canon)));
    }
    for css_url in &web.stylesheets {
        out.push_str(&format!("  <link rel=\"stylesheet\" href=\"{}\" />\n", escape_html(css_url)));
    }
    for js_url in &web.scripts {
        out.push_str(&format!("  <script src=\"{}\" defer></script>\n", escape_html(js_url)));
    }
    out
}

pub fn build_static_html(program: &Program, default_title: &str, web: &WebConfig) -> String {
    let lang = web.lang.as_deref().unwrap_or("en");
    let head_tags = render_head_tags(default_title, web);
    let mut css = generate_utility_css(program);
    for sty in &program.entry.styles {
        for r in &sty.rules {
            css.push_str("    ");
            css.push_str(r);
            css.push('\n');
        }
    }
    let body_html = render_initial_html(program);
    format!(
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
           <div id=\"app\">{body_html}</div>\n\
         </body>\n\
         </html>\n"
    )
}
