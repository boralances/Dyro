# AGENTS.md — Dyro Compiler Rules

## Core Architecture (Non-Negotiable)
`Human (.dyh) <-> Core IR (Canonical Typed AST) <-> AI (.dya) -> Zero-Overhead Rust/LLVM Native Binary`

## Mandatory Rules
1. **Keep all representations in sync:** Any language feature, type, operator, built-in, or semantic rule added or modified must be updated across all five layers together:
   - Human View frontend & emitter (`src/frontend/dyh/`)
   - AI View frontend & emitter (`src/frontend/dya/`)
   - Canonical Core IR (`src/ir.rs`) & Surface AST (`src/ast.rs`)
   - Semantic analyzer (`src/sema.rs`)
   - Zero-overhead Rust/LLVM codegen (`src/backend/rust.rs`)
2. **No ambiguous `.dya` grammar:** The AI View (`.dya`) must remain 100% rigid, explicit, and unambiguous. Every binding type, mutability flag (`let` / `mut`), parameter/loop/call ownership mode (`own` / `ref` / `mutref`), return type, and function effect (`!pure` / `!io`) must be explicit, and emitted binary expressions must be fully parenthesized.
3. **Preserve lossless 1-to-1 round-tripping:** For every valid program, `dyh -> IR1 -> dya -> IR2 -> dyh -> IR3` must satisfy `IR1 == IR2 == IR3`. Formatting `.dya -> .dya` and `.dyh -> .dyh` must be idempotent.
4. **Always run `cargo test`:** Before finishing any change, run `cargo test` and verify all unit, round-trip, semantic/JSON diagnostic, and native execution tests pass with zero warnings.
