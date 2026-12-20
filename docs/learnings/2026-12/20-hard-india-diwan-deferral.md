# Hard India — Defer Imperial Diwan Rush Until Economy & Science Mature (`india_diwan_defer_turn = 120`)

- **Date:** 2026-12-20
- **Issue / PR:** #2276 / PR #2278
- **Branch:** `gemini/ratchet-india-2276`
- **Baseline:** `master` `7104773c52986e0c84eddf9bdd5d8e48d8ba55d5`
- **Candidate:** `83960e05c4b2919ea66aaa5c8cec83f4d4d15460` (and behavior-identical formatting compaction on final PR head)
- **Scope:** Hard India only (`crates/ai/src/params.rs`, `crates/ai/src/production.rs`, `crates/ai/src/victory/goals.rs`, `crates/ai/src/victory/goals_tests.rs`). Zero `crates/core` edits; Easy/Normal and non-India lobbies unchanged.

## Diagnosis

In the 2,048-game 6-player Hard census on `master 7104773c5`, India sat second-to-last at `13.2%` (`126/953`). Shard telemetry showed a clear mid-game stall:
- India ranked `#2` in Science at Turn 100 (`36.8`) and completed `ImperialDiwan` in `87.5%` of games at median **Turn 131** (earliest in the entire roster—54 turns earlier than `#1` Byzantium's `WallsOfConstantinople` at Turn 185).
- Committing Revenue Offices and the 600-Production `ImperialDiwan` at Turn 55–60 drained mid-game growth and economy: by Turn 200 India's Science fell to `77.5` (vs `90–98` for top rivals), it lost its Diwan city in over one-third of games, and it finished dead last among walled factions on all four paid Era Objective cards (`3.05` vs `3.60–4.12`).

## Change

Added dedicated `DecisionParams::india_diwan_defer_turn` (default `0`, Hard India `120` in `BUILTIN_HARD_FACTION_DECISIONS`):
1. `crates/ai/src/victory/goals.rs::diwan_steps`: defer Diwan goal routing until `turn >= india_diwan_defer_turn.max(55)` (Turn 120 on Hard India).
2. `crates/ai/src/production.rs`: defer `india_office_goal_value` / `india_last_office_value` bonus until `turn >= india_diwan_defer_turn.max(60)` (Turn 120 on Hard India), and defer slow (`opt.turns > 14`) `ImperialDiwan` builds until `turn >= india_diwan_defer_turn + 30` (Turn 150 on Hard India).
3. Compacted nearby `Market` / `ImperialDiwan` scoring expressions in `crates/ai/src/production.rs` to stay strictly `<= 0` net production lines in `crates/ai/` (#1160 budget).

## Verification

### 512-game 6-player Hard FFA screen (`ai-bench.yml`)
- Run `50624286029` (`0fbbb781c` vs `7104773c5`, `include_faction=india`, seeds `1100001..1100512`, `0/0` panics):
  - **India:** `74/512 (14.5%) -> 81/512 (15.8%)` (**`+1.4 pp`**, flips `+49/-42`, `VP Share Δ +0.31 pp`).
  - Median Diwan completion shifted from Turn `133 -> 160`, final Pop rose `69.5 -> 71.1`, total cities lost fell `6.24 -> 5.97`.

### Pre-declared untouched 2,048-game 6-player Hard FFA held-out (`ai-bench.yml`)
- **Bank A** (run `50626540636`, `83960e05c` vs `7104773c5`, `include_faction=india`, seeds `1210001..1211024`, `0/0` panics):
  - **India:** `142/1,024 (13.9%) -> 151/1,024 (14.7%)` (**`+0.9 pp`**, flips `+79/-70`, `VP Share Δ +0.83 pp`).
- **Bank B** (run `50626543413`, `83960e05c` vs `7104773c5`, `include_faction=india`, seeds `1211025..1212048`, `0/0` panics):
  - **India:** `146/1,024 (14.3%) -> 157/1,024 (15.3%)` (**`+1.1 pp`**, flips `+94/-83`, `VP Share Δ +0.65 pp`).
- **Pooled 2,048 untouched held-out games:**
  - **India:** **`288/2,048 (14.06%) -> 308/2,048 (15.04%)` (`+0.98 pp`, flips `+173/-153`, positive on both banks, mean `VP Share Δ +0.74 pp`)**.

### Unified 3-part `tools/sim/human_bench.py` (`7104773c5` vs `83960e05c`)
- **`Gate: PASS`**
  - **Proxy-vs-Hard:** `16/16 (100.0%) -> 16/16 (100.0%)` Hard stop rate, `0/16` Proxy wins, Proxy survival down `12.5% -> 6.2%`, `0/0` panics.
  - **Checkpoints (14 scenarios, 224 runs):** `114/224 (50.9%) -> 114/224 (50.9%)` (`+0.0 pp`, `+0/-0`, `held_out` `31/48 -> 31/48`).
  - **Recorded human replays (256 pooled runs):** pooled `hybrid` `0.0% / 30.9%`, `storm` `64.8% / 33.6%`, `race cities` `5.3 -> 5.3` (`held_out` `5.8 -> 5.8`, `0` regressions).

### Determinism & Hygiene
- `12/12` `cargo test --release -p legatum-sim --test determinism` and Easy/Normal `default_ai_tapes_are_pinned` pass unchanged; Hard-only `scripted_hard_city_fire_tape` refreshed in `crates/sim/tests/pins.json` (`6532560586830812090 -> 3675725399210981143`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --release -p legatum-ai --lib` pass.
