# Bit-Identical `PlayerView` & Hard AI Cache Invariants (`#2309`)

Date: 2026-12-21
PR: #2326 (`gemini/ai-view-fast-sim`)

## What Was Optimized & Cache Invariants

1. **`city_detail` 8-slot yield cache (`crates/core/src/view.rs`, `!full` only):**
   - In `ViewDetail::Decisions` (`full == false`), `economy::city_yields_for_item` emits no per-item label strings and depends on `item` solely through three disjoint cases: `None` (idle), `Some(ProductionItem::Project { project })` (4 variants), or any other `Some(item)` via `economy::auto_focus(c, item)` (3 variants; `egypt_nile_builds(Some(item))` is always `true` for non-projects).
   - Caching those 8 slots locally inside `city_detail` eliminates ~40–50 redundant `decadence_percent` scans per city while keeping `PlayerView` JSON byte-identical (`sim_bench views`).
   - **Invariant:** If any future rule makes `city_yields_for_item(..., false)` depend on a specific non-project `ProductionItem` beyond `auto_focus`, either add a slot or bypass the cache for that rule.

2. **`PublicView` viewer-independent hoisting (`crates/core/src/view.rs`):**
   - `revealed_era`, `courier_halls`, `imperial_diwans`, `colonias`, `royal_tombs`, `tomb_sites`, and `byzantine_capitals` depend only on `GameState` (not `me`) and are computed once per turn in `public_view(state)` (and `order_check_view`) instead of once per seat.

3. **`PlayerView::movement_path_with` early outs (`crates/core/src/view.rs`) & `Planner::movement_regions_for` (`crates/ai/src/scripted.rs`, `opportunity.rs`):**
   - `movement_path_with` returns early on `from == to` (after `self.index(from)?`), impassable destination (`!(can_embark && Coast) && move_cost_at(to_idx).is_none()`), and `open_from && !open_to`. Units trapped inside closed foreign borders (`!open_from`) still run the full egress path.
   - `Planner::movement_regions_for` builds connected components over `movement_path_with`'s exact passability (including unexplored tiles via `terrain_map` and Coast under Currency) keyed by `(target_team, at_war)`. Because `step_cost_at` is `Some` iff `move_cost_at` is `Some` (rivers only add cost), two tiles in different non-zero components provably have no path.

4. **`Planner::outlook_cache` scoped by RAII `OutlookMemoGuard` (`crates/ai/src/scripted.rs`, `plan.rs`):**
   - `campaign_outlook(city)` reads `self.campaigns.*` (`held_capture`, `active`, `seen_cities`, `plan`), `self.orders`, and `self.stance_forecast`.
   - Guarding it only on `orders.is_empty()` is unsafe because `reconcile_campaign`, `choose_plan`, `choose_rome_opening`, `choose_rome_second_war`, and `begin_campaign` mutate `campaigns.*` while `orders` is still empty.
   - **Invariant:** `outlook_cache` is ONLY enabled inside `Planner::enter_outlook_memo(&self) -> OutlookMemoGuard<'_, 'a>`. Because the guard holds an immutable borrow `&self`, Rust's borrow checker forbids any `&mut self` mutation of `Planner` while the memo is active, and `Drop` clears `outlook_cache` and resets `outlook_memo_active = false` immediately on exit.

5. **Short-radius Dijkstra/BFS trap (`civilians.rs`, `military.rs`):**
   - Replacing `BTreeMap<Hex, i32>` with `vec![i32::MAX; map.tiles.len()]` (6 KB) inside short-radius searches (`max_turns` 1–4, visiting ~10–30 tiles) called thousands of times per turn regressed seed `7000001` from `48.56` to `57.95 ms/turn` (+19%) due to repeated 6 KB allocation/zeroing. Keep sparse maps (or a reusable generation-stamped scratch buffer) for small bounded searches; use flat `Vec`s only when the scan is map-wide or reused across many queries.

## Measured Results

### `core_ceiling -- 3 7000001` (6p Standard Hard AI, 1 thread)

| Metric | Before (`master`) | After (`#2326`) | Delta |
|---|---:|---:|---:|
| **Baseline Hard AI (AI + View + Core)** | 53.66 ms/turn (18.6 t/s) | **48.99 ms/turn** (20.4 t/s) | **-8.7%** (+9.5% throughput) |
| **View(Decisions) + Core (no AI)** | 15.85 ms/turn | **14.98 ms/turn** | **-5.5%** (`hash_ok=true`) |
| `View(Decisions)` alone (derived) | 10.72 ms/turn | **9.93 ms/turn** | **-7.4%** |
| `crates/ai` alone (derived) | 37.81 ms/turn | **34.01 ms/turn** | **-10.1%** |

### `sim_bench` Master-vs-PR Differential (22 games, 5,603 turns, all 13 factions)

| Scenario | Games / Turns | `origin/master` Digest | PR `#2326` Digest | `master` ms/turn (CPU) | PR ms/turn (CPU) | Delta |
|---|---:|---|---|---:|---:|---:|
| `views` (`duel`) | — | `dc981d7918db586e` | `dc981d7918db586e` | — | — | Exact |
| `views` (`eight`) | — | `9699f98706ebf00a` | `9699f98706ebf00a` | — | — | Exact |
| `duel 16 1` | 16 / 3,964 | `bb3b0a112dc0a3f2` | `bb3b0a112dc0a3f2` | 30.499 | **28.879** | **-5.3%** |
| `small 4 1` | 4 / 1,153 | `5b888428b8316935` | `5b888428b8316935` | 32.016 | **29.708** | **-7.2%** |
| `eight 2 1` | 2 / 486 | `dc452982623bddba` | `dc452982623bddba` | 107.250 | **95.325** | **-11.1%** |

Next biggest `View(Decisions)` hotspots outside `view.rs` (for follow-up `lane:core` work): `economy::buy_cost_for` re-running `can_produce` + `settler_scale_count` per option, and `research::tech_unlocks_for`.
