# Hard Rome: zero-basing conquest genes and early-promotion blitz (#1049)

**Date:** 2026-12-15  
**PR:** #1891 (`gemini/hard-rome-veteran-cycling`, Hard Rome only; zero `crates/core` edits; net `-1` line in `crates/ai/`)

## Diagnosis

Full-game shard telemetry across 512 paired 6-player FFA games (`6200001..6200512`) revealed two sharp bottlenecks explaining why Hard Rome trailed at `9.6–10.4%`:

1. **First promotion by Turn 25 is the decisive early predictor.** When Rome promoted its first melee unit by Turn 25 (`28.2%` of games), it reached `5+` cities by Turn 75 in `52%` of games and won `18.8%` (top-tier). When first promotion slipped past Turn 30 (`50.4%` of games), win rate collapsed to `5.8%`.
2. **Legacy Hard Rome overrides actively braked conquest and Turn 50–75 expansion.** While Rome kept pace through Turn 50 (`2.81` cities), it added only `+0.50` cities from T50–T75 and `+0.30` from T75–T100 (vs. `+1.0–1.3` and `+0.8` for other factions). Its `BUILTIN_HARD_FACTION_DECISIONS` entries still carried timid overrides (`strike_eagerness = -45`, `conquest_min_cities = 2`, `war_commit_ratio = 135`, `unit_preservation = 135`, `recover_hp = 65`, `army_hard_extra = 1`, `war_siege = 180`, `peace_credibility = 480`) and low combat knobs (`military = 60`, `aggression = 40`). Meanwhile, `rome_opening_ready` held two staged Spearmen at an unwalled neighbor's border waiting for the 3rd Spearman to walk within 5 tiles, giving rivals time to finish Walls.

## What Changed (Hard Rome Only, `-1` Net Line in `crates/ai/`)

- **`crates/ai/src/params.rs`:** Updated `HARD_ROME_BASE_KNOBS` to `(85, 75, 95, 95, 62)` and replaced timid Hard Rome defaults with a rules-grounded conquest profile: `conquest_min_cities = 0`, `conquest_walled_forecast = 1`, `strike_eagerness = 25`, `army_hard_extra = 4`, `early_campaign_value = 160`, `chain_press = 1`, `open_followup = 1`, `walled_prize = 1`, `recover_hp = 45`, `war_siege = 100` (dropping `unit_preservation = 135`, `war_commit_ratio = 135`, `peace_credibility = 480`; preserving `second_front_temperament = -50`, `walls_near_enemy_bonus = 150`, and `scout_find = 350`).
- **`crates/ai/src/rome_opening.rs`:** In `rome_opening_ready`, allow an unwalled, un-garrisoned opening declaration as soon as `melee.len() >= 3 && staged_close >= 2` (retaining the full 3-close + 4th-within-5 check against ranged garrisons).
- **`crates/ai/src/research.rs`:** Raised Hard Rome's `BronzeWorking` and `IronWorking` priority (`200 -> 450`) to unlock Pop-2-founding Legionaries earlier.
- **`crates/ai/src/rome_found_now.rs`, `production.rs`, `military.rs`:** Extended veteran founding search (`MAX_TRAVEL_TURNS = 12`) and peacetime floor (`1` below 6 cities), lifted replacement founder training/buying caps (`own_cities < 6`/`< 7`, cap `8–9`), and expanded peacetime Barbarian XP hunting (`< 8` cities, up to 4/3 hunters).

## Verification

- **Fast Turn-85 local proxy (`256g`, `6200001..6200256`):** Cut Turn-75 stalls (`<= 2` cities) from `44.5% -> 34.4%` (`-10.1 pp`), lifted `t1p <= 25` from `28.2% -> 35.9%`, and lifted `4+ @ T50` from `31.2% -> 38.3%`.
- **Pre-declared untouched 1,024-game 6-player FFA held-out (`ai-bench.yml`, `4adde6d14` vs `origin/master 827369b1c`, `include_faction=rome`, fresh seeds `8200001..8201024`, 0 panics):**
  - Bank 1 (`49463915991`, `8200001..8200512`): `50/512 (9.8%) -> 66/512 (12.9%)` (`+3.1 pp`, `+49/-33`, `VP Share Δ +1.23 pp`).
  - Bank 2 (`49463919609`, `8200513..8201024`): `56/512 (10.9%) -> 69/512 (13.5%)` (`+2.5 pp`, `+53/-40`, `VP Share Δ +0.67 pp`).
  - **Combined 1,024 untouched games:** **`106/1,024 (10.35%) -> 135/1,024 (13.18%)` (`+2.83 pp` / `+27.4%` rel, flips `+102/-73`, exact two-sided McNemar `p = 0.0340`, mean `VP Share Δ +0.95 pp`)**, with all 12 other factions balanced.
- **Unified 3-part `tools/sim/human_bench.py` (`827369b1c` vs `4adde6d14`):** **`Gate: PASS`** — Proxy `16/16 -> 16/16`, Checkpoints `82/224 -> 82/224` (`+0/-0`), 64-salt Recorded Human Games `Gate: PASS` (`rome-2` storm counter `21.9% -> 28.1%`, held-out `rome-3` hybrid/storm counters `+1.6 pp`; note `v6` with `scout_find = 150` failed `rome-2` race `5.6 -> 3.1`, and restoring `scout_find = 350` in `v6b` fixed the replay gate and boosted untouched FFA WR further).
- **Hygiene:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `1,124/1,124` `legatum-ai` unit tests, and `12/12` Easy/Normal `determinism` tape pins unchanged.
