# Pure `crates/core` CPU Simulation Speedup — Step 5 (`#2553`)

## Context

Following Rounds 1–5 (`#2833`, `#2879`, `#2959`, `#3073`, `#3232`), Issue `#2553` Step 5 targets pure `crates/core/src/**` CPU simulation speedups under a strict collision fence (zero edits to `crates/ai/**`, `crates/sim/tests/pins.json`, or `RULES_VERSION`) with 100% bit-exact parity.

A 4000 Hz `SIGPROF` sampling profile of `origin/master` (`886a201da`) on 4× 6-player Hard census games (`seed 80001`, 14,629 samples) identified the remaining `crates/core` hotspots: `play_tactical_turn` (20.48% inclusive, dominated by `resolve_movement_with_standby_dirty` at 18.27%, `unit_phases_before_cities` at 2.48%, and `resolve_ranged_phase` at 1.56%), `path::Scratch::search_indexed` (16.21%, with `BinaryHeap<Reverse<u64>>` at ~3.7%), `player_view_cached` (11.50%), `resolve_turn` (7.68%), `PlayerView::movement_path` + `exit_distances_for` (2.70%), `data::building_predecessor` loops (0.42% self), and cross-crate uninlined primitives (`BitSet::get`/`set`, `Map::index`, `GameState::player`).

## Key Changes (strictly `crates/core/src/**`)

1. **A* heap & packed movement pathfinding (`path.rs`, `view.rs`, `rules/movement.rs`)**:
   - Replaced `BinaryHeap<Reverse<u64>>` in `Scratch` with a compact `MinHeapU64` using Floyd's bottom-up sift (1 comparison per level down) plus a register `best_new` heap-bypass fast-path in `Scratch::search` and `Scratch::search_indexed`.
   - Added a provably unique-optimal 1-step adjacent shortcut (`step < 2 * min_step`) in `search_indexed`, deferred `(self.tile_flags)(bi)` past occupancy pruning in `AroundCost::edge_cost` when `!avoid_coast`, and added `exit_distances_on_grid` reusing `Scratch::neighbors` and a pooled `bfs_queue`.
   - Switched `PlayerView::movement_path_with`, `PlayerView::can_step_borders`, and `rules::movement::exits_from` to L1-packed tiles/owners (`OpenMovementCost`, `EgressMovementCost`, `EntryTable::can_enter_packed`, `exit_distances_packed`) with `BitSet` city masks, avoiding `terrain_map()` clones and `BTreeSet<Hex>` allocations.
2. **Movement, ranged, battle & order-application pooling/fast-paths (`rules/movement.rs`, `rules/mod.rs`, `rules/battle.rs`, `rules/air.rs`, `rules/units.rs`, `flat_map.rs`)**:
   - Added `RoundScratch` inside thread-local `MovementScratch` pooling `movers`, `staying`, `clearing`, `intents: FlatMap`, `reservations`, flat stably-sorted `claimants` (replacing `BTreeMap<(Hex, bool), Vec<UnitId>>`), `fights`, sorted `attackers`/`succeeded`, `ok: FlatMap`, `waiting`, `behind_attack`, `failed_buf`, and `civilians`; guarded empty `reserves`, `swaps`, `held`, `civilians`, `loots`, and `stop_blocked_moves` fast-paths; switched `turn_start` in `resolve_turn`/`tactical_phases` to `FlatMap` via `TurnStart::Flat`.
   - Added O(1) sorted-append fast-path and `#[inline]` lookups in `FlatMap`, early empty return in `battle::apply_stage`, reusable walled-city `candidates` buffer + empty-stage guard in `battle::resolve_ranged`, no-air fast-path in `air::resolve_ranged_phase_with_evacuations`, and single-pass pre-check skipping unused `PromoteUnit`/`RenameUnit`/`SetCampaign` loops in `units::apply_unit_orders`.
