# Hard AI Step 1d: Opt-in `Strike::Prepare` Timing-Attack Arm (`sp` / `strike_prepare=1`, 2026-12-26)

## Motivation (RFC #3236 Phase 1 Step 1d)

In the Phase 2 G2 counterfactual sweep (`op_opportunity_bench`), cold `Strike` (`buy: false`, declaring war immediately with whatever units are standing around) scored `-0.85 pp` on T40/T80 FFA windows, driven heavily by walled targets (`f_strike_walls = -165`) and full-HP cities (`f_strike_target_hp_pct = -152`). RFC #3236 Section 5 proposed testing **`Strike::Prepare` as a separate, cleanly ablatable arm**: before declaring war and assaulting a peace-time target, run a bounded peace-time preparation phase (up to 5 turns) to upgrade obsolete roster units at home, equip Siege / buy 1–2 missing melee or siege units within a bounded Gold floor, and stage the roster safely outside enemy borders before declaring.

## Design & Implementation (`crates/ai/src/strike_prepare.rs`)

- **Dedicated module + minimal opt-in hooks:** All preparation logic lives in `crates/ai/src/strike_prepare.rs` with small opt-in dispatch hooks in `operation.rs`, `diplomacy.rs`, `scripted.rs`, `search/win_plan.rs`, `campaign.rs`, `params.rs`, `search/mod.rs`, `military.rs`, and `lib.rs` (zero `crates/core` edits; Easy/Normal untouched).
- **100% bit-identical default:** Gated behind `DecisionParams::strike_prepare = 0` (range `0..=1`) and `SearchConfig::strike_prepare = false` (CLI flag `sp`, label `-sp`, Hard only). Shipped Hard (`strike_prepare == 0`) and Easy/Normal incur zero decision change (only negligible boolean-guard checks when `sp` is off) and preserve all pins byte-identically.
- **Lifecycle (`Phase::Prepare`):**
  1. **Bounded Gold floor & home upgrades:** `strike_prepare_reserve()` reserves only up to the actual roster upgrade + Siege + 1–2 buy bill (capped at 12 turns of gross income, floor 300), yields completely to `saving_for_goal()` (returns `0`), and `prepare_base_gold_floor()` preserves `ordinary_gold_reserve()`, `live_goal_floor()`, `deficit_reserve()`, and emergency home-defense Gold. Both Trigger 1 and Trigger 2 guard against `saving_for_goal()` and active own `victory_hold`. Roster upgrades (`Order::UpgradeUnit` in own land, or returning 1–2 hexes to friendly territory when `>= 2` prep turns remain) and Siege equips (`Order::UpgradeSiege` against walled targets) are funded before fresh buys (capped at `PREPARE_MAX_BUYS = 2` during Prepare, era-current units only). Post-launch `Prepare`-originated `buy: true` strikes also remain bounded (`strike_prepare_post_launch_reserve` / `strike_prepare_post_launch_buys`: at most 1 era-current reinforcement per turn, `PREPARE_TOTAL_MAX_BUYS = 4` total, strictly above `prepare_base_gold_floor()`). While `Phase::Prepare` is active, `strike_prepare_win_plan_reserve()` threads Prepare's staged Gold floor into `win_plan::refine_turn_with_ops` so Layer 1 surplus spending cannot spend Prepare's staged Gold down to 80–220g.
  2. **Non-trespassing border staging:** While at Peace, `diplomacy.rs::plan_diplomacy` suppresses premature `DeclareWar` for the preparing target, and `execute_strike_prepare()` moves free roster units along explicit non-trespassing paths (`!owner.same_team(against)` and `passage_allowed`) onto safe ring 3–4 staging tiles outside enemy borders.
  3. **Clean launch, `win_plan` coherence & abort guard with full terminal cooldown:** Once healthy roster units clear the target defense/walls readiness threshold (at least 2 healthy units including melee, upgrades & affordable Siege finished, 2/3 staged within 4 hexes) or hit `prepare_until` (`5` turns, tightened to `3` if `walls_building`) with a viable force, `execute_strike_prepare()` transitions cleanly to `Phase::Strike`, declares war, and immediately advances staged units across the border via `attack_view()` on the surprise turn. `scripted.rs` passes `committed_strike_war` for active `from_prepare()` post-Prepare strikes into `win_plan::refine_turn_with_ops` so `win_plan::refine_diplomacy` never strips a committed launch `DeclareWar` and desyncs `Phase::Strike` at peace. If home becomes `endangered()` or a city is falling, target is reinforced/walled beyond reach, or prep times out without viable force, `abort_strike_prepare()` records `CampaignMemory::strike_prepare_aborted_target` to suppress voluntary `DeclareWar` on that team in `diplomacy.rs` during the cooldown/home-danger window (never blocking stopping a rival victory hold), and `operation.rs::end_operation()` sets `CampaignMemory::strike_prepare_cooldown_until` (`+8` turns) on **every** terminal outcome of a `Prepare`-originated operation (`Expired`, `Peace`, `Captured`, `RosterLost`, `TargetTaken`, `TargetGone`, `DeclarationBlocked`, `PlanEnded`).
  4. **Unwalled rush guard:** When the plan layer already selects a peace-time `Campaign` against an unwalled city with zero pending upgrades and `current_power >= threshold`, `maybe_start_strike_prepare()` does not delay the rush (avoiding giving the defender extra turns to complete Walls — learned directly from `war-sparta-walls` dropping `90% -> 0%` before this guard and recovering to `90% -> 90%` after).
  5. **Phase 2 harness integration (`op_opportunity_bench`):** `crates/sim/examples/op_opportunity_bench.rs` adds opt-in `--include-prepare-strike` (`CandidateSpec::PrepareStrike`, `op_kind = "prepare_strike"`, `Operation::new_prepare(...)`) so Phase 2 G2/G3 sweeps can benchmark `PrepareAndStrike` directly. **Comparison note:** `PrepareStrike` sets `buy: true` (bounded by the Prepare Gold floor), so always pair `--include-prepare-strike` with `--include-buy-strike` when isolating Prepare buildup vs cold bought `Strike`; comparing `PrepareStrike` directly against default `buy: false` cold `Strike` confounds buildup with purchasing.

