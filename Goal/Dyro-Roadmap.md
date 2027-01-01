# Dyro for real-time browser applications

Engineering proposal • Browser targets, Studio and MCP • Decision draft 01

## 01 / Decision and scope

Make it possible to author a complete interactive 3D show in Dyro, build it with one command, and inspect it through MCP. Use Midnight 2027 as the acceptance project. The first release should eliminate the private Rust timer and manual packaging step. The next should support the original show’s city, water, particles, camera, voice and music from Dyro source.

**Recommended decision.** Ship target correctness, a clock and a frame lifecycle first. Add a typed browser binding system alongside them. Use that system to implement the media APIs. Build a small browser test harness immediately so every release proves that the generated program actually runs.

### What “fully Dyro” means

- All authored application logic lives in .dyh or .dya, including timing, controls, effects, choreography, audio cues and recovery. Both views project to the same typed program.
- The compiler and versioned standard runtime may use Rust, WebAssembly, JavaScript and third-party browser libraries. The user never edits generated Rust or writes a project-specific JavaScript bridge.
- Models, audio, textures, fonts and other assets can be project inputs. A strict Dyro-only example must use built-in effects or a Dyro shader DSL if it claims all authored code is Dyro. Label a custom GLSL example separately.
- A supported build works from a clean checkout without modifying compiler caches. The app can be tested under a simulated clock and exported as an offline file.

A stricter goal of zero JavaScript in the browser would require a separate runtime strategy. Keep that outside this proposal. Native and Unreal targets should retain existing behavior and reject browser-only imports with useful diagnostics.

## 02 / Evidence from the local project

The inspected working tree identifies itself as Dyro 0.8.0, based on Git revision f42c493 with uncommitted changes. These observations describe that checkout and the configured release executable. All new identifiers, limits and examples below are proposals unless explicitly marked existing.

| Area | Existing evidence | Consequence |
| --- | --- | --- |
| Language | Two source views, semantic checks and shared typed IR | Add features to both views and test round trips |
| Browser | Reactive state, styles, views, click, input and submit handlers | Preserve these APIs and add independent frame updates |
| 3D | Six mesh shapes, transforms, spin, wireframe, camera position, pause and removal | Extend the current renderer and keep Orbit working |
| Audio | Tone, volume, mute and stop with a 12-voice tone limit | Add decoded clips, scheduling and buses for production sound |
| Bindings | src/media.rs describes synchronous browser calls returning void | Add results, opaque handles, callbacks and asynchronous completion |
| Export | src/backend/html.rs and docs/targets.md describe single-file HTML | Verify the release binary before advertising this target |
| MCP | check, project, format, run and IR tools plus dyro://spec | Preserve the five tools and add project-aware browser tools |
| Testing | tests/media.rs and scripts/test-orbit.cjs | Extend the existing browser fixture and assert real output |

### Three failures to turn into regression tests

**Silent code loss.** The inspected WASM emitter contains an empty branch for Stmt::Match and writes an empty unit value for several unsupported expression forms. During Midnight development a successfully checked clock parser had no effect in the browser. Reject unsupported constructs before emission or implement their semantics. A passing source check alone cannot certify a browser build.

**Incorrect name resolution.** A parameter named seconds was emitted as a read from a same-named state field. A live 01:45:20 countdown consequently selected stage 37 instead of 22. Resolve identifiers once during semantic analysis and emit distinct symbol IDs for locals, parameters and state. If shadowing is forbidden, diagnose it consistently before code generation.

**Different installed capabilities.** The working tree includes HTML support while the inspected release help lists native, wasm and unreal. Missing help text alone does not establish that export fails. Probe a minimal HTML build, record its output, and expose the result in capability discovery.

### What the prototype demonstrated

Midnight Studio uses a project-local frame-runtime.rs linked into generated Rust. Its Dyro source handles state, preview controls, timing, 168 crystals, three rings, camera motion and tone cues. Simulated execution exercised the timeline. This establishes a migration baseline. It does not demonstrate full browser graphics, soundtrack quality or visual parity with Midnight.html.

## 03 / Compiler and runtime contracts

### Target-aware checking

