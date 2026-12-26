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
  - **Auto-trigger, siege exclusion, cooldown & clean release (`start_defend_operation`, `defend_city_review`):** Triggers only on real committed non-barbarian at-war rushes (excluding enemies garrisoned inside their own team's cities, counting our non-garrison field army screening/besieging those foes in `defend_auto_own_units`, and weighting close foes within 2 tiles higher for target urgency) without overwriting an existing running operation or interrupting an imminent enemy capture unless our city is falling/capital. Records a per-city 6-turn restart cooldown (`CampaignMemory::defend_cooldowns`) on expiry unless the city is forecast to fall within 2 turns. Isolates second-front `Strike` cooldowns in `CampaignMemory::last_strike_end_turn` so `Defend` neither erases a finished `Strike`'s 5-turn cooldown nor blocks new second-front strikes. Releases (`PlanEnded`) once the rush clears or when `defend_auto_target` would actually pivot to another falling major-civ city (consistent major-civ filter).
  - **Bounded emergency Gold & buys (`defend_city_reserve`, `defend_city_buys`):** Reserves at most one current-generation defender cost (or explicit `reserve`), respects `saving_for_goal()` unless the city is forecast to fall, respects `purchase_generation` / `purchase_rescue` and strategic supply budgets, buys emergency defenders even in occupied outnumbered cities, buys `UpgradeWalls` / `WallsOfConstantinople` while `!walls_blocked`, and falls back to 1 nearby support-city buy if the defended city cannot buy.
  - **Urgent Walls & defender production (`defend_city_production`, `defend_controls_production`):** Switches unwalled defended cities onto `Walls` while `!walls_blocked` and viable before arrival; preserves committed Settlers via `keep_committed_settler` unless `risk.falls`; switches off blocked `Walls` or non-combat builds onto the fastest effective defender unit. Downstream production passes (`door_production`, `plan_emergency_production`, `plan_threat_defense`, `plan_air_guard`, `plan_air_offense_production`, routine/goal/victory/score passes) respect `defend_controls_production` and never overwrite `Walls` or emit duplicate `SetProduction` orders.
  - **Garrisoning, shielded-safe focus-fire, cover ring rally & post-swap supported defense (`defend_city_execute`, `defend_city_support_orders`):** Holds/swaps/fills the garrison, skips shielded garrisons (`garrison.shielded == true` / enemy cities with `hp > 0`) in both ranged focus-fire and melee counter-charges, concentrates fire on exposed melee capturers and wall-breaking siege units, rallies reserves onto zero-exposure or defensible cover ring tiles (`defend_ring_tile_safe`), and passes post-swap garrison state (`swap`) into `forecast_city_assault_supported` for 1+ melee attackers.

## Verification

### Defense Scenario Benchmarks (`war_suite`, 16 runs/scenario, `--brain experimental` = shipped Hard)

| Scenario | Baseline Goal | Candidate Goal | Baseline Cities Lost | Candidate Cities Lost |
|---|---:|---:|---:|---:|
| `germany-defend-essen` | 0% | **93%** (+93 pp) | 1.00 | **0.06** |
| `swiss-hold-biel` (lab) | 25% | **100%** (+75 pp) | 0.75 | **0.00** |
| `swiss-hold-the-south` | 43% | **100%** (+57 pp) | 0.56 | **0.00** |
| `aztecs-hold-chalco-texcoco` | 87% | **93%** (+6 pp) | 0.37 | 0.43 |
| `aztecs-hold-three` | 100% | 100% | 0.00 | 0.00 |
| `hold-athens` | 100% | 100% | 0.00 | 0.00 |
| `supported-defence-hold` | 100% | 100% | 0.00 | 0.00 |
| **Lab defense suite (7 scenarios)** | **65% (4/7 parity)** | **98% (7/7 parity)** | **2.68 total** | **0.49 total (-81.7%)** |
| `war-india-sparta-t142` | 100% | 100% | 0.43 (17.50 units lost) | 0.56 (16.62 units lost) |
| `war-swiss-hold-biel` | 100% | 100% | 0.00 | 0.00 |
| `war-german-air-early` | 100% | 100% | 0.87 | 0.87 |

- `--brain hard+search` lab defense suite (7 scenarios × 16 runs): `58%` (4/7 parity) → **`99%`** (7/7 parity; `aztecs-hold-chalco-texcoco` `56% -> 100%`, `germany-defend-essen` `0% -> 93%`, `swiss-hold-biel` `25% -> 100%`, `swiss-hold-the-south` `25% -> 100%`).
- Offense checks (`war-golden-horde-thin`, `war-hollow-swiss-t76`, `war-mongol-rush`): zero regression (`0% / 25% / 0%` unchanged).
- Throughput: `1s` on both baseline and candidate (`100%` baseline throughput).
- Unit, integration, determinism, WASM, `hard_vs_human`, and pin checks:
  - `cargo test -p legatum-ai --release`: all 1,158 lib tests (including 16 `defend_op::tests`, covering full-pipeline `Brain::orders` Walls emission, air-production guard protection for in-progress `Walls`, siege non-trigger + expiry cooldown, barbarian-attack resilience, isolated `Strike`/`Defend` cooldowns, shielded-garrison focus-fire skip, committed Settler preservation, post-swap supported defence, and exposed-cover ring screening) + all integration test binaries passed (`0` failed).
  - `cargo test -p legatum-wasm --release`: all 153 lib + integration tests passed (`0` failed).
  - `cargo test -p legatum-sim --release --test determinism`: 12/12 passed.
  - `cargo test -p legatum-sim --release --example hard_vs_human`: 4/4 passed (`first_map_game` updated for Hard `Defend` on top of #3278).
  - `cargo test -p legatum-sim --release --bin legatum-sim pinned`: 2/2 passed; Easy/Normal `default_ai_tapes` byte-identical (`16639271000105285493`, `6600005418703886323`, `3440990279385391656`); Hard-only `scripted_hard_city_fire_tape` repinned (`13002936143699056197 -> 17147465357530064634`).
