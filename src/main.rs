use dyro::validation::validate_target;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::time::{SystemTime, UNIX_EPOCH};

use dyro::backend::{
    build_with_cargo, compile_to_native, emit_rust_program, emit_rust_test_harness, emit_wasm_rust,
    generate_cargo_project, generate_wasm_cargo_project,
};
use dyro::diag::{format_json_report, Diagnostic};
use dyro::frontend::{dya, dyh};
use dyro::loader::load_program_from_file;
use dyro::manifest::{CrateDep, Manifest};
use dyro::{convert_source, View};

fn usage() {
    eprintln!(
        "Dyro v{version} — Dual-Representation Programming Language\n\n\
         USAGE:\n\
           dyro new     <name> [--template cli|web|game|orbit|unreal] [--view dyh|dya]\n\
           dyro add     <crate[@ver]> [--version <ver>] [--features <f1,f2>]\n\
           dyro fmt     [<path>] [--check]\n\
           dyro test    [<path>] [--json]\n\
           dyro bench   [--json] (Run native performance benchmarks)\n\
           dyro lsp     (Language Server Protocol over stdio)\n\
           dyro mcp     (Model Context Protocol server over stdio)\n\
           dyro studio  [--port <port>] (Launch local dual-pane IDE)\n\
           dyro convert <input.dyh|.dya> [-o <output>]\n\
           dyro capabilities [--json] [--probe]\n\
           dyro check   [<input.dyh|.dya>] [--target native|wasm|html|static|unreal] [--roundtrip] [--json]\n\
           dyro build   [<input.dyh|.dya>] [--target native|wasm|html|static|unreal] [-o <output>] [--dev] [--emit-rs] [--emit-cargo <dir>]\n\
           dyro run     [<input.dyh|.dya>] [-- <args>...]\n\
           dyro ir      <input.dyh|.dya>", version=env!("CARGO_PKG_VERSION")
    );
}

fn detect_view(path: &Path) -> Result<View, String> {
    View::from_path(path).ok_or_else(|| {
        format!(
            "cannot detect Dyro view from extension of `{}` (expected `.dyh` or `.dya`)",
            path.display()
        )
    })
}

fn print_diags(diags: &[Diagnostic]) {
    for d in diags {
        eprintln!("{}", d.format_human());
    }
}

fn load_cwd_manifest() -> Result<(PathBuf, Manifest), String> {
    let cwd = env::current_dir().map_err(|e| format!("failed to get cwd: {}", e))?;
    let manifest_path = cwd.join("dyro.toml");
    if !manifest_path.is_file() {
        return Err("no `dyro.toml` found in the current directory (pass an explicit file path or run `dyro new <name>`)".to_string());
    }
    let m = Manifest::load(&manifest_path)?;
    Ok((cwd, m))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        process::exit(1);
    }

    match args[1].as_str() {
        "--version" | "version" | "-V" => {
            println!("dyro {} (browser ABI 2)", env!("CARGO_PKG_VERSION"))
        }
        "capabilities" => capabilities(&args[2..]),
        "new" => cmd_new(&args[2..]),
        "add" => cmd_add(&args[2..]),
        "fmt" => cmd_fmt(&args[2..]),
        "test" => cmd_test(&args[2..]),
        "bench" => {
            let json_mode = args[2..].iter().any(|a| a == "--json");
            if let Err(e) = dyro::bench::run_benchmarks(json_mode) {
                eprintln!("dyro bench error: {}", e);
                process::exit(1);
            }
        }
        "lsp" => {
            if let Err(e) = dyro::lsp::run_lsp_stdio() {
                eprintln!("dyro lsp error: {}", e);
                process::exit(1);
            }
        }
        "mcp" => {
            if let Err(e) = dyro::mcp::run_mcp_stdio() {
                eprintln!("dyro mcp error: {}", e);
                process::exit(1);
            }
        }
        "studio" => {
            let mut port: u16 = 3456;
            let rest = &args[2..];
            let mut i = 0;
            while i < rest.len() {
                if rest[i] == "--port" && i + 1 < rest.len() {
                    port = rest[i + 1].parse::<u16>().unwrap_or_else(|_| {
                        eprintln!("error: invalid port `{}`", rest[i + 1]);
                        process::exit(1);
                    });
                    i += 2;
                } else {
                    eprintln!("error: unknown option `{}`", rest[i]);
                    process::exit(1);
                }
            }
            if let Err(e) = dyro::studio::run_studio(port) {
                eprintln!("dyro studio error: {}", e);
                process::exit(1);
            }
        }
        "convert" => cmd_convert(&args[2..]),
        "check" => cmd_check(&args[2..]),
        "build" => cmd_build(&args[2..]),
        "serve" => cmd_run(&args[2..]),
        "run" => cmd_run(&args[2..]),
        "ir" => cmd_ir(&args[2..]),
        "-h" | "--help" | "help" => usage(),
        other => {
            eprintln!("unknown subcommand `{}`", other);
            usage();
            process::exit(1);
        }
    }
}

