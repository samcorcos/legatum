# Reading the runaway from economy shortens the wait for a second enemy, but only as the coalition read; as the diplomatic target it breaks a saved human game

**Date:** 2026-12-16. **Issue/PR:** #2071, #2096. **Runs:** Actions `ai-bench.yml` 49901647292 (econ115), 49901671060 (read), 49901695362 (eoe), 49901719090 (all), 49914395319 (shipped form).

Four paired benchmarks of 640 six-player Hard games each (seeds 230001 to 230640, random full-roster lobbies), against the same branch with the three genes off and `settle_for_runaway` 30 on in both arms. Measured with `tools/sim/diplomacy_metrics.py`. The pass rule was written in the pull request before the runs: second-enemy lag for the two economy arms, dead turns for enemy-of-my-enemy, with game length in 250 to 300 turns and early eliminations as limits.

| | Genes off | `runaway_economy` 115 | plus `runaway_economy_read` | `enemy_of_enemy` 20 | All three |
| --- | --- | --- | --- | --- | --- |
| Second-enemy lag, median | 35 turns | 30 | 30 | 35 | 30 |
| Second enemy within 20 turns | 35% | 38% | 40% | 34% | 40% |
| Seeds with shorter / longer lag | | 143 / 146 (p = 0.91) | 218 / 172 (p = 0.023) | 8 / 9 | 226 / 173 (p = 0.009) |
| Dead turns, mean | 33.5 | 32.6 | 31.4 | 34.2 | 31.8 |
| Seeds with fewer / more dead turns | | 161 / 153 | 242 / 235 | 39 / 40 | 249 / 247 |
| Decided by turn 150 | 10% | 8% | 6% | 11% | 6% |
| Game length, mean | 260.0 | 261.4 | 261.8 | 260.2 | 260.8 |
| Eliminated before turn 100, per game | 0.33 | 0.32 | 0.32 | 0.33 | 0.32 |

- **The read is what works.** Lowering the economy threshold to 115% alone changes about half the games but moves nothing: as a containment target the economic runaway rarely gets acted on. Passing it to the runaway read, so the coalition genes act on it (no Peace with it, Alliances against it, the busy-leader front), shortens the favourite's wait for a second enemy on 218 seeds and lengthens it on 172.
- **Dead turns did not move** in any arm (the settle gene's gain from the first slice is already in the baseline: mean 33.5 here against 38.3 before it). Fewer games are decided by turn 150 (10% to 6%), which was not tested for significance.
- **`enemy_of_enemy` changes 1 game in 8 and no measure.** Two AIs are rarely at war with the same bigger enemy and with each other. The behaviour is aimed at a human who declares War to win favour, which Hard-only games do not contain. It is neutral here, not shown to help.
- **Limits hold:** game length stays near 260 turns and early eliminations do not rise.
- **Sim proxies only.** The adopted human-side metrics (war scale, favourite conversion, second-enemy lag on uploaded games) need games played on a build with these genes.

## What shipped, after the saved human games

- **As first built, the three genes failed `tools/sim/human_bench.py`** (Gate FAIL, 15 checkpoint runs lost, none gained). One checkpoint did it: `war-sparta-next-door-t101` fell from 87.5% to 0%. Run alone, `runaway_economy` 115 as the diplomatic-target fallback caused it (with or without the read); `enemy_of_enemy` did not. Naming the economic runaway the diplomatic target pulls Hard off the neighbour it should punish, and that hook was also the part with no benefit alone (the econ115 column above).
- **Shipped form:** the hook and the separate read gene are deleted. `runaway_economy` 115 now only supplies the runaway read when nobody strictly leads on VP, and `enemy_of_enemy` is 20.
- **Saved human games on the shipped form: Gate PASS**, every checkpoint unchanged (111 of 224 in both arms), proxy stopped 16 of 16 in both.
- **Confirming benchmark on fresh seeds** (240001 to 240640, against the branch's base commit `df06d238f`): the favourite's second-enemy lag is shorter on 164 seeds and longer on 117 (p = 0.006), median 40 to 35 turns, within 20 turns 34% to 36%. Dead turns 32.5 to 31.9 (210 fewer, 203 more: no change). Game length 257.4 to 257.7, early eliminations 0.32 in both.
- **The war scale did not move in any run:** a Hard empire that starts facing three or more enemy teams loses a city 53% to 54% of the time, cities x0.90 after 30 turns, with or without these genes. These genes change who faces a second enemy and when, not what a second or third front costs.
- **`enemy_of_enemy` is on without a measured gain.** It is kept because the maintainer asked for the behaviour (2026-12-16) and it is neutral in sims and on the saved human games; if a build with it shows no use in human games, delete it.
