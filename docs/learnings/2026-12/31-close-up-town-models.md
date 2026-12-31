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
- **The board draws both sides of every face.** A thin cloth made of two faces back to back lies in one place twice, and the dark
  underside can win. One face does. Faces that look straight down are never seen, so `close_kit.py` leaves them out.
- **A pack file may have at most 2 MB (`hygiene` gate), and most of the first one was repeats.** The same awnings, yards and palms
  were stored under many names. `pack.py` now keeps models that are the same to the last byte once. With corners shared on round shapes,
  the file went from 3.2 MB to 2.0 MB and looks the same.
- **To swap a coarse model for a fine one without a visible moment, keep the coarse one drawn and start the fine one inside it.** Two
  meshes made apart never have quite the same silhouette, so changing one for the other always shows. A fine corner that starts just
  under the coarse surface shows nothing, whatever its shape (`out_of_light.py`). Its paint and light must follow later than its place, or
  a wall in the same plane as the old one changes shade in the one frame in which it comes through.
- **The owner's colour lies over the ground of a town too.** Close up it turned trodden earth back into something like grass.
