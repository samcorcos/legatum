# Simulation Speedup Round 5 (Bit-Exact, 6p Hard Census)

## Context

Following Rounds 1–4 (`#2833`, `#2879`, `#2959`, `#3073`), baseline `412c2a82928d6f521625f0433591d2ea8f5fee9c` profiles at **13,945,155,969 Ir** on a 1-game 200-turn 6-player Hard census Callgrind capture (`seed 80001`). Round 5 targets another **>= 10% wall-clock speedup** on GitHub Actions `ubuntu-latest` 4-vCPU runners (`legatum-sim --players 6 --difficulty hard --random-all-factions --threads 4`) with **zero loss in quality** (100% bit-exact parity across all 6 `sim_bench` digests and 48 paired 6p Hard census games).

## Key Changes

### Core Engine (`crates/core`)
- **Packed A* keys & bounded secondary detours (`path.rs`)**: Packed `(f, g, rank, idx)` into 64-bit `BinaryHeap<Reverse<u64>>` keys (eliminating `tile_at_rank` lookups on every pop); skipped impossible `<1`-turn secondary detours and passed provably safe `max_cost_for_turns` bounds to secondary retries in `route_around_friends_on_grid_scaled_dir_cost`; added `TerrainRegions` for turn-scoped terrain reachability.
- **Order validation & movement fast-paths (`rules/units.rs`, `rules/movement.rs`, `rules/cities.rs`, `rules/mod.rs`)**: Added `check_known_path_fast` avoiding `order_check_view` on valid `MoveUnitPath` orders; bypassed `TerrainRegions` on tiny `<= 256`-tile tactical arenas; pooled `Occupancy`/`MovementBorderCache`/`RoundRouting` in thread-local `MovementScratch`; added early adjacent 1-cost / river-free 2-cost rough / single-step `u.path == [goto]` fast-paths in `next_step`; skipped redundant end-of-turn `seen_end` and `wonders::discover` passes when `!public_end_dirty && !sight_changed`.
- **View, forecast, settlement, economy & FlatMap (`view.rs`, `forecast/cities.rs`, `settlement.rs`, `economy.rs`, `flat_map.rs`, `visibility.rs`)**: Added `SharedTileViews::with_packed` and lazy L1-packed `SharedTileViews::packed_owners()`; added `clone_for_city_forecast` omitting ~2 MB of unused fog/history state during city forecasts; pooled `TravelScratch` with a cached `[u16; 6]` neighbor table and distance-bounded occupancy marking in `travel_field_into`; single-pass `border_city_risks`; added `economy::alive_city_totals_by_player` sharing one `map_wonders` scan and per-player `denial_sources`; added capacity-reusing `FlatMap::clone_from` and in-place `retain`; pooled `CITY_IDX` in `update_explored_and_seen_incremental`.

### AI Planner (`crates/ai`)
- **Sparse analysis & Dial bucket queue (`analysis.rs`, `civilians.rs`, `production.rs`, `victory.rs`, `goal_forge_heir.rs`, `rome_found_now.rs`)**: Sparse on-demand `LazySites::get(i)`, 16-bucket Dial ring buffer in `distance_field_avoiding`, `for_each_within` scans in frontier/danger/unexplored helpers, and early-return `plan_scouts` when 0 scouts exist.
- **Lazy per-component region labeling & packed caches (`scripted.rs`, `opportunity.rs`, `modernization.rs`, `military.rs`, `tactics.rs`, `runaway.rs`, `diplomacy.rs`, `hard_defense.rs`, `funding.rs`, `movement.rs`)**: Replaced full-map `movement_regions_for` floods with on-demand per-component `LazyRegionMap` over L1-resident `packed_tiles` + `packed_owners`; packed `WalkTurnKey` into `u64` with `FastU64BuildHasher`; cached `ModernizationFront` per `Hex` with inline per-`UnitKind` percents; forward-stamped `city_exposure_grid`, `enemy_exposure_grid`, and `remembered_reach_grid`; added index-direct `free_tile_for_index`, `safe_campaign_tile_index`, and `exposure_at_index` in `campaign_approach`; memoized `local_defense`, `opening_exposed` (with frontier-first ordering), `has_good_site` early-exit for `count_good_sites(1)`, `has_reachable_enemy_city`, and `top_wariness`; eliminated heap allocations in `peace_army_site_risk` (with distance-8 early return), `helper_reach_percent`, `wary_guard`, `projected_net_gold_for`, and `forecast_siege_rounds`; added river-free 2-cost rough fast-path and dirty-tracked `round_flags` in `movement_conflict`.
- **Tactical arena reuse (`search/joint_tactics.rs`)**: Reused a scratch `GameState` via `reset_arena_state` (guarded by `debug_assert_eq!`), cleared unused player names, and replaced `BTreeSet<Hex>` with `Vec<Hex>` in `fast_tactical_orders_state`.

