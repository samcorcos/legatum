# An attack reveals the attacker's tile (2026-12-29, Sam, #4204)

**Decision.** When a unit attacks you, you see that unit and the tile it is on for your next turn. The same rule holds for every empire,
the AI included. It widens the 2026-10-17 rule, under which only the unit was revealed.

**Why.** Sam was attacked by a Keshig in fog, and the map showed it on a tile he could not see: "the tile should not be in the fog of war if I
was attacked from that tile." The unit could not be shot back at either, because a target must stand on a visible tile.

**Limits.** Only that tile, for one turn. Not the tiles around it, and not where the unit goes afterwards.
