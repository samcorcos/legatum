## 2026-12-31: Zooming out from the 3D map into a flat map, as one map that changes shape

An experiment on `claude/empire-zoom-transition` (`?empirezoom=1`, off by default). What made it look smooth, and what did not:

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
