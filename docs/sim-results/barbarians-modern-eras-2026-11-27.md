# Barbarian Modern era comparison

## Modern roster on master at rules 77 (2026-12-01; the branch measured as rules 78, landed as 80)

Paired seeds 8700001–8701000, eight empires, Hard, Standard speed, barbarians on, 1,000 games per arm, `legatum-sim --games 1000 --seed 8700001 --difficulty hard --barbarians true`. Control is master at rules 77 (`9da88266`); the candidate is the Modern-roster branch. Both arms finished with zero panics and no city lost to barbarians.

| Measure | Master (rules 77) | Modern roster |
| --- | ---: | ---: |
| Empire units killed by barbarians/game | 7.009 | 13.534 |
| Settlers captured/game | 0.728 | 0.818 |
| Camps spawned / cleared / dispersed per game | 14.15 / 7.51 / 0.78 | 12.90 / 5.77 / 0.78 |
| Barbarian units killed/game | 106.2 | 105.2 |
| Mean / median game length, turns | 229.7 / 226 | 229.8 / 226 |
| Wins by VP / by capitals | 970 / 30 | 965 / 35 |
| VP holds broken / started | 433 / 1506 (28.8%) | 299 / 1352 (22.1%) |
| Comebacks (winner broke an earlier hold) | 152 | 123 |
| Best / worst faction win share | Celts 15.5% / India 7.4% (2.09×) | Athens 16.7% / Sparta 7.2% (2.32×) |

Modern-roster empire unit losses by world era (units and captured Settlers per game; master does not record eras): 0: 0.21, 1: 1.33, 2: 1.28, 3: 2.21, 4: 2.09, 5: 2.54, 6: 2.31, 7: 1.75, 8: 0.64.

Across eight empires the extra losses are under one unit per empire per game, spread over the Renaissance to Modern eras, with no city losses and no change in game length. The faction ratio moved within sampling noise (each faction's share has a standard error near 1.1 points at this sample). The same seed produced the same winner in 565 of 1,000 pairs, the usual divergence of any rule change. The lasting signals are fewer cleared camps and fewer broken VP holds (28.8% to 22.1%), which points at armies spending more of the late game on camps. The design review weighs that against pillar 11.

## Earlier run on rules 66 (2026-11-27)

Paired seeds 8700001–8702000, eight empires, Hard, Standard speed, barbarians on, 2,000 games per arm on the AWS build box. Public master and the Modern roster used identical read-only event counters. Both arms finished with zero panics. World era is the highest era reached by at least half the living empires. Unit losses include battle deaths against barbarians and Settlers they capture; camp clearings exclude border dispersals. The source reports are in the supervisor's run artifacts (`barb-control-results` and `barb-modern-results`).

| World era | Empire units lost to barbarians/game, master | Modern roster | Barbarian city losses/game, both |
| --- | ---: | ---: | ---: |
| 0 | 0.218 | 0.218 | 0 |
| 1 | 1.310 | 1.310 | 0 |
| 2 | 1.206 | 1.206 | 0 |
| 3 | 2.021 | 2.249 | 0 |
| 4 | 1.366 | 1.915 | 0 |
| 5 | 0.750 | 2.513 | 0 |
| 6 | 0.409 | 2.401 | 0 |
| 7 | 0.248 | 1.926 | 0 |
| 8 | 0.230 | 1.081 | 0 |

| Other measure | Public master | Modern roster |
| --- | ---: | ---: |
| Camps cleared/game | 8.929 | 6.846 |
| Camps spawned/game | 15.947 | 14.526 |
| Empire units killed by barbarians/game, all eras | 7.099 | 14.004 |
| Mean / median game length, turns | 249.08 / 243 | 248.00 / 240.5 |
| Best/worst positive faction win ratio | 2.909 | 3.373 |
| VP holds broken / started | 919 / 2920 (31.5%) | 593 / 2621 (22.6%) |

Late camps are substantially more dangerous to field units, especially in eras 5–7, but did not take cities or lengthen games. On the same seed, the winner was unchanged in 1,128 of 2,000 games; 1,770 pairs ended by VP in both arms. The drop in cleared camps and broken VP holds is a warning: empires may be avoiding or failing to remove late camps, and the stronger roster may make the VP race easier for leaders to complete. Faction balance was already outside the 1.5× project target on master and worsened in this comparison. These aggregate results do not isolate that shift to barbarians; inspect late-camp persistence before choosing whether late spawns need a compensating limit. No balance acceptance is claimed yet.
