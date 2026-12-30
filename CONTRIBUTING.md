# Contributing to Dyro

Read [AGENTS.md](AGENTS.md) and the [architecture guide](docs/architecture.md) before changing the language. Keep both views, surface AST, typed IR, analysis and backend consistent. Add a minimal reproducer and record the intended result.

- Run `cargo test` with Rust, the WASM target and wasm-bindgen available.
- Use `cargo test --test quality` for projection boundaries and incomplete input.
- Use `cargo test --test manual` after editing examples in the guide.
- Compile the extension with `npm.cmd run compile --prefix editors/vscode` after installing dependencies.
- Follow the [Windows build checklist](wiki/Windows-release.md) for binaries.

Keep generated binaries, dependency directories and local profiles out of commits. Include documentation for changes to syntax, diagnostics and tools. Specify tests run and any unverified platforms in the pull request.
