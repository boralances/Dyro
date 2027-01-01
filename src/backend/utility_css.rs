//! Zero-runtime Tailwind-inspired utility CSS compiler.
//! Scans `class="..."` string literals in Dyro views and emits only the used CSS rules.

use std::collections::BTreeSet;

use crate::ir::{ExprKind, UiNode};
use crate::loader::Program;

pub fn generate_utility_css(program: &Program) -> String {
    let mut tokens = BTreeSet::new();
    for view in &program.entry.views {
        collect_nodes(&view.body, &mut tokens);
    }
    let mut base_rules = Vec::new();
    let mut md_rules = Vec::new();
    let mut lg_rules = Vec::new();

    for tok in &tokens {
        if let Some(rest) = tok.strip_prefix("md:") {
            if let Some(decl) = compile_token(tok, rest) {
                md_rules.push(decl);
            }
        } else if let Some(rest) = tok.strip_prefix("lg:") {
            if let Some(decl) = compile_token(tok, rest) {
                lg_rules.push(decl);
            }
        } else if let Some(decl) = compile_token(tok, tok) {
            base_rules.push(decl);
        }
    }

    let mut out = String::new();
    if tokens.iter().any(|t| t.ends_with("animate-pulse")) {
        out.push_str("    @keyframes dyro-pulse { 0%,100% { opacity: 1; } 50% { opacity: .5; } }\n");
    }
    if tokens.iter().any(|t| t.ends_with("animate-spin")) {
        out.push_str("    @keyframes dyro-spin { to { transform: rotate(360deg); } }\n");
    }
    if tokens.iter().any(|t| t.ends_with("animate-bounce")) {
        out.push_str("    @keyframes dyro-bounce { 0%,100% { transform: translateY(-12%); } 50% { transform: none; } }\n");
    }
    for r in base_rules {
        out.push_str("    ");
        out.push_str(&r);
        out.push('\n');
    }
    if !md_rules.is_empty() {
        out.push_str("    @media (min-width: 768px) {\n");
        for r in md_rules {
            out.push_str("      ");
            out.push_str(&r);
            out.push('\n');
        }
        out.push_str("    }\n");
    }
    if !lg_rules.is_empty() {
        out.push_str("    @media (min-width: 1024px) {\n");
        for r in lg_rules {
            out.push_str("      ");
            out.push_str(&r);
            out.push('\n');
        }
        out.push_str("    }\n");
    }
    out
}

fn collect_nodes(nodes: &[UiNode], out: &mut BTreeSet<String>) {
    for n in nodes {
        match n {
            UiNode::Element {
                attrs, children, ..
            } => {
                for a in attrs {
                    if a.name == "class" {
                        if let ExprKind::StrLit(s) = &a.value.kind {
                            for tok in s.split_whitespace() {
                                out.insert(tok.to_string());
                            }
                        }
                    }
                }
                collect_nodes(children, out);
            }
            UiNode::For { body, .. } => collect_nodes(body, out),
            UiNode::If {
                then_nodes,
                else_nodes,
                ..
            } => {
                collect_nodes(then_nodes, out);
                collect_nodes(else_nodes, out);
            }
            UiNode::ComponentCall { children, .. } => collect_nodes(children, out),
            UiNode::Text(_) | UiNode::Slot => {}
        }
    }
}

fn escape_selector(class_name: &str) -> String {
    let mut s = String::with_capacity(class_name.len() + 4);
    s.push('.');
    for ch in class_name.chars() {
        if matches!(ch, ':' | '[' | ']' | '#' | '/' | '.' | '%') {
            s.push('\\');
        }
        s.push(ch);
    }
    s
}

fn compile_token(full_class: &str, raw: &str) -> Option<String> {
    let (pseudo, core) = if let Some(r) = raw.strip_prefix("hover:") {
        (":hover", r)
    } else if let Some(r) = raw.strip_prefix("focus:") {
        (":focus", r)
    } else if let Some(r) = raw.strip_prefix("active:") {
        (":active", r)
    } else if let Some(r) = raw.strip_prefix("disabled:") {
        (":disabled", r)
    } else {
        ("", raw)
    };
    let decls = core_decls(core)?;
    Some(format!("{}{} {{ {} }}", escape_selector(full_class), pseudo, decls))
}

fn spacing(k: &str) -> Option<&'static str> {
    match k {
        "0" => Some("0px"),
        "1" => Some("0.25rem"),
        "2" => Some("0.5rem"),
        "3" => Some("0.75rem"),
        "4" => Some("1rem"),
        "5" => Some("1.25rem"),
        "6" => Some("1.5rem"),
        "8" => Some("2rem"),
        "10" => Some("2.5rem"),
        "12" => Some("3rem"),
        "16" => Some("4rem"),
        "20" => Some("5rem"),
        "24" => Some("6rem"),
        _ => None,
    }
}

