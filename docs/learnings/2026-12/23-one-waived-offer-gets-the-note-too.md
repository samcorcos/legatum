# One waived Alliance offer gets the "No upkeep for now" note too

Date: 2026-12-23
Issue: #2131.

- **Fault:** with one Alliance offer whose upkeep a War waives, the coalition strip, the near-victory alarm and the War plate said "Costs 3 Gold a turn (none for now: one of you is at War with the Romans)": a price, then its denial, in red. The note that #2776 added only covered two or more offers.
- **Fix:** the note now covers one offer as well (`waiverNote` in `app/src/rivalWin.ts`, renamed from `sharedWaiver`): "No upkeep for now: one of you is at War with the Romans. Later, the Alliance costs 3 Gold a turn." The offer itself shows no upkeep. When only some of several offers are waived, each still keeps its own line.
- **Lists of empires:** a team of two is already named "the Swiss and the Indians", so `andList` puts a comma before its own "and" when any name holds one: "the Swiss and the Indians, and the Celts".
- **Not fixed:** the strip still scrolls in the race panel at 1000x600. The panel shows about 120 px under the leader's row and the strip needs about 230 px, so it needs a layout choice, not a trim.
- **Screenshots of the race panel:** its Diplomacy foot is fixed over the scrolling list, so `scrollIntoViewIfNeeded` can leave the target under the foot. Scroll it to the centre for a picture.
