# Hard Byzantium AI retune toward 15% WR (2026-12-07, Refs #1087 / PR #1089)

## Problem
In 6-player Hard AI FFA (default 9-faction pool, plain shipped Hard, no search), Byzantium was dead last (`8.96%` on Rules 117, `11.10%` on Rules 119 after 10× Walls of Constantinople) with `31.6%–35.8%` survival:
1. **Pre-upkeep decision bloat & low expansion:** Legacy `BUILTIN_FACTION_DECISIONS` carried 51 pre-upkeep / pre-Buy-a-City overrides (`army_hard_extra=8`, `army_rush_extra=8`, `troop_runway=41`, `settler_max_site_distance=4`, `war_lean=242`, `research_military_percent=200`, `scout_find=497`, etc.) and `Knobs(13, 100, 100, 80, 77)` (`expansion=13` capped target cities at 3).
2. **Early 600-Production `WallsOfConstantinople` stall:** Starting `WallsOfConstantinople` at T50–T90 froze Constantinople for ~40 turns during the early expansion/science snowball window.
3. **Production hijack bugs:** `byz_capital_garrison_value` divided a flat score by `opt.turns` (picking 1-turn Spearmen over modern era defenders) and fired on peaceful neighbors walking within 6 hexes; `UpgradeWalls` fired at full HP or on minor scratches.
4. **Over-broad capital recall vs outer-garrison lock:** Pulling 4–5 units off active offensive sieges for a single distant enemy unit crippled city captures (`CapG 3.10`), while `alone(u)` blocked unthreatened outer-city garrisons from relieving Constantinople even during an active siege.
5. **Under-used `BuyCity` & strategic supply:** Banking for unaffordable cities while at war froze Gold in `city_buy_savings` (blocking `modernization.rs` army upgrades), and lacking `Order::BuyTile` for `Iron`/`Niter`/`Coal`/`Oil` left mid/late-game armies on obsolete units.

## Changes (Hard Byzantium only — zero `crates/core` edits, Easy/Normal unchanged)
- **`crates/ai/src/knobs.rs` & `crates/ai/src/params.rs`:** Hard Byzantium base knobs `70/65/95/100/45` via `Knobs::for_faction_difficulty` and compact `BUILTIN_HARD_BYZANTIUM_DECISIONS` (`army_hard_extra=1`, `army_rush_extra=2`, `buy_city_value=300`, `buy_city_bank_turns=12`, `surplus_purchase_percent=320`, `campaign_persist=150`, `capital_keep=1`, `conquest_min_cities=3`, `multifront_war_cap=1`, `peace_credibility=400`, `production_military_percent=115`, `production_settler_percent=130`, `recover_hp=50`, `second_front_temperament=-50`, `storm_forecast=2`, `veteran_infantry_bonus=150`, `walls_near_enemy_bonus=150`, `war_siege=250`). Easy/Normal retain legacy `Knobs::for_faction` and `BUILTIN_FACTION_DECISIONS`; explicit `--ai-params` overrides remain authoritative.
- **`crates/ai/src/goal_forge_heir.rs`:** Defer starting `WallsOfConstantinople` until `turns <= 24 || turn >= 95`; once ready or already started, scale by build duration (`375 * turns.clamp(1, 24)` / `450 * turns.clamp(1, 28)`) so short routine builds do not interrupt it.
- **`crates/ai/src/byzantium.rs`:** Affordable-first `BuyCity` selection; never lock Gold in `city_buy_savings` while at war; immediate `byz_capital_defender_upgrade` within 2 hexes when an at-War enemy is within 6 hexes; `buy_byz_capital_defense` emergency Gold purchase (unit / Walls / `AirDefence` against wartime `Flight`) when an at-War enemy is within 7 hexes with `< 3` local units or Constantinople walls drop below 75% HP.
- **`crates/ai/src/capitals.rs`:** Proportional wartime Constantinople recall (`enemies_close`, `enemies_near`, walls `< 75%` HP) that protects active siegers (`<= 2` hexes from an enemy city) unless Constantinople faces `2+` close enemies or `< 75%` walls, and allows pulling lone garrisons from unthreatened outer cities during a real siege.
- **`crates/ai/src/production.rs` & `crates/ai/src/research.rs`:** Modern-era quality gate (`fresh_value >= 70%` of ref) + duration scaling on `byz_capital_garrison_value`, peaceful neighbor hijack guard once a guard is present, `< 75%` HP gate on `UpgradeWalls`, Constantinople `AirDefence` (`+600/+400/+250`), Fighter interception (`+500`), Bomber push (`+250`), budgeted strategic tile buying (`Iron`/`Niter`/`Coal`/`Oil`) via `Order::BuyTile`, and research bonuses on `Engineering` (`+40`) plus `Education`/`PrintingPress`/`Electronics`/`Flight` (`+100` post-`IronWorking`).

## Paired 6-Player Hard FFA Verification (Rules 119, `origin/master` `c6c9dd171` vs `57bf586f2`, plain shipped Hard, 0 panics)
| Cohort | Run ID | Games | Byz Seats | Base WR | Cand WR | Delta | Flips | McNemar p | Alive | Non-Byz Diffs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `60001..60300` | `47956667422` | 300 | 195 | 24/195 (12.31%) | 27/195 (13.85%) | +1.54 pp | +20/-17 | 0.7428 | 38.5% → 45.6% | 0/105 |
| `70001..70300` | `47956671905` | 300 | 207 | 22/207 (10.63%) | 27/207 (13.04%) | +2.42 pp | +22/-17 | 0.5224 | 36.7% → 41.5% | 0/93 |
| `80001..80300` (unseen) | `47953736657` | 300 | 186 | 16/186 (8.60%) | 30/186 (16.13%) | +7.53 pp | +25/-11 | 0.0288 | 33.9% → 47.3% | 0/114 |
| `90001..90300` (unseen) | `47953741131` | 300 | 178 | 23/178 (12.92%) | 26/178 (14.61%) | +1.69 pp | +17/-14 | 0.7201 | 33.7% → 44.9% | 0/122 |
| **Unseen `80k+90k`** | — | **600** | **364** | **39/364 (10.71%)** | **56/364 (15.38%)** | **+4.67 pp** | **+42/-25** | **0.0498** | **33.8% → 46.2%** | **0/236** |
| **Full Pooled** | — | **1,200** | **766** | **85/766 (11.10%)** | **110/766 (14.36%)** | **+3.26 pp** | **+84/-59** | **0.0444** | **35.8% → 44.8%** | **0/434** |

- 95% Wilson CI on full 1,200-game pooled WR: `[12.05%, 17.02%]` (unseen 600g: `[12.04%, 19.45%]`), 4/4 cohorts positive.
- Only the Hard-only `scripted_hard_city_fire_tape` pin moved (`8102957250753741603` → `9045873806455347204`); all Easy/Normal tape pins unchanged.

## What did not work (avoid repeating)
- Enabling `byz_capital_existential = 1` froze BuyCity/Settlers/Campaigns/Buildings and tanked WR (`4.6%–6.7%`).
- Setting `aggression = 0` + `army_hard_extra = 0` + `min_seat_war_odds = 40` dropped `WR|alive` (`28.3% → 24.4%`).
- Unconditional 10-hex / 4–5 unit capital recall pulled attacking armies off active sieges (`CapG` stalled at `3.10`).
- Adding `+35` Alliance score bonus hurt (`11.44% → 10.70%`) via Gold upkeep and foreclosed conquests.
- Starting `WallsOfConstantinople` at T75 (`<= 28t`) hurt `Bld` and `WR|alive` (`13.43% → 12.94%`).
