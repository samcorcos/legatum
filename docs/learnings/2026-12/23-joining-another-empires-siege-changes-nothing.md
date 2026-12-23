# Marching on the city another empire is besieging changes nothing

**Date:** 2026-12-23. **Issue:** #2134. **Pull request:** #2700. **Deleted, never merged:** the Hard gene `joint_target`.

`joint_siege` (counting another empire's units in the siege forecast) is the one change that has moved the war-scale rows. The next idea was to build on it: when a march picks which city of an enemy to attack, prefer one that another empire at War with the owner is already at.

**The gene:** in `military.rs::campaign_target_for`, each unit that `joint_siege` would count added 60 priority, up to 4 units, on a base of 100. Four units make a city worth more than three times as much. The march and siege gates were unchanged.

**Test:** six-player Hard games with random lineups, base master 893ac1274, 0 panics.

Every seat with the gene against none, 1,200 seeds each time (runs 51240348486, seeds 410001 to 411200, and 51244224454, seeds 420001 to 421200):

| | Off | On |
| --- | --- | --- |
| Starts facing three or more teams, loses a city within 30 turns (first seeds) | 55.1% | 55.7% |
| The same (second seeds) | 57.4% | 58.2% |
| Two or more enemy armies at its cities, loses a city within 30 turns (second seeds) | 46.6% | 47.4% |
| The same, cities after 30 turns | 0.892x | 0.886x |
| Samples with two or more enemy armies at a defender's cities | 11,864 | 11,948 |

- **Paired by seed,** defenders with two or more armies at their cities keep fewer cities on 212 seeds and more on 203: noise.
- **Head to head,** gene seats won 1,193 games and plain seats 1,207, both ways round on 1,200 seeds (run 51240350975).
- **It rarely matters.** On the other 766 of those 1,181 seeds the figure is identical with and without it. A likely reason, not traced: few enemy cities are in marching range at once, so there is seldom a choice to change.
- **Limits:** Hard-only games, one weight (60). `human_bench.py` was not run, because the gene failed first.
- **What this leaves for #2134:** eight planner genes have now failed there. Do not try another way of picking or releasing the march without new evidence of what stops it.
- **Measuring tip:** in the sim's balance rows, `at_front` counts an empire's own units at each enemy's cities. For armies at a defender's cities, read the other empires' `at_front` entries for that defender. Reading it the wrong way round gives a flat, meaningless table.
