# Hard AI Iteration 3 — Arm 3 (`jtw`): Wave-2 `d=4..5` Attack Theater Handoff

**Date:** 2026-12-27  
**Refs:** #3354

## Empirical Opportunity Census (Step 0)
Before designing Iteration 3, an offline Step 0 census on `100` 6p + `16` 8p `jtd=3 + jta` games measured free reinforcement availability around active `Attack` theaters from `PlayerView`:
- **`50.2%` of 6p (`47.7%` of 8p) `Attack` theaters** had `>= 1` free, unassigned, non-pinned friendly combat unit sitting at `d = 4..=5` outside the theater (`21.3%` in 6p / `18.6%` in 8p had `>= 2`).
- **`84.5%`** of those free reinforcement units sat at **`d = 5`** — already strictly inside `jtd >= 1`'s `arena_window = 6`, meaning `Arena::from_view` already included their tiles and units in the local arena without expanding window size.

## Design (`jtw`, strictly opt-in behind `SearchConfig::joint_tactics_wave2`)
- **Zero drift when off:** Strictly opt-in (`default = false`, parsed via `jtw` in `SearchConfig::parse`, requires `jt` and `jtd >= 1`, rejects `=value`, reset to `false` in `RolloutContinuation::continuation_search_config`, appended as `-jtw` in `SearchConfig::label()`). `~153` added production lines (`~139` non-blank/comment) across `crates/ai/src/search/mod.rs` and `crates/ai/src/search/joint_tactics.rs`, zero `crates/core` edits, `jtw == false` 100% bit-identical to `origin/master` with zero pin drift.
- **Wave-2 `d=4..5` recruitment into existing `Attack` theaters (`find_theaters`):** Runs strictly *after* primary unit assignment, sorting, truncation, and `theaters.retain(...)` — never spawning new idle `Attack` theaters and never altering `Defend` or `Field` theater formation. Collects free, unassigned, non-pinned friendly combat units (excluding civilians/Settlers/Scouts/aircraft, units already assigned to any theater, units within `ENGAGE_DIST` of any surviving theater, and garrisons in threatened or occupation-locked own cities) at `d <= WAVE2_DIST` (`5`) and strictly inside `Window::around(t.center, profile.arena_window, ...)`, assigning each to its closest eligible `TheaterKind::Attack` theater. Sorts deterministically by `(distance, Reverse(strength.max(ranged)), unit_id)` (`d = 4` before `d = 5`) and appends up to `min(max_theater_units - t.units.len(), MAX_WAVE2_UNITS = 4)` units per theater so Stage 2 coordinate descent stays fast for Gate G4 while preserving primary frontline units in leading indices.
- **Staging moves & restarts:**
  - `unit_portfolio`: when `profile.wave2 && theater.kind == TheaterKind::Attack && cur_dist > ENGAGE_DIST`, offers at most one alternate non-colliding advance lane (`adv2`) toward `center_arena` (for both primary `d = 4` units and Wave-2 `d = 5` recruits) so converging reinforcements do not stall on a single choke hex during Stage 2 descent.
  - `squad_restarts`: under `profile.wave2`, advances healthy out-of-range ranged/siege units (primary or Wave-2) toward `c.pos` into unclaimed hexes in `surround_breach` (fallback when `best_ranged_fire_hex` is `None`) and `combined_siege`.

## Paired `ai-bench.yml` Results (`7d7282318b30`, pre-`origin/master` merge)
Measured on `7d7282318b30` (`k=0,jt,jtd=3,jta,jtw,vf,wp` vs `k=0,jt,jtd=3,jta,vf,wp`, `0` panics across `7,808` paired games, prior to merging `origin/master` `6ebd9f16d`). **Screen Block 1** selected `jtw` and is reported separately from **fresh confirmation Blocks 2–3 and 8p**:

