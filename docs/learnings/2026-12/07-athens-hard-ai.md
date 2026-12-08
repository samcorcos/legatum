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
2. **Coordinated Broadcast + World Age card closing & fast Treatise (`crates/ai/src/age_cards.rs`, `crates/ai/src/goal_actions.rs`):**
   - When Hard Athens still has `Action::Broadcast` (+2 VP) available and a hold started this turn finishes by `last_turn` (`turn + hold_turns - 1 <= last_turn` via `goal_actions::hold_fits_limit`), subtract 2 VP from `short` when checking whether an Age card completes the victory target.
   - `goal_actions.rs::with_goal_actions_for_difficulty` sums instant VP from any `Action::PayAgeCard` queued on the same turn (excluding unbanked multi-turn `Price::Science` Treatises) and passes it to `broadcast_now` for Hard Athens so `PayAgeCard` and `Broadcast` fire together on the exact same turn (using the same `hold_fits_limit` boundary, and skipping Broadcast if the queued Age card alone already hits the target before the 85% late-game window).
   - Allow unthreatened Hard Athens to relax the `peace` requirement for a `Treatise` payable in `<= 2` turns of Science income while still enforcing `turns <= decisions.treatise_max_turns`.

## What Did Not Work (Ruled Out in Screening)
- Raising wartime/peacetime troop upkeep (`army_war_extra = 2`, `troop_runway = 10`, `military = 60`) or scaling down Market valuation starved Athens's +1 Gold Market treasury and lowered WR (`17.8% -> 17.3%`).
- `walls_garrison_value = 100` + `war_footing = 1` severely degraded building/city snowball (`17.8% -> 8.5%`).
- Early Wonder steering (`work_plan_turn = 75`), early Emigration (`age_card_patience = 4`), longer Tribute hoarding (`tribute_save_turns = 25`), and over-settling (`settler_priority = 1500`, `settler_pipeline = 3`) reduced WR relative to the clean `v3` configuration.

## Paired Benchmark Results (GitHub Actions `ai-bench.yml`, 6p Hard FFA, plain shipped Hard, 0 panics)
Private `hill_suite` `cells.json` is not present in this workspace, so no designer-seat gate result is claimed here; the maintainer approved shipping this incremental lift as-is while keeping `#1115` open.

### Rules 120 Paired Verification (candidate `deba46a9a` vs `origin/master` `825a4f5dd`)
Measured on `deba46a9a` (prior to the explicit `treatise_max_turns` guard and inclusive turn-limit hold boundary fix in `5b7ae7cb2`, which do not alter open-ended FFA defaults where `treatise_max_turns = 20` and `turn_limit = None`):
- **Held-out cohort A (`130001..130300`, run `47989038332`, 300 games, 207 Athens seats):** `42/207 (20.29%) -> 41/207 (19.81%, -0.48 pp, flips +21/-22, p = 1.0000)`, Alive `61.8% -> 64.7%`, `0/93` non-Athens diffs.
- **Held-out cohort B (`140001..140300`, run `47989042106`, 300 games, 192 Athens seats):** `31/192 (16.15%) -> 48/192 (25.00%, +8.85 pp, flips +30/-13, exact McNemar p = 0.0137)`, Alive `59.4% -> 65.1%`, `WR|Alive 27.2% -> 38.4%`, `0/108` non-Athens diffs.
- **Pooled Rules 120 (600 paired games, 399 Athens seats):** `73/399 (18.30%) -> 89/399 (22.31%, +4.01 pp, flips +51/-35, exact McNemar p = 0.1052)`, Alive `60.7% -> 64.9%`, `WR|Alive 30.2% -> 34.4%`, `EndC 5.19 -> 5.77`, `Cap 3.79 -> 4.33`, VP wins `62 -> 75`, `0/201` non-Athens diffs.

### Pre-Rebase History — Rules 119 (before `PR #985` / Rules 120)
- **Screening (600 games, `50001..50300` run `47948099503` + `70001..70300` run `47948105007`, vs `c6c9dd171`):** `71/398 (17.84%) -> 87/398 (21.86%, +4.02 pp, flips +55/-39, p = 0.1214)`, `0/202` non-Athens diffs.
- **Fresh Held-Out Confirmation (600 games, `130001..130300` run `47978888154` + `140001..140300` run `47978891911`, vs `e0e881b55`):** `81/399 (20.30%) -> 88/399 (22.06%, +1.75 pp, flips +54/-47, p = 0.5507)`, `WR|Alive 30.9% -> 35.3%`, `0/201` non-Athens diffs.
- **Pooled Rules 119 (1,200 paired games, 797 Athens seats):** `152/797 (19.07%) -> 175/797 (21.96%, +2.89 pp, flips +109/-86, p = 0.1149)`, `0/403` non-Athens diffs.
