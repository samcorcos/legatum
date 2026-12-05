# 2026-12-05: An attack whose target a shot killed first now moves onto the tile (rules 93)

- **Symptom:** a melee unit ordered onto a barbarian camp's guard stood still when another unit's ranged shot killed the guard in phase 2, so the camp stayed. The report said "didn't attack: its target was destroyed first. Needs orders."
- **Cause:** `movement.rs::start_pursuits` voided an attack order (`Unit::attack_target`) whose target no longer existed, by design since rules 47 (which passed the attack to the next enemy on the tile, and ended it with `MoveBlocked` when none was left).
- **Change:** with nothing hostile left on the tile, the attack drops its target and keeps its `goto`, so it is an ordinary move onto that tile, the same way a winner takes the tile when it kills the defender itself (rules 91). The `TARGET_GONE` reason and its report line are removed: nothing emits them any more.
- **Why no city guard:** a foreign city on the tile cannot appear between the order and movement. `explicit_attack_target` never sets a unit target on a foreign city's tile, and founding resolves after movement, so the case needs no branch.
- **Not changed:** a target destroyed *during* movement (a teammate's melee kill) still ends the order with needs orders; the teammate who killed it advances into the tile.
