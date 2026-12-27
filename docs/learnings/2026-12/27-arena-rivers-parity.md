# Arena River-Edge & `melee_city_trade` Physics Parity (`A2`, PR #3547)

**Date:** 2026-12-27  
**Issue / PR:** Refs #3526 / PR #3547 (`gemini/iter10-arena-rivers`, base `c48ef4dd7`, `RULES_VERSION = 178`, code SHA `d0422ddce`)  
**Scope:** Standalone rivers-only correctness fix in `crates/ai/src/search/joint_tactics.rs` (+ `crates/sim/tests/pins.json` Hard pin refresh). Zero `crates/core` edits, zero `RULES_VERSION` change, zero Pillage/Promote/Coast additions.

## Root Cause
`Arena::from_view` (`crates/ai/src/search/joint_tactics.rs`) copied terrain, owner, road, and improvement state from `PlayerView` tiles but omitted `tile.river`, unlike `determinize.rs:122`. As a result, `joint_tactics` arenas omitted both core's `+1` unbridged river-crossing movement cost (`crates/core/src/state.rs:1666`, waived only when both banks have roads) and core's `-20%` melee river-crossing strength penalty (`crates/core/src/combat.rs:259-275`, which still applies across bridged crossings and does not affect ranged shots). `melee_city_trade` also lacked the `-20%` penalty for adjacent river-crossing city assaults.

## Change
1. **`Arena::from_view`:** copies `tile.river = tv.river & 0x3f` for explored playable land tiles and strips river edge bits pointing off-window or into non-land tiles (unexplored/closed-neutral `Ocean` or water) so interior playable land pairs stay symmetric. Asserts `debug_assert_eq!(r0 & 1, 0)` to guard `Window::around`'s even-row odd-r direction invariance.
2. **`melee_city_trade`:** subtracts `u_str * RIVER_CROSSING_PENALTY_PERCENT / 100` (truncated base-strength penalty matching `river_crossing_penalty_rules`) iff `state.map.has_river_between(u.pos, city_pos)` (adjacent only; all 4 callers updated).
3. **`crates/sim/tests/pins.json`:** refreshes `scripted_hard_city_fire_tape` (`12058030654026847125 -> 3073382261538862624`, 160t `Fast Hard` / `jtd=0` shares `Arena::from_view`). `default_ai_tapes` (Easy/Normal) and all 12 determinism tests are unchanged.
4. **Known limits (explicitly out of scope for rivers-only correctness):**
   - Reach heuristics in `fast_tactical_orders_inner`, `fast_tactical_orders_state_v2`, `unit_portfolio`, and `squad_restarts` still use hex `distance <= moves` (as for rough terrain).
   - 2-hex melee charges do not pre-estimate the final adjacent river edge before core resolution.
   - Unit-vs-unit heuristic odds checks in `fast_tactical_orders_inner` and `fast_tactical_orders_state_v2` (e.g., `atk_str` and `rem_hp` spillover) do not subtract the river penalty; rollout resolution itself resolves all fights through `crates/core` with full river rules.

## Verification (All Measured on Benchmarked Code SHA `d0422ddce` vs `c48ef4dd7`)
- **6 new unit tests in `crates/ai/src/search/joint_tactics.rs`:** crossing vs same-bank control, road on 1 side only, roads on both sides (bridge waives `+1` move cost, keeps `-20%` melee penalty), ranged attack across river, fog/closed-neutral/window-edge safety, and odd starting row odd-r direction preservation (`64/64` `joint_tactics`, `12/12` `determinism`, `9/9` tapes).
- **Step 0B River Damage MAE (`24` games, `8,378` theaters):** `15.09%` of theaters changed orders (`18.04%` of river theaters); **`0/1,373` (`100.00%` bit-identical) on zero-river arenas**; one-turn river-crossing melee damage MAE across `255` matchups dropped **`5.178 HP -> 0.775 HP` (`-85.04%`)** (defender `4.910 -> 0.847`, retaliation `5.447 -> 0.702`).
- **Step 0C `N=288` Focal-Only Live-vs-Live `deals: true` Harm Screen (`192×6p` `952001..952192` + `96×8p` `962001..962096`, `12+5t`, `4/4` bit-exact parity):**
  - Pooled: **`ΔNetRet5 = +15 [+3.47, +26.53]`** (`p ≈ 0.011`, `Fav/Unfav = 23/9`, `DropTop1 = +13`, `ΔEnemyCap +5`, `ΔHomeLost -10`, `ΔCapLost 0`, `ΔEndCities +31`, `ΔMilLost -17`, `ΔInvalid -2`, focal p95 `39.3 -> 37.8 ms`).
  - 6p (`192`): `+8 [-2.02, +18.02]` (`15/8`, `ΔHomeLost -6`). 8p (`96`): `+7 [+1.19, +12.81]` (`8/1`, `ΔHomeLost -4`).
- **Hosted `ai-bench.yml` (`5,760` paired games, `live` vs `live`, `deals: false`, `0` panics; note both focal `live` and `Fast Hard` rivals run the candidate binary):**
  - 6p Block 1 (`52151107922`, `710001..712048`, `2,048`g): `447 -> 434/2048` (`-0.63 pp`, `+232/-245`, `p=0.5827`), VP share `+0.07 pp`, Rank `3.15 -> 3.15`, Elims `493 -> 455` (`-38`), turn `5.5 -> 5.6 ms` (p95 `27 -> 27 ms`).
  - 6p Block 2 (`52151111985`, `720001..722048`, `2,048`g): `438 -> 466/2048` (`+1.37 pp`, `+245/-217`, `p=0.2090`), VP share `+0.63 pp`, Rank `3.21 -> 3.14`, Elims `496 -> 476` (`-20`), turn `5.2 -> 5.5 ms` (p95 `25 -> 27 ms`).
  - Pooled 6p (`4,096`g): `885 -> 900/4096` (`+0.37 pp`, `+477/-462`, 95% CI `[-1.10, +1.83] pp`, exact `p=0.6478`), VP share `+0.35 pp`, Elims `989 -> 931` (`-58`).
  - 8p (`52151115838`, `730001..731664`, `1,664`g `--all-factions`): `290 -> 280/1664` (`-0.60 pp`, `+163/-173`, 95% CI `[-2.76, +1.56] pp`, exact `p=0.6235`), VP share `-0.04 pp`, Rank `4.01 -> 3.98`, Elims `382 -> 393` (`+11`), turn `5.1 -> 5.1 ms` (p95 `25 -> 25 ms`, max `569 -> 457 ms`).
  - Pooled All (`5,760`g): `1,175 -> 1,180/5760` (**`+0.09 pp`**, `+640/-635`, **95% CI `[-1.13, +1.30] pp`** > `-1.5 pp` correctness lower-bound bar, exact `p=0.9108`), Elims **`1,371 -> 1,324` (`-47`)**.
- **Paired `tools/sim/human_bench.py` (`c48ef4dd7` vs `d0422ddce`):** **`Gate: PASS`** (`Proxy 16/16`, survival `25.0% -> 18.8%`, `0` panics; `Checkpoints 126/224 -> 126/224`, `+0/-0`; `Replay +0.0` across all 35 rows).
- **G4 Projected WASM Latency (`live_latency_bench --search live --all-ai-seats`, `deals: true`, same-host `c48ef4dd7` vs `d0422ddce`):** **PASS** (6p overall proj WASM p95 `673.0 -> 424.0 ms`, late `910.8 -> 510.9 ms`; 8p overall `525.3 -> 496.4 ms`, late `577.3 -> 594.3 ms`, all well under `2,000 ms`).
