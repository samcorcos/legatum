# Desktop map surface test

Refs #2353. This test keeps 2D as the only public setting. The opt-in build tests Landscape in the Rust renderer crate. Native clients still use its painted map. The design decision is in #2398. The Three.js study stays out of the game.

## Checks for the first integration

- Start a generated game and continue an existing late-game save in separate browser contexts. Visit without the test flag first. Verify the browser requests no optional renderer code or textures.
- With the internal test enabled, keep the existing map mounted through startup. Check panning, zoom, unit and city selection, a queued order, forecast, playback and a turn in both views. Compare picks and overlay targets at the same camera and viewport.
- Switch repeatedly, including during loading. Change seat and verify that old units, shadows and territory disappear before another frame. Check unseen and remembered tiles separately.
- Force import failure, unavailable WebGPU and device loss. The same game must keep responding in 2D. Check the built app under the hosted content security policy.
- Keep one map input. Review each new map feature for shared draw data and equivalent interaction. Art and timing checks on the playable map are required before exposure.

## Reproduce locally

Install the wasm32 target, wasm-pack and the web dependencies as usual, then run `LEGATUM_WEB_MAP=1 scripts/build-web.sh`. Open a desktop match in a browser with WebGPU and choose **Menu → Settings → Map view → 3D**, or start at `/?map3d=1`. Inspect `canvas.map-canvas` for `data-map-status="active"`. The browser saves a choice made in Settings; `?map3d=1` saves nothing. Returning to 2D cancels startup. A failed start or lost GPU returns the game to 2D until 3D is chosen again in Settings or the page is reloaded, and leaves the saved choice alone. The Map view row shows in a game only, not on the title screen.

For the hosted test, run `cd app && LEGATUM_WEB_MAP=1 npm run e2e:hosted -- mapSurface` on that build. It needs a working Chromium GPU adapter. Without the variable, the same file checks that an ordinary build holds no part of 3D and requests none.

For the dev server, run `scripts/build-wasm.sh`, `scripts/build-map-web.sh`, `scripts/build-map-web.sh --stage`, then `cd app && VITE_LEGATUM_MAP_PREVIEW=1 npm run dev`.

## Keeping 3D out of what players get

- The renderer's 3D code sits behind the `landscape` feature of `crates/render`. Only `crates/map-web` turns it on. Test it with `cargo test -p legatum-render --features landscape`; the ordinary lint and test commands skip it.
- `scripts/build-web.sh` leaves 3D out unless `LEGATUM_WEB_MAP=1`, and stops if a site built without it holds any 3D file. In such a build the setting, the saved choice and `?map3d=1` do nothing.
- `tools/release/app-dist.sh` always builds the installed apps without it. Phones never offer it.
- `scripts/build-map-web.sh` records digests of the engine and the 3D map together, and the web build refuses a missing or mixed pair. Vite names both renderer files by content, so an open tab keeps the pair it was built with.

The first pass replaces terrain only. Cities, pieces, marks and inputs stay on the existing map canvas. A filtered PlayerView is serialized on first draw and when its tile array, viewer or map dimensions change. Profile that transfer and mesh rebuild on dense turns before extending this test.

Two submitted frames may be outstanding. A busy queue holds the last matched terrain and overlay together until the next available animation frame. A new player view or resize uses the painted fallback immediately when the GPU is busy. The hosted suite delays completion notifications and checks both recovery and a stalled queue. Terrain buffers and the shadow map are reused only when the seat, dimensions and all explored terrain, rivers and visibility agree.

For observer recording, a pulse during capture also redraws the GPU ground. A previously presented WebGPU texture can be empty on the following tick. On perspective changes the recorder repaints the new authorized view before capture. Check the downloaded video when testing changes to these paths.
