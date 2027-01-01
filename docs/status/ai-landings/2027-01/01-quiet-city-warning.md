# Normal AI, walled city production, 1 January 2027

Rejected. The [decision study](../../../learnings/2027-01/01-walled-city-warning.md) found fewer repeated orders for old units. No change to the AI remains.

The [hosted discovery run](https://github.com/samcorcos/legatum/actions/runs/53114392204) used 1,024 matched pairs, seeds 2701470001–2701471024, 16 shards of 64. Each game drew six distinct factions from all 13. All seats used scripted Normal, stored as Hard. Both arms finished every game without panics.

Both builds started from `e1b57767fb4558b0cc5c6af6d3c0256d3ba886be` and tested the warning change in `fc2402b8e9c15e2fb32995ebd4ed8a911fa2fb26`. In `b5ce125ea0601224f57d61a7ed294eba03e7241d` Switzerland, India, Byzantium, Germany, the Celts, the Mongols and Sparta used the change. In `652d7eecd39adb75b194adfa5eb3cfe439889fcd` the other six factions used it. Each seat therefore played the same map and opponents once with the change and once without. Opponents changed policy too. This measures relative performance in mixed games. The workflow's baseline and candidate columns reverse meaning for the first seven factions.

| Per seat, 6,144 pairs | Standard | Trial | Change and paired 95% interval |
|---|---:|---:|---:|
| Wins | 1,024 | 1,020 | −0.07 percentage points [−1.07, +0.94] |
| Mean VP share | 16.666% | 16.667% | +0.001 points [−0.165, +0.167] |
| Survived | 5,657 | 5,654 | −0.05 points [−0.58, +0.49] |
| Final population | 98.80 | 99.53 | +0.74 [−0.25, +1.73] |
| Final cities | 6.72 | 6.77 | +0.046 [−0.022, +0.114] |
| Final Gold | 635.33 | 628.44 | −6.89 [−34.52, +20.74] |

The change gained 455 seat wins and lost 459. The interval uses the mean of the six paired seat differences within each seed and 1.96 standard errors across seeds. This accounts for the six results sharing a game. The net win difference per seed was zero on 775 seeds, +2 on 122, −2 on 123, +1 on one and −1 on three. Sparta went from 129 to 117 wins in 461 appearances, −2.60 points [−6.72, +1.52]. Germany went from 46 to 64 in 488, +3.69 points [+0.54, +6.84]. These are exploratory comparisons across 13 factions. The overall estimate gave no reason to proceed to held-out confirmation.

All 19 threat tests passed with the trial. Eleven training checkpoints with two runs each held or won 12/22 on both arms, with no flips. These checks did not include the recorded-game or Proxy suites. The trial was reverted in `a85202f831bf70cd19651e512463fb310b37ad6f`.
