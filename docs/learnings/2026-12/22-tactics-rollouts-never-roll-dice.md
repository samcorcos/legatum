# The tactics search replayed dice-free fights once per dice seed

Date: 2026-12-22
Issue: #2553. PR: #2557.

- **Cause:** `search/joint_tactics.rs` averages each candidate over 2 to 12 dice seeds, but combat has had no dice since rules 103. In a rollout only a tied contest for a tile (`rules/movement.rs::draw_for_tile`) reads `GameState::dice_seed`. Nearly every sample repeated an earlier one, and coordinate descent also asked for the same candidate and seed again.
- **Evidence:** on `master`, `joint_tactics::choose` was 41% of a six-player Hard game's CPU time, the largest single item.
- **Change:** `legatum_core::dice_reads()` counts reads of the dice seed on this thread. A rollout that never read it is reused for every seed. A reused score still spends search budget, so decisions are the same. Debug builds replay every reused score and assert it matches.
- **Result:** 1.21x to 1.28x on whole games, same digests (`sim_bench`, one thread, best of two):

| Scenario | Before (ms/turn) | After | Speedup |
| --- | ---: | ---: | ---: |
| `eight 2` | 29.21 | 22.76 | 1.28x |
| `duel 16` | 7.00 | 5.77 | 1.21x |
| `small 6` | 7.82 | 6.40 | 1.22x |

- **Invariant:** every random draw in turn resolution must read its seed through `GameState::dice_seed()`. A draw that reads the `dice_seed` field directly would be invisible to the counter.
- **For AI work:** with no dice, the search's samples are really two cases, the Hard foe reply and the sortie, unless a rollout draws a tied tile contest. Without a tie the paired t-test in stage 3 sees 2 distinct values, not 12 independent ones. Changing that would change play, so it was left alone.
- **Measuring:** `core_ceiling` prints "1 thread" for its Hard baseline, but `Session` plans seats in parallel unless `RAYON_NUM_THREADS=1` is set. Without it the baseline reads about 2x too fast.
- **Measuring:** profile with mimalloc, as the simulator uses. Memory work was about 13% of the time there. A looser count under the macOS allocator said 43%.
