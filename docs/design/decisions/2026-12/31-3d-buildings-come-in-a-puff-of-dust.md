# On the 3D map, a finished building appears behind a puff of dust (2026-12-31)

**Decision (maintainer).** New buildings on the 3D map no longer slide up out of the ground. A short puff of dust covers the spot, and when it clears, the finished building stands there. The maintainer was asked whether to replace the slide this way or keep it, and said yes to replacing it (issue #4619).

**Why.** The 3D map is a real place (principle 8 of the [Principles of Design](../../principles-of-design.md)): things never appear or change shape without a visible cause. Real buildings do not come up out of the soil. The slide (#3672) was built before that principle was written down.

**What it covers.** New land improvements, founded towns, the added houses of a town that grows, wonders and each stage of their building. How it works is in `plans/tabletop.md`.
