# Round 3 census simulation speedup (`#2553`)

Follow-up to PR #2879 targeting another >= 10% speedup on 6-player Hard census/ratchet simulations (`legatum-sim --players 6 --difficulty hard --random-all-factions --threads 4`) with bit-for-bit identical outcomes.

## What moved the needle

1. **Lightweight tactical views & lean decision views (`crates/core/src/{view,diplomacy,research,economy}.rs`, `crates/ai/src/search/joint_tactics.rs`):**
   - Added `tactical_public_view` / `tactical_view` + dead-player skip for `joint_tactics` rollouts, keeping `UnitView` upgrade/siege/pillage fields while omitting `economy.gold_per_turn`, `supply`, `standings`, `CityDetail::options`, production previews, tech catalogs, scoring, and `coalition::exploration` (verified bit-exact across 60+ games and `sim_bench`).
   - Trimmed UI-only fields in `ViewDetail::Decisions` after verifying zero AI reads: `DiplomacyView::exploration`, `TechOption::{cost.parts, prerequisites}` (via zero-alloc `economy::tech_cost_total`), `TechUnlock::{name, cost_breakdown, upgrade_from, upgrade_cost}` and non-`Forge`/`Factory` `unlock.cities`, `UnitView::{name, record, resting_heal, upgrade_steps, upgrade_held_back}`, `CityDetail::next_claim`, and `ProductionOption::yields.worked` (preserving `CityDetail::yields.worked` for `production.rs`).
   - Added unexplored-tile fast path in `build_player_view`, preallocated `city_detail`'s `options` (`Vec::with_capacity(48)`), and added `economy::buy_cost_for_legal` + `CityBuyCache` (`buy_check_cached`) to avoid repeated `can_produce` and unit/city scans across production options.

2. **L1-resident packed tile table & direction-aware A* (`crates/core/src/{path,state,view,rules/movement}.rs`, `crates/ai/src/{movement,lib}.rs`):**
   - Replaced `Hex::direction_to` lookups inside hot A* inner loops with direction-aware callbacks (`Map::has_unbridged_river_dir`, `Map::step_cost_dir`, `find_path_by_index_dir_within`, `route_around_friends_indexed_dir`).
   - Built a 2-byte/tile (`Vec<u16>`, ~3 KB) L1-resident movement table alongside `SharedTileViews::terrain_map` and added `find_path_by_scaled_dir_within`, cutting `movement_path_with_region_within` instructions by 24.4%.

3. **Zero-copy view sharing, battle/supply/visibility hot-path cleanup (`crates/core/src/{view,diplomacy,state,visibility,economy,scoring,yields_cache,resources,rules/*}.rs`):**
   - Wrapped `UnitView::{upgrade_breakdown, siege_offer, resting_heal}` and `PlayerView::supply` in `Shared`, added O(1) `[u64; 64]` bitmask caches (`war`/`allied`/`open_borders`) in `SharedDiplomacy` (invalidated on `DerefMut`), and added slim combat view cloning (`UnitView::slim_for_combat`, `clone_for_combat_sim_filtered`).
   - Avoided `Breakdown::parts` allocations in `battle::apply_stage` and `apply_movement_fights_mut`, pre-collected `denial_sources` for single-pass `update_supply`, made `scoring::vp_total` allocation-free, hoisted reusable `RoundRouting` buffers in `rules::movement`, and updated `CityMemory` in place with `city_refs` / `team_needs_contact` in `visibility::update_explored_and_seen`.

4. **AI planner short-circuits & lazy evaluation (`crates/ai/src/{opportunity,production,runaway,analysis,search/arena,*.rs}`):**
   - Pre-filtered distant enemies and maintained compact `force_indices` in `forecast_siege_rounds` (collecting melee attackers before `damage_tile_defender` can remove a garrison), guarded ranged attack forecasts by `dist <= enemy.range`.
   - Made `Tally::sites` lazy in `plan_cities` / `modernization_alternative`, added a cheap-gate Settler short-circuit in `item_base_value` when `production_trace.is_none()`, memoized `remembered_border_risks`, made `SiteBasics::border_risks` lazy, guarded `war_ctx` in `runaway.rs`, and switched hot hex-radius loops across 12 AI modules to `Hex::within_iter`.

## Tried and rejected

- **4-ary heap (`MinHeap4`) in `path.rs`:** Regressed `search_indexed` by +300M `Ir` (+1.4%) because 3–4 child comparisons per level lost to `BinaryHeap`'s Floyd bottom-up sift-down. Reverted.
- **Multi-target A* (`search_multi_indexed`) in `assault_tiles`:** Regressed `assault_tiles` by +375M `Ir` because expanding all uncached ring candidates forced searches to visit far-side/unreachable tiles that single-target A* stops before reaching. Reverted.
- **Turn-derived `cost_cap` bounding on alternative retries in `route_around_friends_indexed_dir`:** Diverged `sim_bench` digests (`views eight`, `duel 8 1`, `rollout`) on road/coast turn-cost edge cases. Removed.

## Verification

- Callgrind (200-turn 6-player Hard census, `--seed 80001`): `23,099,802,458 -> 19,120,149,085 Ir` (**−17.23%**).
- All 6 `sim_bench` modes (`views`, `duel 8 1`, `small 4 1`, `eight 2 1`, `rollout`, `search`) produce bit-identical digests vs `69f548e6` (`duel 8 1`: −18.3% CPU, `eight 2 1`: −17.8% CPU, `rollout eight`: −17.6%, `search`: −13.2% wall / −14.1% CPU).
- Local interleaved `B-C-C-B` 6-player Hard census (`--games 8 --threads 4`): `22.14s -> 18.58s` wall (**−16.1%**), `74,958ms -> 64,490ms` total game CPU (**−14.0%**), 0/8 non-timing diffs.
- Paired 48-game GitHub Actions (`ubuntu-latest` 4-vCPU, `ai-bench.yml` run `51506281081`, seeds `80001..80048`, `skip_baseline_cache=true`, `69f548e6` vs `fefd67f5`):
  - Combined wall time: `79.88s -> 68.88s` (**−13.77%**; Shard 0: `34.54s -> 28.58s` [−17.26%], Shard 1: `45.34s -> 40.30s` [−11.12%]).
  - Combined `total_game_ms`: `314.97s -> 252.23s` (**−19.92%**; Shard 0: `−22.09%`, Shard 1: `−18.26%`).
  - Parity: **0 / 48 non-timing diffs**, +0/−0 flips across all 13 factions (`p=1.000`).
