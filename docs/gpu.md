# Nova · shaders, GPU particles and Web Audio

![Nova running in Chrome](assets/nova.png)

[Human View](../examples/projects/nova/src/main.dyh) · [AI View](../examples/projects/nova/views/main.dya)

Open Nova.html in a recent WebGL 2 browser. Click **Burst** for sound, press **B** to repeat, drag to turn the scene and use the wheel to zoom. Pause holds time. Reverse changes the direction in which the application samples the trajectories. Fullscreen requires a browser gesture.

## Build

With the [web toolchain](targets.md) installed and the new compiler on PATH, run these commands from the repository root.

```powershell
dyro check examples/projects/nova/src/main.dyh --target html --json
dyro build examples/projects/nova/src/main.dyh --target html -o Nova.html
dyro build examples/projects/nova/views/main.dya --target wasm -o dist
```

The app has no project-specific JavaScript or GLSL. The compiler translates pure Dyro math to GLSL for the browser. The standard browser runtime supplies Three.js, WebGL, the animation loop, event listeners and Web Audio. Both .dyh and .dya use the same registry. Browser media operations have the !dom effect. String arguments use ref and scalar inputs use own in AI View.

## A minimal animated surface

```dyro
import std::math
import std::three

fn shader_bands(u: float, v: float, seconds: float, amount: float) -> float:
    wave = std::math::sin(v * 30.0 + seconds + u * 6.28)
    return 0.5 + amount * wave

fn on_start():
    std::three::mesh("orb", "sphere", "#091224", 1.0)
    std::three::shade("orb", "shader_bands", "#071125", "#7ceaff")

fn on_frame(now: int, elapsed: float, dt: float) -> bool:
    std::three::sample("orb", elapsed / 1000.0, 0.5)
    return false

view app():
    text("Drag the sphere")
```

The four parameters are positional. For a surface they represent the two UV coordinates followed by sample time and amount. The return value blends two colors after clamping to 0–1. The compiler accepts four immutable float inputs, immutable float bindings, numeric literals, parentheses, negation, addition, subtraction, multiplication, division and the std::math functions sin, cos, floor, ceil, abs, sqrt, min, max and pow. Finish with a single float return. Use literal names beginning with shader_. WEB007 reports invalid shader references or bodies. Avoid division by zero or invalid math domains. GPU precision is 32-bit float. Host calculations are 64-bit.

### Three.js

| std::three operation | Use |
| --- | --- |
| particles(id, count, seed, color, size) | Allocate 1–200,000 points per field. Count and seed are int. Size is float in framebuffer pixels. |
| trajectory(id, shaderX, shaderY, shaderZ) | Override the default field with three shader functions. The first two parameters are stable per-particle random numbers in [0,1). Return one local-space coordinate per function. |
| shade(id, shader, low, high) | Replace the material of an existing mesh with a Dyro fragment function. |
| sample(id, seconds, amount) | Update two uniforms. Decreasing time reverses deterministic motion. Holding both values freezes it if transforms also stay fixed. |
| lens(fov, roll) | Set vertical FOV in degrees and roll in radians. |
| look_at(x, y, z) | Aim the camera. Use camera(x,y,z) to move it. |
| material(id, metalness, roughness, glow) | Set a standard material's surface and emission before applying custom shading. |
| available() | Return whether the WebGL 2 renderer has a usable context. |

Allocate meshes and particle buffers once, normally in on_start. A mesh can also use the plane shape. Modify uniforms and transforms in on_frame, then return false when the UI is unchanged. Call remove(id) or clear() when finished. The default pause flag affects built-in spin. To stop shader motion, hold your own sample time as Nova does.

### Web Audio

Start with unlock() from a click. Use load(id, base64) with raw base64 audio content, without a data URL prefix. Decode completes asynchronously. Poll ready(id) before playing. A failed decode logs a warning and leaves ready false. To encode a local audio effect in PowerShell use `[Convert]::ToBase64String([IO.File]::ReadAllBytes("impact.wav"))`. Nova embeds a short generated noise effect. There is no runtime network fetch.

```dyro
fn trigger():
    if std::audio::ready("impact"):
        std::audio::bus("fx", 0.8)
        start = std::audio::clock() + 0.05
        std::audio::play("impact", "fx", start, 0.0, 0.6, -0.25, false)
```

Use clock() for audio-context seconds. play takes clip ID, bus ID, absolute start time, offset in seconds, gain, stereo pan and loop flag. A past start plays immediately. bus sets gain. level reads a bus's RMS level before the master gain. cancel(id) stops scheduled and active instances. release(id) also drops decoded data. mute(true), stop(), hiding the tab and virtual clock changes stop current sounds. Up to 48 clip IDs, 32 buses and 48 combined active or scheduled sources are supported. The existing tone operation stops accepting new voices at 12 active sources. load limits input to 24 million base64 characters per clip. Use small clips because decoded PCM consumes additional memory.

speak(words, rate) uses browser speech synthesis when available. Voices, permissions and offline support depend on the device. Supply visible captions. This API does not provide sample-accurate speech timing.

### Browser input

Import std::web. pointer_x() and pointer_y() return normalized viewport coordinates. key_down("KeyB") polls a physical keyboard code. reduced_motion() reports the OS preference. fullscreen(true) requests fullscreen and fullscreen(false) exits. title(value) changes the tab title.

## Verification and scope

Run `node scripts/test-nova.cjs Nova.html` with playwright-core and Chromium installed. Set PLAYWRIGHT_CORE and CHROME_PATH for non-default locations. The test checks linked WebGL programs, point draw counts, visible changes, pointer and keyboard events, scheduled buffer starts, mute and disposal. It does not measure speaker output.

For four-channel shaders, reflected water, custom textures, multipass bloom and GPU feedback, follow the [Tide walkthrough](../examples/projects/tide/README.md). The shader subset still excludes arbitrary GLSL and general compute dispatch.
