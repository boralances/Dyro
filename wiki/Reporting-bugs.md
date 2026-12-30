# Reduce and report a bug

Keep the smallest input that still fails. Remove unrelated modules, state and output one change at a time. Preserve type and ownership annotations. Include a tiny fixture for file operations and remove personal data from paths and logs.

## Report template

- Operating system, compiler path, source revision and rustc version
- Input view and complete minimized program
- Command or MCP tool with exact arguments
- Expected output, exit status or IR
- Actual result, first diagnostic and relevant backend error
- Whether format, opposite projection and reverse projection succeed
- Smallest known workaround and any changed semantics

For a projection failure, include the generated source and first differing IR field. For native failures, include emitted Rust. For web failures, include the browser console and whether the WASM build succeeded. A good fix includes a test that fails on the old compiler and passes on the replacement.
