## 2026-12-28 — Keep wider interception caption positions for the top edge (#2428)

- At the top edge the two rows can clamp to the same height. A wider pair after both rows cleared the aircraft in the 144-direction, 72 px radius fixture. Offering it everywhere still broke the existing interior zoom test. As the radius shrank from 72 to 46 px, a caption moved from 2.2 radii aside to 3.2. Offer the extra pair only when the upper row reaches the top margin.
- To reproduce the crowded corner at 1440×900 and 0.4×, include the nearby damage figure even before it shows. Without it the caption can move below the city seals. With it the caption grazes the reserved area above Waypost Seven by 2.92 px and the name stays readable.
