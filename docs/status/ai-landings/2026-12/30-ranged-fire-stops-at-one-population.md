**Ranged fire stops at 1 population (#4380, 2026-12-30, every difficulty). On.**

Shots and air strikes no longer kill a city's last population. The AI gives no value to a hit there, counting shots already ordered (`tactics::bombard_shot_value`, `military.rs::best_shot`, `air.rs`). A bomber may still clear the garrison of a 1-population city that its own melee can enter. When only ranged units stand at a fallen city, production favours a unit that can capture it (`production.rs::captor_missing`).

Paired `human_bench.py`: Gate PASS against master `0f0e2a26b4`. Checkpoints went from 110 to 112 of 224 with none lost (both gains in `war-sparta-next-door-t101`), defense stayed at 96 of 96, the Proxy was stopped 16 of 16 times on both, and the recorded games did not move. No balance campaign was run: they are paused.
