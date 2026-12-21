## 2026-12-20: Hard AI Bomber offence (`air_offense_v2 = 7`, #2237, PR #2330): Biplane-to-Bomber split, dynamic post-AirPower Fighter guard cap, and proactive Bomber production

**Result against all four pass bars (exact-head `e1fa3e04f`, `air_offense_v2 = 7` vs `0`):**
- **Bar 1 (Offence, `air-*-preflight`, `--mode hard --seat-arm only`, 32 paired salts/fixture, strict `train`/`held_out` split per `manifest.json`):**
  - **Untouched `held_out` (`air-egypt-preflight`, `air-mongols-preflight`, `air-athens-preflight`, n = 96, runs `50737474445`–`50737482537`):** peak Bombers ≥ 4 rose **`23/96 (24.0%) -> 49/96 (51.0%)`** (`+30/-4`, exact two-sided McNemar **`p = 6.17e-6`**), avg peak **`2.2 -> 3.5`**, strikes landed **`36.6 -> 54.2`** (`+48%`), cities taken after Air Power **`6.21 -> 6.96`** (**3/3 held-out positive**: Athens `8.47 -> 9.25`, Egypt `3.78 -> 4.81`, Mongols `6.38 -> 6.81`), seat wins **`33/96 (34.4%) -> 38/96 (39.6%)`** (**3/3 held-out positive**: Athens `20 -> 21`, Egypt `3 -> 6`, Mongols `10 -> 11`).
- **Bar 2 (Defence non-regression, all 6 `air-*-build` fixtures, `--mode hybrid`, 32 paired salts/fixture, n = 192, runs `50737486328`–`50737505459`):**
  - Bomber-seat wins **fell** `20/192 (10.4%) -> 11/192 (5.7%)` (`+7/-16`, `p = 0.0931`, 0/6 regressed); human strikes landed **fell** `89.4 -> 88.2`; human post-Air-Power captures **fell** `4.70 -> 4.14` (**6/6 fixtures lower**).
- **Bar 3 (No collateral):**
  - `tools/sim/human_bench.py --mode all` (`air_offense_v2 = 0` vs `7`, exact head `e1fa3e04f`): **`Gate: PASS`** (`proxy` 16/16 stopped, avg turns `271.8 -> 269.4`, 0 panics; `checkpoints` 93/224 -> 93/224, `+0/-0`, `war-german-air-early` `+0.6`; `replay` `+0.0` across all 35 rows).
  - 1,024-game 6-player Hard census (`ai-bench.yml` run `50737509183`, `e1fa3e04f` vs `502b71a34`, fresh seeds `943001..944024`, `random_all_factions = true`, 0 panics): 12/13 factions `p >= 0.119`, Sparta regressed toward the 16.7% 6p mean (`20.7% -> 16.3%`, `p = 0.014`), Rome `77 -> 78/502` (`+0.2 pp`, `p = 1.000`), Celts `+2.8 pp`, Athens `+2.5 pp`, Inca `+2.0 pp`, Russia `+3.3 pp`.
- **Bar 4 (Rules & determinism):** zero `crates/core` edits, zero faction-specific lines in `crates/ai`, Easy and Normal unchanged; all 12/12 `determinism` pins, `default_ai_tapes_are_pinned`, and `scripted_hard_city_fire_tape_is_pinned` pass **byte-identically** with zero pin changes.

### Root causes traced on `train` fixtures (`air-byz-preflight`, `air-inca-preflight`, `air-germany-preflight`)

1. **100% Biplane-to-Fighter lock (`air.rs`):** With `air_front_era = 2` and `air_guard_upgrade = 1` default-on on Hard, `to_guard` was `true` for every Biplane whenever any rival reached Flight's era, forcing `prefer_bomber = false`. In `air-inca-preflight` (salt 1), Hard pre-built 4 Biplanes by T153 and upgraded all 4 into Fighters after Air Power (T162–175), holding 4 Fighters + 2 Fighters in queue and 0 Bombers.
2. **Post-AirPower Fighter guard hogging (`production.rs::guard_fighters_missing`):** `plan_air_guard` ran before Bomber buys/production and demanded 5 Fighters before allowing a single Bomber. In `air-byz-preflight` (salt 1), Hard queued Fighter #4 and #5 while holding 0 Bombers.
3. **No proactive Bomber production (`production.rs::plan_air_offense_production`):** `plan_air_guard` proactively placed Fighters in up to 1/3 of cities and swapped out ground Oil builds, while Bombers had no matching production pass.

