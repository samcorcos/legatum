# Normal Byzantium, 1 January 2027

Rejected [#5003](https://github.com/samcorcos/legatum/issues/5003). No AI change shipped. The [paired screen](https://github.com/samcorcos/legatum/actions/runs/53105608273) compared `b858f624b620e753f8366f388eb1a7eb241034a1` with `0bb63cad3ce0fd579b6bd506b4e329e6112a68ba` on seeds 2701050001–2701051024. Both arms used six Normal seats drawn without replacement from all peoples. All 1,024 pairs finished without panics. All 556 games without Byzantium matched apart from runtime.

| Across 468 Byzantine seats | Baseline | Build time forecast |
|---|---:|---:|
| Wins | 44 (9.40%) | 45 (9.62%) |
| Mean VP share | 14.52% | 14.89% |
| Survived | 85.9% | 87.0% |
| Walls of Constantinople by turn 200 | 227 | 284 |
| Break the great siege scored by turn 200 | 172 | 240 |
| Break the great siege scored by game end | 312 | 339 |
| Mission VP at game end, total | 2,423 | 2,482 |
| Siege restarts | 577 | 473 |
| All other mission restarts | 2,056 | 2,128 |

The observed win gain was 0.21 percentage points. Seven games flipped to a win and six to a loss (exact two-sided McNemar p = 1). At those rates a rough estimate for a paired 95% interval to exclude zero is 1.96² × 13 × 1,024 / (7 − 6)², about 51,000 random games. That exceeds the 8,000-pair limit. We stopped before held-out verification and the human benchmark. See the [decision analysis](../../../learnings/2027-01/01-byzantine-siege.md).
