# Hard AI — `OperationKind::Defend` Execution & Anti-Rush Defense (RFC #3236 Phase 1 Step 1d, 2026-12-26)

## Diagnosis

Auditing `crates/ai/src/operation.rs`, `plan.rs`, `door.rs`, `hard_defense.rs`, `production.rs`, and `military.rs` revealed why Hard AI still lost threatened border cities against committed timing rushes (`Pin` / `Strike` rushes) even with `joint_tactics` active:

1. **No committed `Defend` operation (`operation.rs`, `plan.rs`):** `OperationKind` only implemented `Strike` and `Pin`. G0's `DefPin` only ran `PlanKind::Hold` (`plan.rs::execute_hold`), which kept or moved a single garrison (or bought one unit if empty) and returned immediately—without rallying nearby reserves, switching city production to Walls/defenders, focus-firing melee capturers, or reserving an emergency Gold floor.
2. **Pre-Turn-120 blind spots in `door.rs`:** `invasion_field_support` (pulling field reserves 2–4 tiles away onto the defensive ring), `invasion_sorties`, and `urgent` buy bypasses (`military_upgrade_hold` / `military_purchase_viable`) were gated behind `turn >= 120`, leaving all Classical/Medieval timing rushes uncovered.
3. **Walls production timing vs. `walls_work_blocked` (`production.rs`, `door.rs`):** Core rules forbid buying `Walls` with Gold (`BuyBlock::WallsNeedProduction`) and freeze all Walls progress once a city takes damage or an at-war enemy reaches distance 1 (`rules::cities::walls_work_blocked`). Neither `door_production` nor `plan_emergency_production` switched non-military builds onto `Walls` while approaching rushes were still unblocked, nor switched off blocked `Walls` onto fast combat defenders during an active siege.
4. **Occupied-city buy lockout & supported-defense floor (`production.rs`, `hard_defense.rs`):** `buy_emergency_defender` skipped cities that already had any garrison even when outnumbered, and `supported_defence_orders` skipped any siege with fewer than 3 melee attackers reaching the city that turn.
5. **Counter-targeting capturers and siege units (`door.rs`, `tactics.rs`):** `door_strikes` aborted completely whenever combined damage fell short of a same-turn 100% kill, and `enemy_threat` did not separate approaching melee capturers (the only units able to capture a 0-HP city) or wall-breaking siege units from generic ranged harassment while city HP was still high.

## Implementation

