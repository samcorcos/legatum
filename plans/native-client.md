# Native client plan

Decision: `docs/design/decisions/2026-12/20-native-client-plan.md`. Goal: the iPhone app plays smoothly for everyone,
Lockdown Mode included, at least as smoothly as the website; web and desktop share the same map code.

Each phase ships on its own and is tested before the next starts.

## Phase 1. The Rust map renderer (`crates/render`)

- Draws a `PlayerView` with wgpu: terrain, fog and unexplored land, rivers, borders, cities, units; a camera with
  pan and pinch zoom.
- Tested offscreen on Linux (lavapipe, a software Vulkan): geometry and camera unit tests, plus a real save
  rendered to an image and checked.
- Exit: `cargo run -p legatum-render --example render_save -- SAVE out.png` draws a recognisable map of any save.

## Phase 1b. The renderer on iPhone

- A native map screen in the current app: Rust draws into a Metal layer; the engine's own game supplies the view.
- Exit, on the maintainer's phone with Lockdown on, from TestFlight: a Standard late-game map pans and zooms at
  60 fps with no stutter.

## Phase 1c. The map painted as on the web

- The web map's land painter (`app/src/map/terrain.ts` `paintChunk`, default look) ported to Rust
  (`crates/render/src/terrain/`): water and coast, land colour and painted ground, relief, woods, rivers, glyphs,
  improvement pieces, towns and walls, fog, borders and the unexplored veil, in the web's 512 px chunks and levels.
  The GPU shows the chunks (`crates/render/src/chunks.rs`), painted on background threads. Done in #2306.
- The static layers the web draws over its chunks, painted into the same chunks after the land, in the web's order
  (`crates/render/src/terrain/overlay/`): natural wonders, improvement paintings, built wonders and their
  construction stages, roads, sea, range and region names, ruins and barbarian camps. Tested the same way against
  the web's own drawing of those layers (`crates/render/tests/overlays.rs`).
- Units and city banners (`crates/render/src/pieces/`): the painted miniatures with their owner ring, class
  roundel, era plaque, health, rank, fortify mark, order badges and stack count; class roundels zoomed out; the
  lettered banners raised as `cityBannerRise`, with population, glyph, capital star, Walls level, meters and damage
  bar; the seals and names zoomed out. Each is painted once on the CPU and drawn as a GPU sprite. Tested against the
  web map's canvas for the same save and camera (`crates/render/tests/pieces.rs`, `tools/render-golden/web-map.cjs`).
- Still to port from the web map: improvements, wonders and names stepping aside for banners (the overlay layers
  still use town covers only), resource medallions, wonders' name labels (Georgia, not shipped), the Yam Relay
  Station's rhumb lines and Sakoku's palisade, Egypt's Royal Tomb (its three stages and the finished painting;
  `app-dist.sh` must then also copy `construction/goal-*`); on units and banners, selection, pending orders, lenses and
  previews, siege rings and bars, veteran name ribbons, the strength cue, occupation padlocks, air wings, Rome's
  Colonia and Egypt's tomb seals and the Yam badge; and every animation.
- Tested against the web's own painting in headless Chromium: `crates/render/tests/terrain.rs` holds per-block
  colours of web-painted chunks; a chunk passes at mean difference ≤ 1 of 255 and no block over 8.
- Before the native map follows live turn changes: a changed PlayerView reaches `Chunks::update`, which takes the
  painter's write lock while a worker may hold its read lock through `paint_chunk` (seconds on the first dense
  chunk). Measure a refresh during that first paint and take the swap off the main thread; until then "the main thread
  never waits" holds for an unchanged view only (peer review of PR 2307).
- Exit: the native map looks like the web map at every zoom, and holds 60 fps while chunks paint.

## Phase 2. The native iPhone app

- SwiftUI screens around the Rust map, replacing the web view screen by screen: new game and setup, the turn loop
  (select, move, attack, found, end turn), city, research, diplomacy, reports, the Guide, settings, saves, online.
- Logic the web UI computes in TypeScript (forecasts, breakdowns) moves into Rust, shared with the web.
- Exit: a whole Standard game played on iPhone in Lockdown, no web view loaded, turn transitions under 1 s.

## Phase 3. Web and desktop use the Rust map

- The renderer compiled to WebAssembly (WebGPU, WebGL2 fallback) replaces the TypeScript map; React panels stay.
- Exit: the TypeScript map (`app/src/map/`) is deleted, the UI reviewer passes, frame times no worse than today.

## Later

Android: Kotlin screens around the same Rust map and engine.