fn cmd_new(args: &[String]) {
    if args.is_empty() {
        eprintln!("error: missing project name for `dyro new`");
        process::exit(1);
    }
    let name = args[0].clone();
    let mut template = "cli".to_string();
    let mut view = "dyh".to_string();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--template" && i + 1 < args.len() {
            template = args[i + 1].clone();
            i += 2;
        } else if args[i] == "--view" && i + 1 < args.len() {
            view = args[i + 1].clone();
            i += 2;
        } else {
            eprintln!("error: unknown option `{}`", args[i]);
            process::exit(1);
        }
    }

    let ext = match view.as_str() {
        "dyh" => "dyh",
        "dya" => "dya",
        other => {
            eprintln!("error: unknown view `{}` (expected `dyh` or `dya`)", other);
            process::exit(1);
        }
    };

    let (target, dyh_src) = match template.as_str() {
        "cli" => (
            "native",
            "import std::env\n\nfn greet(who: str) -> str:\n    return who\n\nfn main():\n    args = std::env::args()\n    if args.len() > 1:\n        print(greet(args[1]))\n    else:\n        print(\"Hello from Dyro!\")\n",
        ),
        "orbit" => ("wasm", include_str!("../examples/projects/orbit/src/main.dyh")),
        "unreal" => ("unreal", include_str!("../examples/unreal/gameplay.dyh")),
        "web" => (
            "wasm",
            "state count = 0\n\nstyle:\n    body { font-family: system-ui, sans-serif; max-width: 480px; margin: 2rem auto; }\n    button { padding: 0.4rem 0.8rem; cursor: pointer; }\n\nfn inc():\n    count += 1\n\nview app():\n    div(class=\"app\"):\n        h1:\n            text(\"Dyro Web App\")\n        button(on_click=inc):\n            text(\"+\")\n        span:\n            text(count)\n",
        ),
        "game" => (
            "native",
            "import game\n\nasync fn main():\n    x = 200.0\n    running = true\n    while running:\n        dt = game::delta_time()\n        if game::key_down(\"right\"):\n            x += 200.0 * dt\n        if game::key_down(\"escape\"):\n            running = false\n        game::clear(0.1, 0.12, 0.18)\n        game::draw_rect(x, 200.0, 40.0, 40.0, 0.2, 0.8, 1.0)\n        await game::next_frame()\n",
        ),
        other => {
            eprintln!(
                "error: unknown template `{}` (expected cli, web, game, orbit or unreal)",
                other
            );
            process::exit(1);
        }
    };

    let main_src = if ext == "dya" {
        match convert_source(dyh_src, View::Human, Some("main.dyh")) {
            Ok(s) => s,
            Err(diags) => {
                print_diags(&diags);
                process::exit(1);
            }
        }
    } else {
        dyh_src.to_string()
    };

    let root = PathBuf::from(&name);
    let src_dir = root.join("src");
    if let Err(e) = fs::create_dir_all(&src_dir) {
        eprintln!("error: failed to create `{}`: {}", src_dir.display(), e);
        process::exit(1);
    }

    let entry = format!("src/main.{}", ext);
    let manifest = Manifest::new(&name, &entry, target);
    if let Err(e) = fs::write(root.join("dyro.toml"), manifest.to_toml()) {
        eprintln!("error: failed to write dyro.toml: {}", e);
        process::exit(1);
    }
    if let Err(e) = fs::write(root.join(&entry), main_src) {
        eprintln!("error: failed to write {}: {}", entry, e);
        process::exit(1);
    }
    let _ = fs::write(root.join(".gitignore"), "/target\n/dist\n*.exe\n");

    println!("Created Dyro {} project `{}` ({})", template, name, entry);
}

