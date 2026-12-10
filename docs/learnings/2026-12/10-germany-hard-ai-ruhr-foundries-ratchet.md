# Hard Germany AI Ratchet: Modernized Profile, Expansion-Safe Food Pricing & Ruhr Foundry Goal Closer (PR #1352, #1351)

**Date:** 2026-12-10  
**Issue / PR:** [#1351](https://github.com/samcorcos/legatum/issues/1351) / [#1352](https://github.com/samcorcos/legatum/pull/1352) (`gemini/germany-ratchet-s1`, Rules 130)

## Root Causes Diagnosed
1. **Stale pre-upkeep Hard Germany profile:** Legacy `Knobs::for_faction(Faction::Germany)` `(15, 59, 48, 100, 0)` and 47 pre-upkeep `BUILTIN_FACTION_DECISIONS` entries (`settler_chain_priority=0`, `walled_quota=0`, `research_science_percent=96`) held Hard Germany back from scaling into its industrial mid-game.
2. **Expansion-inflated `german_industry_food_cost` penalty:** `production.rs::german_industry_food_cost` scaled by `scarcity * (100 + self.knobs.expansion * 2)`. Raising `expansion` from `15` to `85` inadvertently more than doubled the Food penalty on Workshops, Ruhr Foundries, and Factories (`130 -> 270` base), suppressing industrial builds across wide empires.
3. **Ruhr Foundries (`+2` live VP) closure & finishing buys:** `foundry_steps` previously stopped routing cities whenever `> 4` cities lacked a Forge, lacked a `Granary` step for `pop < 4` cities with a Workshop, and `plan_faction_goal` required `gold_left - cost >= reserve` even on finishing Ruhr Foundry buys.

## Changes (Hard Germany only; zero `crates/core` edits)
- **`crates/ai/src/params.rs`:** Added `HARD_GERMANY_BASE_KNOBS` `(85, 58, 95, 100, 32)` and `BUILTIN_HARD_GERMANY_DECISIONS` replacement table (Easy/Normal retain legacy defaults); retired always-off Class B gene `walls_garrison_value` (`#961/#1160/#1351`) for net `-60` production / `-12` total lines in `crates/ai/`.
- **`crates/ai/src/production.rs`:** Capped `self.knobs.expansion.min(15)` in `german_industry_food_cost`, protected active Victory Holds from new Settlers dropping Ruhr Foundries, and added a `wins_now`-only surgical raze when a single captured 0-VP non-capital Forge-less city blocks immediate victory/hold.
- **`crates/ai/src/victory/goals.rs`, `crates/ai/src/goal_forge_heir.rs`, `crates/ai/src/research.rs`:** Uncapped and prioritized `foundry_steps` (Forge-ready -> `pop < 4` Granary -> Workshop), allowed finishing Foundry buys down to `upkeep`, added `IronWorking` via `goal_items`, added `pop < 4` Granary goal share, and extended the early Masonry Sparta guard to Hard Germany.

## Verification
- **6-player FFA paired verification (`ai-bench.yml`, `players=6`, `include_faction=Germany`, seeded random opponents from all 13 `Faction::ALL`, `3c2fa442` -> `e6c1efb8` / `ea45e6e1`, plain Hard with empty search flags, 0 panics across 3,584 games):**
  - **Screen** (`5210001..5210768`, 768 paired games, run [`48562168152`](https://github.com/samcorcos/legatum/actions/runs/48562168152)): Germany `114/768 (14.8%) -> 136/768 (17.7%)` (`+2.9 pp` / `+19.3% rel`, flips `+99/-77`, `p = 0.113`, `VP Share Δ +0.52 pp`).
  - **Untouched held-out verification** (`5410001..5411024`, 1,024 paired games on exact final head `ea45e6e1`, run [`48566875290`](https://github.com/samcorcos/legatum/actions/runs/48566875290)): Germany `170/1,024 (16.6%) -> 183/1,024 (17.9%)` (`+1.3 pp` / `+7.6% rel`, flips `+122/-109`, `p = 0.430`, `VP Share Δ +0.27 pp`).
  - **Pooled (1,792 paired 6p games):** Germany **`284/1,792 (15.8%) -> 319/1,792 (17.8%)`** (observed **`+2.0 pp` / `+12.3% rel`**, flips `+221/-186`, exact two-sided McNemar `p = 0.092`, mean `VP Share Δ +0.38 pp`, `0` panics).
- **Exact-head unified 3-part `tools/sim/human_bench.py` gate (`3c2fa442` -> `ea45e6e1`):** **`Gate: PASS`** — Proxy-vs-Hard `16/16 (100.0%) -> 16/16 (100.0%)` Hard stops (`0/16` Proxy wins, median Hard win turn `T282 -> T260`), Checkpoints `86/224 (38.4%) -> 86/224 (38.4%)` (`+0/-0`, `p = 1.0000`), Recorded human replays (`rome-1/2/3`, 192 runs/mode) `+0.0` across all metrics.
- **Hygiene & pins:** `1,092/1,092` `legatum-ai --lib`, `12/12` `legatum-sim --test determinism`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `tools/gates/check.py --checks-only` all PASS. Easy/Normal `default_ai_tapes_are_pinned` are byte-identical; only the Hard-only `scripted_hard_city_fire_tape` hash in `crates/sim/tests/pins.json` moved (`13751863788722784810 -> 5377825894383109775`).
