# Browser runtime ABI 1

Run `dyro --version` and `dyro capabilities --json --probe`. The probe compiles a small standalone HTML page. The installed build tools, compiled targets and probe result are separate fields. An unmeasured device or build is reported as null. MCP exposes the non-building report through `dyro_capabilities`.

Use `dyro check app.dyh --target html --json` or `dyro check app.dya --target wasm --json`. The check and build share lowering validation. WEB001 covers unsupported constructs including match, maps, closures and unsupported methods. WEB002 rejects blocking sleep. WEB003 describes invalid lifecycle parameters and results. Target validation complements the source checker. Rust compilation and browser testing remain necessary.

## Frame callbacks

| Human View callback | Behavior |
| --- | --- |
| `fn on_start():` | Runs once before first render |
| `fn on_frame(now_ms: int, elapsed_ms: float, dt: float) -> bool:` | Unix milliseconds, monotonic elapsed milliseconds and delta seconds capped at 0.1. Return true to refresh the UI. |
| `fn on_frame(local_ms: int) -> bool:` | Compatibility signature. Civil epoch milliseconds equal Unix milliseconds minus the browser timezone offset in milliseconds. |
| `fn on_resize(w: int, h: int):` | Initial viewport and subsequent changes in CSS pixels |
| `fn on_visibility(visible: bool):` | Visibility transitions pause and resume the frame driver |
| `fn on_dispose():` | Called once on permanent page exit or explicit disposal |

Use one frame signature. Scalar parameters accept own and ref. `std::time::now_ms()` returns Unix milliseconds and can be called in a DOM function. The driver reconciles the DOM by position and element kind. Stable nodes retain focus. Reordering lists has no keyed identity guarantee.

## Rehearsal

With a built page open, call `dyroClock.seek(Date.UTC(2027,0,1))` in the console to pause at that instant. Call `dyroClock.seek(dyroClock.now()+1000)` to advance one second or `dyroClock.live()` to resume. Seeking silences previous tones. `dyroClock.dispose()` terminates the driver. Reload to restart. The virtual clock controls frame delivery. It does not rewind application state or the hardware audio context.

## Verification

With playwright-core and Chromium available, build the two [clock probe](../examples/projects/clock_probe/src/main.dyh) views and the [Midnight project](../examples/projects/midnight/README.md) from the repository root. Set PLAYWRIGHT_CORE or CHROME_PATH for non-default installations.

```powershell
dyro build tests/fixtures/browser_shadow.dyh --target html -o target/Shadow.html
dyro build examples/projects/clock_probe/src/main.dyh --target html -o target/Clock.html
dyro build examples/projects/clock_probe/views/main.dya --target wasm -o target/clock-wasm
node scripts/test-clock.cjs target/Clock.html target/clock-wasm target/Shadow.html
dyro build examples/projects/midnight/src/main.dyh --target html -o target/Midnight-Studio.html
node scripts/test-midnight.cjs target/Midnight-Studio.html
node scripts/test-concurrent.cjs release/dyro.exe
```
