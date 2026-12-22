# Hurt units past saving: fighting back is no better than fleeing

**Date:** 2026-12-22. **Issue:** #2134. **Deleted, never merged:** the Hard gene `last_stand`.

`22-units-lost-as-fast-as-trained.md` found that a hurt unit the enemy can already kill is lost on about half of its turns whether it flees or stays. The idea was that it should at least do some damage first.

**The gene:** a unit below its recovery health, outside our cities, whose estimated damage next turn (`incoming_at`) would kill it, skipped the retreat passes (`recover_city_fire`, `recover_wounded`). It shot its best target or, failing that, charged the field unit it could take most from, for at least 20 damage or a likely kill. With no such attack it fled as before.

**Test:** six-player Hard games with random lineups. The gene was in every other seat, then in the other three seats on the same seed, so each seed is played twice and the two sides compete in the same games. Base master d24d69b5a, seeds 380001 to 380160, 320 games an arm, 0 panics.

| | Shoot or charge: plain | gene | Shoot only: plain | gene |
| --- | --- | --- | --- | --- |
| Wins | 172 | 148 | 161 | 159 |
| Cities at the end | 6.96 | 6.53 | 6.78 | 6.73 |
| Cities captured | 4.71 | 4.51 | 4.65 | 4.57 |
| Cities lost | 4.49 | 4.73 | 4.63 | 4.59 |
| Units lost per 10 turns | 1.88 | 1.94 | 1.9 | 1.91 |

- **With charges, every row leans the wrong way.** The win gap is z = -1.67 by seed, short of significant, but there is no sign of a gain to chase.
- **Shooting alone changes nothing.** A likely reason (not traced): the gene fires in the few cases where the retreat passes would have taken the shooter first, and one hurt unit's shot is small.
- **Limits:** "units lost" is a military unit in one turn's planning and gone in the next, disbanded units included, over all turns, not only at War. Units killed were not counted, and neither `human_bench.py` nor the war-scale rows were run, because the gene failed head to head first.
- **Next step for #2134:** the other idea in that note, which acts before the unit is hurt: healthy units avoid ending a turn where the enemy can bring them under 60 health, unless the fight is worth it. Don't retry what a unit already past saving does.
- **Measuring tip:** to compare a gene with shipped Hard in the same games, build a throwaway copy that turns the gene off for half the seats by player number, and play each seed both ways. The per-faction tuning stays in place, which `--ai-params` does not guarantee.
