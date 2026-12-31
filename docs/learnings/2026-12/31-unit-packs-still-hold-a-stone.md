# Unit packs still hold a stone that is not drawn

Since #4521 the 3D map draws no stone under a unit, but every `unit-*` pack still has one: bone 0, 2.772 high. `rings::without_stone`
turns its triangles into points when the pack loads, and `board.rs` lowers the figure by the same height. Three things follow.

- **Heights measured in a pack are 2.772 too high on the map.** Take `STONE` off before using one, as `render.ts` does for the end of
  a gun barrel. Aircraft are the exception: they are not lowered, so their flights meet their resting height.
- **The bone alone does not name an aircraft's rod.** The rod shares bone 0 with parts of the aircraft, so it is found as every
  connected piece of mesh with a corner that hangs wholly on bone 0. Look in all four places of a corner's bones: the Biplane and the
  Fighter have that share in the second, and kept their rods until a review found it.
- **Only packs named `unit-` have a stone.** Land works and wonders have moving parts too, and running this on them crashed.
- **A finer copy (`unit-*-close`) has two stones in each level**, its own and that of the coarser copy it grows out of. Both go as the pack
  loads. `close_check.py` fails a pack that would leave a part of one.