fn color(name: &str) -> Option<String> {
    if let Some(hex) = name.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if hex.starts_with('#') || hex.starts_with("rgb") {
            return Some(hex.to_string());
        }
    }
    let hex = match name {
        "white" => "#ffffff",
        "black" => "#000000",
        "transparent" => "transparent",
        "slate-50" => "#f8fafc",
        "slate-100" => "#f1f5f9",
        "slate-200" => "#e2e8f0",
        "slate-300" => "#cbd5e1",
        "slate-400" => "#94a3b8",
        "slate-500" => "#64748b",
        "slate-600" => "#475569",
        "slate-700" => "#334155",
        "slate-800" => "#1e293b",
        "slate-900" => "#0f172a",
        "slate-950" => "#020617",
        "zinc-800" => "#27272a",
        "zinc-900" => "#18181b",
        "zinc-950" => "#09090b",
        "blue-400" => "#60a5fa",
        "blue-500" => "#3b82f6",
        "blue-600" => "#2563eb",
        "cyan-300" => "#67e8f9",
        "cyan-400" => "#22d3ee",
        "cyan-500" => "#06b6d4",
        "emerald-400" => "#34d399",
        "emerald-500" => "#10b981",
        "emerald-600" => "#059669",
        "amber-400" => "#fbbf24",
        "amber-500" => "#f59e0b",
        "rose-400" => "#fb7185",
        "rose-500" => "#f43f5e",
        "rose-600" => "#e11d48",
        "violet-400" => "#a78bfa",
        "violet-500" => "#8b5cf6",
        "violet-600" => "#7c3aed",
        "indigo-400" => "#818cf8",
        "indigo-500" => "#6366f1",
        "indigo-600" => "#4f46e5",
        "purple-500" => "#a855f7",
        "purple-600" => "#9333ea",
        "pink-500" => "#ec4899",
        "teal-400" => "#2dd4bf",
        "teal-500" => "#14b8a6",
        "sky-400" => "#38bdf8",
        "sky-500" => "#0ea5e9",
        "orange-500" => "#f97316",
        "red-500" => "#ef4444",
        "green-500" => "#22c55e",
        "gray-400" => "#9ca3af",
        "gray-800" => "#1f2937",
        "gray-900" => "#111827",
        _ => return None,
    };
    Some(hex.to_string())
}

