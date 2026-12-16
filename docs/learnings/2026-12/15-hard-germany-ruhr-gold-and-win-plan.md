# Hard Germany: Ruhr Foundries rush-buying, 50% Gold project, and strategic planner upgrades (#1965)

**Date:** 2026-12-15  
**PR:** #1966 (`gemini/hard-germany-r2`, Hard Germany only; zero `crates/core` edits; `-1` net line in `crates/ai/`)

## Diagnosis

Shard telemetry across 6-player Hard FFA games showed Hard Germany sitting in the bottom tier (~13.6–14.8% WR) despite strong survival (~77%), end-game cities (~7.6), and tech (~38–39):

1. **Ruhr Foundries (+2 VP) rarely completed (~9–11% of games).** When Hard Germany completed Ruhr Foundries, it won ~50% of games (vs. ~11% without it), yet Germany was missing from `want_core` (`Granary`/`Mill`/`Supermarket` + Prod/Sci/Gold buildings), gave low prerequisite share to `Workshop` (`35%`) and `Granary` (`25%`, only after Workshop), had no `IronWorking` priority, and did not rush-buy missing Forges/Workshops in `win_plan.rs`.
2. **Strategic-planner & campaign gaps.** Unlike seven other Hard factions on the `dogpile_peace` list (`Mongols`, `Rome`, `Inca`, `Sparta`, `Byzantium`, `Aztecs`, `Switzerland`), Hard Germany was absent from `win_plan.rs` multi-front `dogpile_peace`, and unlike `Byzantium`, `Rome`, and `Aztecs` (plus a separate `Switzerland` condition) was absent from era-current `use_fresh_mil` Gold buying (causing Gold purchases of obsolete units instead of era-current troops/Panzers). Germany was also hardcoded out of non-containment `campaign_target_for` in `military.rs` and defaulted idle cities to the 25% Science project instead of Germany's 50% Gold project when below 1,200 Gold.

## What Changed (Hard Germany Only, `-1` Net Line in `crates/ai/`)

- **`crates/ai/src/search/win_plan.rs`:** Added `Faction::Germany` to multi-front `dogpile_peace` and era-current `use_fresh_mil` Gold buying, lowered the unthreatened economic Gold-buy threshold (checking no threatened cities, including during war) from `380 -> 260` while Ruhr Foundries is pending (`view.faction_goal.as_ref().is_some_and(|g| !g.done)` so disabled `GermanyGoal` ablations stay excluded), and gave `Forge`/`Workshop` a `3×` ROI boost (allowing Gold rush-buy even when already under construction). Added a unit test verifying queued `Workshop` rush-buying with pending, completed, and disabled (`None`) goals, and updated the Swiss obsolete-unit control test to use `Faction::India` as the non-`use_fresh_mil` control.
- **`crates/ai/src/production.rs`:** Added Hard Germany to `core_factions` and `Granary | Mill | Supermarket` in `want_core` (offsetting Germany's `-1 Food` production-building drawback and accelerating Pop 4 for Forges), and preferred Germany's 50% Gold idle project when treasury is under `1,200` Gold.
- **`crates/ai/src/goal_forge_heir.rs` & `crates/ai/src/research.rs`:** Raised Hard Germany's Ruhr Foundries prerequisite shares (`Granary 25% -> 50%` for Pop `< 4` without requiring Workshop first; `Workshop 35% -> 65%`) and added `+200` `IronWorking` research priority.
- **`crates/ai/src/military.rs` & `crates/ai/src/params.rs`:** Unblocked `campaign_target_for` for Hard Germany only (preserving Easy/Normal bit-identically), tuned `HARD_GERMANY_BASE_KNOBS` to `(90, 60, 95, 100, 32)`, and refined `BUILTIN_HARD_GERMANY_DECISIONS` (`feudalism_bias = 140`, `industry_tech_bonus = 150`, `peace_credibility = 450`, `production_settler_percent = 120`, `second_front_temperament = -60`, `surplus_purchase_percent = 280`, `unit_preservation = 140`, `war_siege = 220`, dropping `peace_lean = 50`).
- **Line budget & hygiene:** Compacted redundant `legatum_core::` type qualifiers across `goal_forge_heir.rs`, `research.rs`, and `win_plan.rs` to land at `-1` net total line (`+135 / -136`) across `crates/ai/` with zero behavior change on standard games from the benchmarked candidate.

## Verification

- **Earlier screens & ablations:** Earlier v1–v15 iterations and failed screens (including the reverted `campaign_target_for` ablation and pop-2 raze test) are recorded in [#1965](https://github.com/samcorcos/legatum/issues/1965).
- **Fresh 512-game 6-player FFA screen (`ai-bench.yml`, run `49670148355`, `cc1e044be` vs `5272d94a6`, `include_faction=germany`, seeds `9660001..9660512`, 0 panics):** `73/512 (14.3%) -> 82/512 (16.0%)` (`+1.8 pp`, `+52/-43`, `VP Share Δ +0.74 pp`).
- **Pre-declared untouched 2,048-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, `cc1e044be` vs `origin/master 5272d94a6`, `include_faction=germany`, fresh seeds `9670001..9672048`, 0 panics):**
  - Block 1 (`49673444199`, `9670001..9670512`): `79/512 (15.4%) -> 97/512 (18.9%)` (`+3.5 pp`, `+62/-44`, `VP Share Δ +1.36 pp`).
  - Block 2 (`49673449678`, `9670513..9671024`): `73/512 (14.3%) -> 89/512 (17.4%)` (`+3.1 pp`, `+54/-38`, `VP Share Δ +0.53 pp`).
  - Block 3 (`49673454261`, `9671025..9671536`): `81/512 (15.8%) -> 85/512 (16.6%)` (`+0.8 pp`, `+53/-49`, `VP Share Δ +0.64 pp`).
  - Block 4 (`49673458677`, `9671537..9672048`): `70/512 (13.7%) -> 83/512 (16.2%)` (`+2.5 pp`, `+58/-45`, `VP Share Δ +0.30 pp`).
  - **Combined 2,048 untouched games (4/4 blocks positive on WR and VP Share):** **`303/2,048 (14.79%) -> 354/2,048 (17.29%)` (`+2.49 pp` / `+16.8%` rel, flips `+227/-176`, exact two-sided McNemar `p = 0.0127`, mean `VP Share Δ +0.71 pp`, 0 panics)**.
- **Unified 3-part `tools/sim/human_bench.py` on the integrated head (`0fd0a797` vs `c420fbb5e`, identical planner code to final docs-only commit):** **`Gate: PASS`** across all 3 arms — Proxy `16/16 -> 16/16` (`0/16 -> 0/16`, 0 panics), Checkpoints `89/224 -> 89/224` (`+0/-0`, 0 regressions), Recorded Human Games `Gate: PASS` (`+0.0` across 256 runs/mode). (Prior pre-`#1970` integration run `5272d94a6` vs `a35f7d920` also passed with `82/224 -> 82/224` Checkpoints.)
- **Hygiene:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `1,129/1,129` `legatum-ai` unit tests, and `12/12` Easy/Normal `determinism` tape pins unchanged (`scripted_hard_city_fire_tape_is_pinned` refreshed for Hard Germany on `0fd0a797` -> `13297327178255229297`).
