## 2026-12-20: Hard AI Bomber offence (`air_offense_v2 = 3`, #2237, PR #2330): Biplane-to-Bomber split and proactive Bomber production

**Result against all four pass bars (exact-head `24d6b6e4b`, `air_offense_v2 = 3` vs `0`):**
- **Bar 1 (Offence, `air-*-preflight`, `--mode hard --seat-arm only`, 32 paired salts/fixture, strict `train`/`held_out` split per `manifest.json`):**
  - **Genuinely untouched `held_out` sample (`salts 33..64`, never seen before pruning; `air-egypt-preflight`, `air-mongols-preflight`, `air-athens-preflight`, n = 96, runs `50747788378`–`50747799274`, all 5 rival seats at shipping default `air_offense_v2 = 3` in both arms):**
    - Peak Bombers ≥ 4: **`18/96 (18.8%) -> 40/96 (41.7%)`** (`+29/-7`, exact two-sided McNemar **`p = 0.000313`**), avg peak **`2.1 -> 3.2`** (**3/3 positive**: Athens `3.4 -> 4.4`, Egypt `0.8 -> 1.3`, Mongols `2.0 -> 4.0`).
    - Within 30 turns of Air Power ≥ 4: **`0/96 (0.0%) -> 7/96 (7.3%)`** (`+7/-0`, exact two-sided McNemar **`p = 0.0156`**).
    - Strikes landed: **`35.6 -> 47.1`** (`+32%`, **3/3 positive**: Athens `74.5 -> 95.1`, Egypt `9.7 -> 10.4`, Mongols `22.6 -> 35.7`).
    - Seat wins: **`34/96 (35.4%) -> 36/96 (37.5%)`** (`+17/-15`, **0/3 regressed**: Athens `18 -> 18`, Egypt `5 -> 5`, Mongols `11 -> 13`).
    - Post-Air-Power captures: `6.73 -> 6.46` (Athens `7.75 -> 7.88`, Egypt `5.22 -> 4.50`, Mongols `7.22 -> 7.00`).
- **Bar 2 (Defence non-regression, all 6 `air-*-build` fixtures, `--mode hybrid`, `salts 1..32`, n = 192, runs `50747806103`–`50747827788`):**
  - Bomber-seat wins **fell** `18/192 (9.4%) -> 10/192 (5.2%)` (`+7/-15`, `p = 0.1338`, 0/6 regressed); human strikes landed **fell** `90.7 -> 82.8` (**6/6 fixtures lower**); human post-Air-Power captures **fell** `4.71 -> 4.10`.
- **Bar 3 (No collateral):**
  - `tools/sim/human_bench.py --mode all` (`air_offense_v2 = 0` vs `3`, exact head `24d6b6e4b`): **`Gate: PASS`** (`proxy` 16/16 stopped, avg turns `271.8 -> 265.2`, 0 panics; `checkpoints` 93/224 -> 93/224, `+0/-0`, `war-german-air-early` `+0.6`; `replay` `+0.0` across all 35 rows).
  - 1,024-game 6-player Hard census (`ai-bench.yml` run `50747832402`, `24d6b6e4b` vs `502b71a34`, fresh untouched seeds `945001..946024`, `random_all_factions = true`, 0 panics): best/worst band **narrowed `2.06x -> 1.79x`** (Byzantium `22.2%` / Mongols `10.8%` -> Egypt `19.0%` / Mongols `10.6%`), top-heavy Byzantium (`22.2% -> 17.2%`, `p = 0.016`) and Sparta (`20.2% -> 17.9%`) compressed toward the 16.7% 6p mean while Athens (`14.6% -> 18.7%`, `p = 0.022`), Aztecs (`+2.7 pp`), Germany (`+1.5 pp`), Inca (`+0.6 pp`), and Rome (`15.6% -> 16.0%`, `+0.4 pp`, `p = 0.897`) rose.
- **Bar 4 (Rules & determinism):** zero `crates/core` edits, zero faction-specific lines in `crates/ai`, Easy and Normal unchanged; all 12/12 `determinism` pins, `default_ai_tapes_are_pinned`, and `scripted_hard_city_fire_tape_is_pinned` pass **byte-identically** with zero pin changes.

### Root causes traced on `train` fixtures (`air-byz-preflight`, `air-inca-preflight`, `air-germany-preflight`)

1. **100% Biplane-to-Fighter lock (`air.rs`):** With `air_front_era = 2` and `air_guard_upgrade = 1` default-on on Hard, `to_guard` was `true` for every Biplane whenever any rival reached Flight's era, forcing `prefer_bomber = false`. In `air-inca-preflight` (salt 1), Hard pre-built 4 Biplanes by T153 and upgraded all 4 into Fighters after Air Power (T162–175), holding 4 Fighters + 2 Fighters in queue and 0 Bombers.
2. **No proactive Bomber production (`production.rs::plan_air_offense_production`):** `plan_air_guard` proactively placed Fighters in up to 1/3 of cities and swapped out ground Oil builds, while Bombers had no matching production pass.

