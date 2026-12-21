## 2026-12-20: Hard AI Bomber offence (`air_offense_v2 = 87`, #2237, PR #2330): Biplane-to-Bomber split, proportional pre-AirPower Oil headroom, dynamic post-AirPower guard cap, burst Bomber buys, and proactive Bomber production

**Result against all four pass bars:**
- **Bar 1 (Offence, `air-*-preflight`, `--mode hard --seat-arm only`, 32 paired salts/fixture):**
  - **Untouched `held_out` (`air-egypt-preflight`, `air-mongols-preflight`, `air-athens-preflight`, n = 96):** peak Bombers ≥ 4 rose **`29/96 (30.2%) -> 60/96 (62.5%)`** (`+34/-3`, exact two-sided McNemar **`p = 1.23e-7`**), avg peak **`2.40 -> 3.98`**, strikes landed **`38.8 -> 56.4`** (`+45%`), cities taken after Air Power **`6.58 -> 7.16`** (3/3 held-out positive), seat wins **`43/96 (44.8%) -> 50/96 (52.1%)`** (`+7.3 pp`, `+18/-11`).
  - **All 6 fixtures pooled (n = 192):** peak Bombers ≥ 4 **`42/192 (21.9%) -> 95/192 (49.5%)`** (`+58/-5`, **`p = 1.66e-12`**), avg peak **`1.91 -> 3.58`**; within 30 turns of Air Power ≥ 4 **`3/192 -> 13/192`** (`+13/-3`, **`p = 0.0213`**), avg 30t **`0.48 -> 1.41`**; strikes landed **`27.1 -> 42.8`** (`+58%`); captures after Air Power **`4.95 -> 5.92`** (**6/6 fixtures positive**); seat wins **`60/192 (31.2%) -> 75/192 (39.1%)`** (`+7.8 pp`, `+34/-19`, `p = 0.0534`, 5/6 positive).
- **Bar 2 (Defence non-regression, all 6 `air-*-build` fixtures, `--mode hybrid`, 32 paired salts/fixture, n = 192):**
  - Bomber-seat wins **fell** `13/192 (6.8%) -> 8/192 (4.2%)` (`+8/-13`); human strikes landed **fell** `89.0 -> 75.3` (**6/6 fixtures lower**); human post-Air-Power captures **fell** `4.34 -> 3.80`.
- **Bar 3 (No collateral):**
  - `tools/sim/human_bench.py --mode all` (`air_offense_v2 = 0` vs `87`): **`Gate: PASS`** (`proxy` 16/16 stopped, 0 panics; `checkpoints` 93/224 -> 93/224, `+0/-0`; `replay` `+0.0` across all 35 rows).
  - 1,024-game 6-player Hard census (`ai-bench.yml` run `50728278114`, `7f2697aad` vs `502b71a34`, seeds `941001..942024`, `random_all_factions = true`, 0 panics): **all 13 factions balanced (`all p >= 0.100`)**, Rome `85/496 (17.1%) -> 87/496 (17.5%)` (`+0.4 pp`, `p = 0.915`), best/worst band **narrowed `2.22x -> 2.10x`** (Byzantium 20.9% / Mongols 9.4% -> Germany 20.6% / Mongols 9.8%).
- **Bar 4 (Rules):** zero `crates/core` edits, zero faction-specific lines in `crates/ai`, Easy and Normal unchanged, all 12/12 `determinism` pins unchanged.

### Root causes traced on `train` fixtures (`air-byz-preflight`, `air-inca-preflight`, `air-germany-preflight`)

1. **100% Biplane-to-Fighter lock (`air.rs`):** With `air_front_era = 2` and `air_guard_upgrade = 1` both default-on on Hard, `to_guard` was `true` for every Biplane whenever any rival reached Flight's era, forcing `prefer_bomber = false`. In `air-inca-preflight` (salt 1), Hard pre-built 4 Biplanes by T153 and upgraded all 4 into Fighters after Air Power (T162–175), holding 4 Fighters + 2 Fighters in queue and 0 Bombers.
2. **Combustion Oil drain (`production.rs`, `win_plan.rs`):** In `air-byz-preflight` (salt 1), Hard spent all 7 Oil and 1,170 of 1,203 Gold within 3 turns of Combustion (T135–138) on 5 Trench Infantry, 2 Howitzers, and 1 Early Tank, arriving at Air Power with `-4` spare Oil.
3. **Post-AirPower Fighter guard hogging (`production.rs::guard_fighters_missing`):** `plan_air_guard` ran before Bomber buys/production and demanded 5 Fighters before allowing a single Bomber. In `air-byz-preflight` (salt 1, Stint 1 `v7`), Hard queued Fighter #4 and #5 while holding 0 Bombers.
4. **No proactive Bomber production & 1-per-turn front-only buys:** `plan_air_guard` proactively placed Fighters in up to 1/3 of cities and swapped out ground Oil builds, while Bombers had no matching production pass and `plan_air_offense_buys` capped at 1 Bomber/turn in front cities only (2 at peace).

