# Normal AI, 1 January 2027

Rejected the one-turn escorted exit in [#5027](https://github.com/samcorcos/legatum/issues/5027). The trial missed the [target set before the test](https://github.com/samcorcos/legatum/issues/5027#issuecomment-8277469469) on the recorded opening. Removed the trial and its tests. No AI change remains.

On `7ca7533755494c415e2039cee081a5cc1cba5fa4`, a synthetic Settler stayed home beside a spare Spearman and the city ordered another Settler. The candidate sent the pair to the same stop, kept the capital guard and ordered a Spearman when the spare was missing. It waited against two riders and on open ground where one rider could reach every stop. All three test functions passed.

I applied the same planner patch to the recorded rules at `999beb8c4c273ade7bd68253d7e290b2a1fa3af6` and used Live Normal with its own view. Recorded state hashes matched through turn 54. Both planners matched all 48 recorded Settler orders, including 33 waits in turns 17–36. Giving each planner control from turn 17 with the other seats' orders fixed produced the same second Settler order on turn 20, declaration on turn 36 and second city on turn 53. The trial required a second city before turn 36 without losing a Settler.

The [route analysis](../../../learnings/2027-01/01-pinned-settler.md) explains why the tested fallback could never select the legal turn-20 route. The replay failed before the human checkpoints, timing or hosted discovery and confirmation games. One deterministic opening provides no population estimate or confidence interval.
