## 2026-12-27 — Cutting a finished town model into houses

`tools/art/town_lots.py` cuts each town pack into lots (a building with what leans on it, or a stand of trees), and
`crates/render/src/board/plan.rs` lays them out in each city. What went wrong on the way:

- A building is many separate shells (walls, roof, chimneys, a dome). Joining shells whose boxes touch also joins whole streets.
  Compare outlines on the ground, not boxes.
- Trees swell the box of the house beside them, and the house then stands far from its road. Measure a lot by its walls alone.
- The far copy of a pack is simplified on its own, so its shells don't match the near ones. Give each to the near thing that covers
  its middle. A lot the far copy lacks keeps its near mesh, so the limit for a far open town rose from 2,610 to 3,700 triangles.
- Largest first is not enough to keep a cathedral: a road drawn later evicts it, and by then no gap is large enough. The three
  greatest have places in reserve, but none that would push away more than an eighth of the houses. Making small houses move for a great one that has none left is a bad trade: it saved one in few
  towns, and in one hamlet it cost seven of twelve houses.
- To keep a town still when a road arrives, give every building its places before any road is known. Only six roads can ever come,
  so test each place against all six. Then let the real roads strike places out. Anything decided after the roads are known spreads:
  a displaced house that looks for a gap takes one that another would have had, and most of the town shifts. Laying the roads one at
  a time in a fixed order was no better. Test every set of roads (64) for each town by itself, and count apart what the road hits and
  what it does not: an average hid a town that moved 17 of its 18 houses.
- A town is built into one mesh when it changes. `Crowd` remembers a model's index range by its pack and first index, which are the
  same after a rebuild, so it must take the new range each frame. A picture drawn afresh never shows this fault.
- Paint, house clearance and bridges must all follow one line for a road (`plan::road`). A line straight to a square off the
  middle cut through the gate's masonry.
