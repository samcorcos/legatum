**Battle search uses public army points for map units (#4423, 2026-12-31).**

Battle search subtracted ten times a unit’s strength from a score that counts army points. A wounded unit cost as much to lose as a healthy one. Search now compares each combat unit’s core army points before and after the fight, so damage, promotions and rounding count the same way as on the scoreboard. Production costs and search budgets are unchanged. Aircraft are tracked separately in #4443.

In [300 paired six-player Fast Hard games](https://github.com/samcorcos/legatum/actions/runs/52863263082) against `be8a55bcc9`, the rotating seat won 52 games, up from 49. It gained 25 wins and lost 22 (exact McNemar p = 0.77). We measured no loss, but the sample cannot establish a strength gain or rule out a small regression. We did not benchmark Live Hard.

The [full human gate](https://github.com/samcorcos/legatum/issues/4423#issuecomment-8238496928) passed. Both builds stopped the Proxy 16/16 times and held or won 110/224 checkpoint runs. The five pooled recorded-game measures were unchanged. The recorded games and the seat being scored in checkpoints skip tactical search. Only the checkpoint rivals and the Hard seats facing the Proxy exercise this change in that suite.
