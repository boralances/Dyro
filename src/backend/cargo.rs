use std::fs;
use std::path::Path;
use std::process::Command;

use crate::backend::rust::emit_rust_program;
use crate::loader::Program;

pub fn sanitize_crate_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().next().unwrap().is_ascii_digit() {
        out.insert_str(0, "dyro_");
    }
    out
}

pub fn generate_cargo_project(
    program: &Program,
    project_name: &str,
    dir: &Path,
) -> Result<(), String> {
    let crate_name = sanitize_crate_name(project_name);
    let src_dir = dir.join("src");
    fs::create_dir_all(&src_dir)
        .map_err(|e| format!("failed to create Cargo project directory: {}", e))?;

    let mut toml = String::new();
    toml.push_str("[package]\n");
    toml.push_str(&format!("name = \"{}\"\n", crate_name));
    toml.push_str("version = \"0.1.0\"\n");
    toml.push_str("edition = \"2021\"\n\n");
    toml.push_str("[dependencies]\n");
    if program.uses_game() {
        toml.push_str("macroquad = \"0.4\"\n");
    } else if program.uses_async_main() {
        toml.push_str("tokio = { version = \"1\", features = [\"rt-multi-thread\", \"macros\"] }\n");
    }
    for ec in program.all_extern_crates() {
        if ec.features.is_empty() {
            toml.push_str(&format!("{} = {:?}\n", ec.name, ec.version));
        } else {
            let feats: Vec<String> = ec.features.iter().map(|f| format!("{:?}", f)).collect();
            toml.push_str(&format!(
                "{} = {{ version = {:?}, features = [{}] }}\n",
                ec.name,
                ec.version,
                feats.join(", ")
            ));
        }
    }
    toml.push_str("\n[profile.release]\n");
    toml.push_str("opt-level = 3\n");
    toml.push_str("lto = \"thin\"\n");

    let cargo_toml_path = dir.join("Cargo.toml");
    let needs_toml_write = match fs::read_to_string(&cargo_toml_path) {
        Ok(existing) => existing != toml,
        Err(_) => true,
    };
    if needs_toml_write {
        fs::write(&cargo_toml_path, &toml)
            .map_err(|e| format!("failed to write Cargo.toml: {}", e))?;
    }

    let rs_code = emit_rust_program(program);
    fs::write(src_dir.join("main.rs"), &rs_code)
        .map_err(|e| format!("failed to write src/main.rs: {}", e))?;

    Ok(())
}

pub fn build_with_cargo(
    program: &Program,
    project_name: &str,
    out_bin: &Path,
) -> Result<(), String> {
    let crate_name = sanitize_crate_name(project_name);
    let cache_dir = std::env::temp_dir()
        .join("dyro_cargo_cache")
        .join(&crate_name);

    generate_cargo_project(program, &crate_name, &cache_dir)?;

    let mut cmd = Command::new("cargo");
    cmd.arg("build").arg("--release");
    if program.all_extern_crates().is_empty() && !program.uses_game() && !program.uses_async_main() {
        cmd.arg("--offline");
    }
    cmd.current_dir(&cache_dir);

    let output = cmd
        .output()
        .map_err(|e| format!("failed to invoke cargo: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cargo build failed:\n{}", stderr));
    }

    let ext = if cfg!(windows) { ".exe" } else { "" };
    let built_bin = cache_dir
        .join("target")
        .join("release")
        .join(format!("{}{}", crate_name, ext));

    if let Some(parent) = out_bin.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create output directory: {}", e))?;
        }
    }

    fs::copy(&built_bin, out_bin).map_err(|e| {
        format!(
            "failed to copy built binary `{}` to `{}`: {}",
            built_bin.display(),
            out_bin.display(),
            e
        )
    })?;

    Ok(())
}