## Verification & Honest Attributed Telemetry

### Targeted Timing-Push `war_suite` Comparison (32 runs per scenario, post-review fixes)

An earlier pre-review draft had two bugs caught by peer review: (1) aborting `Prepare` for `endangered()` before `plan_diplomacy()` allowed ordinary diplomacy to immediately declare war on Switzerland in `mongols-turn-on-the-banker` (producing a spurious `0% -> 75%` win-rate jump on plain Hard from an unintended war leak), and (2) `win_plan::refine_diplomacy` stripped `DeclareWar` on Prepare launch turns when ring 1–2 moves did not attack an enemy tile directly. After fixing both bugs and re-measuring with exact event instrumentation (`start`, `launch`, `abort` by reason, `win_plan_exempt`, `win_plan_veto`):

**Plain Hard (`--brain hard`, `strike_prepare=0` vs `strike_prepare=1`, 32 runs each):**

| Scenario | `sp=0` Goal | `sp=1` Goal | `sp=0` Units / Cities Lost | `sp=1` Units / Cities Lost | `sp=1` Prepare Starts / Launches / Aborts (by reason) |
|---|---:|---:|---:|---:|---|
| `mongols-turn-on-the-banker` (lab) | 0% (32/32 decl) | 0% (2/32 decl) | 3.46 / 0.31 | 3.31 / **0.00** | 41 starts (Trigger 2), 0 launches, 35 aborts (`endangered`) |
| `war-sparta-walls` | 90% (11t) | 90% (11t) | 0.00 / 0.00 | 0.00 / 0.00 | 0 starts (unwalled rush guard) |
| `war-hollow-swiss-t76` | 18% (13t) | 18% (13t) | 0.53 / 0.00 | 0.53 / 0.00 | 0 starts (already at war) |
| `war-mongol-rush` | 0% | 0% | 0.03 / 0.00 | 0.03 / 0.00 | 1 start, 0 launches, 0 aborts |
| `sparta-before-the-walls` (lab) | 0% | 0% | 0.00 / 0.00 | 0.00 / 0.00 | 0 starts |

