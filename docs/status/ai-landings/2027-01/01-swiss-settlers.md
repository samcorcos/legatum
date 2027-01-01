# Normal Switzerland, 1 January 2027

Rejected [#4973](https://github.com/samcorcos/legatum/issues/4973). No AI change shipped. The [discovery run](https://github.com/samcorcos/legatum/actions/runs/53094563919) compared `b0044183254ada66685c7133a2f70cc906a51dc1` with `ab3498ef0bab1f8f90fe456883936aa84962a592` (Settler weight 140 and temporary [choice diagnostics](../../../learnings/2027-01/01-swiss-settlers.md)). Both reports used six Normal players drawn from all peoples without replacement. All 1,024 pairs covered seeds 2701020001–2701021024 with zero panics. The 536 games without Switzerland matched apart from runtime.

| Swiss measure | Weight 100 | Weight 140 |
|---|---:|---:|
| Wins in 488 appearances | 36 (7.38%) | 45 (9.22%) |
| Mean VP share | 15.05% | 14.83% |
| Cities held on turn 100 | 4.482 | 4.510 |
| Losses within 30 turns per founding | 451/3,034 (14.86%) | 467/3,044 (15.34%) |
| Eliminated by turn 80 | 6.35% | 6.35% |
| Survived | 90.37% | 90.16% |

The observed win gain was 1.84 percentage points, with 26 gains and 17 losses (exact two-sided McNemar p = .222). The paired 95% interval was −0.79 to +4.48 points using 1.96 standard errors of the paired differences. Athens lost 14 wins in 498 appearances (8 gains and 22 losses, unadjusted p = .016).

Every Swiss game reached turn 100. Eliminated seats counted as zero cities. Losses count capture events, which may include recaptures. The change passed the two-point limits on early losses, elimination and survival. It missed the minimum gain of 0.25 cities and VP share fell. The focused defence test passed. We stopped before held-out verification and the human benchmark.
