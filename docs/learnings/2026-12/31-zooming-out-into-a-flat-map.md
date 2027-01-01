## 2026-12-31: Zooming out from the 3D map into a flat map, as one map that changes shape

The zoom to the Empire map (`?empirezoom=1`, off by default, #4798). What made it look smooth, and what did not:

- **Work everything out from one share of the zoom.** Lean, relief, paper, symbols, names and the side panel are overlapping parts of one number
  between 0 and 1 (`app/src/map/empireStages.ts`). It can stop or turn back anywhere, because no stage has its own clock.
- **Both ends must be relative to the window and the known land.** The change ends where the known land fits, and begins 1.6 times closer in, but never
  closer than zoom 0.7. A fixed beginning would leave a 1000x600 window in the middle of the change at a zoom players use.
- **Keep the thing the eye follows, and dissolve what is round it.** A city's number and name must start on exactly the pixels where its sign shows
  them. When they were a few pixels off, every name read as doubled. A sign of a city out of sight has no number, so its name starts elsewhere.
- **The hover card was the most jarring thing in the film, not the map.** It follows a tile that moves, so it hopped from side to side during the zoom.
  It now stays away until the zoom has stopped and the pointer moves.
- **Repainting the borders during a zoom costs a slow frame and changes their thickness.** The marks page is painted again at every 1.25 times of zoom.
  One page of the whole map, painted at the middle zoom, serves the whole change (`app/src/map/tablePage.ts`).
- **Film with a clock turned by hand.** `performance.now` and `requestAnimationFrame` step by a 60th of a second for each saved picture, so that a slow
  machine shows the real motion. Comparing the mean brightness of neighbouring frames then finds pops at once. Speed needs a separate run in real time.
- **The range must not move under a map that stands still.** The zoom at which the land fits depends on the map's heading, the window and what is
  explored, so a turn just outside the change started it. `rangeFor` in `app/src/map/empire.ts` keeps a 3D map a 3D map and holds the range while
  the change is under way; only an Empire map at rest is fitted again.
- **A move that takes over from another needs its speed.** Pressing the other button in the middle of the change stopped the map dead for a frame,
  because a timed move starts from rest. `Zooming.cross` adds the old speed and lets it die away, never past either end.
