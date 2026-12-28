## 2026-12-27 — Cutting a finished town model into houses

`tools/art/town_lots.py` cuts each town pack into lots (a building with what leans on it, or a stand of trees), and
`crates/render/src/board/plan.rs` lays them out in each city. What went wrong on the way:

- A building is many separate shells (walls, roof, chimneys, a dome). Joining shells whose boxes touch also joins whole streets.
  Compare outlines on the ground, not boxes.
- Trees swell the box of the house beside them, and the house then stands far from its road. Measure a lot by its walls alone.
- The far copy of a pack is simplified on its own, so its shells don't match the near ones. Give each to the near thing that covers
  its middle. A lot the far copy lacks keeps its near mesh, so the limit for a far open town rose from 2,610 to 3,700 triangles.
- Largest first is not enough to keep a cathedral: a road drawn later evicts it, and by then no gap is large enough. Where a road
  could come through the greatest building, it looks for a second place before anything else is built. In a small ring there is
  often none.
- To keep a town still when a road arrives, give every building and tree its places before any road is known, and never let two
  share ground. Only six roads can ever come, so test each place against all six; the real roads then only strike places out. Every
  softer rule failed on some hex: houses that look for a gap after the road, small houses that make room for a great one, houses on
  ground a great one keeps for later. Each lets one change set off another. With ground of its own for each, the test can ask for
  exactly zero changes outside the road, over every set of roads.
- A town is built into one mesh when it changes. `Crowd` remembers a model's index range by its pack and first index, which are the
  same after a rebuild, so it must take the new range each frame. A picture drawn afresh never shows this fault.
- Paint, house clearance and bridges must all follow one line for a road (`plan::road`). A line straight to a square off the
  middle cut through the gate's masonry.