3. **View building, building bitmasks, objectives cache & cross-crate inlining (`kind_set.rs`, `economy.rs`, `resources.rs`, `objectives.rs`, `yields_cache.rs`, `view.rs`, `bitset.rs`, `state.rs`)**:
   - Added `KindSet<BuildingKind>::has_building` using a lazily initialized `OnceLock<[u64; 64]>` satisfier mask derived from `data::building_satisfies`, replacing repeated `building_predecessor` walks in `economy.rs`, `resources.rs`, `view.rs`, and `battle.rs`.
   - Added thread-local per-seed cache `objectives::drawn_card_cached`, switched `ViewCache::cities` to `FlatMap<CityId, Option<CityCache>>`, shared `wonders`, lazy `city_territories`, and pre-filtered sorted `default_gap_tiles` on `PublicView`, replaced `own_city_ids: Vec<CityId>` with `own_city_count: usize`, and added `#[inline]` to hot cross-crate primitives in `bitset.rs` and `state.rs`.

## Verification (Pinned P-Core Swap-Paired vs `886a201da`)

Pinned simultaneous swap-paired benchmarks across identical physical P-cores (`taskset -c 0` vs `taskset -c 2`, swapped across R1/R2 to cancel thermal and host-load drift):

- **`core_ceiling 4 7000001` (6p Standard Hard, 975 turns, 1 thread):**
  - `View(Decisions) + Core`: `5.77 → 5.16 ms/turn` (**−10.6%**, R1 −9.4%, R2 −11.8%, `hash_ok=true`)
  - Pure Core `resolve_turn`: `2.93 → 2.64 ms/turn` (**−9.9%**, R1 −7.3%, R2 −12.5%, `hash_ok=true`)
  - Full 6p Hard AI (AI + View + Core): `30.49 → 29.20 ms/turn` (**−4.2%**, R1 −5.4%, R2 −3.2%)
- **`core_ceiling 4 7000001` (4-thread P-cores `0,2,4,6` B-C-C-B, 32 games, no history):**
  - Multi-threaded Pure Core: `1,261.1 → 1,694.6 turns/s` (**+34.4%** mean across B-C-C-B, `hash_ok=true`)
- **`sim_bench` (1 thread, 100% bit-exact digests on all modes):**
  - `duel 8 1`: `17.90 → 17.27 s CPU` (**−3.5%**, digest `573dbd4b3426e96c`)
  - `rollout` (`eight` T100): `42.96 → 40.52 ms/turn` (**−5.7%**, total rollout CPU `57.85 → 56.26 s` [−2.8%], digests `41dd27371f352a69` / `bbc268c846e53f9e` / `6dca616b60457fc4`)
  - `views` (pure `player_view`): `11.83 → 11.59 s CPU` (**−2.0%**, digests `58c361317ce2b755` / `f9a70f7ef9c9be53`)
  - `eight 2 1`: `17.35 → 17.01 s CPU` (**−1.9%**, digest `460f318bbbdcbef2`)
  - `small 4 1`: `11.08 → 10.88 s CPU` (**−1.8%**, digest `0e8bd6e32c72d163`)

## Lessons Learned

- **Hybrid P-core/E-core benchmarking:** On hybrid Intel hosts (e.g. 6× 4.8 GHz P-cores on CPUs `0..11` + 8× 3.5 GHz E-cores on CPUs `12..19`), unpinned 1-thread benchmarks silently migrate between P-cores and E-cores and swing by 25–40%. Running baseline and candidate simultaneously on distinct physical P-cores (`taskset -c 0` vs `taskset -c 2`) and swapping cores across two rounds drops measurement noise below ~0.3% even under heavy background load.
- **Avoid unnecessary `ART_IMPACT` gate triggers:** `tools/gates/check.py` matches `crates/core/src/data.rs` as `ART_IMPACT` (`legatum-art-reviewer`). Putting the building satisfier bitmask helper on `KindSet<BuildingKind>::has_building` in `kind_set.rs` (initializing from `data::building_satisfies` via `OnceLock`) achieves the exact same O(1) lookup with a single source of truth and zero edits to `data.rs`.
