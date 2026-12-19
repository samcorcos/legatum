## 2026-12-19: A sixth guard Fighter does nothing measurable; the merged defence sits at the bar of #2205 within run-to-run noise (#2219)

**Deleted: `air_guard_fighters` 5 to 6.** Same harness as `19-air-guard-from-flight.md` (six `air-*-build` fixtures, `--mode hybrid`, 32 paired salts a fixture, `sim-example.yml`), on master `0206ad19b` (era 2, 5 Fighters).

| Run | Arm | Seat wins | Strikes landed | Intercepted | Rivals' Fighters |
|---|---|---:|---:|---:|---:|
| salts 1 to 32, 6 as an inline arm (runs `50428751682` to `50428833695`) | 5 Fighters | 5/192 | 60.6 | 8.8 | 8.3 |
| | 6 Fighters | 2/192 (+2/-5) | 58.3 | 8.5 | 8.4 |
| salts 1 to 32, 6 as the default (runs `50430008585` to `50430083460`) | 5 Fighters | 3/192 | 57.7 | 8.3 | 8.1 |
| | 6 Fighters | 6/192 (+5/-2) | 54.7 | 8.1 | 8.5 |
| salts 33 to 64, three fixtures fetched (Athens, Egypt, Mongols) | 5 Fighters | 8/96 | 71.4 | 7.4 | 8.2 |
| | 6 Fighters | 7/96 | 74.2 | 7.5 | 8.7 |

- **No mechanism.** The rivals hold 8.1 to 8.7 Fighters either way and interceptions do not rise: the guard count is not what limits them at 5 and above. The two salt-1 runs disagree in sign on wins (2 against 5, then 6 against 3).
- **Where bar A stands on master.** The merged defence measured 5/192 and 60.6 strikes in one run and 3/192 and 57.7 in the next, against a bar of 4 and 60 and a floor of 3/192 with no air strikes at all (`19-air-defence-floor.md`). The same arm moves by 2 to 5 wins and about 3 strikes between runs, so the bar is met in one run and missed by one win and 0.6 strikes in the other; nothing further can be resolved at 192 replays.
- **Census** (1,600 paired six-player Hard games, seeds 930001 to 931600, `ai-bench.yml` run `50430097848`): no faction moves (smallest p = 0.25); best and worst faction 21.9% and 11.9% (1.84x) to 23.0% and 13.0% (1.77x).
- **Harness gotcha.** A dispatch script that reads the run id back with `gh run list --limit 1` picks up another session's run when two sessions dispatch `sim-example.yml` in the same seconds. Check the arm names in the fetched results before reading them.
