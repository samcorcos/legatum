# Hard AI: Imminent-Victory Side-War Penalty (D1) and Pre-Hold 1-VP-Short Peace Continuation Premium (D2)

**Date:** 2026-12-30  
**Scope:** Hard AI only (`crates/ai/src/plan.rs`, `crates/ai/src/diplomacy.rs`, `crates/ai/src/rome_opening.rs`, `crates/ai/src/rome_second_war.rs`, `crates/ai/src/plan_tests.rs`, `crates/ai/tests/diplomacy.rs`). Zero `crates/core` edits, zero `RULES_VERSION` bump, zero `app/` edits.  
**Tracking:** Refs #3937 (Round 3, Lane D1).  
**Base & Verification SHAs:**
- **Final branch base (`origin/master` at rebase):** `69751b2608` (post-`#4272` combat-to-win, post-`#4373`, post-`#4203` stockpiles, post-`#4281`, Rust 1.99.0).
- **Pre-`#4203` benchmark base -> candidate (`52841765428` H2H & v2 `human_bench --mode all`):** `16c874e0d04b6fd26103358e86f8f90284554073` -> `7d36cce65bbec9b0cc2b9776f68ef9359a837a50` (run prior to the `#4203` rebase and the two `has_active_war_front` privacy tightenings below).
- **Discovery ablation / 60-game `diplomacy_metrics` / v1 H2H base -> cand:** `6edc0e0f20834c3210cdc2c2edcb1b43d7a423cc` -> `f73d3e8cf26126370fdfb259e566c69319a30e64` (pre-review v1).

---

## Problem Statement

Late-game replays showed two linked failures when a rival was about to win:

1. **Discretionary side wars during an active rival Victory Hold or against active defenders of an imminent 1-VP-short leader (D1):** Hard empires still declared opportunistic side wars on third parties during an active rival `VictoryHold`, or attacked a rival actively fighting a 1-VP-short leader (`vp + 1 >= target`), diverting forces away from stopping the winner. At the same time, granting categorical immunity for any paper War or coalition-pact membership would open a paper-war-shield exploit where a player declares a fake War on a distant leader with zero fighting and becomes immune to attack.
2. **Free Peace with a pre-Hold 1-VP-short leader (D2):** Existing 8-turn launched-pact and active-Hold Peace guards left a gap right before a Victory Hold starts. When a public leader was 1 VP short of victory (`vp + 1 >= target`, no active Hold yet), an actively fighting empire with positive base Peace score could still accept or offer free Peace to that leader.

---

## Design and Implementation

### Part D1 — Bounded Side-War Opportunity-Cost Penalty (Hard only)

Implemented in `crates/ai/src/plan.rs` (`imminent_victory_side_war_penalty`, `defensive_war_necessity`, `observably_fighting_leader`, wired into `new_war_terms`), `crates/ai/src/diplomacy.rs` (`rival_hold_blocks_discretionary_side_war`, `active_plan_targets_rival_hold`, `rome_override_blocked_by_rival_hold`, `decisive_side_war_city`, `decisive_side_war_capture_against`, `rome_second_target_is_decisive`, wired into `plan_diplomacy`), `crates/ai/src/rome_opening.rs` (`choose_rome_opening`), and `crates/ai/src/rome_second_war.rs` (`choose_rome_second_war`):

- **No blanket paper-war immunity:** Never grants categorical immunity for paper War or coalition-pact status alone.
- **Active rival `VictoryHold` (`RIVAL_HOLD_SIDE_WAR_PENALTY = 500`):** In `new_war_terms` (shared by both campaigns and Settler snipes), applies a bounded `-500` penalty (`"rival hold side war"`) to discretionary new side wars against `target != holder` when a living rival holds an active `VictoryHold` and we are not already at war with `target`.
  - Preserves attacks against **every** living rival Hold holder (`rival_hold_of(v, team).is_some()`), existing wars (`teams_at_war`), credible defensive necessities (`defensive_war_necessity`: `>= 2` visible non-Scout military units of `target` inside our borders within 3 hexes of an own city, or massed non-Scout threat within 3 hexes exceeding `local_defense(c) + city_power(v, c) / 2`), and genuinely decisive captures (`decisive_side_war_city`: `city.is_capital`, `capital_capture_vp(city) > 0`, `capital_race_vp(city) > 0`, `capture_goal_swing(city).0 > 0`, or `conquest_victory_value(city) > 0` — being at 9/10 VP alone never exempts an ordinary non-VP town).
  - Covers late `plan_diplomacy` and Rome target-selection bypasses during an active rival Hold: Sparta follow-up shortcuts, fallback `DeclareWar`, `choose_rome_opening()`, `choose_rome_second_war()`, and Rome `rome_opening_city()` / `rome_second_declaration()` overrides. `active_plan_targets_rival_hold()` prevents Rome target selection from overwriting an active plan already aimed at a living Hold holder (including when `plan_routing` is enabled), and `has_holder_war` / `ready_order` checks ensure neither Rome override ever deletes an already-planned `DeclareWar` against a Hold holder (including when the Rome target is a walled capital).
