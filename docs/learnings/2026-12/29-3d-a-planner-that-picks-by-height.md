# A planner that picks the nearest height always picks the same house (2026-12-29)

`plan/grid.rs` picks a building near the height a block wants. Houses, gardens and parks were asked for at height 0, so "nearest" was
always the one lowest model: every house of a late city was alike. Every test passed, and the artists' previews hid it, because
they came from a Python copy of the planner that did not have the slip.

- Judge variety on pictures from the real planner, three cities of one size beside each other, before believing a preview.
- Three neighbouring cities with one landmark can be chance (one in nine with three landmarks). Count the dice over a few hundred hexes
  before changing them.
- A plot is wide enough to sink into a slope: it stands as high as the highest land under it, and its feet reach down.
