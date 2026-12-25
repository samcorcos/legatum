# Round 4 census simulation speedup (`#2553`)

Follow-up to PR #2959 targeting another >= 10% speedup on 6-player Hard census/ratchet simulations (`legatum-sim --players 6 --difficulty hard --random-all-factions --threads 4`) with bit-for-bit identical outcomes.

## What moved the needle

1. **A* inner-loop compaction, concrete edge-cost structs & decoupled packed tile tables (`crates/core/src/{path,view,settlement,rules/movement}.rs`, `crates/ai/src/{movement,scripted}.rs`):**
   - Shrunk `SearchNode` to 16 bytes, precomputed per-tile `neighbors: Vec<[u16; 6]>` and `tile_at_rank: Vec<u16>` in `path::Scratch`, and added `IndexedCost` + dimension-only `Scratch::search_indexed` (`find_path_on_grid_scaled_dir_within_cost`, `route_around_friends_on_grid_scaled_dir_cost`).
   - Replaced uninlined edge-cost closures in `PlayerView::movement_path_with_region_within`, `rules::movement::next_step`, and `ai::movement::movement_conflict` with concrete `#[inline(always)]` `IndexedCost` structs (`RegionEdgeCost`, `NextStepCost`, `ConflictCost`) and `#[inline(always)]` `AroundCost`.
   - Decoupled `SharedTileViews::packed_tiles` (`OnceLock<(Vec<u16>, bool)>`) from `terrain_map` (`OnceLock<Map>`) so pathfinding, `settlement::travel_field_into`, and `ai::scripted::movement_regions_for` never allocate a ~100 KB `Map` clone unless a rare egress check needs one.
   - Marked hot `SharedDiplomacy` and `PlayerView` relation lookups `#[inline(always)]` with `#[cold] #[inline(never)]` slow fallbacks.

2. **Movement resolution & incremental visibility (`crates/core/src/{rules/movement,visibility,bitset,rules/battle}.rs`):**
   - Packed `MovementBorderCache::tile_info: Vec<u16>`, pre-tagged `RoundOcc` + per-owner `rels` cache in `RoundRouting`, added zero-alloc `StepRoute::Single(Hex)` 1-step adjacent shortcut, replaced per-round `BTreeSet`s with sorted `Vec<UnitId>` (`movers`/`staying`/`clearing`) and reusable `charging`/`held`, removed redundant `intents_by_to`, and skipped the civilian pass and barbarian/outrider/occupation scans when absent.
   - Added `BitSet::iter_ones_not_in` + `update_explored_and_seen_incremental` carrying `prev_seen` across movement rounds, skipped dead teams, added `quick_unit_sees` fast-path in `rules/battle.rs`, cached per-owner territory sight bitsets in `SightMemo::natives_with_territory` (reused via `union_with` while borders stay unchanged), and filtered `team_contacts` with an `unmet_mask: Option<u64>`.

3. **View building, economy, diplomacy, resources & settlement (`crates/core/src/{view,economy,diplomacy,diplomacy/pact,resources,rules/siege,settlement,state,eras}.rs`):**
   - Shared `economy::player_incomes_all`, `PublicDiplomacy` (with single-pass `resources::exportable_spare_all`), and lazy `visible_by_team` / `diplomacy_shared` on `PublicView`; cached `ViewSupply::deposits` and trimmed labels in `supply_views_detail` on `!full`; generalized `siege::check_with_supply_reason::<Blocked>` on `!full`.
   - Added `City::production_for_with_banked`, empty-bank fast-path in `City::banked`, `economy::buy_cost_for_legal_with_cost`, a Copy `(Yields, CityFocus)` preview cache in `city_detail`, `CityView::slim_for_combat`, and a `vis == true` fast-path before touching 128-byte `tile_memory` entries in `build_player_view`.
   - Replaced hex-radius `Hex::within_iter` + `view.index` lookups in `settlement.rs` and `city_gap_blocked` with direct odd-r row-slice walks (`for_each_within`, `for_each_within_ring`), packed `u64`-key Dijkstra with reusable `TravelScratch` (`epoch` stamping), and guarded `eras::research_path::visit` with `done_era: i32` to eliminate O(N²) foundation-era recursion.

4. **AI planner compaction & memoization (`crates/ai/src/{analysis,military,research,scripted,tactics,opportunity,diplomacy,door}.rs`):**
   - Consolidated `Ctx::build` into a single `view.units` pass with compact `move_region`/`move_costs`, lazy `land_region`, `reachable_to_index` + single-index `free_tile_for`, and `enemy_exposure_memo`.
   - Shared `shared_regions` (keyed by `EntryTable`) and `shared_walk_turns` (keyed by `(region_slot, from_idx, hi, max_moves)`) between parent and prospective planners, added a direct `city.pos.neighbors()` fast-path for ring-1 melee units in `assault_tiles`, and used `sort_by_cached_key` in `door_strikes`.

## Tried and rejected

- **Radix heap (`RadixHeap`) in `path.rs`:** Regressed `search_indexed` by +571.7M `Ir` due to bucket-scan and redistribution overhead on typical small-open-set hex searches. Reverted.
- **1-step `cost == Some(2)` shortcut in `path.rs`:** Broke synthetic unit tests where roads existed without the `has_roads` flag set. Reverted (kept only the verified exact 1-step adjacent shortcut in `rules::movement::next_step`).
- **`Ctx::for_tactics` / `Planner::for_tactics` skipping `peace_armies`, `landmarks`, and `settler_danger`:** Caught during peer review — `plan_military` reads all three (`wonder_guard_city`, turn >= 120 `door_fronts`, `guard_exposed_settlers_duel`), changing `tactical_orders` and player `campaign_orders` from turn 120+. Deleted; `tactical_orders` and `campaign_plan` use `Planner::new`.

## Verification

- Callgrind (200-turn 6-player Hard census, `--seed 80001`): `16,057,472,330 -> 13,941,419,389 Ir` (**−13.18%**).
- All 6 `sim_bench` modes (`views`, `duel 8 1`, `small 4 1`, `eight 2 1`, `rollout`, `search`) produce bit-identical digests vs `2c3a832c` (`duel 8 1`: `16.19s -> 14.59s` [−9.9%], `eight 2 1`: `19.01s -> 15.70s` [−17.4%], `rollout eight`: `39.895 -> 35.864 ms/turn` [−10.1%]).
- Local interleaved `B-C-C-B` 6-player Hard census (`--games 8 --seed 70001 --threads 4`): `19.88s -> 15.88s` wall (**−20.1%**), `64,498ms -> 55,379ms` sum game `wall_ms` (**−14.1%**), **0 / 8 non-timing diffs**.
- Paired 48-game GitHub Actions (`ubuntu-latest` 4-vCPU, `ai-bench.yml` run `51694886629`, seeds `80001..80048`, `skip_baseline_cache=true`, `2c3a832c` vs `00b68762`):
  - Combined wall time: `87.9s -> 76.1s` (**−13.42%**; Shard 0: `45.3s -> 38.5s` [−15.01%], Shard 1: `42.6s -> 37.6s` [−11.74%]).
  - Combined `total_game_ms`: `327.53s -> 288.04s` (**−12.06%**; Shard 0: `−11.95%`, Shard 1: `−12.16%`).
  - Parity: **0 / 48 non-timing diffs**, `+0 / −0` flips across all 13 factions (`p=1.000`), `0` panics.
