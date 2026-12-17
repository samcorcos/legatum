# Joint sieges: counting the other empire's units at the city makes a shared war cost more

**Date:** 2026-12-17. **Issue/PR:** #2134, #2156. **Data:** Actions `ai-bench.yml` runs 49966043461 (seeds 290001 to 290640) and 49970599420 (seeds 300001 to 300640), 1,280 paired six-player Hard games; `tools/sim/human_bench.py`.

Gene `joint_siege` (Hard, on): `opportunity.rs::forecast_siege_rounds` counts the units of other teams at War with the city's owner that already stand within 3 tiles of the city as part of the assault (military units only, no Scouts or barbarians; Hard outside a scripted opening, `hard_defense()`). Before it, the forecast played our units alone, so a city no single army could take was never offered even with another empire already attacking it.

| A defender with two or more enemy armies at its cities | Off | On |
| --- | --- | --- |
| Loses a city within 30 turns | 45.2% | 48.3% |
| Cities after 30 turns | 0.90x | 0.87x |
| Three or more enemy teams, all with an army there: cities after 30 turns | 0.84x | 0.78x (both runs) |

- Paired by seed: the defender keeps fewer cities on 635 seeds and more on 544 (two-sided sign test, p = 0.009). The second run was dispatched to confirm the first and repeated it.
- **It does not bring more armies.** An empire still has an army at 57 / 40 / 30% of its wars with one, two and three wars. The gene acts only once another empire is already at the city.
- Game length 260.7 to 258.7 turns in the first run; eliminations and captures per game unchanged.
- **Saved human games:** Gate PASS. Checkpoints 111/224 to 107/224 (+0/-4, p = 0.125); all four are `aztecs-hold-chalco-texcoco` (16/16 to 12/16), a defence position where every other empire is also Hard with the gene. Whether the attackers got better or the Aztec seat got worse was not separated.
- **Limits:** Hard-only games; a small effect (3 points of city loss); the joined units fight as if they were ours (our faction's modifiers); the city goes to whoever enters it, which the forecast does not model.
