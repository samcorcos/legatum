# AI orders for closed land, 1 January 2027

The planner orders a route for each stranded unit, even if it has no plans for War. It waits when blocked. A Station no longer gives rivals passage, so the Mongols no longer wait for a larger army or a garrison before starting one.

[Paired six-player Normal games](https://github.com/samcorcos/legatum/actions/runs/53115113532) compared `e1b57767` and `f9abdcb9` on seeds 731901 through 732220. The runs used identical random faction rosters, four threads per shard and no speed profile. All 320 pairs finished. Both the change to the Station and the movement rule were active.

| Measure | Before | After | Paired change |
| --- | --- | --- | --- |
| Mongol wins | 28/151, 18.5% (12.4–25.0%) | 32/151, 21.2% (14.7–27.8%) | +2.6 points (−4.8 to +9.9) |
| Highest minus lowest faction win rate | 22.9 points (17.1–31.9) | 20.0 points (17.4–29.0) | −2.9 points (−9.5 to +7.4) |
| Whole turn including all six AIs | 19.88 ms (18.58–21.18) | 19.92 ms (18.66–21.21) | +0.19% (−1.18 to +1.70%) |

Sparta led both runs. The Aztecs were last before the change and Switzerland after it. The Mongols gained 18 wins and lost 14 on the paired seeds (two-sided McNemar p = 0.597).

Intervals are 95% paired bootstrap percentiles from 4,000 draws. Resample games for wins and spread, recomputing the highest and lowest faction each time. Resample the 16 pairs of shards for total game time divided by turns. The change intervals include zero. There is too little evidence to attribute a win rate or speed change to these rules.

The workflow does not time scripted orders separately. After rebasing on `7ca75337`, a release build timed Normal AI orders for all living seats. Both builds received the same 18 sets of player views from a six-seat game on seed 731901, one set every ten turns. The builds took turns going first across 16 pairs. Each measurement discarded a warmup and took the median of three repetitions. Median turn time was 3.94 ms before and 3.91 ms after. The median paired change was −0.41% (95% bootstrap interval −6.86% to +0.10%). A busy host slowed several baseline samples. This check found no measurable slowdown and does not establish a speedup.