Add a target capability pass between typed IR and emission. Make dyro check --target wasm --json and the HTML equivalent use exactly the same validation as build. Check effects, library availability, parameter ownership, unsupported IR nodes and browser callback signatures. A backend must fail closed on unexpected nodes.

| Proposed diagnostic | Trigger | Suggested repair |
| --- | --- | --- |
| WEB001 | Unsupported browser IR node | Identify the exact expression and supported alternative |
| WEB002 | Synchronous sleep on the browser thread | Schedule a timer or await a frame |
| WEB003 | Invalid lifecycle signature | Show the expected signature in the active source view |
| WEB004 | Undeclared host import | Name the missing binding and manifest entry |
| WEB005 | Incompatible runtime ABI | Print actual and required versions with the rebuild command |
| WEB006 | External resource in strict offline export | Identify the referring file and missing local asset |

Each diagnostic should carry code, severity, target, file, source span, related span and a short fix. Preserve source locations through projection. Before reserving these names, check the existing diagnostic registry for conflicts.

### Runtime versioning

Generate a capability manifest from the same registry used by the compiler. Include compiler version, revision when available, target list, runtime ABI version, supported bindings, required tools and probe results. Distinguish compiled-in support, available local toolchain and browser device support.

Give each project a private build directory keyed by canonical project identity, target, compiler ABI, source and dependency fingerprints. Serialize writes per key, publish successful outputs atomically and keep the last good preview if a rebuild fails. Two projects called midnight must never share generated source accidentally.

## 04 / Time, frames and interaction

### Adopt four separate clocks

| Source | Unit | Use |
| --- | --- | --- |
| Wall clock | Unix milliseconds as int | Actual local New Year deadline |
| Monotonic clock | Elapsed milliseconds as float | Frame pacing, animations and profiling |
| Audio clock | Audio context seconds as float | Sample playback and beat scheduling |
| Virtual clock | Explicit test time as int | Seeking, rehearsal and repeatable screenshots |

Expose std::time::now_ms on the browser target with documented effects. Add local_deadline_ms(year, month, day, hour, minute, second), monotonic_ms, later, repeat and cancel. Return an error for invalid dates. Define handling of ambiguous local times and timezone changes. Never block the main thread with sleep_ms.

Store the deadline as an instant. Derive remaining time from the current instant on every update. Do not subtract one second per callback. For positive remaining milliseconds use integer ceiling division. At zero enter the celebration exactly once. If the page opens late, seek to the correct visual phase without replaying every missed cue.

### Lifecycle proposal

Support on_start, on_frame, on_resize, on_visibility and on_dispose. Register one animation-frame driver per application. Pass absolute wall time, monotonic elapsed time and delta. Allow a compatibility adapter for the prototype’s on_frame(local_ms) signature, but document that its local civil milliseconds are different from Unix time.

The following Human View sketch is a design example. It requires proposed APIs.

~~~dyro
import std::time
import std::audio

state deadline = 0
state shown = -1
state celebrated = false

fn on_start():
    deadline = std::time::local_deadline_ms(2027, 1, 1, 0, 0, 0)

fn on_frame(now_ms: int, elapsed_ms: float, dt: float) -> bool:
    left = deadline - now_ms
    next = 0
    if left > 0:
        next = (left + 999) / 1000
    changed = next != shown
    shown = next
    if left <= 0 && not celebrated:
        celebrated = true
        changed = true
    draw_show(now_ms - deadline, dt)
    return changed
~~~

For brevity the sketch assumes a valid fixed date and omits the result handling and draw_show implementation. Define dt in seconds. A true result requests a view update. Mesh changes must render independently. Clamp simulation steps after stalls while recomputing absolute show position from the deadline. Pause expensive hidden-tab drawing and resynchronize on visibility changes.

### Interaction and accessibility

Preserve focus, text selection, pointer capture and open controls across redraws. Patch only changed DOM nodes. Support keyboard, pointer, wheel, touch, fullscreen, device pixel ratio and resize events. Add a visible sound unlock action, independent mute and volume controls, reduced-motion settings, captions, high contrast and a static finale. Announce major milestones to screen readers without speaking every frame.

## 05 / Typed JavaScript interoperability