- **Below Hold (`IMMINENT_LEADER_FIGHTER_SIDE_WAR_PENALTY = 200`):** When no living rival holds an active `VictoryHold`, if a living **met** rival is 1 VP short of victory (`s.vp + 1 >= s.target`) and `target` itself is not 1 VP short, applies a bounded `-200` penalty (`"side war on leader fighter"`) against attacking `target != leader` **only** when `observably_fighting_leader(target, leader)` holds using strictly `PlayerView`-visible, `#4157`-safe data (`met.contains(&actor) && met.contains(&leader) && teams_at_war(actor, leader)`):
  - `>= 2` visible non-Scout ground military units of `actor` pressing `leader` (inside `leader`'s territory, `<= 5` hexes of a known `leader` city, or `<= 4` hexes of a visible `leader` non-Scout military unit), **or**
  - `>= 1` such unit with visible battle damage (damaged `actor` unit `hp < 100`, damaged visible `leader` city, or damaged nearby `leader` unit).
  - Paper Wars, coalition pacts, Scouts, and unmet leaders earn **zero** penalty.

### Part D2 — Pre-Hold 1-VP-Short Peace Continuation Premium (Hard only)

Implemented in `crates/ai/src/diplomacy.rs` (`pre_hold_peace_premium`, `has_active_war_front`, wired into `peace_terms` and `settle_pull`):

- Leaves existing 8-turn launched-pact and active-Hold Peace guards (`coalition_pact_or_hold_refuses_peace` / `coalition_pact_or_hold_active`, including Limited Wars `team_collapsing()` and imposed settlements) untouched.
- Adds a bounded, Gold-independent negative Peace-score term (`PRE_HOLD_PEACE_PREMIUM = 50`, `-50` `"pre-hold leader continuation"`) in `peace_terms` — shared identically by outgoing Peace offers, live incoming answers, and `suggest_deal_gold*` quotes — when `other` is a living pre-Hold rival 1 VP short of victory (`s.vp + 1 >= s.target && s.victory_hold.is_none()`) and no living third party holds an active `VictoryHold`.
- Also gates `settle_pull(enemy)` (`|| self.pre_hold_peace_premium(enemy) < 0`) so a second non-Hold rival's `+30` `"settle to face the leader"` bonus cannot cancel D2's continuation premium against a 9-VP leader.
- **Pillar 5 proposer-safe & reachability-checked active front (`has_active_war_front`):** Uses strictly proposer-observable evidence — never calling `credible_incoming_pressure` (which reads unseen own-city HP) and never calling global `v.movement_path` (which reads distant unexplored tiles and treats unknown terrain as passable) — so moving hidden own troops, fogged city memory, unseen own-city damage (D2's score and positive-Gold `0..=999` quotes are invariant; pre-existing `deals.rs` tribute logic outside this PR still governs negative-Gold AI payments), rebasing hidden aircraft in fogged rear hangars, or scouting distant fogged tiles never leak through D2, AND impassable mountain barriers (respecting `v.can_cross_mountains` when `SwissAlpinePasses` is off) never trigger `-50`:
  1. Recent recorded attack orders against `enemy` in the current war (`war_fights` within 8 turns, `turn >= war.effective_turn`),
  2. A visible `enemy` non-Scout ground unit directly pressing one of our cities within mutual unobstructed `UNIT_SIGHT` (`2`) with a bounded (`<= 4`-step) local mutually-visible ground path (explored passable terrain only, `v.can_cross_mountains` for mountains, never reading city HP) or legal ranged attack,
  3. An own non-Scout ground military unit that `enemy` directly observes (inside `enemy` territory, within mutual unobstructed `CITY_SIGHT` of a currently visible `enemy` city, or within mutual unobstructed `UNIT_SIGHT` of a visible `enemy` military unit) **and** that has a bounded (`<= 4`-step) local mutually-visible ground path (checking mutual visibility on both intermediate and destination tiles, explored passable terrain only) or legal ranged attack (`ranged_clear_with_tech`) against a currently visible `enemy` city or visible `enemy` military unit, or
  4. An own strike aircraft in a hangar with mutual unobstructed `CITY_SIGHT` / `UNIT_SIGHT` to a currently visible `enemy` city or visible `enemy` military unit (visible to `enemy` in `air_sightings`) within legal strike range.
- **Required exemptions:**
  - Non-Hard difficulties (Easy and Normal are unchanged).
  - Unreachable, mountain-blocked, or inactive/hidden fronts.
  - Survival emergencies (`collapsing`, `city_falling_to`, `severe_war_reversal`, `endangered_by`).
  - Our own active `VictoryHold` or any living third-party `VictoryHold`.
  - Substantial tribute: the `-50` continuation premium alone adds `500` Gold to the Peace threshold (total deal price depends on the other `peace_terms` and any fresh-reply grace), and quotes remain monotone across `-999..=999` Gold with exact parity between `suggest_deal_gold` and live non-fresh `deal_response`.

### Calibration Finding (`-25` / `-30` vs `-50`)

Initial 24-seed testing with `-25` and `-30` produced the same free-Peace count (`6/12`) as `-50`, and tracing individual pre-Hold 9-VP Peace evaluations (`2340003`, `2340007`, `2340019`, `2340021`) showed why: an actively fighting weaker rival against a 9-VP leader commonly starts with `+42..+48` base Peace score (`base 10 + war age 20 + army advantage 25 - aggression 7..13`). A `-25` or `-30` term left `+12..+18 >= 0` (still accepting free Peace), whereas `-50` flips those cases while remaining bounded and monotone.

---

## Verification & Experimental Evidence

### 1. Pre-`#4203` / Pre-Privacy-Tightening Head (`7d36cce65b` vs `16c874e0d0`, Rules 200, Rust 1.99.0): 1,200-Seed (`2,400`-Game) Paired Half-Roster Swap H2H on GitHub Actions

Run [`52841765428`](https://github.com/samcorcos/legatum/actions/runs/52841765428) (`ai-bench.yml`, 15 shards × 80 seeds = 1,200 seeds `2343001..2344200`, 6p Hard `--random-all-factions`, swap refs `61a4d3966b` vs `5e6fb0cb57` built on `7d36cce65b`, `HALF_A = {Athens, Aztecs, Byzantium, Celts, Egypt, Germany, Inca}`, `HALF_B = {India, Mongols, Rome, Russia, Sparta, Switzerland}`):

- **Panics:** `0` (`base=0`, `cand=0`); identical rosters verified across all 1,200 seeds.
- **Wins:** `ON = 1,195` vs `OFF = 1,173` (`+22` wins, `32` draws/unfinished).
- **Paired delta:** **`+0.306 pp/seat`**, `SE = 0.152`, **95% CI = `[+0.008, +0.603] pp/seat`** (entire 95% CI strictly positive, and well above the `-1.50 pp/seat` floor).
- **Exact `2-0` vs `0-2` sweeps:** `ON = 20` vs `OFF = 8` (exact two-sided McNemar `p = 0.0357`).
- **Win+draw (`1-0` vs `0-1`):** `ON = 3` vs `OFF = 5`.
- **Paired win-sign flips (`w_on > w_off` vs `w_off > w_on`):** `ON = 23` vs `OFF = 13` (exact McNemar `p = 0.1325`).
- **Mean VP:** `ON = 6.043` vs `OFF = 6.053` (`-0.010`, slightly negative tradeoff).
- **Eliminations:** `ON = 727` vs `OFF = 723`.
- **Median game length:** `276` vs `276` turns.

| Faction | ON wins / seats | ON rate | OFF wins / seats | OFF rate | Delta |
|---|---:|---:|---:|---:|---:|
| Athens | 91 / 541 | 16.82% | 90 / 541 | 16.64% | +0.18 pp |
| Aztecs | 74 / 544 | 13.60% | 77 / 544 | 14.15% | -0.55 pp |
| Byzantium | 73 / 508 | 14.37% | 72 / 508 | 14.17% | +0.20 pp |
| Celts | 91 / 561 | 16.22% | 92 / 561 | 16.40% | -0.18 pp |
| Egypt | 112 / 580 | 19.31% | 106 / 580 | 18.28% | +1.03 pp |
| Germany | 80 / 543 | 14.73% | 76 / 543 | 14.00% | +0.74 pp |
| Inca | 135 / 555 | 24.32% | 131 / 555 | 23.60% | +0.72 pp |
| India | 97 / 544 | 17.83% | 95 / 544 | 17.46% | +0.37 pp |
| Mongols | 77 / 568 | 13.56% | 77 / 568 | 13.56% | +0.00 pp |
| Rome | 79 / 556 | 14.21% | 77 / 556 | 13.85% | +0.36 pp |
| Russia | 112 / 544 | 20.59% | 105 / 544 | 19.30% | +1.29 pp |
| Sparta | 94 / 580 | 16.21% | 96 / 580 | 16.55% | -0.34 pp |
| Switzerland | 80 / 576 | 13.89% | 79 / 576 | 13.72% | +0.17 pp |

Nine factions are positive, one is flat, and the three negative deltas (`Aztecs -0.55 pp`, `Sparta -0.34 pp`, `Celts -0.18 pp`) are small and within sampling noise.

*(Earlier pre-review v1 1,200-seed H2H run [`52826426833`](https://github.com/samcorcos/legatum/actions/runs/52826426833), seeds `2341001..2342200`, `6edc0e0f20` vs `f73d3e8cf2`, `0` panics, scored `1,190` ON vs `1,183` OFF, `+0.097 pp/seat`, `SE = 0.163`, 95% CI `[-0.221, +0.416] pp/seat`; exact `2-0` vs `0-2` sweeps `18` vs `15`, win+draw `3` vs `2`, paired win-sign flips `21` vs `17` [`p = 0.6271`], mean VP `6.063` vs `6.063`, elims `677` vs `676`, median length `275` vs `275`.)*

### 2. Pre-`#4203` / Pre-Privacy-Tightening Head (`7d36cce65b` vs `16c874e0d0`, Rules 200): Paired `human_bench.py run --mode all`

AWS Batch `2b0bcff6`, `0` panics: **`Gate: PASS` (3/3 parts)**.
- **Proxy (`16/16`, 6p `--random-all-factions`, seeds `1..16`):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0.0 pp`, flips `+0/-0`, `p = 1.0000`), Proxy win rate `0/16 (0.0%) -> 0/16 (0.0%)`, Proxy survival `5/16 (31.2%) -> 5/16 (31.2%)`, median Hard win `T300.5 -> T297.5` (`-3.0t`, favorable), `0` stalls / `0` draws.
- **Checkpoints (`14` checkpoints, `224` runs):** `128/224 (57.1%) -> 128/224 (57.1%)` (`+0.0 pp`, flips `+0/-0`, `p = 1.0000`; `held_out` `32/48`, `train` `96/176`; `defense` `100%`, `stop_leader` `50%`, `timing_push` `0%`).
- **Replay (`4` recorded human games, `256` runs):** `0` regressions (`+0.0` across all metrics and modes).

*(Earlier pre-review v1 `human_bench --mode all` on `6edc0e0f20` vs `f73d3e8cf2` also passed `Gate: PASS` with Proxy `16/16 -> 15/16` [`0 -> 1` draw, `p = 1.0000`], Checkpoints `128/224 -> 128/224`, Replay `0` regressions.)*

### 3. Discovery 2×2 Ablation (`2340001..2340024`) and 60-Game Paired `diplomacy_metrics` (`2340001..2340060`) (Pre-Review v1 on `6edc0e0f20` vs `f73d3e8cf2`)

24-seed 2×2 ablation (`6p` Hard `--random-all-factions`, Deals, `0` panics, AWS Batch `b9cf9696` & `81317e9a`):

| Arm | Side wars during Hold | Wars on Holder | Below-Hold side wars (active / all) | Free Peaces w/ 9-VP pre-Hold (free / total / paid) | Holds (started / broken / wins) | Captures (per game) | Elims | Med / Avg turns | Fav converts (`n=22`) | Dead turns (mean / med) | 2nd-enemy lag (med) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `00` (baseline `6edc0e0f20`) | 1 | 26 | 4 / 4 | 7 / 13 / 6 | 27 / 0 / 23 | 262 (10.92) | 19 | 268 / 281.7 | 45% | 19.8 / 0 | 28t |
| `D1` only | **0 (-100%)** | 25 | 4 / 4 | 7 / 13 / 6 | 27 / 0 / 23 | 262 (10.92) | 19 | 268 / 281.7 | 45% | 19.8 / 0 | 28t |
| `D2` only (`-50`) | 1 | 25 | 4 / 4 | **6 / 12 / 6** | 27 / 0 / 23 | 263 (10.96) | 19 | 268 / 281.7 | 45% | 19.8 / 0 | 28t |
| `D1+D2` (`-50`) | **0 (-100%)** | 24 | 4 / 4 | **6 / 12 / 6** | 27 / 0 / 23 | 263 (10.96) | 19 | 268 / 281.7 | 45% | 19.8 / 0 | 28t |

60-game paired `diplomacy_metrics` (`2340001..2340060`, `0` panics, AWS Batch `fbb3d021`):
- Median length `268 -> 268` (avg `287.7 -> 287.0`), decided median `T263 -> T261`, captures `671 (11.18/g) -> 681 (11.35/g)`, elims `40 -> 41`, mean dead turns `28.6 -> 28.5`, favourite conversion `44% -> 44%`, 2nd-enemy lag `25t -> 25t` (`<=20t` `40%`, never `5%`), facing-2/3+ city loss `23%/30% -> 23%/30%`, early elims `<T100` `0.38/g -> 0.38/g`, `13` winning factions, VP holds `66/0/58 -> 65/0/58`.
- Unfavorable tradeoffs on 60g: median dead turns `4 -> 8` (paired fewer in `2`, more in `3`), dead turns `>= 30`: `34% -> 36%`.

### 4. Unit, Integration, Mutation, Sim, Determinism, Clippy, and Gate Checks (Rebased on `69751b2608` / `#4272` + `#4373`, Rust 1.99.0)

- **Tests:** `cargo test --release -p legatum-ai`: full lib + `42/42` `tests/diplomacy.rs` + all integration test targets passed. Includes all review regressions: Pillar 5 hidden-troop movement quote invariance (`h(13,8)` vs `h(14,8)` -> `0g` identical), Pillar 5 hidden-route quote invariance (Spearman at `h(18,8)` on Team 2 territory, column 19 all Mountains, toggling Team 0's knowledge of distant `h(19,19)` -> `0g` identical), Pillar 5 hidden-city-damage D2 invariance (Team 2 Spearman at `h(12,8)`, Team 0 Scout at `h(13,8)`, unseen `h(4,8)` city damaged by 1 HP -> identical `peace_diagnosis` with no `pre-hold leader continuation` and identical `0..=999` positive-Gold quote `0g -> 0g`; pre-existing `deals.rs` tribute logic outside this PR still governs negative-Gold AI payments), Pillar 5 fogged-city-memory invariance (`h(17,8)` Spearman + Team 2 Spearman at `h(24,8)`, toggling Team 0's exploration/memory of fogged `h(20,8)` -> `0g == 0g`), disabled `SwissAlpinePasses` mountain-pass exemption, visible positive control (`h(18,8)` -> `-50`, monotone across `-999..=999` Gold with quote/live parity), mountain-barrier column-12 exemption, hidden vs visible hangar controls, walled-capital Rome opening Hold-holder preservation, production `plan_routing = true` + `choose_rome_opening()` / `choose_rome_second_war()` Hold-plan preservation, and bare 9-VP ordinary-town negative control.
- **Mutation-killing verification:** Disabling active-Hold `-500`, below-Hold `-200`, `active_plan_targets_rival_hold`, Rome opening Hold guards, restoring bare 9-VP `decisive_side_war_city`, disabling D2 `-50`, disabling Pillar 5 `pos_seen_by_enemy`, restoring global `movement_path` (breaking hidden-route invariance), restoring `credible_incoming_pressure` (breaking hidden-city-damage invariance), and disabling local mountain reachability all fail their corresponding regression tests.
- **Sim & Determinism:** `cargo test --release -p legatum-sim --bin legatum-sim --test determinism`: all `legatum-sim` + `12/12` `determinism` passed on top of `#4272` + `#4373` (which removed `pins.json` in favor of `builds_agree` and `tools/sim/compare_games.py`).
- **Lint & Gates:** `cargo clippy --workspace --all-targets -- -D warnings` (PASS, 0 warnings), `cargo fmt --all --check` (PASS), `python3 tools/gates/check.py HEAD --base origin/master --checks-only --skip art` (`4/4` PASS: `hygiene`, `public-claims`, `commit-identity`, `engine-invariants`).
