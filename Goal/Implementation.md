# Midnight Studio engineering status

The original roadmap and CSV files are unchanged. This record distinguishes observed results from planned acceptance criteria.

## Tested delivery

The browser release uses Dyro 0.8.0 with browser ABI 1. Open [Midnight Studio](../release/Midnight-Studio.html) or [Clock Probe](../release/Clock.html) locally. The [Midnight source](../examples/projects/midnight/src/main.dyh) and [AI projection](../examples/projects/midnight/views/main.dya) build without the prototype linker, private timer, esbuild or cache edits. The original user project remains intact. The new version improves contrast, keyboard focus and audio cleanup on preview changes.

| Backlog | Evidence | Remaining work |
| --- | --- | --- |
| D01 | The old emitter wrote an empty parse function and returned state 37 instead of argument 22. The new browser validator rejects match with WEB001 before emission. Chrome displayed 22. | Implement browser match and improve target source spans. Typed IR lacks original spans. Browser validation is not a substitute for backend compilation. |
| D02 | CLI version, capabilities, real HTML probe and MCP discovery. C04 built two main.dya apps concurrently in separate working directories and verified their contents. | Revision and dependency fingerprinting, atomic directory publication and richer target diagnostics. |
| D03 | One frame driver, visibility, resize, disposal, local and Unix timestamps, seek and live control. | General cancellable timers, validated local deadline construction and a fixed-instant timezone policy. |
| D04 | Incremental live DOM updates, keyboard activation, same-button identity and focus across virtual frames. | Keyed list reordering, drag capture, comprehensive accessibility and retained resource tests. |
| D05 | A single dyro build in examples/projects/midnight produces offline index.html. Clock and Midnight project views agree in the IR tests. | Broader browser and hardware coverage. |
| D06 | Separate browser MCP companion passed an end-to-end local test including PNG capture, invalid handles and cancellation. | CI deployment, hardened project permissions and a 20-session leak test. |
| D07–D12 | The original prototype remains the baseline. | Typed asynchronous bindings, asset and audio systems, GPU effects, timeline Studio tooling and device certification remain open. |

## Verification

- C01–C04 exercised through tests/browser.rs, scripts/test-clock.cjs and scripts/test-concurrent.cjs.
- T01 tested countdown output at all nine requested millisecond boundaries. T02 sampled 20 seconds after midnight. T03 tested backward seeking and return to live. No claim of sample-accurate audio or full hidden-tab recovery.
- P01 tested in isolated offline Chromium. The original Midnight artwork was preserved. No new city, recorded music, speech or shader recreation is included.
- M01 exercised invalid project, cancellation and stale session rejection. Outstanding child-process and memory testing is needed before broad deployment.
- The Rust test run used a separate copy with the committed examples/sum_even.dyh because the workspace contains a pre-existing local replacement. That replacement was left untouched.

## Browser MCP companion

Run `node scripts/dyro-browser-mcp.cjs` as an optional second stdio MCP server. The compiler MCP retains its original five tools plus dyro_capabilities. The companion requires Node, playwright-core, Chromium, a working WebAssembly toolchain and cached Cargo dependencies. Set PLAYWRIGHT_CORE to an absolute package path and CHROME_PATH to a Chromium executable when necessary. DYRO_BIN overrides the default release compiler.

Only use this companion with a trusted checkout. It builds only clock_probe and midnight using a fixed compiler invocation. It opens a new isolated offline browser per preview. It accepts no client-supplied shell or browser code. A process supports 12 builds, two previews, 16 MB HTML, 3 MB PNG, 80 recent log entries, an eight-minute build timeout and five-minute preview idle expiry. Restart the companion to discard handles. Times use UTC. The seek_ms action is relative to 2027-01-01 00:00:00 UTC.

Run `node scripts/test-browser-mcp.cjs` for the client workflow. The sequence is dyro_build, dyro_job, dyro_preview, dyro_control, dyro_screenshot, dyro_browser_diagnostics and dyro_close. Browser tools are separate from the compiler server and require explicit client registration.