Start with a small registry for trusted built-in bindings. Extend src/media.rs so one definition drives type checking, code generation, runtime imports, documentation, Studio completion and MCP discovery. Add project bindings later through explicitly declared modules. Keep ordinary app code free of dynamically evaluated strings.

### Binding record

~~~json
{
  "module": "std::audio",
  "name": "play_at",
  "abi": 1,
  "targets": ["wasm", "html"],
  "effect": "dom",
  "params": ["Clip", "float", "float"],
  "result": "Result<Voice, AudioError>",
  "capability": "audio",
  "async": false
}
~~~

- Begin with booleans, finite numbers, strings, optionals and typed results. Define UTF-8 conversion, integer range checks and precision rules for 64-bit values crossing JavaScript.
- Use opaque handles for scenes, meshes, textures, clips and voices. Include a generation counter so a disposed handle cannot silently point to a new object.
- Specify borrow duration for typed buffers. Reacquire memory views after WASM memory grows. Copy data when asynchronous ownership outlives a call.
- Convert promises into futures or explicit completion events. Provide cancellation and propagate exceptions as typed errors with operation names and source spans.
- Keep callbacks alive only while registered. Unsubscribe on disposal and hot reload. Queue reentrant callbacks until state mutations finish.
- Treat external modules as executable dependencies. Resolve declared files inside the workspace, pin versions and report transitive asset requirements. A manifest declaration alone cannot sandbox arbitrary JavaScript.
- Support a strict profile that permits only bundled standard bindings. Keep raw code evaluation outside the standard API.

### Throughput rule

A particle is data, not a separate browser call. Allocate GPU buffers once, update a few uniforms per frame and batch instance transforms. Instrument calls, copied bytes and frame allocations. A million-element scene should not require a million calls across the WASM boundary.

## 06 / Graphics, cameras and particles

### Extend std::three in layers

| Layer | Proposed API families | First demonstration |
| --- | --- | --- |
| Scene | group, parent, transform, visible, dispose, bounds | Hierarchical city blocks |
| Camera | look_at, fov, near_far, quaternion, path, sample | Flight between towers with controlled roll |
| Lighting | ambient, directional, point, environment, exposure | Window lights and illuminated clouds |
| Materials | standard, emissive, roughness, metalness, texture | Glass towers and warm signs |
| Assets | load_gltf, load_texture, load_hdr, progress | Local skyline model with fallback |
| Instancing | instances, set_transform_range, set_colors | Repeated buildings and drone lights |
| Render passes | render_target, depth, bloom, tone_map, antialias | Gold light bloom with readable lettering |
| Particles | seed, spawn, freeze, sample, reverse, morph | Sparks reorganizing into 2027 |

Keep today’s string mesh IDs as a convenience layer. Introduce typed handles for advanced scenes. Avoid replacing geometry when changing color or position. Provide explicit shared-resource ownership, texture disposal and context restoration. Include a camera mode that disables Orbit’s default drag and zoom during scripted flight.

### Camera choreography

Author keyframes in beats with position, orientation, focus point, field of view and easing. Interpolate position with a smooth spline and orientation with quaternion interpolation. Use an unwrapped orbit angle for a complete 360-degree rotation, since equal start and end orientations can otherwise collapse into no rotation. Test the near plane, collisions, occlusion and aspect ratios at every transition.

For the freeze, save particle simulation time while the camera keeps running. For reversal, sample the same seeded trajectories in descending simulation time. Blend each spark toward a stable glyph target, then settle the camera in front of the final message. A seek to a given beat should reproduce the same formation.

### Water, shaders and effects

Start with a reflected skyline rendered at lower resolution, a scrolling normal map and a distance-dependent reflection blend. Add depth-aware fog and shoreline masking. Render luminous elements into a separate bloom pass before compositing the UI. Expose optional depth of field, motion blur, film grain and chromatic aberration with conservative defaults.

Offer built-in materials before exposing shader source. Validate vertex attributes, uniform layouts and texture formats. Surface shader compiler logs with asset paths and line mappings. A failed custom effect should fall back to a basic material and leave the rest of the show usable.

### Quality and memory

A two-million-particle buffer at 32 bytes per particle consumes 64 MB in decimal units. Double buffering raises that to 128 MB before textures, depth and post-processing. Generate positions analytically from seeds where possible. Use GPU point sprites or instanced quads for sparks and reserve full meshes for foreground objects.

