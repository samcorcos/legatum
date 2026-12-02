# A nonlethal sortie from the capital pays only against a screen that stays

On Rules 84 (`658da45c`), we tested the nonlethal case that [#482](https://github.com/samcorcos/legatum/issues/482) left open after the [focus-fire trace](01-defensive-focus-fire-valuation.md). Two healthy Byzantine Spearmen can jointly attack a visible Keshig screen in the same round. A Horseman garrisons the capital, which has 200 HP, so no capture is possible this turn. We compared three first-turn orders for the two Spearmen: default Hard, Hold, and the legal joint attack. After the first turn, both sides replanned with default Hard from their own views for five turns. Each turn resolved with the full `resolve_turn`.

The map was 14×12 grassland at turn 60. Both sides had Ancient and Classical technologies, 100 Gold, and three garrisoned cities, with legacy all-war. This setup had no purchases or upkeep disbands. Byzantium's capital was at offset `(6,4)`, with Spearmen at `(5,4)` and `(5,5)`. Keshigs stood at `(4,5)` (the joint target), `(3,5)`, and `(4,6)`. The target's HP ranged from 100 to 35. The Mongol side ran in two modes. In the adaptive mode, default Hard controlled every Mongol unit. In the screen mode, the three Keshigs held position and shot the weakest Byzantine unit in range, while Hard controlled every other Mongol unit. Each cell used 32 paired dice seeds (`9001 + 7919 × salt`). Changing the AI seed did not change any result. Every order set in the 6,720 turn resolutions passed validation, and no unit was disbanded.

Default Hard held at target HP 100, 80, and 65 because a kill was unlikely. Its results matched Hold exactly. At 50 and 35 HP, it chose the joint attack through `focus_fire`, which killed the target in 78–100% of runs. On the first turn, a joint attack that Hard declined improved the net HP exchange by 14–24 against the adaptive opponent and by 8–17 against the screen. Against the screen, a Spearman died in 3–11 of 32 runs.

Outcomes after five turns, capital captured out of 32 runs (mean screen units killed):

| Target HP | Adaptive: Hard (= Hold) | Adaptive: Joint | Screen: Hard (= Hold) | Screen: Joint |
|---|---|---|---|---|
| 100 | 0 (1.81) | 7 (0.78) | 1 (0.00) | 0 (0.19) |
| 80 | 0 (0.31) | 16 (0.50) | 31 (0.00) | 0 (0.97) |
| 65 | 0 (1.66) | 16 (0.03) | 0 (0.00), garrison lost 31/32 | 1 (1.00), garrison lost 1/32 |

When Hard already attacks, at target HP 50 and 35, holding instead was safer against the adaptive opponent. The capital fell in 0 of 32 runs, against 8 of 32 under Hard, and Hold killed 1.66 screen units on average, against 0.97–1.00. Against the screen, Hold and Hard both kept the capital.

Controls:
- **Unsafe sortie.** Both Spearmen started at 25 HP, and the target had 100 HP. Hard never attacked and pulled both units next to the capital in all 32 runs. The joint attack lost more Spearmen on the first turn (0.66 against 0 adaptive, and 2 against 1 against the screen) and never saved the capital. Holding beat Hard's withdrawal: the capital fell in 20 of 32 runs against 32 of 32 against the adaptive opponent, and in 0 against 8 against the screen.
- **Imminent capture**, using the [#658](https://github.com/samcorcos/legatum/pull/658) layout. The capital had 0 HP and a 20 HP garrison, and a 40 HP Keshig was charging it. Against the scripted charge, Hard chose the joint attack, killed the captor and kept the capital through turn five in all 32 runs. Hold lost the capital on the first turn in all 32 runs. Against the adaptive opponent, all three Keshigs charged the capital, and it fell on the first turn in every run under all three orders. In every run and both modes, Hard also ordered the 20 HP garrison out of the capital to recover; that order was the same in all three arms.

Conclusion: we did not find a safe gain from lowering the `focus_fire` bar for nonlethal defense. The joint attack improves the first-turn exchange, but a one-turn forecast misses the main effect, which depends on the opponent's next move. If the screen stays and keeps shooting, the attack saves the garrison and the capital. If the opponent adapts, the wounded attackers draw an assault, and the capital falls in up to half the runs. This answers the valuation question for this layout. The planner is not leaving safe value behind when it holds. These results come from one layout, and dice account for all variation within a cell. Several cells produced only a few distinct outcomes.

Three leads deserve their own paired tests before any change: Hard's withdrawal of wounded defenders next to a threatened capital, its order moving a wounded garrison out of a 0 HP capital, and kill attacks out of a capital that the adaptive opponent can still reach.
