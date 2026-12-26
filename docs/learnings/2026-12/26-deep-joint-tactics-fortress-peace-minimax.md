# Deep `joint_tactics` (`jtd=2`/`jtd=3`): Undamaged Walled-Fortress Bias, Peace-Turn Guard & Minimax Safe Fallback

**Date:** 2026-12-26  
**Refs:** #3236, PR #3317, PR #3321

## Problem
Both `jtd=2` (`+3.125 pp`, `p = 0.000013`, 4,096g 6p) and `jtd=3` (`+2.56 pp`, `p = 0.00037`, 4,096g 6p; `100.0%` across all 6 `defense` checkpoints) failed `tools/sim/human_bench.py --mode all` on a single checkpoint out of 14: `war-sparta-next-door-t101` (`93.8%` `15/16` under `jtd=0` vs `12.5%` `2/16` under `jtd=2` and `25.0%` `4/16` under `jtd=3`).

Per-seat isolation revealed that `legatum-sim scenario` (`SeatBrain`) runs Sparta (`P2`) on plain `ScriptedBrain`, while the other 4 seats run `SearchBrain(experimental_full())`. Giving `jtd=2`/`jtd=3` **only to `P4` (Mongols)** reproduced the entire collapse (`15/16 -> 3/16` for `jtd=2`, `15/16 -> 4/16` for `jtd=3`), whereas `P0`/`P1`/`P2`/`P3` alone all stayed at `14–15/16`. Turn-by-turn tracing of `P4` on T105–T110 exposed three general tactical defects in deep `joint_tactics` (`profile.deep`, `jtd >= 1`):

1. **Undamaged walled-fortress suicide bias (T105 `P4` at Spartan `Therapne#9`, 200 HP + 250 walls, zero nearby Mongol ranged/siege):**
   - `fast_tactical_orders_inner` (deep) and `fast_tactical_orders_state_v2` blindly marched melee units into bombardment range of an uncrackable 450-eff-HP walled fortress during Turn 2..4 continuations (`hard_sc = -753`), while `score_arena` awarded fake `siege_ring * 15` (+45) and `progress * 4` bonuses even when `Therapne` took **0 HP / 0 wall damage**. Both `jtd=2` and `jtd=3` overrode Hard's disengagement (`MoveUnit(27,15)` / `SkipUnit`) for `+31` fake points (`-753 -> -722`), feeding Mongol Phalangite `#60` and Spearman `#15` into `Therapne`'s kill zone and delaying Mongol-Sparta peace from T107 to T109/T112 so Sparta fought Mongols/Byzantium over Shangdu instead of invading Athens on T111.
2. **Launching city-assault rollouts on a Peace-proposal turn (T107 `P4`):**
   - On the exact turn `P4`'s macro planner proposed `TreatyKind::Peace` to Sparta, `jtd=2` adopted `jt:attack:all_in_storm*` (`mean = +163`) from a 4-turn `legacy_all_war` rollout that contradicted our own diplomatic Peace order and lost 2 Mongol units against `Therapne`'s walls.
3. **Search/gate mismatch discarding valid defensive gains (T109–T110 `P4` / `P1`):**
   - Stage 2 coordinate descent optimizes `mean` (`jtd=2`) or `(3 * mean + worst) / 4` (`jtd=3`) without remembering Stage-3-confirmable candidates, so greedy steps onto high-variance lines — or strict minimax upgrades like `T109 P4` `hard=[2050, 599, 556, 450] -> best=[1292, 2148, 640, 1729]` (`mean +538`, `worst +190`) — failed Stage 3's fixed `-MAX_FOE_MODE_DROP` (`-60`) per-mode cap and fell all the way back to `hard`.

## Design (Strictly Gated on `profile.deep`; `jtd=0` 100% Bit-Identical)
1. **Live-siege gating on uncrackable full-HP walled fortresses:**
   - `fast_tactical_orders_inner` (deep) & `fast_tactical_orders_state_v2`: melee continuation advances toward an enemy city only when `city_assaultable` (unwalled, `hp < CITY_HP`, pre-damaged walls `walls_damage > 0`, active ranged/siege chipping or within `range + 2`, or crackable melee mass), falling back to exposed field foes otherwise.
   - `score_arena` (`profile.deep`, `TheaterKind::Attack`): gate `siege_ring * 15` and `progress * 4` on `siege_live` (`walls_breached || walls_delta >= 25 || hp_delta >= 20 || c.hp < CITY_HP || c.walls_hp() == 0 || c.walls_damage > 0`).
