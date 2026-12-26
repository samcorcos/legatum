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
  - Added `OperationKind::Defend { city, reserve }` (and `Operation::auto` for live Hard auto-activation) with thin dispatch hooks in `operation.rs`, `scripted.rs`, `production.rs`, and `hard_defense.rs` (zero `crates/core` changes; Easy and Normal 100% untouched).
  - Added `DecisionParams::defend_operation` (default `1`, Hard-only via `hard_defense()`, ablatable via `--ai-params`). Explicit `OperationKind::Defend` works whenever `operations > 0` or on Hard.
  - **Auto-trigger & clean release (`start_defend_operation`, `defend_city_review`):** Triggers only on real committed non-barbarian at-war rushes (forecast fall, garrison loss, heavy city damage, multi-unit force outweighing local defense, or unwalled city rushed by 2+ units with <2 local defenders) without overwriting an existing running operation or interrupting an imminent enemy capture unless our city is falling/capital; releases (`PlanEnded`) once the rush clears or another city is falling.
  - **Bounded emergency Gold & buys (`defend_city_reserve`, `defend_city_buys`):** Reserves at most one current-generation defender cost (or explicit `reserve`), respects `saving_for_goal()` unless the city is forecast to fall, respects `purchase_generation` / `purchase_rescue` and strategic supply budgets, buys emergency defenders even in occupied outnumbered cities, buys `UpgradeWalls` / `WallsOfConstantinople` while `!walls_blocked`, and falls back to 1 nearby support-city buy if the defended city cannot buy.
  - **Urgent Walls & defender production (`defend_city_production`):** Switches unwalled defended cities onto `Walls` while `!walls_blocked` and viable before arrival; switches off blocked `Walls` or non-combat builds onto the fastest effective defender unit.
  - **Garrisoning, capturer/siege focus-fire, ring rally & supported defense (`defend_city_execute`, `defend_city_support_orders`):** Holds/swaps/fills the garrison, concentrates ranged fire and safe ring counter-charges onto melee capturers and wall-breaking siege units, rallies distant reserves onto ring 1–2 cover, and runs post-dedupe `forecast_city_assault_supported` for 1+ melee attackers.

## Verification

### Defense Scenario Benchmarks (`war_suite`, 16 runs/scenario, `--brain experimental` = shipped Hard)

| Scenario | Baseline Goal | Candidate Goal | Baseline Cities Lost | Candidate Cities Lost |
|---|---:|---:|---:|---:|
| `germany-defend-essen` | 0% | **100%** (+100 pp) | 1.00 | **0.00** |
| `swiss-hold-biel` (lab) | 25% | **100%** (+75 pp) | 0.75 | **0.00** |
| `swiss-hold-the-south` | 43% | **100%** (+57 pp) | 0.56 | **0.00** |
| `aztecs-hold-chalco-texcoco` | 87% | 87% | 0.37 | **0.12** (-68%) |
| `aztecs-hold-three` | 100% | 100% | 0.00 | 0.00 |
| `hold-athens` | 100% | 100% | 0.00 | 0.00 |
| `supported-defence-hold` | 100% | 100% | 0.00 | 0.00 |
| **Lab defense suite (7 scenarios)** | **65% (4/7 parity)** | **98% (7/7 parity)** | **2.68 total** | **0.12 total (-95.5%)** |
| `war-india-sparta-t142` | 100% | 100% | 0.43 (17.18 units lost) | **0.00 (6.62 units lost)** |
| `war-swiss-hold-biel` | 100% | 100% | 0.00 | 0.00 |
| `war-german-air-early` | 100% | 100% | 0.87 | 0.87 |

- `--brain hard+search` lab defense suite (7 scenarios × 16 runs): `58%` (4/7 parity) → **`96%`** (7/7 parity; `aztecs-hold-chalco-texcoco` `56% -> 75%`, `germany-defend-essen` `0% -> 100%`, `swiss-hold-biel` `25% -> 100%`, `swiss-hold-the-south` `25% -> 100%`).
- Offense checks (`war-golden-horde-thin`, `war-hollow-swiss-t76`, `war-mongol-rush`): zero regression (`0% / 25% / 0%` unchanged).
- Throughput: `1s` on both baseline and candidate (`100%` baseline throughput).
- Unit, integration, determinism, WASM, and pin checks:
  - `cargo test -p legatum-ai --release`: all 1,122 lib tests (including 7 new `defend_op::tests`) + all 31 integration test binaries passed (`0` failed; `ranged_garrison` 5/5 passed after gating the melee-capturer priority bonus on `capture_at_stake`).
  - `cargo test -p legatum-wasm --release`: all 149 lib + 55 integration tests passed (`0` failed).
  - `cargo test -p legatum-sim --release --test determinism`: 12/12 passed.
  - `cargo test -p legatum-sim --release --bin legatum-sim pinned`: 2/2 passed; Easy/Normal `default_ai_tapes` byte-identical (`16639271000105285493`, `6600005418703886323`, `3440990279385391656`); Hard-only `scripted_hard_city_fire_tape` repinned (`6627864493421328703 -> 11415153253159066953`).
