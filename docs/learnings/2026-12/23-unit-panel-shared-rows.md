# Unit panel in short windows: orders share rows

Date: 2026-12-23
Issue: #2675.

- **Measured at 1000x600 with a promotion waiting and all Iron in use:** the Archer was 44 px too tall at tiers 1 and 2. At tier 3 the Spearman was 54 px over, the Horseman 89 and the Archer 104.
- **Fix:** Ranged Attack joins Move and Auto-explore on one row (32 px), and a damaged land unit's Fortify, Heal and Skip share one row. The Archer now fits at tiers 1 and 2, and so does a damaged Spearman.
- **Three buttons in 296 px need `white-space: nowrap` and `repeat(3, auto)` columns.** With `1fr auto auto` the Move button was drawn over Auto-explore; with wrapping allowed, "Ranged Attack" broke onto two lines while Auto-explore kept spare room. The tour now checks that the row's buttons are whole and apart.
- **A blocked Ranged Attack keeps its own row** (embarked, or in closed foreign territory), because its reason needs the width.
- **Still scrolls at 1000x600:** tier 3 for Sparta's land units, which `stillScrolls` in `e2e/tour/unit-panel.spec.ts` lists. A blocked Retire takes 66 px (the button and "Build an Agoge first…"). Leaving it out would not be enough for the Horseman (23 px over) or the Archer (6 px). Not pictured, and likely still scrolling: a unit in a city, short of supply or in a campaign.
- **A doubled label:** the engine's Siege reasons can start with "Siege: " ("Siege: needs 160 Gold"), and the panel added its own bold "Siege: " in front. The panel now leaves such a reason as it is.
