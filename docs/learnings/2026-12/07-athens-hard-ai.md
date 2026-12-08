# Hard Athens AI: wide Lyceum expansion, legacy handicap cleanup, and Broadcast/Treatise Age-card closing (Refs #1115)

Date: 2026-12-07
Branch: `gemini/athens-ai-25pct` (PR #1118)
Scope: Strictly `(Faction::Athens, AiDifficulty::Hard)` — zero `crates/core` edits, zero non-Athens diffs (`0/403`), Easy/Normal tape pins byte-identical.

## Diagnosis
Across 1,200 paired 6-player Hard FFA baseline games (`master`, Rules 119, default 9-faction pool, plain shipped Hard), Athens averaged ~19.1% WR (`#1` in techs, `#2` in VP) but was held back by legacy pre-upkeep `BUILTIN_FACTION_DECISIONS` handicaps (`production_building_percent = 70`, `production_military_percent = 72`, `research_economy_percent = 74`, `settler_min_site_score = 90`, `opening_chain_turn = 44`, `war_siege = 0`, `recover_hp = 82`, `strike_eagerness = -60`, `peace_lean = 0`, `min_seat_war_odds = 2`, `conquest_min_cities = 1`) and low `economy = 65` / `military = 39`.

## What Worked
1. **Hard-only base knobs & legacy handicap cleanup (`crates/ai/src/params.rs`):**
   - `HARD_ATHENS_BASE_KNOBS = Knobs::new(100, 48, 100, 90, 52)` via `builtin_base` (Easy/Normal keep `Knobs::for_faction`).
   - `BUILTIN_HARD_FACTION_DECISIONS` for Athens: wide Lyceum expansion (`settler_min_site_score = 40`, `settler_chain_priority = 1500`, `settler_open_cities = 5`, `settler_priority = 400`, `opening_chain_turn = 80`, `production_settler_percent = 140`), balanced buildings/military/research (`production_building_percent = 95`, `production_military_percent = 95`, `research_economy_percent = 105`, `research_science_percent = 110`), and defensive/war discipline (`walls_near_enemy_bonus = 150`, `second_front_temperament = -50`, `war_siege = 120`, `recover_hp = 50`, `strike_eagerness = 0`, `peace_lean = 60`, `min_seat_war_odds = 15`, `conquest_min_cities = 2`), while keeping Athens's lean upkeep guards (`army_war_extra = 0`, `troop_runway = 26`, `surplus_upkeep_turns = 88`, `surplus_purchase_percent = 259`) suited to +1 Gold Markets.
2. **Broadcast-aware World Age card closing & fast Treatise (`crates/ai/src/age_cards.rs`):**
   - When Hard Athens still has `Action::Broadcast` (+2 VP) available, subtract 2 VP from `short` when checking whether an Age card completes the victory target.
   - Allow unthreatened Hard Athens to start a `Treatise` playable in `<= 2` turns of Science income even while at war.

## What Did Not Work (Ruled Out in Screening)
- Raising wartime/peacetime troop upkeep (`army_war_extra = 2`, `troop_runway = 10`, `military = 60`) or scaling down Market valuation starved Athens's +1 Gold Market treasury and lowered WR (`17.8% -> 17.3%`).
- `walls_garrison_value = 100` + `war_footing = 1` severely degraded building/city snowball (`17.8% -> 8.5%`).
- Early Wonder steering (`work_plan_turn = 75`), early Emigration (`age_card_patience = 4`), longer Tribute hoarding (`tribute_save_turns = 25`), and over-settling (`settler_priority = 1500`, `settler_pipeline = 3`) reduced WR relative to the clean `v3` configuration.

## Paired Benchmark Results (GitHub Actions `ai-bench.yml`, Rules 119, 6p Hard FFA, 0 panics)
- **Screening (600 games, `50001..50300` run `47948099503` + `70001..70300` run `47948105007`, vs `c6c9dd171`):** `71/398 (17.84%) -> 87/398 (21.86%, +4.02 pp, flips +55/-39, p = 0.1214)`, `0/202` non-Athens diffs.
- **Fresh Held-Out Confirmation (600 games, `130001..130300` run `47978888154` + `140001..140300` run `47978891911`, vs `e0e881b55`):** `81/399 (20.30%) -> 88/399 (22.06%, +1.75 pp, flips +54/-47, p = 0.5507)`, `WR|Alive 30.9% -> 35.3%`, `0/201` non-Athens diffs.
- **Pooled (1,200 paired games, 797 Athens seats):** `152/797 (19.07%) -> 175/797 (21.96%, +2.89 pp, flips +109/-86, p = 0.1149)`, `#1` of all 9 factions across all 4 cohorts, `0/403` non-Athens diffs.