fn cmd_add(args: &[String]) {
    if args.is_empty() {
        eprintln!("error: missing crate name for `dyro add`");
        process::exit(1);
    }
    let raw_spec = &args[0];
    let (mut crate_name, mut version) = if let Some(at) = raw_spec.find('@') {
        (raw_spec[..at].to_string(), raw_spec[at + 1..].to_string())
    } else {
        (raw_spec.clone(), "*".to_string())
    };
    let mut features: Vec<String> = Vec::new();
    if raw_spec == "sqlite" {
        crate_name = "rusqlite".to_string();
        version = "0.32".to_string();
        features = vec!["bundled".to_string()];
    } else if raw_spec == "postgres" {
        crate_name = "sqlx".to_string();
        version = "0.8".to_string();
        features = vec!["runtime-tokio".to_string(), "postgres".to_string()];
    }
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--version" && i + 1 < args.len() {
            version = args[i + 1].clone();
            i += 2;
        } else if args[i] == "--features" && i + 1 < args.len() {
            features = args[i + 1]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            i += 2;
        } else {
            eprintln!("error: unknown option `{}`", args[i]);
            process::exit(1);
        }
    }

    let (cwd, mut manifest) = match load_cwd_manifest() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {}", e);
            process::exit(1);
        }
    };

    manifest.add_dependency(CrateDep {
        name: crate_name.clone(),
        version: version.clone(),
        features,
    });
    if let Err(e) = fs::write(cwd.join("dyro.toml"), manifest.to_toml()) {
        eprintln!("error: failed to write dyro.toml: {}", e);
        process::exit(1);
    }
    println!("Added `{}` ({}) to dyro.toml", crate_name, version);
}

fn collect_dyro_files(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if View::from_path(path).is_some() {
            out.push(path.to_path_buf());
        }
    } else if path.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            let mut paths: Vec<PathBuf> =
                entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
            paths.sort();
            for p in paths {
                if p.is_symlink() {
                    continue;
                }
                collect_dyro_files(&p, out);
            }
        }
    }
}

fn cmd_fmt(args: &[String]) {
    let mut target_path: Option<PathBuf> = None;
    let mut check_only = false;
    for arg in args {
        if arg == "--check" {
            check_only = true;
        } else if target_path.is_none() {
            target_path = Some(PathBuf::from(arg));
        } else {
            eprintln!("error: unexpected argument `{}`", arg);
            process::exit(1);
        }
    }

    let mut files = Vec::new();
    if let Some(p) = target_path {
        collect_dyro_files(&p, &mut files);
        if files.is_empty() {
            eprintln!(
                "error[CLI002]: no readable Dyro source files at {}",
                p.display()
            );
            process::exit(1);
        }
    } else {
        match load_cwd_manifest() {
            Ok((cwd, _)) => {
                collect_dyro_files(&cwd.join("src"), &mut files);
                collect_dyro_files(&cwd.join("tests"), &mut files);
            }
            Err(e) => {
                eprintln!("error: {}", e);
                process::exit(1);
            }
        }
    }

    // Finish checking the entire set before the first write.
    let mut pending = Vec::new();
    let mut dirty = false;
    for file in files {
        let view = match detect_view(&file) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let original = match fs::read_to_string(&file) {
            Ok(s) => s.replace("\r\n", "\n"),
            Err(e) => {
                eprintln!("error: failed to read `{}`: {}", file.display(), e);
                process::exit(1);
            }
        };
        let program = match load_program_from_file(&file) {
            Ok(p) => p,
            Err(diags) => {
                print_diags(&diags);
                process::exit(1);
            }
        };
        let formatted = match view {
            View::Human => dyh::emit_dyh(&program.entry),
            View::Ai => dya::emit_dya(&program.entry),
        };
        if original != formatted {
            dirty = true;
            if check_only {
                eprintln!("unformatted: {}", file.display());
            } else {
                pending.push((file, formatted));
            }
        }
    }
    for (file, formatted) in pending {
        if let Err(error) = fs::write(&file, formatted) {
            eprintln!("error: failed to write {}: {error}", file.display());
            process::exit(1);
        }
    }

    if check_only && dirty {
        process::exit(1);
    }
}

