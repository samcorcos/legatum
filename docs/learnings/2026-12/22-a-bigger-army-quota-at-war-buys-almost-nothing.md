# A bigger army quota at War gives Hard almost no extra army

**Date:** 2026-12-22. **Issue:** #2134. **Pull request:** #2440. **Deleted:** the Hard gene `war_field_army`.

Empires at War have almost no spare units (`21-no-spare-army-at-war.md`), so the next idea was a bigger field army. The gene raised Hard's army quota (`desired_army` in `crates/ai/src/production.rs`) by 2 or 4 units for each enemy team at War with a known city within 6 tiles of ours. Base master a63fe136c, candidates 758a25d86 (2 units) and 2a6031041 (4 units).

200 paired six-player Hard games per arm (seeds 360001 to 360200, all 13 factions at random), 0 panics:

| Check | Without | +2 a front | +4 a front |
| --- | --- | --- | --- |
| Three or more enemy teams: loses a city within 30 turns | 57% (n = 249) | 52% (n = 224) | 57% (n = 233) |
| Two enemy teams: the same | 42% (n = 532) | 40% (n = 501) | 44% (n = 466) |
| Units, three or more wars | 12.2 | 12.6 | 12.7 |
| Units defending, three or more wars | 7.2 | 7.3 | 7.5 |
| Free units, three or more wars | 0.59 | 0.72 | 0.70 |
| Wars with 3 or more of our units there, three or more wars | 33% | 32% | 34% |

The first two rows are from `tools/sim/diplomacy_metrics.py`. The rest count balance rows from turn 60, and "wars" there means enemy players, at any distance.

- **The quota is not what limits the army.** With three or more wars, 4 more units a front added 0.5 units in all, and most of that went to home defence. The 5-point drop in the +2 arm is not there in the +4 arm, so read it as noise.
- **Win rates:** 640 paired games per arm (seeds 350001 to 350640, runs 50959930818 and 50959933868), 0 panics. Two of 26 faction results are below p = 0.05: Athens -5.9 pp at +2 (-2.0 at +4) and Germany -6.6 pp at +4 (-1.3 at +2). Every seat had the gene, so this shows balance between factions, not strength.
- **Not run:** `human_bench.py`, because the gene failed its own measure first.
- **Next step for #2134:** find out what does limit the army before adding another gene. On turns at War, count how often a city is below quota, and what it builds instead or why a unit is refused (upkeep, Gold, resources, a building worth more). Do not retry the quota.
- **Measuring tip:** `legatum-sim --ai-params` with the full `--print-ai-params` output does not play like shipped Hard, even with the same values: four of four games differed. The likely cause is the per-faction tuning, which the flag replaces (not traced). Compare arms with separate builds, not with that flag against the built-in AI.
