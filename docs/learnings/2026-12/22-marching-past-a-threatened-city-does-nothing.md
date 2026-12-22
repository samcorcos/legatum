# Letting Hard march past a threatened city changes nothing

**Date:** 2026-12-22. **Issue:** #2134. **Pull request:** #2411. **Deleted:** the Hard gene `campaign_past_threat`.

On Hard, `campaign` (`crates/ai/src/military.rs`) stops before choosing a target when any own city is short of defenders. The home-defence measurement on #2134 found it stopping there on 37 / 59 / 79% of samples with one, two and three or more wars, and proposed letting the other units march. The gene did that: while a city was short, only units within 6 tiles that could reach it stayed. Base master bc58aaa53, candidate a1c9728a8, rules 163.

| Check | Without | With |
| --- | --- | --- |
| Facing three or more teams: loses a city within 30 turns | 45% (n = 397) | 46% (n = 398) |
| Facing two teams: the same | 39% (n = 829) | 36% (n = 867) |
| 3 or more units at a front, three or more wars | 76.3% of samples | 76.4% |
| Free units, three or more wars | 0.51 | 0.54 |

These are 200 paired six-player Hard games (seeds 340001 to 340200, all 13 factions at random). The last two rows count balance rows from turn 60 with an enemy city within 6 tiles.

- **Win rates:** 1,280 paired games in two hosted runs (50940686891, 50940689969), 0 panics. One of 26 faction results is below p = 0.05 (Germany -5.2 pp, p = 0.044, in the second run); it was +1.9 pp in the first. Every seat had the gene, so this shows balance between factions, not strength.
- **Human gate:** `human_bench.py` prints `Gate: PASS`, with no change in any checkpoint win rate.
- **Why, as far as the counts show:** there is little to release. An empire with three or more wars has about half a free unit, so the check stops a march that has no army behind it. It fits `21-no-spare-army-at-war.md`: a looser march gate does not help. Do not retry one.
- **Next step for #2134:** more field army per empire (the share of Production spent on it), not where the existing units may go.
