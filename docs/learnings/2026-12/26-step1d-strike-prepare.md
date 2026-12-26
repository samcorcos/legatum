# Hard AI Step 1d: Opt-in `Strike::Prepare` Timing-Attack Arm (`sp` / `strike_prepare=1`, 2026-12-26)

## Motivation (RFC #3236 Phase 1 Step 1d)

In the Phase 2 G2 counterfactual sweep (`op_opportunity_bench`), cold `Strike` (`buy: false`, declaring war immediately with whatever units are standing around) scored `-0.85 pp` on T40/T80 FFA windows, driven heavily by walled targets (`f_strike_walls = -165`) and full-HP cities (`f_strike_target_hp_pct = -152`). RFC #3236 Section 5 proposed testing **`Strike::Prepare` as a separate, cleanly ablatable arm**: before declaring war and assaulting a peace-time target, run a bounded peace-time preparation phase (up to 5 turns) to upgrade obsolete roster units at home, equip Siege / buy 1–2 missing melee or siege units within a bounded Gold floor, and stage the roster safely outside enemy borders before declaring.

## Design & Implementation (`crates/ai/src/strike_prepare.rs`)

- **Dedicated module + minimal opt-in hooks:** All preparation logic lives in `crates/ai/src/strike_prepare.rs` with small opt-in dispatch hooks in `operation.rs`, `diplomacy.rs`, `scripted.rs`, `campaign.rs`, `params.rs`, `search/mod.rs`, `military.rs`, and `lib.rs` (zero `crates/core` edits; Easy/Normal untouched).
- **100% bit-identical default:** Gated behind `DecisionParams::strike_prepare = 0` (range `0..=1`) and `SearchConfig::strike_prepare = false` (CLI flag `sp`, label `-sp`, Hard only). Shipped Hard (`strike_prepare == 0`) and Easy/Normal execute zero new code paths and preserve all pins byte-identically.
- **Lifecycle (`Phase::Prepare`):**
  1. **Bounded Gold floor & home upgrades:** `strike_prepare_reserve()` reserves only up to the actual roster upgrade + Siege + 1–2 buy bill (capped at 12 turns of gross income, floor 300), yields completely to `saving_for_goal()` (returns `0`), and `prepare_base_gold_floor()` preserves `ordinary_gold_reserve()`, `live_goal_floor()`, `deficit_reserve()`, and emergency home-defense Gold. Roster upgrades (`Order::UpgradeUnit` in own land, or returning 1–2 hexes to friendly territory when `>= 2` prep turns remain) and Siege equips (`Order::UpgradeSiege` against walled targets) are funded before fresh buys (capped at `PREPARE_MAX_BUYS = 2`, era-current units only).
  2. **Non-trespassing border staging:** While at Peace, `diplomacy.rs::plan_diplomacy` suppresses premature `DeclareWar` for the preparing target, and `execute_strike_prepare()` moves free roster units along explicit non-trespassing paths (`!owner.same_team(against)` and `passage_allowed`) onto safe ring 3–4 staging tiles outside enemy borders.
  3. **Clean launch or abort with cooldown:** Once healthy roster units clear the target defense/walls readiness threshold (at least 2 healthy units including melee, upgrades & affordable Siege finished, 2/3 staged within 4 hexes) or hit `prepare_until` (`5` turns, tightened to `3` if `walls_building`) with a viable force, `execute_strike_prepare()` transitions cleanly to `Phase::Strike`, declares war, and immediately advances staged units across the border via `attack_view()` on the surprise turn. If home becomes `endangered()` or a city is falling, target is reinforced/walled beyond reach, or prep times out without viable force, it aborts cleanly (`OperationOutcome::PlanEnded`) and sets `CampaignMemory::strike_prepare_cooldown_until` (`+8` turns) to prevent infinite restart loops.
  4. **Unwalled rush guard:** When the plan layer already selects a peace-time `Campaign` against an unwalled city with zero pending upgrades and `current_power >= threshold`, `maybe_start_strike_prepare()` does not delay the rush (avoiding giving the defender extra turns to complete Walls — learned directly from `war-sparta-walls` dropping `90% -> 0%` before this guard and recovering to `90% -> 90%` after).
  5. **Phase 2 harness integration:** `crates/sim/examples/op_opportunity_bench.rs` adds opt-in `--include-prepare-strike` (`CandidateSpec::PrepareStrike`, `op_kind = "prepare_strike"`, `Operation::new_prepare(...)`) so Phase 2 G2/G3 sweeps can benchmark `PrepareAndStrike` directly against `Continue` and cold `Strike`.

## Verification

### Targeted Timing-Push `war_suite` Comparison (32 runs per scenario)

**Plain Hard (`--brain hard`, `strike_prepare=0` vs `strike_prepare=1`):**

| Scenario | `sp=0` Goal | `sp=1` Goal | `sp=0` Med Turns | `sp=1` Med Turns | `sp=0` Units Lost | `sp=1` Units Lost |
|---|---:|---:|---:|---:|---:|---:|
| `mongols-turn-on-the-banker` (lab, walled Swiss Bern) | 0% | **75%** | — | **7** | 2.75 (0.25 cities) | **1.09** (**0.00** cities) |
| `war-sparta-walls` (unwalled Anvil/Keystone rush) | 90% | 90% | 11 | 11 | 0.00 | 0.00 |
| `war-hollow-swiss-t76` (already at war) | 18% | 18% | 13 | 13 | 0.50 | 0.50 |
| `war-mongol-rush` (T25 1-city rush) | 0% | 0% | — | — | 0.03 | 0.03 |
| `sparta-before-the-walls` (lab, T28) | 0% | 0% | — | — | 0.00 | 0.00 |

**Full Hard stack (`--brain search:k=0,jt,vf,wp` vs `search:k=0,jt,vf,wp,sp`):**
- `war-sparta-walls`: `78% -> 78%` (median 10t, `0.00` losses), `war-hollow-swiss-t76`: `18% -> 18%`, `war-mongol-rush`: `0% -> 0%`, `sparta-before-the-walls`: `0% -> 0%`.
- `mongols-turn-on-the-banker`: `0% -> 0%`, units lost `2.90 -> 1.93` (`-33%`), enemy units lost `7.21 -> 7.59` (`joint_tactics` engagement on the eastern Aztec front triggered `endangered()` on T137, cleanly exercising the home-danger abort + cooldown path).

### Tests, Pins & Gates
- `cargo fmt --all --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings).
- `cargo test -p legatum-ai --release`: PASS (`1,140` unit tests including 8 new full-pipeline `strike_prepare` tests + all integration suites).
- `cargo test -p legatum-sim --release --bin legatum-sim -- pinned`: PASS (`default_ai_tapes_are_pinned` + `scripted_hard_city_fire_tape_is_pinned` 100% untouched).
- `cargo test -p legatum-sim --release --test determinism`: PASS (`12/12` untouched).
- `op_opportunity_bench --self-test` + `--include-prepare-strike` smoke: PASS.
- `python3 tools/gates/check.py HEAD --base origin/master --checks-only --skip art`: PASS.