### What shipped (`air_offense_v2 = 87`: bits `1 + 2 + 4 + 16 + 64`, Hard only)

- **Bit 1 (`air.rs`, `scripted.rs`):** When `air_guard_upgrade` is active, keep immediate upgrade urgency on Biplanes, but once `own_fighters >= min_fighters` (`2` with seen rival air evidence, `1` otherwise), split alternating Biplanes into Bombers up to 4 Bombers.
- **Bit 2 (`production.rs::bomber_oil_reserved`, `search/win_plan.rs::refine_gold_spending`):** From Combustion until Air Power, reserve `min(4, supplied_oil / 2)` Oil minus existing/building Oil aircraft from non-threatened ground builds and upgrades (so 2–4 Oil empires still build ground Oil units while 7–9 Oil empires keep 3–4 Oil for Biplanes/Bombers). Once Air Power is known or underway, reserve `(supplied_oil - 2).clamp(0, 4).max(3.min(supplied_oil))` minus own Bombers.
- **Bit 4 (`production.rs::plan_air_offense_buys`):** Loop up to `target - own_bombers` (`4` at war, `3` at peace) per turn while `remaining_spare_oil() > 0`, preferring front cities in strike range (`+1000`) and allowing rear-city purchases to rebase forward.
- **Bit 16 (`production.rs::guard_fighters_missing`):** Once Air Power is known, cap `plan_air_guard` dynamically at `air_guard_fighters.min(floor + own_bombers_total)` (`floor = 3` with seen rival air evidence, `2` otherwise), so Fighters and Bombers scale together instead of hogging 5 Oil into Fighters before the first Bomber.
- **Bit 64 (`production.rs::plan_air_offense_production`, `keep_guard_builds`):** Proactive Bomber production pass mirroring `plan_air_guard` (up to 4 at war / 3 at peace, in up to 1/3 of unthreatened cities with hangar space, swapping slow ground Oil builds when needed, and keeping in-progress Bombers from being swapped out).

### Tried and deleted (not shipped)

- **Bit 8 (pre-AirPower Gold conservation, Stint 1 `v15` vs `v7`, runs `50723863316`–`50723870770`):** Produced identical results to `v7` across all 96 `train` runs (`ctx.threat.iter().all(|&t| t <= 0)` rarely held during late-game wars). Deleted.
- **Bit 32 (urgent Oil-tile purchase down to `ordinary_gold_reserve`, Stint 2 `s2b` vs `s2c`, runs `50726006755`–`50726015755`):** Raised Germany peak Bombers `5.1 -> 6.4` and captures `8.31 -> 9.41`, but dropped Germany seat wins `11/32 -> 6/32` (pooled `train` wins `25/96 -> 20/96`). Deleted.

### Validation run IDs

- **Stint 1 (`train`, `5f2f217e1`):** `50723863316` (Byz), `50723867308` (Inca), `50723870770` (Germany).
- **Stint 2 (`train`, `6fa44bed0`):** `50726006755` (Byz), `50726011824` (Inca), `50726015755` (Germany).
- **Held-out preflight (`7f2697aad`):** `50728247731` (Egypt), `50728250600` (Mongols), `50728253975` (Athens).
- **Defence `air-*-build` (`7f2697aad`):** `50728257119` (Byz), `50728260567` (Inca), `50728264003` (Germany), `50728267700` (Egypt), `50728271393` (Mongols), `50728275001` (Athens).
- **1,024-game 6p Hard census (`ai-bench.yml`, `7f2697aad` vs `502b71a34`):** `50728278114` (seeds `941001..942024`, 0 panics).
