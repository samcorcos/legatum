# Round 2 census simulation speedup (`#2553`)

Follow-up to PR #2833 targeting another >= 10% speedup on 6-player Hard census/ratchet simulations (`legatum-sim --players 6 --difficulty hard --random-all-factions --threads 4`) with bit-for-bit identical outcomes.

## What moved the needle

1. **Bounded indexed A* & two-slot scratch caches (`crates/core/src/path.rs`, `crates/core/src/view.rs`, `crates/ai/src/{opportunity,tactics,purchase_defense,conquest,analysis}.rs`):**
   - Added `find_path_by_index_within` with `max_f = max_cost * (STEP_SCALE + 1)` pruning, `from.distance(to) == 1 && cost == Some(1)` fast path, and early settled-neighbor skip using `(STEP_SCALE - 1).min(hscale)` (sound even when test fixtures set `tile.road = true` directly without setting `map.roaded`).
   - Added 2-slot LRU caches for both `path::SEARCH` (`ScratchCache`) and `analysis::neighbor_table` so alternating between full-map (48x32) and `joint_tactics` arena (11x12) dimensions stops rebuilding neighbor/rank tables every search.
   - Bounded `assault_tiles` (`movement_path_with_region_within` + `WalkTurnEntry::{Exact, Beyond}` cache) and 1-turn reachability helpers (`threat_reaches_this_turn`, `known_path_this_turn`, `support_path_this_turn`, `can_arrive`) with `dist <= 1` vertex-cost fast paths.
   - Reordered `route_around_friends_indexed` to check `avoid_coast`/`avoid` predicates before calling `cost(ai, bi)` and switched `has_unbridged_river_at` / `step_cost_at` to reject `river == 0` and bridged roads early.

2. **Allocation-free quiet combat forecasts & siege enemy snapshots (`crates/core/src/{combat,forecast}.rs`, `crates/ai/src/*.rs`):**
   - Added `forecast_attack_mode_quiet` and `forecast_city_strike_quiet` (`const PARTS: bool`) backed by `combat::{attack_strength_total_rules, city_defense_vs_total}` (checked against `Breakdown::total` in debug builds) and wired AI callers that never read `.parts`.
   - Eliminated per-round `Vec<UnitView>::clone()` in `Planner::forecast_siege_rounds` using a compact `Copy` struct (`SiegeEnemy`).
   - Guarded `view_in_or_adjacent_own_territory` behind `data::is_cossack_rules` and checked distance before `is_threat` in `city_strike_target`.

3. **O(1) visibility fast path, shared view sets, and single-pass aggregations (`crates/core/src/{visibility,view,rules/*,settlement,resources,improvements}.rs`, `crates/ai/src/{winchance,civilians,hard_defense}.rs`):**
   - Added `visibility::quick_unit_sees` for `team_sees`, `explicit_attack_target`, and ranged `check_visible_from` before materializing full `visible_tiles`.
   - Wrapped `PlayerView::city_gap_blocked` in `Shared<BTreeSet<Hex>>` (`#[serde(transparent)]`) and derived `PartialEq, Eq` on `EntryTable` for O(1) `compute_land_regions` reuse.
   - Converted `WinFacts::of`, `resources::source_counts`, and `resources::effective_resource_transfers` to single-pass scans, pre-marked `near_city` grids in `border_city_risks`/`unexplained_border_risks`, and replaced per-call allocations in `hard_defense::declaration_arrival_turns` with a thread-local epoch-stamped scratch buffer.

## Verification

- All `sim_bench` modes (`views`, `duel`, `small`, `eight`, `rollout`, `search`) produce bit-identical digests vs `1486ef8f` with −12.8% to −19.4% CPU time reductions (`eight`: −18.1% CPU, `search`: −14.7% wall).
- Local 6-player Hard census (`--games 8 --threads 4`): −14.1% user CPU time with 0/8 non-timing diffs.
