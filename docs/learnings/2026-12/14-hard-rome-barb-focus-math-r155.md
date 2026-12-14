# Hard Rome R155 — Barbarian Frontier XP Hunt, Mathematics/Legionary Rush, and Retire `rome_drill` (Refs #1049, #1160)

- **Date:** 2026-12-14
- **Branch:** `gemini/rome-ratchet-r155`
- **Baseline:** `origin/master` `c3c74dbf4ab73e4e08713ca5a9ce3816660b31d5` (`RULES_VERSION` 155)
- **Scope:** Hard Rome only — zero `crates/core` edits, `-128` net total lines (`<= 0` production lines) in `crates/ai/`, all 12/12 Easy/Normal `determinism` pins and `scripted_hard_city_fire_tape` unchanged.

## Diagnosis & Changes
1. **Fix `rome_barbarian_xp_hunt` & `clear_barbarian_camps` staging bug (`crates/ai/src/military.rs`, `barbarians.rs`, `params.rs`):** `campaign_staging_spot(u, h, 1)` rejected every tile adjacent to a guarded barbarian camp or roaming barbarian due to `exposure_at == 0`. Adds `rome_barbarian_focus = 1` with `rome_barbarian_staging_spot` (ignoring barbarian exposure while still avoiding at-war rival empire fire) and lets idle level-1/2 melee veterans farm nearby frontier camps for Gold + Colonia Victrix XP.
2. **Retire dead `rome_drill` (`crates/ai/src/rome_drill.rs`, `rome_drill_tests.rs`, `lib.rs`):** Removes `-269` lines of dead drill-rotation code (`-166` prod / `-103` test).
3. **Prioritize Mathematics ahead of Iron Working (`crates/ai/src/research.rs`):** Unconditionally boosts `TechId::Mathematics` (`+240`, ahead of `IronWorking` `+150`) and removes the `has_reachable_enemy_city()` gate on `Engineering` (`+150`) and `Machinery` (`+150`) so Hard Rome unlocks Legionary Pop-2 founders and Siege earlier.
4. **Hard Rome tuning & no-op cleanup (`crates/ai/src/params.rs`, `rome_found_now.rs`):** Tunes `production_building_percent = 125`, `research_science_percent = 120`, `research_economy_percent = 115`, `peace_lean = 50`, `min_seat_war_odds = 12`, `era_entry_percent = 60`, and removes two no-op entries (`conquest_min_cities = 2`, `army_hard_extra = 2`, both equal to `DecisionParams::default()`).

## Failed / Superseded Hypotheses (512g 6-player Hard FFA, seeds `3300001..3300512`)
- **v1** (`army_hard_extra=3, strike_eagerness=0, recover_hp=50, conquest_min_cities=3`): `+0.2 pp` (`VP Share +0.90 pp`).
- **v2** (stripping 13 protective Hard genes): `+0.8 pp` WR, but shard telemetry showed survival crashed `76.6% -> 61.7%` (`-14.9 pp`).
- **v3** (v2 + `HARD_ROME_BASE_KNOBS(95,72,95,95,50)`): `+0.4 pp` (`VP Share +0.25 pp`).
- **v4** (peeling a recruit away from `has_open_target` + extending melee stream to T120): `-0.4 pp`.
- **v5** (disabling `rome_second_war = 0`): `-0.4 pp` (lost mid-game conquest momentum).
- **v6** (restoring protective genes + `army_hard_extra=2, building=120, econ=115`): `+0.8 pp` (`VP Share +0.40 pp`).
- **v7** (v6 + Mathematics rush): `+1.0 pp` (`VP Share +0.50 pp`).
- **v8** (v7 + `peace_lean=35, min_seat_war_odds=12`, unconditional Engineering/Machinery): `+0.8 pp` (`VP Share +0.67 pp`).

## Final Benchmarks — v9 (6-player Hard FFA, random all-13-faction opponents, 0 panics)
- **512g screen** (`ai-bench.yml` run `49320021014`, `9fee337d7` vs `c3c74dbf4`, seeds `3300001..3300512`):
  - Rome: **`62/512 (12.1%) -> 68/512 (13.3%)`** (observed **`+1.2 pp`**, flips `+52/-46`, McNemar `p = 0.614`, **`VP Share Δ +0.92 pp`**)
- **1,024g untouched held-out** (`ai-bench.yml` run `49323426659`, `9fee337d7` vs `c3c74dbf4`, fresh seeds `4200001..4201024`):
  - Rome: **`130/1,024 (12.7%) -> 135/1,024 (13.2%)`** (observed **`+0.5 pp`**, flips `+108/-103`, McNemar `p = 0.783`, **`VP Share Δ +0.20 pp`**)
- **Pooled 1,536g:** `192/1,536 (12.5%) -> 203/1,536 (13.2%)` (observed `+0.7 pp`, flips `+160/-149`).

## Human-Play Verification (`tools/sim/human_bench.py`)
All three arms against `origin/master` `c3c74dbf4`:
- `--mode proxy`: **`Gate: PASS`** (`16/16 -> 16/16` Hard stop rate, `0/16` Proxy wins, 0 panics).
- `--mode checkpoints`: **`Gate: PASS`** (14/14 checkpoints `+0.0 pp`, 0 regressions).
- `--mode replay`: **`Gate: PASS`** (256 recorded human game replays; held-out `rome-3` race cities `3.0 -> 4.3`, `+1.3`).
