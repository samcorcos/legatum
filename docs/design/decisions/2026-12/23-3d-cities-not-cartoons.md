# 3D cities must look as serious as the paintings (2026-12-23)

**Decision (user).** City art on the optional 3D map is active again; the pause earlier the same day is lifted. The current 3D
cities "look like cartoons", and "we explicitly don't want things that look like cartoons". They must match the visual
quality and seriousness of the painted cities, as real 3D rendering. Try three to five different strategies before
choosing one, rather than polishing the current one again.

**Why they read as cartoons.** Thun, turn 203, 2.4x, painted against 3D:

| Measure | Painted | 3D |
| --- | --- | --- |
| Median saturation | 0.28 | 0.39 |
| Fine detail (mean step between neighbouring pixels) | 23.0 | 14.4 |
| Bright end of the light range (90th percentile) | 181 | 154 |
| Colour | 80% warm brown and stone | Spread over brown, orange, yellow and green, with teal roofs |

The largest cause is the view. The 3D map shows the ground from straight above and shifts height up the screen, so
buildings face the player flat-on and walls read as a floor plan. The paintings turn each building about 45 degrees and
show two lit faces. Few large boxes with oversized windows, and weak contact shadow, add to it.

**What this changes.** `docs/design/city-art/README.md` direction A stays the reference. Issues #2353 and #2817.
