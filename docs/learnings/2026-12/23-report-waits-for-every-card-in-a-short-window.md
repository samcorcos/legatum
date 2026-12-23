# In a short window the turn report waits for every story card

Date: 2026-12-23
Issue: #2535.

- **Fault:** the first story card of a turn holds the turn report back, but a second one shared the window with it. At 1000x600 a "city taken" card left the report about 100 px: its heading and a cut-off row of tabs, with no line to read.
- **Measured:** the first report line starts about 206 px below the report's top edge. With a "city taken" card up, no whole line fits at 600, 700, 768 or 800 px tall. At 900 px several do. Heights between were not measured.
- **Fix:** up to 800 px tall, `TurnReport` stays closed while any story card is up, as it already did for the first, and opens when the cards end. The unit panel and minimap stay in place until then.
- **Also fixed:** pressing **Turn report** (or L, under a card that waits for the player or while your fights play before the first card) while the story held the report back cancelled the report unseen, at any size, because the toggle saw `reportOpen` already on. Now it always asks for the report: timed cards end and it opens; fights and a card that waits for the player stay, and the report opens when the story lets it (`MomentLane.tsx`, `asksForHeldReport`).
- **Dead end:** hiding the report in CSS (`.game:has(.moment-card) .report`). `.game` is also the phone's root, and from 700 to 960 px wide `.game:has(.report)` hides the unit panel and the minimap, so an invisible report would leave that column empty.
- **Tests:** happy-dom's default window is 768 px tall and it answers `matchMedia`, so a component test about the report beside a card has to say which height it means.
