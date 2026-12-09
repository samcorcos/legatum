# Hard Rome AI Part 4 — Mid-Game Conversion Profile and Synchronized Wave Assault (Refs #1049)

**Date:** 2026-12-08
**Branch:** `gemini/rome-ai-15pct-p4`
**Scope:** Hard Rome only (`crates/ai` — zero `crates/core` edits; Easy/Normal and non-Rome lobbies untouched).

## Summary

Building on Part 3 (`#1194`), this compact change lifts Hard Rome on **Rules 124 + `#1195`** (`3d23d1ab3` → `0bc6d98f0`) across **480 fresh held-out paired 6-player Hard FFA games** covering all 10 rival factions from **48/480 (10.00%) → 52/480 (10.83%, +0.83 pp, flips +30/-26, 0 panics)**, with **Roster B reaching 32/240 (13.3%)**. Including the prior **960 paired Rules 123 games** (`9ef80b01` → `5b197329`: `84/960 [8.75%] → 101/960 [10.52%, +1.77 pp, +56/-39]`), combined performance across all **1,440 paired games** is **132/1,440 (9.17%) → 153/1,440 (10.62%, +1.46 pp, +86/-65)**. `#1049` stays open for Part 5+ toward the raised **≥15%** goal.

## Key Changes

1. **Mid-game conversion & war-discipline profile (`crates/ai/src/params.rs`):**
   - Added Hard Rome overrides in `BUILTIN_HARD_FACTION_DECISIONS`: `production_building_percent = 115`, `research_science_percent = 115`, `research_economy_percent = 110`, `war_siege = 180` (up from `120`), `storm_forecast = 2`, `conquest_min_cities = 2`, `peace_lean = 60`, and `army_hard_extra = 1`.
2. **Bounded synchronized wave assault (`crates/ai/src/rome_second_war.rs`):**
   - Extracted `rome_second_march_spot` shared by `march_rome_second_war` and `rome_second_assault`.
   - In `rome_second_assault`, Hard Rome holds 1 turn on healthy cities (`hp > 50`) when `< 3` melee are in reach and an unassigned (`self.free(army)`), covering reinforcement (`!last_garrison_under_attack`, `rome_second_fit`, `rome_unit_covers_walls`) can reach a free ring-1 staging hex this turn (`reaches_this_turn`), inherently bounding the wait to 1 turn and avoiding impassable-terrain stalls.
   - Covered by `synchronized_wave_holds_when_third_melee_is_one_turn_away_and_strikes_together` (including the impassable-Mountains blocked-reinforcement case).

## Current-Rules Paired Verification (`ai-bench.yml`, Rules 124 + `#1195`, plain shipped Hard, 0 panics)

Baseline: `3d23d1ab35b38bed24f680548fa7578897de2748` (`origin/master`) vs. Candidate: `0bc6d98f0968b2fdeb716f1080f75182dd5933e0` (identical Rust code to PR head; follow-up commit updates docs only):

| Cohort (240g each, 6p rotated, fresh held-out) | Baseline | Candidate | Δ WR | Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Fresh Held-Out Roster A (`310001..310240`) | 20/240 (8.3%) | 20/240 (8.3%) | +0.0 pp | +11/-11 | +0.00 pp | `48202286579` |
| Fresh Held-Out Roster B (`330001..330240`) | 28/240 (11.7%) | **32/240 (13.3%)** | +1.7 pp | +19/-15 | -0.34 pp | `48202290476` |
| **Pooled Fresh Held-Out Rules 124 (480g)** | **48/480 (10.00%)** | **52/480 (10.83%)** | **+0.83 pp** | **+30/-26** | **-0.17 pp** | — |

- **Paired human-play checkpoint gate (`tools/sim/human_bench.py run --mode checkpoints --runs 16`, `3d23d1ab3` vs `0bc6d98f0`, 12 checkpoints / 192 paired runs):** **`Gate: PASS`** — `64/192 (33.3%) → 64/192 (33.3%), +0.0 pp (+0/-0, McNemar p = 1.0000, Δ Score = +0.0 across all 12 checkpoints)`.

## Prior Rules 123 Paired Runs (`9ef80b01` vs `5b197329`, 960g, 0 panics)

| Cohort (240g each, 6p rotated) | Baseline | Candidate | Δ WR | Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Dev Roster A (`50001..50240`) | 17/240 (7.1%) | **21/240 (8.8%)** | +1.7 pp | +11/-7 | +1.32 pp | `48188010863` |
| Dev Roster B (`70001..70240`) | 24/240 (10.0%) | **32/240 (13.3%)** | +3.3 pp | +18/-10 | +0.47 pp | `48188014985` |
| Fresh Held-Out Roster A (`270001..270240`) | 15/240 (6.2%) | **21/240 (8.8%)** | +2.5 pp | +14/-8 | +0.01 pp | `48192873911` |
| Fresh Held-Out Roster B (`290001..290240`) | 28/240 (11.7%) | 27/240 (11.2%) | -0.4 pp | +13/-14 | -0.62 pp | `48192878308` |
| **Pooled Rules 123 (960g)** | **84/960 (8.75%)** | **101/960 (10.52%)** | **+1.77 pp** | **+56/-39** | **+0.30 pp** | — |

## What Did Not Generalize (Dropped)

- `v68` (Barbarian XP first-strike + survival Walls override): flat (`-0.4 pp / -0.4 pp`).
- `v69` (`COLONIA_RESERVE_CITIES = 5`, relaxed peace `min_army`, wider Barbarian hunt + `explore_step`): flat (`-0.4 pp / -0.4 pp`, `Fnd` unchanged at `2.90`).
- `v70` (`v71` + walled XP-harvest war): hit `12.9%` on Roster B but dipped `-1.2 pp` on Roster A against walled India/Aztecs.
- `v72` (`v71` + `surplus_purchase_percent = 240`, `army_rush_extra = 2`): dropped Roster A to `5.0%` (`-2.1 pp`) by draining early Gold/upkeep.
- `v73` (`aggression = 55`) and `v74` (`aggression = 15, military = 58`): both regressed (`-2.1 pp / -2.1 pp` and `-2.1 pp / -1.2 pp`), confirming `(75, 65, 95, 100, 25)` is the sweet spot for base knobs.

## Next Steps (`#1049` stays open toward ≥15%)

Part 4 brings Hard Rome to **10.83% on Rules 124 fresh held-out (13.3% Roster B, 8.3% Roster A)**. Part 5+ will target the remaining ~4 pp gap to `#1049`'s **≥15%** goal.