fn json_escape_str(s: &str) -> String {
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

fn cmd_test(args: &[String]) {
    let mut target_path: Option<PathBuf> = None;
    let mut json_mode = false;
    for arg in args {
        if arg == "--json" {
            json_mode = true;
        } else if target_path.is_none() {
            target_path = Some(PathBuf::from(arg));
        } else {
            eprintln!("error: unexpected argument `{}`", arg);
            process::exit(1);
        }
    }

    let mut files = Vec::new();
    if let Some(p) = target_path {
        collect_dyro_files(&p, &mut files);
        if files.is_empty() {
            let error = Diagnostic::error(
                "CLI002",
                format!("no readable Dyro source files at {}", p.display()),
                dyro::diag::Span::point(1, 1),
            );
            if json_mode {
                println!("{}", format_json_report(false, &[error]));
            } else {
                print_diags(&[error]);
            }
            process::exit(1);
        }
    } else {
        match load_cwd_manifest() {
            Ok((cwd, _)) => {
                collect_dyro_files(&cwd.join("tests"), &mut files);
                collect_dyro_files(&cwd.join("src"), &mut files);
            }
            Err(e) => {
                eprintln!("error: {}", e);
                process::exit(1);
            }
        }
    }

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut records: Vec<(String, String, bool, Option<String>)> = Vec::new();

    for file in files {
        let program = match load_program_from_file(&file) {
            Ok(p) => p,
            Err(diags) => {
                if json_mode {
                    println!("{}", format_json_report(false, &diags));
                } else {
                    print_diags(&diags);
                }
                process::exit(1);
            }
        };
        let test_fns: Vec<String> = program
            .entry
            .functions
            .iter()
            .filter(|f| f.name.starts_with("test_") && f.params.is_empty())
            .map(|f| f.name.clone())
            .collect();
        if test_fns.is_empty() {
            continue;
        }

        let harness_rs = emit_rust_test_harness(&program, &test_fns);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let ext = if cfg!(windows) { ".exe" } else { "" };
        let temp_bin = std::env::temp_dir().join(format!(
            "dyro_test_runner_{}_{}{}",
            process::id(),
            nanos,
            ext
        ));

        if let Err(e) = compile_to_native(&harness_rs, &temp_bin) {
            eprintln!("error compiling tests in `{}`: {}", file.display(), e);
            process::exit(1);
        }

        let output = Command::new(&temp_bin).output();
        let _ = fs::remove_file(&temp_bin);

        let output = match output {
            Ok(o) => o,
            Err(e) => {
                eprintln!("error running test binary: {}", e);
                process::exit(1);
            }
        };

        let stdout = String::from_utf8_lossy(&output.stdout);
        let file_str = file.to_string_lossy().to_string();
        for line in stdout.lines() {
            if let Some(name) = line.strip_prefix("__DYRO_PASS__:") {
                passed += 1;
                records.push((name.to_string(), file_str.clone(), true, None));
                if !json_mode {
                    println!("test {} ... ok", name);
                }
            } else if let Some(rest) = line.strip_prefix("__DYRO_FAIL__:") {
                failed += 1;
                let (name, err) = match rest.find(':') {
                    Some(idx) => (&rest[..idx], &rest[idx + 1..]),
                    None => (rest, "assertion failed"),
                };
                records.push((
                    name.to_string(),
                    file_str.clone(),
                    false,
                    Some(err.to_string()),
                ));
                if !json_mode {
                    println!("test {} ... FAILED ({})", name, err);
                }
            }
        }
    }

    if json_mode {
        let mut out = format!(
            "{{\"ok\":{},\"passed\":{},\"failed\":{},\"tests\":[",
            if failed == 0 { "true" } else { "false" },
            passed,
            failed
        );
        for (i, (name, file, ok, err)) in records.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"name\":{},\"file\":{},\"status\":{},\"error\":",
                json_escape_str(name),
                json_escape_str(file),
                if *ok { "\"ok\"" } else { "\"failed\"" }
            ));
            match err {
                Some(e) => out.push_str(&json_escape_str(e)),
                None => out.push_str("null"),
            }
            out.push('}');
        }
        out.push_str("]}");
        println!("{}", out);
    } else {
        println!(
            "\ntest result: {}. {} passed; {} failed",
            if failed == 0 { "ok" } else { "FAILED" },
            passed,
            failed
        );
    }

    if failed > 0 {
        process::exit(1);
    }
}

