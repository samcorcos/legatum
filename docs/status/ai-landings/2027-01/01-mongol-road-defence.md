# Normal Mongols, 1 January 2027

Rejected the combined road defence and settlement trial [#5026](https://github.com/samcorcos/legatum/issues/5026). No AI change remains. [The plan](https://github.com/samcorcos/legatum/issues/5026#issuecomment-8276958012) required a rise in VP share before confirmation. The [paired screen](https://github.com/samcorcos/legatum/actions/runs/53112993301) compared `e1b57767fb4558b0cc5c6af6d3c0256d3ba886be` with `faa9502c01fff70281c2777e72f6e0daacc78c93` on seeds 2701513001–2701514024. The [decision analysis](../../../learnings/2027-01/01-mongol-road-defence.md) explains the two changes.

Both runs below used six Normal seats drawn at random without replacement from all peoples. The intervals use the standard error of paired win differences. The p-values use exact two-sided McNemar tests.

| Test | Paired games | Baseline Mongol wins | Trial Mongol wins | Trial gain in percentage points (95% interval) | Wins gained / lost | p | VP share change in points |
|---|---:|---:|---:|---:|---:|---:|---:|
| Road defence and settlement | 1,024 | 65/459 | 75/459 | +2.18 (−1.59 to +5.95) | 44 / 34 | 0.308 | −0.09 |
| Historical Keshig disabled | 2,048 | 188/995 | 182/995 | −0.60 (−3.64 to +2.44) | 116 / 122 | 0.746 | −1.04 |

The observed win increase in the first row was uncertain. VP share fell, so we did not run a held-out confirmation. The full paired human benchmark passed. Both arms stopped the Proxy in all 16 games. Checkpoints fell from 112/224 to 110/224 (p = 0.50). All four recorded games ran with 64 salts per mode. The pooled conquest and counter rates were unchanged and the race averaged 4.7 cities in both arms.

The [historical comparison](https://github.com/samcorcos/legatum/actions/runs/53112538818) used `999beb8c4c273ade7bd68253d7e290b2a1fa3af6` and `f9351754213f5ef32a56289257f481fac2637247` on seeds 2701510001–2701512048. Only the simulator switch for the old Keshig changed. The ordinary Cataphract had a different cost as well as losing the bow. The AI survived in 87.04% of games with the old Keshig and 83.12% without it. The win difference was uncertain. This does not measure the effect of the later unlock in #5005.

All 64 reports across the two comparisons matched the planned seeds and paired rosters, with no panics. The 565 screen pairs and 1,053 historical pairs without Mongols matched on winner, duration, final city counts, survival and VP.

The road trial raised mean Mongol cities at turn 100 from 4.69 to 4.97. Recorded foundations through turn 150 rose from 3.82 to 5.04 per seat. Over the whole game, captures barely moved (4.62 to 4.63), losses rose from 4.72 to 5.03 and survival fell from 81.48% to 80.39%. Mean final population rose from 75.59 to 82.22. VP share moved from 14.34% to 14.25%.
