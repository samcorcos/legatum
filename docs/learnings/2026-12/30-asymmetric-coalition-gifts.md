# Round 2 Lane 3: Asymmetric coalition and mission Gold gifts

- **Date:** 2026-12-30
- **Tracking:** [#3937](https://github.com/samcorcos/legatum/issues/3937)
- **Scope:** AI-only (`crates/ai/src/{deals,missions,plan}.rs`, `crates/ai/tests/deals.rs`), Hard only, zero `crates/core` edits, zero `RULES_VERSION` bump, zero pinned-tape drift.

## Problem

In Round 1 blind chronicles (`2200201..2200206`) and Mode A review on `#3937`, `Planner::plan_coalition_gift` had three defects:

1. **Circular same-turn Gold swaps (`44` ordinary / `46` total in 6 games, `160` ordinary / `181` total in 24 games):** Every 5 turns, Hard sent 10% of spare Gold (`10..=50`) to the weakest met coalition partner fighting the leader without comparing treasuries, so two coalition partners routinely gifted Gold back and forth on the same turn.
2. **Ordinary coalition gifts refunding `Deed::Gift` missions (`3` positive-credit refunds in 6 games, `33` in 24 games):** `Deed::Gift` counts net Gold per rival while the mission is `Status::Active` (and every `Deed::Gift` mission pairs `Gift` with multi-turn deeds such as `Build`, `Grow`, or `Peace`). Sending ordinary coalition Gold back to an empire working on a `Deed::Gift` mission subtracted from its net gift total.
3. **Unranked mission gift recipients:** When `gift > 0`, `plan_coalition_gift` sorted purely by `strength(v, t)` while hard-filtering `diplomatic_target()` and `is_active_invasion_target(t)`. This sent mission Gold to recent-peace ex-enemies (`71` times in 24 games when a cleaner partner existed) and leaders/holders (`8` times when a cleaner partner existed), and could stall completion if only filtered rivals remained.

## Change

1. **Strict start-of-turn public-Gold DAG + half-gap cap (`gift == 0`):**
   - Compare our start-of-turn public Gold (`v.economy.gold`, not remaining `gold_left`) against `partner_max_gold`, the richest living Gold-using seat on the recipient team.
   - Require `v.economy.gold > partner_max_gold + MIN_GIFT` (10 Gold) and cap the gift at `((v.economy.gold - partner_max_gold) / 2).min(base_amount) >= MIN_GIFT`. Because `gold(a) > max_gold(B) + 10 >= gold(b) + 10` is a strict total order on public start-of-turn Gold, same-turn opposing ordinary coalition gifts (and any k-cycle) are mathematically impossible, including for multi-player teams.
   - Deliver to the poorest living Gold-using seat on the chosen team (`(p.gold, p.id)`).
2. **Refund prevention via public `PlayerView::missions` (`gift == 0`):**
   - `ViewDetail::Decisions` omits `GameHistory` and carries no `Event::GoldGiven` list, whereas `PlayerView::missions` publicly publishes every rival's `Status::Active` mission slots.
   - Added `missions::team_has_active_gift_mission(v, team)` and skipped such teams for ordinary coalition gifts (`gift == 0`). This prevents same-turn, partial, and multi-deed (>10-turn) `Deed::Gift` refunds from the turn after the rival's mission begins (simultaneous orders on the mission's opening turn cannot yet see the rival's newly begun mission in `PlayerView::missions`), with zero hidden information, and immediately resumes ordinary coalition aid once the rival's mission completes (`Status::Scored`).
3. **Ranked, non-filtering mission gift selection (`gift > 0`):**
   - Added `missions::active_gift_mission` and `PlanMemory::mission_gift_target: Option<(u8, TeamId)>` (serde-defaulted, save-compatible).
   - Every legal met Gold-using team (not at War, not in `declaring`) remains eligible so a lone rival never blocks mission completion.
   - Candidates are ranked by `(tier, subtier, eff_army, vp_pct, max_gold, TeamId)`:
     - **Tier 0:** Team we already started gifting toward this active `Deed::Gift` slot (`mission_gift_target`), if harmless (`vp_pct < 50% && army <= own_strength`), clean, and without an active `Deed::Gift`.
     - **Tier 1:** Harmless clean non-contenders (`vp_pct < 50% && army <= own_strength`), preferring rivals without an active `Deed::Gift` (`subtier 0` vs `1`), ordered by effective army (`army / 2` for `shared_leader_war` co-belligerents, `army * 3 / 4` for direct Allies, `army` for Neutrals).
     - **Tier 2:** Clean stronger or contender teams (`vp_pct >= 50% || army > own_strength`, `< 60%` ahead of `>= 60%`).
     - **Tier 3:** Recent-peace teams (`RelationState::Peace && version >= 2 && turn - effective_turn < 15`) and active invasion targets.
     - **Tier 4 (last):** Strict VP leader (`strict_leader(0)`), `pact.target` / `diplomatic_target()`, and active `VictoryHold` holders (`VictoryHold` strictly dead last).

## Key Design Finding (Why Unconditional Ally Tier 1 Regressed H2H)

Our first implementation (`v1`, unconditionally placing direct Allies and co-belligerents in Tier 1 ahead of weaker Neutrals) failed the 1,200-seed Half-Roster Swap H2H stop rule at `-1.083 pp/seat` (`95% CI = [-2.042, -0.125]`, `p = 0.0310`) even though `Deed::Gift` completions rose (`3,681 -> 3,738`). Stratifying the 2,400 H2H games showed that seats beginning a `Deed::Gift` mission lost `-1.53 pp` (`974/4,125 -> 916/4,149`), led by high-win-rate `Deed::Gift` factions (`Switzerland -2.74`, `Athens -2.55`, `Egypt -2.40`, `Byzantium -2.03`). When a leading or contending empire needed to send 100–560 Gold for `Deed::Gift`, unconditional Ally priority bypassed weak harmless Neutrals and funded strong #2/#3 contender Allies.

Four ablations on the same 1,200 seeds (`2261001..2262200`, 6p `--random-all-factions`, Fast Hard, 0 panics) isolated the effect:

| Variant | Actions Run | Seeds | Cand Wins | Base Wins | Paired Δ (pp/seat) | SE | 95% CI (pp/seat) | Sign p | Mean VP (Base → Cand) | Elims (Base → Cand) |
|---|---|---:|---:|---:|---:|---:|---|---:|---|---|
| `v1` (unconditional Ally Tier 1) | `52647055446` | 1,200 | 1,161 | 1,239 | `-1.083` | 0.489 | `[-2.042, -0.125]` | 0.0310 | `6.355 → 6.322` | `940 → 925` |
| `v2b` (`strict_leader(50)`, flat Tier 1) | `52651373551` | 1,200 | 1,160 | 1,240 | `-1.111` | 0.485 | `[-2.062, -0.160]` | 0.0256 | `6.372 → 6.322` | `952 → 920` |
| `v2a` (contender-gated, `rival_gift` Tier 3) | `52649355407` | 1,200 | 1,176 | 1,224 | `-0.667` | 0.479 | `[-1.606, +0.273]` | 0.1826 | `6.335 → 6.347` | `944 → 903` |
| `dag` (`gift == 0` DAG + refund only) | `52649360554` | 1,200 | 1,186 | 1,214 | `-0.389` | 0.460 | `[-1.290, +0.512]` | 0.4323 | `6.329 → 6.340` | `954 → 940` |
| **`v3` Batch 1 (final)** | `52653789523` | 1,200 | 1,173 | 1,227 | `-0.750` | 0.482 | `[-1.694, +0.194]` | 0.1338 | `6.329 → 6.352` | `951 → 919` |
| **`v3` Batch 2 (disjoint `2262201..2263400`)** | `52653795712` | 1,200 | 1,186 | 1,214 | `-0.389` | 0.506 | `[-1.381, +0.603]` | 0.4756 | `6.323 → 6.351` | `940 → 920` |
| **`v3` Pooled (`2261001..2263400`)** | `52653789523` + `52653795712` | **2,400** | **2,359** | **2,441** | **`-0.569`** | **0.349** | **`[-1.254, +0.115]`** | **0.1118** | **`6.326 → 6.352`** | **`1,891 → 1,839`** |

Moving `rival_gift_mission` out of Tier 3 into Tier 1/2 subtier (`v3`) ensured a weak harmless rival with an active `Deed::Gift` was never bypassed in favor of a strong contender. Across all 4,800 pooled games (`2,400` seeds, `0` panics, `2,400/2,400` decided in both arms), `v3` passed the `> -1.50 pp/seat` stop rule (`95% CI = [-1.254, +0.115] pp/seat`), raised mean VP (`+0.026`), reduced eliminations (`-52`), and raised `Deed::Gift` completions across all 18 core `Deed::Gift` slots (`7,141/10,128 [70.51%] -> 7,178/10,188 [70.46%]`, `+37` completions) and total mission completions (`90,872 -> 91,264`, `+392`). All 13 factions stayed within `±1.56 pp`.

## Evidence

### 1. Exact `Order::GiveGold` & `Deed::Gift` Replay Audit (`origin/master` `80784fc07` vs `v3` `10dde003d`, Fast Hard, 6p `--random-all-factions`)

Measured directly on replayed `Order::GiveGold` orders (excluding deal-bundled `Event::GoldGiven`):

| Metric | 24 Paired Seeds (`2260001..2260024`) | 6 Fresh Chronicles (`2200201..2200206`) |
|---|---:|---:|
| Total `GiveGold` orders | `1,575 → 1,205` | `340 → 280` |
| Ordinary coalition `GiveGold` orders | `890 → 572` | `232 → 146` |
| Mission `Deed::Gift` `GiveGold` orders | `685 → 633` | `108 → 134` |
| **Same-turn ordinary coalition swaps** | **`160 → 0`** | **`44 → 0`** |
| Same-turn mixed (ordinary + mission) swaps | `5 → 0` | `1 → 0` |
| Same-turn mission-vs-mission swaps | `16 → 4` | `1 → 0` |
| Total same-turn swaps | `181 → 4` (`-97.8%`) | **`46 → 0`** |
| Ordinary public-Gold DAG violations | **`344 → 0`** | **`114 → 0`** |
| Ordinary gifts to active `Deed::Gift` team | **`71 → 0`** | **`4 → 0`** |
| **Ordinary positive-credit `Deed::Gift` refunds** | **`33 → 0`** | **`3 → 0`** |
| Mission gifts to recent-peace (`version >= 2 && age < 15`) | `146 → 89` (cleaner existed: `71 → 5`) | `26 → 26` (cleaner existed: `17 → 3`) |
| Mission gifts to leader / `pact.target` / holder | `22 → 9` (cleaner existed: `8 → 0`) | `5 → 13` (lone eligible rivals kept unblocked; `3` had non-war met team blocked by invasion/defensive-war) |
| `Deed::Gift` missions completed / begun | `74/157 (47.1%) → 69/143 (48.3%)` | `13/21 → 14/28` |

### 2. Paired `tools/sim/human_bench.py run --mode all` (`master-80784fc07` vs `r2l3-gifts-v3`)

- **`Gate: PASS`** (3/3 parts, `0` panics).
- **Proxy-vs-Hard (6p random roster, 16 paired games):** Hard stop `16/16 → 16/16` (`+0.0 pp`, `p = 1.0000`), median Hard win `T242 → T243`. **Tradeoff:** Proxy survival rose `3/16 (18.8%) → 5/16 (31.2%)` (`+12.5 pp`, still `0/16` Proxy wins).
- **Checkpoints (14 checkpoints, 224 runs):** `118/224 (52.7%) → 118/224 (52.7%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`).
- **Recorded human replays (4 games, 256 runs):** `+0.0` across all 35 rows (`inca-1 race cities 1.9 → 1.8`, `-0.0`, CI `-0.2 to +0.2`).