### What shipped (`air_offense_v2 = 3`: bits `1 + 2`, Hard only)

- **Bit 1 (`air.rs`, `scripted.rs`):** When `air_guard_upgrade` is active, keep immediate upgrade urgency on Biplanes, but once `own_fighters >= min_fighters` (`2` with seen rival air evidence, `1` otherwise), split alternating Biplanes into Bombers up to 4 Bombers.
- **Bit 2 (`production.rs::plan_air_offense_production`, `keep_guard_builds`):** Proactive Bomber production pass mirroring `plan_air_guard` (up to 4 at war / 3 at peace, in up to 1/3 of unthreatened cities with hangar space, swapping slow ground Oil builds when needed, and keeping in-progress Bombers from being swapped out). `guard_fighters_missing` is left 100% untouched at full 5-Fighter guard strength.

### Ablation record on `train` (`salts 1..32`, n = 96; every retained bit verified)

1. **Exact shipping-rival `0 / 1 / 2 / 3` isolation (`45a813826`, runs `50753239652` [Byz], `50753243849` [Inca], `50753248315` [Germany], all 5 rival seats at shipping default `air_offense_v2 = 3`):**

| Fixture | Arm | Seat wins | Peak Bombers | Strikes landed | Captures after AP |
|---|---|---:|---:|---:|---:|
| `air-byz-preflight` | `control (0)` | 2/32 | 0.2 | 3.2 | 1.59 |
| `air-byz-preflight` | `b1 (1)` (split only) | 2/32 | 0.2 | 3.2 | 1.59 |
| `air-byz-preflight` | `b2 (2)` (Bomber prod only) | 2/32 | 0.4 | 4.0 | 1.72 |
| `air-byz-preflight` | **`b3 (3)` (shipped pair)** | **2/32** | **0.4** | **4.0** | **1.72** |
| `air-germany-preflight` | `control (0)` | 9/32 | 3.8 | 28.2 | 6.88 |
| `air-germany-preflight` | `b1 (1)` | 9/32 | 4.0 | 29.8 | 6.78 |
| `air-germany-preflight` | `b2 (2)` | 8/32 | 4.7 | 36.0 | 6.97 |
| `air-germany-preflight` | **`b3 (3)` (shipped pair)** | **9/32** | **5.2** | **36.3** | **7.03** |
| `air-inca-preflight` | `control (0)` | 5/32 | 0.4 | 9.1 | 2.50 |
| `air-inca-preflight` | `b1 (1)` | 2/32 | 2.3 | 19.4 | 2.62 |
| `air-inca-preflight` | `b2 (2)` | 2/32 | 1.4 | 10.9 | 2.12 |
| `air-inca-preflight` | **`b3 (3)` (shipped pair)** | **3/32** | **2.3** | **18.9** | **2.84** |
| **Pooled (`train`, n = 96)** | `control (0)` | 16/96 | 1.5 | 13.5 | 3.66 |
| **Pooled** | `b1 (1)` | 13/96 | 2.1 | 17.4 | 3.67 |
| **Pooled** | `b2 (2)` | 12/96 | 2.2 | 17.0 | 3.60 |
| **Pooled** | **`b3 (3)` (shipped pair)** | **14/96** | **2.6** | **19.7** | **3.86** |

- **`b3` (`1+2`) clears all four #2237 retention criteria on 2 of 3 `train` fixtures** (`air-byz-preflight`: wins `2 -> 2`, peak `0.2 -> 0.4`, strikes `3.2 -> 4.0`, captures `1.59 -> 1.72`; `air-germany-preflight`: wins `9 -> 9`, peak `3.8 -> 5.2`, strikes `28.2 -> 36.3`, captures `6.88 -> 7.03`), raises captures on **3/3 `train` fixtures** (`3.66 -> 3.86`), and **strictly dominates both `b1` alone and `b2` alone** on every pooled metric (wins `14` vs `13`/`12`, peak `2.6` vs `2.1`/`2.2`, landed `19.7` vs `17.4`/`17.0`, captures `3.86` vs `3.67`/`3.60`).
- **Complementarity / dependency:** Bit 1 (Biplane→Bomber split) drives Inca (`0.4 -> 2.3` peak) and Germany's early wave where Biplanes are pre-built, whereas Bit 2 (proactive Bomber production) drives Byzantium (`0.2 -> 0.4` peak, where no Biplanes were pre-built) and sustains Germany's wing (`4.0 -> 5.2`). Neither bit alone clears two fixtures on the shipping rival baseline, whereas the pair clears both Byzantium and Germany cleanly.

