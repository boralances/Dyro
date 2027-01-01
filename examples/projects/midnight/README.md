# Midnight Studio

A local New Year countdown for January 1, 2027. The show uses 168 crystal meshes, three rings and the original synthesized cues. Open the exported file, choose **Enable sound**, then **Final 10 seconds**, **2 min show** or **Orbit**. After the event, live mode opens on the final greeting.

Build from this directory with `dyro build`. Open `index.html` locally. For AI View use `dyro build views/main.dya --target html -o midnight-ai.html`. Both use the standard browser runtime. No application-specific JavaScript, manual linking or edits to Cargo caches are required.

The live clock follows local civil time, including changes to the browser time zone. Preview uses a relative offset. Seeking and returning to live stop existing sounds. Crossings use ceiling division for positive seconds. The final second ends at zero. The camera orbit starts 31 seconds after midnight, rewind at 39 seconds and the greeting at 46 seconds.

This migration preserves the supplied prototype. It has no city, water shader, recorded soundtrack or speech. The scene samples the current beat per frame and may skip audio cues under load.
