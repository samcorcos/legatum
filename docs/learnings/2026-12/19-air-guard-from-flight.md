## 2026-12-19: Starting the Fighter guard in a rival's Flight era, with 5 Fighters, takes the recorded Bomber rushes from 20 seat wins in 384 to 12 (#2219)

**Shipped: `air_front_era` 1 to 2 and `air_guard_fighters` 4 to 5 (Hard only, no rule or data change).** Against the bar of #2205 (bomber seat wins at most 4/192, at most 60 strikes landed a game, on salts 1 to 32) this measures 5/192 and 60.6; with the seat's strikes dropped altogether the seat wins 3/192 (`19-air-defence-floor.md`).

- **Why.** In a traced Egypt loss (salt 10) the rivals learned Air Power 5 to 15 turns after the bomber seat and owned no aircraft for the next 30 turns, because the guard only started once a rival stood in Air Power's era and a Fighter takes 15 to 20 turns to build. Level 2 of `air_front_era` counts a rival in Flight's era as basing aircraft. The guard pass then builds Biplanes (340 Production), which `air_guard_upgrade` turns into Fighters for 60 Gold the turn Air Power lands.
- **Method.** Six `air-*-build` fixtures, `--mode hybrid`, Hard flying the seat's aircraft, paired salts; `sim-example.yml`.

| Run | Arm | Seat wins | Strikes landed | Intercepted | Bombers shot down | Rivals' Fighters |
|---|---|---:|---:|---:|---:|---:|
| salts 1 to 32, commit `c4fafeb14`, runs `50418117190` to `50418199703` | control (era 1, 4 Fighters) | 9/192 | 67.7 | 9.0 | 5.2 | 6.5 |
| | era 2 | 10/192 | 69.6 | 9.8 | 5.9 | 7.6 |
| | era 2, 5 Fighters | 4/192 (p = 0.27, +4/-9) | 60.2 | 8.4 | 5.0 | 8.1 |
| salts 1 to 32, candidate as default, runs `50420225842` to `50420311394` | era 1, 4 Fighters | 12/192 | 69.2 | 8.8 | 5.0 | 6.4 |
| | era 2, 5 Fighters | 5/192 (p = 0.12, +4/-11) | 60.6 | 8.8 | 5.2 | 8.3 |
| salts 33 to 64, runs `50420329429` to `50420422861` | era 1, 4 Fighters | 8/192 | 67.3 | 7.2 | 4.1 | 6.0 |
| | era 2, 5 Fighters | 7/192 (+4/-5) | 62.4 | 8.5 | 5.0 | 7.9 |

In the second and third runs the seat is shipped Hard with the candidate defaults too, which is why their control rows differ from the first.

- **Mechanism, per fixture (strikes landed, the two candidate-as-default runs).** Inca 10.0 to 4.0 and 9.5 to 4.8, with interceptions 3.4 to 5.6 and the rivals' Fighters 4.4 to 10.2: the guard exists when the Bombers arrive. Egypt 28.4 to 24.2 and 34.4 to 13.9, seat wins 3/32 to 0/32 on the salts where it won any. Byzantium 26.5 to 22.4 and 35.7 to 31.7. Germany 160.3 to 115.0, then 114.8 to 117.8. Mongols 33.2 to 19.9, then flat. Athens does not improve (156.7 to 178.3, then 178.2 to 174.9): its rivals are 28 to 74 turns from Air Power and a Biplane does not stop a Bomber.
- **The two genes cannot be told apart on wins.** Era 2 alone does not pay (10/192, 69.6): it helps Egypt and Inca and costs Athens. Five Fighters alone measured 7/192 and 62.0 (`19-air-defence-floor.md`), close to the pair. What era 2 adds that the fifth Fighter does not is visible only in the counts: Inca and Egypt's strikes landed and the rivals' Fighters there.
- **Seat wins move by about 5 in 192 between runs of the same arm**, so no single row here is evidence and none is significant (p = 0.27, 0.12 and 1.0); the three rows agree in direction and pool to 16/576 against 29/576.
- **Census.** Six-player Hard, 1,600 paired games, seeds 920001 to 921600, against master `3bef68c98` (`ai-bench.yml` run `50420440146`, no panics): best and worst faction Sparta 22.4% and Celts 11.4% (1.96x) to Sparta 22.0% and Mongols 12.7% (1.73x). No faction moves at p < 0.05 (nearest: Aztecs 17.1% to 14.6%, p = 0.095). Read it as no faction regressing: the ratio itself moves by about 0.25 between seed banks, and the 1.5x band is not met.
- **One archived test needed the gene off.** `air::japan_regressions::germany_185_builds_a_fighter_before_owning_a_bomber` pins a recorded decision from before the guard and already zeroes five later genes; it now zeroes `air_guard_fighters` as well.
- **Human gate** (`tools/sim/human_bench.py`, every game and checkpoint, candidate `9890f6b96` against master `3bef68c98`): `Gate: PASS`. Checkpoints 110/224 on both sides with no flips.
