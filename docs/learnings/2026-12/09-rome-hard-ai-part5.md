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
- **`crates/ai/src/rome_finish.rs` (`rome_finish_stubborn`, `rome_can_chain_opening`, `rome_opening_last_turn`, `note_rome_victim`, `rome_finish_target`):** Adds India to `rome_finish_stubborn` for Hard Rome only (avoiding early suicide into India's walled core) and wires opening chaining consistently across all three opening-lifecycle sites through Turn 50 after eliminating the first victim (filtering to living rivals' unwalled capitals).
- **`crates/ai/src/rome_found_now.rs` & `crates/ai/src/civilians.rs`:** Adds opportunistic Colonia Victrix (+2 VP) healing and border-site preference under `rome_found_now` when an already-qualified Level-3+ veteran exists while Colonia is open (even at `>= 10` cities), leaving ordinary veterans and custom `rome_found_now = 0` profiles unchanged. Updated `.claude/skills/legatum-rules/references/factions.md` accordingly.

## Validation

### Fresh Unused-Seed Paired 6-Player Seat-Rotated Hard FFA (`ai-bench.yml`, 480 games, `--rotate-factions`, 0 panics)

Single current `master` baseline (`1efa387d`) vs exact candidate (`05ca4deb`, identical Rust logic to final docs head):

| Cohort | Seeds | Run ID | `master` (`1efa387d`) | Candidate (`05ca4deb`) | Delta | Flips (McNemar) | VP Share Δ |
|---|---:|---:|---:|---:|---:|---:|---:|
| Roster A | `610001..610240` (240g) | `48251990646` | 18/240 (7.5%) | 22/240 (9.2%) | +1.7 pp | +9/-5 (`p=0.424`) | +0.84 pp |
| Roster B | `630001..630240` (240g) | `48251994587` | 19/240 (7.9%) | 26/240 (10.8%) | +2.9 pp | +15/-8 (`p=0.210`) | +0.51 pp |
| **Pooled Fresh 480g** | | | **37/480 (7.71%)** | **48/480 (10.00%)** | **+2.29 pp** | **+24/-13** | **+0.68 pp** |

### Exact-Head Paired Public Human Gate (`tools/sim/human_bench.py run --mode all`, `e8341f6f` vs `05ca4deb`, 0 panics)

- **`Gate: PASS`**: Proxy-vs-Hard `277.9 -> 277.9t`, `14 -> 14` hold wins; Checkpoints `64/192 (33.3%) -> 64/192 (33.3%, +0.0 pp, +0/-0)`; Recorded human games (`rome-1/2/3`, 192 paired runs) `+0.0` diff across every metric.

### Same-Bank Recheck (`510001/530001`, `e8341f6f` vs `9d28cd08`, prior to removing Level-2 withholding)

- Roster A `510001..510240` (`48246686534`): `17/240 (7.1%) -> 19/240 (7.9%, +0.8 pp, +6/-4, p=0.754, VP -0.33 pp)`
- Roster B `530001..530240` (`48246690835`): `32/240 (13.3%) -> 42/240 (17.5%, +4.2 pp, +19/-9, p=0.087, VP +1.29 pp)`
- Pooled 480g: `49/480 (10.21%) -> 61/480 (12.71%, +2.50 pp, +25/-13, p=0.073, VP +0.48 pp)`

### Historical Pre-Fix Screening (`a0137de5`, prior to chaining selector fix and intervening shared production commits)

- `410001..410240` (`48240460052`, baseline `1f3c4f03`): `12/240 (5.0%) -> 15/240 (6.2%, +1.2 pp, +10/-7, VP +0.16 pp)`
- `430001..430240` (`48240464875`, baseline `1f3c4f03`): `21/240 (8.8%) -> 22/240 (9.2%, +0.4 pp, +9/-8, VP +0.56 pp)`
- `510001..510240` (`48238333245`, baseline `f5009022`): `15/240 (6.2%) -> 14/240 (5.8%, -0.4 pp, +5/-6, VP -0.54 pp)`
- `530001..530240` (`48238336938`, baseline `f5009022`): `32/240 (13.3%) -> 41/240 (17.1%, +3.8 pp, +18/-9, VP +1.18 pp)`
- Historical pooled 960g: `80/960 (8.33%) -> 92/960 (9.58%, +1.25 pp, +42/-30, VP +0.34 pp)`.

`#1049` remains open for Part 6+ to close the Roster A gap toward the `>=15%` sustained target.
