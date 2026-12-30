# Language reference

A module contains imports, declarations and functions. Native applications enter at `main`. Browser applications render a view. File extensions select the frontend. Both views share semantic analysis.

## Syntax map

| Construct | Human (.dyh) | AI (.dya) |
| --- | --- | --- |
| Import | `import std::fs` | `use std::fs;` |
| Local | `n = 3` | `let n: int = 3;` |
| Mutable local | Assign again or update | `mut n: int = 3;` |
| Borrow | `fn show(x: str):` | `fn show(x: ref str) -> void !io {` |
| Own | `fn take(own x: str):` | `fn take(x: own str) -> void !pure {` |
| Mutable borrow | `fn inc(mut n: int):` | `fn inc(n: mutref int) -> void !pure {` |
| Branch | `if n > 0:` | `if ((n > 0)) {` |
| Loop | `for n in values:` | `for (n: ref int in values) {` |
| Empty statement block | Indented `pass` | `{}` |
| Comment | `# note` | `// note` |

Use four spaces per block in Human View. End AI statements with semicolons. Use braces for bodies, explicit types on bindings, explicit modes on parameters and call arguments, explicit return types and effects, and fully parenthesized binary expressions. The receiver in a method call has no extra mode prefix.

## Values and operations

| Type | Meaning |
| --- | --- |
| int, float | Signed 64-bit integer, double-precision number |
| bool, str, void | Boolean, owned UTF-8 string, unit result |
| list[T] / list<T> | Homogeneous growable sequence |
| Map[K, V] / Map<K, V> | Key-value collection. Use int, bool or str keys |
| Option[T] / Option<T> | Some value or None |
| Result[T, E] / Result<T, E> | Ok success or Err failure |

Arithmetic uses `+ - * / %`. Comparisons use `== != < <= > >=`. Human boolean operators are `and or not`. AI uses `&& || !`. Use parentheses to show evaluation order. Subscripts start at zero. Check bounds and prefer Map.get when a key may be absent.

## Ownership and effects

Use `own` to transfer a value, `ref` to share it for reading and `mutref` to grant mutable access. Numbers and booleans copy. Options and results copy only when all payloads do. Strings, lists, maps and user-defined structures are non-Copy. Borrow them when the caller still needs them.

```dya
fn increment(value: mutref int) -> void !pure {
  value += 1;
}

fn main() -> void !io {
  mut count: int = 0;
  increment(mutref count);
  print(ref count);
}
```

| Effect | Use |
| --- | --- |
| !pure | Computation without I/O, reactive state or suspension |
| !io | Printing, filesystem and environment calls, game drawing |
| !dom | Reactive state, handlers, web logging |
| !async | Async functions and awaiting frame boundaries |

Human functions infer their effects. AI functions must spell them out. A pure callback cannot print. Calculate inside the callback and print its result in an I/O caller.

## Control flow and patterns

Use if/else, while, for and return. A non-void function must return a value on every reachable path. Match all variants or supply a wildcard. Qualify user-defined variants with their enum name. Human matches borrow by default. Write `match own value:` for consumption or `match mut value:` for mutable access. Payloads inherit this mode unless explicitly overridden.

```dya
enum Reading { Missing, Range(int, int), }

fn width(r: ref Reading) -> int !pure {
  match (ref r) {
    Reading::Missing => { return 0; }
    Reading::Range(lo: ref int, hi: ref int) => {
      return (hi - lo);
    }
  }
}
```

Use `None<int>`, `Some(own 7)`, `Ok<int, str>(own 7)` and `Err<int, str>(own "bad")` in AI expressions. In Human View provide enough type context for absent payloads. For example, `r: Result[int, str] = Ok(7)`.

## Structs, generics and closures

```dya
struct Box<T> { value: T, }

fn wrap<T>(item: own T) -> Box<T> !pure {
  return Box<T>{ value: item };
}

fn main() -> void !pure {
  let values: list<int> = [1, 3, 5];
  let limit: int = 2;
  let kept: list<int> = values.filter(own |x: own int| -> bool !pure {
    return (x > limit);
  });
  let result: Box<int> = wrap<int>(own kept.len());
  assert(own (result.value == 2));
}
```

Generic parameters use angle brackets on declarations. AI calls supply explicit type arguments. Human generic calls can retain angle brackets where inference needs help. Access fields with a dot. List callbacks may read captured locals. The callback argument mode and the capture behavior are distinct.

## Modules and foreign calls

Import a sibling by its module name and qualify calls with `::`. The [imports example](../examples/app_with_imports.dyh) uses [math](../examples/math.dyh). File-based CLI commands resolve imports in context. String-based tools have no project directory argument.

Declare Rust dependencies with a manifest or an extern crate declaration, then declare callable signatures. C declarations may specify a library, for example `extern "C" from "SDL2" fn SDL_Init(flags: own int) -> int !io;`. A declaration alone does not install a library or verify ABI compatibility. Check generated Rust against the actual library before running foreign code.