**Full Hard stack (`--brain search:k=0,jt,vf,wp` vs `search:k=0,jt,vf,wp,sp`, 32 runs each):**

| Scenario | `sp=0` Goal | `sp=1` Goal | `sp=0` Units / Cities Lost | `sp=1` Units / Cities Lost | `sp=1` Prepare Starts / Launches / Aborts / `win_plan` Vetoes |
|---|---:|---:|---:|---:|---|
| `mongols-turn-on-the-banker` (lab) | 0% (22/32 decl) | 0% (1/32 decl) | 2.90 / 0.06 (5.93 foe) | **1.31** / **0.00** (6.65 foe) | 60 starts (Trigger 2), 0 launches, 36 aborts (`endangered`), 0 `win_plan` vetoes |
| `war-sparta-walls` | 78% (10t) | 78% (10t) | 0.00 / 0.00 | 0.00 / 0.00 | 0 starts, 0 `win_plan` vetoes |
| `war-hollow-swiss-t76` | 18% (13t) | 18% (13t) | 0.37 / 0.00 | 0.37 / 0.00 | 0 starts, 0 `win_plan` vetoes |
| `war-mongol-rush` | 0% | 0% | 0.06 / 0.00 | 0.06 / 0.00 | 1 start, 0 launches, 0 aborts, 0 `win_plan` vetoes |
| `sparta-before-the-walls` (lab) | 0% | 0% | 0.00 / 0.00 | 0.00 / 0.00 | 0 starts, 0 `win_plan` vetoes |

**Broader `scenarios/lab` sweep (all lab scenarios, 16 runs each, diagnostic):**
- Plain Hard (`sp=1`): `311` Prepare starts, `162` Prepare -> Strike launches, `97` aborts (`96` `endangered`, `1` `reinforced_beyond_reach`).
- Full Hard stack (`search:k=0,jt,vf,wp,sp`): `376` Prepare starts, `150` Prepare -> Strike launches, `120` aborts (`120` `endangered`), **`164` `win_plan` launch exemptions** (confirming the `win_plan` exemption actively prevents peace-state desyncs in live search play), `5` `win_plan` vetoes on non-Prepare wars.
- Results across the full lab sweep are mixed (e.g., `mongols-wide-india` `12% -> 18%` and `india-finish-early-tanks` `0% -> 6%` on `search+sp`, while `mongols-ride-to-dyrrachium` moved `100% -> 81%` and Trigger 2 increased casualties on `india-no-niter`/`mongols-eight-points`/`swiss-strongbox`). This PR makes **no live win-rate gain claim**; `Strike::Prepare` ships strictly **opt-in (`sp=off` by default)** as a clean, bug-free ablatable arm for Phase 2 `op_opportunity_bench` counterfactual evaluation and `ai-bench.yml` testing.

### Tests, Pins & Gates
- `cargo fmt --all --check`: PASS.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (0 warnings).
- `cargo test -p legatum-ai --release`: PASS (`1,153` passed, `2` ignored in unit tests — including `13` `strike_prepare` tests covering abort-guard control vs guarded, `SearchBrain` `win_plan` launch preservation, all post-launch terminal cooldowns, `saving_for_goal()` + bounded post-launch Gold floor, and `win_plan` Prepare reserve preservation — plus all integration suites).
- `cargo test -p legatum-sim --release --bin legatum-sim -- pinned`: PASS (`default_ai_tapes_are_pinned` + `scripted_hard_city_fire_tape_is_pinned` 100% untouched; `git diff origin/master -- crates/sim/tests/pins.json` empty).
- `cargo test -p legatum-sim --release --test determinism`: PASS (`12/12` untouched).
- `op_opportunity_bench --self-test`: PASS.
- `python3 tools/gates/check.py HEAD --base origin/master --checks-only --skip art`: PASS.
