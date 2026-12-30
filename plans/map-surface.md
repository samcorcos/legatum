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
- `tools/release/app-dist.sh` always builds the desktop app without it.
- `scripts/build-map-web.sh` records digests of the engine and the 3D map together, and the web build refuses a missing or mixed pair. Vite names both renderer files by content, so an open tab keeps the pair it was built with.

The renderer draws the land and everything solid on it. Flat marks (borders, routes, ranges, sea names) are drawn on one page that lies on the land (`tablePage.ts`); badges, plates and other upright marks stay on the map canvas above. The view is sent once a turn, and the units' places every frame. `view.ts` is the only module that turns world places into screen places and back.

Two submitted frames may be outstanding. A busy queue holds the last matched terrain and overlay together until the next available animation frame. The hosted suite delays completion notifications and checks both recovery and a stalled queue.

For observer recording, a pulse during capture also redraws the GPU ground. A previously presented WebGPU texture can be empty on the following tick. On perspective changes the recorder repaints the new authorized view before capture. Check the downloaded video when testing changes to these paths.

## The painted map behind `?rustmap=1`

`crates/painted-map-web` draws the 2D map with `crates/render` on an `OffscreenCanvas`, in a worker (`app/src/rustmap/`) that takes the place of `MapCanvas` (issue 2375). It is a test. Its goal is to replace the TypeScript map (`app/src/map/`), with the same look and frame times no worse.

- **Build:** `scripts/build-rustmap.sh` makes the package (`app/src/rustmap-pkg`, git-ignored). CI and the deploy do not build it, and without it the flag shows the ordinary map. Without the flag the page downloads nothing of it.
- **Backends:** WebGPU, or WebGL2 where there is none; `?rustmap=webgl2` forces WebGL2. Checked on WebGL2 only.
- **Fallback to the ordinary map:** its files do not arrive (two minutes), its worker is silent for 20 seconds before the first whole picture, the canvas keeps refusing frames, or the browser takes the graphics device away.
- **One seat's view:** the worker gets the seat's filtered `PlayerView`. A new seat, game or observer perspective gets a new worker, so nothing painted for one player can show to the next.
- **Input and marks:** what a tap does and the marks drawn come from `legatum_client` (`map_tap`, `marks`, `air`, `lens`, `route`), so the route drawn is the route ordered. The page carries out the answer with the ordinary map's commands, works out the tile pickers and Settle sites, and draws the shared cards (`app/src/map/MapCards.tsx`), minimap, lens bar and compass.
- **Checks:** `app/e2e-hosted/rustmap.spec.ts` under the hosted security headers, run by hand; `crates/render/tests/` holds the painting to the web's own (`tools/render-golden/`); `tools/perf/rustmap-frames.cjs` times it against the TypeScript map. There are no valid frame times yet.

Not yet:

- Marks: the pips at a route's Shift stops, ranged mode's wash, the mark on a tile no route reaches, a route's risk mark, the faded route and red cue of a unit city fire will destroy, the armed Ping's ghost ring and the siege ring's breathing.
- Animation: the last turn's fights are not played.
- Lenses: Settle and Yields do not fade the terrain art, and their badges and icons do not keep clear of panels, units, towns or medallions.
- Input: a Safari trackpad pinch.
- Camera: the opening view ignores the panels around the map. Names and medallions shrink a little between chunk levels.
- Forecast cards plan with `path.ts`, so a card can disagree with the drawn route after a War declared this turn or a queued promotion's extra move.
- Painting on a second worker, so a chunk painted while the map moves does not hold up a frame.
- Building it in CI and the deploy, with its crates in the third-party notices.
