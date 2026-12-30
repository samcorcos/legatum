## 2026-12-30: Sparta’s opening can override containment

- In the [Sparta replay](https://github.com/samcorcos/legatum/issues/1103#issuecomment-8229854044), Fast and Live Hard both chose containment. Then `choose_rome_opening` sent the only Spearman to Ostia. Taking Rome instead would have removed the Mongols’ only victory point on their last hold turn.
- [#4346](https://github.com/samcorcos/legatum/pull/4346) reserved that capture. [Discovery](https://github.com/samcorcos/legatum/actions/runs/52834216950) found no significant regression. In [confirmation](https://github.com/samcorcos/legatum/actions/runs/52838996273), only four of 2,048 pairs changed the win count. Three favored the fix and one favored the baseline.
- We closed the PR without merging. The 95% confidence interval for the gain per seat included zero (−0.031 to +0.096 percentage points), and the patch added 492 lines including tests. When comparing candidate plans, check which orders survive the opening.
