# Keeping healthy units out of heavy fire wins nothing

**Date:** 2026-12-22. **Issue:** #2134. **Pull request:** #2500. **Deleted, never merged:** the Hard gene `avoid_fire`.

`22-units-lost-as-fast-as-trained.md` found that most hurt units that die already stood where the enemy could kill them. So the idea was to act earlier: a healthy unit avoids ending its turn where the enemy can bring it under 60 health, unless the fight is worth it.

**The gene:** "healthy" is at or above the unit's recovery health (`recover_hp_for`), and the damage is the AI's own estimate (`incoming_at`).

- **Level 1, moves:** at War, a move that would end under such fire, and under more of it than staying, stops at the last tile of its route outside it, or stays.
- **Level 2, also standing:** a healthy unit left standing under such fire steps to the nearest tile outside it, unless it has a shot or stands on or beside one of our cities.
- **A fight worth it** is one the earlier passes chose: attacks, coordinated assaults and moves into or beside our own cities were exempt. So were retreats.

Hard already ships a milder form, `gather_hold` 50 (`crates/ai/src/focus.rs`), which was neutral on wins when it went in: it stops a move that would cost half the unit's health, after dividing the damage among our units nearby. Level 1 is that pass with the full damage and a stricter bar for healthy units.

**Test:** six-player Hard games with random lineups. The gene was in every other seat, then in the other three seats on the same seed. Base master 34d4b8ab9, seeds 390001 to 390600, 1,200 games a level, 0 panics. Runs 51017877904 (level 1), 51017882089 and 51027318196 (level 2).

| | Level 1: plain | gene | Level 2: plain | gene |
| --- | --- | --- | --- | --- |
| Wins | 590 | 609 | 610 | 589 |
| Cities at the end | 6.81 | 6.81 | 6.83 | 6.79 |
| Cities captured | 4.56 | 4.44 | 4.61 | 4.47 |
| Cities lost | 4.56 | 4.43 | 4.58 | 4.49 |
| Units, average | 9.06 | 9.25 | 9.05 | 9.31 |
| Units lost per 10 turns | 2.02 | 1.97 | 2.01 | 1.98 |

- **It saves few units and wins nothing.** The gene seats lose about 2% fewer units and field 2 to 3% more, but the win gaps are inside noise (z = 0.64 and -0.68 by seed). They also capture about 3% fewer cities and lose 2 to 3% fewer: a little more careful, no stronger.
- **Limits:** "units lost" is a military unit gone the next turn, disbanded units included, over all turns, not only at War. Units killed were not counted. Neither `human_bench.py` nor the war-scale rows were run, because the gene failed head to head first.
- **Stop tuning where single units stand.** Marching past a threatened city, a bigger quota, fighting back when doomed and avoiding heavy fire have now all failed for #2134. The one change that moved the war-scale rows is `joint_siege`, which counts another empire's units already at the target city.
- **Next step for #2134 (tested 2026-12-23, no effect: `23-joining-another-empires-siege-changes-nothing.md`):** build on that. When Hard picks which city of an enemy to attack, prefer one that another empire at War with that enemy already has units beside. Judge it on the war-scale rows of `tools/sim/diplomacy_metrics.py` first.
- **Measuring tip:** `ai-bench.yml` can play gene seats against plain seats. Push two throwaway branches, one with the gene in even seats and one in odd, and pass them as `baseline_ref` and `candidate_ref`. Its own summary does not split by seat, so read the shard files. Where a cloud session cannot download artifacts, have the throwaway build print one result line per game and read the job logs. Keep to about 60 games a shard: at 120, one of ten shards ran past the 30-minute limit on a slow runner.
