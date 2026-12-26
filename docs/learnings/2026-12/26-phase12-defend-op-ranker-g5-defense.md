# Phase 1+2 Integration: `Defend` → `OperationAllocation` & `op_ranker` + G5 Defense Buy-vs-Upgrade Fix (`#3236`)

**Date:** 2026-12-26
**Branch:** `gemini/hard-ai-phase12-integration` (stacked on `#3301` / `a66be45f9`, `Refs #3236`)
**Scope:** Hard AI & sim benchmark tooling only (`crates/ai/`, `crates/sim/examples/g5_human_bench.rs`) — zero `crates/core` edits, Easy/Normal `default_ai_tapes` and `12/12` determinism fixtures unchanged.

## Problem

After `#3301` (`OperationKind::Defend` Step 1d), `#3280` (`OperationAllocation`), and `#3307` (`op_ranker.rs`) landed, three integration and defensive-economy gaps remained:

1. **Ranker & bench still launched legacy `Pin { PinMode::Hold }` for `CandidateFamily::Defend`:** `op_ranker.rs` (`CandidateSpec::Defend::to_operation`) could not launch `#3301`'s real `OperationKind::Defend` executor, lacked a shared viability predicate at candidate selection (risking commit-then-abort on damaged/war-neighbor cities with zero visible reachable foes and burning the 5-turn cooldown), and risked training/runtime skew between `op_opportunity_bench` and live `op_ranker`.
2. **Live `Defend` roster & production were not yet unified into `OperationAllocation`:** live `Defend` protected its city production via ad-hoc checks instead of registering `reserved_production_cities` and `protected_units` in the turn's `OperationAllocation`. Naive roster locking into `joint_tactics::fixed_units` was also tested and **proven harmful in 4,096 paired FFA games** (`51959429535` `-0.05 pp`, `51959432696` `+0.54 pp` vs `#3301 + jtd=2`'s `+2.05 pp`) because it froze defending units out of local tactical combat optimization (`TheaterKind::Defend`).
3. **G5 Defense buy-vs-upgrade misallocation (`defend_op.rs`):**
   - **Unwalled threatened cities:** spent scarce Gold on premature upgrades before buying an emergency defender.
   - **Walled garrisoned threatened cities:** bought redundant fresh un-upgraded units before upgrading existing frontline defenders, while ranged units with active shots could be upgraded mid-volley and `military_upgrade_hold` could zero the reserve.

## Changes

- **Real `OperationKind::Defend` in `op_ranker` & `op_opportunity_bench` (`crates/ai/src/op_ranker.rs`, `crates/ai/src/operation.rs`, `crates/ai/src/defend_op.rs`):**
  - `CandidateSpec::Defend::to_operation` materializes `OperationKind::Defend { city, reserve: 0 }` with `radius = DEFEND_AUTO_RADIUS` (`6`) and `dynamic_defend = true` so both `op_opportunity_bench` counterfactual rollouts and runtime `op_ranker` share the exact same dynamic lifecycle (threat-cleared release, half-HP pivot, capped roster).
  - Shared viability guards: `defend_has_viable_foes_view` filters `enumerate_candidates`, and runtime `start_ranked_operation` additionally vetoes `!self.defend_survives_review(*city, true)` (`gate = "defend_not_viable"`) so unreachable/empty cities never commit-then-abort or burn the 5-turn cooldown.
- **Live `Defend` wired into `OperationAllocation` with per-theater `joint_tactics` editability (`crates/ai/src/scripted.rs`, `crates/ai/src/search/joint_tactics.rs`):**
  - Registers active `Defend` roster units in `protected_units` (shielded from macro/civilian/retirement/expedition passes and `TheaterKind::Attack`) and registers the defended city in `reserved_production_cities`.
  - Keeps live `Defend` roster units editable by `joint_tactics` in `TheaterKind::Defend` and `TheaterKind::Field` (unless explicitly frozen in `brain.allocation.protected_units` or `always_fixed` such as `UpgradeUnit`/`FoundCity`).