### What shipped (`air_offense_v2 = 7`: bits `1 + 2 + 4`, Hard only)

- **Bit 1 (`air.rs`, `scripted.rs`):** When `air_guard_upgrade` is active, keep immediate upgrade urgency on Biplanes, but once `own_fighters >= min_fighters` (`2` with seen rival air evidence, `1` otherwise), split alternating Biplanes into Bombers up to 4 Bombers.
- **Bit 2 (`production.rs::guard_fighters_missing`, formerly bit 16):** Once Air Power is known, cap `plan_air_guard` dynamically at `air_guard_fighters.min(floor + own_bombers_total)` (`floor = 3` with seen rival air evidence, `2` otherwise), so Fighters and Bombers scale together instead of hogging 5 Oil into Fighters before the first Bomber.
- **Bit 4 (`production.rs::plan_air_offense_production`, `keep_guard_builds`, formerly bit 64):** Proactive Bomber production pass mirroring `plan_air_guard` (up to 4 at war / 3 at peace, in up to 1/3 of unthreatened cities with hangar space, swapping slow ground Oil builds when needed, and keeping in-progress Bombers from being swapped out).

### Matched-baseline leave-one-out ablation on `train` (32 paired salts/fixture, n = 96; all arms on `5a9ace44b` rival baseline, runs `50733462710`–`50733470053` + `50735319811`–`50735327105`)

Every retained bit was tested marginally against the 5-bit `full (87)` candidate (`1`: split, `2`: Combustion Oil headroom, `4`: burst buy, `16`: dynamic guard cap, `64`: Bomber production) on identical salts and rival baseline:

| Fixture | Arm | Seat wins | Peak Bombers | Strikes landed | Captures after AP |
|---|---|---:|---:|---:|---:|
| `air-byz-preflight` | `control (0)` | 2/32 | 0.22 | 3.1 | 1.22 |
| `air-byz-preflight` | `no1 (86)` (drop split) | 2/32 | 1.22 | 7.9 | 1.41 |
| `air-byz-preflight` | `no2 (85)` (drop Oil headroom) | 1/32 | 0.66 | 3.8 | 1.41 |
| `air-byz-preflight` | `no4 (83)` (drop burst buy) | 2/32 | 1.16 | 7.9 | 1.41 |
| `air-byz-preflight` | `no16 (71)` (drop guard cap) | 2/32 | 1.16 | 6.3 | 0.97 |
| `air-byz-preflight` | `no64 (23)` (drop Bomber prod) | 0/32 | 0.34 | 2.5 | 0.78 |
| `air-byz-preflight` | `full (87)` | 2/32 | 1.16 | 7.9 | 1.41 |
| `air-germany-preflight` | `control (0)` | 12/32 | 3.78 | 42.3 | 8.22 |
| `air-germany-preflight` | `no1 (86)` | 15/32 | 5.50 | 54.9 | 8.47 |
| `air-germany-preflight` | `no2 (85)` | 16/32 | 6.25 | 65.9 | 11.03 |
| `air-germany-preflight` | `no4 (83)` | 15/32 | 5.75 | 59.0 | 8.81 |
| `air-germany-preflight` | `no16 (71)` | 12/32 | 5.62 | 59.6 | 8.72 |
| `air-germany-preflight` | `no64 (23)` | 15/32 | 5.19 | 49.6 | 9.47 |
| `air-germany-preflight` | `full (87)` | 15/32 | 5.72 | 58.0 | 8.75 |
| `air-inca-preflight` | `control (0)` | 1/32 | 0.78 | 12.4 | 2.44 |
| `air-inca-preflight` | `no1 (86)` | 2/32 | 1.69 | 10.3 | 2.12 |
| `air-inca-preflight` | `no2 (85)` | 4/32 | 2.09 | 14.8 | 2.56 |
| `air-inca-preflight` | `no4 (83)` | 5/32 | 2.19 | 16.5 | 2.53 |
| `air-inca-preflight` | `no16 (71)` | 7/32 | 1.88 | 15.1 | 2.75 |
| `air-inca-preflight` | `no64 (23)` | 4/32 | 1.69 | 11.7 | 2.47 |
| `air-inca-preflight` | `full (87)` | 5/32 | 2.19 | 16.5 | 2.53 |
| **Pooled (`train`, n = 96)** | `control (0)` | 15/96 | 1.59 | 19.3 | 3.96 |
| **Pooled** | `no1 (86)` (split marginal: `+3w, +0.22pk, +3.1ld, +0.23cap`) | 19/96 | 2.80 | 24.4 | 4.00 |
| **Pooled** | `no2 (85)` (Oil headroom marginal: `+1w, +0.02pk, -0.7ld, -0.77cap`) | 21/96 | 3.00 | 28.2 | 5.00 |
| **Pooled** | `no4 (83)` (burst buy marginal: `+0w, -0.01pk, -0.3ld, -0.02cap`) | 22/96 | 3.03 | 27.8 | 4.25 |
| **Pooled** | `no16 (71)` (guard cap marginal: `+1w, +0.14pk, +0.5ld, +0.08cap`) | 21/96 | 2.89 | 27.0 | 4.15 |
| **Pooled** | `no64 (23)` (Bomber prod marginal: `+3w, +0.61pk, +6.2ld, -0.01cap`) | 19/96 | 2.41 | 21.3 | 4.24 |
| **Pooled** | `full (87)` | 22/96 | 3.02 | 27.5 | 4.23 |

