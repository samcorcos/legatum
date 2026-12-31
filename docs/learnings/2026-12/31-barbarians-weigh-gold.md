# Barbarians that price their choices earn more and die less

**2026-12-31, [#4445](https://github.com/samcorcos/legatum/issues/4445).** Raiders used to follow a fixed list of rules. They took any killing blow, even one whose reply killed them, never looked at who could hit them next, and shot at anything in range however badly hurt they were. Now they price each choice in Gold, less the risk to themselves, and a kill pays their camp.

**Choosing the cost of wounds.** Four versions on the same 120 games (seeds 4445001-4445120, six Hard empires, random civilizations). "Gold" is plunder from pillage and cities, without the new pay for kills, so all versions count the same way.

| Per game | Before | 40% | 100% | 250% |
| --- | --- | --- | --- | --- |
| Gold per barbarian lost | 4.9 | 8.3 | 5.5 | 6.2 |
| Empire units killed | 8.0 | 10.8 | 8.6 | 8.4 |
| Attackers killed, per 100 attacks | 6.7 | 5.5 | 4.9 | 4.5 |

At 40% raiders also walked into certain death for a Settler, because dying was discounted too. The shipped rule charges the full price for dying and 40% for wounds. Hurt barbarians also rest until 80 health.

**The shipped version against the old one,** 360 paired games (seeds 4445001-4445120 and 4446001-4446240), with 95% intervals for the difference. In this version raiders also gather before a raid, heal at any camp and regroup, and fight to the death once no camp is left:

| Per game | Before | After | Difference |
| --- | --- | --- | --- |
| Gold from pillage and cities | 252 | 399 | +147 (93 to 208) |
| Empire units killed | 7.9 | 10.4 | +2.5 (1.6 to 3.3) |
| Barbarians killed by the reply to their own attack | 2.9 | 1.9 | -1.0 (-1.2 to -0.7) |
| Cities burned | 1.52 | 1.63 | +0.11 (-0.05 to 0.31) |
| Units and Settlers empires lost before turn 50 | 0.72 | 0.83 | +0.10 (-0.03 to 0.23) |
| Cities burned before turn 50 | 0.09 | 0.11 | +0.02 (-0.02 to 0.06) |
| Empires that never founded a second city | 3.75% | 3.75% | 0.0 points (-0.3 to 0.3) |
| Turns | 274 | 276 | +1 (-4 to 6) |

In these games Egypt won 19.2% of its seats instead of 8.7% (p = 0.005). With 13 peoples compared, one such result can be chance, so 400 games on new seeds (4447001-4447400) asked only whether Egypt wins more. It won less: 16.0% instead of 21.5% (p = 0.15). No other people's win rate changed measurably in either set.

The new seeds agree on the rest: barbarians earn 100 more Gold a game (41 to 163) and kill 2.5 more units (1.6 to 3.4). Units and Settlers lost before turn 50 rise by 0.13 a game (0.01 to 0.26), so the small early rise is probably real. Cities burned and second cities don't change measurably.

**Raids need an end.** Pausing a raid while raiders heal let one raider that never recovers keep it going for good, and hold the others at camp. The pause counts only raiders resting beside the camp and stops at 24 turns a raid.

**The attackers that still die are mostly not bad choices.** In 8 traced games, nearly all had been hit by fire earlier in the same turn, or met a unit moving toward them. Turns are simultaneous, so a raider cannot know. Do not try to tune this to zero.

**To improve them further,** `BarbarianTelemetry` in each game report counts attacks, attackers lost, pillage, burn and loot Gold, and early losses. Compare those on paired seeds with `ai-bench.yml`.