| Proposed tier | Particle starting cap | Rendering policy |
| --- | --- | --- |
| Reduced motion | Static glyphs | No camera rush, flashes or rapid zoom |
| Low | 20,000 | Capped resolution, simple reflections |
| Standard | 200,000 | Half-resolution bloom and instancing |
| High | 1,000,000 | GPU trajectories and richer reflections |
| Showcase | 2,000,000 | Opt in after device profiling |

These are experiment starting points, not measured guarantees. Track sustained frame times, lower resolution before dropping major cues, and use hysteresis to prevent quality oscillation. Keep the clock and controls functional without WebGL 2.

## 07 / Audio, speech and synchronization

### Extend std::audio

Preserve tone for UI feedback. Add unlock, load_clip, decode, play_at, seek, stop_voice, fade, bus, gain, pan, compressor, limiter, current_time and latency estimates. Return a voice handle per playback and distinguish loading, ready, suspended, interrupted and failed states. Report a blocked audio context in the UI.

Create independent buses for music, speech, rockets, explosions, crowd and ambience. Reserve headroom for the midnight impact. Duck the music gently under speech, limit the master output and cap overlapping voices by priority. Do not compensate for a quiet device by changing system volume.

Schedule against audio context time. As a starting experiment, wake the scheduler every 25 ms and queue the next 100 ms of events. Maintain a mapping from the show deadline to the audio clock. Rebuild it after pause, device interruption or seek. Cancel obsolete voices when the preview generation changes.

### Beat and cue model

At the reference tempo of 108 BPM, the beat position is elapsed seconds multiplied by 1.8. Store event times as rational beats or integer sample positions. Keep separate values for real music time, camera time and particle simulation time. The orchestra should continue while the sparks freeze.

| Event | Visual action | Sound action |
| --- | --- | --- |
| Rocket launch | Start trail with a known flight duration | Play launch whistle at launch time |
| Burst | Expand colored shell at its apex | Schedule explosion and delayed crackle |
| Midnight | Reveal drone formation and water illumination | Trigger bass, crowd and greeting buses |
| Freeze | Hold spark positions while camera orbits | Sustain ambience and reduce transients |
| Reversal | Sample trajectories backward | Play designed reverse swell |
| Final reveal | Lock final glyphs and launch surrounding shells | Trigger final impact and resolve music |

### std::speech

Add voices, speak, cancel, rate, pitch, language and completion events. Refresh the voice list when the browser supplies it. Let the user audition a voice and persist its stable identifier when available. Fall back to another English voice or captions. Never assume a deep voice exists on every operating system.

Browser speech synthesis is best effort. When precise timing is essential, accept local prerecorded clips and schedule them as audio. Drop stale spoken numbers instead of queuing them behind one another. Test unavailable voices, long utterances, offline devices and rapid seeking.

## 08 / Assets, exports and developer workflow

### Asset pipeline

Add project assets with stable IDs, relative paths, type, content hash, size, license metadata, preload priority and fallback. Support images, texture maps, glTF or GLB, fonts, audio, subtitles and shader sources. Resolve nested model textures and CSS URLs. Identify duplicate bytes by hash.

Offer three build profiles. Development favors source maps and hot reload. Distribution emits cacheable files and a manifest. Strict offline embeds all declared dependencies in one HTML file or fails with a list of external references. Reuse the existing HTML backend and test its limits with large assets.

A base64 payload adds roughly one third to binary size before compression. Report raw and embedded totals, largest assets and estimated decoded memory. Provide a folder export for projects too large to fit comfortably in one file.

### Studio additions

- A target picker with compiler identity, dependency probes and a clear indication of which executable is running.
- A live stage with pause, frame step, speed, seek, loop range, viewport presets and live versus preview status.
- A timeline for camera keys, beat markers, subtitles, audio cues and freeze intervals. Store edits in typed project data and preserve both views.
- A scene inspector for transforms, material parameters, particle counts, render passes, draw calls and GPU resource estimates.
- A diagnostics panel linking generated exceptions to the original source view. Keep the last successful preview when compilation fails.
- A profiler overlay for frame percentiles, long frames, audio scheduling misses, memory growth and WASM boundary traffic.

