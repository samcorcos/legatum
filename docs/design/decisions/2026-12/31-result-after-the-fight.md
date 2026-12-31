# 2026-12-31: The map and the unit's panel wait for the fight (#4453)

**Decision.** While a turn plays back, nothing on the map or the selected unit's panel tells a fight's result before the fight.
- The 2D map shows the board as far as the turn has played, exactly as the 3D map does (`map/playedBoard.ts`): a city keeps its owner, banner and Walls until the fight that takes it.
- A unit's panel shows its health and battle record from before the turn until that unit's own last blow.

Only what is shown waits. Orders, forecasts and buttons use the new state from the first moment, so a hurt unit can be told to Heal while its panel still shows its old health. With map animations off or reduced motion nothing waits.

**Why.** A city that fell this turn already had its captor's banner and stripes while the arrows that took it were in the air. This is the rule of `16-engagement-queue.md`, that combat never resolves unseen, applied to two places that broke it.
