# Unit panel in short windows: orders share rows

Date: 2026-12-23
Issue: #2675.

- **Measured at 1000x600 with a promotion waiting and all Iron in use:** the Archer was 44 px too tall at tiers 1 and 2. At tier 3 the Spearman was 54 px over, the Horseman 89 and the Archer 104.
- **Fix:** Ranged Attack joins Move and Auto-explore on one row (32 px), and a damaged land unit's Fortify, Heal and Skip share one row. The Archer now fits at tiers 1 and 2, and so does a damaged Spearman.
- **The resting row has no slack:** 46 + 111 + 121 px and two 4 px gaps are exactly the 286 px there is. A grid with `nowrap` then drew "Cancel targeting", "Stop auto-explore" and the active "✓ Ranged Attack" over their neighbours or past the panel. The row is a wrapping flex row instead: at rest it is one row, and a longer label sends the last button to a row of its own. In those passing states the panel scrolls again (46 to 64 px with a promotion waiting).
- **Test every label a squeezed row can show**, not only the resting ones: the tour clicks Move, Ranged Attack and Auto-explore and checks the row each time.
- **Touch keeps its own row:** `touch.css` lets the idle orders wrap with their ⓘ buttons, so the one-row rule is for `pointer: fine` only.
- **A blocked Ranged Attack keeps its own row** (embarked, or in closed foreign territory), because its reason needs the width.
- **Still scrolls at 1000x600:** tier 3 for Sparta's land units, which `stillScrolls` in `e2e/tour/unit-panel.spec.ts` lists. A blocked Retire takes 66 px (the button and "Build an Agoge first…"). Leaving it out would not be enough for the Horseman (23 px over) or the Archer (6 px). A damaged Archer still scrolls by 46 px at tier 1 (seen in review, not in the tour). Not pictured, and likely still scrolling: a unit in a city, short of supply or in a campaign.
- **A doubled label:** the engine's Iron-shortage reasons for Siege start with "Siege: " ("Siege: needs 1 Iron: you have none yet. …", `rules/siege.rs::check_with_supply`), and the panel added its own bold "Siege: " in front. The panel now leaves such a reason as it is.
