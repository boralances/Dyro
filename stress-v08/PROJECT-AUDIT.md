# Dyro 0.8 project audit

The [five example projects](../examples/projects/README.md) cover native execution, collections and borrowing, web state and asynchronous drawing. The checks below exercise selected features and boundary cases. They cannot prove the compiler is bug-free.

## Reproduce

1. Build the compiler with `cargo build --release --target-dir target/stress`.
2. Run `cargo test --target-dir target/stress`. The new [integration tests](../tests/example_projects.rs) require all five examples to stay synchronized, including both canonical source representations.
3. Run `node scripts/audit-projects.cjs target/stress/release/dyro.exe`. The script starts the specified compiler over stdio. It checks the five projects, the original five regressions, six negative diagnostics and the probes below. A nonzero exit status reports unresolved failures.
4. Follow the flashcard build and behavior test instructions in the project guide. The Node test runs real WebAssembly and its generated JavaScript against a minimal DOM. It does not measure rendering, keyboard navigation or browser compatibility.

## Confirmed projection failures

All three AI inputs pass dyro_check. Each fails after dyro_project produces Human View and the resulting code is projected back.

| Reproducer | Actual result | Expected result |
| --- | --- | --- |
| [Direct Ok match](probes/direct-ok.dya) | Generated `match own Ok(1):` loses the error type. Reverse projection raises E0101 | Preserve both Result types |
| [Direct None match](probes/direct-none.dya) | Generated `match None:` loses the payload type. Reverse projection raises E0101 | Preserve the Option type |
| [Multi-statement closure](probes/closure-body.dya) | The emitter drops the body, producing `xs.map(\|v\| )`. Reverse projection raises E0002 | Preserve every statement, parameter and return value |

For a direct constructor, use a typed local before matching. For a callback with multiple statements, move the logic to a named function and call it from the closure. These workarounds do not repair projection itself.

## Failures fixed during the audit

- The web backend shadowed a parent element with the child. Generated code tried to append a node to itself. The compiled flashcards failed the DOM check before the fix. The emitter now retains the parent before creating the child.
- [List method probe](probes/web-methods.dya) showed .push and .len lowered to unit in the web backend. Length now returns an integer and push mutates the actual state after evaluating its argument. Other unimplemented WASM methods, maps and closures remain outside this fix.
- The first calculator allowed signed division overflow and wrapped addition in optimized native code. It now validates operands before arithmetic. Stock changes are checked before addition. These are example-level protections, not a language-wide checked-arithmetic guarantee.

## Test boundaries

The CLI suite includes 5 inventory cases, 12 calculator cases and 18 temperature cases. It compares medians with an independent sorted reference, captures stdout and checks for crashes or unexpected stderr. The five original reproducers are run independently. Web and game compilation are separate from user interaction. The game still needs a graphical playtest.
