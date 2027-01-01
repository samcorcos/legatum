# Three ways to spend less time checking the map

**2026-12-31, [#2553](https://github.com/samcorcos/legatum/issues/2553).** We profiled fixed-seed games with 6 Normal AI players, on one thread, without cached results. Three checks stood out. Two of them are recent mission code.

| Check | Share of a simulated turn | Change |
| --- | --- | --- |
| Which of our cities roads could join (`ai/missions.rs::road_links`) | 4.7%, now 0.5% | Steps are kept in one flat list by map tile, reused from city to city. A city with no candidate in range skips the two searches for a new road; its existing roads are still followed. |
| Which rival cities a mission can name (`core/missions/reach.rs::search`) | about 4% | A tile that already has a way as short as this one could be is skipped before its price is worked out. |
| Whether an enemy soldier ends its move where a civilian is going (`movement.rs::movement_round_cached`) | about 1% | The few civilians ask the unit list directly. Before, every round in which a civilian moved built a map of all soldiers. |

**Result:** the same games, faster. All 52 fixed-seed games gave the same final state hash in both versions, and two browser-engine (WASM) games gave the same hash on each of their 220 turns.

| Whole turn, one thread | Old | Old again | New | Faster |
| --- | --- | --- | --- | --- |
| Simulation, the 4 games we profiled | 14.55 ms | 14.56 ms | 13.66 ms | 6% |
| Simulation, 8 fresh games | 18.17 ms | 18.32 ms | 16.39 ms | 10% |
| Full AI, as players meet it, 1 profiled game | 56.8 ms | 56.5 ms | 54.9 ms | 3% |
| Full AI, 2 fresh games | 34.8 ms | 34.9 ms | 33.2 ms | 5% |
| Browser engine, 2 games of 8 players | 57.9 ms | 58.0 ms | 57.1 ms | 1% |

Each row is the mean of 3 or 4 runs in turn on one machine. The rows cover different games, and some were run after a rebase, so compare across a row, not down a column.

- **How we got here.** The first and third changes alone made simulated turns 4.5% faster, short of the 5% we had set. We added the second after seeing that. The 8 fresh games were timed once, afterwards.
- **Profile again after new rules land.** Earlier rounds left no function above 3%. Two of these three costs came with missions, days later.
- **A profile overstates what a fix saves.** The third check looked like 7% of a turn with the full AI and saved about 1%: the compiler had merged identical clean-up code from several maps, and the profile blamed one of them.
- **What is left is spread out.** With the full AI, finding routes round friendly units in the tactical search is the largest single cost, at about 15% of a turn. It already has a cache.
