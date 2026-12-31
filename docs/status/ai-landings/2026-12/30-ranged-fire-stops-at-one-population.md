**Ranged fire stops at 1 population (#4380, 2026-12-30, every difficulty). On.**

Shots and air strikes no longer kill a city's last population. The AI gives no value to a hit there, counting shots already ordered (`tactics::bombard_shot_value`, `military.rs::best_shot`, `air.rs`). A bomber may still clear the garrison of a 1-population city that its own melee can enter. When only ranged units stand at a fallen city, production favours a unit that can capture it (`production.rs::captor_missing`).

Paired `human_bench.py`: Gate PASS against master `b6f4d2b749`, with no difference in any part: checkpoints 127 of 224 on both, defense 95 of 96 on both, the Proxy stopped 16 of 16 times on both, and the recorded games unchanged. Two earlier runs, against `0f0e2a26b4` and `46bbb3f590` (before road moves changed in #4379), each went from 110 to 112 of 224 with none lost. No balance campaign was run: they are paused.
