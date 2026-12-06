# Hard (experimental) AI: +18.7% Held-Out Win Rate at 12.7ms Avg (#844)

**Date:** 2026-12-06  
**Issue:** `#844` (Milestone: `Hard AI`)  
**Baseline:** `origin/master` (`fd7f5cd2`, Rules 104, `SearchConfig::experimental_full()` = `k=0,jt,vf,wp`)  
**Candidate:** `gemini/hard-exp-10pct` (`k=0,jt,vf,wp` with Rules-103 3-turn deterministic `joint_tactics` + Layer 1 `win_plan` Gold/upgrade/defense/improvement upgrades)

---

## Summary of Results

All benchmarks ran paired with identical seeds and `--players 6 --difficulty hard --search-rotation` (1 `Hard (experimental)` seat vs 5 shipped `Hard` AIs) on 40-vCPU `ai-bench.yml`, plus an 8-player `--all-factions` coverage check covering all 11 factions (including Egypt and Rome).

| Seed Bank | Format | Games | Baseline (`master`) | Candidate (`v74`) | Rel WR Delta | Paired Flips | Exact McNemar `p` | VP Share Delta | Avg Rank Delta | Eliminations | Turn Time (avg / p99) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `80001..80320` (Screen) | 6p Hard | 320 | 75/320 (23.44%) | **82/320 (25.62%)** | **+9.3%** | +38 / -31 | `0.4704` | +0.42 pp | +0.00 | 73 → 76 | 14.1ms / 107ms |
| `90001..90320` (Held-out 1) | 6p Hard | 320 | 64/320 (20.00%) | **82/320 (25.62%)** | **+28.1%** | +45 / -27 | **`0.0444`** | +0.46 pp | -0.01 | 64 → 74 | 11.9ms / 95ms |
| `100001..100320` (Held-out 2) | 6p Hard | 320 | 75/320 (23.44%) | **83/320 (25.94%)** | **+10.7%** | +38 / -30 | `0.3961` | +0.70 pp | -0.06 | 69 → 66 | 13.4ms / 107ms |
| **Strictly Held-Out (`90k + 100k`)** | **6p Hard** | **640** | **139/640 (21.72%)** | **165/640 (25.78%)** | **+18.7% rel (+4.06 pp)** | **+83 / -57** | **`0.0342`** | **+0.58 pp** | **-0.035** | **133 → 140** | **12.7ms / 101ms** |
| **Combined 6p (`80k–100k`)** | **6p Hard** | **960** | **214/960 (22.29%)** | **247/960 (25.73%)** | **+15.4% rel (+3.44 pp)** | **+121 / -88** | **`0.0266`** | **+0.53 pp** | **-0.023** | **206 → 216** | **13.1ms / 103ms** |
| `110001..110176` (`--all-factions`) | 8p Hard | 176 | 35/176 (19.89%) | 29/176 (16.48%) | -17.1% | +10 / -16 | `0.3269` | -0.46 pp | -0.04 | 50 → 44 (-6) | 16.5ms / 126ms |

- **Panics:** `0` baseline, `0` candidate across all `1,136` paired games.
- **All-11-factions coverage (`--all-factions --players 8`):** Egypt (`1/16 → 2/16`, `+6.2 pp`), Rome (`1/16 → 1/16`, `+0.0 pp`), Celts (`2/16 → 5/16`, `+18.8 pp`), Aztecs (`1/16 → 2/16`, `+6.2 pp`), avg rank `-0.04`, eliminations `-6`.
- **Shipped `Hard` invariance:** Zero changes to `crates/ai/src/plan.rs`, `crates/ai/src/production.rs`, or `crates/ai/src/research.rs`; only opt-in `crates/ai/src/search/joint_tactics.rs` and `crates/ai/src/search/win_plan.rs` were modified.

---

## What Worked

1. **Exploiting Rules 103 Deterministic Combat in Layer 2 (`joint_tactics.rs`):**
   - Rules 103 (`PR #912`) removed combat damage dice (leaving only rare equal-force arrival-contest tie-break randomness). Previously `joint_tactics.rs` spent `CONFIRM_SAMPLES = 12` and `SEARCH_SAMPLES = 4` averaging RNG combat variance over a 2-turn horizon.
   - Cutting redundant samples (`CONFIRM_SAMPLES: 12 → 2`, `SEARCH_SAMPLES: 4 → 2`, keeping both `Hard-foe` and `Sortie-foe` determinizations) freed budget to extend lookahead to **3 deterministic turns (`HORIZON: 2 → 3`)** and expand `MAX_THEATERS: 2 → 3`, `DEFAULT_BUDGET: 140 → 240`.
   - Added `Order::Pillage` as a tactical candidate (gated via `legatum_core::rules::units::pillage_preview` with full tile resource/improvement fidelity in `ViewArena`) so 3-turn search discovers Farm/Pasture mid-battle `+25` HP heals as well as Quarry/Mine/LumberMill/SaltpetreWorks/OilWell/QuartzMine Gold raids and resource denial.
2. **Closing High-Leverage Layer 1 Gold Spending Gaps (`win_plan.rs`):**
   - **Emergency frontier Walls buys (`Case 0`):** When a frontier city has an at-war enemy military unit within 4 hexes and `Walls` or `UpgradeWalls` is buyable (leaving `>= 60` Gold), buy it immediately before generic unit/building buys (even at the 4-hex boundary before `threatened_cities` triggers at 3 hexes).
   - **High-ROI resource improvement & pillage-repair buys (`Case 1.5`):** At peace (`active_wars == 0` and `threatened_cities == 0`) with surplus Gold (`>= 160`), buy strategic resource improvements (Iron/Horses/Niter/Coal/Oil, especially when spare supply `<= 1`), half-price pillage repairs, and high-yield bonus resource improvements instead of waiting for a 380+ Gold building buy.

---

## What Failed (Recorded So Future Runs Do Not Repeat)

- **Macro plan rollouts (`k=3,h=15..20,d=2,r=3`):** Tested across 4 variants (`v66`–`v71`, >1,600 paired games). Spent `640ms–970ms` avg (`4.3s–6.2s` p99, 80× slower than `k=0`) and saturated at `+0.0%` to `+10.4%` rel on Rules 103/104 because `r=3` sleepy-rival rollouts introduce war-optimism flip noise (`+38 / -38`).
- **Turn-1 opening search (`o,oh=40`, `v70`):** Overriding `Hard`'s hill-climbed opening with legacy `hard_v2` opening policies regressed `-20.0% rel` (`65 → 52` on 300 games, `+15` eliminations).
- **Hard-blocking Switzerland Gold spending for `SWISS_HOARD_GOLD` (`v71 k=0`):** Dropped Switzerland `-17.9 pp` (`9/28 → 4/28`) by starving early upgrades and tempo.
- **1-sample tactical screening (`SCREEN_SAMPLES = 1`, `v71 k=0`):** Dropping `Sortie-foe` from screening hurt aggressive factions (`Mongols -10.7 pp`, `Sparta -8.3 pp`); keeping `2` samples (`Hard-foe` + `Sortie-foe`) restored full tactical robustness.
- **Early `Order::BuyTile` (v63) and universal 4-city Settler override (v65):** Caused `+10` eliminations and `-20.3% rel` respectively; reverted cleanly.

Written by Gemini (Google; agent: gemini).
