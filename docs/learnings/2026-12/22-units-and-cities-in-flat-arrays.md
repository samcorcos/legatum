# Units and cities live in flat sorted arrays

Date: 2026-12-22
Issue: #2553 (step 2, first slice).

- **What:** `GameState::units` and `GameState::cities` are a `FlatMap` (`crates/core/src/flat_map.rs`): keys and values in two arrays sorted by id, with a tree map's order, JSON and the part of its interface the engine uses. Saves and state hashes do not change.
- **Why it helps:** the engine walks and copies units and cities far more often than it adds or removes one. New ids are always the highest, so adding is a push at the end.
- **Result:** about 1.07x on `sim_bench` against the commit it branched from (`eight 2` 32.77 to 30.57, `duel 16` 7.89 to 7.41, `small 6` 8.56 to 7.96 ms/turn, one thread, best of two), same digests. The machine was busy, so read the ratio, not the times.
- **Not a zeroed map-sized array:** an earlier try at those in short searches made games 19% slower (`21-ai-view-fast-sim-cache-invariants.md`). Flat storage pays when its size follows the number of units, not the number of tiles.
