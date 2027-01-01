# CLI and project reference

Use `dyro new demo --template orbit` for a WebAssembly app or `dyro new logic --template unreal` for a Win64 Blueprint plugin. See [build and installation instructions](media.md) for both targets.

Use `dyro --help` for the command list. File commands use the extension to select the view. Commands with an optional source can use a project entry when the manifest is available.

## Project layout

```text
welcome/
  dyro.toml
  src/
    main.dyh
    math.dyh
```

```toml
[package]
name = "welcome"
version = "0.1.0"
entry = "src/main.dyh"
target = "native"

[dependencies]
```

Use the generated manifest as the starting point. Project lookup walks up parent directories. Keep paths relative to the package. Native and web templates choose different default targets.

| Command | Behavior |
| --- | --- |
| `dyro new NAME --template cli --view dyh` | Scaffold a project. Templates are cli, web and game. Views are dyh and dya |
| `dyro add serde@1 --features derive` | Record a Cargo dependency. A version can also be supplied via --version |
| `dyro check FILE --json` | Check syntax and semantics with machine-readable diagnostics |
| `dyro fmt PATH --check` | Check formatting. Omit --check to rewrite source |
| `dyro convert INPUT -o OUTPUT` | Project to the opposite view. Use a fresh output path |
| `dyro ir FILE` | Inspect the canonical typed module |
| `dyro run FILE -- ARG` | Build and execute, forwarding arguments after -- |
| `dyro build FILE --target native -o APP` | Produce a native executable |
| `dyro build FILE --target wasm -o DIST` | Produce browser assets in a directory |
| `dyro build FILE --emit-rs` | Inspect generated Rust |
| `dyro build FILE --emit-cargo DIR` | Generate a Cargo project for inspection |
| `dyro test PATH --json` | Discover parameterless functions named test_* and run them |
| `dyro bench --json` | Run compiler-provided native benchmarks |
| `dyro studio --port 3456` | Start the browser editor on loopback |
| `dyro mcp`, `dyro lsp` | Start a stdio server for a client |

## Testing a Dyro project

Create a file named `arithmetic.dyh` with the following contents.

```dyh
fn twice(n: int) -> int:
    return n * 2

fn test_double():
    assert_eq(twice(21), 42)
```

Use `dyro test arithmetic.dyh --json`. A test failure should be investigated before accepting generated code. For compiler development run `cargo test` from this repository.

## Build selection

A standalone native source can compile directly with rustc. A project with Cargo dependencies, multiple modules or a game can require Cargo and cached or downloadable crates. For a failed build, check the source first, then inspect generated Rust and the build tool's stderr. Keep generated artifacts out of version control.

## HTML export

Run dyro build app.dyh --target html -o app.html to create a [standalone browser app](targets.md#standalone-html). Both source views work.
