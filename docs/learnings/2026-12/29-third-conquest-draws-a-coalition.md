# A third conquest does draw a coalition in ordinary games (2026-12-29, #4081)

With Limited wars on, neighbours are meant to turn on an empire once a settlement gives it 3 conquest points (`CONQUEST_TARGET`). #4048 showed this only in staged positions. This run counted it in natural play.

**Method.** 400 six-player games, all Hard, Industry rules, Limited wars and Deals on, seeds 710000 to 710399, stopped at turn 220. Built from the #4081 branch on rules 196, before #4101. Each settlement that raised a team's conquest points was watched for five turns. It counts when a team that was not already at War with the winner declared War on it. A neighbour is a living team in reach (`within_reach`), not at War with the winner and not its ally.

| Conquest points after the settlement, two or more neighbours | Settlements | Drew a new enemy in five turns |
| --- | --- | --- |
| 1 | 2,255 | 284 (13%) |
| 2 | 610 | 135 (22%) |
| Reached 3 or more | 30, in 28 games | 18 (60%), 15 of them with a launched pact |

**Decision.** The issue's bar was half, so the threshold stays at 3.

**Limits.** Thirty is a small sample: the 95% range is about 42% to 75%, so the true rate could still be a little under half. AIs seldom take a third city by settlement (33 of 400 games), so this says little about a human who conquers faster. With only one neighbour in reach, 1 of 5 drew a new enemy.
