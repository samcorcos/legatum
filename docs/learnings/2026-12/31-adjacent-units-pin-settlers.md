## An adjacent enemy takes a lone Settler whatever move it was ordered (#4643)

Byzantium's Settler walked beside a German Scout and was captured on T25 of a recorded game. The `UnitKind::Scout` filters were not the cause. The Scout was in fog until T24. The guard pass then counted it (trip risk 50, threshold 40), but the Spearman was three hexes back. The code that waits for an escort is skipped when the Settler can already be taken where it stands, so it walked on alone.

- `resolve_movement` pins a civilian that a hostile military unit steps onto. Moving away from an adjacent captor does not save it. A soldier on its tile does.
- From two or more hexes away the Settler usually leaves first. The first version also reacted to those units. In rome-2 a Settler one step from its site turned back because a Scout at Peace stood two hexes away. The human gate failed: cities at T100 went from 4.6 to 4.3 and hybrid counters from 22.7% to 16.8%.
- Run each part of a change alone on the training games to find the one that costs cities, then trace that game.
