# A waived Alliance upkeep is said once, with its later price

Date: 2026-12-23
Issue: #2131.

- **Fault:** offers against an empire close to winning showed "Costs 1 Gold a turn" in red, right above "No upkeep for these Alliances for now". In the race panel at 1000x600 the first of those prices also sat on the scroll fold.
- **Fix:** when one War waives every offer's upkeep, the offers show no upkeep, and the note below ends "Later, each Alliance costs 1 Gold a turn." One upkeep fits all, because it depends only on your own cities. The Inca use no Gold and pay none, though the engine still sends a price for them (`DiplomaticAction.upkeep`), so the app checks for them.
- **The Alliance card, 700 to 960 px wide:** the narrow lane caps every card at 150 px in a 600 px window, so the Gold and upkeep were below a scroll with no hint. A treaty card with terms may now stand up to 260 px, and shares one frame for Gold and upkeep as short windows do.
- **When a media query is written for one window size, check the other axis.** The earlier fix for this card needed at least 961 px of width, so a narrower window of the same height missed it.
