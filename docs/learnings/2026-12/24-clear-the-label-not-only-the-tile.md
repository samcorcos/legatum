# Keep a map target's label clear of panels, not only its tile

Date: 2026-12-24
Issue: #2428.

- **Fault:** the fight queue's camera measured room in tiles. Zoomed out, a tile reaches 14 px from its middle and "Destroyed" about 33, so a panel cut the word off beside a fight that counted as clear.
- **Fix:** `queueCamera.ts::LABEL_ROOM` is a floor in screen px under the room in tiles.
- **Rule:** text on the map keeps its size when the map zooms out. Give a clearance around it a floor in px.
- **Also:** "the clear spot nearest the middle" can tie when a panel stands in the middle, and the first candidate won, even across the map. `visibleTilePoint` takes where the target is now (`from`) and lets it break near ties.
