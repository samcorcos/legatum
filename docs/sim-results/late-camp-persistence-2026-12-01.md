# Late barbarian camp persistence (issue #675, item 1)

Measurement only: no rule, AI or engine behaviour changes. The question from the Modern-era review (`barbarians-modern-eras-2026-11-27.md`): cleared camps fell from 7.5 to 5.8 per game and broken VP holds from 28.8% to 22.1%. Do camps that live past turn 200 tie Hard armies down?

## Method

- Master at `d3d2588bb` plus read-only telemetry (`crates/sim/src/barbarian_telemetry.rs::CampLife`, filled by `BarbarianTelemetry::observe_state` after each resolved turn). It reads events and the state only, so game outcomes and the runner digests do not change.
- `legatum-sim --games 1000 --seed 8730001 --difficulty hard --barbarians true --threads 2`: seeds 8730001–8731000, held out from the 8700001–8702000 block of the earlier reports. Eight Hard empires, Standard speed, 1,000 games, 0 panics, 40 minutes on 2 threads.
- Per camp: spawn turn, end turn and how it ended (cleared by a unit, dispersed by borders, or standing at game end), whether the Celtic rite raised it, turns some team knew it, the closest any empire city came, and turns with an empire city within 8 hexes (`AI_CAMP_RANGE`, Hard's clearing range in `crates/ai/src/barbarians.rs::clear_barbarian_camps`).
- **Blocked tiles:** each turn end, the tiles of an empire city's land inside its work radius (3) that hold the camp or its guard, scout or raiders. These are the tiles `economy.rs::denied_near` takes out of the city's yields.
- **Units near a camp:** empire military units within 5 hexes (roam radius 3 plus 2) that are not standing in a city. Garrisons are left out.
- A "late camp" is a camp standing at the end of turn 200. Only the 346 games that reached turn 200 count for the late measures. Games averaged 193 turns (median 190; 10th–90th percentile 163–228). That is shorter than the 230-turn mean in the earlier report, from master changes since then. So late camps exist in only about a third of games, and the late figures describe the longer games.
- Intervals are 95% (±1.96 standard errors) across games.

## Results

### Every camp (1,000 games)

| Measure | Per game |
| --- | ---: |
| Camps spawned | 10.4 (natural 5.9, Celtic rite 4.5; rite camps in 585 games) |
| Cleared by a unit / dispersed by borders | 3.61 / 0.70 |
| Empire units killed by barbarians, Settlers captured | 10.5, 0.73 |
| Cities lost to barbarians | 0 |
| VP holds broken / started | 345 / 1,578 (21.9%) |

Empire unit losses by world era, per game: 0: 0.21, 1: 1.23, 2: 1.19, 3: 2.33, 4: 2.32, 5: 2.50, 6: 1.22, 7: 0.25, 8: 0.02.

The Celtic rite camps are kept on purpose (the Celts' Wild goal, `celts_playbook`), so the rest of this report treats natural camps separately.

### Camps standing at turn 200 (346 games)

| Measure | Natural | Rite |
| --- | ---: | ---: |
| Per game | 2.71 ± 0.12 | 2.37 |
| Games with at least one (any kind) | 336 of 346 (97%) | |
| Median spawn turn | 34 | 181 |
| Median age at turn 200 | 166 turns (65% older than 100) | |
| Standing at game end | 86.7% | 85% |
| Cleared after turn 200 / dispersed | 11.4% / 1.9% | |
| Median turns alive from turn 200 (75th, 90th percentile) | 14 (27, 41) | 9 |
| Ever within 8 hexes of an empire city | 904 of 938 (96%) | |
| Within 8 hexes for at least half its life | 873 of 938 (93%) | |
| Ever known to some team | 662 of 938 (71%) | |
| Known, within 8 hexes, and still standing at game end | 535 of 938 (57%) | |

At turn 150 (976 games) the picture is the same: 3.09 ± 0.06 natural camps standing per game, 72% of them still standing at game end, 23% cleared later. Natural camps spawned after turn 200: 0.33 per game.

### What late camps hold (from turn 200, 346 games)

| Measure | Natural camps | Rite camps |
| --- | ---: | ---: |
| Blocked tile-turns per game | 13.5 | 85.6 |
| Blocked tiles per camp per turn | 0.24 | |
| Camps that blocked any tile after 200 | 497 of 938 | |
| Empire field units within 5 hexes, per camp per turn | 0.93 | |
| Share of all empire field unit-turns within 5 hexes (upper bound: a unit near two camps counts twice) | 6.9% | 44.3% |

Empire field units averaged 874 unit-turns per game from turn 200. With every camp counted once per unit, 28.7% of those unit-turns stood within 5 hexes of some camp. Most of that is rite camps, which sit in Celtic land among the Celts' own units. Rite camps also hold most blocked tiles, mainly tiles of the Celts who raised them (the cost the rite already carries).

## Reading

1. **Late natural camps are old camps nobody removed, not new spawns.** The median late natural camp was founded on turn 34 and had stood within Hard's clearing range for most of its life. Only 0.33 natural camps per game spawn after turn 200, so a world-era cap on natural spawns would remove almost nothing.
2. **They do not tie armies down.** A late natural camp has under one empire field unit near it on a typical turn (0.93) and blocks a quarter of a tile (0.24). Across a game that is 13.5 tile-turns after turn 200, against eight empires' cities. Unit losses to barbarians fall away after world era 6. Nothing here points to armies being held near camps, so these camps do not explain the drop in broken VP holds.
3. **Hard leaves known camps in range standing.** 535 of 938 late natural camps were known, within 8 hexes of a city, and still standing at game end. `clear_barbarian_camps` needs free units with 60+ HP within 10 hexes and, against a seen guard, a shooter or two units that beat the attack threshold. Which condition fails is not measured here. The likely candidate is a late guard that outclasses the two-unit pair, while armies are busy with wars.

## Recommendation

- **No engine change.** A spawn cap by world era would act on 0.33 camps per game and is not needed.
- **No urgent AI change.** The pillar-6 lever (Hard clears camps near its cities and prices the blocked tiles) is the right one if late camps are ever to be cleaned up. But the yield it would win back is about 0.24 tiles per camp per turn. That is too small to expect a measurable change in win rates or hold breaks. Leave it as a low-priority hill-climb candidate: price a known camp's blocked tiles and raid risk against the units it takes, and measure on the designer-seat score as usual.
- The fall in broken VP holds still needs a cause. This data says it is not armies held near late camps. The next place to look is the Modern roster's higher era 3–5 losses (2.3–2.5 units per game per era here) and their effect on armies before the VP race.

Confidence: the natural-camp counts are tight (±0.12 per game at turn 200, ±0.06 at turn 150). The late measures cover the 35% of games that reach turn 200, which are the longer games. Blocked tiles and unit proximity are recorded at turn ends, so units that pass a camp during a turn do not count.
