# AI orders for closed land, 1 January 2027

The planner keeps valid routes and orders the rest of the column out from the front, even when it has no plans for War. A blocked unit waits. A Station no longer gives rivals passage, so the Mongols no longer wait for a larger army or a garrison before starting one.

[Paired six-player Normal games](https://github.com/samcorcos/legatum/actions/runs/53121628134) compared `b0de3dfc` and `573f1031` on seeds 731901 through 732220. The runs used identical random faction rosters, four threads per shard and no speed profile. All 320 pairs finished. Both runs took place before #5180 changed when technologies arrive. Both the change to the Station and the movement rule were active. These games preceded the fix that lets a column follow a friend still marching on a saved route outside the border.

| Measure | Before | After | Paired change |
| --- | --- | --- | --- |
| Mongol wins | 19/151, 12.6% (7.5–18.1%) | 23/151, 15.2% (9.6–21.3%) | +2.6 points (−4.1 to +9.4) |
| Highest minus lowest faction win rate | 23.3 points (19.0–32.7) | 23.6 points (16.8–33.5) | +0.3 points (−9.5 to +8.4) |
| Whole turn including all six AIs | 20.91 ms (19.43–22.27) | 21.08 ms (19.64–22.46) | +0.83% (−0.31 to +1.88%) |

Sparta led both runs. India was last before the change and the Aztecs after it. The Mongols gained 16 wins and lost 12 on the paired seeds (two-sided McNemar p = 0.572).

Three other factions had uncorrected p-values below 0.05. The Celts gained 9.1 percentage points (p = 0.013), Egypt lost 9.8 (p = 0.024) and India gained 6.7 (p = 0.031). None meets the Bonferroni threshold of 0.05 divided by 13 for the 13 factions.

Intervals are 95% paired bootstrap percentiles from 4,000 draws. Resample games for wins and spread, recomputing the highest and lowest faction each time. Resample the 16 pairs of shards for total game time divided by turns. The change intervals include zero. There is too little evidence to attribute a win rate or speed change to these rules.

The workflow does not time scripted orders separately. We timed Normal AI orders for all living seats in release builds of the same two versions. Both received the same 18 sets of player views from a six-seat game on seed 731901, one set every ten turns. The builds took turns going first across 16 pairs. Each measurement discarded a warmup and took the median of three repetitions. Median order time for all seats was 5.13 ms before and 5.15 ms after. The median paired change was +0.61% (95% bootstrap interval −0.05% to +0.69%).
