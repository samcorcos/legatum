# A river-Food placement pass increased early growth disparity
<!-- 2026-12-07 | Design and map generation | Refs #1013 -->

Keep the shipped initial placement. Giving more starting capitals access to river tiles did not reduce the two-turn growth disparity identified by the [Rules 116 baseline audit](07-river-start-fairness.md).

## Comparison

The candidate made one deterministic pass over seats in an already legal layout. It considered one replacement per seat from the existing feasible pool. It minimized the maximum gap in projected river Food, then the sum of deficits relative to the wettest start, with the existing layout ranking breaking ties. A replacement had to improve that river score and preserve total river Food. The placement and quality constraints still applied. The resulting placement went through India's normal assignment and the usual terrain sculpting and validation. The experiment is preserved in commit `0ecd3ce4` in #1086.

Compare Rules 116 master `86c777c9` against the candidate on 88 eight-player Standard maps each on seeds 73001–73088 and 74001–74088. Use the original audit's balanced rosters, fixed growth orders and otherwise unchanged river-mask counterfactual separately for each generated layout. A river-driven gap is the difference between the largest and smallest number of turns the river saves to population 2 on that map.

| Metric | First cohort, base → candidate | Held-out cohort, base → candidate |
| --- | ---: | ---: |
| Maps with a river-driven gap of at least two turns | 83/88 → 85/88 | 82/88 → 85/88 |
| 90th-percentile spread in actual capital population-2 timing | 5 → 6 turns | 5 → 6 turns |
| Median actual capital population-2 timing | 9 → 8 turns | 9 → 8 turns |
| Capitals on a river center | 93 → 133 | 92 → 135 |
| Capitals with any river in the founding ring | 226 → 309 | 233 → 332 |
| Coastal capitals | 28 → 30 | 21 → 22 |
| Egypt median and 90th-percentile actual timing | 5 and 5 → 5 and 5 turns | 5 and 5 → 5 and 5 turns |
| Maps with a different accepted generation attempt | 11/88 | 8/88 |

The largest measured site-quality spread stayed at 24. Minimum quality was 136 → 136 in the first cohort and 143 → 135 in the held-out cohort, above the existing floor of 100. The first candidate cohort reproduced byte for byte on rerun.

The candidate missed the proposed 20-point reduction on both cohorts and made the actual 90th-percentile growth gap larger. The safer next experiment would score effective starting Food or growth disparity directly, with an explicit guard against broadening the fastest capitals' lead. Run it against the shipped generator before changing normal play.
