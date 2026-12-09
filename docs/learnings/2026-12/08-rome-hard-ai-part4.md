# Hard Rome AI Part 4 — Mid-Game Conversion Profile and Synchronized Wave Assault (Refs #1049)

**Date:** 2026-12-08
**Branch:** `gemini/rome-ai-15pct-p4`
**Scope:** Hard Rome only (`crates/ai` — zero `crates/core` edits; Easy/Normal and non-Rome lobbies untouched).

## Summary

Building on Part 3 (`#1194`), this compact 22-line change lifts Hard Rome on **Rules 123** (`9ef80b01` → `5b197329`) across **960 paired 6-player Hard FFA games** covering all 10 rival factions from **84/960 (8.75%) → 101/960 (10.52%, +1.77 pp, flips +56/-39, avg VP share Δ +0.30 pp, 0 panics)** — crossing **10.0%** on fresh held-out (**48/480**) and **10.52%** pooled (**12.29%** Roster B, **8.75%** Roster A). `#1049` stays open for Part 5+ toward the raised **≥15%** goal.

## Key Changes

1. **Mid-game conversion & war-discipline profile (`crates/ai/src/params.rs`):**
   - Added Hard Rome overrides in `BUILTIN_HARD_FACTION_DECISIONS`: `production_building_percent = 115`, `research_science_percent = 115`, `research_economy_percent = 110`, `war_siege = 180` (up from `120`), `storm_forecast = 2`, `conquest_min_cities = 2`, `peace_lean = 60`, and `army_hard_extra = 1`.
   - Roster A telemetry showed that once Rome reaches 4+ cities by T100 it already converts at 26.1% WR, while surviving 4–6 city Romes fell behind high-science rivals (India/Athens/Germany) in mid-game buildings, tech, and war-closing discipline.
2. **Synchronized wave assault (`crates/ai/src/rome_second_war.rs`):**
   - In `rome_second_assault`, Hard Rome holds 1 turn when attacking a healthy city (`hp > 50`) with `< 3` melee in reach if another fit covering melee reinforcement is within 3 hexes (1 turn away from joining), preventing piecemeal 1–2 unit attacks.

## Paired Verification (`ai-bench.yml`, Rules 123, plain shipped Hard, 0 panics)

Baseline: `9ef80b014226bf0643c373da50c3985f4a46f77d` (`master` post-`#1194`) vs. Candidate: `5b1973294cf810322b0ad880689fd0a1fac31897` (`v71`; identical Rust code to PR head; follow-up adds unit test + docs only):

| Cohort (240g each, 6p rotated) | Baseline | Candidate | Δ WR | Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Dev Roster A (`50001..50240`) | 17/240 (7.1%) | **21/240 (8.8%)** | +1.7 pp | +11/-7 | +1.32 pp | `48188010863` |
| Dev Roster B (`70001..70240`) | 24/240 (10.0%) | **32/240 (13.3%)** | +3.3 pp | +18/-10 | +0.47 pp | `48188014985` |
| Fresh Held-Out Roster A (`270001..270240`) | 15/240 (6.2%) | **21/240 (8.8%)** | +2.5 pp | +14/-8 | +0.01 pp | `48192873911` |
| Fresh Held-Out Roster B (`290001..290240`) | 28/240 (11.7%) | 27/240 (11.2%) | -0.4 pp | +13/-14 | -0.62 pp | `48192878308` |
| **Pooled Fresh Held-Out (480g)** | **43/480 (8.96%)** | **48/480 (10.00%)** | **+1.04 pp** | **+27/-22** | **-0.31 pp** | — |
| **Pooled All 4 Cohorts (960g)** | **84/960 (8.75%)** | **101/960 (10.52%)** | **+1.77 pp** | **+56/-39** | **+0.30 pp** | — |

- Roster A pooled (480g): `32/480 (6.67%) → 42/480 (8.75%, +2.08 pp, flips +25/-15, avg VP Share Δ +0.67 pp)`.
- Roster B pooled (480g): `52/480 (10.83%) → 59/480 (12.29%, +1.46 pp, flips +31/-24)`.

## What Did Not Generalize (Dropped)

- `v68` (Barbarian XP first-strike + survival Walls override): flat (`-0.4 pp / -0.4 pp`).
- `v69` (`COLONIA_RESERVE_CITIES = 5`, relaxed peace `min_army`, wider Barbarian hunt + `explore_step`): flat (`-0.4 pp / -0.4 pp`, `Fnd` unchanged at `2.90`).
- `v70` (`v71` + walled XP-harvest war): hit `12.9%` on Roster B but dipped `-1.2 pp` on Roster A against walled India/Aztecs.
- `v72` (`v71` + `surplus_purchase_percent = 240`, `army_rush_extra = 2`): dropped Roster A to `5.0%` (`-2.1 pp`) by draining early Gold/upkeep.

## Next Steps (`#1049` stays open toward ≥15%)

Part 4 crosses **10.52% pooled (12.29% Roster B, 8.75% Roster A)**. Part 5 will focus on lifting Rome's `P(C100 >= 4)` from ~38% toward ~60%+ and running systematic multi-gene optimization to reach `#1049`'s **≥15%** target.
