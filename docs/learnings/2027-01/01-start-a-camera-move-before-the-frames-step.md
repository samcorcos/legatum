# A camera move that starts inside the frame loop must start before the frame's step

2027-01-01, the zoom to the Empire map (`?empirezoom=1`), `app/src/map/MapCanvas.tsx`.

One notch of the wheel stood still for one frame about 60 ms in, and the next frame moved about twice as far. Films with a
made-up clock showed it, but the fault was in the game.

- **Cause:** starting any move through the camera driver (`enterZoom`, `enterGlide`) first stops the one before it, and that puts
  the camera back to the last frame the player saw. From an event this is harmless, because the next frame steps on from there.
  `settleEmpire` did it inside the frame loop, after `zoomTable` had moved the camera, so that frame was drawn where the last one was.
- **Fix:** start the new move before the step of the same frame.
- **Test:** `MapCanvas.table.test.ts` turns the wheel one notch and checks every frame. It fails with the old order.
- **Finding one in a film:** compare the mean change from each frame to the next. A standstill is one value near 0 between two that
  move. A check for jumps alone misses it in one of the two films.