### Further language work

Prioritize typed buffers, enums and Result handling on the browser target, deterministic seeded random streams, vectors, matrices, quaternions and interpolation. Add cancellable asynchronous tasks, explicit resource lifetimes and module-level tests. Investigate workers, offscreen rendering, WebGPU compute and shader authoring only after the WebGL baseline has repeatable tests.

## 09 / MCP specification

Retain dyro_check, dyro_project, dyro_format, dyro_ir and dyro_run. Today dyro_project converts source views and dyro_run executes native code with a short limit. Give project builds and browser sessions separate tool names to avoid changing those contracts.

| Proposed tool | Main inputs | Required response |
| --- | --- | --- |
| dyro_capabilities | Optional project path | Version, ABI, targets, bindings, toolchain checks |
| dyro_check_project | Project, target, profile | Cross-file diagnostics and unsupported features |
| dyro_build | Project, target, profile, offline | Job ID, status, artifact IDs, sizes and warnings |
| dyro_job | Job ID and poll or cancel action | Progress, bounded log tail, terminal state |
| dyro_preview | Artifact ID, viewport, test clock | Session ID, ready state and page errors |
| dyro_control | Session, action, parameter | Current time, selected cue and resulting state |
| dyro_screenshot | Session, viewport, requested frame | Image resource, actual frame and timestamp |
| dyro_browser_diagnostics | Session, cursor, severity | Console, shader, audio and network failures |
| dyro_test | Project, named suite, seed | Assertions, failed cases and evidence IDs |
| dyro_profile | Session, sample window | Frame percentiles, audio drift and resource counts |
| dyro_close | Session ID | Released resources and cleanup outcome |

### Example request bodies

Each line below is the proposed arguments object for the operation named in its surrounding workflow. The artifact and session IDs are examples. The client must substitute IDs returned by the preceding tool.

~~~json
[
  {"project":".","target":"html","profile":"release","offline":true},
  {"artifact_id":"a17","viewport":{"width":1920,"height":1080},"clock":"virtual"},
  {"session":"s4","action":"seek_ms","value":35556},
  {"session":"s4","frame":"settled","viewport":{"width":1920,"height":1080}},
  {"session":"s4","cursor":0,"severity":"warning"},
  {"session":"s4"}
]
~~~

Use these in order with dyro_build, dyro_preview, dyro_control, dyro_screenshot, dyro_browser_diagnostics and dyro_close. Poll an asynchronous build to completion before preview. Define seek_ms as signed milliseconds relative to midnight. A settled screenshot waits for assets, the requested simulation state and a presented frame, then reports any timeout.

### Safety and reliability

Resolve paths against authorized project roots and reject escapes through links. Expose typed operations instead of arbitrary shell strings or page evaluation. Bind local preview servers to loopback, use isolated browser profiles and restrict network access by profile. Never reuse a personal signed-in browser for automated tests.

Give builds cancellation, timeouts, output size caps and cleanup. Keep opaque handles scoped to the requesting session. Avoid including environment secrets, cookies or full source trees in diagnostics. Close abandoned browsers and servers after a documented idle interval. Preserve artifacts requested for debugging.

## 10 / Midnight reference application

### Countdown phases

| Remaining time | Required behavior |
| --- | --- |
| Above 24 hours | Stable waiting scene with date and local timezone |
| Last 24 hours | Distinct hourly scene definitions with documented override precedence |
| Last hour | Ten-minute changes at 60, 50, 40, 30 and 20 minutes |
| Last ten minutes | A new scene at each minute from 10 through 1 |
| Last two minutes | Layer music and announcements over the active scene |
| Last minute | Add second-level intensity, camera keys and synchronized lighting |
| Final ten seconds | Ten individually authored effects, voice cues and impacts |
| Midnight | Reveal 2027 with bass, speech, crowd, city and reflected fireworks |
| First 30 seconds | Fireworks on all 54 beat positions in the half-open interval from 0 to 30 seconds |
| Extended ending | Gold burst, freeze, orbit, reversal, fly-through and final greeting |

Use the most specific applicable scene. Keep music, announcements and intensity as independent layers. A 24-hour schedule with overrides does not imply 24 fully visible hourly slots. Document exact boundaries and make every scene selectable in preview.

