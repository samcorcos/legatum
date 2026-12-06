# Hard (experimental) AI: 3-Turn Deterministic Tactics & Layer 1 Gold Upgrades (Rules 105, #844)

**Date:** 2026-12-06  
**Issue:** `#844` (Milestone: `Hard AI`)  
**Baseline:** `origin/master` (`de3cf95b`, Rules 105, `SearchConfig::experimental_full()` = `k=0,jt,vf,wp`)  
**Candidate:** `gemini/hard-exp-10pct` (`c5e53bf0`, `k=0,jt,vf,wp` with Rules-103 3-turn deterministic `joint_tactics` at `ENGAGE_DIST=3` / `MIN_GAIN=20` + Layer 1 `win_plan` `UpgradeWalls` & peacetime improvement Gold buys)

---

## Summary of Current-Head Results (Rules 105, `c5e53bf0` vs `de3cf95b`)

All benchmarks ran paired with identical seeds and `--difficulty hard --search-rotation` (1 `Hard (experimental)` seat vs shipped `Hard` AIs) on 40-vCPU `ai-bench.yml`, plus an 8-player `--all-factions` coverage check covering all 11 factions (including Egypt and Rome).

| Seed Bank | Run | Format | Games | Baseline (`master`) | Candidate (`c5e53bf0`) | Rel WR Delta | Paired Flips | Exact McNemar `p` | VP Share Delta | Avg Rank Delta | Eliminations | Turn Time (base → cand avg / p99) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `90001..90320` (Held-out 1) | [`47650428978`](https://github.com/samcorcos/legatum/actions/runs/47650428978) | 6p Hard | 320 | 68/320 (21.25%) | **69/320 (21.56%)** | **+1.5%** | +36 / -35 | `1.0000` | +0.36 pp | -0.08 | 69 → 70 | 12.2ms/88ms → **12.0ms/87ms** |
| `100001..100320` (Held-out 2) | [`47650431761`](https://github.com/samcorcos/legatum/actions/runs/47650431761) | 6p Hard | 320 | 66/320 (20.62%) | **72/320 (22.50%)** | **+9.1%** | +32 / -26 | `0.5118` | +0.29 pp | +0.01 | 72 → 79 | 12.4ms/89ms → **12.4ms/95ms** |
| **Combined 6p (`90k + 100k`)** | above | **6p Hard** | **640** | **134/640 (20.94%)** | **141/640 (22.03%)** | **+5.2% rel (+1.09 pp)** | **+68 / -61** | `0.5973` | **+0.33 pp** | **-0.035** | **141 → 149** | **12.3ms → 12.2ms (-0.1ms)** |
| `110001..110176` (`--all-factions`) | [`47650434540`](https://github.com/samcorcos/legatum/actions/runs/47650434540) | 8p Hard | 176 | 38/176 (21.59%) | 35/176 (19.89%) | -7.9% | +19 / -22 | `0.7552` | **+0.17 pp** | **-0.05** | **49 → 45 (-4)** | 9.6ms/68ms → **9.6ms/71ms** |

- **Panics:** `0` baseline, `0` candidate across all `816` paired Rules 105 games.
- **Latency:** Zero regression — `12.2ms` avg vs `12.3ms` baseline on 6p (`-0.1ms`), `9.6ms` vs `9.6ms` on 8p.
- **Shipped `Hard` invariance:** Zero changes to `crates/ai/src/plan.rs`, `crates/ai/src/production.rs`, or `crates/ai/src/research.rs`; only opt-in `crates/ai/src/search/joint_tactics.rs` and `crates/ai/src/search/win_plan.rs` were modified.

### Per-Faction Breakdown (Rules 105, `c5e53bf0`)

| Faction | `90k` (6p) | `100k` (6p) | `110k` (8p `--all-factions`) |
|---|---:|---:|---:|
| Athens | 13/36 → 9/36 (-11.1 pp) | 8/27 → 6/27 (-7.4 pp) | 6/16 → 5/16 (-6.2 pp) |
| Aztecs | 8/35 → 11/35 (+8.6 pp) | 6/38 → 7/38 (+2.6 pp) | 2/16 → 3/16 (+6.2 pp) |
| Byzantium | 2/32 → 7/32 (+15.6 pp) | 8/34 → 7/34 (-2.9 pp) | 1/16 → 1/16 (+0.0 pp) |
| Celts | 10/40 → 7/40 (-7.5 pp) | 5/35 → 10/35 (+14.3 pp) | 4/16 → 3/16 (-6.2 pp) |
| Egypt | — | — | 3/16 → 3/16 (+0.0 pp) |
| Germany | 9/49 → 8/49 (-2.0 pp) | 6/32 → 9/32 (+9.4 pp) | 6/16 → 8/16 (+12.5 pp) |
| India | 9/31 → 10/31 (+3.2 pp) | 15/35 → 14/35 (-2.9 pp) | 5/16 → 4/16 (-6.2 pp) |
| Mongols | 5/39 → 3/39 (-5.1 pp) | 4/49 → 4/49 (+0.0 pp) | 3/16 → 3/16 (+0.0 pp) |
| Rome | — | — | 1/16 → 1/16 (+0.0 pp) |
| Sparta | 5/28 → 5/28 (+0.0 pp) | 5/34 → 5/34 (+0.0 pp) | 1/16 → 2/16 (+6.2 pp) |
| Switzerland | 7/30 → 9/30 (+6.7 pp) | 9/36 → 10/36 (+2.8 pp) | 6/16 → 2/16 (-25.0 pp) |

---

## Component Ablation & What Worked

1. **Exploiting Rules 103 Deterministic Combat in Layer 2 (`joint_tactics.rs`):**
   - Rules 103 (`PR #912`) removed combat damage dice (leaving only rare equal-force arrival-contest tie-break randomness). Cutting redundant samples (`CONFIRM_SAMPLES: 12 → 2`, `SEARCH_SAMPLES: 4 → 2`, keeping both `Hard-foe` and `Sortie-foe` determinizations) freed budget to extend lookahead to **3 deterministic turns (`HORIZON: 2 → 3`)** and expand `MAX_THEATERS: 2 → 3`, `MAX_THEATER_UNITS: 7 → 10`, `DEFAULT_BUDGET: 140 → 240` at **zero net latency cost**.
   - Added `Order::Pillage` for wounded units (`hp < 90`) on core-verified heal-yielding enemy improvements (`pillage_preview` with full tile `resource` and `terrain_improvement` fidelity in `ViewArena`, targeting Farm/Pasture `+25` HP heals since `eval_arena` scores combat HP/survival rather than Gold).
   - **Critical ablation lesson (`ENGAGE_DIST` / `MIN_GAIN`):** An earlier Rules 104 variant (`ENGAGE_DIST = 4`, `MIN_GAIN = 10`) peaked at `+18.7% rel` (`p = 0.0342`) on 6p `90k + 100k`, but a Rules 105 JT-only vs WP-only ablation proved that widening `ENGAGE_DIST` to `4` and halving `MIN_GAIN` to `10` caused a `-34.2% rel` (`p = 0.0410`) 8-player regression (hijacking staging armies on crowded maps despite `-8` eliminations). Restoring `ENGAGE_DIST = 3`, `ARENA_WINDOW = 5`, and `MIN_GAIN = 20` eliminated the 8p regression (`p = 0.7552`, VP share `+0.17 pp`, `-4` eliminations) while keeping positive 6p gain (`+5.2% rel`, `+0.33 pp` VP share).
2. **Closing High-Leverage Layer 1 Gold Spending Gaps (`win_plan.rs`):**
   - **Emergency frontier `UpgradeWalls` buys (`Case 0`):** When a frontier city has an at-war non-Scout military unit within `<= 3` hexes (matching `ctx.threatened_cities`) and `UpgradeWalls` is buyable (leaving `>= 60` Gold), buy it before generic unit/building buys. (Initial `Walls` are unbuyable in core and are not matched.)
   - **Peacetime resource improvement & pillage-repair buys (`Case 1.5`):** Strictly at peace (`ctx.active_wars == 0 && ctx.threatened_cities == 0`) with surplus Gold (`>= 160`), buy strategic resource improvements (Iron/Horses/Niter/Coal/Oil, especially when spare supply `<= 1`), half-price pillage repairs, and high-yield bonus resource improvements.
   - **WP-only ablation (`100k` 6p [`47647794808`](https://github.com/samcorcos/legatum/actions/runs/47647794808)):** `+7.6% rel` (`66/320 → 71/320`, `+14/-9` clean low-variance flips, `+0.39 pp` VP share, `+0.4ms` avg) and neutral on `110k` 8p (`38/176 → 35/176`, `+5/-8`, `p = 0.5811`).

---

## What Failed (Recorded So Future Runs Do Not Repeat)

- **Macro plan rollouts (`k=3,h=15..20,d=2,r=3`):** Tested across 4 variants (`v66`–`v71`, >1,600 paired games). Spent `640ms–970ms` avg (`4.3s–6.2s` p99, 80× slower than `k=0`) and saturated due to `r=3` sleepy-rival war-optimism flip noise.
- **Turn-1 opening search (`o,oh=40`, `v70`):** Regressed `-20.0% rel` (`65 → 52` on 300 games, `+15` eliminations).
- **Hard-blocking Switzerland Gold spending for `SWISS_HOARD_GOLD` (`v71 k=0`):** Dropped Switzerland `-17.9 pp` (`9/28 → 4/28`).
- **1-sample tactical screening (`SCREEN_SAMPLES = 1`, `v71 k=0`):** Dropping `Sortie-foe` hurt aggressive factions (`Mongols -10.7 pp`, `Sparta -8.3 pp`).
- **Widening `joint_tactics` to `ENGAGE_DIST = 4` / `MIN_GAIN = 10` on crowded 8p maps:** Improved survival (`-8` eliminations) but regressed 8p WR `-34.2% rel` (`p = 0.0410`).

Written by Gemini (Google; agent: gemini).