2. **Peace-turn `Attack` guard inside `find_theaters`:**
   - Compute `peace_teams_for_turn` (teams we propose or accept `TreatyKind::Peace` with this turn; empty when `!profile.deep`) and pass it into `find_theaters` so Peace-team cities are excluded *before* Field-clash deduplication, `max_theaters` capping, and unit assignment. Nearby Field clashes and theaters against other at-war rivals remain intact.
3. **Zero-overhead `SafeCandidateTracker` + strict `minimax_upgrade`:**
   - `Rollouts::eval_modes` records per-mode scores during Stage 1/2/2b with zero extra rollouts; if the top raw candidate fails Stage 3, `SafeCandidateTracker::resolve` falls back to confirming the highest-scoring Stage-3-confirmable candidate found during search.
   - `confirm_adoption_v2` and `confirm_adoption_deep_modes` accept strict minimax upgrades (`mean_d >= MIN_GAIN`, `regressing <= max_regressing`, `worst_best >= worst_hard + 100`, plus `risk_best > risk_hard` for `v2`). This intentionally trades a higher peak single-mode score (dropping by more than `MAX_FOE_MODE_DROP`) in exchange for lifting the worst-case floor by `>= +100`, while continuing to reject worst-case collapses and brittle 1-mode spikes.

## Verification
- **Unit & invariant suites:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p legatum-ai --release` (including non-vacuous regression tests for uncrackable walled fortresses, `score_arena` `siege_live` with `walls_damage == 0` vs `> 0`, Peace-turn `Attack` exclusion preserving nearby Field clashes and second-rival theater slots, `SafeCandidateTracker` Stage 3 fallback, and `minimax_upgrade` acceptance vs worst-case collapse / brittle spike rejection), `determinism` (12/12), `pinned` (2/2, 0 drift on `jtd=0`), `current_browser_fixtures`, and `tools/gates/check.py` all PASS.
- **Full `tools/sim/human_bench.py run --mode all` (paired against same-tree `jtd=0`):**
  - `jtd=3`: **`Gate: PASS`** (`war-sparta-next-door-t101` `25.0% -> 93.8%` `15/16` = exact parity with `jtd=0`, `defense` `99.0% -> 100.0%` `96/96`, `timing_push` `0.0% -> 1.6%` (`war-hollow-swiss-t76` `0.0% -> 6.2%`), `held_out` `32/48 -> 32/48`, pooled checkpoints `126/224 (56.2%) -> 128/224 (57.1%)` `+0.9 pp` with zero negative checkpoint deltas, Proxy-vs-Hard `16/16`, Replay `0.0` drift).
  - `jtd=2`: **`Gate: PASS`** (`war-sparta-next-door-t101` `12.5% -> 93.8%` `15/16` = exact parity with `jtd=0`, `defense` `99.0% -> 99.0%`, pooled checkpoints `126/224 (56.2%) -> 126/224 (56.2%)` `+0.0 pp`, Proxy-vs-Hard `16/16` with Proxy survival `18.8% -> 12.5%`, Replay `0.0` drift).
- **Paired 2,048-game 6p full-roster `ai-bench.yml` (measured on Round 1 commit `bf5792de` vs `master a7a3dae0`, `k=0,jt,vf,wp`):**
  - `jtd=3` (`51959069519`, seeds `79001..81048`): **`370/2048 (18.07%) -> 410/2048 (20.02%)`** (**`+1.95 pp`**, `+10.8% rel`, McNemar `+233/-193`, `p = 0.0587`), VP share `+0.59 pp`, avg rank `3.28 -> 3.22`, eliminations `404 -> 387` (`-17`), turn time avg `5.8 ms` / p95 `28 ms`, 0 panics.
  - `jtd=2` (`51959073032`, seeds `85001..87048`): **`338/2048 (16.50%) -> 363/2048 (17.72%)`** (**`+1.22 pp`**, `+7.4% rel`, McNemar `+213/-188`, `p = 0.2307`), VP share `+0.76 pp`, avg rank `3.34 -> 3.23`, eliminations `449 -> 410` (`-39`), turn time avg `3.0 ms` / p95 `13 ms`, 0 panics.
