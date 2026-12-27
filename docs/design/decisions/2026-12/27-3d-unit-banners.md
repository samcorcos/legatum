# Units on the 3D map carry one small banner (2026-12-27)

**Feedback (user).** Over a unit stood a round class mark, a black rank patch on its left, a red order disc on its right and a boxed health
bar: "there are 3 overlapping things and a health bar. the symbols are confusing and they look kind of ugly and not sophisticated". He
suggested trying several alternatives and picking the best one. Issue #3445.

**Decision (lead).** One object, a standard like the ones armies carried (`app/src/map/unitStandard.ts`):

- The pole is the health bar: a plain dark line at full health, a filled bar once the unit is hurt, red when it will be lost this turn.
- The cloth is in the empire's color with one symbol, the unit's own icon. The old mark showed only the class, so an upgraded Archer or
  Spearman kept the same picture, and the user took that for an error (2026-12-27). The people's emblem close up was tried and dropped for
  the same reason: the icon over a unit says what the unit is, and an upgrade must change it.
- Rank is stitched in gold under the symbol, with the same chevrons and bars as on the unit's page.
- A soldier's cloth is swallow-tailed, a civilian's is cut straight, and a barbarian's is dark with a red hem.
- A small cloth on the left holds a padlock while a rule holds the unit, or the laurel of a veteran who can found Colonia Victrix.
- An order hangs beside it on a smaller pale cloth. Red is only for trouble: an order that will fail, a disband, a unit that will be lost
  or one short of supply. Before, every order given this turn was red.

**Tried and dropped.** A flat tablet with everything in a row was too wide for a group of units. A medallion with health as its ring hid
whose unit it was. A shield was close, but rank and health had no natural place on it.

**Unchanged.** The 2D map and the native map keep their own unit marks.