fn core_decls(c: &str) -> Option<String> {
    let static_rule = match c {
        "block" => "display: block;",
        "inline-block" => "display: inline-block;",
        "flex" => "display: flex;",
        "inline-flex" => "display: inline-flex;",
        "grid" => "display: grid;",
        "hidden" => "display: none;",
        "flex-col" => "flex-direction: column;",
        "flex-row" => "flex-direction: row;",
        "flex-wrap" => "flex-wrap: wrap;",
        "flex-1" => "flex: 1 1 0%;",
        "items-start" => "align-items: flex-start;",
        "items-center" => "align-items: center;",
        "items-end" => "align-items: flex-end;",
        "items-stretch" => "align-items: stretch;",
        "justify-start" => "justify-content: flex-start;",
        "justify-center" => "justify-content: center;",
        "justify-end" => "justify-content: flex-end;",
        "justify-between" => "justify-content: space-between;",
        "justify-around" => "justify-content: space-around;",
        "w-full" => "width: 100%;",
        "w-screen" => "width: 100vw;",
        "w-auto" => "width: auto;",
        "h-full" => "height: 100%;",
        "h-screen" => "height: 100vh;",
        "min-h-screen" => "min-height: 100vh;",
        "mx-auto" => "margin-left: auto; margin-right: auto;",
        "max-w-sm" => "max-width: 24rem;",
        "max-w-md" => "max-width: 28rem;",
        "max-w-lg" => "max-width: 32rem;",
        "max-w-xl" => "max-width: 36rem;",
        "max-w-2xl" => "max-width: 42rem;",
        "max-w-3xl" => "max-width: 48rem;",
        "max-w-4xl" => "max-width: 56rem;",
        "max-w-5xl" => "max-width: 64rem;",
        "max-w-6xl" => "max-width: 72rem;",
        "max-w-7xl" => "max-width: 80rem;",
        "text-xs" => "font-size: 0.75rem; line-height: 1rem;",
        "text-sm" => "font-size: 0.875rem; line-height: 1.25rem;",
        "text-base" => "font-size: 1rem; line-height: 1.5rem;",
        "text-lg" => "font-size: 1.125rem; line-height: 1.75rem;",
        "text-xl" => "font-size: 1.25rem; line-height: 1.75rem;",
        "text-2xl" => "font-size: 1.5rem; line-height: 2rem;",
        "text-3xl" => "font-size: 1.875rem; line-height: 2.25rem;",
        "text-4xl" => "font-size: 2.25rem; line-height: 2.5rem;",
        "text-5xl" => "font-size: 3rem; line-height: 1;",
        "text-6xl" => "font-size: 3.75rem; line-height: 1;",
        "font-normal" => "font-weight: 400;",
        "font-medium" => "font-weight: 500;",
        "font-semibold" => "font-weight: 600;",
        "font-bold" => "font-weight: 700;",
        "font-extrabold" => "font-weight: 800;",
        "font-black" => "font-weight: 900;",
        "tracking-tight" => "letter-spacing: -0.025em;",
        "tracking-wide" => "letter-spacing: 0.05em;",
        "tracking-wider" => "letter-spacing: 0.1em;",
        "tracking-widest" => "letter-spacing: 0.18em;",
        "leading-tight" => "line-height: 1.25;",
        "leading-relaxed" => "line-height: 1.625;",
        "text-left" => "text-align: left;",
        "text-center" => "text-align: center;",
        "text-right" => "text-align: right;",
        "uppercase" => "text-transform: uppercase;",
        "underline" => "text-decoration: underline;",
        "border" => "border-width: 1px; border-style: solid;",
        "border-0" => "border-width: 0;",
        "border-2" => "border-width: 2px; border-style: solid;",
        "rounded" => "border-radius: 0.25rem;",
        "rounded-md" => "border-radius: 0.375rem;",
        "rounded-lg" => "border-radius: 0.5rem;",
        "rounded-xl" => "border-radius: 0.75rem;",
        "rounded-2xl" => "border-radius: 1rem;",
        "rounded-3xl" => "border-radius: 1.5rem;",
        "rounded-full" => "border-radius: 9999px;",
        "shadow" => "box-shadow: 0 1px 3px rgba(0,0,0,0.2);",
        "shadow-md" => "box-shadow: 0 4px 12px rgba(0,0,0,0.25);",
        "shadow-lg" => "box-shadow: 0 10px 25px rgba(0,0,0,0.35);",
        "shadow-xl" => "box-shadow: 0 20px 40px rgba(0,0,0,0.45);",
        "backdrop-blur" => "backdrop-filter: blur(12px);",
        "transition" => "transition: all 150ms ease;",
        "cursor-pointer" => "cursor: pointer;",
        "overflow-hidden" => "overflow: hidden;",
        "static" => "position: static;",
        "fixed" => "position: fixed;",
        "absolute" => "position: absolute;",
        "relative" => "position: relative;",
        "sticky" => "position: sticky;",
        "inset-0" => "inset: 0px;",
        "top-0" => "top: 0px;",
        "right-0" => "right: 0px;",
        "bottom-0" => "bottom: 0px;",
        "left-0" => "left: 0px;",
        "z-0" => "z-index: 0;",
        "z-10" => "z-index: 10;",
        "z-20" => "z-index: 20;",
        "z-30" => "z-index: 30;",
        "z-40" => "z-index: 40;",
        "z-50" => "z-index: 50;",
        "bg-gradient-to-r" => "background-image: linear-gradient(to right, var(--dyro-from, #06b6d4), var(--dyro-to, #3b82f6));",
        "bg-gradient-to-l" => "background-image: linear-gradient(to left, var(--dyro-from, #06b6d4), var(--dyro-to, #3b82f6));",
        "bg-gradient-to-t" => "background-image: linear-gradient(to top, var(--dyro-from, #06b6d4), var(--dyro-to, #3b82f6));",
        "bg-gradient-to-b" => "background-image: linear-gradient(to bottom, var(--dyro-from, #06b6d4), var(--dyro-to, #3b82f6));",
        "bg-gradient-to-br" => "background-image: linear-gradient(to bottom right, var(--dyro-from, #06b6d4), var(--dyro-to, #3b82f6));",
        "bg-gradient-to-tr" => "background-image: linear-gradient(to top right, var(--dyro-from, #06b6d4), var(--dyro-to, #3b82f6));",
        "ring" => "box-shadow: 0 0 0 2px var(--dyro-ring, rgba(56,189,248,0.5));",
        "ring-2" => "box-shadow: 0 0 0 2px var(--dyro-ring, rgba(56,189,248,0.65));",
        "blur-sm" => "filter: blur(4px);",
        "blur-md" => "filter: blur(12px);",
        "blur-lg" => "filter: blur(24px);",
        "scale-95" => "transform: scale(0.95);",
        "scale-100" => "transform: scale(1);",
        "scale-105" => "transform: scale(1.05);",
        "scale-110" => "transform: scale(1.1);",
        "animate-pulse" => "animation: dyro-pulse 2s cubic-bezier(0.4,0,0.6,1) infinite;",
        "animate-spin" => "animation: dyro-spin 1s linear infinite;",
        "animate-bounce" => "animation: dyro-bounce 1s infinite;",
        "truncate" => "overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
        "whitespace-nowrap" => "white-space: nowrap;",
        "select-none" => "user-select: none;",
        "pointer-events-none" => "pointer-events: none;",
        "pointer-events-auto" => "pointer-events: auto;",
        _ => "",
    };
    if !static_rule.is_empty() {
        return Some(static_rule.to_string());
    }
    if let Some(n) = c.strip_prefix("grid-cols-") {
        if let Ok(cols) = n.parse::<u32>() {
            if (1..=12).contains(&cols) {
                return Some(format!(
                    "grid-template-columns: repeat({}, minmax(0, 1fr));",
                    cols
                ));
            }
        }
    }
    if let Some(v) = c.strip_prefix("gap-").and_then(spacing) {
        return Some(format!("gap: {};", v));
    }
    if let Some(v) = c.strip_prefix("p-").and_then(spacing) {
        return Some(format!("padding: {};", v));
    }
    if let Some(v) = c.strip_prefix("px-").and_then(spacing) {
        return Some(format!("padding-left: {}; padding-right: {};", v, v));
    }
    if let Some(v) = c.strip_prefix("py-").and_then(spacing) {
        return Some(format!("padding-top: {}; padding-bottom: {};", v, v));
    }
    if let Some(v) = c.strip_prefix("pt-").and_then(spacing) {
        return Some(format!("padding-top: {};", v));
    }
    if let Some(v) = c.strip_prefix("pb-").and_then(spacing) {
        return Some(format!("padding-bottom: {};", v));
    }
    if let Some(v) = c.strip_prefix("m-").and_then(spacing) {
        return Some(format!("margin: {};", v));
    }
    if let Some(v) = c.strip_prefix("mx-").and_then(spacing) {
        return Some(format!("margin-left: {}; margin-right: {};", v, v));
    }
    if let Some(v) = c.strip_prefix("my-").and_then(spacing) {
        return Some(format!("margin-top: {}; margin-bottom: {};", v, v));
    }
    if let Some(v) = c.strip_prefix("mt-").and_then(spacing) {
        return Some(format!("margin-top: {};", v));
    }
    if let Some(v) = c.strip_prefix("mb-").and_then(spacing) {
        return Some(format!("margin-bottom: {};", v));
    }
    if let Some(col) = c.strip_prefix("bg-").and_then(color) {
        return Some(format!("background-color: {};", col));
    }
    if let Some(col) = c.strip_prefix("text-").and_then(color) {
        return Some(format!("color: {};", col));
    }
    if let Some(col) = c.strip_prefix("border-").and_then(color) {
        return Some(format!("border-color: {};", col));
    }
    if let Some(col) = c.strip_prefix("from-").and_then(color) {
        return Some(format!("--dyro-from: {};", col));
    }
    if let Some(col) = c.strip_prefix("to-").and_then(color) {
        return Some(format!("--dyro-to: {};", col));
    }
    if let Some(col) = c.strip_prefix("ring-").and_then(color) {
        return Some(format!("--dyro-ring: {};", col));
    }
    if let Some(arb) = c.strip_prefix("w-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("width: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("h-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("height: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("max-w-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("max-width: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("min-h-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("min-height: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("p-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("padding: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("m-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("margin: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("gap-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("gap: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("text-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("font-size: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("rounded-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("border-radius: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("grid-cols-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("grid-template-columns: {};", arb.replace('_', " ")));
    }
    if let Some(arb) = c.strip_prefix("z-[").and_then(|s| s.strip_suffix(']')) {
        return Some(format!("z-index: {};", arb));
    }
    if let Some(op) = c.strip_prefix("opacity-") {
        if let Ok(pct) = op.parse::<u32>() {
            if pct <= 100 {
                return Some(format!("opacity: {:.2};", (pct as f64) / 100.0));
            }
        }
    }
    None
}