fn cmd_convert(args: &[String]) {
    if args.is_empty() {
        eprintln!("error: missing input file for `dyro convert`");
        process::exit(1);
    }
    let input = PathBuf::from(&args[0]);
    let mut output: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "-o" && i + 1 < args.len() {
            output = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            eprintln!("error: unknown option `{}`", args[i]);
            process::exit(1);
        }
    }

    let view = match detect_view(&input) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {}", e);
            process::exit(1);
        }
    };

    match load_program_from_file(&input) {
        Ok(program) => {
            let converted = match view {
                View::Human => dya::emit_dya(&program.entry),
                View::Ai => dyh::emit_dyh(&program.entry),
            };
            if let Some(out_path) = output {
                if let Err(e) = fs::write(&out_path, &converted) {
                    eprintln!("error: failed to write `{}`: {}", out_path.display(), e);
                    process::exit(1);
                }
            } else {
                print!("{}", converted);
            }
        }
        Err(diags) => {
            print_diags(&diags);
            process::exit(1);
        }
    }
}

fn capabilities(args: &[String]) {
    let mut probe = "null";
    if args.iter().any(|a| a == "--probe") {
        let dir = env::temp_dir().join(format!(
            "dyro-probe-{}-{}",
            process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).expect("create HTML probe directory");
        let src = dir.join("probe.dyh");
        let output = dir.join("probe.html");
        fs::write(&src, "view app():\n    text(\"ready\")\n").unwrap();
        let p = load_program_from_file(&src).unwrap();
        let test = dyro::backend::html::build(&p, "probe", &output);
        if let Err(e) = &test {
            eprintln!("{e}");
        }
        probe = if test.is_ok()
            && fs::read_to_string(&output).is_ok_and(|s| s.contains("module_or_path:bytes"))
        {
            "true"
        } else {
            "false"
        };
        let _ = fs::remove_dir_all(dir);
    }
    println!(
        "{}",
        dyro::media::capabilities(probe == "true", probe != "null")
    );
    if probe == "false" {
        process::exit(1)
    }
}

fn cmd_check(args: &[String]) {
    use dyro::diag::Span;
    let json = args.iter().any(|a| a == "--json");
    let invalid = |msg: String| {
        vec![Diagnostic::error("CLI001", msg, Span::point(1, 1))
            .with_hint("dyro check [file] [--target TARGET] [--roundtrip] [--json]")]
    };
    let check = || -> Result<PathBuf, Vec<Diagnostic>> {
        let mut input = None;
        let mut target = None;
        let mut verify = false;
        let mut it = args.iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--json" => (),
                "--roundtrip" => verify = true,
                "--target" if target.is_none() => {
                    target = Some(
                        it.next()
                            .filter(|t| !t.starts_with('-'))
                            .ok_or_else(|| invalid("missing --target value".into()))?
                            .clone(),
                    )
                }
                _ if input.is_none() && !arg.starts_with('-') => input = Some(PathBuf::from(arg)),
                _ => return Err(invalid(format!("unexpected argument {arg}"))),
            }
        }
        let path = match input {
            Some(path) => path,
            None => {
                let (root, m) = load_cwd_manifest().map_err(|msg| {
                    vec![Diagnostic::error("PROJECT001", msg, Span::point(1, 1))
                        .with_file(Some("dyro.toml"))]
                })?;
                target.get_or_insert(m.package.target);
                root.join(m.package.entry)
            }
        };
        let program = load_program_from_file(&path)?;
        if let Some(t) = target {
            validate_target(&program, &t, &path)?;
        }
        if verify {
            dyro::validation::roundtrip(&program, &path.to_string_lossy())?;
        }
        Ok(path)
    };
    match check() {
        Ok(_) if json => println!("{}", format_json_report(true, &[])),
        Ok(path) => println!("ok: {}", path.display()),
        Err(diags) => {
            if json {
                println!("{}", format_json_report(false, &diags));
            } else {
                print_diags(&diags);
            }
            process::exit(1);
        }
    }
}

