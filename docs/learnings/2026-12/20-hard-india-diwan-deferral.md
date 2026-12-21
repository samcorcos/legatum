# Hard India: Turn-120 Diwan Deferral, `win_plan` Parity & Modern Hard Suite (#2276)

**Date:** 2026-12-20
**Issue / PR:** Closes #2276 / PR #2278 (`gemini/ratchet-india-2276`, Refs #1160)
**Scope:** Hard India only — zero `crates/core` edits, `<= 0` net production lines in `crates/ai/`, Easy/Normal and non-India lobbies unchanged.

## Root Cause
1. **Premature Imperial Diwan rush (Turn 55/60):** `victory/goals.rs::diwan_steps` and `production.rs` began routing Revenue Offices and the 600-Production `ImperialDiwan` at Turn 55–60, starving India's midgame economy, Science, and expansion (median Diwan completion Turn 133).
2. **`win_plan.rs` parity omissions:** `Faction::India` was missing from both multi-front `dogpile_peace` (`win_plan.rs::refine_diplomacy`, present on 10 other factions) and era-current `use_fresh_mil` frontline Gold buys (`win_plan.rs::refine_gold_spending`), and `win_plan` skipped Gold rush-buying `RevenueOffice` (`BuildingKind::Market`, 0 Science/Production yield) even while India's Imperial Diwan goal was open.
3. **Outdated Hard India defaults:** `BUILTIN_HARD_FACTION_DECISIONS` still inherited `campaign_contain_only = 1` (blocking post-core opportunistic campaigns) and lacked modern Hard `air_tech`, `era_entry_percent`, `feudalism_bias`, `industry_tech_bonus`, `unit_preservation`, `peace_credibility`, `surplus_purchase_percent`, and close-out (`chain_press`, `open_followup`, `walled_prize`) settings.

## Changes
1. **`crates/ai/src/params.rs`, `victory/goals.rs`, `production.rs`:** Add `DecisionParams::india_diwan_defer_turn` (default `0`, Hard India `120`) to defer Diwan goal routing and Revenue Office goal bonuses until Turn 120 and cap slow (`> 14`-turn) Diwan builds until Turn 150, plus modern Hard India settings (`air_tech = 400`, `campaign_contain_only = 0`, `conquest_min_cities = 3`, `chain_press = 1`, `era_entry_percent = 45`, `feudalism_bias = 140`, `industry_tech_bonus = 140`, `open_followup = 1`, `peace_credibility = 450`, `surplus_purchase_percent = 260`, `unit_preservation = 135`, `walled_prize = 1`).
2. **`crates/ai/src/search/win_plan.rs`:** Add `Faction::India` to `dogpile_peace` and `use_fresh_mil`, and allow post-Turn-120 unthreatened surplus Gold rush-buys of `RevenueOffice` while India's Imperial Diwan goal is open (mirroring Germany's Ruhr Forge rush-buy).
3. **`crates/sim/tests/pins.json`:** Refresh Hard-only `scripted_hard_city_fire_tape` (`6532560586830812090 -> 17434668272375064916`); Easy/Normal `default_ai_tapes_are_pinned` and all `12/12` `determinism` pins remain byte-identical.

## Verification
- **512-game 6-player Hard FFA screen (`ai-bench.yml` run `50646830493`, `ad97f54dc` vs `9d91b9959`, seeds `114001..114512`, `include_faction=india`, `0/0` panics):**
  - India: **`60/512 (11.7%) -> 70/512 (13.7%)`** (**`+2.0 pp`**, flips `+47/-37`, **`VP Share Δ +0.85 pp`**).
- **Pre-declared untouched 2,048-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, `ad97f54dc` vs pinned `origin/master 9d91b9959`, `include_faction=india`, `0/0` panics):**
  - Batch 1 (`50648491052`, seeds `450001..451024`): **`139/1,024 (13.6%) -> 174/1,024 (17.0%)`** (**`+3.4 pp`**, `+104/-69`, **`p = 0.010`**, `VP Share Δ +0.94 pp`).
  - Batch 2 (`50648493983`, seeds `451025..452048`): **`124/1,024 (12.1%) -> 151/1,024 (14.7%)`** (**`+2.6 pp`**, `+101/-74`, **`p = 0.049`**, `VP Share Δ +0.86 pp`).
  - **Pooled 2,048 games:** **`263/2,048 (12.84%) -> 325/2,048 (15.87%)`** (**`+3.03 pp`** [`+23.6%` relative], flips **`+205/-143`**, exact two-sided McNemar **`p = 0.001047`**, mean **`VP Share Δ +0.90 pp`**). Both 1,024-game batches cleared `p < 0.05` independently.
- **Unified 3-part `tools/sim/human_bench.py` (`7104773c5` vs `ad97f54dc`, `0/0` panics):** **`Gate: PASS`**
  - Proxy-vs-Hard: `16/16 -> 16/16` (`100.0%`, `+0/-0`, `p = 1.0000`).
  - Human-Playtest Checkpoints (14 checkpoints / 224 paired runs): `114/224 (50.9%) -> 114/224 (50.9%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `war-india-sparta-t142` `+3.1` score).
  - Recorded Human Games (replay, 256 runs/mode): `Gate: PASS` across all 35 rows (`hybrid counter 30.9% -> 31.6%`).
- **Tests:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p legatum-ai --lib`, `12/12` `determinism`, and `2/2` `pinned` (`default_ai_tapes_are_pinned` byte-identical).
