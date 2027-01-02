pub mod ast;
pub mod backend;
pub mod bench;
pub mod diag;
pub mod frontend;
pub mod ir;
pub mod loader;
pub mod lsp;
pub mod manifest;
pub mod media;
pub mod mcp;
pub mod sema;
pub mod studio;
pub mod validation;

use std::path::Path;

use crate::diag::Diagnostic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Human,
    Ai,
}

impl View {
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension().and_then(|e| e.to_str()) {
            Some("dyh") => Some(View::Human),
            Some("dya") => Some(View::Ai),
            _ => None,
        }
    }
}

pub fn compile_source_to_ir(
    src: &str,
    view: View,
    file: Option<&str>,
) -> Result<ir::Module, Vec<Diagnostic>> {
    match view {
        View::Human => {
            let ast = frontend::dyh::parse_dyh(src, file)?;
            sema::lower_dyh(&ast, file)
        }
        View::Ai => {
            let ast = frontend::dya::parse_dya(src, file)?;
            sema::check_dya(&ast, file)
        }
    }
}

pub fn convert_source(
    src: &str,
    from: View,
    file: Option<&str>,
) -> Result<String, Vec<Diagnostic>> {
    let ir = compile_source_to_ir(src, from, file)?;
    match from {
        View::Human => Ok(frontend::dya::emit_dya(&ir)),
        View::Ai => Ok(frontend::dyh::emit_dyh(&ir)),
    }
}
