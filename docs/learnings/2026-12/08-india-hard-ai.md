# Hard India AI: value-based corruption/Diwan settling and Revenue Office routing (Closes #1151)

Date: 2026-12-08
Branch: `gemini/india-ai-25pct` (PR #1152)
Scope: Strictly `(Faction::India, AiDifficulty::Hard)` — zero `crates/core` edits, zero `age_cards.rs` changes (no overlap with `#1137`), zero Easy/Normal tape pin changes (`default_ai_tapes` byte-identical), and zero non-India lobby regressions (`0/208` diffs on the 600-game fresh held-out confirmation).

## Diagnosis
Across baseline Rules 120 6-player Hard FFA games (`origin/master`), India averaged ~23.0% WR despite finishing with the largest empire on the map (`12.16` end cities, `109.5` population), because:
1. **Unpriced late-game corruption & Diwan reset:** India founded `13.14` cities/game using its 3-hex gap, creating heavily corrupted outer colonies (`-10%/hex` beyond radius 4 from capital) that lost `1.95` young cities/game (`5.72` total losses) and repeatedly reset the Imperial Diwan's all-cities-have-Revenue-Office prerequisite.
2. **Dormant Imperial Diwan & legacy biases:** `india_diwan_commit` and `india_last_office_value` defaulted to `0`, `law_tech_bonus = 80` biased early research toward Code of Laws even though Revenue Office and Imperial Diwan unlock at Currency, and `science = 40` / `economy = 70` starved mid-game tech and infrastructure.

## Final Implementation (Revision 2 — Value-Based, No Hard Caps)
1. **Hard India base knobs & decision tuning (`crates/ai/src/params.rs`):**
   - Adds `HARD_INDIA_BASE_KNOBS = Knobs::new(75, 58, 95, 100, 35)` via `builtin_base` (Easy/Normal keep `Knobs::for_faction`).
   - Adds `BUILTIN_HARD_FACTION_DECISIONS` overrides for Hard India: `currency_bias = 100`, `law_tech_bonus = 0`, `india_diwan_commit = 1`, `india_last_office_value = 1600`, `production_building_percent = 120`, `production_military_percent = 110`, `recover_hp = 45`, `research_economy_percent = 115`, `research_science_percent = 115`, `second_front_temperament = -50`, `settler_chain_priority = 1200`, `settler_max_site_distance = 7`, `settler_min_site_score = 40`, `settler_open_cities = 6`, `settler_travel_penalty = 8`, `storm_forecast = 2`, `walls_near_enemy_bonus = 150`, `war_siege = 180` (keeping `campaign_contain_only = 1`).
2. **Shared value-based corruption & Diwan-delay Settler pricing (`crates/ai/src/development.rs`, `crates/ai/src/production.rs`, `crates/ai/src/civilians.rs`):**
   - Adds `development.rs::india_site_value`, applying an extra `(100 - loss) / 100` corruption discount beyond `INDIA_CAPITAL_RADIUS` (4 hexes) when `IndiaCorruption` is active. Used identically in Settler production (`production.rs`) and existing Settler destination selection (`civilians.rs::choose_site_scored` and `found_here_value`) with no hard distance cutoff, so exceptional sites still clear `settler_min_site_score` and the player's India advisor continues to give coherent Settler guidance.
   - Replaces any hard city-count stop in `production.rs` with smooth value-based opportunity costs: a Diwan-delay charge (`1800 / 1200 / 800` when `0 / 1 / 2` cities are missing a Revenue Office while `goal_pending() && cities >= 4 && turn >= 60`) and a gradual late-empire Revenue Office drag (`(cities - 5) * 400` from T100 at 6+ cities).
3. **Final Revenue Office routing & Imperial Diwan commit (`crates/ai/src/victory/goals.rs`):**
   - Lowers Hard India's `diwan_steps` turn gate from `70` to `55` and routes `1..=3` missing Revenue Offices (`BuildingKind::Market`) through `plan_faction_goal` once `Currency` is known (`cities >= 3`), allowing surplus Gold to buy the 60-Production Offices and unlock the +2 VP Imperial Diwan.

## Untouched Fresh Held-Out 6p Hard FFA Results (Primary Confirmation)
Measured on `de08f5d4a` vs `origin/master` (`e8ba483fb`, Rules 120, plain shipped Hard, 0 panics, `ai-bench.yml`):

| Cohort | Seeds | Run ID | India Seats | Baseline WR | Candidate WR | Delta | Flips | Exact McNemar p | VP Share Δ |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| Fresh Held-Out A | `170001..170300` | [48102388192](https://github.com/samcorcos/legatum/actions/runs/48102388192) | 199 | 50/199 (25.1%) | 52/199 (26.1%) | +1.0 pp | +25/-23 | 0.885 | +0.81 pp |
| Fresh Held-Out B | `180001..180300` | [48102394959](https://github.com/samcorcos/legatum/actions/runs/48102394959) | 193 | 40/193 (20.7%) | 60/193 (31.1%) | +10.4 pp | +34/-14 | 0.006 | +4.19 pp |
| **Pooled Fresh Held-Out (600g)** | **`170k` + `180k`** | — | **392** | **90/392 (22.96%)** | **112/392 (28.57%)** | **+5.61 pp** | **+59/-37** | **0.0315** | **+2.47 pp** |

- **Non-India lobby diffs:** `0/208` across all 600 fresh held-out games.
- **Telemetry & victory timing (600g fresh held-out):** Alive `65.8% -> 64.8%`, `WR|Alive 34.9% -> 44.1% (+9.2 pp)`, Mean VP `4.10 -> 4.75`, Avg win turn `321.9 -> 297.4 (-24.5 turns)`, VP wins `35 -> 75`, Capitals wins `50 -> 36`, Founded `13.14 -> 9.35`, EndC `12.16 -> 8.68`, Cities lost `5.72 -> 5.11`, Young cities lost `1.95 -> 1.67`.

## Public Checked-In Human-Playtest Checkpoint Suite (`tools/sim/human_bench.py`)
Paired `origin/master` (`e8ba483fb`) vs Revision 2 (`de08f5d4a`), `--mode checkpoints --runs 16` (12 checkpoints, 192 paired runs):
- **Pooled:** `62/192 (32.3%) -> 64/192 (33.3%, +1.0 pp, flips +2/-0, McNemar p = 0.500, 0 regressions)`.
- **Held-out split (3 checkpoints, 48 runs):** `16/48 (33.3%) -> 16/48 (33.3%, +0/-0)`.
- **India defense checkpoint (`war-india-sparta-t142`):** `87.5% -> 100.0% (+12.5 pp, +24.4 score)`.

## Earlier Screening History (Ruled-Out Variants)
- **Uncapped settling (`v3`, `v6`, `v7`):** Consistently trailed (`22.9%`, `23.9% / 20.0%`, `20.4% / 20.5%`).
- **Offensive campaigns (`campaign_contain_only = 0`, `v2`, `v7`):** Underperformed `campaign_contain_only = 1` (`v2` `27.4%` vs `v1` `28.4%`; `v7` `20.4%` vs `v6` `23.9%`).
- **Hard 8-city / radius-8 cap + Age-card overrides (`v5`, superseded by Revision 2):** Scored `99/409 (24.21%) -> 108/409 (26.41%, +2.20 pp, p = 0.417)` on `150k + 160k` held-out; replacing the hard cutoff with smooth value-based corruption/Diwan pricing and dropping `age_cards.rs` improved held-out WR to `28.57% (+5.61 pp, p = 0.0315)` while preserving 36 Capitals wins and eliminating overlap with `#1137`.
- Only Hard-only pins moved (`scripted_hard_city_fire_tape`: `7945808792921923515 -> 7797809165942541646`, plus the Hard-only turn-3 pins in `crates/wasm/src/lib.rs`); Easy/Normal `default_ai_tapes` remain byte-identical.
