## 2026-12-19: With its Bombers grounded the recorded bomber seat still wins 3/192, so the defence bar of 4 is the floor; three more defence changes did not move it (#2219)

**The win bar set for the air defence (#2205: bomber seat wins at most 4/192 on the recorded human rushes) leaves room for one win caused by Bombers.** A new harness arm drops every air strike the seat orders. The seat then wins 3/192; with its Bombers flying against shipped Hard it wins 9/192. Six wins in 192 are what air power is still worth, and the differences between defence settings below are smaller than the noise in that count.

- **The floor.** `hill_suite --seat-no-strike NAME` (hybrid mode) removes the seat's `AirStrike` orders in the named arm; everything else is the recorded game. Commit `c47f9d3d9`, `sim-example.yml` runs `50414108962` to `50414194995`, six `air-*-build` fixtures, salts 1 to 32.

| Fixture | Seat wins: Bombers flying | Seat wins: strikes grounded | Captures after Air Power: flying | grounded |
|---|---:|---:|---:|---:|
| `air-athens-build` | 0/32 | 0/32 | 9.16 | 5.19 |
| `air-byz-build` | 0/32 | 0/32 | 0.34 | 0.06 |
| `air-egypt-build` | 3/32 | 0/32 | 1.53 | 0.50 |
| `air-germany-build` | 0/32 | 0/32 | 9.31 | 6.44 |
| `air-inca-build` | 0/32 | 0/32 | 0.22 | 0.00 |
| `air-mongols-build` | 6/32 | 3/32 | 3.03 | 1.69 |
| pooled | 9/192 | 3/192 (p = 0.07, +1/-7) | 3.93 | 2.31 |

Before #2206 the same seat won 25 to 27 of 192 and took 4.4 to 5.3 cities after Air Power. So the Fighter guard removed about three quarters of the wins Bombers were buying (22 to 24 down to 6) and Bombers are now worth about 1.6 cities a game, most of it in the two runaway games: Athens (rivals 28 to 74 turns behind in technology, 164 strikes landed, 3 intercepted) and Germany (the seat holds 14 to 25 cities and rebuys Bombers as they fall).

- **Where the six air wins are.** Egypt 3: the seat wins on turns 222 to 247, having learned Air Power on turn 184; the rivals learn it on turns 189 to 199 and in a traced game (salt 10) own no Fighter for the next 30 turns, so 104 strikes land with none met. Mongols 3: wins on turns 259 to 277 with 18 to 101 strikes ordered.

### Three defence changes tried against the attacker that avoids cover (192 paired replays each, on master `5e36d5608`)

| Arm | Seat wins | Strikes landed | Intercepted | Rivals' Fighters |
|---|---:|---:|---:|---:|
| control (4 Fighters, hold 2) | 9 | 67.7 | 9.0 | 6.5 |
| 2 Fighters | 13 | 74.0 | 7.5 | 4.9 |
| 3 Fighters | 9 | 68.8 | 7.6 | 5.5 |
| 5 Fighters | 7 | 62.0 | 8.0 | 6.7 |
| 6 Fighters | 9 | 57.3 | 7.5 | 7.0 |
| hold 1 | 17 | 71.3 | 8.6 | 6.3 |
| 5 Fighters, hold 1 | 9 | 64.9 | 8.9 | 6.8 |
| `air_tech` 300 | 7 | 70.6 | 8.9 | 6.4 |
| buy a missing Fighter with spare Gold (`air_guard_buy`) | 11 | 65.9 | 8.7 | 6.5 |
| build and keep Fighters under ground threat (`air_guard_firm`) | 10 | 64.8 | 8.8 | 7.4 |
| firm, 5 Fighters | 9 | 60.0 | 8.2 | 7.9 |
| firm, 6 Fighters | 7 | 63.9 | 10.1 | 8.6 |

Runs `50403959301` to `50404063788` (Fighter count, hold, `air_tech`; commit `5e36d5608`) and `50405012629` to `50405115905` (buy and firm; commit `f06e9f900`).

- **`air_guard_firm` came from a real defect and still did not pay.** Today a city under any ground threat neither starts nor keeps a guard Fighter. In the traced Egypt game that left one defender swapping Fighters and Trench Infantry for 20 turns. Letting such a city build unless an enemy stands beside it raised the rivals' Fighters (6.5 to 7.4) and nothing else. Confirmed with 5 Fighters on the candidate commit `2c267efd6` (runs `50409132662` to `50409228495`, and salts 33 to 64 in `50409279054` to `50409382189`): strikes landed 66.8 to 62.0 over 384 replays, seat wins 23 to 28, Mongols 13/64 to 19/64 both times. A 1,600-game census against master (run `50409246901`, seeds 918001 to 919600) moved best/worst faction from 1.79x to 2.02x. Deleted.
- **`air_guard_buy` (second attempt, after the first in `18-air-guard-front.md`):** no count moved. Deleted.
- **The Fighter count is flat from 3 to 6** against this attacker: wins 7 to 9, strikes landed 57 to 69, and the order of the arms changes from run to run (6 Fighters is best here and was worst against the old attacker). Left at 4.
- **Noise.** The same control configuration on the same salts gave 9, 11 and 12 seat wins on three commits that differ only in the seat's own guard settings. A difference of 5 wins in 192 between two defence arms is not evidence.

### What this says about the bars of #2205

- **A, wins:** floor 3, shipped 9, bar 4. Meeting it needs the defence to cancel air power almost completely, in games where the defenders reach Air Power after the Bombers are already flying. Nothing short of earlier technology or instant Fighters does that, and both were tried (`air_tech` 250 to 400, two purchase genes).
- **A, strikes landed:** 67.7 against the attacker that avoids cover, 58.5 against the one that did not; 52 of the 67.7 come from Athens and Germany (164 and 148 a game), the two runaways; the other four fixtures average 23.
