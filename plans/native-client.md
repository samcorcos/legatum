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