fn cmd_build(args: &[String]) {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut emit_rs = false;
    let mut dev_mode = false;
    let mut emit_cargo: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-o" && i + 1 < args.len() {
            output = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--target" && i + 1 < args.len() {
            target = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--emit-rs" {
            emit_rs = true;
            i += 1;
        } else if args[i] == "--dev" {
            dev_mode = true;
            i += 1;
        } else if args[i] == "--emit-cargo" && i + 1 < args.len() {
            emit_cargo = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if input.is_none() && !args[i].starts_with('-') {
            input = Some(PathBuf::from(&args[i]));
            i += 1;
        } else {
            eprintln!("error: unknown option `{}`", args[i]);
            process::exit(1);
        }
    }

    let (input_path, project_name, default_target, is_project_mode) = match input {
        Some(p) => {
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("dyro_out")
                .to_string();
            (p, stem, "native".to_string(), false)
        }
        None => match load_cwd_manifest() {
            Ok((cwd, m)) => (
                cwd.join(&m.package.entry),
                m.package.name.clone(),
                m.package.target.clone(),
                true,
            ),
            Err(e) => {
                eprintln!("error: {}", e);
                process::exit(1);
            }
        },
    };

    let target = target.unwrap_or(default_target);

    let program = match load_program_from_file(&input_path) {
        Ok(p) => p,
        Err(diags) => {
            print_diags(&diags);
            process::exit(1);
        }
    };

    if let Err(errors) = validate_target(&program, &target, &input_path) {
        print_diags(&errors);
        process::exit(1);
    }
    if target == "unreal" {
        if emit_rs || emit_cargo.is_some() {
            eprintln!("error: the Unreal target generates a plugin directory, not an intermediate project");
            process::exit(1);
        }
        let dir = output.unwrap_or_else(|| PathBuf::from("DyroBridge"));
        if let Err(e) = dyro::backend::unreal::build_with_options(&program, &dir, dev_mode) {
            eprintln!("error: {}", e);
            process::exit(1);
        }
        println!("Generated Win64 Unreal plugin in {}", dir.display());
        return;
    }
    if target == "static" {
        let path = output.unwrap_or_else(|| PathBuf::from("index.html"));
        let web = std::env::current_dir()
            .ok()
            .and_then(|d| Manifest::find_nearest(&d))
            .and_then(|p| Manifest::load(&p).ok())
            .map(|m| m.web)
            .unwrap_or_default();
        let page = dyro::backend::ssr::build_static_html(&program, &project_name, &web);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = fs::write(&path, page) {
            eprintln!("error: failed to write `{}`: {}", path.display(), e);
            process::exit(1);
        }
        println!("Exported zero-WASM static HTML to {}", path.display());
        return;
    }
    if target == "wasm" || target == "html" {
        if let Some(cargo_dir) = emit_cargo {
            if let Err(e) = generate_wasm_cargo_project(&program, &project_name, &cargo_dir) {
                eprintln!("error: {}", e);
                process::exit(1);
            }
            return;
        }
        if emit_rs {
            let rs_code = emit_wasm_rust(&program);
            if let Some(out_path) = output {
                if let Err(e) = fs::write(&out_path, &rs_code) {
                    eprintln!("error: failed to write `{}`: {}", out_path.display(), e);
                    process::exit(1);
                }
            } else {
                print!("{}", rs_code);
            }
            return;
        }
        if target == "html" {
            let path = output.unwrap_or_else(|| PathBuf::from("index.html"));
            if let Err(e) =
                dyro::backend::html::build_with_options(&program, &project_name, &path, dev_mode)
            {
                eprintln!("error: {}", e);
                process::exit(1);
            }
            println!("Exported standalone HTML to {}", path.display());
            return;
        }
        let dist_dir = output.unwrap_or_else(|| PathBuf::from("dist"));
        if let Err(e) = dyro::backend::wasm::build_wasm_with_options(
            &program,
            &project_name,
            &dist_dir,
            dev_mode,
        ) {
            eprintln!("error: {}", e);
            process::exit(1);
        }
        return;
    }

    if let Some(cargo_dir) = emit_cargo {
        if let Err(e) = generate_cargo_project(&program, &project_name, &cargo_dir) {
            eprintln!("error: {}", e);
            process::exit(1);
        }
        return;
    }

    if emit_rs {
        let rs_code = emit_rust_program(&program);
        if let Some(out_path) = output {
            if let Err(e) = fs::write(&out_path, &rs_code) {
                eprintln!("error: failed to write `{}`: {}", out_path.display(), e);
                process::exit(1);
            }
        } else {
            print!("{}", rs_code);
        }
        return;
    }

    let out_bin = output.unwrap_or_else(|| {
        let ext = if cfg!(windows) { ".exe" } else { "" };
        if is_project_mode {
            PathBuf::from("target").join(format!("{}{}", project_name, ext))
        } else {
            PathBuf::from(format!("{}{}", project_name, ext))
        }
    });

    if let Err(e) = build_with_cargo(&program, &project_name, &out_bin) {
        eprintln!("error: {}", e);
        process::exit(1);
    }
}

