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
- To keep a town still when a road arrives, lay out its heart as if there were no roads, then move only what stands in one.
  Avoiding roads from the start moved 80% of the houses for one new road. Now it is under half.
- A town is built into one mesh when it changes, so it draws in one call whatever the number of its houses.
