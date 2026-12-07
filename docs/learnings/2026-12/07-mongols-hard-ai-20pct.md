# Hard Mongols AI Overhaul: ~2x Win Rate Without Core Changes (#957)

**Date:** 2026-12-07
**Branch / PR:** `gemini/mongols-ai-20pct` / PR #1077 (Rules 116, `3684cc0ea` / `86c777c9a`)
**Goal:** Bring Hard Mongols toward 20% win rate in standard 6-player Hard AI FFA (`legatum-sim --players 6 --difficulty hard`) without regressing rivals, touching `crates/core`, or changing Easy/Normal tape pins.

## Root Cause of Baseline Weakness (9.95% WR on Rules 116, #9 of 9)

1. **Infinite unwalled border-city unit-production loop:** Because Mongols can never build Walls (`!c.walls` is always true), `threat.rs` (`!shooter_here && !c.walls`) and `production.rs` (`anticipatory defense: Mongol second defender` and `conqueror alarm: defender`) trapped unwalled Mongol border cities in an endless unit-production hijack loop. Baseline Mongols averaged ~25 buildings and ~33 techs (vs 55–77 buildings and 41–44 techs for top Hard factions).
2. **Legacy `courier_raid_only` field-battle refusal & high `aggression` (55):** Hard Mongols refused field battles >3 hexes from friendly cities while declaring premature optional wars (`aggression = 55`) with zero terrain defense bonus and no Walls.
3. **Delayed Iron Working & no strategic tile buying:** `mongol_iron_push()` waited for 3 mounted units before pushing `IronWorking`, and Hard Mongols never used `Order::BuyTile` to secure revealed unowned Iron/Coal/Oil tiles (unlike human Mongol wins, which consistently bought ~6 tiles).

## What Shipped (Hard Mongols Only; 0 `crates/core` Edits; 0 Easy/Normal Changes)

- **Stop infinite unwalled border-city loops (`production.rs`, `threat.rs`):** Gate unwalled Mongol anticipatory-defense and `threat.rs` hijacks on genuine danger (`threat > 0 || exposure >= 2`, `army < desired_army`, `!troop_unfunded`) and remove the block forbidding non-melee units when threatened.
- **Unwalled mobile deterrent & core/Science economy (`production.rs`, `research.rs`, `knobs.rs`, `params.rs`, `scripted.rs`):**
  - Hard-only base knobs via `Knobs::for_faction_difficulty(Faction::Mongols, AiDifficulty::Hard)` (`60, 70, 95, 100, 0` — matching Germany's `aggression = 0` war discipline while keeping Easy/Normal identical to `Knobs::for_faction`).
  - Unwalled standing deterrent (`mongol_unwalled_extra` = `+1/+2/+3` at `2+/3+/5+` cities; war army `extra.max(2)`), `+250` `mongol_infra` bonus on core Production/Science/Economy buildings when unthreatened with `army >= cities`, and `+120` research priority on `Education`, `PrintingPress`, and `Electronics` after `IronWorking` is known.
  - Immediate `BronzeWorking` (`+260`) / `IronWorking` push (suppressing `currency_bias` until `IronWorking` is known), zero Walls-based `Masonry` inflation, and `Order::BuyTile` (pure `PlayerView`) for revealed unowned Iron/Coal/Oil tiles + `+1200` Iron Mine value when spare Iron `< 4`.
  - Frontline defense: release `gold_reserve()` in `buy_frontline_defender` on `near_enemy` for unwalled Mongol cities, `AirDefence` `+250` under air threat, `second_front_temperament = -50`, bypass `courier_raid_only` for `mongol_horde()`, and Settler discipline (6-city cap before T150; `Workshop + Library + pop >= 3` at `cities >= 4`).

## Paired 6-Player Hard FFA Results (Rules 116, GitHub Actions `ai-bench.yml`)

| Cohort | Mongol Seats | Baseline WR | Candidate WR | Delta | Alive | VP Share | Non-Mongol Diffs | Panics |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Main (`60001..60300`) | 199 | 18/199 (9.0%) | **35/199 (17.6%)** | **+8.5 pp** | 41.2% → 47.2% | 11.5% → 14.9% | 0/101 | 0 |
| Held-out (`70001..70300`) | 204 | 26/204 (12.7%) | **52/204 (25.5%)** | **+12.7 pp** | 41.7% → 53.9% | 11.3% → 17.8% | 0/96 | 0 |
| **Standard 600g Pooled** | **403** | **44/403 (10.9%)** | **87/403 (21.6%)** | **+10.7 pp** | **41.4% → 50.6%** | **11.4% → 16.4%** | **0/197** | **0** |
| Unseen (`80001..80300`) | 192 | 15/192 (7.8%) | **28/192 (14.6%)** | **+6.8 pp** | 40.1% → 48.4% | 10.5% → 14.5% | 0/108 | 0 |
| Unseen (`90001..90300`) | 199 | 20/199 (10.1%) | **36/199 (18.1%)** | **+8.0 pp** | 46.2% → 44.7% | 10.4% → 14.2% | 0/101 | 0 |
| **All 1,200g Pooled** | **794** | **79/794 (9.95%)** | **151/794 (19.02% ± 2.73%)** | **+9.07 pp** | **42.3% → 48.6%** | **10.9% → 15.4%** | **0/406** | **0** |

When alive, Hard Mongols leads all 9 factions at **39.1% WR|alive** (`42.6%` on `60001..70300`) and climbs from **#9 of 9 (9.95%)** to **#4 of 9 (19.02%)**, behind India (24.9%), Athens (22.0%), and Germany (19.9%).

## Abandoned Experiments (Do Not Repeat)

- Bypassing `conquest_walled_forecast`: cut survival (`43.7% → 38.7%`).
- Delaying the first Settler until `army >= 3` (all games or rush-capable lobby): consistently regressed `C100` and WR (`18.4% → 13.9%` in It6; `19.1% → 12.9%` in It18).
- Raising `aggression` (`65 → 45 → 20 → 0` improved WR monotonically).
- Blanket Peace (`+45`) or Alliance (`+35`) bonuses: neutral or worse via Call-to-Arms drag.
- Lean peacetime garrisons (It12) or over-scaled `+4` 5-city deterrent (It14, It20): lean garrisons invited rushes (`19.1% → 15.4%`), while `+4` created upkeep drag (`21.6% → 19.1%` on `60001..70300`).
- Forcing Ranged over Melee in `plan_threat_defense` (`threat.rs`, It15): hurt mid/late front defense (`19.6% → 17.9%`).
