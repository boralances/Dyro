# DYRO_SPEC.md — Compact AI Reference Guide (v0.8)

## Architecture
`Human (.dyh) <-> Core IR (Canonical Typed AST) <-> AI (.dya) -> Zero-Overhead Rust/LLVM Native or WASM`

`.dya` is 100% rigid, explicit, and unambiguous: every binding type, mutability (`let`/`mut`), ownership/borrow mode (`own`/`ref`/`mutref`), return type, and function effect (`!pure`/`!io`/`!dom`/`!async`) is mandatory.

## 1. Types
- Primitives: `int` (`i64`), `float` (`f64`), `bool`, `str` (`String`), `void` (`()`).
- Collections:
  - `.dya`: `list<T>`, `Map<K, V>`, `Option<T>`, `Result<T, E>`
  - `.dyh`: `list[T]`, `Map[K, V]`, `Option[T]`, `Result[T, E]`
  - `Map` keys must be hashable (`int`, `bool`, `str`, or generic `T`; `float` is rejected).
  - Empty collections in `.dya`: `let xs: list<int> = [];` and `let m: Map<str, int> = Map<str, int>{};`.
- Option/Result constructors:
  - `.dya`: `Some(own val)`, `None<T>`, `Ok<T, E>(own val)`, `Err<T, E>(own err)`.
  - `.dyh`: `Some(val)`, `None`, `Ok(val)`, `Err(err)`.

## 2. Borrow Modes & Effects
- **Modes:** `own` (move/value), `ref` (immutable borrow `&T`), `mutref` (mutable borrow `&mut T`).
  - Required on every `.dya` parameter, call argument, `for` loop var, `match` scrutinee & binding, and closure parameter.
- **Effects:**
  - `!pure`: No I/O, no reactive state, no async.
  - `!io`: Allows `print`, `std::fs::*`, `std::env::*`, `std::time::*`, `game::draw_*`.
  - `!dom`: Allows reading/mutating reactive `state`, `std::web::log`, and UI event handlers (`on_click`, `on_input`, `on_submit`).
  - `!async`: Required for `async fn`, `await`, and `game::next_frame()`. Allows calling `!pure`, `!io`, and `!async`.

## 3. Core Syntax (`.dya` Canonical)
```text
use math;
use std::fs;
extern crate serde_json = "1";
extern fn serde_json::to_string(val: ref str) -> Result<str, str> !pure;
extern "C" from "SDL2" fn SDL_Init(flags: own int) -> int !io;

state count: int = 0;
style { "body { font-family: sans-serif; }" }

struct Box<T> { value: T, }
enum Shape { Point, Circle(int), }

fn first<T>(items: ref list<T>) -> Option<T> !pure {
  if ((items.len()) == 0) { return None<T>; }
  return Some(own items[0]);
}

async fn main() -> void !async {
  mut total: int = 0;
  let nums: list<int> = [1, 2, 3, 4];
  let doubled: list<int> = nums.filter(own |x: own int| -> bool !pure { return (x > 2); }).map(own |x: own int| -> int !pure { return (x * 2); });
  for (n: ref int in doubled) { total += n; }
  match (ref first<int>(ref doubled)) {
    Some(v: ref int) => { print(ref v); }
    None => { print(ref total); }
  }
}

view app() !dom {
  el div(class="app") {
    el button(on_click=inc) { text(count); }
  }
}
```