### Ten-second creative test sequence

| Second | Visual | Sound cue |
| --- | --- | --- |
| 10 | Skyline windows illuminate in a wave | Low pulse and spoken ten |
| 9 | Cyan rings race across the water | Stereo sweep |
| 8 | Vertical light columns rise between towers | Rising tonal hit |
| 7 | Camera banks through a drone corridor | Passing air |
| 6 | Gold embers trace the rooflines | Spark crackle |
| 5 | Five concentric shock waves expand | Five short impacts |
| 4 | Four launch fans cross above the bay | Rocket whistles |
| 3 | Three light ribbons spiral inward | Three spatial accents |
| 2 | Two bright arcs frame the skyline | Paired low hits |
| 1 | Sparks converge and the mix briefly falls quiet | Spoken one and a short intake |
| 0 | Citywide gold reveal and fireworks | Bass drop and Happy New Year |

These are suggested art directions, not existing compiler features. Provide a reduced-motion variant for each. Avoid rapid full-screen flashing. Prioritize intelligible speech and stable frame pacing over adding more layers.

### Reference finale timing

Use a versioned cue sheet. For compatibility with the earlier 108 BPM orbit design, beat 56 occurs at approximately 31.111 seconds, beat 72 at 40 seconds and beat 84 at 46.667 seconds. Test a full orbit from beats 56 to 72, then a fly-through and reverse formation from 72 to 84. Place the last impact at the actual reveal beat.

The simplified prototype uses 31, 39 and 46 seconds. Choose one canonical timeline during migration and derive all preview buttons, audio and visuals from it. The older 203-shell total is a regression fixture for that cue sheet. It is not a general requirement for every show.

## 11 / Verification and release criteria

### Automated tests

| ID | Fixture | Pass condition |
| --- | --- | --- |
| C01 | Match with successful and failed integer parsing | Correct output or explicit target error before emission |
| C02 | Parameter and state both named seconds | Correct binding or consistent shadowing error |
| C03 | Human to AI to Human conversion | Equivalent typed IR and observable behavior |
| C04 | Same project name in two folders | Concurrent builds use separate outputs |
| T01 | 3600001, 3600000, 600001, 600000, 10001, 10000, 1, 0 and -1 ms | Exactly one correct primary scene at each boundary |
| T02 | Page resumes 20 seconds after midnight | Correct phase with no repeated greeting backlog |
| T03 | Virtual seek backward, replay and return to live | No stale audio or duplicate callbacks |
| T04 | Browser timezone changes and wall clock jumps | Documented deadline policy and no duplicate live celebration |
| G01 | Freeze and orbit samples at 0, 25, 50, 75 and 100 percent | Frozen particle positions and a continuous full camera turn |
| G02 | Seeded forward and reverse sample | Position error within declared numeric tolerance |
| G03 | Missing WebGL, context loss and missing textures | Usable fallback, readable countdown and recovery |
| A01 | Blocked audio, missing voice and suspended context | Controls remain usable and captions remain available |
| A02 | 108 BPM test click track | 54 scheduled beats in the first 30 seconds |
| P01 | Clean offline HTML with networking disabled | No missing assets or external requests |
| P02 | Preview opened and closed 20 times | No retained sessions, listeners or growth in live resource counts |
| M01 | Cancel build, malformed request and invalid handle | Structured error and no leaked process |

### Suggested performance targets

Measure on named hardware and record browser version, viewport, pixel ratio, quality, seed and thermal conditions. Treat these as provisional targets until a baseline exists.

- Desktop standard quality at 1920 by 1080 should aim for a 95th percentile frame time no higher than 16.7 ms. Low quality should aim for 33.3 ms on a designated lower-end device.
- Target a 95th percentile absolute audio-to-visual offset under 50 ms on the reference system. Measure scheduled audio separately from captured output and exclude best-effort speech from a hard synchronization guarantee.
- Record median, p95, p99 and worst frame. Include first-load and warm runs, a 120-second buildup, the full finale and a 30-minute soak.
- Compare deterministic simulation state numerically. Use image tolerances for platform rendering differences. Manually review text legibility, spatial sound, camera continuity and motion comfort.
- Require live browser tests for release. Mocked DOM tests alone cannot validate shaders, audio output, focus, autoplay or fullscreen.

