# The native map draws the turn's marks itself (2026-12-21)

Phase 2a PR 3 (`plans/native-client.md`): `crates/render/src/overlay.rs`, `legatum_map_pick`, `legatum_map_focus`
and the bounded chunk swap.

- **The marks go under the pieces, as on the web.** The plan said "above chunks and pieces"; the web's `draw` paints
  reach, pending lines, route and selection before the units, so a unit stands on its own ring and roundels. The
  native layer order is chunks, flat mesh, marks, units and banners. One small difference remains: the native static
  layers are inside the chunks, so the reach wash covers the names, where the web letters them after the reach, so a
  name inside the reach is a little paler than on the web (not in the golden cases). Roads are under the reach on both
  since 2026-12-21 (issue 2322).
- **The selection ring sits on the tile centre, not yet on a lifted token.** Zoomed in, the web raises a token that
  a city banner would cover (`bannerLift`) and draws its selection mark on the raised token; the native pieces
  raise the token too (`pieces/layout.rs::banner_lift`), but the overlay does not know the lift yet, so the ring of
  a unit standing just under a banner is drawn up to 0.8 of a hex below its token. Still to do.
- **The session publishes, the map polls.** The session (`Session::marks`, from `legatum-client`'s reach and route
  preview and the pending orders) puts the marks in a thread-local keyed by game handle with a version that only
  moves when they change; the map compares the version once a frame. Taps never touch the `Game`
  (`taps_move_the_marks_and_never_the_game`), and new marks rebuild only the overlay's mesh and quads: no chunk is
  repainted or re-uploaded (`changing_the_marks_repaints_no_chunk`).
- **The golden page needs the engine stubbed.** `app/src/map/render.ts` imports the WASM package through
  `engineGame.ts`, and a fresh checkout has not built `app/src/wasm-pkg`. The marks page's Vite config resolves
  that import to an empty module, in the worker build too (`worker.plugins`), and appends
  `export { drawSelection }` to `render.ts` at build time so the shipped app keeps it private. A worktree with no
  `app/node_modules` cannot resolve `@fontsource` from its own `app/src`: link the main checkout's
  `node_modules` in for the build, and remove the link after.
- **Result:** on lavapipe, two cases (a tap preview at zoom 1.2, dpr 1; a confirmed three-turn route at zoom 0.8,
  dpr 2) match the web's drawing at a mean of 0.11 and 0.14 per 8x8 block (worst 7.6 and 18.1, the roundel
  lettering), with nothing drawn outside the web's marks.
- **Pick** is `Camera::hex_at`, the inverse of the camera then the core's pixel-to-hex; tested at 7 zooms, 3 pans
  and 576 tiles, at the centre and six points near each edge.
- **Chunk uploads are capped at 2 a frame.** The view take-in was already off the drawing thread (#2321); what was
  left on it was uploading every repainted chunk in one frame. A chunk over the cap keeps the older painting of
  the same place on screen until a later frame. Measured on lavapipe (debug build, software GPU, so only the ratio
  means anything): a frame with no new chunk 49 ms, 18 new chunks at once 146 ms, 2 a frame at worst 65 ms over 9
  frames (`chunk_uploads_are_bounded_per_frame`). The phone's numbers are PR 7's.
