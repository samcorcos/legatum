# Early peacetime Archer: rush survival bought with cities (keep_walls = 2)

2026-12-11, PR #1272, rules on master `7ad1002`.

`keep_walls = 2` bundles three Hard production changes: keep Walls under way in `army_door_production`, keep a half-built ranged defender when Walls unlock, and train the first shooter in a pop-1 city that has its Granary while a border alarm is up. Paired `tools/sim/human_bench.py` runs (one build, `keep_walls` 1 vs 2 by `--base-params`, 64 runs per row) split the effect:

| arm | rome-2 storm conquest | rome-2 race cities | pooled race cities | defence checkpoints | gate |
|---|---:|---:|---:|---:|---|
| all three changes | 100% -> 0% | 4.9 -> 2.1 | 4.3 -> 3.5 | +9.4 pp (p = 0.02; held-out Germany 0 -> 56%) | FAIL (race cities, storm counter) |
| without the pop-1 shooter | 100% -> 100% | 4.9 -> 5.1 | 4.3 -> 4.3 | not run | PASS, no gain |
| pop-1 shooter only when an at-war rival army is within 6 hexes | 100% -> 100% | 4.9 -> 5.1 | 4.3 -> 4.3 | not run | PASS, no gain |

- The Walls-keeping changes alone do nothing measurable on the recorded games. All of the rush-survival gain comes from the early shooter.
- The shooter has to start before the rusher is visible (the rome-2 storm war starts on T20, and Lahore needs the Archer under way by about T14). Gating it on a visible at-war army removes the gain completely, and leaving it on a peacetime alarm costs the race nearly three cities on rome-2.
- So this is the rush-vs-greedy trade-off itself, not a production bug. A fix needs a better early read of who is actually coming (for example the rival's public army size or the Spartan/Roman opening signal), not a stricter or looser production rule.
