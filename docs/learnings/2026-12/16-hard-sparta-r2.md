# Hard Sparta R2 — Conquest-First Bypass of +50% Tax, Agoge Level-2 Hubs & Veteran Recall Fix (#2011)

- **Date:** 2026-12-16
- **Issue / PR:** Closes #2011, PR #2014 (`gemini/hard-sparta-r3`)
- **Scope:** Hard Sparta only; zero `crates/core` edits; `-6` net total lines (`+183 / -189`) and `-12` net production lines (`+141 / -153`) in `crates/ai/`; Easy/Normal and non-Sparta lobbies bit-identical.

## Diagnosis

Following the post-#2006 1,024-game 6-player FFA census (`49736096152`), Hard Sparta ranked #10 at **14.9%** (`75/503`). Shard telemetry exposed four compounding leaks:

1. **Whole-army veteran recall bug (`goal_sparta_wild.rs::gather_veterans`):** Once `retire_window` opened, `gather_veterans()` iterated over *every* Level-2+ veteran in the empire without limiting to `need`, pulling Sparta's entire veteran army off the frontlines and issuing `Order::SkipUnit` at Agoge cities.
2. **Wasting +50%-taxed Production on 3rd/4th Settlers (`params.rs`):** Under `FactionRule::SpartaPremium`, Settlers and non-military buildings pay +50% Production, whereas military units and war buildings (Agoge, Walls) pay normal cost. Training 4 taxed Settlers starved Sparta's early conquest window, whereas conquering enemy cities yields pre-built Population and buildings at zero tax.
3. **Under-used Agoge Level-2 hubs & opening walled-target stalls (`goal_sparta_wild.rs`, `rome_finish.rs`, `rome_second_war.rs`, `production.rs`):** Every Spartan military unit trained in an Agoge city spawns at Level 2 (+20% strength), yet Hard Sparta only built one Agoge and dropped its training bonus after completing the goal. Meanwhile, Hard Sparta was excluded from Rome's walled-opening no-siege peace (`rome_walled_no_siege_peace`), early T25 `rome_second_war` pivot, `rome_siege_covers`, and early Gold melee buys (`buy_rome_melee`).
4. **2nd-front discipline & `win_plan` parity (`params.rs`, `search/win_plan.rs`, `goal_actions.rs`):** Sparta was missing `second_front_temperament = -50`, `use_fresh_mil` in `win_plan.rs` (`dogpile_peace` already includes Sparta on `master`), and earlier `retire_window` closing (`net + 1 >= target || turn >= 165`).

## Changes

- **`goal_sparta_wild.rs`:** Build Agoges in Hard Sparta's top 2 Production hubs (`650`/`420`) with permanent `+220` training bonus (sharing `agoge_candidates` across `agoge_site` and `agoge_value`); fix `gather_veterans()` on Hard only to sort by `(distance, level, hp, id)` and recall only the `need` closest veterans (Easy/Normal traversal order and lapse behavior unchanged, covered by `gather_veterans_sort_and_limit_are_hard_only`).
- **`goal_actions.rs`:** Hard Sparta `retire_window`/`retire_units` opens at `net + 1 >= target || turn >= 165` and allows closing retirement under threat when `net >= target`.
- **`rome_finish.rs`, `rome_second_war.rs`, `production.rs`:** Extend `rome_walled_no_siege_peace`, T25+ `rome_second_war` pivot, `rome_siege_covers`, `rome_market_pivot`, and early Gold melee buys (`buy_rome_melee`) to Hard Sparta (`sparta_rome_opening > 0`).
- **`params.rs` & `search/win_plan.rs`:** Set `HARD_SPARTA_BASE_KNOBS = (72, 68, 95, 100, 52)` and conquest-first Hard Sparta decisions (`settler_open_cities = 2`, `production_settler_percent = 65`, `army_war_extra = 3`, `second_front_temperament = -50`, `walls_near_enemy_bonus = 200`, `unit_preservation = 135`, `veteran_value_percent = 70`, `storm_forecast = 2`, `war_siege = 180`, `surplus_purchase_percent = 240`, `peace_credibility = 450`, `chivalry_bias = 120`, `feudalism_bias = 140`, `industry_tech_bonus = 140`, `research_economy_percent = 120`, `research_science_percent = 125`, `chain_press = 1`, `open_followup = 1`, `walled_prize = 1`, `escort_home_distance = 0`); add `Faction::Sparta` to `use_fresh_mil` (`dogpile_peace` already includes Sparta on `master`).
- **Line-budget compaction (`goal_sparta_wild.rs`, `goal_actions.rs`, `rome_finish.rs`, `rome_opening.rs`, `rome_second_war.rs`, `goal_sparta_wild_tests.rs`):** Shared `agoge_candidates`, `retire_window`, `open_at`, and `gather_orders` with zero behavioral change to bring `crates/ai/` to `-12` net production / `-6` net total lines.

## Verification

- **512-game fresh screen (`ai-bench.yml` run `49770869272`, `12ebd3262` vs `b6a27c8d5`, `players=6`, `include_faction=sparta`, seeds `10190001..10190512`, 0 panics):**
  - Sparta: **`69/512 (13.5%) -> 87/512 (17.0%)`** (`+3.5 pp`, `+64/-46`, `p = 0.105`, `VP Share Δ +1.07 pp`).
- **Pre-declared untouched 2,048-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, `12ebd3262` vs `b6a27c8d5`, `include_faction=sparta`, seeds `10210001..10212048`, 0 panics):**
  - Block 1 (`49773486706`, `10210001..10210512`): `69/512 (13.5%) -> 90/512 (17.6%)` (`+4.1 pp`, `+60/-39`, `p = 0.044`, `VP Share Δ +1.26 pp`)
  - Block 2 (`49773492646`, `10210513..10211024`): `83/512 (16.2%) -> 96/512 (18.8%)` (`+2.5 pp`, `+70/-57`, `p = 0.287`, `VP Share Δ +1.30 pp`)
  - Block 3 (`49773498569`, `10211025..10211536`): `59/512 (11.5%) -> 80/512 (15.6%)` (`+4.1 pp`, `+66/-45`, `p = 0.057`, `VP Share Δ +1.46 pp`)
  - Block 4 (`49773504581`, `10211537..10212048`): `69/512 (13.5%) -> 99/512 (19.3%)` (`+5.9 pp`, `+70/-40`, `p = 0.005`, `VP Share Δ +2.05 pp`)
  - **Pooled (2,048 games, 4/4 blocks positive):** **`280/2,048 (13.67%) -> 365/2,048 (17.82%)`** (**`+4.15 pp`** / `+30.4%` rel, flips `+266/-181`, exact two-sided McNemar **`p = 0.000068`**, mean **`VP Share Δ +1.518 pp`**).
- **Unified 3-part `tools/sim/human_bench.py` gate (`origin/master ec905b2c3` vs final compacted candidate):**
  - `proxy`: `16/16 (100.0%) -> 16/16 (100.0%)` Hard stop rate (0 panics) — **`Gate: PASS`**
  - `checkpoints`: `99/224 (44.2%) -> 99/224 (44.2%)` (`+0/-0` flips, `war-india-sparta-t142` `+51.9` score) — **`Gate: PASS`**
  - `replay`: `pooled storm counter +4.3 pp` (`21.9% -> 26.2%`), `held_out` `+0.0` across all metrics — **`Gate: PASS`**
- **Hygiene:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `1,139/1,139` `legatum-ai --lib`, `12/12` `determinism`, and `scripted_hard_city_fire_tape_is_pinned` all pass.
