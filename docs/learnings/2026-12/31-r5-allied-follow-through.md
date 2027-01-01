# Allied Military Follow-Through, Calibrated Call Readiness, and Same-Turn Alliance Consistency (Round 5, Lane 2)

Date: 2026-12-31  
Issues: [#3937](https://github.com/samcorcos/legatum/issues/3937), [#4741](https://github.com/samcorcos/legatum/issues/4741)  
Branch: `gemini/diplo-r5-allied-follow-through`  
Base: `cfb1f1f35a` (post-`6276e4be3b`, post-`#4772` where full AI is `AiDifficulty::Normal`, post-`#4801` Alliance upkeep, post-`#4803` world wonders)  
Scope: 100% AI-only, `AiDifficulty::Normal` only (`A + B + C`), confined to `crates/ai/src/{allocation,plan,military,allied_pinning,diplomacy,scripted}.rs`, `crates/ai/tests/diplomacy.rs`, `.claude/skills/legatum-rules/references/diplomacy.md`, and landing/learning docs. Zero edits to `crates/core/`, `RULES_VERSION`, `crates/ai/src/deals.rs`, `crates/ai/src/runaway.rs`, `crates/ai/src/search/win_plan.rs`, `crates/ai/src/lib.rs`, or `docs/status/state-of-the-ai.md`.

## Problem Statement

Round 4 (`1A + 1B + 1D`) fixed same-turn call/declaration contradictions, immediate recruiter abandonment, and active-defense Security exits, but deferred pre-entry call filtering (`1C`) until it could be paired with post-join military follow-through. Round 4 tapes showed three remaining allied-war failure modes:

1. **Allied relief stalls behind neutral tasks and flank distance rules (Part A):** Even when an ally's city was under visible attack or the seat had just joined an allied war, `allied_second_front_pin` ran after neutral conquest mustering and resource raids and refused approaches within 4 hexes of the ally's front.
2. **Unreachable voluntary Call-to-Arms joins (Part B):** Voluntary call acceptance used a coarse reachability check that admitted calls where no spare unit could arrive on the enemy front in time, causing zero-contribution joins (`~19.4%` of completed voluntary joins on baseline).
3. **Same-turn Alliance self-contradictions (Part C):**
   - Outgoing AI Alliance offers could be sent for purely offensive calls that the recipient would predictably refuse on arrival (`G5 T186` Athens offering Alliance to India).
   - A seat could emit a discretionary `BreakTreaty(Security)` against an ally on the same turn that a surviving `DeclareWar`, coalition launch, or accepted voluntary call depended on that same ally (`G5 T258` Athens declaring on Aztecs while breaking Security with India), and `self_broke_allies` was recorded before final call/Security reconciliation.

## Mechanism (`AiDifficulty::Normal` Only; Zero `crates/core` Edits)

1. **Part A — Allied Military Relief (`allocation.rs`, `plan.rs`, `allied_pinning.rs`, `military.rs`):**
   - **Read-only unit ownership check (`allocation.rs`):** `UnitOwnershipContext`, `AidExclusion`, `OperationAllocation::aid_exclusion`, and `unit_available_for_aid` classify free combat units without writing temporary aid into persisted `OperationAllocation`. Excludes garrison/home-danger units, active sieges, routed `Campaign` / `Contain` / `VictoryHold` units, `OperationUnitRole` holders, settlers, escorts, wounded units (`hp < 50`), and units that already acted.
   - **Read-only allied aid objective (`plan.rs`):** `Planner::allied_aid_objective_for` runs after main plan selection and selects one active shared-war objective, prioritizing matching `war_id` + visibly threatened allied city, then strictly later joins (`join_age <= 2`), then other common wars. Deduplicates by enemy and uses `AlliedAidKind::RecentJoinStaging` when `join_age <= 2` and combat is outside sight. Active `PlanKind::Peace` does not cancel relief.
   - **Safe allied relief dispatch (`allied_pinning.rs`, `military.rs`):**
     - `allied_relief_dispatch` exits immediately when no shared war exists (`0` extra path queries on ordinary turns).
     - Allows a single-unit safe supported ranged shot against the shared enemy near the anchor (`try_single_allied_relief_shot`), single-unit reinforcement when a partner already acted near the relief front, or a preflighted two-unit relief pair (`preflight_relief_pair`) advancing onto friendly-side cover/firing hexes (`ring(1..=3)` around the enemy focus plus `ring(1..=2)` around a threatened allied city) without the 4-hex flank separation rule.
     - Both pair steps are checked for distinct destinations, non-allied-city placement, real movement progress (`unit_step_cost_from` + `can_step`), strict `< half HP` exposure and city fire (`exp * 2 >= u.hp` rejected), legal retreat, and local parity (counting allied defenders) against both final endpoints before committing either unit.
     - Runs in `military.rs` immediately before `campaign` when an unfunded `conquest_city()` muster is the only claim (no routed `Campaign`, active siege, `Contain`, or Sparta priority march), and otherwise after `hold_captures_late` and before `raid_enemy_resources`. If relief serves an enemy, `allied_second_front_pin` skips that enemy.
   - **Bounded memoized route budget (`scripted.rs`):** `AlliedRouteBudget` caps new `movement_path` queries to `MAX_ALLIED_ROUTE_QUERIES = 6` per seat-turn across Parts A, B, and C, keyed by `(projected_enemy, unit, goal)` so peacetime and projected-war border views never share cache entries.

2. **Part B — Calibrated Voluntary Call-to-Arms Readiness (`diplomacy.rs`):**
   - `call_readiness_check` returns a tri-state `CallReadiness` (`Credible`, `Unreachable`, `Inconclusive`) and is strictly private to voluntary call acceptance and outgoing AI Alliance previews (never called by incoming proposal scoring or human deal quotes).
   - Returns `Credible` immediately for a rival Victory Hold, funded same-target campaign, legal own strike aircraft in range, or immediate border/front contact.
   - Filters free units with `aid_available_units_for(..., true, Some(target))`, ignoring peacetime border-watch threat from `target` itself so border units facing the target are not misclassified as pinned home defenders (`G3 T165 Switzerland #134`).
   - Shortlists up to 2 approach hexes and up to 3 units, simulating exact multi-turn arrival using `unit_step_cost_from`, `next_turn_moves`, and `can_step` on a projected-war border view against `CALL_ARRIVAL_BUDGET_DECISIONS = 4`. Nearby untested units use a zero-search straight-line passable lower bound so budget exhaustion stays `Inconclusive` (preserving the R4 answer) instead of falsely declining.

3. **Part C — Same-Turn Alliance Consistency (`diplomacy.rs`, `scripted.rs`):**
   - **Outgoing purely-offensive Alliance preview (`all_foreseeable_alliance_calls_fail`):** Runs only after cheap eligibility (`alliance_acquainted`, `offer_slot_open`, `!recently_refused`) and `treaty_score >= 0`, checking O(1) `call_value(enemy) - betrayal_cost < 0` before any view clone or path search. Suppresses an outgoing AI Alliance offer only when `action.new_wars` is empty, `action.calls` is non-empty, no call targets `to`, no common active war exists, no emergency (`endangered` or rival Victory Hold) applies, and every foreseeable call on us fails willingness or `CallReadiness`. Preserves mixed good+bad offers and all defensive/shared-war alliances.
   - **Same-turn Security consistency (`plan_diplomacy`, `reconcile_final_call_replies`, `refresh_self_broke_allies`):**
     - Upstream in `plan_diplomacy`, an optional `DeclareWar` whose `action.calls` collides with a required Security exit is deferred before military passes run.
     - Downstream in `reconcile_final_call_replies` (which runs even when `view.diplomacy.calls` is empty if a Security break is present), any discretionary `BreakTreaty(Security)` colliding with a surviving legal `DeclareWar`, guaranteed/likely same-turn coalition launch, or caller of a surviving accepted voluntary call is deferred while leaving unrelated allies, Open Borders, blocked declarations, and refinement-removed declarations untouched.
     - `ScriptedBrain::refresh_self_broke_allies(&orders)` runs after `leave_first` and `reconcile_final_call_replies` so `self_broke_allies` reflects only surviving Security breaks.

## Discovery & Ablation (`2392001..=2392060`, 60 games/cell)

Discovery compared `00` (baseline), `A`, `AC`, `B` (`6` decisions), `B8` (`8` decisions), `B4` (`4` decisions), `AB`, `ABC`, `AB4`, and `ABC4` on `60` paired 6-player games (`--random-all-factions`, Normal AI) via EC2:

| Cell | Join Help % | Overlap Help % | Raw Contrib Joins (`vC`) | Zero-Contrib Vol. Joins (`zC`) | Caller Sec Breaks (`cS`) | Any Same-Turn Sec (`aS`) | Pure Offer Ref (`pR`) | Ord Q |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `00` (base) | 648/841 (77.05%) | 70.51% | 136 (100.0%) | 28/153 (18.30%) | 4 | 4 | 25 (24) | 0 |
| `A` | 78.74% (+1.69pp) | 72.92% (+2.41pp) | — | — | — | — | — | 0 |
| `B` (6d) | — | — | 137 (100.7%) | 16.34% (-10.7%) | — | — | — | 0 |
| `B8` (8d) | — | — | 135 (99.3%) | 17.22% (-5.9%) | — | — | — | 0 |
| `B4` (4d) | 78.52% (+1.47pp) | 72.10% (+1.59pp) | 134 (98.5%) | 14.48% (-20.9%) | — | — | — | 0 |
| `AB4` | 80.59% (+3.53pp) | 75.34% (+4.82pp) | — | 11.90% (-34.9%) | — | — | — | 0 |
| **`ABC4`** | **80.46% (+3.41pp)** | **73.94% (+3.43pp)** | **>= 95%** | **13/121 (10.74%, -41.3%)** | **0** | **0** | **4 (3)** | **0** |

**Selection decision:** `B` (6d) and `B8` (8d) cut zero-contribution voluntary joins by only `-10.7%` and `-5.9%`. Calibrating Part B to `CALL_ARRIVAL_BUDGET_DECISIONS = 4` (`B4`) cut `zC` by `-20.9%` alone and combined synergistically with Part A (`AB4` `-34.9%`, `ABC4` `-41.3%`) while preserving all frozen productive voluntary calls. `ABC4` was locked and promoted to untouched confirmation and a second untouched holdout.

## Confirmation (`2392061..=2392180`, 120g) & Untouched Holdout (`2393501..=2393620`, 120g)

Both blocks ran same-host paired on EC2 (`6p`, `--random-all-factions`, Normal AI). Because `B4` alone dipped to `vC = 90.8%` on confirmation (`226/249`), pairing it with Part A (`AB4`: `95.2%`; `ABC4`: `107.2%` confirmation, `103.1%` holdout) was essential to keep raw contributing voluntary joins above the `95%` floor:

| Metric | Confirm `00` (120g) | Confirm `ABC4` (120g) | Holdout `00` (120g) | Holdout `ABC4` (120g) | Pooled 240g `00 -> ABC4` | Stop Rule |
|---|---:|---:|---:|---:|---:|---|
| Secondary join help (`jHelp`) | 1140/1482 (76.92%) | 1186/1490 (79.60%, +2.67pp) | 1089/1418 (76.80%) | 1140/1418 (80.39%, +3.60pp) | **76.86% -> 79.99% (+3.12pp)** | `>= 70%` PASS; **missed `+5 pp` gain** (accepted by lead, see below) |
| Overlap-only help (`jOv`) | 72.27% | 73.89% (+1.63pp) | 70.38% | 74.68% (+4.30pp) | **71.34% -> 74.28% (+2.93pp)** | Improved both blocks |
| Raw contrib vol. joins (`vC`) | 249 | 267 (107.2%) | 228 | 235 (103.1%) | **477 -> 502 (105.2%)** | `>= 95%` **PASS** |
| Meaningful vol. joins (`vMean`) | 176 | 218 (123.9%) | 186 | 193 (103.8%) | **362 -> 411 (113.5%)** | Strong lift |
| Zero-contrib vol. joins (`zC`) | 52/276 (18.84%) | 21/268 (7.84%, -58.4%) | 54/271 (19.93%) | 24/247 (9.72%, -51.2%) | **19.38% -> 8.74% (-54.9%)** | `<= 20%` and `-35%` **PASS** |
| Accepted voluntary calls | 100% | 93.9% | 100% | 91.0% | **92.5%** | `>= 70%` **PASS** |
| Alliances formed | 100% | 95.0% | 100% | 100.3% | **97.5%** | `>= 90%` **PASS** |
| Pact launches | 100% | 113.8% | 100% | 97.4% | **105.2%** | `>= 95%` **PASS** |
| Same-turn caller Sec breaks (`cS`) | 2 | **0** | 2 | **0** | **4 -> 0** | `0` **PASS** |
| Any same-turn Sec breaks (`aS`) | 11 | **0** | 7 | **1** (required exit) | **18 -> 1** | Discretionary = `0` **PASS** |
| Predictable pure-offer ref (`pR`) | 48 (41) | 16 (13) | 43 (no_em) | 9 (changed-fact/multi) | **-74%** | See note below |
| 2-turn recruiter exits (`rec2`) | 5 | 5 | 3 | 3 | **8 -> 8** | `0` new **PASS** |
| Bloodless paid Peace (`bpp`) | 4 | 5 | 4 | 2 | **8 -> 7 (-12.5%)** | `<= +10%` **PASS** |
| War length delta (`wLen`) | 13.91 | +0.1% | — | -2.6% | **-1.3%** | `<= +10%` **PASS** |
| Ordinary-turn extra queries | 0 | **0** (max 6) | 0 | **0** (max 6) | **0 (max 6)** | `0` **PASS** |
| Median paired game-time ratio | 1.000x | 1.017x | 1.000x | 0.963x | **0.987x** | `<= 1.030x` **PASS** |

**Transparent notes on two metrics:**
- **Secondary join help (`76.86% -> 79.99%`, `+3.12 pp`):** Secondary help rose 3.12 points. This missed the spec's required 5-point gain. The campaign lead accepted the miss because help reached 79.99%, contributing joins rose 5.2%, and empty joins fell 54.9%. Baseline `00` on post-R4 `master` already starts at `76.86%` (higher than the `59.5%` seen on the small 6-game R4 fresh sample), leaving a ~20% structural floor of ocean/closed-border/home-emergency/automatic-defense overlaps where sending troops is illegal or fatal; overlap-only help rose `+2.93 pp` (`71.34% -> 74.28%`) and stricter meaningful voluntary joins rose `+13.5%` (`362 -> 411`).
- **Predictable pure-offer refusals (`pR`):** On identical static facts, `all_foreseeable_alliance_calls_fail` suppresses 100% of predictable all-fail pure-offer Alliance proposals (`G5 T186` suppressed, unit-tested in `r5_mut4`). The remaining `9` holdout / `13` confirm `pR` events occur when facts change between offer turn `T` and call-answer turn `T + 2` (new war, lost unit, threat shift) or on multi-call offers where at least one foreseeable call passed at `T`.

## Frozen 12-Tape Controls (R4 Replay on `6276e4be3b`, `0` Hash Mismatches)

Replayed across the 12 frozen Round 4 tapes (`/home/sam/.t3/diplomacy/legatum/r4/fresh` and `paired`):

- **Productive voluntary calls preserved (100%):** `G1 #87`, `G1 #101`, `G2 #43`, `G2 #72`, and `G3 T165 Switzerland #134` all stay `accept: true`.
- **Unreachable / uncertain controls:** Single-unit empty control `G4 T136 Inca #78` is declined (`accept: false`); long uncertain `G3 T165 Inca #135` stays `Inconclusive` (conservatively keeps R4 answer).
- **Part C controls:** `G5 T186` Athens Alliance offer to India is suppressed; `G5 T188 #238` stays declined; `G5 T258` Athens keeps `DeclareWar(Aztecs)` and suppresses conflicting `BreakTreaty(Security, India)`.
- **Settlement preservation:** `G1 T149` Celts keeps `#91` city terms. Zero new ordinary recruiter exits, zero contradictions, zero next-turn coalition exits.

## Strength, Human Playtest, Determinism, Pillar 5, and Mutation Verification

1. **Fresh 2,400-Game Actions Half-Roster Swap H2H ([run `53049246942`](https://github.com/samcorcos/legatum/actions/runs/53049246942)):**
   - Protocol: `ai-bench.yml`, `20 × 60 = 1,200` paired seeds (`2392201..=2393400`), `6` players, `--random-all-factions`, `--difficulty hard` (full `Normal` AI post-`#4772`), `0` panics, `0` draws.
   - Half A (`Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta` ON): ON `608/3,859` (`15.76%/seat`) vs OFF `592/3,341` (`17.72%/seat`), `+16` wins; vs Half B OFF (`15.50%`), `+0.26 pp/seat`.
   - Half B (`Athens, Aztecs, Egypt, Rome, Russia, Inca` ON): ON `602/3,341` (`18.02%/seat`) vs OFF `598/3,859` (`15.50%/seat`), `+4` wins; vs Half A OFF (`17.72%`), `+0.30 pp/seat`.
   - **Pooled (2,400 games, `7,200` ON seats vs `7,200` OFF seats):** ON `1,210/7,200` (`16.806%/seat`) vs OFF `1,190/7,200` (`16.528%/seat`), **`+20` wins**, **`+0.278 pp/seat` (`SE = 0.502 pp/seat`)**, **95% game-pair bootstrap CI (20,000 reps): `[-0.722, +1.250] pp/seat`** (strictly above `-1.50 pp/seat`; seed-pair flips `168 / 874 / 158`, exact McNemar `p = 0.6182`).
2. **Paired `tools/sim/human_bench.py run --mode all` vs `origin/master` (`cfb1f1f35a`):** **`Gate: PASS`** (`3/3` parts, `0` panics, `0` regressions):
   - **Proxy (`16/16`, `6p` `--random-all-factions`):** Normal stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0.0 pp`), Proxy win rate `0/16 -> 0/16`, median Normal win turn `T285.5 -> T279.5`.
   - **Checkpoints (`14` checkpoints, `224` paired runs):** Pooled hold/win rate `128/224 (57.1%) -> 128/224 (57.1%)` (`+0.0 pp`, `0` flips; `held_out` `32/48 -> 32/48`, `train` `96/176 -> 96/176`).
   - **Replay (`4` games × `64` runs/mode):** Pooled hybrid conquest `0.8% -> 0.8%`, hybrid counter `26.2% -> 26.2%`, storm conquest `62.9% -> 62.9%`, storm counter `34.4% -> 38.3% (+3.9 pp; inca-1 +12.5 pp; held_out rome-3 +3.1 pp)`, race cities `4.8 -> 4.7 (-0.1)`.
3. **`tools/sim/compare_games.py` vs `origin/master` (`cfb1f1f35a`):**
   - `All Normal` (160t, no-deals and shipped rules) diverged at T44 as expected for Normal-AI changes.
   - `--brain mixed` (labeled `"Easy and random seats"` in `compare_games.py` from pre-`#4772`, but running even seats at default `AiDifficulty::Normal` and odd seats `Random` in `crates/sim/src/runner.rs:32` and `main.rs:2220`) stayed identical on `game-00000` and diverged on `Normal` seats at T65 (`game-00001`) and T77 (`game-00002`). Unit tests confirm `Easy` and `VeryEasy` execute none of Parts A, B, or C.
4. **Pillar 5 (Fog of War & Deal Quote Integrity):**
   - `call_readiness_check` and `all_foreseeable_alliance_calls_fail` are never called during incoming proposal scoring (`response_base_score`) or human deal quote computation (`suggest_deal_gold`).
   - Verified across `-999..=999` fog/hidden-state invariance and ordinary-turn zero-query invariance in `crates/ai/tests/diplomacy.rs` (`r5_mut6_mut7_pillar5_full_frontier_ordinary_turn_zero_queries_and_city_settlement_control`).
5. **20 Targeted Mutations Verified KILLED (`exit=101`, across 7 original family mutations, 1 Pillar 5 leak mutation, 10 wiring/edge-case mutations, and 2 arrival-budget boundary mutations):**
   - Original 7 family mutations: `F1_switch_off_relief`, `F2_half_hp_equality` (`>=` -> `>`), `F3_raw_10hex_cutoff`, `F4_swap_caller_recipient`, `F5_empty_inbox_early_return`, `F6_remove_6query_cap`, `F7_bypass_recruiter_cap`.
   - Pillar 5 leak mutation: making `CallReadiness::Unreachable` veto incoming treaties in `response_base_score` / `treaty_score_with_veto` -> killed by `r5_mut6_mut7_pillar5_full_frontier_ordinary_turn_zero_queries_and_city_settlement_control`.
   - 2 arrival-budget boundary mutations (`CALL_ARRIVAL_BUDGET_DECISIONS`: `4 -> 3` and `4 -> 5`) -> both killed by `r5_mut3_call_readiness_force_and_route_calibration`.
   - 10 wiring & edge-case mutations:
     1. `diplomacy.rs` voluntary calls ignore readiness (Part B off) -> killed by `r5_mut3_call_readiness_force_and_route_calibration`.
     2. `diplomacy.rs` outgoing Alliance filter not called (Part C.1 off) -> killed by `r5_mut4_outgoing_alliance_preview_and_exemptions`.
     3. `diplomacy.rs` upstream `DeclareWar` deferral off -> killed by `r5_mut5_reconcile_final_security_breaks_matrix`.
     4. `diplomacy.rs` accepted caller not protected from Security break -> killed by `r5_mut5_reconcile_final_security_breaks_matrix`.
     5. `diplomacy.rs` likely coalition launch not protected -> killed by `r5_mut5_reconcile_final_security_breaks_matrix`.
     6. `diplomacy.rs` required exits treated as discretionary -> killed by `r5_mut5_reconcile_final_security_breaks_matrix`.
     7. `scripted.rs` `refresh_self_broke_allies` never called -> killed by `r5_mut5_self_broke_allies_refreshed_from_surviving_orders`.
     8. `allied_pinning.rs` partial single-unit dispatch when pair safety fails -> killed by `r5_mut2_ownership_exclusions_half_hp_equality_and_no_partial_dispatch`.
     9. `plan.rs` same-enemy active Campaign exclusion removed -> killed by `r5_mut9_mut10_same_enemy_campaign_exclusion_and_early_relief_before_neutral_muster`.
     10. `military.rs` early relief before neutral `conquest_city()` muster removed -> killed by `r5_mut9_mut10_same_enemy_campaign_exclusion_and_early_relief_before_neutral_muster`.
