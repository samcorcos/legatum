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
- **`crates/ai/src/production.rs`, `crates/ai/src/air.rs`, & `crates/ai/src/research.rs`:** Modern-era quality gate (`fresh_value >= 70%` of ref) + constant `4×` scaling on `byz_capital_garrison_value` (independent of build turns so `60 / (60 + turns)` prefers faster defenders), peaceful neighbor hijack guard once a guard is present, `< 75%` HP gate on `UpgradeWalls`, WallsOfConstantinople start-threshold enforcement in production scoring (`0` when deferred), Constantinople `AirDefence` (`+600/+400/+250`), Fighter interception (`+500`, gated on `air::city_has_hangar_space`), Bomber push (`+250`), budgeted strategic tile buying (`Iron`/`Niter`/`Coal`/`Oil`) via `Order::BuyTile`, and research bonuses on `Engineering` (`+40`) plus `Education`/`PrintingPress`/`Electronics`/`Flight` (`+100` post-`IronWorking`).
- **`crates/ai/src/capitals.rs` (post-review fix):** Only count newly recalled units (`dist > 2`) toward the reinforcement quota (distance-2 units already counted in `local_defenders` do not consume reinforcement slots), and strip all competing per-unit orders via `legatum_core::rules::units::order_unit` when `guard_capital` pulls a unit into an empty threatened capital.

## Paired 6-Player Hard FFA Verification (Rules 119, post-review exact head `3333e05a6` vs `origin/master` `e0e881b55`, plain shipped Hard, 0 panics)
| Cohort | Run ID | Games | Byz Seats | Base WR | Cand WR | Delta | Flips | McNemar p | Alive | Non-Byz Diffs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `60001..60300` | `47977534978` | 300 | 195 | 26/195 (13.33%) | 27/195 (13.85%) | +0.51 pp | +19/-18 | 1.0000 | 39.0% → 49.2% | 0/105 |
| `70001..70300` | `47977539255` | 300 | 207 | 20/207 (9.66%) | 25/207 (12.08%) | +2.42 pp | +23/-18 | 0.5327 | 37.7% → 43.5% | 0/93 |
| `80001..80300` (held-out) | `47977543120` | 300 | 186 | 19/186 (10.22%) | 23/186 (12.37%) | +2.15 pp | +17/-13 | 0.5847 | 37.1% → 43.5% | 0/114 |
| `90001..90300` (held-out) | `47977546660` | 300 | 178 | 17/178 (9.55%) | 22/178 (12.36%) | +2.81 pp | +18/-13 | 0.4731 | 29.8% → 46.6% | 0/122 |
| **Held-out `80k+90k`** | — | **600** | **364** | **36/364 (9.89%)** | **45/364 (12.36%)** | **+2.47 pp** | **+35/-26** | **0.3057** | **33.5% → 45.1%** | **0/236** |
| **Full Pooled** | — | **1,200** | **766** | **82/766 (10.70%)** | **97/766 (12.66%)** | **+1.96 pp** | **+77/-62** | **0.2349** | **36.0% → 45.7%** | **0/434** |

- 95% Wilson CI on full 1,200-game pooled WR: `[10.49%, 15.21%]` (held-out 600g: `[9.37%, 16.14%]`), **4/4 cohorts positive**, Alive `36.0% → 45.7%` (+9.7 pp), EndCities `3.31 → 3.86`, Buildings `43.5 → 45.0`, Techs `38.2 → 39.1`.
- Pre-review / pre-Aztecs-Part-2 comparison (`c6c9dd171` vs `57bf586f2`, runs `47956667422`, `47956671905`, `47953736657`, `47953741131`): unseen `80k+90k` `10.71% → 15.38% (+4.67 pp, p = 0.0498)`, full 1,200g `11.10% → 14.36% (+3.26 pp, p = 0.0444)`.
- Only the Hard-only `scripted_hard_city_fire_tape` pin moved (`2097033939950230538` → `8268857632765438511`); all Easy/Normal tape pins unchanged. Private `hill_suite` `cells.json` is not present in this workspace; `#1087` remains open (`Refs #1087`) for follow-up toward sustained ≥15% and designer-seat confirmation.

## What did not work (avoid repeating)
- Enabling `byz_capital_existential = 1` froze BuyCity/Settlers/Campaigns/Buildings and tanked WR (`4.6%–6.7%`).
- Setting `aggression = 0` + `army_hard_extra = 0` + `min_seat_war_odds = 40` dropped `WR|alive` (`28.3% → 24.4%`).
- Unconditional 10-hex / 4–5 unit capital recall pulled attacking armies off active sieges (`CapG` stalled at `3.10`).
- Adding `+35` Alliance score bonus hurt (`11.44% → 10.70%`) via Gold upkeep and foreclosed conquests.
- Starting `WallsOfConstantinople` at T75 (`<= 28t`) hurt `Bld` and `WR|alive` (`13.43% → 12.94%`).
