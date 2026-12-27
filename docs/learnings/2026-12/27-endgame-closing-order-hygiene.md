# 2026-12-27 — Endgame Closing & `win_plan` Cross-Border Order Hygiene (Refs #3408)

## Summary

Targeted Hard-only **correctness & order-hygiene** PR implementing Consensus RFC v5 (#3408) with zero `crates/core` edits and **no FFA Elo claim**:

1. **Bounded closing-only Gold floor (`crates/ai/src/scripted.rs`, `crates/ai/src/age_cards.rs`):**
   - Added `Planner::closing_tribute_reserve` + `closing_tribute_reserve_for(&orders)` forwarded into `turn_gold_floor` alongside `city_buy_savings` and `operation_reserve_for(&orders)`.
   - Set only on Hard when `!no_gold && !city_threatened && !endangered && !city_air_threatened`, for either a downstream multi-card `closing_plan` Tribute (`pay.closing_reserve_gold`) or an unpaid winning Gold Tribute reachable within `CLOSING_TRIBUTE_MAX_TURNS = 6` turns (`tribute_save_turns.min(6)`).
   - Never forwards ordinary 15-turn `age_card_savings`, never double-reserves a Tribute already ordered this turn, credits `pay.vp` against `short` only when `pay.scores_this_turn` is true (so starting a multi-turn `near_win` Treatise does not drop the reserve for an imminent Gold Tribute), and releases to `0` when threatened, endangered, or within strike range of visible hostile aircraft.
2. **Deleted unused `Planner::faction_goal_savings` (`crates/ai/src/scripted.rs`):**
   - Declared, zero-initialized, read in `gold_reserve_without_operation()`, never written in production code.
3. **Same-resolution & bounded `<= 6t` winning `Treatise` / `Food` Tribute (`crates/ai/src/age_cards.rs`):**
   - Core applies `Action::PayAgeCard` before city Food/Science resolution on the same turn (`rules/mod.rs`, `cities.rs`), and Food Tribute suspends road-network food sharing (`#3378`, `CityDetail::shared_food`) and skips razing/resisting/unannexed cities.
   - `food_tribute_income()` now excludes `c.razing`, non-`Annexed` outposts, and `d.shared_food`.
   - Already-covered `certain_win` cards (instant Gold/Levy/Emigration/Triumph + banked Treatise) rank strictly ahead of projected same-turn `wins` (`p.current + same_turn_science >= amount` or `same_turn_food >= amount`, which are only credited when `!city_threatened`).
   - Added a separate `near_win` urgency tier (`NEAR_WIN_MAX_TURNS = 6`, unthreatened, `!endangered`, `1..=card.vp` short of `vp_target`) ranked strictly below `wins` and `closing` and strictly above ordinary non-closing cards, bypassing the routine `!safe` wartime block.
4. **Cross-border move cleanup in `win_plan::refine_diplomacy` (`crates/ai/src/search/win_plan.rs`):**
   - When either diplomacy veto block (Block A or Byzantium Block B) removes `Order::DeclareWar { against }`, `strip_vetoed_cross_border_moves` removes `MoveUnit` / `MoveUnitPath` orders that became illegal closed-border moves.
   - Mirrors core's `rules::units::validate_unit_order` / `check_declared_path` (accepting any `MoveUnit` legal in either plain `view` or remaining-declared `effective`, and checking `MoveUnitPath` borders against plain `view` except peak attacks on remaining-declared enemies), preserving legal domestic, open-borders, already-at-war, exploration, and egress moves.
   - **Downstream interaction:** Because `refine_diplomacy` runs before `refine_gold_spending` (and `joint_tactics`), units whose illegal cross-border moves are stripped leave `active_units` and become eligible for `UpgradeUnit` in `refine_gold_spending` on that turn.

## Measurements

### 1. Invalid-Order Audit on Rules 176 (`bc354940b`, 160 Independent Full `Live Hard` Playthroughs)
Seeds `150001..=150128` (128 × 6p, `--random-all-factions`, Medium) + `158001..=158032` (32 × 8p, `--random-all-factions`, Medium), all seats `SearchConfig::live_hard()`. These are **independent full playthroughs** (not single-turn same-state replays), so non-border invalid orders can differ slightly after game trajectories diverge:

| Metric (`validate_orders`, 160g full playthroughs) | Control (`bc354940b`) | Treatment (`Fix 1–4`) | Delta |
|---|---:|---:|---:|
| Total invalid orders | `14,279` | **`330`** | **`-13,949` (`-97.69%`)** |
| Closed-border invalid orders | `14,245` | **`290`** | **`-13,955` (`-97.96%`)** |
| Non-border invalid orders | `34` | `40` | `+6` (trajectory divergence) |

**Attribution of remaining `290` closed-border invalid orders (`has_dw=false`):** `269` `MoveUnit` (`destination cannot be reached with the current borders`) from non-`win_plan` passes on turns with no `DeclareWar`, `19` `Other` closed-territory orders (e.g., heal-in-closed-land), and `2` `RangedAttack`.

### 2. Paired 30-Turn Endgame Check on Rules 175 (`7056bc61c`, Pre-Rebase, `N = 36` Independent M8 Delayed Games)
Cloned via `Session::save_json` at the first delayed 1-or-2-VP-short turn per game (`6p = 26`, `8p = 10`, all seats `Live Hard`):

| Arm (Rules 175 `7056bc61c`) | `N` | Completed Wins | Hold Completions | Reached Hold | Mean Turns to First Hold | Home Cities Lost | Capital Lost | 30t Window Invalid Orders |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Control (`7056bc61c`) | 36 | 19 | 18 | 21 | 8.90 | 46 | 1 | 6 |
| Exploratory `15t` `closing_tribute_reserve` | 36 | 18 (`-1`) | 17 (`-1`) | 21 (`+0`) | 9.14 (`+0.24t`) | 47 (`+1`) | 1 (`+0`) | 3 (`-3`) |
| **Shipped `<= 6t` `closing_tribute_reserve`** | **36** | **19 (`+0`)** | **18 (`+0`)** | **21 (`+0`)** | **8.90 (`+0.00t`)** | **46 (`+0`)** | **1 (`+0`)** | **3 (`-3`)** |

On this `N = 36` sample, the shipped `<= 6t` arm measured `+0` across wins, hold completions, turns to first hold, home cities lost, and capitals lost (no closing win-rate gain was measured). The exploratory `15t` arm's `-1` win / `-1` hold completion / `+0.24t` / `+1` city lost is within noise at `N = 36` and is not statistical proof; we kept the conservative `<= 6t` bound to match `NEAR_WIN_MAX_TURNS` and avoid long 10–15t freezes during multi-front wars.

## Tape Verification (Rules 176 `bc354940b`)

- Easy/Normal `default_ai_tapes_are_pinned` (`[1876421772229855487, 5027539426258010303, 15835142876382324618]`): **100% unchanged**.
- `determinism` (`12/12`): **100% unchanged**.
- Hard-only `scripted_hard_city_fire_tape` (seed `3_200_001`): refreshed `14522079470897937344 -> 12058030654026847125` — turn-by-turn diff confirmed Turn 54 `P2 Athens` dropped from `inv=2 -> inv=0` after Fix 4 stripped two core-rejected cross-border `MoveUnit` orders (`UnitId(6) -> (13, 18)` and `UnitId(75) -> (12, 20)`) into Mongol closed borders following a vetoed `DeclareWar`.
