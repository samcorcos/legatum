## 2026-12-22: The banner went missing just as its city was hit

- On the native map a city's banner vanished at its first blow. Pieces are painted off the drawing thread, and the last
  painting of the same piece stands in until the new one is back. The stand-in was looked up by everything but size and
  bar value, so gaining a bar, losing the Walls, or a new turn's meters and population found none, and nothing was drawn.
- Every golden test and offscreen frame looked right, because they paint before returning. Only the simulator's pictures
  of the app showed it. `crates/render/tests/pieces.rs` now has a test with background painting on; it needs no GPU.
- The same pictures showed a flat map with no fight at two sizes: the tour's fixed wait ended before the paintings were
  in. The app had the same gap: a turn ended that early held its report back for fights nobody could see. Such a turn's
  fights now count as played.
