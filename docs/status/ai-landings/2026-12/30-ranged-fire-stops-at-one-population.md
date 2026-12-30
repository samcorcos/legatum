**Ranged fire stops at 1 population (#4380, 2026-12-30, every difficulty). On.**

Shots and air strikes no longer kill a city's last population. The AI gives no value to a hit there, counting shots already ordered (`tactics::bombard_shot_value`, `military.rs::best_shot`, `air.rs`). A bomber may still clear the garrison of a 1-population city that its own melee can enter. When only ranged units stand at a fallen city, production favours a unit that can capture it (`production.rs::captor_missing`).

GATE_RESULT No balance campaign was run: they are paused.
