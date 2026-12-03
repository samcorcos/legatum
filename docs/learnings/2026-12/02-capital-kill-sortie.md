# A kill sortie beside the capital keeps it more often than holding (#482, lead 3)

2026-12-02, rules 85, master `85920449`.

**Question.** The nonlethal-sortie diagnostic (`02-nonlethal-defensive-sortie.md`) left a lead: when Hard's `focus_fire` orders a kill attack out of a capital that the rest of the adaptive opponent can still reach, does the attack cost the capital?

**Method.** A committed paired harness, `crates/ai/tests/capital_kill_sortie.rs`, built on the lead-1 setup (`wounded_withdrawal.rs`). The map was 14×12 grassland at turn 60, Byzantium against the Mongols, with Ancient and Classical technologies, 100 Gold, three garrisoned cities each, and legacy all-war. Full-HP Byzantine Spearmen stood beside the capital at `(6,4)`. The Keshig screen stood at `(4,5)` (the wounded target), `(3,5)` and `(4,6)`. The layouts varied the target's HP (50, 35, 20), the capital's HP (200, 100), the garrison (Horseman or Archer), the number of Spearmen (one, two, three), and the direction (west, or rotated to the south). A control left the target alone. Three Byzantine first-turn arms:
- **Hard**: the shipped brain.
- **Hold**: the Spearmen skip the first turn.
- **Unreached**: Hard's attacks are kept only when no other visible enemy unit could reach the attacker's end tile next turn (its moves plus range, from Byzantium's own view).

After the first turn, both sides replanned with default Hard from their own views for five turns, each turn resolved with the full `resolve_turn`. The Mongols ran adaptive (default Hard) or as a screen (the three Keshigs hold and shoot the weakest Byzantine unit in range). Each cell used 32 paired dice seeds (`9001 + 7919 × salt`), and every order set passed validation. The full grid runs in about a minute in release mode.

**Result.** Capital lost out of 32 runs (mean defenders lost: Spearmen plus garrison; mean screen units killed). Hard attacked on turn 1 in every run of every layout.

| Layout | Adaptive: Hard | Adaptive: Hold | Adaptive: Unreached | Screen: Hard | Screen: Hold |
|---|---|---|---|---|---|
| T50 | 0 (0.03; 0.97) | 32 (3.00; 1.00) | 32 | 0 (2.00; 1.00) | 0 (1.00; 1.00) |
| T35 | 0 (0.00; 1.00) | 12 (1.62; 0.00) | 12 | 0 (2.00; 1.00) | 0 (1.97; 1.00) |
| T20 | 0 (0.00; 1.00) | 14 (1.31; 0.00) | 14 | 0 (2.00; 1.00) | 0 (2.00; 1.00) |
| T50, capital 100 HP | 20 (2.25; 0.97) | 32 (3.00; 0.00) | 32 | 0 (2.00; 1.00) | 0 (2.00; 1.00) |
| T35, capital 100 HP | 20 (2.25; 1.00) | 32 (3.00; 0.00) | 32 | 0 (2.00; 1.00) | 0 (2.00; 1.00) |
| T50, Archer garrison | 0 (0.00; 1.00) | 0 (0.00; 0.00) | 1 | 0 (2.00; 1.00) | 0 (2.00; 1.00) |
| T35, one Spearman | 0 (0.00; 0.19) | 0 (1.00; 0.00) | 0 | 0 (1.19; 0.19) | 0 (1.00; 0.00) |
| T50, three Spearmen | 0 (1.72; 1.25) | 0 (2.09; 0.97) | 0 | 0 (2.00; 1.00) | 0 (2.00; 1.00) |
| South T35 | 0 (1.00; 1.00) | 0 (0.97; 0.97) | 0 | 0 (2.00; 1.00) | 0 (1.97; 1.00) |
| T35, lone target (control) | 0 (0.59; 1.00) | 0 (0.00; 0.00) | 0 (= Hard) | 0 (0.59; 1.00) | 0 (0.00; 1.00) |

Against the screen, Unreached matched Hold in every layout except the Archer garrison and the control, where it matched Hard; no arm lost a capital there. In the Archer layout, the Hold arm still let the garrison shoot, because Hold replaces only the Spearmen's orders.

- Across 640 paired runs, no arm kept a capital that Hard lost. Hard kept the capital where Hold lost it in 32, 12, 14, 12 and 12 runs (the last two in the 100 HP layouts).
- Against the adaptive opponent, the Keshigs do not stay. On turn 1 they leave the screen, go around the capital, and attack it with two Mongol Spearmen from the cities over the next turns. A kill on turn 1 removes one of those attackers, and the remaining force cannot break a 200 HP capital within five turns. With the target alive, it can: Hold lost the 200 HP capital in all 32 runs at T50.
- Against the standing screen, Hard keeps every capital. It loses about one more Spearman than Hold at T50 (2.00 against 1.00), because the attackers stand on the target's tile inside the other Keshigs' range.
- The Unreached rule holds whenever another Keshig is in reach, which is almost always in a screen. So it behaves like Hold and inherits its losses.

**Difference from the earlier entry.** The nonlethal diagnostic reported that at target HP 50 and 35, Hard lost the capital in 8 of 32 runs against 0 for Hold. That arena was temporary and uncommitted (rules 84). This committed harness at rules 85 does not reproduce that result. In the matching layouts (T50 and T35, 200 HP capital, Horseman garrison), Hard lost 0 and Hold lost 32 and 12. The cause of the difference is not known. This harness is the one to rerun.

**Conclusion.** No rule or gene change. Hard's kill attack out of a reachable capital is the better order in every layout tested. Holding, and the "attack only where unreachable" rule, lost capitals that the kill kept, and they never kept one that it lost. The remaining weak spot is a capital already at 100 HP against a full adaptive force: it fell in 20 of 32 runs even after the kill. That points back to keeping a capital's HP and garrison above the line where one assault takes it, not to sortie choice. These results come from one map family, and dice account for all variation within a cell.