fn cmd_run(args: &[String]) {
    let (input, project_name, forwarded_args): (PathBuf, String, &[String]) =
        if args.is_empty() || args[0] == "--" {
            let forwarded = if !args.is_empty() && args[0] == "--" {
                &args[1..]
            } else {
                &[]
            };
            match load_cwd_manifest() {
                Ok((cwd, m)) => (cwd.join(&m.package.entry), m.package.name, forwarded),
                Err(e) => {
                    eprintln!("error: {}", e);
                    process::exit(1);
                }
            }
        } else {
            let p = PathBuf::from(&args[0]);
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("dyro_run")
                .to_string();
            let forwarded = if args.len() > 1 && args[1] == "--" {
                &args[2..]
            } else if args.len() > 1 {
                &args[1..]
            } else {
                &[]
            };
            (p, stem, forwarded)
        };

    let program = match load_program_from_file(&input) {
        Ok(p) => p,
        Err(diags) => {
            print_diags(&diags);
            process::exit(1);
        }
    };

    if let Err(errors) = validate_target(&program, "native", &input) {
        print_diags(&errors);
        process::exit(1);
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let temp_bin =
        std::env::temp_dir().join(format!("dyro_run_{}_{}{}", process::id(), nanos, ext));

    if let Err(e) = build_with_cargo(&program, &project_name, &temp_bin) {
        eprintln!("error: {}", e);
        process::exit(1);
    }

    let status = Command::new(&temp_bin).args(forwarded_args).status();
    let _ = fs::remove_file(&temp_bin);

    match status {
        Ok(s) => {
            if !s.success() {
                process::exit(s.code().unwrap_or(1));
            }
        }
        Err(e) => {
            eprintln!("error: failed to execute compiled binary: {}", e);
            process::exit(1);
        }
    }
}

fn cmd_ir(args: &[String]) {
    if args.is_empty() {
        eprintln!("error: missing input file for `dyro ir`");
        process::exit(1);
    }
    let input = PathBuf::from(&args[0]);
    match load_program_from_file(&input) {
        Ok(program) => println!("{:#?}", program.entry),
        Err(diags) => {
            print_diags(&diags);
            process::exit(1);
        }
    }
}