## 4. Built-ins & Standard Modules
- **Global Built-ins:** `print(ref x)`, `len(ref xs)`, `push(mutref xs, own v)`, `assert(own cond)`, `assert_eq(ref a, ref b)`.
- **`str` methods:** `.len()`, `.trim()`, `.split(ref sep)`, `.contains(ref sub)`, `.replace(ref from, ref to)`, `.starts_with(ref p)`, `.ends_with(ref s)`, `.to_upper()`, `.to_lower()`, `.parse_int() -> Result<int, str>`.
- **`list<T>` methods:** `.len()`, `.push(own v)`, `.pop() -> Option<T>`, `.contains(ref v)`, `.join(ref sep)` (`list<str>`), `.map(own f)`, `.filter(own f)`, `.any(own f)`, `.all(own f)`.
- **`Map<K, V>` methods:** `.len()`, `.get(ref k) -> Option<V>`, `.insert(own k, own v)`, `.remove(ref k) -> Option<V>`, `.contains_key(ref k) -> bool`, `.keys() -> list<K>`, `m[k]`, `m[k] = v`.
- **`std::fs` (`!io`):** `read_to_string`, `write`, `append`, `exists`, `is_dir`, `remove_file`, `create_dir_all`, `read_dir`.
- **`std::env` (`!io`):** `args`, `var`, `current_dir`, `set_var`.
- **`std::math` (`!pure`):** `sqrt`, `pow`, `abs`, `sin`, `cos`, `min`, `max`, `floor`, `ceil`.
- **`std::time` (`!io`):** `now_ms() -> int`, `sleep_ms(own ms: int)`.
- **`std::web` (`!dom`):** `log(ref msg: str)`.
- **`game` (`macroquad`):** `next_frame() !async`, `delta_time()`, `screen_width()`, `screen_height()`, `fps()`, `mouse_x()`, `mouse_y()`, `mouse_down(ref btn)`, `key_down(ref k)`, `key_pressed(ref k)`, `clear`, `draw_rect`, `draw_circle`, `draw_line`, `draw_text`, `draw_int`, `rand_range`.

## 5. Diagnostic Error Codes & 1-Step Fixes
| Code | Meaning | 1-Step Fix |
| :--- | :--- | :--- |
| `E0001` | Lexer error (bad char / string / indent) | Fix token syntax or 4-space indentation in `.dyh`. |
| `E0002` | Parser syntax error | Check semicolons/braces in `.dya` or colons/indents in `.dyh`. |
| `E0101` | Type mismatch / non-hashable Map key | Align operand/return/arg types; use `int`/`bool`/`str` for Map keys. |
| `E0102` | Undefined variable / function / type / method | Declare symbol or check spelling / module path (`mod::fn`). |
| `E0103` | Mutation of immutable binding | Change `let` to `mut`, or parameter mode to `mutref`. |
| `E0104` | Use after move | Pass by `ref` instead of `own` when reusing non-Copy values. |
| `E0105` | Borrow/pass mode mismatch | Match caller mode (`own`/`ref`/`mutref`) to callee parameter mode. |
| `E0106` | Effect violation (`!io`/`!dom`/`!async` in `!pure`) | Update enclosing function effect (`!io`, `!dom`, or `async fn ... !async`). |
| `E0107` | Missing explicit annotation in `.dya` | Add explicit `: type`, `own`/`ref`/`mutref`, `-> ret`, `!effect`, or `<T>` args. |
| `E0108` | Missing return on control-flow path | Add `return <expr>;` covering all branches/arms. |
| `E0109` | Non-exhaustive `match` | Cover all variants (`Some`+`None`, `Ok`+`Err`, enum variants) or add `_`. |
| `E0110` | Circular module import | Break the import cycle between modules. |
| `E0111` | Module not found / unimported `std::*` or `game` | Add `use std::fs;` / `import std::fs` (or check sibling file name). |

## Human projection notes
- A standalone indented `pass` represents an empty statement block. In AI view use `{}`.
- Human `match own value:` and `match mut value:` preserve ownership and mutable borrowing. Unmarked matches borrow. Payload bindings inherit the scrutinee mode unless overridden, e.g. `Some(ref x):`. Enum patterns use `EnumName::Variant(a, b)`.
- Human loops can use `for own x in items:` or `for mut x in items:`. Unmarked loops borrow.
- Generic calls and struct literals retain type arguments, e.g. `keep<Result[int, str]>(Ok(8))`.
- Synchronous list callbacks can read captured strings and maps without consuming them. The callback argument's `own` mode describes the argument, not every captured variable.

## Browser media and Unreal
- Import with `use std::three;` or `use std::audio;` in the AI entry file. Human View uses `import std::three` or `import std::audio`. Calls use the fully qualified name and return void with !dom. Build for wasm. Start sound from a user gesture.
- std::three functions take ref str for each id, shape and color, own bool for flags and own float for all other arguments. Functions are mesh(id, shape, color, size), position(id, x, y, z), rotation(id, x, y, z), spin(id, x, y, z), camera(x, y, z), wireframe(id, flag), pause(flag), remove(id), clear().
- std::audio provides tone(own float Hz, own float seconds, own float gain, own float pan), volume(own float gain), mute(own bool muted), stop().
- The unreal build target exports pure scalar functions as Win64 Blueprint nodes. See [media reference](docs/media.md) for restrictions and examples.
- Export any web view as one offline file with dyro build app.dya --target html -o app.html. The default output is index.html. This uses the same web semantics and toolchain as wasm.

