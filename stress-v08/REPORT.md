# Dyro v0.8 MCP stress test

## Scorecard

| Project | Final | Check attempts | Check retries before first success | Subsequent revisions |
|---|---|---:|---:|---:|
| logs | Pass | 4 | 0 | 3 |
| pipeline | Pass | 4 | 1 | 2 |
| ledger | Pass | 2 | 0 | 1 |
| catch | Pass | 1 | 0 | 0 |

Each final project passed dyro_check, both dyro_project directions, byte equality of all three dyro_ir dumps, and stable dyro_format in both views. Counts exclude isolated reproducers.

- logs printed 6, 3, error, 3 on separate lines as expected. These are token count, distinct count, most frequent word and frequency. The fixture uses a fixed local file with an existence guard. Run sequentially. Revisions used an owned trimmed index, removed the map capture, filled the empty arm and switched matches to ref.
- pipeline passed silently with assertions for captured threshold, empty all, enum branches and nested Option<Result>. Qualified enum patterns fixed the initial syntax error. A typed intermediate and ref matches repaired projection.
- ledger passed after switching to a borrowed match. Enter positive integer cents, submit and clear. Browser behavior untested.
- catch passed statically. Move the mouse paddle under each drop. Misses reset speed and streak. Escape exits. Graphics runtime untested.

## Confirmed Bugs (High Priority)

All five inputs pass dyro_check. For the first two call dyro_run. For the rest call dyro_project twice using the first projected_code as dyh.

### index.dya

Rust E0277. The backend emits m[&(k)] for an already borrowed key. Expect one reference and a successful silent run.

```text
fn main() -> void !io {
  let m: Map<str, int> = Map<str, int>{};
  let keys: list<str> = m.keys();
  for (k: ref str in keys) { print(ref m[k]); }
}
```

### capture.dya

Rust E0382. The generated move closure consumes s. Expect a borrowed capture printing a, or E0104 before Rust if capture consumes s.

```text
fn main() -> void !io {
  let s: str = "a";
  let xs: list<str> = ["a"];
  let found: bool = xs.any(own |x: own str| -> bool !pure { return (x == s); });
  print(ref s);
}
```

### empty.dya

The emitted if true: has no body. Reverse projection returns E0002 at Dedent. Expect a representable empty block.

```text
fn main() -> void !pure { if (true) {} }
```

### mode.dya

Reverse projection succeeds but changes scrutinee and payload from own to ref. Expect both modes preserved.

```text
fn main() -> void !pure {
  match (own Some(own 1)) {
    Some(x: own int) => { assert(own (x == 1)); }
    None => { assert(own false); }
  }
}
```

### nested.dya

The emitter writes r = keep(Ok(8)). Reverse projection returns E0101 for missing E. Expect enough type information to infer str.

```text
fn keep<T>(x: own T) -> T !pure { return x; }
fn main() -> void !pure {
  let r: Result<int, str> = keep<Result<int, str>>(own Ok<int, str>(own 8));
}
```

## Diagnostic & Spec Gaps

- E0002 clearly required EnumName::Variant but produced spurious top-level errors afterward. The top-level hint omits state, style, view and async fn.
- E0101 correctly identified the missing error type in generated human code. The AI source already supplied it.
- Rust errors point to temporary Rust files. No Dyro source locations were reported for these failures.
- Document capture ownership, enum pattern qualification, event signatures, game argument order and filesystem return types. The compact reference lists names without enough information to reconstruct these calls.

## Missing Language Features (Top 5)

Workflow priorities based on the compact API. Absence from the reference alone does not prove absence from the implementation.

1. Explicit borrowed closure captures for non-Copy data.
2. Map entry updates for frequency counting.
3. max_by_key with deterministic tie handling.
4. Unique temporary files with automatic cleanup.
5. Result propagation for sequential file operations.

## Ready-to-Use v0.9 Fix List

- [ ] Lower map indices according to existing borrow depth.
- [ ] Align capture analysis with Rust lowering and diagnose moved captures in Dyro.
- [ ] Round-trip empty blocks and explicit match modes in both frontends.
- [ ] Preserve required generic type arguments through nested calls.
- [ ] Add all five reproducers to native and IR regression tests as appropriate.
- [ ] Map Rust diagnostics to Dyro spans, synchronize parser recovery and expand the spec.
- [ ] Prioritize the five API additions above with synchronized AST, IR, both views, sema and codegen tests.
