# Neighbouring farms on the 3D map are one stretch of farmland (2026-12-27)

**Decision (playtest feedback, issue #3439).** Land cover on the 3D map runs across the sides that hexes share, and has an edge only where the
land changes. Farms side by side are one patchwork of fields, with hedges, crop rows and ditches running on from hex to hex. The field colours
are a little calmer than before.

**Why.** Seen from the sky, farmland does not stop at a grid. A strip of grass along every shared side made farms look like game tiles.

**How it behaves.**
- The plots lie on one grid for the whole map, askew to the hexes, so no two farms look alike and nothing repeats from hex to hex.
- Farmland ends on a soft, uneven line before any other land, and before land the player does not know.
- A plot is watered or dry as a whole, by the farm nearest its middle. Watered farms are greener and show their ditches, with fewer hedges.
- A pillaged farm is burnt on its own hex only, and still belongs to the stretch.
- Hedges stop at roads, at rivers and at a border's line. The fields themselves run on under a border.

**Tried and dropped.** Plots as wide as they are long looked like the coat of a giraffe. Much greyer crops no longer looked like farmland from the
opening zoom.

The 2D map does not change.
