# Hard Switzerland: protecting the 5,000-Gold Reserve in `win_plan::refine_gold_spending` (2026-12-09)

## Diagnosis

In the Rules 124 1,056-game all-faction census (`e8341f6f`, seeds `1910001..1911056`), Hard Switzerland won `80/768 (10.42%)` despite `77.0%` survival (`WR|Alive` `13.5%`), ending with `>= 5,000` Gold in only `15/768` games (`43/768` peak). Replaying rich losing seed `1410180` (`T264..T298`) exposed a direct bypass in shipped Hard (`SearchBrain` with `SearchConfig::experimental_full()`, `win_plan: true`):

- `crates/ai/src/search/win_plan.rs::refine_gold_spending` runs after `ScriptedBrain` with hardcoded `upgrade_reserve = 80`, `mil_buy_reserve = 160`, and `econ_buy_reserve = 220` and **zero awareness of `SWISS_HOARD_GOLD` (`5,000`)**.
- Every turn, `refine_gold_spending` drained held 5,000-Gold Reserves back below 5,000 (breaking the +2 VP National Reserve goal), bought pure-Science `ResearchLab`s even after all technologies were researched, and bought Era-1 `Spearman`s in late eras (`power * 1000 / cost`) only to spend more Gold upgrading them.

## Fix & Code Budget

- Updated `crates/ai/src/search/win_plan.rs::refine_gold_spending` for `Faction::Switzerland` only:
  - Gates both Reserve saving modes on an actual live Reserve goal (`!rule_switched_off(SwissGoal)` and `view.faction_goal.live`) so switching `SwissGoal` off never suppresses eligible buys.
  - Evaluates the `5,000`-Gold Reserve floor against **post-spend end-of-turn treasury** (`after_spend >= 5,000 && after_spend + post_gpt >= 5,000`), reusing the unchanged `funding::projected_net_gold(view, orders, extra_units + switched)` plus a Swiss-only `switched` count of own cities whose last `Order::SetProduction` switches to a 1-turn paid unit (`turns == 1 && resource_blocker.is_none()`), then adjusting post-spend Swiss interest (`swiss_interest_at` including `decadence_cut` and `SwissInterest` rule check). Leaving `funding.rs` untouched guarantees zero behavioral changes for non-Swiss callers.
  - Enforces that post-spend Reserve check on `UpgradeUnit`, military `BuyItem`, and economic `BuyItem` whenever the National Reserve goal is held (`done`) or within 35 turns of 5,000 Gold while the +2 VP would reach `s.target` (`swiss_saving_wins`), and on peaceful economic `BuyItem`s (`gold >= 2,500 && gold + net_gpt * 25 >= 5,000` at peace with no threatened cities, leaving mid-game peacetime upgrades active).
  - Skips obsolete unit buys (`unit_era_tier(unit) + 1 < view.era_of(me)`) and post-tech-tree pure-Science buildings (`techs_done && stats.yields.production <= 0`) for Switzerland.
- Retired permanently-off bit flags `runaway_coalition` bit 8 (`runaway.rs`, `operation.rs`), `india_playbook` bit 4 (`diplomacy.rs`, `operation_search.rs`), and Oct-2026 war-suite-negative `door_parts` bits 2 & 32 (`door.rs`, `door_tests.rs`, plus dead `military.rs::assault_city_at`) while keeping gene ranges intact. Against merge base `b192a770`, `crates/ai/` is strictly net-negative on both production and total lines: **production `-51` lines (`+105/-156`: `diplomacy.rs -8`, `door.rs -100`, `military.rs -5`, `operation.rs 0`, `params.rs 0`, `runaway.rs -21`, `search/win_plan.rs +83`), tests `+41` lines (`+162/-121`), total `git diff --numstat -- crates/ai`: `-10` lines (`+265/-275`)**.
- Added positive-control unit tests (`swiss_gold_spending_protects_reserve_and_skips_obsolete_and_post_tech_buys`) in `crates/ai/src/search/win_plan.rs` covering SwissGoal off/on, post-spend interest drop (`5,201 -> 4,998` vs `5,000`), nonempty incoming military `BuyItem` order projection (`5,504 -> 4,997` vs `5,000`), switched-in 1-turn `SetProduction` unit completion (`5,204 -> 4,997` vs `5,000`), wartime military-buy upkeep (`5,201 -> 4,998` vs `5,001`), wartime obsolete `Spearman` filtering, and post-tech `ResearchLab` filtering.