## Browser ABI 2 (Full-Stack Web, Ecosystem & SEO)
- Target-check with `dyro check app.dya --target html --json` (or `--target wasm` / `--target static`).
- Full Dyro language works in the browser: `match`, `Map<K, V>`, closures, `.method()` calls (`str`/`list`/`Map`), generic functions, multi-file imports, and indexed `state` mutation (`xs[i] = v`, `m[k] = v`).
- **Async & Network:** `async fn` handlers work in `on_click`/`on_submit` and can mutate `state`. `std::web::fetch_get(ref url) -> Result<str, str> !async` and `std::web::fetch_post(ref url, ref body, ref content_type) -> Result<str, str> !async` perform browser HTTP requests.
- **Built-in JSON (`std::json`, `!pure`):** `get_str(ref json, ref path) -> Option<str>`, `get_int`, `get_float`, `get_bool`, `array_len` (dot-separated object/array paths, zero external crates).
- **Expanded `std::web` (`!dom`):** `local_get`, `local_set`, `local_remove`, `pathname`, `hash`, `query_param`, `push_state`, `copy_text`, `focus`, `scroll_to`, and `js_call(ref fn_name, ref arg_json) -> str` (calls `globalThis.dyroInterop[fn_name](JSON.parse(arg_json))`).
- **Keyed List Diffing:** Pass `key=expr` on any `view` element (`data-dyro-key`) to preserve DOM identity and focus across list reorders/filters.
- **Zero-Runtime Utility CSS:** Tailwind-style classes (`flex`, `grid`, `grid-cols-*`, `gap-*`, `p-*`, `m-*`, `rounded-*`, `bg-*`, `text-*`, `border-*`, `hover:*`, `md:*`, `lg:*`) in `class="..."` are compiled at build time directly into `<style>`.
- **SEO Pre-Rendering (SSR) & Zero-WASM Static Mode:** Initial `view` HTML is pre-rendered into `<div id="app">` at compile time, with `[web]` SEO metadata (`title`, `description`, `lang`, `og_image`, `canonical`, `stylesheets`, `scripts`) in `dyro.toml`. Pure static views (or `--target static`) emit ultra-light zero-WASM HTML+CSS.
- Lifecycle callbacks: `on_start()`, `on_dispose()`, `on_resize(w, h)`, `on_visibility(visible)`, `on_frame(now_ms, elapsed_ms, dt) -> bool !dom`. `std::time::now_ms()` works in DOM functions.

## Full-Stack v1.0 (Components, Charts, Server/Auth/DB, DevTools & `extern js`)
- **Reusable `view` Components:** `view StatCard(title: str, val: str):` (`.dya`: `view StatCard(title: ref str, val: ref str) !dom { ... }`), rendered via `StatCard("MRR", "$48k")` (`.dya`: `render StatCard(ref "MRR", ref "$48k");`).
- **Built-in UI & Vector SVG Charts (WASM + Static SSR):** `ui_badge(label, tone)`, `ui_progress(value, max, tone)`, `ui_bar_chart(values, labels, color)`, `ui_sparkline(values, color)`, `ui_alert(title, body, tone)`, `ui_stat(label, value, delta, tone)`, `ui_table(headers, rows)`, `ui_modal(open, title, body)`, `ui_toast(visible, message, tone)`.
- **Typed `extern js`:** `extern js from "https://esm.sh/..." fn confetti() -> void` (`.dya`: `... -> void !dom;`).
- **Built-in Browser DevTools:** Pass `--dev` to `dyro build --target html|wasm` to inject the floating `Ctrl+Shift+D` DevTools inspector (live state, render ms, keyed nodes, fetch log, `.dyh`/`.dya` source tabs).
- **Full-Stack Native Server (`dyro serve`):**
  - `std::http` (`!io` / `!pure`): `serve(port, static_dir, handler)`, `json_ok(body)`, `json_err(status, msg)`, `html_ok(body)`, `text_ok(body)`.
  - `std::auth` (`!pure`, native & browser): `hash_password(pw, salt)`, `verify_password(pw, salt, hash)`, `sign_token(payload, secret)`, `verify_token(token, secret) -> Option<str>`.
  - `std::db` (`!io`): `open(path)`, `get(key) -> Option<str>`, `set(key, val)`, `delete(key) -> bool`, `keys(prefix) -> list<str>`.
