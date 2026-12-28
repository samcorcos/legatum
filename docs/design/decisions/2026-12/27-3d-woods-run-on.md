# A wood on the 3D map runs on under a border (2026-12-27)

**Decision (playtest feedback, issue #3440).** Land cover on the 3D map runs across the sides that hexes share, and has an edge only where the
land changes. Where a border crosses a wood, the wood comes right up to the border's line on both sides, as low undergrowth of the same kinds of trees.

**Why.** Trees near a border were removed so that its line shows. That also left bare ground beside the line, and one wood looked
like two.

**How it behaves.**
- The bare ground is as wide as the line and no wider. Nothing hides the line in the normal view, from any side.
- Undergrowth stands only where wood lies on both sides of the border. A wood that ends at a border keeps its ragged edge.
- Glades stay, and so do the clearings for roads, rivers, towns, works and ruins.
- Land the player does not know counts as no wood.
- Undergrowth goes into the fog of war with its ground, as trees do.

**Tried and dropped.** Letting full trees lean in over the line closed the strip, but hid most of the border from some sides.

The 2D map does not change.