- **G5 Defense Buy-vs-Upgrade Fix & surviving-order reserve accounting (`crates/ai/src/defend_op.rs`, `crates/ai/src/military.rs`, `crates/ai/src/production.rs`):**
  - Unified `defend_eligible_frontline_upgrades` (up to 3 frontline units within `DEFEND_RING_RADIUS + 1`, skipping ranged units with a worthwhile active shot, honoring explicit `Defend { reserve }` and `city_buy_savings`/`siege_savings`/`age_card_savings`, runway, and supply).
  - Walled garrisoned non-falling cities upgrade existing frontline defenders before buying redundant fresh units (while empty or garrison-losing walled cities buy/fill garrison first, and `military_upgrade_hold` preserves the Gold reserve). Unwalled threatened cities prioritize emergency defender buys and reserve Gold before upgrading.
  - Surviving-order spend derivation: `defend_reserve_initial` locks the reserve target once before `defend_city_buys`, while `defend_city_reserve_for` deducts surviving `BuyItem` orders in `defend_buy_cities` plus surviving `UpgradeUnit` orders in `defend_upgrade_units`, capped at `remaining_gold` — immune to `enforce_purchase_generation` mutations and guaranteed never to breach `OperationAllocation::gold_floor`.
- **G5 Bench Ranker Metadata (`crates/sim/examples/g5_human_bench.rs`):**
  - Added `--op-ranker-weights` and `--op-ranker-margin` CLI options, reported `OpRankerConfig::new` defaults (`op_turns = 24`, `cooldown = 5`) plus deterministic `op_ranker_weights_hash` and `op_ranker_score_unit` in JSON reports and Markdown `--diff` output (without rejecting ranker-off vs ranker-on comparisons), and added `--self-test` coverage.

## Benchmark Evidence

All measurements below were collected on pre-merge `21ecb3b2c` vs `91b14718d` / `a7a3dae0c` (prior to merging `#3301`'s Round 7 air-upgrade fix, the `3c7fa26a1` selection-veto delta, and the Keshig/Byzantium `defend_protected_gold_min` reserve guard; Hard-only `scripted_hard_city_fire_tape` refreshes `12796370634315224581 -> 14128923365938929079`, while Easy/Normal `default_ai_tapes` and `12/12` `determinism` pins remain unchanged):

- **`tools/sim/human_bench.py run --mode all` (`91b14718d` vs `21ecb3b2c`): `Gate: PASS`**
  - **Proxy-vs-Hard:** `16/16 -> 16/16` stops (`0/0` panics), VP holds broken `18.2% -> 29.6%`.
  - **Checkpoints:** `126/224 (56.2%) -> 128/224 (57.1%)` (`+0.9 pp`), `defense 99.0%` (`aztecs-hold-chalco-texcoco 93.8% -> 100.0%`, `war-sparta-next-door-t101 93.8% -> 100.0%`).
- **`g5_human_bench --mode defense` (88 paired games on private verified Rules-169 human-game positions, `91b14718d` vs `21ecb3b2c`):**
  - **Strike arm `def_lost20`:** `54.5% (24/44) -> 38.6% (17/44)` (**`+29.2%` relative rush-loss reduction**, 0 regressions across all 11 positions).
  - **`Def Surv@T500`:** `71.6% -> 76.1%` (`+4.5 pp`).
  - **Wartime Idle Settlers:** `9.28 -> 6.41` (statistically significant reduction).
  - **Known tradeoff:** `pos_05` (unwalled border city) Pin-arm `def_lost20` moved `0% -> 100%` (4/4), pulling pooled (Pin + Strike) `def_lost20` to `39 -> 32` (`+17.9%` relative reduction); recorded honestly for follow-up.
- **Paired 6p Hard FFA (`ai-bench.yml`, `a7a3dae0c` vs `21ecb3b2c`, 0 panics):**
  - **Fast Hard (`51965518747`, 2,048 games, `k=0,jt,vf,wp`):** `+0.78 pp` (`+5.0%` rel, flips `+218/-202`, `p = 0.4643` — neutral on wins, `-23` eliminations, `avg 1.4ms -> 1.4ms` 100% throughput).
  - **LiveTactical `jtd=2` (`51965522059`, 2,048 games):** **`+2.05 pp` (`+13.1%` rel, flips `+239/-197`, `p = 0.0495`, VP share `+0.27 pp`, `-17` eliminations)**.
  - **Negative ablation (locking `Defend` roster in `joint_tactics::fixed_units`, `d4688f63`):** `51959429535` (Fast Hard, 2,048g) `-0.05 pp` (`p = 1.0000`, VP `-0.36 pp`) and `51959432696` (`jtd=2`, 2,048g) `+0.54 pp` (`p = 0.6236`, VP `+0.23 pp`) — directly confirming that keeping live `Defend` roster units editable in `TheaterKind::Defend`/`Field` recovered `+0.83 to +1.51 pp`.