- **Unreal Engine 5 v2 (`--target unreal [--dev]`):**
  - Rich Blueprint/C++ FFI: `int`, `float`, `bool`, `void`, `str` (`FString`), `struct Vec3 { x: float, y: float, z: float }` (`FVector`), user `struct` (`USTRUCT(BlueprintType)`), unit `enum` (`UENUM(BlueprintType)`), and `list<T>` (`TArray<T>`).
  - Auto-generated replicated `UDyroComponent : public UActorComponent` (with `UPROPERTY(..., Replicated)` + `GetLifetimeReplicatedProps` + `BeginPlay`/`TickComponent`/`EndPlay`) and `std::ue` engine host API (`log`, `hud_text`, `get_location_x/y/z`, `set_location`, `add_offset`, `get_rotation_pitch/yaw/roll`, `set_rotation`, `spawn_actor`, `destroy_owner`, `line_trace`, `apply_damage`, `is_server`).
  - Zero-restart shadow-copy DLL Hot-Reload (`Dyro.Reload` console command & auto-reload on rebuild) and `--dev` PDB debug symbol generation (`DyroLogic.pdb`).
## GPU and multimedia
- Import std::three, std::web and std::audio separately. Host calls are !dom. Numeric, time and boolean arguments use own. String arguments use ref. Calls without an indicated result return void.
- Scalar shader_ functions for shade and trajectory are !pure with four float arguments returning float. Use immutable float bindings, arithmetic (+ - * /), negation and std::math calls followed by a single return. The shader name in shade or trajectory must be a string literal. WEB007 indicates a shader contract error. GPU evaluation uses float32.
- std::three::shade(id, shader, lowColor, highColor) attaches a fragment program to a mesh. std::three::particles(id, count:int, seed:int, color, size:float) allocates a point field. trajectory(id, shaderX, shaderY, shaderZ) evaluates three Dyro vertex functions. sample(id, seconds:float, amount:float) supplies the last two shader inputs. Other operations include look_at(x,y,z), lens(fov,roll), material(id,metalness,roughness,glow) and available() -> bool.
- Vector shader_ functions are !pure and return list<float> in AI View (list[float] in Human View) using a literal of four floats. Pass literal function names. std::three::bake(id, shader, width:int, height:int, seconds:float, amount:float) calls (u,v,seconds,amount) for RGBA. paint(mesh, shader, texture) appends sampled r,g,b,a to those four inputs. texture(id, dataUrl) accepts embedded base64 PNG/JPEG/WebP. Use texture_ready(id) -> bool, tile(mesh,u,v) and drop_texture(id).
- std::three::water(id,height,extent,color) creates a single planar reflection. Animate it with sample. bloom(strength,threshold,radius) applies multipass glow. Zero strength disables it. scale(id,x,y,z) sizes an object.
- When std::three::simulation_supported() returns true, simulate(particleId, shader) installs a kernel with eight float inputs (u,v,dt,amount,x,y,z,brightness). Return [newX,newY,newZ,newBrightness]. step(particleId,dt,amount) swaps GPU buffers. reset(particleId) restores the seed. See examples/projects/tide/views/main.dya.
- std::web exposes pointer_x() and pointer_y() -> float, key_down(code) and reduced_motion() -> bool, fullscreen(enter:bool) and title(value).
- std::audio exposes unlock(), clock() -> float, load(id, base64), ready(id) -> bool, bus(id, gain), level(id) -> float, play(id, bus, when, offset, gain, pan, repeat:bool), cancel(id), release(id) and speak(words, rate). Times are audio-context seconds. See docs/gpu.md for restrictions.
## Program verification

Use dyro_check with view and code. Optional target selects native, wasm, html, static or unreal. Optional roundtrip (boolean) checks canonical formatting and typed IR equality for both views without writing or executing user code. Omit target for a source-only check. Use dyro check --roundtrip --json from a project root to resolve on-disk imports and validate the manifest target. CLI001 denotes invalid options, PROJECT001 a project configuration failure, TARGET001 an unknown target and VIEW001 a projection mismatch.
