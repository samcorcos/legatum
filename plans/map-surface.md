# Desktop map surface test

Refs #2353. The 3D map is now a tabletop: `plans/tabletop.md` is its plan. This page keeps how to build and test the browser half. The design decision is in #2398. The Three.js study stays out of the game.

## Checks for the first integration

- Start a generated game and continue an existing late-game save in separate browser contexts. Visit with 2D chosen. Verify the browser requests no optional renderer code or textures.
- With 3D chosen, keep the existing map mounted through startup. Check panning, zoom, unit and city selection, a queued order, forecast, playback and a turn in both views. Compare picks and overlay targets at the same camera and viewport.
- Switch repeatedly, including during loading. Change seat and verify that old units, shadows and territory disappear before another frame. Check unseen and remembered tiles separately.
- Force import failure, unavailable WebGPU and device loss. The same game must keep responding in 2D. Check the built app under the hosted content security policy.
- Keep one map input. Review each new map feature for shared draw data and equivalent interaction. Art and timing checks on the playable map are required for each new feature.

## Reproduce locally

Install the wasm32 target, wasm-pack and the web dependencies as usual, then run `LEGATUM_WEB_MAP=1 scripts/build-web.sh`. Open a desktop match in a browser with WebGPU: it starts in 3D unless 2D is chosen under **Menu → Settings → Map view**, and `/?map3d=1` starts in 3D whatever is chosen. Inspect `canvas.map-canvas` for `data-map-status="active"`. The browser saves a choice made in Settings; `?map3d=1` saves nothing. Returning to 2D cancels startup. A failed start or lost GPU returns the game to 2D until 3D is chosen again in Settings or the page is reloaded, and leaves the saved choice alone. The Map view row shows in Settings, on the title screen too.

For the hosted test, run `cd app && LEGATUM_WEB_MAP=1 npm run e2e:hosted -- mapSurface` on that build. It needs a working Chromium GPU adapter. Without the variable, the same file checks that an ordinary build holds no part of 3D and requests none.

For the dev server, run `scripts/build-wasm.sh`, `scripts/build-map-web.sh`, `scripts/build-map-web.sh --stage`, then `cd app && VITE_LEGATUM_MAP_PREVIEW=1 npm run dev`.

The models are in `assets/tabletop/`, one folder a pack. `scripts/build-map-web.sh --stage` copies them to `app/public/map-gpu/board/`, where the page asks for them; an ordinary build deletes that folder. A model that isn't there, or hasn't arrived yet, is replaced by its 2D painting standing on the board: towns, wonders, land works and units. The woods are painted once their models have failed to load. A model that fails to load is asked for again after 2, 8, 30 and 120 seconds, and whenever the browser comes back online or the page is shown again.

## Which builds hold it

- The table (`board`, `view`) and the rest of the renderer's 3D code sit behind the `landscape` feature of `crates/render`. Only `crates/map-web` turns it on. Test it with `cargo test -p legatum-render --features landscape`; the ordinary lint and test commands skip it.
- The live site holds it: `LEGATUM_WEB_MAP: 1` in `.github/workflows/deploy-web.yml`. With 0 there, the next deploy's newest version has 2D alone; open tabs and the earlier builds the site still serves keep 3D. The page asks for nothing of 3D while the player has 2D chosen.
- `scripts/build-web.sh` leaves 3D out unless `LEGATUM_WEB_MAP=1`, and stops if a site built without it holds any 3D file. In such a build the setting, the saved choice and `?map3d=1` do nothing.
- `tools/release/app-dist.sh` always builds the desktop app with it, so the app carries the renderer and every model and starts in 3D with no connection.
- `scripts/build-map-web.sh` records digests of the engine and the 3D map together, and the web build refuses a missing or mixed pair. Vite names both renderer files by content, so an open tab keeps the pair it was built with.

The renderer draws the land and everything solid on it. Flat marks (borders, routes, ranges, sea names) are drawn on one page that lies on the land (`tablePage.ts`); badges, plates and other upright marks stay on the map canvas above. The view is sent once a turn, and the units' places every frame. `view.ts` is the only module that turns world places into screen places and back.

Two submitted frames may be outstanding. A busy queue holds the last matched terrain and overlay together until the next available animation frame. The hosted suite delays completion notifications and checks both recovery and a stalled queue.

For observer recording, a pulse during capture also redraws the GPU ground. A previously presented WebGPU texture can be empty on the following tick. On perspective changes the recorder repaints the new authorized view before capture. Check the downloaded video when testing changes to these paths.
