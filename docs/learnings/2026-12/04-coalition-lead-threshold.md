# A 3 VP lead is where the race tips (2026-12-04)

Measured on 418 finished web games (outcome vp, elimination or turn limit; abandoned games excluded), from the per-turn
`telemetry` VP in each upload, team VP counted on a 10-VP race. For each game, the first turn a team led the next living
team by at least L VP, and whether that team went on to win:

| Lead | Games | Leader won | Human leader won | AI leader won |
| --- | --- | --- | --- | --- |
| 2 VP | 418 | 29% | 86% | 8% |
| 3 VP | 406 | 74% | 97% | 38% |
| 4 VP | 372 | 89% | 99% | 63% |
| 5 VP | 321 | 94% | 100% | 71% |

(turn 60 or later; games with only Hard AIs show the same shape: 31%, 66%, 85%, 92%.) Leads of 1 to 2 VP are common
early and mean little; by 4 VP the game is mostly decided. So the race panel's coalition strip (`rivalWin.ts`
`COALITION_LEAD`) appears at 3 VP, while others can still stop the leader. Abandoned games are left out, which likely
understates how often AI leaders win.

Script: one pass over the uploads' `telemetry[].players[].vp` with the seats' `team` and the metadata `winner`.
