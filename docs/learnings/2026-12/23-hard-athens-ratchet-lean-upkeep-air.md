# Hard Athens Ratchet: Lean Upkeep, Infrastructure Scaling & Air-Closer Package (#2663 / PR #2668)

**Date:** 2026-12-23
**Issue / PR / Branch:** [#2663](https://github.com/samcorcos/legatum/issues/2663) (Refs [#1160](https://github.com/samcorcos/legatum/issues/1160)) / [#2668](https://github.com/samcorcos/legatum/pull/2668) / `gemini/hard-athens-2663`
**Scope:** Hard Athens only (`crates/ai/src/params.rs` — zero `crates/core` edits, Easy/Normal bit-identical, `-4` net total lines and `-6` net production lines in `crates/ai/`).

## Diagnosis
In the fresh 1,024-game 6-player FFA all-13-faction Hard census on `c7e19b76eb92b8866f16d670215aed5243cff021` (run `51203183654`, seeds `2200001..2201024`, 0 panics), **Hard Athens** ranked **#12 at `14.29%` (`65/455`)** despite **#2 survival (`Alive% = 85.3%`)** and **tied #1 tech (`42.9`)**, with the lowest `WR|Alv` in the game (`16.8%`).

Inspection of `crates/ai/src/params.rs` revealed why:
- `HARD_ATHENS_BASE_KNOBS` had `economy = 90` (the only Hard faction below `100`) and `aggression = 52`.
- `BUILTIN_HARD_ATHENS_DECISIONS` actively damped `production_building_percent = 95` and `production_military_percent = 95`, set `settler_open_cities = 5` and `war_siege = 120`, and omitted the modern Hard conversion and closer genes (`air_tech = 400`, `storm_forecast = 2`, `campaign_march_patience = 12`, `chain_press = 1`, `open_followup = 1`, `walled_prize = 1`, `unit_preservation = 135..140`, `peace_credibility = 450`, `conquest_min_cities = 3`, `surplus_purchase_percent = 280`).

## Screening Iterations (512 paired 6p FFA games, `include_faction=athens`, seeds `2220001..2220512`, base `c7e19b76e`)
1. **v1 (`19784b95a`, run `51208883360`):** Kept `HARD_ATHENS_BASE_KNOBS` unchanged, raised `production_building_percent` (`95 -> 120`), `production_military_percent` (`95 -> 110`), `army_war_extra` (`0 -> 2`), and added modern siege/air genes. **Result:** `72/512 (14.06%) -> 79/512 (15.43%)` (`+1.37 pp` observed, `VP Share 16.47% -> 16.70%`, `p = 0.5546`), but `Bld` stayed flat (`52.5 -> 52.4`) and `>=T160%` deaths rose (`12.1% -> 14.5%`).
2. **v2 (`6646edc2f`, run `51350395041` — failed ablation):** Raised `HARD_ATHENS_BASE_KNOBS` military (`48 -> 68`), added `army_hard_extra = 3`, and removed `conquest_min_cities = 3` and `surplus_purchase_percent = 240`. **Result:** regressed to `69/512 (13.48%)` (`-0.59 pp`, `VP Share 16.47% -> 16.12%`, `p = 0.8358`). **Lesson:** Athens's weak Markets (`+1` Gold instead of `+3`) cannot sustain heavy standing-army upkeep; military weight must stay lean (`48`, `army_war_extra = 0`).
3. **v3 (`e9e3304d8` / compacted `2d59a141c`, run `51353689008`):** Kept lean military (`military = 48`, `army_war_extra = 0`, default `production_military_percent = 100`), raised `economy` (`90 -> 100`), tightened `aggression` (`52 -> 45`), pushed `production_building_percent = 130`, `surplus_purchase_percent = 280`, `walls_near_enemy_bonus = 220`, `unit_preservation = 140`, `research_science_percent = 130`, `research_economy_percent = 120`, `settler_open_cities = 6`, `conquest_min_cities = 3`, `peace_credibility = 450`, and the full siege/air closer package (`air_tech = 400`, `storm_forecast = 2`, `war_siege = 220`, `campaign_march_patience = 12`, `chain_press = 1`, `open_followup = 1`, `walled_prize = 1`). **Result:** `72/512 (14.06%) -> 92/512 (17.97%)` (**`+3.91 pp` observed**, flips `+60/-40`, `p = 0.0569`, `Alive% 80.3% -> 81.6%`, `VP Share 16.47% -> 17.48%` [`+1.01 pp`], 0 panics).

## Untouched Held-Out Verification & Ship Gates (`2d59a141c` vs `origin/master bb7ee481e`)
- **1,024-game untouched held-out (`ai-bench.yml` run `51357124343`, `include_faction=athens`, seeds `2300001..2301024`, 0 panics, 0 non-Athens lobby diffs):**
  - **WR:** `167/1024 (16.31%) -> 183/1024 (17.87%)` (**`+1.56 pp` observed**, flips `+126/-110`, exact two-sided McNemar `p = 0.3289`)
  - **Alive%:** `80.3% -> 81.5%` (`+1.2 pp`)
  - **VP Share:** `17.07% -> 17.45%` (`+0.38 pp`)
  - **Pooled across screen + held-out (1,536 paired games):** `239/1536 (15.56%) -> 275/1536 (17.90%)` (`+2.34 pp` observed, flips `+186/-150`, `p = 0.055`).
- **Unified 3-part `tools/sim/human_bench.py` (`bb7ee481e` vs `2d59a141c`):**
  - `proxy`: `16/16 (100.0%) -> 16/16 (100.0%, +0.0 pp, p = 1.0000)` — **`Gate: PASS`**
  - `checkpoints`: `192` runs (`stop_leader +0.0 pp`, `timing_push +0.0 pp`, `defense -1.0 pp`) — **`Gate: PASS`**
  - `replay`: `256` pooled runs (`rome-3 held_out storm counter +1.6 pp`, all other metrics `+0.0`) — **`Gate: PASS`**
- **Hygiene & pins:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p legatum-ai --lib params`, `cargo test --release -p legatum-sim --test determinism` (`12/12` pass, Easy/Normal `default_ai_tapes` byte-identical; only the Hard-only `scripted_hard_city_fire_tape` pin refreshed `16117547311459720235 -> 605740184665161556`), and `python3 tools/gates/check.py --checks-only --base origin/master HEAD` all pass. `git diff --numstat origin/master -- crates/ai`: `36 insertions, 40 deletions` (`-4` net lines, `-6` production lines via compacting the Hard replacement table lookup in `params.rs`).
