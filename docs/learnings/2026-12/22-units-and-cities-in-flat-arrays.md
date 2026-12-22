# Units and cities live in flat arrays, technology and building sets in bits

Date: 2026-12-22
Issue: #2553 (step 2).

- **What:** `GameState::units` and `GameState::cities` are a `FlatMap` (`crates/core/src/flat_map.rs`): keys and values in two arrays sorted by id, with a tree map's order, JSON and the part of its interface the engine uses. Saves and state hashes do not change.
- **Why it helps:** the engine walks and copies units and cities far more often than it adds or removes one. New ids are always the highest, so adding is a push at the end.
- **Sets as bits:** `Player::techs`, `City::buildings` and the other technology and building sets are a `KindSet` (`crates/core/src/kind_set.rs`), one `u64`. Before, tree containers took about 20% of the time; now about 7%.
- **`BuildingKind::ALL` is not the whole enum.** It leaves out Castle and Star Fort, which old saves can hold, so positions in `ALL` stop matching the enum after Factory. A set indexed by kind needs `Kind::KINDS`. A missing kind fails to compile, except the last ones the enum declares: those only trip a `debug_assert` in `KindSet::insert`, so add every new kind to `ALL`.
- **Result:** 1.15x to 1.16x on `sim_bench` against the commit it branched from, same digests (`eight 2` 39.03 to 33.76, `duel 16` 9.34 to 8.15, `small 6` 10.32 to 9.01 ms/turn, one thread, best of two). The flat arrays alone gave 1.06x to 1.08x. The machine was busy, so read the ratio, not the times.
- **Rules version:** the save-shape gate reads the struct text, so it asks for a `RULES_VERSION` bump even though the saved JSON is the same (166).
- **Not a zeroed map-sized array:** an earlier try at those in short searches made games 19% slower (`21-ai-view-fast-sim-cache-invariants.md`). Flat storage pays when its size follows the number of units, not the number of tiles.
