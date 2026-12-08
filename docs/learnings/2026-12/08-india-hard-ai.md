# Hard India AI: 8-city low-corruption Diwan core, Revenue Office buying, and fast Age-card closing (Closes #1151)

Date: 2026-12-08
Branch: `gemini/india-ai-25pct` (PR #1152)
Scope: Strictly `(Faction::India, AiDifficulty::Hard)` — zero `crates/core` edits, zero Easy/Normal tape pin changes (`default_ai_tapes` byte-identical), and zero non-India lobby regressions (`0/90` diffs verified on Held-Out B; `0/99` on v2 screening).

## Diagnosis
Across 600 baseline Rules 120 6-player Hard FFA games (`origin/master`), India averaged 19.6%–23.3% WR despite finishing with the largest empire on the map (`10.97`–`12.93` end cities, `98.6`–`112.5` population), because:
1. **Endless late-game corrupt settling:** India founded `12.6`–`13.1` cities/game (including ~7.7 after T100) using its 3-hex gap, creating heavily corrupted outer colonies (`-10%/hex` beyond radius 4 from capital) that lost `1.73`–`1.88` young cities/game (`5.3`–`5.9` total city losses) and repeatedly reset the Imperial Diwan's all-cities-have-Revenue-Office prerequisite.
2. **Dormant Imperial Diwan & legacy biases:** `india_diwan_commit` and `india_last_office_value` defaulted to `0`, while `law_tech_bonus = 80` biased early research toward Code of Laws even though Revenue Office and Imperial Diwan unlock at Currency, and `science = 40` / `economy = 70` starved mid-game tech and infrastructure.
3. **Under-converted VP in winning empires:** When alive and losing, India averaged `11.8` cities and `115` population yet only `3.9` VP, losing 77% of those games to rival VP wins.

## What Worked (Final Configuration `v5`)
1. **Hard India base knobs & decision tuning (`crates/ai/src/params.rs`):**
   - Adds `HARD_INDIA_BASE_KNOBS = Knobs::new(75, 58, 95, 100, 35)` via `builtin_base` (Easy/Normal keep `Knobs::for_faction`).
   - Adds `BUILTIN_HARD_FACTION_DECISIONS` overrides for Hard India: `currency_bias = 100`, `law_tech_bonus = 0`, `india_diwan_commit = 1`, `india_last_office_value = 1600`, `production_building_percent = 120`, `production_military_percent = 110`, `recover_hp = 45`, `research_economy_percent = 115`, `research_science_percent = 115`, `second_front_temperament = -50`, `settler_chain_priority = 1200`, `settler_max_site_distance = 7`, `settler_min_site_score = 40`, `settler_open_cities = 6`, `storm_forecast = 2`, `walls_near_enemy_bonus = 150`, `war_siege = 180` (keeping `campaign_contain_only = 1`).
2. **Corruption-bounded & Diwan-aware settling (`crates/ai/src/production.rs`):**
   - For Hard India, caps new Settler sites within `INDIA_CAPITAL_RADIUS + 4` (8 hexes) of the capital when `IndiaCorruption` is active, stops routine Settlers once `cities + settler_pipeline >= 8` at `turn >= 100`, and pauses Settlers when `goal_pending() && cities >= 4 && turn >= 65` with `<= 2` cities missing a Revenue Office so the Imperial Diwan completes cleanly.
3. **Final Revenue Office routing & Imperial Diwan commit (`crates/ai/src/victory/goals.rs`):**
   - Lowers Hard India's `diwan_steps` turn gate from `70` to `55` and routes `1..=3` missing Revenue Offices (`BuildingKind::Market`) through `plan_faction_goal` once `Currency` is known (`cities >= 3`), allowing surplus Gold to buy the 60-Production Offices immediately and unlock the +2 VP Imperial Diwan.
4. **Fast Treatise & Population-Surplus Emigration (`crates/ai/src/age_cards.rs`):**
   - Allows unthreatened Hard India to start `<= 2`-turn Treatises (still honoring `treatise_max_turns`) and pay `Emigration` when `total_pop >= 45` and the population cost is `<= 20%` of total population.

## What Did Not Work (Ruled Out in Screening)
- **Uncapped settling (`v3`, `v6`, `v7`):** Leaving India's late-game Settlers uncapped scored `22.9%` (`-1.5 pp`, `v3`), `23.9%` / `20.0%` (`v6`), and `20.4%` / `20.5%` (`v7`), consistently trailing the 8-city / radius-8 core (`v5`).
- **Offensive campaigns (`campaign_contain_only = 0`, `v2`, `v7`):** Opening non-containment wars underperformed `campaign_contain_only = 1` (`v2` `27.4%` vs `v1` `28.4%` on `50001..50300`; `v7` `20.4%` vs `v6` `23.9%`).
- **Tighter 6-city / radius-7 cap (`v4`):** Scored `25.9%` on `50001..50300` and `24.8%` on `70001..70300`, trailing the 8-city / radius-8 sweet spot (`v5`: `26.9%` and `28.5%`).

## Paired Benchmark Results (GitHub Actions `ai-bench.yml`, 6p Hard FFA, plain shipped Hard, 0 panics)
Measured on `22ca96752` / `ce54878e1` (`v5`) vs `origin/master` (`a18fc59d4`, Rules 120 with Hard Athens & Hard Byzantium; subsequent rebase onto `e84b271f7` only adds default-off opt-in genes and docs):

| Cohort | Seeds | Run ID | India Seats | Baseline WR | Candidate WR | Delta | Flips | Exact McNemar p | VP Share Δ |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| Screening A | `50001..50300` | [48073394761](https://github.com/samcorcos/legatum/actions/runs/48073394761) | 201 | 44/201 (21.9%) | 54/201 (26.9%) | +5.0 pp | +29/-19 | 0.193 | +3.67 pp |
| Screening B | `70001..70300` | [48069932309](https://github.com/samcorcos/legatum/actions/runs/48069932309) | 214 | 49/214 (22.9%) | 61/214 (28.5%) | +5.6 pp | +32/-20 | 0.126 | +4.67 pp |
| **Pooled Screening (600g)** | `50k` + `70k` | — | **415** | **93/415 (22.41%)** | **115/415 (27.71%)** | **+5.30 pp** | **+61/-39** | **0.035** | **+4.19 pp** |
| Fresh Held-Out A | `150001..150300` | [48073400723](https://github.com/samcorcos/legatum/actions/runs/48073400723) | 199 | 46/199 (23.1%) | 65/199 (32.7%) | +9.5 pp | +35/-16 | 0.011 | +4.10 pp |
| Fresh Held-Out B | `160001..160300` | [48073407590](https://github.com/samcorcos/legatum/actions/runs/48073407590) | 210 | 53/210 (25.2%) | 43/210 (20.5%) | -4.8 pp | +18/-28 | 0.184 | -0.79 pp |
| **Pooled Fresh Held-Out (600g)** | `150k` + `160k` | — | **409** | **99/409 (24.21%)** | **108/409 (26.41%)** | **+2.20 pp** | **+53/-44** | **0.417** | **+1.59 pp** |
| **Pooled All (1,200g)** | **4 cohorts** | — | **824** | **192/824 (23.30%)** | **223/824 (27.06%)** | **+3.76 pp** | **+114/-83** | **0.032** | **+2.90 pp** |

- Private `hill_suite` `cells.json` is not present in this workspace, so no designer-seat gate result is claimed here.
- Only the Hard-only `scripted_hard_city_fire_tape` pin moved (`7945808792921923515 -> 11155797032693930487`); Easy/Normal `default_ai_tapes` are byte-identical.
