## 2027-01-01 Build or reinforce Walls under attack (#5213)

Cities can use all their normal output on Walls after combat. The AI can keep building during a rush and reinforce behind a garrison. An attacker sees the unfinished bar and its share of the strength bonus. A city needs completed Walls to fire.

### Fixed positions

Run `cargo test --release -p legatum-core --lib walls_tests::early_rushes -- --nocapture` through legatum-run. The 117 positions vary the faction, the size of the army and the city's preparations on the same grassland map. Each starts at contact. The test uses combat resolution and 10 Production a turn for up to 12 turns. It leaves out travel, recruitment time, reinforcements and AI decisions. These results measure how the fight changes once the army arrives.

Three Mongol Horsemen used to take the city on turn 3 against one Archer whether the city had built 50% or 90% of its Walls. With the change, 50% delayed capture to turn 6 and 90% let the city defeat all three.

| Preparation when three attackers arrived | Mongol Horsemen | Spartan Spearmen | Roman Spearmen |
|---|---|---|---|
| Granary then Settler | Fell T2 | Fell T2 | Fell T2 |
| Two Archers before Masonry | Fell T3 | Fell T2 | Fell T4 |
| Two Archers starting Walls | Fell T4 | Fell T2 | Fell T4 |
| Half-built Walls alone | Fell T5 | Fell T3 | Fell T4 |
| Two Archers and half-built Walls | Held | Fell T4 | Held |
| Two Archers and 90% Walls | Held | Fell T6 | Held |
| Two Archers and finished Walls | Held | Held | Held |

In each hold the defenders destroyed all three attackers. Four Horsemen or Roman Spearmen won against two Archers and 50% Walls, but lost against 90%. Four Spartan Spearmen won even against finished Walls. Every group of six captured the city.

### Full games

[Hosted benchmark](https://github.com/samcorcos/legatum/actions/runs/53183579464) compared d6b1be3f4e with e5a808a4a7 on seeds 521301 through 521360. All 60 pairs used the same six Normal seats drawn from the full roster. Both builds finished every game without a panic.

| Measure | Previous | With siege construction |
|---|---:|---:|
| Games with a capture before turn 60 | 50 | 41 |
| Captures before turn 60, including recaptures | 100 | 67 |
| All captures | 1,048 | 909 |
| Median length in turns | 264 | 275 |

Early captures decreased in 28 pairs, stayed the same in 27 and increased in five. A faction appeared only 23 to 31 times, too few to rank factions reliably. The Mongols won once in 26 appearances before and never after. Sparta went from nine to 11 wins in 29 appearances. The capture totals include wars between other factions. The fixed positions above isolate mounted rushes.

Game length is worth watching in human play. The [first build](https://github.com/samcorcos/legatum/actions/runs/53179919952) raised the median from 264 to 282 turns. A [second build](https://github.com/samcorcos/legatum/actions/runs/53181826959) had a median of 267. Both used the same 60 seeds.

### Later sieges

In a separate test an Indian city without a garrison spent 60 Production each turn on its existing Walls. The same ranged units attacked from two tiles away for up to 12 turns. At level III, six Crossbowmen without Siege failed to breach. With Siege they broke through on turn one. At level V, three Field Cannons breached on turn three. At level IX, two Combat Drones took seven turns and three took two. Repairing bought time against small forces. None of these cases calls for limiting the city's output.

### Separating rule changes from AI decisions

The first paired human benchmark flagged fewer losses of a human city by turn 60 in recorded openings. The AI took a city in 26.6% of replays before this change and 20.7% after. The previous AI with the new rules reached 21.1%.

To separate the decisions from the rule change, we used the same new engine for both sides of the AI comparison. The control used d6b1be3f4e AI with only the new fields initialized in fixture, training and determinize. The candidate used e5a808a4a7. Each side played 16 proxy games, 224 checkpoint runs and four recorded games in three modes with 64 runs per mode.

When multiple production routines could start Walls during a siege, the Roman rush in rome-2 took a city in 35 of 64 runs, up from 24. The defense plan now decides alone while the city is under attack. It keeps working on existing defenses behind a garrison and trains a defender first in an empty city. Rome succeeded in 25 of 64 runs.

The full `tools/sim/human_bench.py report` comparison of the two AIs on the **same rules** returned `Gate: PASS`. Both stopped the proxy in 16 of 16 games. The recorded rush captured a city in 58.2% and 58.6% of runs, respectively. The AI took a human city in 21.1% and 19.9% of recorded openings. Comparing **both the new rules and the new AI** against the previous game still returned `Gate: FAIL` for that last measure alone (26.6% to 19.9%). Most of that drop was present with the previous AI on the new rules.

The AI met 110 of 224 checkpoint objectives, down from 115 (paired p = 0.0625). All five losses came in attacks. The six defense positions had no changes in wins. These two starts are worth watching in play.

| Attacking objective | Previous AI on new rules | 113c8c4 | e5a808a |
|---|---:|---:|---:|
| Sparta captures an Athenian city by turn 120 (`war-sparta-next-door-t101`) | 15/16 | 10/16 | 11/16 |
| Switzerland captures a Mongol city by turn 95 (`war-hollow-swiss-t76`) | 4/16 | 2/16 | 3/16 |

Of the seven runs lost on 113c8c4, Sparta recovered run 5 and still lost runs 2, 3, 6 and 15. Switzerland recovered runs 3 and 4 and lost run 12. Run numbers start at zero.