2. **Standalone Bit 1 (`v1`, Stint 1 `5f2f217e1`, runs `50723863316`–`50723870770`, rivals at `air_offense_v2 = 0`):** lifted pooled `train` peak Bombers `1.4 -> 2.1`, strikes landed `15.5 -> 18.8`, and captures `3.32 -> 3.86` (Inca `0.5 -> 2.2` peak, `8.6 -> 18.1` landed, `2.06 -> 3.03` captures; Germany `3.6 -> 4.0` peak, `6.44 -> 7.09` captures).
3. **Matched-baseline leave-one-out on 5-bit `full (87)` (`5a9ace44b`, runs `50733462710`–`50733470053` + `50735319811`–`50735327105`, rivals at `air_offense_v2 = 87`):**
   - **Combustion Oil headroom (formerly 2):** marginal `+1 win, +0.02 peak, -0.7 landed, -0.77 captures` (hurt Germany `-2.28` captures). **Deleted.**
   - **Multi-Bomber burst buy (formerly 4):** marginal `+0 wins, -0.01 peak, -0.3 landed, -0.02 captures`. **Deleted.**
4. **Final isolation of dynamic guard cap (`m5` [split + Bomber prod] vs `m7` [+ guard cap] vs `control`, `321321796`, runs `50744876095`–`50744884821`, rivals at `air_offense_v2 = 7`):**

| Fixture | Arm | Seat wins | Peak Bombers | Strikes landed | Captures after AP |
|---|---|---:|---:|---:|---:|
| `air-byz-preflight` | `control (0)` | 2/32 | 0.2 | 2.2 | 1.31 |
| `air-byz-preflight` | `m5` (no guard cap) | 2/32 | 0.4 | 3.0 | 1.41 |
| `air-byz-preflight` | `m7` (+ guard cap) | 3/32 | 0.7 | 5.5 | 1.66 |
| `air-germany-preflight` | `control (0)` | 8/32 | 3.9 | 34.1 | 8.19 |
| `air-germany-preflight` | `m5` (no guard cap) | 10/32 | 4.8 | 42.8 | 6.56 |
| `air-germany-preflight` | `m7` (+ guard cap) | 11/32 | 4.5 | 37.5 | 6.56 |
| `air-inca-preflight` | `control (0)` | 8/32 | 0.6 | 11.2 | 2.31 |
| `air-inca-preflight` | `m5` (no guard cap) | 6/32 | 2.4 | 22.0 | 3.44 |
| `air-inca-preflight` | `m7` (+ guard cap) | 4/32 | 2.5 | 21.8 | 3.12 |
| **Pooled (`train`, n = 96)** | `control (0)` | 18/96 | 1.5 | 15.9 | 3.94 |
| **Pooled (`train`, n = 96)** | **`m5` (shipped as `air_offense_v2 = 3`)** | **18/96** | **2.5** | **22.6** | **3.80** |
| **Pooled (`train`, n = 96)** | `m7` (+ guard cap) | 18/96 | 2.6 | 21.6 | 3.78 |

Because the guard-cap bit improved only 1 of 3 `train` fixtures (Byzantium) while hurting Germany strikes (`42.8 -> 37.5`) and Inca wins/captures (`6 -> 4`, `3.44 -> 3.12`), it was **deleted** per #2237's two-fixture retention rule.

### Earlier tried and deleted (not shipped)

- **Pre-AirPower Gold conservation (Stint 1 Bit 8, `v15` vs `v7`, runs `50723863316`–`50723870770`):** Identical to `v7` across all 96 `train` runs (`ctx.threat.iter().all(|&t| t <= 0)` rarely held during late-game wars). Deleted.
- **Urgent Oil-tile purchase down to `ordinary_gold_reserve` (Stint 2 Bit 32, `s2b` vs `s2c`, runs `50726006755`–`50726015755`):** Raised Germany peak Bombers `5.1 -> 6.4` but dropped Germany seat wins `11/32 -> 6/32` (pooled `train` wins `25/96 -> 20/96`). Deleted.
- **Earlier exploratory held-out evaluations on `salts 1..32` (superseded by pruned `air_offense_v2 = 3` and fresh `salts 33..64`):** 5-bit `87` (`7f2697aad`, rivals at `87`, runs `50728247731`–`50728253975`): peak `>= 4` `29 -> 60/96`, wins `43 -> 50/96`, captures `6.58 -> 7.16`; repeat evaluation of 3-bit `7` (`e1fa3e04f`, rivals at `7`, runs `50737474445`–`50737482537`): peak `>= 4` `23 -> 49/96`, wins `33 -> 38/96`, captures `6.21 -> 6.96`.
