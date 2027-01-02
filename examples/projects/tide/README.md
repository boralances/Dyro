# Tide / An interactive light study

A procedural planet hangs over a mirrored sea. Choose **Solstice**, **Nebula** or **Glacier** to change the palette, surface grain and orbit. Drag to rotate the scene, scroll to zoom and double-click the sky to restore the camera. **Reset** restarts the simulation. The scene starts paused when the operating system requests reduced motion.

## Open the showcase

Double-click **Tide.html** in the showcase bundle. The page includes the runtime, shaders and WebAssembly. It needs WebGL 2 and works offline. The first build from source needs Rust, the wasm32-unknown-unknown target and the matching wasm-bindgen CLI.

From the folder containing this README and dyro.toml, run the following with dyro on PATH.

```powershell
dyro check src/main.dyh --target html --json
dyro check views/main.dya --target html --json
dyro build -o Tide.html
```

In VS Code, open this folder and select [src/main.dyh](src/main.dyh). Press Ctrl+Alt+V to explore its AI projection. Ctrl+Alt+P builds a development page. Use **Dyro: Export HTML** to share a standalone copy.

## How the scene works

| Stage | Implementation |
| --- | --- |
| Sky and planet | The four inputs to `shader_horizon` and `shader_marble` are UV, time and a control value. Each returns four linear RGBA channels. `bake` renders them into named textures. Replacing a name updates every material using it. |
| Surface | `paint` passes four more inputs to `shader_solar` from the sampled texture. Change `tile` to repeat the surface without rebaking. |
| Reflection | `water` uses a mirrored camera and a clipped scene pass. `sample` drives ripple time and intensity. The runtime supports one planar water surface. |
| Fireflies | `shader_drift` reads each particle's previous position and brightness. `step` writes its next state into the other floating-point buffer. No per-frame CPU readback is needed. Devices without floating-point targets use analytic animation. |
| Bloom | Bright pixels are extracted at half resolution, blurred horizontally and vertically twice, then composited with the scene. Set strength to zero to release the bloom targets. |

### Use a custom image

Pass a base64 PNG, JPEG or WebP data URL to `std::three::texture("stone", image)`. Loading is asynchronous. Check `texture_ready("stone")` before relying on the pixels. Click a preset to restore the procedural map. `drop_texture` releases the map. Baked dimensions are limited to 2,048 pixels per side.

### Change a shader

Edit the return channels in `shader_marble`. Keep the result a literal list of four float expressions. Shader functions must be pure and use immutable float inputs and intermediates. The compiler lowers supported math to GLSL. WEB007 reports invalid contracts. Compare the [AI source](views/main.dya) for explicit ownership and effects.

To regenerate the AI copy after editing the Human source, run `dyro convert src/main.dyh -o views/main.dya`. This overwrites the generated copy.
