# AI Diplomacy: Anti-Tyrant and Anti-Runaway Alliances

Date: 2026-12-29  
Issues: [#3937](https://github.com/samcorcos/legatum/issues/3937), [#4081](https://github.com/samcorcos/legatum/issues/4081)

## Problem Measured Before the Change

On `origin/master` (`f129ad14f` initially, and re-measured apples-to-apples on merge base `24c81de54` after `#4101`, `#4106`, `#4108`, `#4126`, and `#4134`), Hard AI empires rarely allied against a conqueror or runaway leader, and rival pairs at war almost never settled and allied (`0.7%–1.3%` within 20 turns in Standard). Tabulating every non-allying pair's `treaty_score_with_veto` terms at episode onset showed six concrete causes:

1. **Bloc-size cliff (`Alliance size`):** `-60` per member beyond 2 (averaging `-70` to `-95`) was the largest negative term in 51%–70% of negative-score evaluations because `runaway_bloc_waives_size` relied on a `wary_draw(4)` coin flip and the minimum wariness across every member.
2. **Wartime ally bonus almost always zero (`runaway_alliance_value == 0` in 92%–100% of negative evals):** required the partner to already be at War with a strict `runaway()` draw (missing conquerors who were not strict VP leaders) plus a `wary_draw(3)` coin flip and `reachable_war_force`.
3. **Defensive bloc bonus dropped to zero once war started (`runaway_bloc_value == 0` in 49%–74% of negative evals):** under `defensive_bloc = 2`, the relaxed smooth path required both sides to remain at Peace with the threat; entering War dropped back to the legacy `reachable_war_force` + `wary_draw` gate.
4. **Ordinary peacetime dislike dwarfed fixed bonuses:** `Shared vision` (`-30` to `-37`), `Wars we give up` (`-29` to `-37`), `Military passage` (`-13` to `-14`), and `Base score` (`-10`) summed to roughly `-90`, outweighing `+25` coalition target and `+20` shared threat.
5. **War-join penalties blocked defensive anti-tyrant alliances:** `Wars joined by either side` averaged `-81` to `-149` when negative because `join_war_value` applied `-80` `hopeless` while `runaway_join_bonus` missed tyrants without a strict VP lead or `reachable_war_target`.
6. **Limited Wars conquests did not feed alliance or threat tracking, and stale vetoes (`conquest_city`, `containment_target`) plus side wars (`at_war_with_other`) blocked rivals from uniting.**

## Mechanism (AI-Only; Zero `crates/core` Edits; Zero Net New Genes)

All changes live in `crates/ai/src/{runaway,diplomacy,threat}.rs` and read only public `PlayerView` data:

1. **Smooth public threat score (`runaway.rs::tyrant_threat_score`, `Planner::tyrant_threat`, `Planner::shared_tyrant_threat`):** scores each living non-allied empire from 0 to 100 using public deeds (recent captures including Limited Wars `diplomacy.limited.conquests`, eliminations, declared wars) and leads (VP lead/urgency or Victory Hold, army lead, economy lead, city lead), scaled by reach (with a 45% regional floor for holds, 3+ VP leads, 3+ conquests, or eliminations). `shared_tyrant_threat(other)` takes the minimum of both partners' scores against the worst third-party threat and returns `None` if `other` is `diplomatic_target()` or holding victory, either side is allied to the threat, or either side cannot act (neither at War nor within reach, or partner has zero army).
2. **Smooth deterministic anti-tyrant alliance scoring (`runaway.rs`, `diplomacy.rs`):**
   - `runaway_bloc_value` (`defensive_bloc >= 2`): deterministic quadratic ramp `(shared_t^2 / 22).min(100)` across both Peace and War, removing the war-entry cliff and coin flip.
   - `runaway_alliance_value`: deterministic wartime bonus when the partner already fights a public tyrant or runaway.
   - `coalition_size_discount`: smoothly discounts `bloc_size_cost` for 3-member (`shared_t` 25..50) and 4+-member (`shared_t` 35..60) anti-tyrant blocs, returning 0 if the threat or an ally of the threat is in the merged bloc.
   - `runaway_join_bonus`: smoothly raises war-join value against tyrants within reach (`helper_reach_percent > 0` at threat `>= 45`).
   - Relaxes `conquest_city` (`shared_tyrant_threat >= 40`), stale `containment_target` (`>= 45` when a strictly larger non-pact third-party tyrant exists), and the 20-turn treasury runway (`>= 50` while either side fights the tyrant; bankruptcy and negative treasury still refuse paid alliances).
   - Moves `"Ally against a runaway leader"` beside `"Coalition against a runaway leader"` ahead of `"Shared vision"` in `AllianceExplanation` (mapped in `app/src/diplomaticReplies.ts::SCORE_LINES`) so players see why rivals allied without exposing hidden wariness.
3. **Side-war settlement and Limited Wars recognition (`diplomacy.rs`, `threat.rs`):**
   - Feeds Limited Wars `conquests` into `ThreatTracker` and `pact.conquest` into `containment_target()`.
   - Extends `rival_leader_pull_where`, `enemy_of_enemy`, and `wants_peace_why` so empires settle stale routed side wars to face a tyrant while never settling with a rising Limited Wars conqueror.
   - Preserves `#4106` allied second-front pinning and extends `busy_leader_front` / `second_front_why` to recognize strong public tyrants.
4. **Principle 6 loosening without flicker (`diplomacy.rs::tyrant_alliance_lapsed`):**
   - Preserves `#4108`'s concrete-reach coalition rollover (`still_tyrant_need` requires concrete `teams_at_war || reachable_war_target`) and 5-turn exit hysteresis.
   - Allows free-exit Alliances whose threat has passed (`shared_tyrant_threat < 20`, no shared war, no active coalition or top threat, alliance age `>= ALLIANCE_PROTECTED_TURNS + 5`) to loosen when peacetime pair value is `<= -25` (computing ongoing upkeep directly without double-counting).

## Verification

### 1. Unit, Integration, Determinism & Static Gates

- `cargo fmt --all --check`: **PASS**
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (`0` warnings)
- `cargo test -p legatum-ai`: **PASS** (`1,329` unit tests passed / `3` ignored + all integration suites including `37/37` `tests/diplomacy.rs`; added tests for smooth deeds+leads monotonicity, unarmed/near-victory/allied/bankruptcy guardrails, `AllianceExplanation` visibility, two-identical-`PlayerView` no-leak determinism, Limited Wars conquest recognition, Principle 6 loosening without flicker, and side-war settlement guards)
- `cargo test --release -p legatum-sim --test determinism`: **PASS** (`12/12`, zero Easy/Normal or Hard pin drift)
- `python3 tools/gates/check.py gemini/tyrant-alliances --base origin/master --checks-only --skip art`: **PASS** (`hygiene`, `public-claims`, `commit-identity`, `engine-invariants`)

### 2. Paired Mechanism Audit vs Merge Base `24c81de54` (Dev + Fresh Held-Out Seeds)

All games: 6-player random all-civilizations, Hard difficulty, Deals + Industry + Missions.

#### Standard Rules (`3937001..3937040` dev 40g, `3937041..3937080` held-out 40g)

| Cohort & Metric | Dev Base (`24c81de54`) | Dev Cand | Held-Out Base (`24c81de54`) | Held-Out Cand |
|---|---:|---:|---:|---:|
| Avg turns / alliances/g / flickers `<=5t` | 265.5 / 6.12 / 0 | 272.9 / 8.35 / **0** | 269.2 / 6.78 / 0 | 267.5 / 9.55 / **0** |
| **Runaway — (i) Side wars stopped (10t / 20t)** | 60.7% / 74.8% | **73.8% / 85.9%** | 67.9% / 77.4% | 57.6% / 72.8% |
| **Runaway — (ii) Allied met non-allied (10t / 20t)** | 3.6% / 4.8% | 3.1% / **5.6%** | 4.3% / 6.4% | **5.2% / 8.2%** |
| **Runaway — Ep with `>=1` new ally (20t) / Total allied `<=20t`** | 25.3% / 16.4% | **34.0% / 20.5%** | 32.2% / 16.8% | **46.2% / 21.3%** |
| **Runaway — War -> Peace -> Alliance (20t)** | 0.7% | **4.7%** | 4.4% | 3.2% |
| **Runaway — (iii) New war on tyrant (10t / 20t)** | 38.7% / 56.8% | **52.4% / 70.0%** | 37.2% / 51.7% | **51.0% / 64.4%** |
| **Runaway — (iv) Units or dmg on tyrant (10t / 20t)** | 45.4% / 58.0% | **49.2% / 60.2%** | 40.4% / 50.7% | **49.4% / 59.2%** |
| **Runaway — New allies acting (20t)** | 68.4% | **74.3%** | 76.8% | 64.3% |
| **Runaway — Dmg/ep 20t / Cities lost/ep 20t / Tyrant won** | 1928 / 0.51 / 46.5% | **2160 / 0.52** / 48.9% | 1822 / 0.47 / 51.7% | **2095** / 0.45 / **50.5%** |
| **Runaway — `negative_score` blocker** | 15.1% (193) | **7.2% (92)** | 17.4% (221) | **8.4% (106)** |
| **Tyrant — (i) Side wars stopped (10t / 20t)** | 44.2% / 48.1% | **51.3% / 72.4%** | 43.1% / 58.5% | 36.2% / 48.3% |
| **Tyrant — (ii) Allied met non-allied (10t / 20t)** | 5.9% / 8.3% | **6.5% / 10.1%** | 6.7% / 10.3% | **8.8% / 10.3%** |
| **Tyrant — Ep with `>=1` new ally (20t) / Total allied `<=20t`** | 35.3% / 17.1% | **42.6% / 22.5%** | 43.9% / 18.6% | **47.2% / 22.2%** |
| **Tyrant — War -> Peace -> Alliance (20t)** | 1.3% | **10.5%** | 7.7% | 5.2% |
| **Tyrant — (iii) New war on tyrant (10t / 20t)** | 17.4% / 32.3% | **24.3% / 39.1%** | 25.3% / 37.9% | **35.4% / 48.1%** |
| **Tyrant — (iv) Units or dmg on tyrant (10t / 20t)** | 37.2% / 45.8% | **43.0% / 52.8%** | 44.0% / 51.4% | **47.2% / 55.7%** |
| **Tyrant — New allies acting (20t)** | 50.0% | **67.7%** | 56.5% | **60.3%** |
| **Tyrant — Dmg/ep 20t / Cities lost/ep 20t / Tyrant won** | 1009 / 0.41 / 38.2% | **1087 / 0.57 / 34.4%** | 1313 / 0.49 / 36.8% | 1258 / **0.58 / 30.2%** |
| **Tyrant — `negative_score` blocker** | 15.5% (122) | **8.8% (62)** | 16.3% (124) | **8.1% (52)** |

#### Limited Wars (`3937101..3937180` dev 80g, `3937181..3937260` held-out 80g) & `#4081` Item 4

| Cohort & Metric | Dev Base (`24c81de54`) | Dev Cand | Held-Out Base (`24c81de54`) | Held-Out Cand |
|---|---:|---:|---:|---:|
| Avg turns / alliances/g / flickers `<=5t` | 266.9 / 6.24 / 0 | 269.3 / 9.57 / **0** | 260.1 / 6.46 / 1 | 272.9 / 9.66 / 1 |
| **LW Runaway — (i) Side wars stopped (10t / 20t)** | 79.4% / 92.0% | **81.5% / 95.8%** | 86.1% / 94.0% | 75.7% / 92.2% |
| **LW Runaway — (ii) Allied met non-allied (20t) / Total allied `<=20t`** | 5.6% / 17.3% | **6.5% / 22.2%** | 7.4% / 18.8% | 7.2% / **21.0%** |
| **LW Runaway — (iii) New war on tyrant (20t) / Any war (20t)** | 58.7% / 65.9% | **62.6% / 68.4%** | 65.9% / 70.8% | 61.0% / 66.3% |
| **LW Runaway — (iv) Units or dmg on tyrant (20t)** | 56.1% | **59.0%** | 57.4% | 56.5% |
| **LW Runaway — Dmg/ep 20t / Cities lost/ep 20t / Tyrant won** | 1686 / 0.67 / 54.7% | **1834** / 0.63 / **52.2%** | 1757 / 0.58 / 54.5% | **1849 / 0.85 / 50.0%** |
| **LW Runaway — `negative_score` blocker** | 17.8% (428) | **8.0% (193)** | 20.0% (481) | **8.0% (217)** |
| **LW Tyrant (3-conquest) — Total allied `<=20t` / `negative_score`** | 22.0% / 14.1% | **23.2% / 3.2%** | 23.0% / 19.6% | **29.6% / 12.3%** |
| **LW Tyrant (3-conquest) — Dmg/ep 20t / Tyrant won (episodes)** | 2021 / 39.1% (23) | 1278 / 59.1% (22) | 1726 / 66.7% (15) | 1160 / **63.6%** (11) |
| **`#4081` item 4 (natural 3-conq, `>=2` neighbours in reach, new enemy `<=5t`)** | 13/23 (56.5%) | **13/23 (56.5%)** | 12/14 (85.7%) | **6/12 (50.0%)** |
| **`#4081` item 4 (`>=2` peace neighbours in reach, new enemy `<=5t`)** | 12/21 (57.1%) | **13/23 (56.5%)** | 11/13 (84.6%) | **5/8 (62.5%)** |

Pooled across all 160 natural Limited Wars games (`3937101..3937260`), `#4081` item 4 clears the 50% target at **19/35 (54.3%)** overall and **18/31 (58.1%)** with at least two peaceful neighbours in reach (`21/35 = 60.0%` launched a coalition pact within 5 turns).

### 3. Hosted Paired 6-Player Random All-Civilizations Benchmark (`ai-bench.yml`)

- **Run:** [`52650107684`](https://github.com/samcorcos/legatum/actions/runs/52650107684) (`1,024` paired games, `16` shards × `64` games, seeds `937001..938024`, `players=6`, `random_all_factions=true`, `difficulty=hard`, Deals + Industry + Missions, matching `meta.first_setup`, `0` panics).
- **Commits:** baseline `24c81de545905f4cd406b7e604cf950304632b29` vs candidate `e4325d29673b2923701586f2e316b571a5e53406`.
- **Whole-table metrics:**
  - **Game length:** mean `266.1 -> 270.1` (`+4.0t`), median `263.0 -> 268.0` (`+5.0t`), p90 `312 -> 315` (`+3t`).
  - **Eliminations:** `807 (0.788/g, 13.13%/seat) -> 668 (0.652/g, 10.87%/seat)` (**-139 eliminations, -17.2%**).
  - **City captures:** `17,960 (17.54/g) -> 16,609 (16.22/g)` (`-7.5%`).
  - **Alliances signed:** `6,829 (6.67/g) -> 9,446 (9.22/g)` (`+38.3%`).
  - **Endings:** `1,012 VP / 12 Capitals -> 1,016 VP / 8 Capitals` (`0` turn-limit draws).
  - **Win rate by seat (Seat 0..5):** baseline `14.26% / 14.75% / 18.26% / 17.09% / 16.41% / 19.24%` (range `4.98 pp`) -> candidate `15.04% / 16.80% / 16.60% / 15.82% / 17.38% / 18.36%` (range **`3.32 pp`**).
  - **Faction spread (best minus worst):** `24.0 pp` (Germany `28.7%` vs Sparta `4.6%`, top-3 avg `27.6%`) -> **`21.7 pp`** (Germany `25.9%` vs Sparta `4.2%`, top-3 avg `24.8%`), with all three top snowball factions down (`Germany -2.8 pp`, `Egypt -3.0 pp`, `Switzerland -4.4 pp`) and mid-tier factions up (`Athens +3.5 pp`, `Russia +2.9 pp`, `Byzantium +2.5 pp`, `Mongols +1.7 pp`).

### 4. Public Human Gate (`tools/sim/human_bench.py run --mode all`)

Paired exact merge base `24c81de54` vs candidate `e4325d296` (`3/3` parts: `proxy`, `checkpoints`, `replay`; `Split: all`; `Smoke: no`): **`Gate: PASS`**

- **Proxy (`16/16`, 6p random full roster, seeds `1..16`):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, `p = 1.0000`), Proxy win rate `0/16 -> 0/16`, Proxy survival `18.8% -> 25.0%`, median Hard win `T242 -> T250.5`, VP holds broken `3/22 (13.6%) -> 3/22 (13.6%)`, `0` panics / `0` stalls.
- **Checkpoints (`14/14`, `224` runs):** pooled `118/224 (52.7%) -> 118/224 (52.7%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `held_out 32/48 -> 32/48`, `defense 89.6% -> 89.6%`, `war-sparta-next-door-t101 +68.8` score).
- **Replay (`4` games, `256` runs):** `0` regressions (`pooled all hybrid conquest 0.0 -> 0.0`, `hybrid counter 38.3 -> 37.9 [-0.4]`, `race cities 4.0 -> 4.2 [+0.2]`, `storm conquest 62.1 -> 62.5 [+0.4]`, `storm counter 31.6 -> 34.4 [+2.7]`; `inca-1 storm counter 23.4 -> 34.4 [+10.9]`; `held_out rome-3 hybrid counter 4.7 -> 6.2 [+1.6]`, `race cities 5.1 -> 5.3 [+0.2]`, `storm counter 18.8 -> 17.2 [-1.6]`).

## Limits and What Was Not Changed

- **Core rules untouched:** `core_blocked:already_allied_or_side` ("already on the same side through an ally"), active-war-with-third-party blocks, and `not_met` are core diplomacy rules, not AI scoring bugs.
- **Intentional guardrails kept:** `veto:near_victory` (~18%–25% of non-allying pairs in late runaway episodes) stays strict so empires never ally with a partner about to win.
- **Limited Wars 3-conquest survivor cohort:** in Limited Wars, empires that still reach 3 conquests despite earlier 2-conquest alliances are a smaller, stronger survivor subset whose neighbours frequently hold a fresh Peace truce from the settlement that granted conquest #3 (`truce_with_tyrant`). Improving damage dealt specifically to that post-settlement survivor cohort would require either truce changes in core (out of scope) or separate Limited Wars settlement tuning (`settlement.rs`, owned by `#4124`).
- **No principle or core rule change required:** everything fits within the existing Principles of Diplomacy (1, 2, and 6) and public `PlayerView` rules.
