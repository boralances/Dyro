# Midnight Harbour

Open **Midnight-Harbour.html** in Chrome and choose **Preview flyby**. Show settings contains the two-minute flythrough, orbit, drone dive, sound levels, voice selection and midnight jump. Live mode follows the local calendar. On January 1 the previous midnight remains the target during the first hour, as in the supplied show.

## What was rebuilt

The [Human source](src/main.dyh) and [AI source](views/main.dya) describe the same timing engine. The new code selects the year, calculates countdown seconds, searches the scene schedule, chooses final-minute phases and hues, maps preview offsets, schedules announcements, maps beats, chooses fireworks, interpolates camera keyframes, choreographs the orbit and dive and sets cinematic bars and title visibility. The camera coordinates and show cue values come from the supplied Midnight project.

This is a hybrid port. The page markup and linker were written for this project. The original renderer, CSS, recorded media and much of the browser effects code were supplied alongside Midnight-Dyro.html in DyroMidnight.zip. The adapted browser-fx.js handles drawing, DOM updates, sound playback, speech synthesis and browser input. The renderer runs from renderer.bundle.js. Its editable source and Three.js license are included. No previous WebAssembly binary is required at build time.

## Build

Install Node, Rust and the wasm32-unknown-unknown Rust target. Use the included Windows compiler or set DYRO_BIN to your Dyro executable. From the project directory run the following commands.

```powershell
$env:DYRO_BIN = (Resolve-Path .\dyro.exe).Path
node build.cjs
node build.cjs --ai
```

Both produce Midnight-Harbour.html. After editing Human View, run `node build.cjs --sync` to replace the AI projection. The build verifies both views emit identical Rust. It uses Dyro's --emit-rs plus a local scalar export adapter and rustc to build WebAssembly. The standard Dyro HTML backend alone cannot express the supplied renderer and audio graph.

## Verification

Run `node verify.cjs "path/to/original/Midnight-Dyro.html" Midnight-Harbour.html` with playwright-core installed. Set CHROME_PATH if using a locally installed Chrome. The test fixes time, random seed and viewport, disables networking and compares five screenshots. It checks every countdown second from 0 to 90,000, the nine original WebAssembly exports, preview buttons, return to live, the sound toggle and the WebGL path. It does not listen to audio or certify mobile performance. Reload the output for normal live time.

The measured RGB score is 100 times one minus the mean absolute per-channel difference divided by 255. It measures sampled frames, not perceptual equivalence or the percentage of source written in Dyro. The verification folder in the distribution contains the captures and metrics.
