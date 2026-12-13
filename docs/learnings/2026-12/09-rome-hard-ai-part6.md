# Hard Rome AI Part 6: Castrum +50 HP Upgrade Heal & Surgical Sparta Capital-Rush Alarm (Refs #1049)

**Date:** 2026-12-09
**Branch:** `gemini/rome-ai-15pct-p6` (PR #1282, Rules 126)
**Scope:** Hard Rome only — zero `crates/core` edits, Easy/Normal and non-Rome lobbies untouched, strictly `PlayerView`-only.

## What Changed

1. **Castrum `+50 HP` melee upgrade heal (`crates/ai/src/rome_found_now.rs`, `crates/ai/src/civilians.rs`, `crates/ai/src/modernization.rs`):**
   - Core rule (`rules/units.rs::apply_unit_orders`): upgrading a Roman melee unit standing in an own city with a Castrum (`BuildingKind::Walls`) restores `+50 HP` (capped at 100), once per upgrade order (respects `FactionRule::RomeCastrum`).
   - `civilians.rs::plan_settlers()` calls `rome_castrum_upgrade_heals()` before safe-wounded `SkipUnit` claims the veteran, upgrading wounded (`50..99 HP`) Roman melee veterans standing in an own Castrum when affordable and within strategic supply, restoring them to 100 HP immediately (and turning Spearmen into Pop-2 Legionary founders) instead of resting 3–5 turns.
   - `modernization.rs::plan_modernization()`: boosts upgrade priority (`3x` at `hp <= 75`, `2x` at `hp < 100`, allowing `hp <= 75` to bypass the `alternative` hurdle while keeping `refit_reserve`, `affordable_beyond_runway`, and `supply::within_budget`) for wounded Hard Rome melee units standing inside an own Castrum.
2. **Surgical Sparta capital-rush alarm (`crates/ai/src/production.rs`, `crates/ai/src/research.rs`):**
   - 240-game Roster A/B audits showed 19/120 early (`<=T50`) Rome eliminations on Roster A vs 0/120 on Roster B (18 of 19 killed by Sparta rushing Rome's unwalled 1-city capital at T11–T19 while `rome_opening_build` and `rome_capital_melee_stream` suppressed `conqueror_alarm` until Sparta was already at war within 4 hexes).
   - `production.rs::rome_sparta_capital_rush()` checks both `ctx.threat_units` and `ctx.peace_armies` (excluding teammates and treaty allies) for visible Spartan military units within 6 hexes of Rome's unwalled 1-city capital (`turn <= 30`), yielding both `rome_opening_build` and `rome_capital_melee_stream` so anticipatory defense can build Walls (Castrum) or a shooter.
   - `research.rs::choose_research()`: prioritizes `Masonry` (`+300`) when Rome is at 1 unwalled city (`turn <= 25`) and a non-ally Spartan military unit (within 8 hexes, `threat_units` or `peace_armies`) or non-ally Spartan city (within 10 hexes) is spotted nearby.

## 960-Game Paired Seat-Rotated Verification (`ai-bench.yml`, Rules 126)

### Exact-Head Integrated Verification (`master` `86a01df2` vs `01f66946`, `--rotate-factions`, 16×15 = 240g/cohort, `0` panics)

| Cohort (`--rotate-factions`, 240g each) | Run | Baseline (`master`) | Candidate (`01f66946`) | Delta | Flips (McNemar) | VP Share Δ |
|---|---|---:|---:|---:|---:|---:|
| Roster A `610001..610240` | [`48449888149`](https://github.com/samcorcos/legatum/actions/runs/48449888149) | 20/240 (8.3%) | **21/240 (8.8%)** | **+0.4 pp** | +3/-2 (`p=1.000`) | -0.08 pp |
| Roster A `510001..510240` (held-out) | [`48451167417`](https://github.com/samcorcos/legatum/actions/runs/48451167417) | 16/240 (6.7%) | **16/240 (6.7%)** | +0.0 pp | +3/-3 (`p=1.000`) | +0.28 pp |
| Roster B `630001..630240` | [`48449891364`](https://github.com/samcorcos/legatum/actions/runs/48449891364) | 25/240 (10.4%) | **25/240 (10.4%)** | +0.0 pp | +6/-6 (`p=1.000`) | -0.14 pp |
| Roster B `530001..530240` (held-out) | [`48451170648`](https://github.com/samcorcos/legatum/actions/runs/48451170648) | 29/240 (12.1%) | **32/240 (13.3%)** | **+1.2 pp** | +5/-2 (`p=0.453`) | +0.20 pp |
| **960-Game Pooled Total** | — | **90/960 (9.38%)** | **94/960 (9.79%)** | **+0.42 pp** | **+17/-13 (`p=0.585`)** | **+0.07 pp** |

- Pre-review base (`c4406d2d5` vs `fb6e214b6`, 960g): `97/960 (10.10%) → 110/960 (11.46%, +1.35 pp, +20/-7, p=0.019, VP +0.28 pp)` (runs `48372365723`, `48375239117`, `48372370847`, `48383871953`).
- `#1049` remains open for Part 7+ toward sustaining `>=15%`.

## Abandoned Experiments in Part 6 (Do Not Repeat)

- `v118` (Sparta kept staging/scout genes `planned_stage`, `engaged_assault_keep`, `contain_march_outlook`, `approach_scout`, `scout_priority_bonus=150`, `campaign_march_patience=12`): `-0.8 pp` A / `-2.5 pp` B.
- `v119` (raising ordinary veteran founding cap `10 -> 14` and post-T90 travel reach `8 -> 14`): `-0.4 pp` A / `-5.4 pp` B (`+4/-17`, `p=0.007`) — dissolved late-game veteran army.
- `v120` (lowering ordinary veteran founding cap `10 -> 6`, `5` after T120): `-2.5 pp` A / `-2.9 pp` B — `10` (`8` after T160) is the optimum.
- `v121`–`v124` (opening fan-out + early Spearman buy cushion): `v123` buy cushion alone was a near-no-op (`+0/-1` both); `v124` scout-aware fan-out at `R10` was exact `97/960 vs 97/960` (`+0.00 pp`) across 960g (butterfly variance).
- `v126` (`aggression = 0` on `HARD_ROME_BASE_KNOBS`): `-2.1 pp` A / `+0.0 pp` B vs `master` (`-3.3 pp` A vs `v125`).
- `v127` (multi-unit peace rush alarm + Level-2 Colonia champion reservation): trailed `v125` by 1 game on both rosters (`26/240` A, `25/240` B).
