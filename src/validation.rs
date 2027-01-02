//! Shared preflight for CLI and in-memory checks.
use crate::{
    diag::Diagnostic,
    frontend::{dya, dyh},
    loader::Program,
    sema, View,
};
use std::collections::HashMap;
pub fn validate_target(
    p: &crate::loader::Program,
    target: &str,
    path: &std::path::Path,
) -> Result<(), Vec<Diagnostic>> {
    use crate::diag::Span;
    let result = match target {
        "wasm" | "html" | "static" => crate::backend::wasm::checked_source(p).and_then(|_| {
            if (target == "html" || target == "static") && p.entry.views.is_empty() {
                Err(Diagnostic::error(
                    "WEB001",
                    "HTML export requires a web view",
                    Span::point(1, 1),
                )
                .with_hint("Try dyro new demo --template web"))
            } else {
                Ok(())
            }
        }),
        "native"
            if p.entry.uses_browser_media()
                || p.modules.iter().any(|(_, m)| m.uses_browser_media()) =>
        {
            Err(Diagnostic::error(
                "WEB004",
                "browser media requires --target wasm or html",
                Span::point(1, 1),
            ))
        }
        "native" => Ok(()),
        "unreal" => crate::backend::unreal::generate(p)
            .map(|_| ())
            .map_err(|e| Diagnostic::error("UE001", e, Span::point(1, 1))),
        _ => Err(Diagnostic::error(
            "TARGET001",
            format!("unknown target {target}"),
            Span::point(1, 1),
        )
        .with_hint("Choose native, wasm, html, static or unreal")),
    };
    result.map_err(|mut d| {
        d.file = Some(path.display().to_string());
        d.message = format!("[{target}] {}", d.message);
        vec![d]
    })
}

/// Verify both canonical views with the original module's direct dependencies.
pub fn roundtrip(p: &Program, file: &str) -> Result<(), Vec<Diagnostic>> {
    for (name, module) in p
        .modules
        .iter()
        .map(|(n, m)| (n.as_str(), m))
        .chain(std::iter::once((file, &p.entry)))
    {
        let deps: HashMap<_, _> = p
            .modules
            .iter()
            .filter(|(n, _)| {
                module
                    .imports
                    .iter()
                    .any(|i| i.path.len() == 1 && i.path[0] == *n)
            })
            .cloned()
            .collect();
        for view in [View::Human, View::Ai] {
            let emit = match view {
                View::Human => dyh::emit_dyh,
                View::Ai => dya::emit_dya,
            };
            let source = emit(module);
            let checked = match view {
                View::Human => dyh::parse_dyh(&source, Some(name))
                    .and_then(|ast| sema::lower_dyh_with_imports(&ast, Some(name), &deps)),
                View::Ai => dya::parse_dya(&source, Some(name))
                    .and_then(|ast| sema::check_dya_with_imports(&ast, Some(name), &deps)),
            };
            let reason = match checked {
                Err(errors) => format!(
                    "generated source failed to check ({})",
                    errors
                        .first()
                        .map(|d| d.message.as_str())
                        .unwrap_or("unknown error")
                ),
                Ok(ref ir) if ir != module => "typed program changed".into(),
                Ok(ref ir) if emit(ir) != source => "formatting did not stabilize".into(),
                Ok(_) => continue,
            };
            return Err(vec![Diagnostic::error(
                "VIEW001",
                format!("{name} {view:?} projection failed: {reason}"),
                crate::diag::Span::point(1, 1),
            )
            .with_file(Some(file))
            .with_hint(
                "Keep the original source and report this projection mismatch.",
            )]);
        }
    }
    Ok(())
}
