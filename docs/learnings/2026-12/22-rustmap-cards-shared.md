# 2026-12-22: both maps show the same cards, from one store

Issue 2613, the Rust map's inputs behind `?rustmap=1`.

- The hover, forecast and touch cards were JSX inside `MapCanvas.tsx`, fed by about forty values it worked out
  (`activePreview`, `pathInfo`, the battle preview, the Peace question). Rewriting them for the Rust map would have
  made two copies that drift. They now live in `app/src/map/MapCards.tsx`: `useMapPreview` works the values out,
  `MapCards` draws the cards, and both maps call them. The waiting tap and the open card moved from `MapCanvas`'s
  state into a zustand store (`app/src/map/mapTouch.ts`), so whichever map is drawn, the card reads one place.
- The Rust map's cards stand inside its wrapper, which owns the pointer listeners: a press on a card's button would
  otherwise start a map gesture and capture the pointer. The handlers act only when the target is the canvas or the
  wrapper itself.
- `legatum_client::map_tap` marks a shot previewed by a unit that fights only at range with mode `ranged`, while the
  TypeScript `tapOrder` keeps the player's mode (`normal`). `useMapPreview` matches a preview to the player's mode,
  so the Rust map stores the preview with the player's mode and keeps the worker's own copy beside it for the second
  tap (`RustMap.tsx`, `rustTap`).
- In the hosted e2e, a press that starts on the selected unit drags a route on both maps (`gestures.ts` `pathDrag`), so
  a test that pans by the pointer must clear the selection first. And after a touch card opens, the map may glide
  (the phone shell, or the card stepping aside), so a tile's screen point taken before it is stale: read it again.
- `scripts/build-rustmap.sh` takes `LEGATUM_WASM_NO_OPT=1` (wasm-pack `--no-opt`), as `scripts/build-wasm.sh` does,
  for machines where wasm-pack cannot fetch its own `wasm-opt`.
- Every pointer handler on the wrapper, `pointerup` and `pointercancel` included, must start with the same filter as
  `pointerdown`. Without it a finger lifted off a card button was taken as a map tap, and the ghost-click guard then
  swallowed the button's own click; and a `pointercancel` from scrolling inside the card closed the card.
