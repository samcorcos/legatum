# Arrival-aware defensive-ally deterrence and expanded leader exemptions (R3 Lane B1)

- **Date:** 2026-12-30
- **Tracking:** [#3937](https://github.com/samcorcos/legatum/issues/3937), PR [#4261](https://github.com/samcorcos/legatum/pull/4261)
- **Design review:** GPT-6.3 Astra Mode A review (`2ae95b839`, 2026-12-30) — approved Part A as standalone R3 Lane B1 with four amendments applied verbatim.
- **Scope:** Hard AI only (`ally_deterrence = 1`), `crates/ai/src/{analysis.rs,plan.rs,plan_tests.rs}` plus docs. Zero `crates/core` edits, zero `RULES_VERSION` bump, zero `app/` edits, zero pin drift (`default_ai_tapes`, `scripted_hard_city_fire_tape`, and all 9 determinism fixtures unchanged).

## Problem

Slice 1a (`ally_deterrence = 1`, PR [#3955](https://github.com/samcorcos/legatum/pull/3955)) priced automatic defensive allies in `war_retaliation_permille` using only `retaliation_permille(d, committed)` — which inspects enemy combat units already within `<= 6` hexes of our cities and reachable through *our current peacetime borders*. As a result:

1. A strong, land-connected defensive ally whose army stood inside its own borders or 7–14 hexes away added `0` retaliation permille in `war_retaliation_permille`.
2. `defensive_allies_joining` exempted only `diplomatic_target()` and `rival_hold_of`, leaving a gap where `contain_leader()`, `urgent_vp_contender()`, and living rivals within `NEAR_VICTORY_VP` (2) of their public VP target could still be shielded by a defensive ally.

## Change

1. **Explored prospective-war land connectivity (`crates/ai/src/analysis.rs::Ctx::defender_land_reachable`):**
   - Lazy per-defender connected-component map (`BTreeMap<PlayerId, Vec<u32>>`, zero cost when no defensive allies apply) seeded from `self.own_cities`.
   - Uses only public/explored `PlayerView` observations: explored land tiles only (Ocean and Coast are impassable), Mountains passable iff `view.can_cross_mountains(defender)` (e.g. Switzerland), and border passage via `view.passage_allowed(defender, UnitKind::Spearman, Some(o))` plus our own team's territory (blocking closed neutral borders, unexplored fog gaps, water channels, and non-Swiss mountain walls).
2. **Closed leader-exemption gap (`crates/ai/src/plan.rs::defensive_allies_joining`):**
   - Exempts `v.teams_at_war(v.team, target)`, `self.diplomatic_target() == Some(target)`, `crate::hold::rival_hold_of(v, target).is_some()`, `self.contain_leader() == Some(target)`, `self.urgent_vp_contender() == Some(target)`, and any living rival within `legatum_core::scoring::NEAR_VICTORY_VP` (2) of its public VP target.
3. **Bounded arrival-aware retaliation (`crates/ai/src/plan.rs::defender_arrival_reach`, `war_retaliation_permille`):**
   - Contact guard (`#4157`): skips unmet defenders (`!v.diplomacy.met.contains(&d)`), never inspecting an unmet team's army or wars.
   - Credible origins only: reachable non-Scout combat units within `<= 16` hexes (`100` at `<= 8`, linear `100 * (16 - d) / 8` for `9..=16`) and land-connected known staging cities within `<= 14` hexes at `STAGING_CITY_REACH_PERCENT = 60%` of that curve. Lone Scouts, water/mountain/fog/closed-border-blocked origins, and unmet defenders return `0`.
   - Free defender strength: `free_d_army = strength(v, d) / (1 + d_wars.min(2))`, counting only met living enemies `d` is at War with.
   - Home defense denominator: uncommitted own army (`our_total - committed_strength`), floored at `20%` of `our_total`.
   - `raw_arrival = (free_d_army * 100 / our_home.max(1)).clamp(0, 200) * effective_reach / 100 * DEFENDER_ARRIVAL_SCALE / 100` with `DEFENDER_ARRIVAL_SCALE = 100`.
   - Non-double-counting and cap: `defender_permille = visible.max(raw_arrival)`; `extra_arrival = (defender_permille - visible).max(0)`; aggregate additional arrival across all joining defenders capped at `MAX_ALLY_EXTRA_ARRIVAL_PERMILLE = 250`; final `war_retaliation_permille` capped at `1,000`.
   - `new_war_terms` and direct `retaliation_permille` callers (`contain_candidates`, `peace_would_be_broken`, `quiet_candidate`, `vp_war_loss`) are unchanged.

## Evidence

### 1. Phase 1 Same-State Causal Probe (`16 × 6p` Hard, seeds `2280001..2280016`)

Standard + Industry + Missions + Deals, measuring final orders after `win_plan::refine_diplomacy` on identical game states and opponent memory (`total_turns = 4,178`), counting Sparta separately:

| Bucket | Opps | `off` (`ally_deterrence=0`) | `master` (`scale=0`, old exempt) | `b0` (`scale=0`, new exempt) | `scale=100` | `scale=150` | Reverse flips vs `master` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Non-leader (excl. Sparta) | 57 | 2 (3.5%) | 21 (36.8%) | 21 (36.8%) | **23 (40.4%)** | 23 (40.4%) | **0** |
| Non-leader (Sparta only) | 3 | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) | 0 |
| Non-leader (ALL) | 60 | 2 (3.3%) | 21 (35.0%) | 21 (35.0%) | **23 (38.3%)** | 23 (38.3%) | **0** |
| Leader / Hold / Near-VP | 15 | 7 (46.7%) | 9 (60.0%) | **7 (46.7%)** | **7 (46.7%)** | 7 (46.7%) | 2 (removed wrong leader shields) |

Both `ARRIVAL_SCALE = 100` and `150` produced identical flips (`23/57 = 40.4%`, `0` non-leader reverse flips, `0` leader shielding vs `off`); `DEFENDER_ARRIVAL_SCALE = 100` was selected as the cleaner, more conservative constant.

Concrete recorded turn examples where a land-connected arriving defender changed the final declaration:
1. **`seed=2280004` T109:** Inca (army `588`) considering war on non-leader India (`VP 0/10`), defended by met ally Rome (`army=300`, `wars=1`, no visible units `<= 6` hexes, land-connected staging city at `4` hexes). Before (`master`): `DeclareWar { against: TeamId(4), breach: false }` + Trade offer. After (`scale=100`): Trade offer only (no `DeclareWar`).
2. **`seed=2280014` T122:** Byzantium (army `636`) considering war on non-leader Athens (`VP 3/10`), defended by met ally Celts (`army=322`, `wars=0`, no visible units `<= 6` hexes, land-connected staging city at `5` hexes). Before (`master`): `DeclareWar { against: TeamId(2), breach: false }`. After (`scale=100`): no `DeclareWar`.

### 2. Paired `tools/sim/human_bench.py run --mode all` (`master-f7ef5c3ad` vs `r3-b1-arrival`)

- **`Gate: PASS`** (`3/3` parts: Proxy, Checkpoints, Replay).
- **Proxy (6p random full roster, 16 games, seeds `1..16`, `0` panics):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0.0 pp`, McNemar `p = 1.0000`), Proxy survival `5/16 (31.2%) -> 5/16 (31.2%)`, median Hard win `T254 -> T254`.
- **Checkpoints (14 checkpoints, 224 runs):** pooled `118/224 (52.7%) -> 118/224 (52.7%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `held_out 32/48 -> 32/48`, `train 86/176 -> 86/176`; `aztecs-hold-chalco-texcoco` score `-6.2` at identical `37.5%` WR).
- **Recorded human games (4 games, 256 runs/mode):** `0` regressions across all 35 rows (`rome-3` held-out race cities `5.1 -> 5.2`).

### 3. 1,200-Seed (`2,400`-Game) Actions Half-Roster Swap H2H

- **Actions run:** [`52691601953`](https://github.com/samcorcos/legatum/actions/runs/52691601953) (`players=6`, `difficulty=hard`, `random_all_factions=true`, seeds `2281001..2282200`, `20 × 60` games/arm, `0` panics, `2,398/2,400` decided, `239/1,200` (`19.9%`) seeds diverged).
- **Swap:** Half A (`Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta`, `ba27fd4d72`) vs Half B (`Athens, Aztecs, Egypt, Rome, Russia, Inca`, `750957c6af`), both branched from `2041e8eb3f`.
- **Result:** Wins ON `1,195/7,200` seats (`16.597%/seat`) vs OFF `1,203/7,200` seats (`16.708%/seat`); paired delta **`-0.111 pp/seat`**, `SE = 0.222`, **95% CI `[-0.547, +0.325] pp/seat`** (**strictly `> -1.50 pp/seat`: PASS**).
- **Seed pairs (ON > OFF / tie / OFF > ON):** `30 / 1,136 / 34`, exact two-sided McNemar `p = 0.7080`.
- **Secondary:** Mean VP `6.591` ON vs `6.601` OFF (`-0.009`), eliminations `624` vs `623` (`+1`), all 13 factions within `±1.11 pp` (`Russia +1.08`, `Byzantium +0.95`, `Egypt -1.11`).

### 4. Paired 60-Game `diplomacy_metrics` (`2280001..2280060`)

- **Actions run:** [`52703748768`](https://github.com/samcorcos/legatum/actions/runs/52703748768) (`f7ef5c3adc` vs `6b4bbea787`, `4 × 15` games, `0` panics, `60/60` decided, `16/60` (`26.7%`) diverged).
- **Map activity (no freeze):** `city_captures/g` `13.22 -> 13.77`, `early_war_captures/g` `1.60 -> 1.58`, `elims<T100/g` `0.183 -> 0.183`, `dip.declarations/g` `24.85 -> 24.85`, `peace_agreements/g` `28.47 -> 28.70`, `alliances/g` `6.22 -> 6.32`, median game length `271.5 -> 271.0` (mean `273.7 -> 274.9`), median decided turn `252 -> 252`.
- **Leader containment (no leader shielding):** `leader_city_loss_turns` `0.683 -> 0.783`, `coalition_city_loss_turns` `0.683 -> 0.783`, `favourite converts` `51% -> 49%`, `never facing 2 enemies` `8% -> 7%`.
- **60-game tradeoffs:** `dead turns` median `0 -> 7`, mean `20.0 -> 23.5` (`>=30t: 22% -> 27%`, paired fewer in `4` vs more in `6`, mean change `+3.5`); `second-enemy lag` median `25t -> 35t` (`within 20t: 39% -> 36%`).

## Takeaway

Adding strictly explored, land-connected arrival pricing for met defensive allies (capped at `+250` extra permille with `60%` staging-city weight and `1 + min(d_wars, 2)` busy-war discount) while closing the `contain_leader()` / `urgent_vp_contender()` / `NEAR_VICTORY_VP` exemption gap lifts non-leader same-state Alliance deterrence past `40%`, eliminates `master`'s remaining leader shielding (`9/15 -> 7/15`, matching `off`), keeps H2H strength neutral (`-0.111 pp/seat`, `p = 0.7080`), passes `human_bench --mode all`, and leaves map activity healthy.
