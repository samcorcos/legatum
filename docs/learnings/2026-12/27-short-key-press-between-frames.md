# A short key press can fall between two frames (2026-12-27, #3396)

The map moved for a held arrow key only inside an animation frame, and letting go cancelled that frame. A press that began
and ended with no frame between moved nothing, in 2D and 3D alike. On a slow hosted runner that failed the 3D check "tile
edges, keys, lenses and the minimap answer the same in 2D and 3D" on three branches, two of them without the fog of war (jobs 161024456021, 161031249109, 161040802611).

- A key let go before any frame saw it still moves the map (`MapCanvas.tsx`, `up`): one step at once on the flat map or
  with animations off (`fresh`). On the 3D table with animations on (since #3512), the next frame moves it for as long as
  the key was held, and at least `SHORT_PRESS_MS`.
- To see the fault every time, press the key with no delay. Slowing the processor doesn't show it, because that delays the
  key's release too.
- Two checkouts that share one `CARGO_TARGET_DIR` can hand each other's 3D map to `build-map-web.sh`. Give each its own, or
  the comparison tests one build twice.
