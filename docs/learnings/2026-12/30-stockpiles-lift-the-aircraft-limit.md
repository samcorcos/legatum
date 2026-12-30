## 2026-12-30: Removing per-turn supply also removed the only running cost of aircraft

- **What happened:** wins by taking capitals went from 1 to 95 in 2,000 paired Hard games with stockpiles (#4203, run 52721904304). The cause looked like a mass upgrade. It was not: the most units a capital winner was seen upgrading in one turn has a median of 4.
- **Likely cause:** aircraft pay no Gold upkeep (`data::pays_upkeep`). Per-turn supply was their only cost after building. Now they pay materials once, and only hangar room limits them (2 a city, 3 with Stealth Technology), so an empire that takes cities can also base more aircraft.
- **Evidence:** aircraft built a game went from 9.1 to 31.6. Games where one empire built 15 or more went from 1 to 1,017 of 2,000. In 10 of the capital wins replayed on both builds, aircraft did 15% of the damage to cities after turn 150 before and 51% after. This shows the two rose together. No run has tested aircraft upkeep.
- **Not the cause:** the old 25% penalty for missing supply. It touched 117 of 5,193 attacks after turn 150 in those 10 games before stockpiles.
- **Next time:** before removing a per-turn cost, list what else pays nothing per turn, and compare how many of each unit get built as well as win rates. Details: #4278.