## 12 / Delivery backlog and ownership

The order below expresses dependencies. It is not a calendar estimate. Estimate each group after the first browser build and profiling run.

| Work item | Owner area | Deliverable and exit gate |
| --- | --- | --- |
| D01 | Compiler | Target validator, match and shadowing regressions pass |
| D02 | Tooling | Version and capability report agrees with a real HTML build |
| D03 | Runtime | Clock, frame callback, visibility, disposal and virtual time |
| D04 | Browser UI | Stable focus, incremental updates and keyboard interaction |
| D05 | Packaging | Clean one-command Midnight Studio export without private patches |
| D06 | MCP | Build, preview, control, screenshot, logs and close in CI |
| D07 | Language | Typed binding registry, errors, handles and cancellation |
| D08 | Media | Local assets, clip scheduling, audio buses and speech fallback |
| D09 | Graphics | Camera paths, materials, instancing and resource ownership |
| D10 | Graphics | GPU particles, reverse sampling, text formations and bloom |
| D11 | Studio | Timeline, live inspector, cue editing and profiling |
| D12 | Release | Offline cinematic reference show validated on the device matrix |

### Release gates

**Gate A — trustworthy builds.** Complete D01 and D02. Preserve existing CLI behavior, Orbit and both language views. Capture one failing browser fixture before implementing each fix.

**Gate B — Dyro-authored application.** Complete D03 through D06. Delete the need for frame-runtime.rs, link.ps1, cache edits and package.cjs from the sample. From a fresh checkout, a standard Dyro build should create the launchable app.

**Gate C — cinematic parity.** Complete D07 through D10. Show a textured skyline, reflected water, scheduled audio, particle text and a full orbit. Compare with the original reference at the same cue times. Document remaining visual differences.

**Gate D — creator workflow.** Complete D11 and D12. Use MCP to build, seek, inspect, test and export the project. Publish reproducible evidence, tier limits, known issues and migration notes.

### Source map for contributors

| Start here | Change |
| --- | --- |
| src/ast.rs, src/frontend, src/sema.rs, src/ir.rs | Lifecycle signatures, effects, symbol identity and both views |
| src/backend/wasm.rs | Target validation, frame scheduling, DOM output and bindings |
| src/media.rs, runtime/dyro-three.js, runtime/dyro-audio.js | Media registry, GPU resources and audio scheduling |
| src/backend/html.rs, src/manifest.rs, src/loader.rs | Asset graph, offline export and profile settings |
| src/main.rs, src/mcp.rs, src/studio.rs, src/lsp.rs | Capability reporting, jobs, previews and editor support |
| tests/media.rs, scripts/test-orbit.cjs, examples/projects/orbit | Compatibility and browser regression fixtures |
| DYRO_SPEC.md, MCP_SETUP.md, docs/targets.md, docs/media.md | Supported syntax, target matrix and installation instructions |

### First implementation brief

Start with a small project named clock_probe that displays the local time, accepts a preview jump and moves one mesh while a button stays focused. Run it in both source views. Add a test for an unsupported match and another for same-named state and parameters. Implement the target validator and frame lifecycle. Build through the official WASM and HTML paths. Verify it under a virtual clock, then migrate Midnight Studio.

Do not start by porting the entire city. A reliable clock, correct compilation and reproducible browser test will make every later media feature easier to verify.

## 13 / Review checklist

- Can a new user discover the actual installed compiler capabilities without reading the source?
- Can both Dyro views build the same application without handwritten browser glue?
- Does every unsupported browser feature produce a precise diagnostic?
- Can the app jump to any cue, replay it and return to live time without audio overlap?
- Does the export work offline with the network disabled?
- Can developers distinguish a timing failure from a shader failure or blocked audio?
- Can a lower-end device finish the countdown with readable text and working controls?
- Can MCP close every job, browser and preview server it opens?

**Evidence boundary.** This report is based on the inspected local Dyro source, configured MCP tool list, release help and Midnight project artifacts. Proposed interfaces are design sketches. Performance targets, visual parity and roadmap gates require implementation and measurement.
