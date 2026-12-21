# Hard India R2: Revenue Office Upkeep-Savings Scoring, Walls, Science & Field Army (#2304)

**Date:** 2026-12-21
**Issue / PR:** Closes #2304 / PR #2305 (`gemini/ratchet-india-r2`, Refs #1160)
**Scope:** Hard India only — zero `crates/core` edits, `-4` net production lines in `crates/ai/`, Easy/Normal and non-India lobbies unchanged.

## Root Cause
1. **Revenue Office upkeep savings completely invisible to `production.rs`:** `crates/ai/src/economic_automation.rs` already valued India's Revenue Office (`BuildingKind::Market`) by `city.revenue_office_upkeep_savings`, but `crates/ai/src/production.rs` scored it as a flat generic Market (`+3` Gold), completely ignoring the city-upkeep cancellation. In the 2,048-game census, Hard India's Revenue Office coverage sat at only `41.9%` at Turn 100 and its Tribute-card yield trailed the field by `-55%`.
2. **Midgame science, defense, and field-army deficit:** Hard India trailed the field in total techs (`40.66` vs `42.12`) and lost `2x` as many young cities (`1.75` vs `0.89`) while running default `walls_near_enemy_bonus = 150`, `research_science_percent = 100`, `scribe_bias = 0`, `army_hard_extra = 0`, `army_war_extra = 0`, and `war_siege = 180`.

## Changes
1. **`crates/ai/src/production.rs` & `crates/ai/src/params.rs` (`india_office_savings = 1`):**
   - Add independently ablatable `DecisionParams::india_office_savings` (`default 0`, Hard India `1`, Easy/Normal `0`).
   - Add `Planner::india_office_savings(&self, c)` returning `c.revenue_office_upkeep_savings` when `self.params.decisions.india_office_savings != 0`, adding `savings * 80` to `BuildingKind::Market` scoring and `+ savings` to the `unfunded_troop` Gold-building fallback.
   - Update Hard India's `BUILTIN_HARD_FACTION_DECISIONS` in `params.rs`: `india_office_savings = 1`, `walls_near_enemy_bonus = 220`, `research_science_percent = 135`, `scribe_bias = 120`, `army_hard_extra = 2`, `army_war_extra = 2`, `war_siege = 220`.
   - Add unit test `hard_india_revenue_office_scores_upkeep_savings_and_ablates` and update `hard_india_defaults_preserve_easy_normal_and_respect_explicit_overrides`.
2. **`crates/ai/src/{decisive_buy.rs, victory.rs, siege_buy.rs}` (`#1160` net-zero line budget, `-4` net production lines in `crates/ai/`):**
   - Deduplicate `decisive_buy.rs::bought_plane` (`-16` lines), `victory.rs::city_great_work_counts` (`-13` lines), and `siege_buy.rs::equip_siege` / `siege_buyable` (`-10` lines) with zero behavioral change and zero comment stripping.

## Verification
- **1,024-game 6-player Hard FFA screening (`ai-bench.yml`, `7a5587dcf` vs `067cb4b50`, `include_faction=india`, `0/0` panics — not counted in held-out):**
  - Batch 1 (`50768397039`, seeds `978000..978511`): `75 -> 97 / 512` (`+4.3 pp`, `p = 0.025`, `VP Share Δ +0.69 pp`).
  - Batch 2 (`50770153955`, seeds `992000..992511`): `84 -> 91 / 512` (`+1.4 pp`).
  - Pooled screening: `159 -> 188 / 1,024` (`15.5% -> 18.4%`, `+2.83 pp`, `+102/-73`, `p = 0.034`, `VP Share Δ +0.32 pp`).
- **Pre-declared untouched 2,048-game 6-player all-13-faction Hard FFA held-out (`#2304`, `ai-bench.yml`, `7a5587dcf` vs pinned `origin/master 067cb4b50`, `include_faction=india`, `0/0` panics):**
  - Batch 1 (`50771466082`, seeds `840000..841023`): **`160/1,024 (15.6%) -> 167/1,024 (16.3%)`** (`+0.7 pp`, `+108/-101`, `VP Share Δ +0.27 pp`).
  - Batch 2 (`50771471684`, seeds `842000..843023`): **`141/1,024 (13.8%) -> 183/1,024 (17.9%)`** (**`+4.1 pp`**, `+124/-82`, **`p = 0.004`**, `VP Share Δ +0.68 pp`).
  - **Pooled 2,048 games:** **`301/2,048 (14.70%) -> 350/2,048 (17.09%)`** (**`+2.39 pp`** [`+16.3%` relative], flips **`+232/-183`**, exact two-sided McNemar **`p = 0.01835`**, mean **`VP Share Δ +0.48 pp`**).
- **Unified 3-part `tools/sim/human_bench.py` (`067cb4b50` vs final head, `0/0` panics):** **`Gate: PASS`**
  - Proxy-vs-Hard: `16/16 -> 16/16` (`100.0%`, `+0/-0`, `p = 1.0000`, proxy survival `43.8% -> 31.2%`, median Hard win turn `T284 -> T267`).
  - Human-Playtest Checkpoints (14 checkpoints / 224 paired runs): `114/224 (50.9%) -> 114/224 (50.9%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `aztecs-hold-chalco-texcoco` `+6.9` score, `war-india-sparta-t142` `-9.4` score, both `16/16`).
  - Recorded Human Games (replay, 256 runs/mode): `Gate: PASS` across all 35 rows (`hybrid counter 31.6% -> 31.6%`, `storm counter 32.8% -> 32.8%`, `held_out race cities 5.4 -> 5.6`).
- **Tests:** `cargo fmt --all --check`, `cargo clippy -p legatum-ai -p legatum-sim --all-targets -- -D warnings` (0 warnings), `cargo test --release -p legatum-ai --lib` (`1,178/1,178` pass), `cargo test --release -p legatum-sim --test determinism` (`12/12` pass), and Hard-only tape pins refreshed (`crates/sim/tests/pins.json` `scripted_hard_city_fire_tape` `17434668272375064916 -> 16117547311459720235`, `crates/wasm/src/lib.rs` Hard turn-3 replay pins; Easy/Normal `default_ai_tapes` byte-identical).
