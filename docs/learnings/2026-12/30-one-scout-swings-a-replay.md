## 2026-12-30: One Scout's route swung a recorded-game figure from 73% to 9%

From #4372. The human lost a city by turn 60 in 47 of 64 `inca-1` replays before #4205 (an attack reveals the attacker's tile) and in 6 of 64 after it.

- **Cause:** the revealed tile stays explored, so one Celtic Scout explored by a different route on turns 19 to 24. The rest of the game followed from that.
- **Evidence:** with #4205 in place, forcing that Scout's old six moves gave 47 of 64 again. Without #4205, forcing the new moves gave 13 of 64. Hard's fighting had not become worse.
- **Why 64 runs did not help:** the salts share one map and nearly the same first turns. They behave like one observation, so a narrow interval on one game says nothing about its sensitivity to a small early change.
- **What to do:** when one recorded game moves sharply and the others do not, find the first order that differs and force it back before calling it a gain or a loss. A single forced step may not be enough: force the whole route. Compare builds that both have the change, or both lack it.