- **New modular executor (`crates/ai/src/defend_op.rs`):**
  - Added `OperationKind::Defend { city, reserve }` (and `Operation::auto` for live Hard auto-activation) with thin dispatch hooks in `operation.rs`, `scripted.rs`, `production.rs`, `threat.rs`, `door.rs`, `victory.rs`, `victory/goals.rs`, `score_race.rs`, `runaway.rs`, `campaign.rs`, `tactics.rs`, and `hard_defense.rs` (zero `crates/core` changes; `defend_operation` is Hard-only and Easy/Normal `default_ai_tapes` are unchanged, with only a shared `SetProduction` dedupe line in `plan_emergency_production`).
  - Added `DecisionParams::defend_operation` (default `1`, Hard-only via `hard_defense()`, ablatable via `--ai-params`). Explicit `OperationKind::Defend` works whenever `operations > 0` or on Hard.
  - **Auto-trigger, siege exclusion, cooldown & clean release (`start_defend_operation`, `defend_city_review`):** Triggers only on real committed non-barbarian at-war rushes (excluding enemies garrisoned inside their own team's cities, counting our non-garrison field army screening/besieging those foes in `defend_auto_own_units`, skipping freshly captured resistance cities from the `damaged_heavy` shortcut, and weighting close foes within 2 tiles higher for target urgency) without overwriting an existing running operation, interfering with an active opt-in `op_ranker`, or interrupting an imminent enemy capture unless our city is falling/capital. Records a per-city 6-turn restart cooldown (`CampaignMemory::defend_cooldowns`) on expiry unless the city is forecast to fall within 2 turns. Isolates second-front `Strike` cooldowns in `CampaignMemory::last_strike_end_turn` so `Defend` neither erases a finished `Strike`'s 5-turn cooldown nor blocks new second-front strikes. Releases (`PlanEnded`) immediately once visible foes within `DEFEND_TRIGGER_RADIUS` clear and `!risk.threatened` (without waiting for `city.hp >= city.max_hp`, which previously froze rosters for 8–10 healing turns after a rush cleared or a city was captured) or when the current city is at least half HP (`city.hp * 2 >= city.max_hp`), not falling, and `defend_auto_target` would actually pivot to another falling major-civ city (consistent major-civ filter).
  - **Bounded emergency Gold & buys (`defend_city_reserve`, `defend_city_buys`):** Reserves at most one current-generation defender cost (or explicit `reserve`), respects `saving_for_goal()` unless the city is forecast to fall, respects `purchase_generation` / `purchase_rescue` and strategic supply budgets, buys emergency defenders even in occupied outnumbered cities, buys `UpgradeWalls` / `WallsOfConstantinople` while `!walls_blocked`, and falls back to 1 nearby support-city buy if the defended city cannot buy.
  - **Urgent Walls & defender production (`defend_city_production`, `defend_controls_production`):** Switches unwalled defended cities onto `Walls` while `!walls_blocked` and viable before arrival; switches off multi-turn `Walls` immediately whenever an at-war enemy within 2 hexes will step adjacent/strike this turn and trigger `walls_work_blocked` before Walls can finish; preserves committed Settlers via `keep_committed_settler` unless `risk.falls`; switches off blocked `Walls` or non-combat builds onto the fastest effective defender unit. Downstream production passes (`fund_campaign_clock`, `door_production`, `plan_emergency_production`, `plan_threat_defense`, `plan_air_guard`, `plan_air_offense_production`, routine/goal/victory/score passes) respect `defend_controls_production` and never overwrite `Walls` or emit duplicate `SetProduction` orders.
  - **Garrisoning, shielded-safe focus-fire, cover ring rally & post-swap supported defense (`defend_city_execute`, `defend_city_support_orders`):** Holds/swaps/fills the garrison, skips shielded garrisons (`garrison.shielded == true` / enemy cities with `hp > 0`) in both ranged focus-fire and melee counter-charges, concentrates fire on exposed melee capturers and wall-breaking siege units, rallies reserves onto zero-exposure or defensible cover ring tiles (`defend_ring_tile_safe`), repositions exposed ring-1 defenders (`!can_defend_at(u, u.pos)`) onto safe ring-1 tiles around the same city rather than absorbing unreciprocated focus-fire in place, and passes post-swap garrison state (`swap`) into `forecast_city_assault_supported` (gating 1–2 attacker support on genuine breach/capture risk so healthy 200-HP cities do not pin adjacent field defenders prematurely).

## Storm-Replay Regression Diagnosis & Fix

Initial paired `tools/sim/human_bench.py run --mode all` (`master-1ed75cd16` vs earlier candidate `pr3301-a1874d4a3c`) caught a real `Gate: FAIL` on recorded human storm replays (`pooled all storm conquest 57.8% -> 63.3%`, `+5.5 pp`, driven by `rome-2` `train` `storm conquest 51.6% -> 76.6%`, plus `inca-1` `train` `storm counter 39.1% -> 23.4%` and `rome-3` `held_out` `storm counter 48.4% -> 25.0%`). Turn-by-turn tracing strictly on the `train` games (`rome-2` salts 1/9/11/26 and `inca-1` salt 4; never tracing or tuning on `held_out` `rome-3`) isolated four distinct defects:

1. **Exposed ring-1 freeze (`defend_city_execute` Step C):** Melee defenders already on ring 1 blindly called `hold_or_upgrade` without checking `can_defend_at(u, u.pos)`, leaving Lahore's ring-1 Spearman (`UnitId(24)`) standing in an exposed kill zone on T18/T22 instead of stepping onto a safe ring-1 tile (where baseline `military.rs::defend` moved it, blocking the flank and surviving). Repositioning exposed ring-1 melee onto safe `pos.neighbors()` tiles (and exposed no-shot ranged onto safe ring tiles) brought `rome-2 storm conquest` down to **`51.6% -> 53.1%` (`+1.6 pp` vs master `1ed75cd16`; improved from `76.6%` on earlier candidate `a1874d4a3c` and `79.7%` on an intermediate diagnostic build before adding safe ring-1 repositioning)**.
2. **Soon-blocked `Walls` trap (`defend_city_production`):** `walls_viable` blindly returned `true` whenever `walls_in_progress`, wasting T18 on multi-turn `Walls` even when enemies at distance 2 were guaranteed to step adjacent that turn and freeze `Walls` via `walls_work_blocked`. Checking `blocked_this_turn && walls_turns >= 2` switches immediately to a defender unit.
3. **Post-threat sticky `Defend` (`defend_city_review`, `defend_auto_target`):** Requiring `city.hp >= city.max_hp` to release auto-`Defend` kept `Defend` running for 8–10 healing turns after all foes left or Peace was signed (e.g., `inca-1` salt 4 `p1` T43–T50 after capturing `CityId(9)`), freezing the counter-attack army on `SkipUnit`. Releasing immediately on `foes.is_empty() && !risk.threatened`, relaxing pivot-release from full HP to half HP (`city.hp * 2 >= city.max_hp`), and skipping `damaged_heavy` on resistance cities swung `inca-1 storm counter` from `23.4% -> 48.4%` (`+25.0 pp` vs `a1874d4a3c`, `+9.4 pp` vs master `1ed75cd16`).
4. **Premature 1–2 attacker support pinning (`defend_city_support_orders`) & negative-income `fund_campaign_clock` overwrite (`production.rs`):** Gated `<3`-attacker supported defence on actual breach/capture risk (`capture_chance > 0 || city_hp_after == 0 || city.hp * 2 <= max_hp`), and guarded `fund_campaign_clock` with `defend_controls_production(c.id)`.

## Verification

### Defense Scenario Benchmarks (`war_suite --dir scenarios/lab --brain hard`, 16 runs/scenario; measured pre-#3315 before `#3315` retired `war_suite` on `master`)

| Scenario | Baseline Goal | Candidate Goal | Baseline Cities Lost | Candidate Cities Lost |
|---|---:|---:|---:|---:|
| `germany-defend-essen` | 0% | **93%** (+93 pp) | 1.00 | **0.06** |
| `swiss-hold-biel` (lab) | 25% | **100%** (+75 pp) | 0.75 | **0.00** |
| `swiss-hold-the-south` | 43% | **100%** (+57 pp; `legatum-sim` `8/16 -> 16/16`) | 0.56 | **0.00** |
| `aztecs-hold-chalco-texcoco` | 87% | 81% (-6 pp) | 0.37 | **0.25** |
| `aztecs-hold-three` | 100% | 100% | 0.00 | 0.00 |
| `hold-athens` | 100% | 100% | 0.00 | 0.00 |
| `supported-defence-hold` | 100% | 100% | 0.00 | 0.00 |
| **Lab defense suite (7 scenarios)** | **65% (4/7 parity)** | **96% (7/7 parity)** | **2.68 total** | **0.31 total (-88.4%)** |

### Full Paired `tools/sim/human_bench.py run --mode all` (`master-1ed75cd16` vs `pr3301-lane14d` / `96bbae32b`)

- **Gate verdict: `Gate: PASS`**
- **Proxy-vs-Hard (16 paired games, seeds `1..16`):** Hard stop rate **`16/16 (100.0%) -> 16/16 (100.0%)`**, Proxy wins `0/16 -> 0/16`, `0/0` panics, Proxy survival `1/16 (6.2%) -> 3/16 (18.8%)`, median Hard win `T257.5 -> T268.5`, VP holds broken `16.7% -> 16.7%`.
- **Checkpoints (14 checkpoints, 224 paired runs):** **`126/224 (56.2%) -> 126/224 (56.2%)` (`+0.0 pp`, flips `+3 / -3`, McNemar `p = 1.0000`)** — `held_out 32/48 (66.7%) -> 31/48 (64.6%)` (`-2.1 pp`, `+0/-1`, `p = 1.000`), `train 94/176 (53.4%) -> 95/176 (54.0%)` (`+0.6 pp`, `+3/-2`, `p = 1.000`); `stop_leader +1.6 pp` (`war-sparta-next-door-t101 93.8% -> 100.0%`), `timing_push +1.6 pp` (`war-hollow-swiss-t76 0.0% -> 6.2%`), `war-india-sparta-t142 +82.5` score, `war-swiss-tepid-t220 +10.0` score, `defense 99.0% -> 96.9%` (`+1/-3`, `p = 0.625`; `aztecs-hold-chalco-texcoco 93.8% -> 87.5%`, `germany-defend-essen 100.0% -> 93.8%`).
- **Recorded Human Games Replay (4 games × 3 modes × 64 salts):**
  - `pooled all hybrid conquest`: `0.0% -> 0.0%` (`+0.0`)
  - `pooled all hybrid counter`: **`41.4% -> 42.6%` (`+1.2 pp`, CI `-3.7 to +6.1`; `inca-1` `92.2% -> 98.4%`)**
  - `pooled all race cities`: **`4.6 -> 4.7` (`+0.1`, CI `-0.2 to +0.5`; `rome-2` `4.6 -> 5.3`)**
  - `pooled all storm conquest`: **`57.8% -> 57.4%` (`-0.4 pp`, CI `-3.0 to +2.2`; fixed from `+5.5 pp` FAIL on `a1874d4a3c`; `rome-2` `51.6% -> 53.1%` [`+1.6 pp` vs master, improved from `76.6%` on `a1874d4a3c`], `rome-1` `1.6% -> 0.0%`, `rome-3` `78.1% -> 76.6%`)**
  - `pooled all storm counter`: `36.7% -> 30.5%` (`-6.2 pp`, CI `-14.7 to +2.2`; `pooled train` **`32.8% -> 33.3%` [`+0.5 pp`, CI `-8.8 to +9.8`]**, `inca-1` **`39.1% -> 48.4%` [`+9.4 pp`]**)
  - **`rome-3` (`held_out`) / `pooled held_out` (64 runs each, published verbatim — never traced or tuned):**
    - `hybrid conquest`: `0.0% -> 0.0%` (`+0.0`)
    - `hybrid counter`: `1.6% -> 1.6%` (`+0.0`)
    - `race cities`: `5.8 -> 5.6` (`-0.2`, CI `-1.0 to +0.5`)
    - `storm conquest`: `78.1% -> 76.6%` (`-1.6 pp`, CI `-5.5 to +2.3`)
    - `storm counter`: **`48.4% -> 21.9%` (`-26.6 pp`, CI `-44.4 to -8.7`)** — noted honestly: the pooled `all` gate passes, while held-out `rome-3` `storm counter` drops sharply (in `storm` mode the human-seat rusher also uses shipped Hard with `Defend`, strengthening its own defense of captured cities as well as rival cities; we did not trace or tune on `rome-3`).

### Paired 2,048-Game 6p Hard FFA Benchmark (`ai-bench.yml` run `51944354098`, `1ed75cd16` vs `96bbae32b`, `k=0,jt,vf,wp`, `0` panics)

- **Win rate:** `336/2048 (16.41%) -> 351/2048 (17.14%)` (`+0.73 pp` / `+4.5%` rel, flips `+230/-215`, `p = 0.5070` — statistically neutral on lobby win rate, not a proven win-rate gain).
- **Eliminations:** **`434 -> 373` (`-61` fewer eliminations, `-14.1%`)**.
- **VP share & rank:** VP share `16.48% -> 16.86%` (`+0.37 pp`), avg rank `3.35 -> 3.29` (`-0.06`).
- **Turn time:** `avg 1.6 ms -> 1.6 ms` (`100%` throughput preserved).
- **Per-faction breakdown (no per-faction p-value is corrected for 13 comparisons):**
  - **Gainers:** Byzantium `+8.9 pp` (`p = 0.032`), Rome `+7.8 pp`, Sparta `+5.8 pp`, Mongols `+4.5 pp`.
  - **Decliners:** Inca `30/159 (18.9%) -> 19/159 (11.9%)` (`-6.9 pp`, flips `+8/-19`, `p = 0.052`); other decliners: Switzerland `-3.9 pp`, Russia `-3.8 pp`, Athens `-2.7 pp`, Egypt `-1.9 pp`, Celts `-0.6 pp`.

### Unit, Integration, Determinism, WASM, `hard_vs_human` & Pin Checks

- `cargo fmt --all --check` & `cargo clippy --workspace --all-targets -- -D warnings`: clean (`0` warnings).
- `cargo test -p legatum-ai --release`: all 1,163 lib tests (including 21 `defend_op::tests`, adding regression coverage for `fund_campaign_clock` Walls protection, damaged-city post-threat auto-release & resistance non-trigger, soon-blocked Walls switching, exposed ring-1 safe-ring repositioning, and healthy-city `<3`-attacker support skip) + all integration test binaries passed (`0` failed).
- `cargo test -p legatum-wasm --release`: all 153 lib + integration tests passed (`0` failed).
- `cargo test -p legatum-sim --release --test determinism`: 12/12 passed.
- `cargo test -p legatum-sim --release --example hard_vs_human`: 4/4 passed (`first_map_game(true)`: `0/1` VP at T60/T100 [down from 2 VP at T100 on master]; `first_map_game(false)`: `2/2/2` cities, `0/0` VP at T60/T100 [down from 1 VP at T100 on master, and the prior T500 `vp_hold` win is gone]).
- `cargo test -p legatum-sim --release --bin legatum-sim pinned`: 2/2 passed; Easy/Normal `default_ai_tapes` byte-identical (`16639271000105285493`, `6600005418703886323`, `3440990279385391656`); Hard-only `scripted_hard_city_fire_tape` repinned (`13002936143699056197 -> 6078096463640891547`).
