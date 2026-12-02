# An unpainted wonder's seal is placed around the unit counter, not inside the hex (2026-12-01)

A 16 px icon needs a ring of about 10 px, which does not fit in the strip between a unit's counter (a painted miniature,
about ±0.4 hex across, −0.75 to +0.85 hex down) and the hex edge. The seal (`landmarks.ts`, `markCentre`) is placed the
way resource medallions are: just outside the counter, reaching a little into the neighbour, at one of seven places
(right, left under the owner roundel, above the head, beside the order badge, lower right, lower left, beside the
roundel). Lessons:

- The miniature's era plaque hangs to about +0.85 hex, so "below the counter" lands in the next row; there is no bottom place.
- A counter behind a city banner rises (`bannerLift`), so the seal's places follow it up, using the same rule at the reference zoom.
- Resource medallions may take their top, side or stacked slot depending on banners and units, so all three count as covers.
- Labels are about 0.7 em per capital in Georgia semibold; "ALEXANDRIA LIBRARY" at 8 px is three hexes wide, so a label is hidden whenever no place is clear (the tile card names the work).
- In a crowd (a city ringed by improved farms) every place is covered, and a least-covered fallback that weighs all
  overlap alike slid the seal half under the city banner. Banner and town overlap now outweighs everything else, and the
  seals draw in their own pass after the resource medallions (`drawLandmarkSeals`), so a seal leaning over a farm stays whole.
