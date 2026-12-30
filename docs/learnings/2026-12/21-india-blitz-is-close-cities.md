# India wins Blitz on close cities, and has no headroom in standard games

> Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The win rates below, Blitz and standard, were measured on 2026-12-21 under rules 163. They are a dated comparison, not today's balance.

**Date:** 2026-12-21 (issue #2232). Rules 163, Hard AI.

**Finding.** India wins 62% of four-empire Blitz games and only 15.1% of standard six-empire games (fair shares 25% and 16.7%). A drawback deep enough to matter in Blitz would push a faction that is already below average in the standard game further down.

**Standard.** Baseline arms of six 1,024-game `--random-all-factions` runs on `58191248` (runs 50785179301, 50785185756, 50792634286, 50792639998, 50793931285, 50793936360): India 404 of 2,674 seats, 15.1% ± 1.4, eleventh of 13. Sparta is first at 21.1%, the Celts last at 12.0%. Master has since changed Hard's air offence (#2330).

**Blitz.** Master `115f8c0c`, Small map, four empires, 40 turns. 1,300 random lobbies on seeds 700001 onward: India 62%. Then 900 paired games per arm with India in every game, seeds 710001 onward:

| Arm | India wins |
| --- | --- |
| Shipped rules | 63.7% |
| Close cities off | 28.0% |
| Network percentage off | 40.3% |
| +1 Food per city off | 58.7% |
| Revenue Office upkeep waiver off | 63.7% (no result changed) |
| War Elephant off | 63.7% (no result changed) |
| 2 extra Settlers instead of 3, every empire | 48.0% |
| 1 extra Settler instead of 3, every empire | 25.1% |

**Where the lead comes from.** India ends with the same number of cities as its rivals (3.95 against 3.82) but 14.7 buildings against 9.6, about 255 of its 380-point lead. It has 2.3 cities on turn 2 when rivals have 1.0, because a Settler that may stop 3 hexes away founds at once.

**Fewer starting Settlers is not the fix.** With 2, war falls to 67% of games and city captures to 40%, under the Blitz bars of 80% and 50%. With 1 they fall to 43% and 25%. The spread between the other factions also widens, from 3.2 times to 5.6 and 6.7.
