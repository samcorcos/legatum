# The Empire view opens in the Industrial Age

2027-01-02, [#5368](https://github.com/samcorcos/legatum/issues/5368). Updates [the Medieval Age unlock](../2027-01/01-empire-view-opens-in-the-medieval-age.md).

**Decided by the maintainer:** move the Empire view unlock from the Medieval Age (`world_age = 3`) to the **Industrial Age** (`world_age = 5`, roughly turns 120–150).

**Why:** at turn 93–94 (around 1400 AD, after settling finishes), play is still tactical rather than empire-level management. The Industrial Age is where the shift to grand strategy actually begins: the first five cities may join provinces, Industrial missions score only while held on the map, industrial supply chains and depleting mines make active world-market trading matter, and armies grow large enough that individual-unit micromanagement becomes tedious.

Before the Industrial Age begins, Cities, Army, Trade and Diplomacy remain available in the side panel beside the close map (`app/src/map/empirePanelShown.ts`), so delaying the Empire view never locks players out of trading or diplomacy.