| Role / Block | Run ID | Games & Seeds | Wins | Win Δ (Rel) | Flips | Exact Two-Sided McNemar `p` | VP Share Δ | Avg Rank | Eliminations | Turn Avg (Max) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **6p Fresh Confirm (Blocks 2 + 3)** | `52036868308` + `52036871722` | **4,096** | **`967 → 1,014`** (`23.61% → 24.76%`) | **`+1.15 pp` (`+4.9%`)** | **`+456/-409`** | **`0.118`** (95% CI `[-0.26, +2.55]`) | **`+0.28 pp`** | **`3.09 → 3.04`** | **`772 → 762` (`-10`)** | — |
| 6p Block 2 (fresh) | `52036868308` | 2,048 (`360001..362048`) | `466 → 494` | `+1.37 pp` (`+6.0%`) | `+218/-190` | `0.1813` | `+0.51 pp` | `3.12 → 3.05` | `403 → 398` (`-5`) | `5.7 → 6.2 ms` (`max 568 → 836 ms`) |
| 6p Block 3 (fresh) | `52036871722` | 2,048 (`365001..367048`) | `501 → 520` | `+0.93 pp` (`+3.8%`) | `+238/-219` | `0.3998` | `+0.05 pp` | `3.05 → 3.03` | `369 → 364` (`-5`) | `5.9 → 6.4 ms` |
| **8p Confirm (fresh)** | `52036875011` | 1,664 `all_factions=true` (`370001..371664`) | **`277 → 292`** (`16.65% → 17.55%`) | **`+0.90 pp` (`+5.4%`)** | **`+153/-138`** | `0.4119` | **`+0.29 pp`** | **`4.08 → 4.03`** | **`363 → 350` (`-13`)** | `5.1 → 5.5 ms` (`max 803 → 550 ms`) |
| 6p Block 1 (**screen** — selected `jtw`) | `52032957716` | 2,048 (`335001..337048`) | `450 → 490` | `+1.95 pp` (`+8.9%`) | `+225/-185` | `0.0540` | `+0.47 pp` | `3.14 → 3.08` | `414 → 397` (`-17`) | `6.0 → 6.5 ms` |
| *6p Pooled (descriptive, includes screen Block 1)* | *3 blocks* | *6,144* | *`1,417 → 1,504` (`23.06% → 24.48%`)* | *`+1.42 pp` (`+6.1%`)* | *`+681/-594`* | *`0.0160` (95% CI `[+0.28, +2.55]`)* | *`+0.34 pp`* | *`3.10 → 3.05`* | *`1,186 → 1,159` (`-27`)* | — |

- **Statistical interpretation:** Every individual block moved in the positive direction (`4/4` blocks positive in wins, VP share, avg rank, and `-40` fewer total eliminations: `-27` in 6p, `-13` in 8p), with balanced max turn-time variance (`568 → 836 ms` in Block 2 vs `803 → 550 ms` in 8p). However, on **fresh-only 6p confirmation (Blocks 2 + 3, 4,096 pairs)** the 95% CI `[-0.26, +2.55]` (`exact McNemar p = 0.118`) still includes zero, so the fresh-seed strength bar for default promotion is **not yet met**; a fresh Block 4 (`2,048g`) run is queued to bring fresh non-screen 6p pairs to `6,144`.

## Real `wasm-release` Gate G4 Latency (`7d7282318b30`)
Measured solo on Apple M3 Max via `tools/sim/wasm_latency_bench.mjs` (`profile=wasm-release`, `verified=YES`, `12.56 MiB`, `WASM SHA-256: 78ea9078700814b2df14d2fe3b44250694d3a24c4d95014c11ca57f92c12c811`, `k=0,jt,jtd=3,jta,jtw,vf,wp`):
- **6p Lobby (5 AI seats):** Early p95 `13.8 ms`, Mid `46.0 ms`, Late **`171.6 ms`** (`11.7x` headroom vs `<= 2,000 ms`, p99 `300.4 ms`, max `382.2 ms`) -> **PASS**.
- **8p Lobby (7 AI seats):** Early p95 `15.2 ms`, Mid `82.8 ms`, Late **`164.1 ms`** (`12.2x` headroom vs `<= 2,000 ms`, p99 `279.7 ms`, max `408.3 ms`) -> **PASS**.

## Ship Status & Falsified Iteration 3 Sibling Arms
- **Opt-in status:** `jtw` ships strictly opt-in (`default = false`) pending fresh confirmation (Block 4 queued) and `human_bench.py --mode all` before any future default promotion PR.
- **Falsified Iteration 3 sibling arms (both killed & deleted):**
  - **Arm 1 (`jtp=7`):** `+0.83 pp` 6p (`p = 0.18`) / `-1.02 pp` 8p — failed cross-size consistency and deleted.
  - **Arm 2 (`jtc=3`):** `+0.34 pp` (`p = 0.573`) and VP holds broken regressed `29.8% → 19.6%` — killed and deleted.
- Non-vacuous unit tests in `crates/ai/src/search/joint_tactics.rs` cover `jtw` parsing/rejection/`RolloutContinuation` reset (`jtw_parse_and_rollout_reset`), Wave-2 recruitment priority/exclusions/`max_theater_units`/`MAX_WAVE2_UNITS` caps, no-idle-theater spawning, and Defend-theater-only non-recruitment (`jtw_recruits_free_d5_units_into_existing_attack_theater_without_spawning_new_theaters`), direct `unit_portfolio` `adv2` + `squad_restarts` `surround_breach`/`combined_siege` ranged fallback gating (`jtw_portfolio_adv2_and_ranged_restart_fallbacks`), and bit-identical zero drift when `jtw == false` with non-vacuous `jtw == true` advance verification (`jtw_zero_drift_when_off`).
