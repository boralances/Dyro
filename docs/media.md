# Three.js, Web Audio and Unreal Engine

Dyro has two paths for interactive projects. The browser target hosts a Three.js canvas and a Web Audio graph next to a reactive Dyro view. The Unreal target generates a native Win64 gameplay library and Blueprint nodes. Unreal renders the scene and plays audio in that workflow. It does not run the browser APIs.

See [GPU shaders, particles and scheduled audio](gpu.md) for Nova and the extended media API.

## Orbit in the browser

![Orbit running in Chrome](assets/orbit.png)

[Human source](../examples/projects/orbit/src/main.dyh) · [AI source](../examples/projects/orbit/views/main.dya)

Use a recent browser with WebGL 2 and Web Audio. Building from source requires the [WASM toolchain](targets.md). With the new dyro binary on PATH, run these commands in PowerShell.

```powershell
dyro new my_orbit --template orbit --view dyh
Set-Location my_orbit
dyro build
python -m http.server 8080 --directory dist --bind 127.0.0.1
```

Open http://127.0.0.1:8080/ and choose **Start with sound**. Select a shape to replace the mesh and hear a short UI sound. Drag to rotate, scroll to zoom and double-click to reset the drag and zoom. Use Spin, Wireframe or Mute to change the presentation. Stop the local server with Ctrl+C. A static HTTP server is required for ES modules and WebAssembly.

In browser Studio select **Orbit / Three.js + Web Audio** and use **Preview Web**. The CLI builds include local JavaScript modules and the Three.js license. The app has no CDN dependency. Serve its entire output folder together. Browser Studio itself uses a hosted editor.

### Calling the renderer

Import std::three in the entry file with `import std::three` or `use std::three;`. Use !dom functions. A persistent canvas named dyro-stage sits outside the reactive root. Input events update the scene without recreating the renderer. An empty scene is expected until the first mesh call.

| Function in std::three | Arguments, in order |
| --- | --- |
| mesh | ref str id, ref str shape, ref str color, own float size |
| position | ref str id, own float x, own float y, own float z |
| rotation | ref str id, own float x, own float y, own float z in radians |
| spin | ref str id, own float x, own float y, own float z in radians per second |
| camera | own float x, own float y, own float z, looking at the origin |
| wireframe | ref str id, own bool enabled |
| pause | own bool paused |
| remove | ref str id |
| clear | no arguments |

Shapes are box, sphere, crystal, torus, knot, cone and plane. Use CSS hex colors such as #64f4d1. Reusing an ID replaces its geometry and material and resets its local transforms. Unknown names produce browser console warnings. The camera starts at (0, 0, 6). Use distinct IDs for multiple objects. Automatic spin respects reduced motion at startup and can be enabled explicitly. Drag rotates the group independently.

### Web Audio

Import std::audio in the entry file. Calls are !dom. Start audio from a button press so the browser can grant playback. The audio module can be used without Three.js. One context is shared between sounds.

| Function in std::audio | Arguments |
| --- | --- |
| tone | own float frequency in Hz, own float seconds, own float gain, own float pan |
| volume | own float master gain |
| mute | own bool muted |
| stop | no arguments |

Use gain from 0 to 1 and pan from −1 (left) to 1 (right). Master gain defaults to 0.6. The runtime bounds frequency to 20–16000 Hz and duration to 0.02–5 seconds. At most twelve voices can play simultaneously. Each sound has a short attack and exponential decay. Mute and hiding the tab stop active sounds.

```dya
use std::three;
use std::audio;

fn show() -> void !dom {
  std::three::mesh(ref "demo", ref "box", ref "#64f4d1", own 1.0);
  std::three::spin(ref "demo", own 0.2, own 0.6, own 0.0);
  std::audio::tone(own 380.0, own 0.1, own 0.15, own 0.0);
}

view app() !dom {
  el button(on_click=show) { text("Show cube"); }
}
```

## Unreal Engine 5 • Windows x64

[Gameplay example](../examples/unreal/gameplay.dyh) · [AI source](../examples/unreal/gameplay.dya)

Install Rust with the x64 MSVC toolchain and the C++ toolchain required by your Unreal installation. Use a C++ Unreal project. Keep the editor closed when replacing the generated plugin.

```powershell
dyro new gameplay --template unreal
Set-Location gameplay
dyro build
```

Or run `dyro build examples/unreal/gameplay.dyh --target unreal -o DyroBridge` from the repository root. Copy the entire generated DyroBridge folder to your project's Plugins directory. Rebuild the project's Development Editor target. Confirm Dyro Bridge is enabled in Plugins. In a Blueprint graph search under **Dyro** for the generated pure functions.

| Example | Pins | Expected result |
| --- | --- | --- |
| damage_after_armor | 42, 12 | 30 |
| can_dash | 25.0, true | true |
| blend_speed | 4.0, 8.0, 0.25 | 5.0 |

Each top-level non-test function except main becomes a BlueprintPure node. Inputs use own or ref and pass scalar values across the boundary. Supported types are int (int64), float (double) and bool. Use distinct ASCII names ignoring case. Avoid generic functions, mutable references, strings, lists, void results, state, async, foreign declarations and sibling modules. Keep engine objects, state changes and audiovisual playback in Unreal. The generator exports the logic you call from Blueprints.

The native DLL lives in ThirdParty/Win64. The generated Build.cs stages it as a NonUFS runtime dependency. The module loads it at startup and releases it at shutdown. An unavailable symbol or a caught Rust panic logs an error and returns zero or false. Treat the generated directory as replaceable. Keep your original Dyro files elsewhere. Rebuild after signature changes and reconnect affected Blueprint pins.

### Verification

For C++ consumers, add `DyroBridge` to module dependencies and include `"DyroBridge/DyroLibrary.h"`. Call `UDyroLibrary::Dyro_damage_after_armor(42, 12)` after plugin startup.

- Run `cargo test --test media` for both representations, ownership, effect checks and target boundaries.
- Run `python scripts/test-unreal.py DyroBridge` for ten ABI checks on the sample functions. This test runs the DLL without the editor.
- With playwright-core and its Chromium browser installed, run `node scripts/test-orbit.cjs path/to/dist`. The test checks rendering, switching shapes, Web Audio oscillator creation and mute. It does not record speaker output.

The JavaScript runtime is in runtime/. Three.js 0.180.0 is bundled as the unmodified minified ES modules in vendor/three with its [MIT license](../vendor/three/LICENSE).
