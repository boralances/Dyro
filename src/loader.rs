use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::diag::{Diagnostic, Span};
use crate::manifest::Manifest;
use crate::{frontend, ir, sema, View};

#[derive(Debug, Clone)]
pub struct Program {
    pub entry: ir::Module,
    pub modules: Vec<(String, ir::Module)>,
    pub extra_crates: Vec<ir::ExternCrateDecl>,
}

impl Program {
    pub fn all_extern_crates(&self) -> Vec<ir::ExternCrateDecl> {
        let mut seen = HashMap::new();
        let mut out = Vec::new();
        for ec in &self.extra_crates {
            if !seen.contains_key(&ec.name) {
                seen.insert(ec.name.clone(), ());
                out.push(ec.clone());
            }
        }
        for (_, m) in &self.modules {
            for ec in &m.extern_crates {
                if !seen.contains_key(&ec.name) {
                    seen.insert(ec.name.clone(), ());
                    out.push(ec.clone());
                }
            }
        }
        for ec in &self.entry.extern_crates {
            if !seen.contains_key(&ec.name) {
                seen.insert(ec.name.clone(), ());
                out.push(ec.clone());
            }
        }
        out
    }

    pub fn uses_game(&self) -> bool {
        let check = |m: &ir::Module| {
            m.imports
                .iter()
                .any(|imp| imp.path.len() == 1 && imp.path[0] == "game")
        };
        check(&self.entry) || self.modules.iter().any(|(_, m)| check(m))
    }

    pub fn uses_async_main(&self) -> bool {
        self.entry
            .functions
            .iter()
            .any(|f| f.name == "main" && f.is_async)
    }
}

pub fn load_program_from_file(entry_path: &Path) -> Result<Program, Vec<Diagnostic>> {
    let manifest_info = Manifest::find_nearest(entry_path).and_then(|mp| {
        let root = mp.parent().map(|p| p.to_path_buf())?;
        Manifest::load(&mp).ok().map(|m| (root, m))
    });
    match manifest_info {
        Some((root, manifest)) => load_program_with_manifest(entry_path, Some((&root, &manifest))),
        None => load_program_with_manifest(entry_path, None),
    }
}

pub fn load_program_with_manifest(
    entry_path: &Path,
    manifest: Option<(&Path, &Manifest)>,
) -> Result<Program, Vec<Diagnostic>> {
    let src_root = manifest.map(|(root, _)| root.join("src"));
    let extra_crates = manifest
        .map(|(_, m)| m.to_extern_crates())
        .unwrap_or_default();
    let mut loader = Loader {
        loaded: HashMap::new(),
        order: Vec::new(),
        visiting: Vec::new(),
        src_root,
    };
    let entry_mod = loader.load_module(entry_path, true)?;
    let mut modules = Vec::new();
    for name in loader.order {
        if let Some(m) = loader.loaded.remove(&name) {
            modules.push((name, m));
        }
    }
    Ok(Program {
        entry: entry_mod,
        modules,
        extra_crates,
    })
}

struct Loader {
    loaded: HashMap<String, ir::Module>,
    order: Vec<String>,
    visiting: Vec<PathBuf>,
    src_root: Option<PathBuf>,
}

impl Loader {
    fn load_module(&mut self, path: &Path, is_entry: bool) -> Result<ir::Module, Vec<Diagnostic>> {
        let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if self.visiting.contains(&canon) {
            return Err(vec![Diagnostic::error(
                "E0110",
                format!("circular module import detected involving `{}`", path.display()),
                Span::point(1, 1),
            )
            .with_file(Some(&path.to_string_lossy()))]);
        }

        let view = View::from_path(path).ok_or_else(|| {
            vec![Diagnostic::error(
                "E0111",
                format!(
                    "cannot detect Dyro view from extension of `{}` (expected `.dyh` or `.dya`)",
                    path.display()
                ),
                Span::point(1, 1),
            )]
        })?;

        let src = fs::read_to_string(path).map_err(|e| {
            vec![Diagnostic::error(
                "E0111",
                format!("failed to read `{}`: {}", path.display(), e),
                Span::point(1, 1),
            )]
        })?;

        let file_str = path.to_string_lossy().to_string();
        let ast_mod = match view {
            View::Human => frontend::dyh::parse_dyh(&src, Some(&file_str))?,
            View::Ai => frontend::dya::parse_dya(&src, Some(&file_str))?,
        };

        self.visiting.push(canon.clone());
        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        let mut deps: HashMap<String, ir::Module> = HashMap::new();

        for imp in &ast_mod.imports {
            if (imp.path.len() == 2 && imp.path[0] == "std")
                || (imp.path.len() == 1 && imp.path[0] == "game")
            {
                continue;
            }
            if imp.path.len() != 1 {
                self.visiting.pop();
                return Err(vec![Diagnostic::error(
                    "E0111",
                    format!("unsupported module path `{}`", imp.path.join("::")),
                    imp.span,
                )
                .with_file(Some(&file_str))]);
            }
            let mod_name = &imp.path[0];
            if let Some(existing) = self.loaded.get(mod_name) {
                deps.insert(mod_name.clone(), existing.clone());
                continue;
            }
            let dyh_path = base_dir.join(format!("{}.dyh", mod_name));
            let dya_path = base_dir.join(format!("{}.dya", mod_name));
            let src_dyh = self.src_root.as_ref().map(|r| r.join(format!("{}.dyh", mod_name)));
            let src_dya = self.src_root.as_ref().map(|r| r.join(format!("{}.dya", mod_name)));
            let target = if dyh_path.exists() {
                dyh_path
            } else if dya_path.exists() {
                dya_path
            } else if let Some(p) = src_dyh.filter(|p| p.exists()) {
                p
            } else if let Some(p) = src_dya.filter(|p| p.exists()) {
                p
            } else {
                self.visiting.pop();
                return Err(vec![Diagnostic::error(
                    "E0111",
                    format!(
                        "module `{}` not found (looked for `{}` and `{}`)",
                        mod_name,
                        dyh_path.display(),
                        dya_path.display()
                    ),
                    imp.span,
                )
                .with_file(Some(&file_str))]);
            };

            let dep_ir = self.load_module(&target, false)?;
            deps.insert(mod_name.clone(), dep_ir.clone());
            if !self.loaded.contains_key(mod_name) {
                self.loaded.insert(mod_name.clone(), dep_ir);
                self.order.push(mod_name.clone());
            }
        }

        let ir_mod = match view {
            View::Human => sema::lower_dyh_with_imports(&ast_mod, Some(&file_str), &deps),
            View::Ai => sema::check_dya_with_imports(&ast_mod, Some(&file_str), &deps),
        };
        self.visiting.pop();

        let ir_mod = ir_mod?;
        if !is_entry {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if !self.loaded.contains_key(stem) {
                    self.loaded.insert(stem.to_string(), ir_mod.clone());
                    self.order.push(stem.to_string());
                }
            }
        }
        Ok(ir_mod)
    }
}
