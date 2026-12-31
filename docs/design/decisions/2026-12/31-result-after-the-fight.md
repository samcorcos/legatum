# 2026-12-31: The map and the unit's panel wait for the fight (#4453)

**Decision.** While a turn plays back, these values stay as they were before the turn until their own fight has played:
- On the 2D map, as on the 3D map (`map/playedBoard.ts`): a city's owner, banner, health and Walls, and who owns the land around it. The land waits for its city even when the city falls out of sight, and for observers too. Orders given meanwhile don't end the wait.
- On a unit's panel: its health and its battle record, until that unit's own last blow.

These don't wait:
- The fight strip names the outcome while the fight plays ("Lost Aarau to the Mongols"). The turn report and the This Turn list are complete at once.
- Orders, forecasts and every button on the panel use the new state from the first moment. A hurt unit's Heal button and the line under it can show while the panel still gives its old health.

With map animations off or reduced motion nothing waits.

**Why.** A city that fell this turn already had its captor's banner and stripes while the arrows that took it were in the air. This applies `16-engagement-queue.md` (a fight is always shown) to the map and the panel.
