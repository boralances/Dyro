# Five Dyro projects

Each directory has a dyro.toml manifest, editable Human View in src/main.dyh and the matching AI View in views/main.dya. Keep the AI copy outside src so the project has just one entry point. After a change, regenerate the copy with `dyro convert src/main.dyh -o views/main.dya` from that project's directory.

Run the following commands from the repository root in PowerShell. Set `$dyro = (Resolve-Path .\release\dyro.exe).Path` first. For source builds use `cargo build --release --target-dir target/stress` and set the path to target/stress/release/dyro.exe.

## Stock journal

[Human](stock/src/main.dyh) · [AI](stock/views/main.dya)

```powershell
& $dyro run examples/projects/stock/src/main.dyh -- "Tape 5, tape -2, ink -1, pen 8"
```

A comma separates changes. Each change contains a single-word item name and a signed quantity separated by spaces. Names are normalized to lowercase. The program prints tape 3 and pen 8 in first-accepted order, then reports one rejection. A change cannot take stock below zero or above the maximum signed 64-bit integer. This is an in-memory journal.

## Postfix calculator

[Human](stack/src/main.dyh) · [AI](stack/views/main.dya)

```powershell
& $dyro run examples/projects/stack/src/main.dyh -- "8 3 - 6 * 2 +"
& $dyro test examples/projects/stack/src/main.dyh --json
```

The example computes (8 − 3) × 6 + 2 and prints 32. Use space-separated integer operands followed by +, -, * or /. Integer division truncates toward zero. Inputs and operands used in any operation must be within ±1,000,000,000. The final product can exceed that range. This bound avoids signed overflow during arithmetic.

## Temperature summary

[Human](weather/src/main.dyh) · [AI](weather/views/main.dya)

```powershell
& $dyro run examples/projects/weather/src/main.dyh -- "-2, 0, 7, 8, sensor-error"
```

The lower median is 0. Two readings are at or below freezing. One is rejected. Accepted values are integer Celsius readings from −90 to 60 inclusive. Insertion sort makes this a small-batch example. With even-length input the lower middle reading is returned without interpolation.

## Quick Recall

[Human](cards/src/main.dyh) · [AI](cards/views/main.dya)

```powershell
Set-Location examples/projects/cards
& $dyro build -o dist
python -m http.server 8080 --bind 127.0.0.1 --directory dist
```

Open http://127.0.0.1:8080/. Reveal each answer, mark it known or save the prompt for review, then play again. The score and review list reset each round. The build requires the wasm32-unknown-unknown Rust target and wasm-bindgen CLI. Use the compiler built from this checkout for the nested-element fix.

## Gates

[Human](gates/src/main.dyh) · [AI](gates/views/main.dya)

```powershell
& $dyro run examples/projects/gates/src/main.dyh
```

Steer the amber ball with Up and Down. Each cleared gate increases your score and the speed of the next gate, up to a cap. Press Space after a collision to restart. Your best score persists until Escape exits the game. Requires a graphics environment and Macroquad dependencies. Use a normal desktop window.

## Verify the projects

From the repository root, run `cargo test --target-dir target/stress --test example_projects`. This checks the manifest of each project, compares the IR and canonical source in both directions and exercises the three CLI programs with 35 runtime cases. For the WebAssembly behavior test, build cards from its manifest into dist and run `node scripts/test-cards.mjs examples/projects/cards/dist` from the repository root.

The separate [audit script](../../scripts/audit-projects.cjs) also exercises known compiler failures. It exits nonzero while those bugs remain reproducible. See the [audit report](../../stress-v08/PROJECT-AUDIT.md).
