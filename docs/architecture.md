# Compiler architecture

```text
.dyh  ->  human lexer/parser  ->  surface AST  <-  AI lexer/parser  <-  .dya
                                      |
                             semantic analysis
                                      |
                                typed Core IR
                                /     |     \
                         human     Rust      AI
                         emitter   backend   emitter
                                      |
                            native / WebAssembly
```

1. [Frontends](../src/frontend) parse surface syntax. The [surface AST](../src/ast.rs) can express annotations that are absent from human source.
2. [Analysis](../src/sema.rs) resolves names, types, ownership and effects, then produces a [typed module](../src/ir.rs). The [loader](../src/loader.rs) handles file context and imports.
3. Emitters regenerate source from the typed tree. AI output retains explicit modes, types, effects and grouping. Human output can omit information that can be reconstructed. A list of successful Result values still needs the error type.
4. The [Rust backend](../src/backend/rust.rs) lowers native expressions and statements. [Cargo generation](../src/backend/cargo.rs) handles project builds. The [WASM backend](../src/backend/wasm.rs) produces a browser package using wasm-bindgen.
5. The CLI, LSP, MCP and browser editor share compiler entry points. Windows Studio calls the embedded CLI through MCP. Changes to an embedded compiler require repackaging.

## Acceptance criteria

Compare the typed IR after both projections. Then compare both formatted views with a second formatting pass. Comments, source spans and user-chosen layout are not a source-preservation guarantee. A text comparison alone cannot prove runtime behavior. Add a native test for output and assertions.

| Area | Tests |
| --- | --- |
| Projections and formatting | [Round-trip](../tests/roundtrip.rs), [quality](../tests/quality.rs) |
| Malformed input and diagnostic codes | [Semantic errors](../tests/sema_errors.rs) |
| Native, foreign calls, Cargo and WASM | [Execution](../tests/native_exec.rs) |
| CLI, editor and protocol behavior | [Project commands](../tests/project_cli.rs), [LSP](../tests/lsp.rs), [MCP](../tests/mcp.rs), [Studio](../tests/studio.rs) |
| Documentation examples | [Manual](../tests/manual.rs) |