## Verification

- **Earlier Swiss iteration (`d576a9d2` → `6c9371dc`, same-bank 1,056-game validation, `ai-bench.yml`, run `48264232299`, seeds `1910001..1911056`, 768 seats/faction, 0 panics):** measures the earlier pre-rebase Swiss Reserve pass (reusing the earlier held-out seed bank and predating Celts integration, retired-bit cleanup, and the Swiss-only incoming-order / switched-1-turn `projected_net_gold` refinement at the current head):
  - Switzerland: **`81/768 (10.55%) -> 93/768 (12.11%)`**, **`+1.56 pp`**, flips **`+46/-34`**, exact two-sided McNemar **`p = 0.219`**, VP Share Δ **`+0.56 pp`**, **`end5k 17 -> 36 (+112%)`**, **`peak5k 41 -> 57`**, Avg VP `4.10 -> 4.28`, Avg Gold `557.8 -> 896.6`.
  - Surgical isolation: **`0/288` diffs** in non-Swiss lobbies (excluding `wall_ms`).
- **Prior pre-review held-out (`ai-bench.yml`, run `48246899023`, `dfec12ca` vs `e8341f6f`, seeds `1910001..1911056`, 768 seats/faction, 0 panics):** Switzerland `80/768 (10.42%) -> 91/768 (11.85%, +1.43 pp, flips +44/-33, exact p = 0.254, VP Share Δ +0.54 pp, end5k 15 -> 34, peak5k 43 -> 53, 0/288 non-Swiss diffs)`.
- **Historical pre-rebase screening (`ai-bench.yml`, run `48238933164`, `074ba741` vs `f513fd78`, seeds `1410001..1410528`, 528 games, 384 Swiss seats, 0 panics):** Switzerland `45/384 (11.72%) -> 61/384 (15.89%, +4.17 pp, flips +32/-16, exact McNemar p = 0.029, VP Share Δ +0.86 pp, end5k 11 -> 28, 0/144 non-Swiss diffs)`.
- **Public 3-part human-play gate for the earlier Swiss iteration `d576a9d2` → `6c9371dc` (`tools/sim/human_bench.py`, 0 panics):**
  - Checkpoints (`12` scenarios / `192` paired runs vs `d576a9d2`): `64/192 (33.3%) -> 64/192 (33.3%, +0.0 pp, +0/-0, Δ Score +0.0)`.
  - Proxy v7 (`16` paired games): Hard stop `16/16 (100.0%) -> 16/16 (100.0%, +0.0 pp, +0/-0, p = 1.0000)`, Proxy survival `2/16`, median win turn `T280`, `0` panics.
  - Recorded human games (`3` games / `192` salts per mode): `Gate: PASS`.
  - Overall verdict: **`Gate: PASS`**.
- **Determinism & Easy/Normal pins:** `scripted_hard_city_fire_tape_is_pinned` and `default_ai_tapes_are_pinned` both passed with zero tape pin changes.

## Lesson

Because shipped Hard runs `SearchConfig::experimental_full()` (`win_plan: true`), any faction-specific treasury reserve enforced only inside `ScriptedBrain` is silently drained by `win_plan::refine_gold_spending`. Post-passes that spend Gold must honor live faction treasury goals (`SWISS_HOARD_GOLD`), guard saving modes on an active `faction_goal`, evaluate post-spend interest/upkeep against end-of-turn treasury, and skip obsolete units and post-tech-tree Science buildings.
