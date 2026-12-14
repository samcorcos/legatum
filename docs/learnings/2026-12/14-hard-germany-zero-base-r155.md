# Hard Germany R2 — Zero-Base Hard Replacement Table (Rules 155, #1160)

- **Date:** 2026-12-14
- **Branch:** `gemini/germany-ratchet-r155`
- **Baseline:** `origin/master` `c3c74dbf4ab73e4e08713ca5a9ce3816660b31d5` (`RULES_VERSION` 155, post-Russia -10% #1864)
- **Scope:** Hard Germany only (`crates/ai/src/params.rs`, `-2` net production and total lines in `crates/ai/`, zero `crates/core` edits, all 12/12 Easy/Normal `determinism` tape pins unchanged).

## Diagnosis
Across our post-Rules-155 6-player FFA games (`890` pooled Germany seats: 1,024g census `72/470 = 15.3%`, Rome screen `26/201 = 12.9%`, Aztecs screen `28/219 = 12.8%`), Hard Germany averaged **14.2%** (#12 of 13, trailing #1 Mongols 20.4% and #2 Egypt 20.3%). Inspecting `crates/ai/src/params.rs` showed Hard Germany was still inheriting **47 legacy `BUILTIN_FACTION_DECISIONS` entries** with zero `BUILTIN_HARD_FACTION_DECISIONS` overrides, including `settler_chain_priority = 0`, `second_front_temperament = -10`, `recover_hp = 30`, `research_science_percent = 96`, `research_military_percent = 86`, `walled_quota = 0`, and `HARD_GERMANY_BASE_KNOBS = Knobs::new(35, 62, 75, 100, 25)` (depressed expansion 35 and science 75).

## Changes
1. **Zero-base `BUILTIN_HARD_GERMANY_DECISIONS` (`crates/ai/src/params.rs`):** Replaces the 47 legacy `BUILTIN_FACTION_DECISIONS` entries for Hard Germany only (leaving Easy and Normal Germany on `BUILTIN_FACTION_DECISIONS` so all 12/12 Easy/Normal `determinism` pins stay byte-identical) with 17 non-default Hard genes:
   - Expansion & economy: `settler_open_cities = 6`, `settler_chain_priority = 1200`, `settler_min_site_score = 40`, `production_building_percent = 120`, `research_economy_percent = 115`, `research_science_percent = 115`, `industry_tech_bonus = 100`, `surplus_purchase_percent = 150`.
   - Defense & war discipline: `second_front_temperament = -50`, `walls_near_enemy_bonus = 150`, `unit_preservation = 135`, `recover_hp = 50`, `war_siege = 180`, `storm_forecast = 2`, `conquest_min_cities = 3`, `peace_credibility = 480`, `peace_lean = 50`.
2. **Base knobs:** Updates `HARD_GERMANY_BASE_KNOBS` from `(35, 62, 75, 100, 25)` to `(90, 58, 95, 100, 25)` (wider expansion and higher science while preserving disciplined aggression).
3. **Hygiene & net-zero line budget (`-2` net lines in `crates/ai/`):** Unifies the Hard-only replacement table dispatch in `with_builtin_faction_difficulty`, removes the no-op `("army_hard_extra", 2)` entry (which already equals `DecisionParams::default()`) from both `BUILTIN_HARD_GERMANY_DECISIONS` and `BUILTIN_HARD_BYZANTIUM_DECISIONS`, and removes a duplicated `DecisionsMode` comment block.

## Benchmarks (6-player Hard FFA, random all-13-faction opponents, 0 panics)
- **v1 screen (512g, run `49309600694`, `28c3eeb8b` vs `c3c74dbf4`, seeds `3500001..3500512`):** `59/512 (11.5%) -> 79/512 (15.4%)` (observed `+3.9 pp`, flips `+63/-43`, McNemar `p = 0.064`, `VP Share Δ +0.73 pp`).
- **v2 screen (512g, run `49312772069`, `e3ae82ab0` vs `c3c74dbf4`, seeds `3500001..3500512`):** **`59/512 (11.5%) -> 87/512 (17.0%)` (`+5.5 pp`, flips `+66/-38`, exact McNemar `p = 0.008`, `VP Share Δ +1.22 pp`)**.
- **v2 untouched held-out (1,024g, run `49316427850`, `e3ae82ab0` vs `c3c74dbf4`, fresh seeds `4100001..4101024`, 0 panics):** **`145/1,024 (14.2%) -> 154/1,024 (15.0%)` (observed `+0.9 pp`, flips `+109/-100`, McNemar `p = 0.580`, `VP Share Δ +0.15 pp`)**.
- **Pooled v2 (1,536g):** `204/1,536 (13.3%) -> 241/1,536 (15.7%)` (`+2.4 pp`, flips `+175/-138`, exact two-sided McNemar `p = 0.041`).

## Human-Play Verification (`tools/sim/human_bench.py`)
All three arms against `origin/master` `c3c74dbf4`:
- `--mode proxy`: **`Gate: PASS`** (Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)`, Proxy win rate `0/16 -> 0/16`, 0 panics).
- `--mode checkpoints`: **`Gate: PASS`** (all 14 checkpoints `+0.0 pp`, 0 regressions).
- `--mode replay`: **`Gate: PASS`** (256 recorded human game replays, all pooled metrics `+0.0`, 0 regressions).
