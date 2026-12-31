## 2026-12-31: What made a 3D town look rich from close by (#4454)

- **Geometry did it, not finer paint.** At 4.8x the old houses were boxes of about 40 triangles. Painting them at a higher resolution
  still gave flat boxes. Real openings, beam ends, parapets, stairs and things standing on the roofs carry the finish, because each one
  throws its own shadow.
- **A planner repeats itself.** In a large city one shrine stood 30 times and one flat-roofed house 22 times. At play zoom nobody sees it.
  Close up it is the first thing seen. The close pack holds other shapes of the repeated houses, and all keep the outline of the first.
- **Shade is stored per corner, so a flat roof with corners only inside its parapet comes out dark all over.** Add a ring of corners a
  little in from the edge (`floor()` in `close_kit.py`).
- **A time-based fade stands still where the clock is stopped.** The shared picture scripts stop the clock. The rise of the small things
  therefore also moves a small fixed amount with each picture drawn.
- **Hand-made scenes for `tests/board.rs` carry a land format number.** With an old number the renderer draws no picture and says little
  about why. Copy the number from `packets.rs`.
