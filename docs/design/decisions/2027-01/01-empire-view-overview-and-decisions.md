# The Empire view's side panel, and which view each decision opens in (2027-01-01)

Steps 2 and 4 of #4798. It carries out [zoom out to run the empire](../2026-12/31-zoom-out-to-the-empire-view.md), behind the same switch (`?empirezoom=1`, off by default).

**Decided by the maintainer:** the layout, from a prototype he tried on 2026-12-31 ("overall this is great!"), and that Return goes to "the next decision I need to make", in whichever view that is.

**The panel**

- It shows only sections that work. Overview is the first. Cities, Army, Trade and Diplomacy get a button when they are built, and until then their windows open from where they do today.
- The Victory race stays at the top of it: every met empire's portrait and VP in one row, the leader's number on a dark ground. A portrait opens Diplomacy with that empire, as it does today, and Ledger opens the full race, as it does in the Tactical view.
- Overview holds what This Turn holds and the missions that can begin, then Gold and materials. A row of materials opens what the top bar's material opens, with Buy and Sell, and says how much is missing ("8 short"). This Turn is not drawn a second time over it. The turn button keeps its place.
- At 1000x600 Gold and every material show without scrolling on an ordinary turn. With nine materials, a city under attack or an online countdown comes first, and the last materials are a short scroll away. With seven or more materials in a short window, where the Gold comes from is in its hover, and a mission already under way shows only when it needs something.

**Where a decision opens**

| Decision | View |
| --- | --- |
| A unit or an aircraft, a promotion, a city under attack, a broken order of a unit | The close map, by the agreed movement |
| A city's production, a governor's question, research, free technologies, an offer, a broken order of a city | The view that is open |

- Once a city needs a tile picked (a wonder, a tile to buy), the close map opens at that city.
- No camera move the game makes by itself opens the Empire view. The player opens it, with the zoom or the button.
- Return, Shift+Return, "End turn anyway" and the rows of the panel all use the same list, `pendingDecisions` in `app/src/turnFlow.ts`.

**Chosen by the agent, open to his correction**

- Units, cities and promotions each take one row with their number ("6 units need orders"). Return still goes through them one at a time.
- A row of materials shows what is free to spend after this turn's orders, what comes in each turn, this turn's trades, and what you will have next turn.
- On touch the panel keeps two turn buttons, the next decision and "Ready anyway". The Tactical view's second pair repeats them and is left out. "Next decision" there also steps on to less urgent decisions, and the rows of Overview do that here.
- A player who is out, or who only watches, can look through other eyes from the Empire view. The map then shows all the land those eyes know, and doesn't go to that empire's capital. Nobody there is "You": each land carries its empire's name.
