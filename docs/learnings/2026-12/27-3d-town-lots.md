## 2026-12-27 — Cutting a finished town model into houses

`tools/art/town_lots.py` cuts each town pack into lots (a building with what leans on it, or a stand of trees), and
`crates/render/src/board/plan.rs` lays them out in each city. What went wrong on the way:

- A building is many separate shells (walls, roof, chimneys, a dome). Joining shells whose boxes touch also joins whole streets.
  Compare outlines on the ground, not boxes.
- Trees swell the box of the house beside them, and the house then stands far from its road. Measure a lot by its walls alone.
- The far copy of a pack is simplified on its own, so its shells don't match the near ones. Give each to the near thing that covers
  its middle. A lot the far copy lacks keeps its near mesh, so a far town can cost up to 3,700 triangles (it was 2,900).
- Largest first is not enough to keep a cathedral: a road drawn later evicts it, and by then no gap is large enough. Small houses
  now make room for the three greatest.
- To keep a town still when a road arrives, lay it out as if there were no roads, then move only what stands in one. Three things made
  whole towns shift anyway: houses that chose their road by what others had left, houses that moved into the gaps the
  first ones left, and great buildings placed where a road comes later. Test every town by itself: an average hid one that moved 17
  of its 18 houses.
- A town is built into one mesh when it changes. `Crowd` remembers a model's index range by its pack and first index, which are the
  same after a rebuild, so it must take the new range each frame. A picture drawn afresh never shows this fault.
- Paint, house clearance and bridges must all follow one line for a road (`plan::road`). A line straight to a square off the
  middle cut through the gate's masonry.
