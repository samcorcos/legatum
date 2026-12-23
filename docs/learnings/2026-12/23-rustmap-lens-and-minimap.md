# 2026-12-23: the Rust map's lens and minimap reuse the page's, and its yield clusters are painted once per set of yields

Issue 2684, the Rust map behind `?rustmap=1`.

- The minimap needed no new code: it reads and moves whichever map registers with `app/src/map/camera.ts`
  (`registerMapCamera`, then `notifyMapCamera` after each camera change). RustMap now registers as MapCanvas does,
  and the phone shell's world map sheet works through the same three functions.
- The Settle lens's sites are scored on the page (`useMapLens`, the core's `settlement_sites` through the engine), because
  the lens bar's top three and the site card need them there anyway. Scoring them again in the worker
  (`legatum_client::lens::settle_sites`, as the iPhone does) would cost a second scoring and could disagree with the bar.
  They go to the worker in their own `lens` message, sent only when the lens tiles change or Yields is toggled: the `turn` message is sent on
  every hover move and must stay small. The Yields tiles, by contrast, are cheap and come straight from the view, so the
  worker works them out itself (`legatum_client::lens::yield_tiles`) and the page only says Yields is on.
- `crates/render`'s overlay is rebuilt for every new zoom and every change of marks (a hover included). Drawing a
  yield icon per point would be thousands of quads painted again each time; instead each distinct set of four yields is
  painted once per zoom as one cluster (`Overlay::yield_clusters`, a few dozen sets on a whole map) and placed per tile.
  A fogged tile reuses the same painting at 0.7 alpha.
- Adding a minimap to the Rust map's wrapper puts a second `<canvas>` in it: tests that found the map with
  `querySelector('canvas')` must ask for `canvas.map-canvas`.
- The selected-unit panel was shorter on the Rust map only because no lens bar published `--lens-height` (Minimap.tsx and
  LensSwitcher.tsx set it), which `.game .left-dock` stands above (lenses.css) and falls back to 260 px without. With it
  in place both maps lay it out the same.
