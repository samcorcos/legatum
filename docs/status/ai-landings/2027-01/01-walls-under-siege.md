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

[Hosted benchmark](https://github.com/samcorcos/legatum/actions/runs/53179919952) compared d6b1be3f4e with 3c3ef0d3be on seeds 521301 through 521360. All 60 pairs had the same six Normal seats drawn from the full roster. Both builds finished every game without a panic.

| Measure | Previous | With siege construction |
|---|---:|---:|
| Games with a capture before turn 60 | 50 | 40 |
| Captures before turn 60, including recaptures | 100 | 64 |
| All captures | 1,048 | 880 |
| Median length in turns | 264 | 282 |

Early captures decreased in 30 pairs, stayed the same in 26 and increased in four. The longer games are worth watching in human play. Factions appeared only 23 to 31 times each. The observed win rates ranged from 3.4% to 31.0% before and 6.7% to 28.6% after. The sample is too small to rank factions.

### Later sieges

In a separate test an Indian city without a garrison spent 60 Production each turn on its existing Walls. The same ranged units attacked from two tiles away for up to 12 turns. At level III, six Crossbowmen without Siege failed to breach. With Siege they broke through on turn one. At level V, three Field Cannons breached on turn three. At level IX, two Combat Drones took seven turns and three took two. Repairing bought time against small forces. None of these cases calls for limiting the city's output.

### Separating rule changes from AI decisions

The first paired human benchmark flagged fewer losses of a human city by turn 60 in the recorded openings. The AI took a city in 26.6% of replays before this change and 20.7% after. The previous AI with the new rules and only the new struct fields added reached 21.1%. The change mainly came from the rules.

With the new rules on both sides, the first AI revision let the scripted rush capture a city more often on rome-2 (35 of 64 runs, up from 24). Walls alone lost in the fixed positions too. The revised AI prioritizes a defender when a siege reaches an empty city and leaves reinforcement to the defense plan.
