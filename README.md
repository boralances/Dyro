![Dyro — Two views. One typed program.](docs/assets/dyro.png)

**[Get started](docs/getting-started.md)** · [Manual](docs/README.md) · [AI reference](DYRO_SPEC.md) · [Editors & MCP](docs/tooling.md) · [Wiki](wiki/Home.md) · [Contribute](CONTRIBUTING.md)

**Dyro** is an experimental programming language for developers and coding agents. Write concise, indentation-based code in **Human View** (`.dyh`) or specify types, ownership and effects in **AI View** (`.dya`). Both compile through the same typed representation to Rust for native and WebAssembly builds.

## Tide / Interactive light study

[![Tide showing a glowing planet above its reflection, with controls for water, bloom and particles](docs/assets/tide.png)](examples/projects/tide/README.md)

Switch between three lighting presets, orbit the planet and freeze 4,096 fireflies. Tide builds into one offline HTML file. Its shader functions, simulation and controls are written in Dyro.

[Build the showcase](examples/projects/tide/README.md) | [Human source](examples/projects/tide/src/main.dyh) | [AI source](examples/projects/tide/views/main.dya) | [VS Code workflow](editors/vscode/README.md)

## See what the compiler infers

Try [Nova](docs/gpu.md) for Dyro shaders, GPU particles and audio scheduling. Explore [Orbit and the Unreal gameplay example](docs/media.md) to explore Three.js, Web Audio and native Blueprint functions.

Add `score += 2` in Human View. Dyro changes the binding from `let` to `mut` in AI View and the program prints `42` instead of `40`.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/views.png">
  <img src="docs/assets/views.gif" width="100%" alt="Dyro projects a score update into AI View. The score becomes a mutable integer and the output changes from 40 to 42.">
</picture>

<details>
<summary><strong>Copy the example in either view</strong></summary>

Save the human source as `score.dyh`.

```dyh
fn main():
    score = 40
    score += 2
    print(score)
```

Run `dyro convert score.dyh -o score.dya` to generate the explicit representation.

```dya
fn main() -> void !io {
  mut score: int = 40;
  score += 2;
  print(ref score);
}
```

The `!io` effect marks the function as performing I/O. The `ref` argument lets `print` borrow the score. Projection regenerates source from the typed tree, so comments and whitespace can change. Keep one editable source per module.

</details>

## Verify both views

Use **Dyro: Verify Both Views** in VS Code or run **dyro check --roundtrip** from a project root. Dyro validates the declared build target and rechecks both generated representations of every imported module. It compares typed programs and verifies that formatting stabilizes without rewriting your files.

[CLI reference](docs/cli.md) | [MCP and editor setup](docs/tooling.md)

## Run your first program

From the repository root, build with stable Rust and a native linker. These PowerShell commands check the [sum of even numbers](examples/sum_even.dyh), convert it to AI View and run the result.

```powershell
cargo build --release
$dyro = ".\target\release\dyro.exe"
& $dyro check examples/sum_even.dyh --roundtrip
& $dyro convert examples/sum_even.dyh -o target/sum_even.dya
& $dyro run target/sum_even.dya
```

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/cli.png">
  <img src="docs/assets/cli.gif" width="100%" alt="Terminal walkthrough with dyro on PATH. The check succeeds, conversion produces sum_even.dya and the compiled program prints 12.">
</picture>

The even numbers are 2, 4 and 6, so the expected output is **12**. On Unix, use `./target/release/dyro`. For Windows packages and project templates, see the [installation guide](docs/getting-started.md).

## Choose your tools

| Tool | Start here |
| --- | --- |
| [Dyro Studio](docs/tooling.md#desktop-studio-for-windows) | Edit one view and follow the other live. Press Ctrl+Enter to run. |
| [VS Code](editors/vscode/README.md) | Install the VSIX and choose **Dyro: Open Live Dual View**. |
| [Coding agents](MCP_SETUP.md) | Start `dyro mcp`, read `dyro://spec` and check a program before running it. |
| [Command line](docs/cli.md) | Scaffold a project, inspect the typed IR or export a Cargo build. |

## Explore the examples

[Five standalone projects](examples/projects/README.md) include a stock journal, a postfix calculator, a temperature analyzer, a flashcard app and an arcade game. Each includes a project manifest and source in both views.

| Program | Concepts | Source |
| --- | --- | --- |
| Word frequencies | Files, error handling and borrowed map keys | [Human](stress-v08/logs.dyh) · [AI](stress-v08/logs.dya) |
| Data pipeline | Generics, enum payloads, closures and assertions | [Human](stress-v08/pipeline.dyh) · [AI](stress-v08/pipeline.dya) |
| Expense ledger | Reactive state, input validation and forms | [Human](stress-v08/ledger.dyh) · [AI](stress-v08/ledger.dya) |
| Catch | Frame timing, collision detection and scoring | [Human](stress-v08/catch.dyh) · [AI](stress-v08/catch.dya) |

See the [language reference](docs/language.md), [standard library](docs/library.md) and [web and game guide](docs/targets.md) for details.

## Compiler status

**0.8.0 · Experimental.** The test suite compares typed trees across projections, checks formatting stability and exercises native builds, WASM, Studio, LSP and MCP. The [project audit](stress-v08/PROJECT-AUDIT.md) documents known projection failures and how to reproduce them. Run `cargo test` before submitting changes. The [architecture guide](docs/architecture.md) maps each compiler stage to its tests.

A successful check does not guarantee a successful Rust build. Native programs run with your permissions. Only execute trusted code.

[Diagnostics](docs/diagnostics.md) · [Troubleshooting](wiki/Troubleshooting.md) · [Report a compiler bug](wiki/Reporting-bugs.md) · [Original stress report](stress-v08/REPORT.md)
