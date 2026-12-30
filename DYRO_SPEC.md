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
