## 2026-12-18: Spreading the Fighter guard one to a base is worse than stacking two at the nearest base (#2219)

**Tried and deleted.** `air_front_spread` gave each front base one Fighter before any got two, the base covering the most threatened cities first. The idea: Hard's Bombers now avoid targets where a strike was intercepted (`18-bomber-cover-memory.md`), so an attacker finds the cities beside a stacked base open. It made the defence worse on four of six fixtures.

- **Runs.** Commit `1e6df5fd1` on `claude/ai-air-defence-2` (master `b9c6f2037` plus #2206), `sim-example.yml` runs `50353761133` to `50353893548`, six `air-*-build` fixtures, 32 paired salts, `--mode hybrid`, Hard flying the seat's aircraft with shipped defaults.

| Arm | Seat wins | Strikes landed | Intercepted | Bombers shot down | Seat's captures after Air Power |
|---|---:|---:|---:|---:|---:|
| control (master) | 9/192 | 67.7 | 9.0 | 5.2 | 3.93 |
| spread | 15/192 (p = 0.21, +11/-5) | 91.3 | 9.1 | 5.3 | 4.43 |
| spread, 6 Fighters | 24/192 (p = 0.0015, +18/-3) | 92.5 | 9.8 | 5.4 | 4.74 |

- **Per fixture, strikes landed (control → spread):** Germany 148.4 → 252.0, Mongols 29.2 → 49.0, Byzantium 26.6 → 39.3, Egypt 27.4 → 38.9; Athens 164.3 → 161.1 and Inca 10.0 → 7.3 unchanged.
- **Why.** Interceptions and Bombers shot down do not rise; the attacker simply orders more strikes (76.8 → 100.5 a game). One Fighter stops one strike a turn, so a base with one lets the second Bomber through and the stack that follows; two at the city under attack stop two and kill what comes back. The city the army is attacking is the one that matters, and "nearest the threat first" already finds it.
- **More Fighters with spread is worse again** (Mongols 6/32 → 15/32): the same result as the unlimited guard of `18-contested-air-test.md`, Fighters taking Oil and Production from the ground army.
- **Where bar A of #2205 stands on master:** 9/192 seat wins and 67.7 strikes landed, against 4 and 60. The wins now sit in Mongols (6/32) and Egypt (3/32); they move between fixtures from one commit to the next (Athens 3/32 before the master merge, 0/32 after).
