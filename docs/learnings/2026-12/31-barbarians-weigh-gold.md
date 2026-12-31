# Barbarians that price their choices earn more and die less

**2026-12-31, [#4445](https://github.com/samcorcos/legatum/issues/4445).** Raiders used to follow a fixed list of rules. They took any killing blow, even one whose reply killed them, never looked at who could hit them next, and shot at anything in range however badly hurt they were. Now they price each choice in Gold, less the risk to themselves, and a kill pays their camp.

**Choosing the cost of wounds.** Four versions on the same 120 games (seeds 4445001-4445120, six Hard empires, random civilizations). "Gold" is plunder from pillage and cities, without the new pay for kills, so all versions count the same way.

| Per game | Before | 40% | 100% | 250% |
| --- | --- | --- | --- | --- |
| Gold per barbarian lost | 4.9 | 8.3 | 5.5 | 6.2 |
| Empire units killed | 8.0 | 10.8 | 8.6 | 8.4 |
| Attackers killed, per 100 attacks | 6.7 | 5.5 | 4.9 | 4.5 |

At 40% raiders also walked into certain death for a Settler, because dying was discounted too. The shipped rule charges the full price for dying and 40% for wounds. Hurt barbarians also rest until 80 health.

**The shipped version against the old one,** 360 paired games (seeds 4445001-4445120 and 4446001-4446240), with 95% intervals for the difference:

| Per game | Before | After | Difference |
| --- | --- | --- | --- |
| Gold from pillage and cities | 292 | 390 | +98 (35 to 163) |
| Empire units killed | 8.3 | 10.5 | +2.2 (1.2 to 3.2) |
| Barbarians killed by the reply to their own attack | 2.9 | 1.9 | -1.0 (-1.3 to -0.7) |
| Cities burned | 1.5 | 1.9 | +0.4 (0.2 to 0.6) |
| Units and Settlers empires lost before turn 50 | 0.72 | 0.86 | +0.14 (0.02 to 0.25) |
| Cities burned before turn 50 | 0.10 | 0.15 | +0.05 (0.02 to 0.09) |

No people's win rate changed measurably, and games are about as long. Barbarians are a little more dangerous, early as well as late.

**The attackers that still die are mostly not bad choices.** In 8 traced games, nearly all had been hit by fire earlier in the same turn, or met a unit moving toward them. Turns are simultaneous, so a raider cannot know. Do not try to tune this to zero.

**To improve them further,** `BarbarianTelemetry` in each game report counts attacks, attackers lost, pillage, burn and loot Gold, and early losses. Compare those on paired seeds with `ai-bench.yml`.
