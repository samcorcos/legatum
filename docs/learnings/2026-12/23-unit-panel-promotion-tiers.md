# The unit panel's tallest state is a promotion waiting

Date: 2026-12-23
Issue: #2675.

- **Cause:** from the second promotion the chosen perks take room of their own, and the third adds "Name unit". With both improvements blocked, the panel overflowed by up to about 170 px at 1000x600 and 70 px at 1440x900. The tour's Sparta units start at level 1, so it only pictured the first promotion waiting, never the second or third.
- **Fix:** short facts share a line (the owner with "Name unit", the level with the perks), Move and Auto-explore share a row, and in short windows the Improve heading gives way.
- **Still scrolled at 1000x600 after that change:** the Archer (at every tier), Sparta's land units at tier 3 (Retire), and a damaged unit. `23-unit-panel-shared-rows.md` covers the Archer and the damaged unit.
- **Running the tour in a cloud container:** see `16-phone-tour-browser-path.md`.
- **Advisor text:** two advisor steps named the Improve heading, which now hides in short windows while a promotion waits. Search the advisor for a heading's name before hiding it.
