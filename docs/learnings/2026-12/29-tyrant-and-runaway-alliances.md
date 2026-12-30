# AI Diplomacy: Anti-Tyrant and Anti-Runaway Alliances

Date: 2026-12-29 (revised 2026-12-30 after independent review at `432dec3bf` and merge of `origin/master` `a0f4ba91e2`, Rules 198 + `#4186`)  
Issues: [#3937](https://github.com/samcorcos/legatum/issues/3937), [#4081](https://github.com/samcorcos/legatum/issues/4081)

## Problem Measured Before the Change

On `origin/master` (`f129ad14f` initially, re-measured on `24c81de54` and then on `a0f4ba91e2` with Rules 198 and `#4186` coalition Gold gifts), Hard AI diplomacy had two distinct failure modes:

1. **Anti-tyrant alliance cliffs and coin flips (`treaty_score_with_veto`):**
   - **Bloc-size cliff (`Alliance size`):** `-60` per member beyond 2 was the largest negative term in 51%–70% of negative-score evaluations because `runaway_bloc_waives_size` relied on a `wary_draw(4)` coin flip and the minimum wariness across every member.
   - **Wartime ally bonus almost always zero (`runaway_alliance_value == 0` in 92%–100% of negative evals):** required the partner to already be at War with a strict `runaway()` draw (missing conquerors who were not strict VP leaders) plus a `wary_draw(3)` coin flip and `reachable_war_force`.
   - **Defensive bloc bonus dropped to zero once war started (`runaway_bloc_value == 0` in 49%–74% of negative evals):** under `defensive_bloc = 2`, the relaxed smooth path required both sides to remain at Peace with the threat; entering War fell back to the legacy `reachable_war_force` + `wary_draw` gate.
   - **War-join penalties and stale vetoes:** `join_war_value` applied `-80` `hopeless` while `runaway_join_bonus` missed tyrants without a strict VP lead or `reachable_war_target`, Limited Wars `conquests` did not feed alliance or threat tracking, and stale `conquest_city` / `containment_target` vetoes plus side wars blocked rivals from uniting.
2. **Alliance break-and-resign churn (`voluntary_break`):**
   - Tracing `BreakTreaty(Security)` across 20 Limited Wars games (`130` breaks) showed that `100%` of repeat alliance signings followed a `voluntary_break` (zero from eliminations or treaty expiry).
   - `55.4%` (`72/130`) of breaks were triggered by `containment_target() == Some(with)` — `ThreatTracker` scored a passing or neighbouring ally as the local `top_threat`, breaking an active alliance even while both sides were fighting a shared enemy — and an initial `tyrant_alliance_lapsed` exit rule caused another `20.0%` (`26/130`) of breaks.

## Mechanism (AI-Only; Zero `crates/core` Edits; Zero Net New Genes; Hard-Only)

All changes live in `crates/ai/src/{runaway,diplomacy,threat,plan,params}.rs` and read only public `PlayerView` data. Easy and Normal treaty decisions are kept 100% unchanged (all new scoring, veto relaxations, side-war settlement pulls, and shared-war holds are gated to Hard).

1. **Smooth public threat score (`runaway.rs::tyrant_threat_score`, `tyrant_threat_raw`, `shared_tyrant_threat`):**
   - Scores each living non-allied empire from 0 to 100 using public deeds (recent captures including Limited Wars `diplomacy.limited.conquests` deduplicated per `TeamId`, eliminations, distinct `war_id` wars declared) and leads (equal-scale 100-point VP lead/urgency or Victory Hold, army lead, economy lead, city lead), scaled by reach (with a 45% regional floor for holds, 3+ VP leads, 3+ conquests, or eliminations).
   - `partner_help_scale(other, threat)` and `partner_reach_percent(other, threat)` gate partner usefulness: partners with zero army, token armies below 5% of the threat's army, or known-distant geography (`> 16` hexes with visible cities/units) receive exact `0` tyrant alliance bonus, `0` bloc-size discount, and `0` veto bypass even when at War; unrevealed wartime belligerents with public army `> 0` keep full war-front reach.
   - `shared_tyrant_threat(other)` takes the minimum of both partners' scores against the worst third-party threat and returns `None` if `other` is genuinely near victory (`partner_is_near_victory`), either side is allied to the threat, or either side cannot act.
2. **Smooth deterministic anti-tyrant alliance scoring (`runaway.rs`, `diplomacy.rs`):**
   - `runaway_bloc_value` (`defensive_bloc >= 2`): deterministic ramp `(excess^2 / 14).min(100)` for `excess = shared_t - 15` across both Peace and War, scaled by `partner_help_scale`, removing the war-entry cliff and coin flip.
   - `runaway_alliance_value`: deterministic wartime bonus scaled by `partner_help_scale` when the partner already fights a public tyrant or runaway.
   - `coalition_size_discount` (replacing retired `runaway_bloc_waives_size`, deleted): smoothly discounts `bloc_size_cost` for 3-member (`shared_t` 25..50) and 4+-member (`shared_t` 35..60) anti-tyrant blocs, scaled by `partner_help_scale`, returning `0` if the threat or an ally of the threat is in the merged bloc.
   - `runaway_join_bonus`: smoothly raises war-join value against tyrants within reach (`helper_reach_percent > 0` at threat `>= 45`).
   - Relaxes `conquest_city` (`shared_tyrant_threat >= 40`), stale local `containment_target` (`>= 45` when a strictly larger non-pact third-party tyrant exists by `tyrant_threat_raw`), and the 20-turn treasury runway (`>= 50` while either side fights the tyrant; bankruptcy and negative treasury still refuse paid alliances) — only when `partner_help_scale > 0`.
   - Places `"Ally against a runaway leader"` beside `"Coalition against a runaway leader"` ahead of `"Shared vision"` in `AllianceExplanation` (mapped in `app/src/diplomaticReplies.ts::SCORE_LINES`) so players see public reasons why rivals allied without exposing hidden wariness.
3. **Side-war settlement, Limited Wars recognition, and churn reduction (`diplomacy.rs`, `threat.rs`, `plan.rs`):**
   - Feeds deduplicated Limited Wars team `conquests` into `ThreatTracker` and `pact.conquest` into `containment_target()`.
   - Focuses `plan.rs::contain_candidates` on the single top tyrant (`>= 50`) rather than scattering side wars across secondary threats.
   - Extends `rival_leader_pull_where`, `enemy_of_enemy`, and `wants_peace_why` on Hard so empires settle side wars to face a tyrant while never settling with a rising Limited Wars conqueror (`>= 2` conquests).
   - Preserves `#4106` allied second-front pinning and extends `busy_leader_front` / `second_front_why` to recognize strong public tyrants.
   - **Churn fix:** deleted `tyrant_alliance_lapsed` (`-81` net lines) and stopped Hard from breaking an active Alliance solely because `containment_target() == Some(with)` when both sides are fighting a shared enemy or `with` is neither near victory nor a true public tyrant (keeping breaks for genuine near-winners, bankrupt upkeep, and non-coalition war targets; preserving `#4108`'s concrete-reach rollover and 5-turn exit hysteresis).

## Verification

### 1. Unit, Integration, Pin & Static Gates

- `cargo fmt --all --check` + `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (`0` warnings)
- `cargo test -p legatum-ai`: **PASS** (includes failing-first regression tests for every review blocker: `unarmed_and_distant_partners_at_war_get_zero_tyrant_bonuses_while_reachable_armed_partner_scores`, `multi_seat_team_conquests_are_not_double_counted_and_vp_progress_uses_equal_scale`, `single_war_with_defending_allies_counts_as_one_declared_war_in_tyrant_threat`, `stale_local_containment_target_overridden_by_bigger_tyrant_without_80pct_leader`, `easy_and_normal_break_lapsed_coalition_unchanged_while_hard_holds_shared_war`, `hard_holds_shared_war_alliance_even_when_ally_is_local_containment_target`, `tyrant_alliance_loosens_when_threat_passes_without_flicker`, `side_war_settle_pull_respects_tyrants_and_limited_wars_conquerors`, and `an_alliance_with_the_runaways_enemy_is_worth_its_army`).
- `tools/sim/repin.sh` (`crates/sim/tests/pins.json`): Easy and Normal `default_ai_tapes` (`[12698116616913241027, 10280665060202924392, 13680996680665697565]`) and `determinism` (`12/12`) are **100% unchanged**. Only Hard's `scripted_hard_city_fire_tape` changed (`10369098638468277798 -> 8824877011290405541`), because this PR deliberately changes Hard diplomacy.
- `python3 tools/gates/check.py gemini/tyrant-alliances --base origin/master --checks-only --skip art`: **PASS**

### 2. Pre-Registered Held-Out Cooperation & Churn Audits (`a0f4ba91e2` vs `8692e48894`)

All runs: 6-player random all-civilizations, Hard difficulty, Deals + Industry + Missions, Rules 198 + `#4186`. Primary outcomes pre-registered before running:
- **PRIMARY A1:** share of runaway/tyrant episodes where `>= 2` former non-allies of the leader both deal combat damage to the leader within 20 turns.
- **PRIMARY A2:** share of episodes where a newly allied pair (allied within 20t) both deal combat damage to the leader within 20 turns.
- **PRIMARY B:** share of active side wars between potential partners that end within 10 turns (and 20 turns).

#### Limited Wars ON — 240 Fresh Held-Out Paired Games (`4156001..=4156240`, Actions `52689470717` vs `52690464175`)

| Metric | Base (`a0f4ba91e2`) | Cand (`8692e48894`) | Delta (95% bootstrap CI) |
|---|---:|---:|---:|
| Turns / game | 266.72 | 266.51 | -0.21 [-4.75, +4.60] |
| Eliminations / game | 0.44 | **0.38** | **-0.07 [-0.13, -0.00]** |
| Alliances signed / game | 6.90 | 7.08 | +0.17 [-0.19, +0.56] |
| Unique alliance pairs / game | 5.24 | **5.58** | **+0.34 [+0.10, +0.58]** |
| Repeat alliance signings / game (`voluntary_break` prior) | 1.67 (400) | 1.50 (361) | -0.16 [-0.40, +0.08] |
| Pairs `>= 3` signings / game | 0.28 | 0.22 | -0.05 [-0.14, +0.03] |
| Flickers `<= 5t` / `<= 15t` per game | 0.00 / 0.36 | 0.00 / 0.49 | -0.00 / **+0.13 [+0.02, +0.25]** |
| Alliance duration (median / mean turns) | 23.0 / 38.5 | **40.0 / 55.1** | **+17.0t / +16.6t** |
| **All ep (`444` vs `435`) — PRIMARY A1 (`>=2` non-allies both dmg 20t)** | 339/444 (76.4%) | 339/435 (77.9%) | +1.6 pp [-4.0, +7.2] |
| **All ep — PRIMARY A2 (newly allied pair both dmg 20t)** | 77/444 (17.3%) | 55/435 (12.6%) | **-4.7 pp [-9.5, -0.0]** |
| All ep — Newly allied pair formed any 20t | 169/444 (38.1%) | 112/435 (25.7%) | **-12.3 pp [-18.6, -6.0]** |
| **All ep — PRIMARY B: Side wars stopped (10t / 20t)** | 81.7% / 94.0% | 80.9% / 93.7% | -0.7 pp [-6.7, +5.2] / -0.2 pp |
| All ep — Same-pair War->Peace->Ally (20t) / BothDmg | 3.5% / 1.8% | 1.6% / 0.5% | -1.9 pp / -1.3 pp |
| All ep — Dmg/ep 20t / Cities lost/ep 20t / Leader won | 1871.9 / 0.45 / 62.8% | 2018.0 / 0.46 / 62.1% | +146.1 / +0.01 / -0.8 pp |
| LW Runaway (`383` vs `382`) — A1 / A2 / Side wars 10t | 77.5% / 18.3% / 82.9% | 78.8% / 11.3% / 84.1% | +1.3 / **-7.0** / +1.2 pp |
| LW Tyrant 3-conq (`61` vs `53`) — A1 / A2 / Side wars 10t / Won | 68.9% / 11.5% / 74.1% / 65.6% | 71.7% / 22.6% / 57.7% / 56.6% | +2.8 / +11.2 / -16.4 / -9.0 pp |
| **`#4081` item 4 (`>=2` reachable peaceful non-ally neighbours, `<=5t`)** | **32/54 (59.3%)** [46.0%, 71.3%] | **27/53 (50.9%)** [37.9%, 63.9%] | **-8.3 pp (no improvement)** |

#### Standard Rules (`limited_wars = false`) — 120 Fresh Held-Out Paired Games (`4157001..=4157120`, Actions `52689478265` vs `52690467661`)

| Metric | Base (`a0f4ba91e2`) | Cand (`8692e48894`) | Delta (95% bootstrap CI) |
|---|---:|---:|---:|
| Turns / game | 269.85 | 270.02 | +0.17 [-6.72, +6.98] |
| Eliminations / game | 0.79 | 0.76 | -0.03 [-0.20, +0.13] |
| Alliances signed / game | 6.78 | 6.33 | -0.44 [-0.92, +0.03] |
| Unique alliance pairs / game | 5.17 | 5.08 | -0.09 [-0.42, +0.24] |
| **Repeat alliance signings / game (`voluntary_break` prior)** | 1.60 (192) | **1.25 (150)** | **-0.35 [-0.66, -0.03]** |
| Pairs `>= 3` signings / game | 0.28 | 0.18 | -0.09 [-0.22, +0.03] |
| Flickers `<= 5t` / `<= 15t` per game | 0.00 / 0.43 | 0.00 / 0.49 | +0.00 / +0.06 [-0.13, +0.23] |
| Alliance duration (median / mean turns) | 23.0 / 38.4 | **44.0 / 59.8** | **+21.0t / +21.4t** |
| **All ep (`400` vs `387`) — PRIMARY A1 (`>=2` non-allies both dmg 20t)** | 266/399 (66.7%) | **284/386 (73.6%)** | **+6.9 pp [+0.8, +13.1]** |
| **All ep — PRIMARY A2 (newly allied pair both dmg 20t)** | 78/399 (19.5%) | 52/386 (13.5%) | -6.1 pp [-12.0, +0.0] |
| All ep — Newly allied pair formed any 20t | 174/399 (43.6%) | 118/386 (30.6%) | **-13.0 pp [-20.2, -5.8]** |
| **All ep — PRIMARY B: Side wars stopped (10t / 20t)** | 60.7% / 73.8% | **70.0% / 82.6%** | **+9.3 pp [+1.9, +17.1] / +8.9 pp [+1.1, +16.8]** |
| All ep — Dmg/ep 20t / Cities lost/ep 20t / Leader won | 1757.8 / 0.57 / 48.8% | 1860.3 / 0.57 / 49.9% | +102.5 / -0.00 / +1.1 pp |
| Std Runaway (`220` vs `216`) — A1 / Side wars 10t | 78.1% / 71.1% | **85.2%** / 73.1% | **+7.1 pp [+0.4, +13.9]** / +2.0 pp |
| Std Tyrant (`180` vs `171`) — A1 / Side wars 10t / Side wars 20t | 52.8% / 45.4% / 60.9% | 58.8% / **64.7% / 80.9%** | +6.0 / **+19.3 [+7.0, +31.3] / +20.0 [+7.7, +32.2]** |

#### Plain Interpretation of the Limited Wars vs. Standard Split

- **Standard rules:** the changes deliver statistically significant cooperation gains (`PRIMARY A1 +6.9 pp`, `PRIMARY B 10t +9.3 pp`, `Tyrant side wars stopped +19.3 pp` at 10t / `+20.0 pp` at 20t) while significantly cutting repeat alliance signings (`-0.35/g`) and extending median alliance life from `23t` to `44t`.
- **Limited Wars (the upcoming default in `#4166`):** `origin/master` already starts near ceiling on `PRIMARY A1` (`76.4%`) and `PRIMARY B` (`81.7%` at 10t, `94.0%` at 20t) because Limited Wars settlements (`settlement.rs`) and core `pact::launch` already resolve most side wars and pull neighbours into war. Over `origin/master`, this PR cuts eliminations (`0.44 -> 0.38/g`), cuts repeat signings (`1.67 -> 1.50/g`), raises unique alliance pairs (`5.24 -> 5.58/g`) and median alliance duration (`23t -> 40t`), and lifts LW Tyrant `PRIMARY A2` (`11.5% -> 22.6%`) and damage (`1872 -> 2018`), **but overall LW `PRIMARY A1` (`+1.6 pp`) and `PRIMARY B` (`-0.7 pp`) are flat, overall `PRIMARY A2` (`-4.7 pp`) and Runaway newly-allied formation (`-14.6 pp`) fall because existing alliances stay intact instead of churning, `Flickers <= 15t` increases (`0.36 -> 0.49/g`), and `#4081` item 4 (`59.3% -> 50.9%`) is not improved over `origin/master` (which already clears 50%).**

### 3. Hosted Paired 6-Player Random All-Civilizations Benchmark (`ai-bench.yml`)

- **Run:** [`52690471309`](https://github.com/samcorcos/legatum/actions/runs/52690471309) (`1,024` paired games, `16` shards × `64` games, seeds `941001..=942024`, `players=6`, `random_all_factions=true`, `difficulty=hard`, Deals + Industry + Missions, `0/0` panics).
- **Commits:** baseline `a0f4ba91e28a8eb3d79b9116dd9adb87140dd199` vs candidate `8692e488941a39c2809989f105337699e67c7939`.
- **Whole-table metrics:**
  - **Game length:** mean `266.4 -> 270.7` (`+4.3t`), median `264.0 -> 270.0` (`+6.0t`), p90 `311 -> 312`.
  - **Eliminations:** `789 (0.771/g, 12.84%/seat) -> 672 (0.656/g, 10.94%/seat)` (**-117, -14.8%**).
  - **City captures:** `17,694 (17.28/g) -> 16,685 (16.29/g)` (`-5.7%`).
  - **Alliances:** signed `6,755 (6.60/g) -> 6,814 (6.65/g)` (`+0.9%`, no bloat), unique pairs `5,240 (5.12/g) -> 5,399 (5.27/g)` (`+159`), **repeat signings `1,515 (1.48/g) -> 1,415 (1.38/g)` (`-100`, `-6.6%`)**, `pairs >= 3: 227 -> 195 (-32)`, betrayals `1 -> 0`.
  - **Peace / war telemetry:** peace agreements `29,845 (29.15/g) -> 33,426 (32.64/g)` (`+12.0%`), war starts `26,062 -> 25,781`, `coalition_fought_turns` `82.3% -> 81.1%`, `leader_fought_turns` `82.3% -> 81.0%`, `leader_city_loss_turns` `1,107 (1.08/g) -> 1,138 (1.11/g)`.
  - **Endings:** `1,011 VP / 13 Capitals -> 1,016 VP / 8 Capitals` (`0` draws).
  - **Win rate by seat (0..5):** baseline `16.50% / 14.84% / 17.68% / 15.72% / 17.58% / 17.68%` (range `2.83 pp`) -> candidate `14.84% / 14.26% / 16.89% / 17.68% / 18.07% / 18.26%` (range `4.00 pp`).
  - **Faction spread:** `23.2 pp` (`Germany 27.3%` .. `Sparta 4.1%`, top-3 avg `25.5%`) -> `25.6 pp` (`Germany 30.5%` .. `Sparta 4.9%`, top-3 avg `25.9%`; gainers: `Inca +4.3 pp`, `Germany +3.2 pp`, `Aztecs +2.0 pp`, `Athens +1.6 pp`, `Sparta +0.8 pp`; decliners: `India -2.2 pp`, `Byzantium -2.0 pp`, `Rome -1.8 pp`, `Mongols -1.7 pp`, `Celts -1.5 pp`, `Switzerland -1.4 pp`, `Egypt -0.8 pp`, `Russia -0.8 pp`).

### 4. Public Human Gate (`tools/sim/human_bench.py run --mode all`)

Paired exact merge base `a0f4ba91e2` vs candidate `8692e48894` (`3/3` parts: `proxy`, `checkpoints`, `replay`; `Split: all`; `Smoke: no`): **`Gate: PASS`**

- **Proxy (`16/16`, 6p random full roster, seeds `1..16`):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, `p = 1.0000`), Proxy win rate `0/16 -> 0/16`, Proxy survival `5/16 (31.2%) -> 4/16 (25.0%) (-6.2 pp)`, median Hard win `T243 -> T256` (avg `247.0 -> 263.7`), VP holds broken `4/21 (19.0%) -> 1/19 (5.3%)`, `0/0` panics / `0/0` stalls.
- **Checkpoints (`14/14`, `224` runs):** pooled `118/224 (52.7%) -> 118/224 (52.7%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `held_out 32/48 -> 32/48`, `defense 89.6% -> 89.6%`, `war-sparta-next-door-t101 +68.8`, `war-india-sparta-t142 -116.9`).
- **Replay (`4` games, `256` pooled runs):** `0` regressions (`pooled all hybrid conquest 0.0 -> 0.0`, `hybrid counter 38.3 -> 37.5 [-0.8]`, `race cities 4.0 -> 4.0 [+0.0]`, `storm conquest 62.1 -> 62.5 [+0.4]`, `storm counter 31.6 -> 34.0 [+2.3]`; `inca-1 storm counter 23.4 -> 31.2 [+7.8]`; `rome-2 race cities 3.6 -> 3.1 [-0.5]`; `held_out rome-3`: `hybrid conquest 0.0 -> 0.0`, `hybrid counter 4.7 -> 4.7`, `storm conquest 96.9 -> 96.9`, `storm counter 18.8 -> 18.8`, `race cities 5.1 -> 5.2 [+0.1]`).

## Limits and What Was Not Changed

- **Core rules untouched:** `already_allied_or_side`, active-war-with-third-party blocks, and `not_met` are core diplomacy rules, not AI scoring bugs.
- **Intentional guardrails kept:** `partner_is_near_victory`, `partner_help_scale == 0` (unarmed / `<5%` token / known-distant partners), threat-allied partners, and bankruptcy still refuse anti-tyrant alliances.
- **Limited Wars ceiling:** in Limited Wars, `origin/master` already resolves most side wars and draws neighbours into war via `settlement.rs` and `pact::launch`, leaving little additional headroom for alliance scoring alone without touching core peace truces or `settlement.rs`.
- **No principle or core rule change required:** everything fits within the existing Principles of Diplomacy (1, 2, and 6) and public `PlayerView` rules.
