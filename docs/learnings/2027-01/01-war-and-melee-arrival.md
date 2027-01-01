# War can start before a melee attack lands (#4994)

The [earlier forecast note](../2026-12/11-attack-forecast-later-turn.md) described every distant attack as continuing next turn. Only a move onto a foreign city continues. A pursuit of a visible unit ends after one turn even if the attacker falls short (`rules/units.rs::explicit_attack_target`, `rules/movement.rs::finish_pursuits`). In a test with a hill in between, give the attacker sight of the target through a second unit. Otherwise the engine treats the order as travel to an empty tile.

The declaration's effective turn tells us when the borders open. To forecast arrival, preview the replacement move with the declaration queued, including the target's defenders and any movement promotion. An Alliance lasts until next turn, so the current map cannot show a route through those borders at War.
