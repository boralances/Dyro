# Dyro engineering review / Tide and Chronos

**Verdict** Suitable for a public technical demo. Keep Chronos on localhost. Review scope covers the repository test suite, browser rendering, editor workflow and the Chronos mission path. No production load test or cross-browser certification was performed.

## Findings

| Priority | Finding | Disposition |
| --- | --- | --- |
| High | Chronos published an event and returned success even if the database rejected the write. The client discarded the draft after an HTTP error. | Server checks the write before publishing. Client handles failure and preserves edits. Tested error and retry in Chrome, then a successful write and read against the local server in a temporary directory. |
| High | The example issues a demo token and accepts mission requests without authorization. | Marked as a local demo. Identity, access control and secret management remain release blockers for hosting. |
| Medium | VS Code passed an explicit filename for project builds, selecting the compiler's single-file native defaults. | Entry builds use the project root and manifest. Other files keep single-file behavior. The extension recognizes simple quoted entry and target fields under [package]. |
| Medium | Pre-rendered controls let the browser test proceed before WebAssembly initialized. | Wait for an actual particle draw and a ready texture. Exercise both GPU and fallback paths. |
| Medium | Chronos displays a v1.3 label while the compiler reports 0.8.0. | Preserve upstream versioning. Reconcile release identifiers before publishing. The editor package has its own version, 0.9.0. |
| Low | The README test assumed LF line endings. | Normalize CRLF before extracting the two examples for IR comparison. |

## Reproduce

Run from the repository root with Rust and the web toolchain installed. For browser checks install playwright-core and set CHROME_PATH to Chrome. PLAYWRIGHT_CORE may point to a local installation.

```powershell
cargo test --locked --no-fail-fast
npm.cmd --prefix editors/vscode test
node scripts/check-docs.cjs
node scripts/check-lsp.cjs release/Dyro-Showcase/dyro.exe
node scripts/test-tide.cjs release/Tide.html
Push-Location examples/projects/chronos_command
../../../release/Dyro-Showcase/dyro.exe build -o ../../../target/Chronos-Review.html
Pop-Location
node scripts/test-chronos.cjs target/Chronos-Review.html
```

The Chronos browser test mocks HTTP responses. The separate live-server smoke test used a fresh working directory, posted a callsign containing quotation marks and a backslash and checked that GET returned the original string.

Tide's normal and fallback runs each left three initial WebGL framebuffer creations without corresponding explicit deletion calls. Later framebuffer allocations were released in the instrumented run. Ownership of the initial three and long-session memory behavior remain unverified.
