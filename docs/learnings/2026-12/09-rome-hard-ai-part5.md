# Hard Rome Part 5 — Capture Retention, Elite Preservation, Opportunistic Colonia Victrix, and Opening Chaining (Refs #1049)

**Date:** 2026-12-09
**Branch:** `gemini/rome-ai-15pct-p5`
**Scope:** Hard Rome only (`crates/ai/src/production.rs`, `crates/ai/src/rome_finish.rs`, `crates/ai/src/rome_found_now.rs`, `crates/ai/src/civilians.rs`). Zero `crates/core` edits; Easy/Normal and non-Rome lobbies unchanged.

## Diagnosis

A 6-faction comparative macro audit on `master` (Part 4) revealed that even in games where Rome survived to the end, Rome finished with only `4.73` cities vs `7.58–11.92` for every other faction — despite having the highest buildings-per-city (`12.3`) in the lobby. Tracing per-game city accounting showed why:

1. **58.5% capture razing:** Across 15 surviving Roster A games, Hard Rome captured 82 cities and razed 48 of them (`58.5%`) via `plan_raze`. Because Rome cannot train Settlers, burning conquered cities permanently destroys empire capacity.
2. **Opening death trap against India:** On Roster A, Rome's first war against India (`7/24` games) averaged `2.43` cities at T100 and `0.71` VP (vs `5.0` cities and `4.5+` VP against Athens/Germany).
3. **Wasted Colonia Victrix (+2 VP) and Level-2 elites:** `rome_found_now` spent Level-2 elites on ordinary interior cities and ignored qualifying Colonia Victrix border sites when a Level-3 veteran did exist.
4. **Post-elimination idle window:** Unlike Hard Sparta (`sparta_chain_opening`), Hard Rome stopped its opening march immediately after eliminating its first victim instead of chaining into a second open rival city through Turn 50.

## Changes

- **`crates/ai/src/production.rs` (`plan_raze`):** Hard Rome keeps conquered cities unless `defense_risk(city, None).falls` is true (forecast to fall this exact turn), preventing mass razing while avoiding free immediate recaptures.
- **`crates/ai/src/rome_finish.rs` (`rome_finish_stubborn`, `rome_opening_last_turn`, `note_rome_victim`):** Adds India to `rome_finish_stubborn` for Hard Rome only (avoiding early suicide into India's walled core) and enables opening chaining through Turn 50 after eliminating the first victim.
- **`crates/ai/src/rome_found_now.rs` & `crates/ai/src/civilians.rs`:** Preserves Level-2+ elites for combat/Colonia once Rome reaches 4+ cities (Level-1 veterans continue founding ordinary cities) and adds opportunistic Colonia Victrix (+2 VP) healing and border-site preference when a Level-3 veteran exists while Colonia is open (even at `>= 10` cities).

## Validation

### Paired 6-Player Seat-Rotated Hard FFA (`ai-bench.yml`, 960 games, `--rotate-factions`, 0 panics)

| Cohort | Seeds | Run ID | `master` | Candidate (`a0137de5`) | Delta | Flips | VP Share Δ |
|---|---:|---:|---:|---:|---:|---:|---:|
| Roster A | `410001..410240` (240g) | `48240460052` | 12/240 (5.0%) | 15/240 (6.2%) | +1.2 pp | +10/-7 | +0.16 pp |
| Roster B | `430001..430240` (240g) | `48240464875` | 21/240 (8.8%) | 22/240 (9.2%) | +0.4 pp | +9/-8 | +0.56 pp |
| Roster A | `510001..510240` (240g) | `48238333245` | 15/240 (6.2%) | 14/240 (5.8%) | -0.4 pp | +5/-6 | -0.54 pp |
| Roster B | `530001..530240` (240g) | `48238336938` | 32/240 (13.3%) | 41/240 (17.1%) | +3.8 pp | +18/-9 | +1.18 pp |
| **Pooled Roster A (480g)** | | | **27/480 (5.62%)** | **29/480 (6.04%)** | **+0.42 pp** | **+15/-13** | **-0.19 pp** |
| **Pooled Roster B (480g)** | | | **53/480 (11.04%)** | **63/480 (13.12%)** | **+2.08 pp** | **+27/-17** | **+0.87 pp** |
| **Pooled All 960g** | | | **80/960 (8.33%)** | **92/960 (9.58%)** | **+1.25 pp** | **+42/-30** | **+0.34 pp** |

`#1049` remains open for Part 6+ to close the Roster A gap toward the `>=15%` sustained target.
