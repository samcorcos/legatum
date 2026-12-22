# Hard's army at War is limited by losses, not by its quota or its Production

**Date:** 2026-12-22. **Issue:** #2134. **Data:** 128 six-player Hard games run locally (seeds 370001 to 370128, random lineups, master fd3a80380 plus a throwaway trace, 0 panics), every Hard empire on every turn from turn 60. The trace left all four games checked against an untraced build unchanged, and the main figures agree between the two halves of the seeds.

`22-a-bigger-army-quota-at-war-buys-almost-nothing.md` asked what does limit the army.

| Wars (enemy teams) | None | 1 | 2 | 3 or more |
| --- | --- | --- | --- | --- |
| Units / quota | 9.5 / 8.3 | 10.0 / 9.4 | 10.9 / 11.3 | 11.6 / 13.0 |
| Turns below quota, counting units under way | 24% | 21% | 23% | 20% |
| Average shortfall, units | 0.8 | 0.7 | 1.0 | 0.8 |
| Share of Production going into units | 30% | 50% | 57% | 66% |
| Units gained per 10 turns (bought and trained) | 1.4 | 2.8 | 3.8 | 4.7 |
| Units lost per 10 turns | 0.1 | 2.6 | 3.9 | 5.3 |

- **Losses cancel the training.** With three or more wars an empire already puts two thirds of its Production into units and loses about half its army every 10 turns, slightly more than it gains. That is why a bigger quota bought nothing.
- **The quota is nearly always met.** Four turns in five it is filled by units standing or under way, and the average gap is under one unit.
- **Where they die (three or more wars):** 50% near home (within 4 tiles of our city and no nearer an enemy one), 19% in our own cities, 30% near an enemy city. With one war, 48% die near an enemy city.
- **Hurt units:** a unit below 60 health is lost on about 26% of turns at War, against 1.5 to 3.1% for the rest, and hurt units are 37 to 45% of losses. Hurt units given a move that is not an attack are about a quarter of all losses: 30 to 32% are lost that turn in the open and 53 to 58% when they leave our own city, against 12 to 14% and 12 to 25% for hurt units that stay. This is not proof that moving is the mistake, since a unit in more danger may be likelier to move. Part of the city figure is garrisons leaving a city already lost, which costs nothing (`02-doomed-garrison-leaving.md`), so start with the moves in the open.
- **Why a city below quota does not train a unit:** 35 to 43% of its choices are a unit (these shares: seeds 370001 to 370064). The largest other reason (35 to 38%) is that only obsolete units are on offer, which the gene `no_obsolete_supply_fallback` refuses. A current unit's technology was known every time, so the missing piece is most likely its strategic resource (inferred, not traced). Low income (about 1%) and a building worth more (3 to 5%) hardly matter. Do not turn that gene off to fill the quota: it won head-to-head (`08-no-obsolete-supply-fallback-on.md`), and the shortfall is under one unit.
- **Next step for #2134:** trace the moves of hurt units at War: which planning pass ordered them, where they were going, and what the forecast said. Only then try a Hard gene, judged on units lost per 10 turns and on the war-scale rows, with `human_bench.py` as the gate. Losses are shared out among Hard empires in these games, so a gene in every seat can look neutral: also compare gene seats with plain seats in the same games.
- **Limits:** a loss is a unit gone the next turn that was not disbanded, whatever the cause. "Hurt" and position are read before the turn resolves. Turns from one game are not independent, so read the direction, not the decimals.
