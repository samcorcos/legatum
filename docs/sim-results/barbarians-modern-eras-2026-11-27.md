# Barbarian Modern era comparison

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