### Headless Sim Telemetry (`crates/sim`)
- **Batch city totals (`diversity.rs`, `air_guard.rs`)**: Replaced per-city string-formatting `economy::city_yields(state, city).total` calls in `diversity::Collector::observe_resolved_turn` and `air_guard.rs` with `economy::alive_city_totals_by_player` / `economy::city_totals`.

## Verification

### Local Profile & Parity (Baseline `412c2a82`)
- **Callgrind (`--players 6 --difficulty hard --random-all-factions --games 1 --seed 80001 --turn-limit 200 --threads 1`)**: `13,945,155,969 Ir` -> **`12,108,510,265 Ir`** (**−13.17% Ir**).
- **`sim_bench` (6/6 exact `412c2a82` digests)**:
  - `views`: `duel=091d1a0dfcf0cf75`, `eight=a3ff424065a07623`
  - `duel 8 1`: `fb3e6c5929452ee3`
  - `small 4 1`: `ed7403d56d3b8086`
  - `eight 2 1`: `f7f4a94a34869d7c` (`16.24s` -> `14.38s`, −11.5%)
  - `rollout`: `cd1bbafac1e3eccb`, `948508f9701bf802`, `0ecaa3b39a71232c`
  - `search`: `bf594110c6456ffb` (`33.21s` -> `29.20s`, −12.1%)
- **Local interleaved `B-C-C-B` 8-game 4-thread census (`seed 70001`)**: `17.552s` -> `15.506s` (**−11.66%** avg; **0/8** non-timing JSON diffs).

### GitHub Actions 48-Game Census Benchmark (`ai-bench.yml`)
- **Run [`51738374457`](https://github.com/samcorcos/legatum/actions/runs/51738374457)** (`skip_baseline_cache=true`, `ubuntu-latest` 4-vCPU runners, 2 shards × 24 = 48 paired 6p Hard `--random-all-factions` games, `seeds 80001..80048`, `baseline_ref=412c2a82928d6f521625f0433591d2ea8f5fee9c` vs candidate `ddf5ba82`):
  - **Shard 0 `meta.wall_ms`**: `30,969 ms` -> `27,717 ms` (**−10.50%**); `sum(wall_ms)`: `114,667 ms` -> `101,762 ms` (**−11.25%**); **0/24** non-timing diffs.
  - **Shard 1 `meta.wall_ms`**: `29,183 ms` -> `25,171 ms` (**−13.75%**); `sum(wall_ms)`: `108,734 ms` -> `97,826 ms` (**−10.03%**); **0/24** non-timing diffs.
  - **Combined `meta.wall_ms`**: `60,152 ms` -> **`52,888 ms`** (**−12.08%**, 1.137× faster).
  - **Combined `sum(wall_ms)`**: `223,401 ms` -> **`199,588 ms`** (**−10.66%**).
  - **Parity**: **0 / 48** non-timing diffs (`+0/-0` flips, `p=1.000`, `+0.00 pp` VP Share Δ across all 13 factions, `0/0` panics).

## Parity Catch & Lessons
- **Invalidate `Planner` caches on mid-turn `ctx.own_units` mutations**: The first 48-game Actions run (`51730194981`) achieved `−11.14%` wall time with `47/48` bit-exact games and 1 divergence (`seed 80015`, turn 79, Sparta). `fund_campaign_clock` called `defending()` (warming `local_defense_cache`) and then disbanded a unit via `ctx.own_units.retain(...)`, leaving `local_defense_cache` stale for `plan_emergency_production`. Routing all three mid-turn disband sites (`settle_insolvency`, `fund_campaign_clock`, `trim_unfunded_army`) through `Planner::remove_own_unit` to clear `local_defense_cache` restored `48/48` bit-exact parity.
- **Unexplored tiles in `packed_tiles`**: `pack_tile_view` maps unexplored tiles (`terrain: None`) to base cost `1` for reachability helpers, so callers like `assault_tiles` that reject `terrain: None` must check `v.tiles[i].terrain.and_then(|t| t.move_cost()).is_none()` directly rather than `(packed[i] >> PACKED_COST_SHIFT) == 0`.

## Rejected Experiments
- **4-ary heap (`MinHeap4`) in `path.rs`**: Regressed `+99M Ir` vs `std::collections::BinaryHeap` (Floyd bottom-up sift beat the naive 4-way loop). Reverted while keeping 16-bit packed `(f, g, rank, idx)` keys.
- **Unconditional `TerrainRegions` on small tactical arenas**: Flood-filling 11×12 arenas in `apply_unit_orders` cost `+93M Ir` across 7,106 arena turns; guarded behind `state.map.len() > 256`.
