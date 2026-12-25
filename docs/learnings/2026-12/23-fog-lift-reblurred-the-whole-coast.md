# Lifting any fog re-blurred the whole map's coastline

Date: 2026-12-23 (`app/src/map`).

- **Cause:** `TerrainCache.rebuildFields` resampled and blurred the land field of the entire map whenever one tile was
  revealed. On a 48x32 map that was about 20 of the 28 ms `TerrainCache.update` took, on the main thread, in the frame a
  turn landed.
- **Fix:** `noise.ts::updateCoastField` compares each tile's land value with the last build and redoes only the
  rectangle around the tiles that changed. A blur's result depends on inputs up to one kernel radius away, so the
  patch reads two radii out and keeps one; the values stay bit-identical to a full rebuild (`coastField.test.ts`).
- **Measured** (one 9-tile reveal, headless Chromium, M3 Max): 28 to 7.5 ms at turn 30, 35 to 15 ms at turn 207.
- Reveals of land beside land change nothing and now cost nothing here: an unexplored tile already counts as what its
  explored neighbours mostly are (`landValue`).
