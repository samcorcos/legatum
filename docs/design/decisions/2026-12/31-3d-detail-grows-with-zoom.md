# Units gain much more detail as the player zooms in (2026-12-31)

**Decision (user).** Looking at the new resting poses, he said units such as the chariot "look really good at play size, but
the further you zoom in, the more the lack of quality becomes apparent". He asked for "different levels of quality that automatically
adjust based on the zoom level": the simpler models when zoomed out, "because it keeps performance, and you can see them just fine", and
"much, much more detail than we have today at the zoomed in levels".

He also asked for models to load as they become relevant: "You don't need to load future era models into the game."

**What it means (lead).**
- A unit keeps its light copies for play zoom. A separate, much finer close-up pack is fetched when the player zooms in, never at game
  start. The change of copies must not be visible: see [no visible change of model](31-3d-detail-grows-without-a-jump.md).
- Close-up work is judged at 2.4x and 4.8x zoom. It must not look worse at 1.25x.
- The renderer already requests models for units on the map and can fetch each known town's next size and next age in advance. Natural
  wonders and land works each come in one pack. We plan to split them.

**Why.** The finest models in 43 of 51 unit packs have 5,000 to 7,000 triangles. More detail may cost speed or download size when the
improvement is visible and stays within the [speed limits](../../../ops/loops/3d-units.md).

**Issue:** #4543. The same approach is planned for towns (#4454).
