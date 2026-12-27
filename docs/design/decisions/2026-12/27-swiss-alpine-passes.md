# Swiss Alpine Passes

[Decision and design review](https://github.com/samcorcos/legatum/issues/3353), 27 December 2026.

Switzerland can reinforce across a ridge that would divide another empire. The maintainer accepts a small win-share effect for Alpine flavor. Keep existing Gold rules, yields, and starting locations. Measure how often units enter ranges before considering a start preference.

Swiss units cross Mountains at Hills movement cost. Only Swiss Roadworks linking cities of the same empire can route through a peak. Other empires still need a usable road after conquest.

The maintainer chose to allow melee attacks from adjacent ground. Attackers unable to enter stay put, including after a kill. Swiss Settlers may shelter there even after losing their escort. Keep normal ranged sight and let a second ridge protect units beyond melee reach.

## First usage check

[48 paired eight-player Hard games](https://github.com/samcorcos/legatum/actions/runs/52024368812) compared the first implementation `0ba3c6a4f` with `8a230c61b`, seeds 78345–78392, Switzerland guaranteed a seat. Both arms finished without panics. The candidate recorded 1,197 entries from ordinary terrain onto a ridge in 44 games (median 16.5 per game). An entry can end in a retreat. There were 108 battles on peaks in 25 games and 159 Settler turns on peaks in 18 games.

Keep ordinary starts. The ability already sees frequent use. Switzerland won 7 of 48 games versus 5 of 48 on the baseline (six gains, four losses, paired p = 0.754). The sample cannot establish a balance change. The highest and lowest observed seat win rates were 23.8% and 3.6% on the candidate, versus 26.7% and 4.2% on the baseline. This small Swiss-only lobby sample should not be used to rebalance other factions.
