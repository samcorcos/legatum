# A wounded unit beside a city under assault should hold its tile

Lead 1 of the [nonlethal sortie comparison](02-nonlethal-defensive-sortie.md) ([#482](https://github.com/samcorcos/legatum/issues/482)): default Hard pulled two 25 HP Byzantine Spearmen away from a capital that three Keshigs were attacking, and that did worse than holding.

**Cause.** `tactics.rs::recover_wounded` sends every unit below `recover_hp` (45 for Byzantium) that stands in a visible enemy's reach to `safer_tile`, the reachable tile with the lowest exposure key. With Keshigs (4 moves, range 2) next to the city, no reachable tile is out of reach, so it picks the least-exposed one: the far side of the city. That move gives up the turn's heal (+20 in own land) and fortification, and it frees the two tiles between the screen and the city. On the next turn all three Keshigs attack the city instead of the Spearmen (a trace of the 40 HP case: 200 to 118 to 22 to 0 HP in three turns). The Spearmen were still wounded and still exposed, so they kept retreating every turn and never came back.

**Measurement.** `crates/ai/tests/wounded_withdrawal.rs` is the paired harness: a 14×12 grassland map at turn 60, Byzantium against the Mongols, both with every Ancient and Classical technology, 100 Gold and three garrisoned cities, legacy all-war. Each cell ran 32 paired dice seeds (`9001 + 7919 × salt`) for five turns of full `resolve_turn`, with every order set validated. Mongol modes: adaptive (default Hard) and screen (the Keshigs hold and shoot the weakest Byzantine unit in range). Byzantine arms: Retreat (the former default), Hold (the Spearmen skip on turn 1, then Retreat), and the new rule. Cities lost out of 32 against the adaptive opponent:

| Layout | Retreat | Hold | New rule |
|---|---|---|---|
| West, Spearmen 25/25 (the original control) | 32 | 22 | 22 |
| West, 40/40 | 32 | 0 | 0 |
| South (rotated), 30/30 | 32 | 19 | 19 |
| East (rotated, toward own cities), 25/25 | 32 | 18 | 18 |
| West 25/25, not the capital | 32 | 14 | 14 |
| West 25/25, Spearman garrison | 32 | 32 | 32 |
| West 25/40, screen at 70 HP | 0 | 0 | 0 |
| West 40/40, two Keshigs | 32 | 30 | 32 |
| West 25/25, one Keshig | 0 | 0 | 0 |

In no cell did the new rule lose a city that Retreat kept. Against the standing screen, no arm lost the city except Retreat in the 25/40 layout (7 of 32; Hold and the new rule 0). The cost is the wounded units: against a screen that only shoots, holding loses up to one more Spearman per run (Retreat kept 1.00 alive on average in most layouts, Hold and the new rule 0.00). The original note's harness was not committed and its exact numbers differ (screen mode Hard 8/32 there, 0/32 here); this harness reproduces the adaptive result (32/32 against 20-22/32).

**Change.** Gene `wounded_screen_hold` (default 2): in `recover_wounded`, a wounded military unit beside an own city holds (`hold_or_upgrade`) instead of retreating when the visible fire and charges that can reach that city this turn could break it, at their worst roll (`tactics.rs::worst_city_damage`, factored out of `city_shield`), within two turns. One Keshig does not trigger it (its worst roll is under half the 200 HP city), so in that control the Spearmen still recover and survive (1.00 against Hold's 0.09). Value 3 measured identically in every cell except the one-Keshig control, where it held and lost the Spearmen as Hold did. Own view only; no rule, order or save change. It moves the `scripted_hard_city_fire_tape` runner pin (`crates/sim/tests/pins.json`), so the default fires in a full game; the three mixed default AI tapes are unchanged.

**Not yet shown.** The designer-seat gate (`tools/hill-climb/README.md`) needs the private tapes, which this environment does not have, so the default is a draft candidate until it runs. The rule is general (any faction, any city, every difficulty), and these are synthetic early-war positions with one opponent faction.
