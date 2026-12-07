# Hard Mongols AI Overhaul: Post-Budget-Fix Verification (Refs #957)

**Date:** 2026-12-07
**Branch / PR:** `gemini/mongols-ai-20pct` / PR #1077 (Rules 116, `3684cc0ea` / `86c777c9a`; leaves `#957` open for remaining validation toward 20%)
**Goal:** Bring Hard Mongols toward 20% win rate in standard 6-player Hard AI FFA (`legatum-sim --players 6 --difficulty hard`) without regressing rivals, touching `crates/core`, or changing Easy/Normal tape pins.

## Root Cause of Baseline Weakness (9.95%–10.9% WR on Rules 116, #9 of 9)

1. **Infinite unwalled border-city unit-production loop:** Because Mongols can never build Walls (`!c.walls` is always true), `threat.rs` (`!shooter_here && !c.walls`) and `production.rs` (`anticipatory defense: Mongol second defender` and `conqueror alarm: defender`) trapped unwalled Mongol border cities in an endless unit-production hijack loop. Baseline Mongols averaged ~25 buildings and ~33 techs (vs 55–77 buildings and 41–44 techs for top Hard factions).
2. **Legacy `courier_raid_only` field-battle refusal & high `aggression` (55):** Hard Mongols refused field battles >3 hexes from friendly cities while declaring premature optional wars (`aggression = 55`) with zero terrain defense bonus and no Walls.
3. **Delayed Iron Working & no strategic tile buying:** `mongol_iron_push()` waited for 3 mounted units before pushing `IronWorking`, and Hard Mongols never used `Order::BuyTile` to secure revealed unowned Iron/Coal/Oil tiles (unlike human Mongol wins, which consistently bought ~6 tiles).

## What Shipped (Hard Mongols Only; 0 `crates/core` Edits; 0 Easy/Normal Changes)

