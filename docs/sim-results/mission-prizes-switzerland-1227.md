# Mission prizes, Switzerland (2026-12-27)

Do one-time prizes and linked missions make Switzerland too strong? **Not when the AI plays it. The late prizes are untested, because the AI almost never reaches them.**

- Run: https://github.com/samcorcos/legatum/actions/runs/52144733608 (960 paired games, seeds 373000 to 373959, no panics)
- Setup: Hard, six players, Switzerland in every game, mission trees on in both arms
- Baseline `0f55f47c` (`master`'s tree), candidate `ada946b8` (goals, links and prizes; issue 3520)

| Switzerland | Old tree | New tree |
|---|---:|---:|
| Games won | 146 (15.2%) | 136 (14.2%), p = 0.49 |
| Missions finished per game | 4.78 | 4.77 |
| Mission VP at the end | 5.15 | 5.02 |

How often it finished each mission (branches 1 / 2 / 3; the two trees swap two chapter 4 missions):

| Chapter | Old tree | New tree |
|---|---|---|
| 1 | 93 / 89 / 94% | 93 / 88 / 93% |
| 2 | 70 / 44 / 39% | 76 / 49 / 39% |
| 3 | 27 / 9 / 8% | 15 / 11 / 12% |
| 4 | 3 / 0 / 3% | 1 / 0 / 0% |

- No other people's win rate moved beyond noise (smallest p = 0.43).
- Tunnel the Alps (chapter 3, branch 1) fell from 27% to 15%. It now needs two missions first, not one.
- The finish was never completed in 960 games. A person who plans for it can collect far more than the AI did, so judge the chapter 3 and 4 prizes from playtests, not from this run.
