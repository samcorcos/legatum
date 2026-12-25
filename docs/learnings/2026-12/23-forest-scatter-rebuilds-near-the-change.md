# The forest scatter only needs to rebuild near a changed tile

Date: 2026-12-23 (`app/src/map`).

- **Cause:** `buildForest` re-ran its whole-map scatter whenever fog lifted or a city was founded: 5 to 9 ms on the main
  thread on a 48x32 map, though most of the jitter grid falls on tiles that can hold no tree.
- **Fix:** it skips blocks of the grid with no wood or fringe, and given the previous `Forest` it redoes only tiles
  within three rows and columns of a change: `nearestTile` rounds to within one, and the wobble that picks a stand's
  type moves a point by at most one more. Trees, order and indices match a cold build (`forest.test.ts`).
- **Measured** (headless Chromium, M3 Max): a cold build 5.3 to 1.2 ms (turn 30) and 8.9 to 3.9 ms (turn 207); a 9-tile
  reveal 0.1 to 0.3 ms.
