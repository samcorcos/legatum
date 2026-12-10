# Hard Inca AI Ratchet: Imperial Granaries Food Engine, Free Upgrades & Hold Stability (PR #1296, #1287)

**Date:** 2026-12-10  
**Issue / PR:** [#1287](https://github.com/samcorcos/legatum/issues/1287) / [#1296](https://github.com/samcorcos/legatum/pull/1296) (`gemini/inca-ratchet-s1`, Rules 127)

## Root Causes Diagnosed
1. **Spearman <-> `retire_obsolete` / free-upgrade bottleneck:** Moneyless Inca (`data::no_gold_rules`) gets free 0-Gold unit upgrades when a city can upgrade a unit, but Hard Inca lacked proactive rotation of idle field units back to cities for free upgrades and had `win_plan` skipping 0-Gold upgrades.
2. **Imperial Granaries (`+100` net Food live +2 VP) & 50-tech `ScienceConversion::Food` oscillator:** Safe cities were not flipping onto `IndustryProject::Food` to close or protect a Victory Hold, and once all 50 techs were researched, Hard Inca oscillated between `ScienceConversion::Food` and `Production` during a hold, dropping Imperial Granaries mid-hold.
3. **2-front dogpile vulnerability & Rules 127 Warak'aq (`Archer`):** Hard Inca stayed in losing 2-front wars without dogpile peace override in `win_plan::refine_diplomacy`, and under Rules 127 (`#1300`) Warak'aq moved to `UnitKind::Archer` (Turn 1 Ancient ranged unit).

## Changes (Hard Inca only; zero `crates/core` edits)
- **`crates/ai/src/params.rs`:** Added `HARD_INCA_BASE_KNOBS` (`Knobs::new(78, 60, 95, 100, 42)`) and Hard-only `BUILTIN_HARD_FACTION_DECISIONS` entries (`production_building_percent=120`, `production_settler_percent=120`, `research_science_percent=115`, `walls_near_enemy_bonus=150`, `war_siege=220`, `storm_forecast=2`, `second_front_temperament=-50`, `conquest_min_cities=3`, `peace_credibility=400`, `recover_hp=50`). Easy/Normal unchanged.
- **`crates/ai/src/victory.rs`, `crates/ai/src/production.rs`, `crates/ai/src/research.rs`, `crates/ai/src/search/value_fn.rs`:** Added `plan_inca_granaries_projects` to flip safe cities onto `IndustryProject::Food` only when closing or protecting a Victory Hold (without oscillating), stabilized 50-tech `ScienceConversion::Food` vs `Production` during holds, and valued Food/Granary buildings for Imperial Granaries.
- **`crates/ai/src/military.rs`, `crates/ai/src/search/win_plan.rs`, `crates/ai/src/civilians.rs`, `crates/ai/src/supply_value.rs`:** Enabled free 0-Gold upgrade rotation & Warak'aq ranged share, added `no_gold` to `win_plan::refine_diplomacy` 2-front dogpile peace override, and improved ring-1 strategic settling.
- **`#1160` net-zero `crates/ai/` line budget:** Retired dead reserved-Japan `crates/ai/src/goal_sakoku.rs` (unreachable by any `Faction::ALL` faction or scenario) and always-off Class B gene `early_settler_escort` (`#1124`), achieving net `-35` production lines and `-367` total lines in `crates/ai/`.

## Verification
- **Untouched 1,024-game all-13-faction paired held-out verification (`1ff86a12` -> `046c43c2`, 0 panics across 2,048 games):**
  - Bank A (`4110001..4110512`, run [`48548381510`](https://github.com/samcorcos/legatum/actions/runs/48548381510), `Inca,Russia,India,Athens,Sparta,Celts,Aztecs,Switzerland`): Inca `33/512 (6.4%) -> 37/512 (7.2%)` (`+0.8 pp`, flips `+30/-26`, `VP Share Δ +1.02 pp`).
  - Bank B (`4120001..4120512`, run [`48548386195`](https://github.com/samcorcos/legatum/actions/runs/48548386195), `Inca,Russia,Rome,Egypt,Byzantium,Germany,Mongols,Athens`): Inca `27/512 (5.3%) -> 37/512 (7.2%)` (`+2.0 pp`, flips `+29/-19`, `VP Share Δ +0.63 pp`).
  - **Pooled (1,024 paired games, all 13 factions):** Inca `60/1,024 (5.9%) -> 74/1,024 (7.2%)` (`+1.4 pp` / `+23.3% rel`, flips `+59/-45`, mean `VP Share Δ +0.83 pp`, `0` panics).
- **Unified 3-part `tools/sim/human_bench.py` gate (`1ff86a12` -> final head):** `Gate: PASS` — bit-identical across 16 Proxy-vs-Hard games (`16/16` Hard stops, `0/16` Proxy wins), 14/14 human checkpoints (`86/224 -> 86/224`, `+0/-0`), and all 3 recorded human replays × 64 salts (`192` runs, `+0.0` across all metrics).
- **Hygiene & pins:** `1,084/1,084` `legatum-ai --lib` tests, `12/12` `legatum-sim --test determinism` Easy/Normal tape pins, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `tools/gates/check.py --checks-only` all PASS.