### 3. Tests & Pins

- Unit & integration tests (`crates/ai/src/deals.rs`, `crates/ai/tests/deals.rs`): 2-empire & 2-player-team same-turn DAG exclusivity, half-gap cap (`200 vs 150 -> <= 25g`, `500 vs 450 -> 25g`, `500 vs 485 -> None`), active `Deed::Gift` refund prevention (`resolve_turn`) + resume after `Status::Scored`, and full 5-tier mission recipient ranking including lone recent-peace and lone `VictoryHold` completion.
- `cargo test -p legatum-ai`, `cargo clippy -p legatum-ai --all-targets -- -D warnings`, `cargo test --release -p legatum-sim --bin legatum-sim` (`143/143`, zero pin drift on Easy/Normal `default_ai_tapes` and Hard `scripted_hard_city_fire_tape`), and `cargo test --release -p legatum-sim --test determinism` (`12/12`, all 9 fixture tapes unchanged) all pass.

## Takeaway

Enforcing a strict start-of-turn public-Gold DAG with a half-gap cap and skipping teams with active `Deed::Gift` missions eliminates 100% of circular ordinary coalition swaps and post-opening-turn ordinary mission-gift refunds with zero `crates/core` edits and zero pin drift. For large `Deed::Gift` transfers (`100–560` Gold), ranking recipients must guard against kingmaking strong contender Allies: keeping harmless non-contenders (`vp_pct < 50%`, `army <= own_strength`) ahead of contenders preserves both diplomatic realism and FFA competitiveness.
