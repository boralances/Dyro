# Web and game targets

## Standalone HTML

Run `dyro build examples/counter_todo.dyh --target html -o tasks.html` or `dyro build examples/projects/orbit/views/main.dya --target html -o orbit.html`. Double-click the exported file to open it in a modern browser. The default filename is `index.html`. Set `target = "html"` under `[package]` in dyro.toml to make this the default for a web project.

The compiler uses the WebAssembly toolchain below. It embeds the generated JavaScript, WebAssembly, styles and imported Dyro media modules in one file. No local server is needed. Resources you link from CSS or request from the network remain external. The browser must allow JavaScript, WebAssembly and blob module URLs. Three.js needs WebGL 2 and audio starts after user interaction.

## WebAssembly

Install the wasm32-unknown-unknown target and the wasm-bindgen command-line tool. The generator uses the installed tool version to select its Rust dependency. Cargo needs registry access on the first build or a populated local cache.

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli
dyro build examples/counter_todo.dyh --target wasm -o dist
python -m http.server 8080 --bind 127.0.0.1 --directory dist
```

Open http://127.0.0.1:8080/ in a browser. The Python server is optional. Any static server that serves WASM correctly can host the generated index, JavaScript and Wasm module. Keep the output files together.

### Rendering and events

Declare module-level state, CSS rules in style, handlers with !dom, and a view named app. Elements take attributes and children. Render values with text, conditionals with if/else and collections with for. Prefer an input bound to the same state its handler updates.

| Attribute | Handler signature | Typical use |
| --- | --- | --- |
| on_click | `fn reset() -> void !dom` | Button actions |
| on_input | `fn edit(value: ref str) -> void !dom` | Update a draft string |
| on_submit | `fn record() -> void !dom` | Validate and commit form state |

[Read the complete ledger](../stress-v08/ledger.dya). Enter 125 and 75, verify the total reaches 200, try a negative amount and clear the ledger. This is a manual acceptance test. The state is in memory.

## Native games

Run `dyro run examples/coin_collector.dyh` from the repository root. The native game backend uses Macroquad. The first build can require Cargo downloads and a working graphics environment. In AI View import with `use game;`, use `async fn main() -> void !async`, draw the scene and finish each iteration with `await game::next_frame();`.

### game namespace

All drawing coordinates, sizes, random bounds and RGB channels are own float arguments. Give RGB components in the range 0.0 to 1.0. Positions start at the upper left. Increase y to move down. Multiply speed by delta_time to get displacement per frame.

| Function | Arguments in order | Result |
| --- | --- | --- |
| next_frame | none | awaitable frame boundary |
| delta_time | none | float seconds |
| screen_width, screen_height, mouse_x, mouse_y | none | float |
| fps | none | int |
| key_down, key_pressed | ref str key | bool, held or newly pressed |
| mouse_down | ref str button | bool |
| rand_range | min, max | float |
| clear | r, g, b | void |
| draw_rect | x, y, width, height, r, g, b | void |
| draw_circle | x, y, radius, r, g, b | void |
| draw_line | x1, y1, x2, y2, thickness, r, g, b | void |
| draw_text | ref str message, x, y, size, r, g, b | void |
| draw_int | own int value, x, y, size, r, g, b | void |

Try lower-case key names left, right, up, down, w, a, s, d, space and escape. Mouse buttons include left, right and middle. In [Catch](../stress-v08/catch.dya), move the paddle with the mouse. A catch increases speed. A miss resets the streak. Escape exits. Use the CLI for this loop since the single-file MCP runner has a five-second execution limit.
