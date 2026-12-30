## 2026-12-30: One Scout's route swung a recorded-game figure from 73% to 9%

From #4372. The human lost a city by turn 60 in 47 of 64 `inca-1` replays before #4205 (an attack reveals the attacker's tile) and in 6 of 64 after it.

- **Cause:** the revealed tile stays explored, so one Celtic Scout explored by a different route on turns 19 to 24. That route is the main driver of the drop.
- **Evidence:** with #4205 in place, forcing that Scout's old six moves gave 47 of 64 again, 44 of them the same dice salts as before. Without #4205, forcing the new moves gave 13 of 64.
- **Not settled:** the outcome in this replay is worse for Hard. The Celts finish with 3.2 cities against 3.6, and the human with 2.5 against 1.5. Whether #4205 changes Hard's strength in general was not measured.
- **Why 64 runs did not help:** the salts test how much one recorded opening varies. They do not show how the figure reacts to a small early change, or what happens on other maps.
- **What to do:** when one recorded game moves sharply and the others do not, find the first order that differs and force it back before calling it a gain or a loss. A single forced step may not be enough: force the whole route. Compare builds that both have the change, or both lack it.
