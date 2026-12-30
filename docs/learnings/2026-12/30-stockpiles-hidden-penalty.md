# A siege test measured an army that was 25% too weak

**Date:** 2026-12-30 (#4200). **Where:** `crates/core/src/constantinople_walls_tests.rs::a_fixed_small_siege_fails_early_while_a_massive_assault_breaches`.

**What happened.** The test gives an attacker ranged and melee units, with Siege where their era can buy it, and counts the turns they need to breach the Walls of Constantinople. Siege used 1 Iron, and the units used their era's resource. The test never gave the attacker any Iron or other resource. Under the old rules a unit without its resource fought 25% weaker, so this army did. The test passed, and its numbers were read as the strength of a normal army. Stockpiles removed the penalty, and the numbers changed.

**The real numbers.** Turns to breach, by era from 1 (Classical) to 8 (Future), at rules 119 (before) and with stockpiles (full strength):

| Army | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 3 ranged + 3 melee, before | fails | fails | fails | fails | fails | 15 | 11 | 8 |
| 3 ranged + 3 melee, at full strength | fails | fails | fails | 14 | 9 | 7 | 6 | 6 |
| 6 ranged + 6 melee, at full strength | 6 | 6 | 5 | 5 | 4 | 4 | 3 | 3 |

So a small army takes the city from era 4, not era 6. Before, 6 ranged + 6 melee took 5 to 8 turns.

**What to do when you write a test that measures strength.**

- Units placed straight into a state skip every cost and check the game would apply. Give their owner everything those units need, or build them through orders.
- Before you record any result, assert that one unit's strength breakdown (`combat`) holds only the lines you expect. A penalty line you did not plan for means the test measures something else.
- A test that passes only shows that the numbers have not changed. It does not show that they are right.
