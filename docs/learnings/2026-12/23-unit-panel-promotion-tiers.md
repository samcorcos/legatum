# The unit panel's tallest state is a promotion waiting

Date: 2026-12-23
Issue: #2675.

- **Cause:** from the second promotion the chosen perks take room of their own, and the third adds "Name unit". With both improvements blocked, the panel overflowed by up to about 170 px at 1000x600 and 70 px at 1440x900. The tour's Sparta units start at level 1, so it only pictured the first promotion waiting, never the second or third.
- **Fix:** short facts share a line (the owner with "Name unit", the level with the perks), Move and Auto-explore share a row, and in short windows the Improve heading gives way.
- **Still scrolls at 1000x600:** the Archer (at every tier) and Sparta's land units at tier 3 (Retire), which `stillScrolls` in `e2e/tour/unit-panel.spec.ts` lists. States the tour does not picture scroll too: with a promotion waiting, a unit that is damaged, in a city, short of supply or in a campaign. A damaged, named Spartan veteran in a city also scrolls at 1440x900.
- **Next cut, if wanted:** Fortify, Heal and Skip on one row would save about 35 px for a damaged unit.
- **Running the tour in a cloud container:** see `16-phone-tour-browser-path.md`.
- **Advisor text:** two advisor steps named the Improve heading, which now hides in short windows while a promotion waits. Search the advisor for a heading's name before hiding it.
