# Desktop map surface test

Refs #2353. This test keeps 2D as the only public setting. The opt-in build tests Landscape in the Rust renderer crate. Native clients still use its painted map. The design decision is in #2398. The Three.js study stays out of the game.

## Checks for the first integration

- Start a generated game and continue an existing late-game save in separate browser contexts. Visit without the test flag first. Verify the browser requests no optional renderer code or textures.
- With the internal test enabled, keep the existing map mounted through startup. Check panning, zoom, unit and city selection, a queued order, forecast, playback and a turn in both views. Compare picks and overlay targets at the same camera and viewport.
- Switch repeatedly, including during loading. Change seat and verify that old units, shadows and territory disappear before another frame. Check unseen and remembered tiles separately.
- Force import failure, unavailable WebGPU and device loss. The same game must keep responding in 2D. Check the built app under the hosted content security policy.
- Keep one map input. Review each new map feature for shared draw data and equivalent interaction. Art and timing checks on the playable map are required before exposure.

## Reproduce locally

Build the engine and install the web dependencies as usual. With the wasm32 target and wasm-pack installed, run `scripts/build-map-web.sh` at the repository root, then start the web app. Open `/?map3d=1` in a WebGPU browser and start or continue a game. Inspect `canvas.map-canvas` for `data-map-status="active"`. The optional build uses the playtest profile. Its generated files stay under the ignored `app/public/map-gpu/` directory and are included in local web builds until removed.

For the hosted test, run `scripts/build-web.sh --skip-wasm` after both WASM packages exist, then `cd app && LEGATUM_MAP_GPU=1 npm run e2e:hosted -- mapSurface`. This requires a working Chromium GPU adapter. Without the optional package the two 2D network tests still run. The ordinary autosave smoke test also checks requests through a reload.

## Private desktop Settings

Run `VITE_LEGATUM_MAP_PREVIEW=1 scripts/build-web.sh --skip-wasm` with both packages present. Open a desktop match and choose **Menu → Settings → Map view → 3D**. The browser saves this choice locally. Returning to 2D cancels startup. A failed start or lost GPU returns the game to 2D and clears the 3D preference. Run `cd app && VITE_LEGATUM_MAP_PREVIEW=1 LEGATUM_MAP_GPU=1 npm run e2e:hosted -- mapSurface` to exercise the control. An ordinary build omits the control and ignores the stored choice.

The first pass replaces terrain only. Cities, pieces, marks and inputs stay on the existing map canvas. A filtered PlayerView is serialized on first draw and when its tile array, viewer or map dimensions change. Profile that transfer and mesh rebuild on dense turns before extending this test.

Two submitted frames may be outstanding. A busy queue holds the last matched terrain and overlay together until the next available animation frame. A new player view or resize uses the painted fallback immediately when the GPU is busy. The hosted suite delays completion notifications and checks both recovery and a stalled queue. Terrain buffers and the shadow map are reused only when the seat, dimensions and all explored terrain, rivers and visibility agree.

For observer recording, a pulse during capture also redraws the GPU ground. A previously presented WebGPU texture can be empty on the following tick. On perspective changes the recorder repaints the new authorized view before capture. Check the downloaded video when testing changes to these paths.