- **Stop infinite unwalled border-city loops (`production.rs`, `threat.rs`):** Gate unwalled Mongol anticipatory-defense and `threat.rs` hijacks on genuine danger (`threat > 0 || exposure >= 2`, `army < desired_army`, `!troop_unfunded`) and remove the block forbidding non-melee units when threatened.
- **Unwalled mobile deterrent, authoritative config & core/Science economy (`production.rs`, `research.rs`, `knobs.rs`, `params.rs`, `scripted.rs`, `air.rs`):**
  - Hard-only base knobs via `Knobs::for_faction_difficulty(Faction::Mongols, AiDifficulty::Hard)` (`60, 70, 95, 100, 0` — matching Germany's `aggression = 0` war discipline while keeping Easy/Normal identical to `Knobs::for_faction`), exported in `AiParams::builtin().difficulty[Hard][Mongols]` so explicit `factions.Mongols` profiles remain authoritative.
  - Hard Mongols' `-50` `second_front_temperament` default is applied in `AiParams::decisions_for` only when `mongol_horde > 0` and neither `faction_overrides.Mongols.second_front_temperament` nor a non-default top-level `decisions.second_front_temperament` was supplied (following the shared-default convention: literal `0` belongs in `faction_overrides.Mongols`, and `mongol_horde: 0` preserves the legacy `10` in `BUILTIN_FACTION_DECISIONS`).
  - Unwalled standing deterrent (`mongol_unwalled_extra` = `+1/+2/+3` at `2+/3+/5+` cities; war army `extra.max(2)`), `+250` `mongol_infra` bonus on core Production/Science/Economy buildings when unthreatened with `army >= cities`, and `+120` research priority on `Education`, `PrintingPress`, and `Electronics` after `IronWorking` is known.
  - Immediate `BronzeWorking` (`+260`) / `IronWorking` push (suppressing `currency_bias` until `IronWorking` is known), zero Walls-based `Masonry` inflation, and `+1200` Iron Mine value when spare Iron `< 4`.
  - Budgeted strategic tile buying: `buy_mongol_strategic_tiles` runs inside `plan_buy` after `suppress_economic_buy()` using the shared economic `reserve` (including `held_gold` and `frontline_upgrade_reserve`) and `military_upgrade_hold`, sharing `production::tile_buy_quote` with `air::planned_gold_spent`.
  - Frontline defense: release `gold_reserve()` in `buy_frontline_defender` on `near_enemy` for unwalled Mongol cities, `AirDefence` `+250` under air threat, bypass `courier_raid_only` for `mongol_horde()`, and Settler discipline (6-city cap before T150; `Workshop + Library + pop >= 3` at `cities >= 4`).

## Post-Budget-Fix Paired 6-Player Hard FFA Evidence (Shipped Build, Rules 116)

Verified on exact head `965962534` (stock runtime behavior bit-for-bit identical to the final head) via GitHub Actions `ai-bench.yml` raw shard pairing (`0/600` roster/seat mismatches):

| Cohort | Mongol Seats | Baseline WR (`master`) | Candidate WR | Delta | Alive | VP Share | Non-Mongol Diffs | Panics |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Main (`60001..60300`, [run `47829475232`](https://github.com/samcorcos/legatum/actions/runs/47829475232)) | 199 | 18/199 (9.0%) | **30/199 (15.1%)** | **+6.0 pp** | 41.2% → 41.2% | 11.5% → 13.9% | 0/101 | 0 |
| Held-out (`70001..70300`, [run `47829482169`](https://github.com/samcorcos/legatum/actions/runs/47829482169)) | 204 | 26/204 (12.7%) | **43/204 (21.1%)** | **+8.3 pp** | 41.7% → 48.0% | 11.3% → 16.4% | 0/96 | 0 |
| **Post-fix 600g Pooled** | **403** | **44/403 (10.9%)** | **73/403 (18.1%)** | **+7.2 pp** | **41.4% → 44.7%** | **11.4% → 15.2%** | **0/197** | **0** |

- **WR|alive:** `26.3% → 40.6%` (**#1 of 9** when alive).
- **Non-Mongol lobbies (`197` games):** `0/197` diffs (100.0% bit-for-bit identical across all 8 rivals).
- `#957` remains open for any further unseen-cohort / post-merge validation toward the 20% target.

## Pre-Fix Historical Paired Runs (Prior to Moving Tile-Buy Behind `suppress_economic_buy`)

Measured on pre-fix head `a848cd7c` (before moving `buy_mongol_strategic_tiles` behind `suppress_economic_buy()` and the shared economic reserve; kept for historical reference only):

| Cohort (pre-fix `a848cd7c`) | Mongol Seats | Baseline WR | Candidate WR | Delta | Alive | VP Share | Non-Mongol Diffs | Panics |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Main (`60001..60300`, `47806132857`) | 199 | 18/199 (9.0%) | 35/199 (17.6%) | +8.5 pp | 41.2% → 47.2% | 11.5% → 14.9% | 0/101 | 0 |
| Held-out (`70001..70300`, `47806137574`) | 204 | 26/204 (12.7%) | 52/204 (25.5%) | +12.7 pp | 41.7% → 53.9% | 11.3% → 17.8% | 0/96 | 0 |
| **Pre-fix 600g Pooled** | **403** | **44/403 (10.9%)** | **87/403 (21.6%)** | **+10.7 pp** | **41.4% → 50.6%** | **11.4% → 16.4%** | **0/197** | **0** |
| Unseen (`80001..80300`, `47809503539`) | 192 | 15/192 (7.8%) | 28/192 (14.6%) | +6.8 pp | 40.1% → 48.4% | 10.5% → 14.5% | 0/108 | 0 |
| Unseen (`90001..90300`, `47809508940`) | 199 | 20/199 (10.1%) | 36/199 (18.1%) | +8.0 pp | 46.2% → 44.7% | 10.4% → 14.2% | 0/101 | 0 |
| **Pre-fix 1,200g Pooled** | **794** | **79/794 (9.95%)** | **151/794 (19.02% ± 2.73%)** | **+9.07 pp** | **42.3% → 48.6%** | **10.9% → 15.4%** | **0/406** | **0** |

## Abandoned Experiments (Do Not Repeat)

- Bypassing `conquest_walled_forecast`: cut survival (`43.7% → 38.7%`).
- Delaying the first Settler until `army >= 3` (all games or rush-capable lobby): consistently regressed `C100` and WR (`18.4% → 13.9%` in It6; `19.1% → 12.9%` in It18).
- Raising `aggression` (`65 → 45 → 20 → 0` improved WR monotonically).
- Blanket Peace (`+45`) or Alliance (`+35`) bonuses: neutral or worse via Call-to-Arms drag.
- Lean peacetime garrisons (It12) or over-scaled `+4` 5-city deterrent (It14, It20): lean garrisons invited rushes (`19.1% → 15.4%`), while `+4` created upkeep drag (`21.6% → 19.1%` on `60001..70300`).
- Forcing Ranged over Melee in `plan_threat_defense` (`threat.rs`, It15): hurt mid/late front defense (`19.6% → 17.9%`).