Also measured alone in Stint 1 (`5f2f217e1`, runs `50723863316`–`50723870770`, against `control` rivals): **Bit 1 alone (`v1`)** lifted pooled `train` peak Bombers `1.4 -> 2.1`, strikes landed `15.5 -> 18.8`, and captures `3.32 -> 3.86` (Inca `0.5 -> 2.2` peak, `8.6 -> 18.1` landed, `2.06 -> 3.03` captures; Germany `3.6 -> 4.0` peak, `6.44 -> 7.09` captures).

### Tried and deleted (not shipped)

- **Pre-AirPower Gold conservation (Stint 1 Bit 8, `v15` vs `v7`, runs `50723863316`–`50723870770`):** Identical to `v7` across all 96 `train` runs (`ctx.threat.iter().all(|&t| t <= 0)` rarely held during late-game wars). Deleted.
- **Urgent Oil-tile purchase down to `ordinary_gold_reserve` (Stint 2 Bit 32, `s2b` vs `s2c`, runs `50726006755`–`50726015755`):** Raised Germany peak Bombers `5.1 -> 6.4` and captures `8.31 -> 9.41`, but dropped Germany seat wins `11/32 -> 6/32` (pooled `train` wins `25/96 -> 20/96`). Deleted.
- **Multi-Bomber burst Gold purchase (leave-one-out Bit 4, `no4` vs `full`):** Zero/slightly negative marginal value (`+0` wins, `-0.01` peak, `-0.3` landed, `-0.02` captures). Deleted (`plan_air_offense_buys` reverted to `origin/master`).
- **Proportional Combustion Oil headroom (leave-one-out Bit 2, `no2` vs `full`):** Helped Byzantium (`0.66 -> 1.16` peak) but hurt Germany (`6.25 -> 5.72` peak, `65.9 -> 58.0` landed, `11.03 -> 8.75` captures) for `-0.7` landed and `-0.77` captures pooled. Deleted (`bomber_oil_reserved` and `search/win_plan.rs` reverted to `origin/master`).

### Exact-head validation run IDs (`e1fa3e04f`, `air_offense_v2 = 7`)

- **Held-out preflight (`air-egypt`/`air-mongols`/`air-athens-preflight`):** `50737474445`, `50737478511`, `50737482537`.
- **Defence `air-*-build` (all 6 fixtures):** `50737486328` (Byz), `50737490205` (Inca), `50737493949` (Germany), `50737497831` (Egypt), `50737501502` (Mongols), `50737505459` (Athens).
- **1,024-game 6p Hard census (`ai-bench.yml`, seeds `943001..944024`):** `50737509183` (0 panics).
