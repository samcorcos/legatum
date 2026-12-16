# Hard Russia R2 — Pop-Safe Conscription, Dogpile Peace, Expansion & Swarm/Siege Aggression (#2023)

- **Date:** 2026-12-16
- **Issue / PR:** Closes #2023, PR #2024 (`gemini/hard-russia-r2`, Refs #1160)
- **Scope:** Hard Russia only (`crates/ai/` only; zero `crates/core` edits; `-2` net production and total lines in `crates/ai/`; Easy/Normal and non-Russia lobbies unchanged).

## Diagnosis
Post-nerf (`-10%` combat penalty on Mass Conscription units), Hard Russia suffered from the lowest survival in 6-player FFA (`66–68%` alive) and chronic population drain (`45.7` avg Pop vs `60–74` for top factions):
1. **Conscript Pop-drain loop:** Mass Conscription (`-1 Pop` on `Melee | Ranged | Mounted`) drained Pop-2..5 Russian cities before they finished Food/Science/Gold core buildings (`Granary`/`Zemstvo`/`Library`/`Market`/`University`/`Bank`/`ResearchLab`), while both `production.rs` surplus Gold buys and `search/win_plan.rs::refine_gold_spending` rush-bought conscripts out of Pop `<= 4` cities.
2. **Pop-2 Farm-spam trap:** `production.rs::food_support` gave `+3,600` priority to Farms in every Pop-2 Russian city (`c.population < 3`), starving early infrastructure and military builds.
3. **Missing multi-front `dogpile_peace`:** Russia was the only ratcheted faction omitted from `search/win_plan.rs` multi-front `dogpile_peace`, causing `84/512` eliminations in Turns 161–220.
4. **Under-expanded & overly timid for a 50%-off swarm:** Russia lacked a `production_settler_percent` override (`c50 = 3.25`, `c100 = 5.10` vs Egypt `3.56`/`5.71`) and high `unit_preservation = 140` / `veteran_value_percent = 65` with low `aggression = 50` and high `target_wall_cost = 180` caused its 50%-off swarm to stall on captures (`Cap+ = 4.63`), while under-building Aircraft and Siege (both exempt from Russia's `-10%` combat penalty and `-1 Pop` cost).

## Changes (Hard Russia only)
1. **`crates/ai/src/production.rs`:**
   - Tightened `food_support` on Hard Russia from `c.population < 3` to `c.population < 2` (ending Pop-2 Farm spam).
   - Extended Mass Conscription Pop-protection on Hard Russia (`t.army >= cities + 2`, `c.population <= 5`, unthreatened) while core Food/Science/Gold buildings are available, and guarded Hard Russia surplus Gold buys from draining unexposed `c.population <= 4` cities.
   - Added Hard Russia to `rome_market_pivot` (bankruptcy guard at `>= 3` cities, `GPT <= 2`), raised Hard Zemstvo priority (`320 + k.economy * 3 + k.expansion`), and added Hard unit-class bonuses for Cossacks (`+220`) and Aircraft (`+160`, exempt from `-10%` and `-1 Pop`).
2. **`crates/ai/src/search/win_plan.rs`:**
   - Added `Faction::Russia` to multi-front `dogpile_peace` and era-current `use_fresh_mil` Gold buying, while guarding `refine_gold_spending` against `consumes_population` buys in undamaged `c.population <= 4` Russian cities.
3. **`crates/ai/src/research.rs` & `crates/ai/src/goal_actions.rs`:**
   - Added post-`Feudalism` `+120` research priority on `Education | PrintingPress | Electronics | Flight | MilitaryScience` for Hard Russia, and shifted Hard `scorched_earth_now` late threshold `82 -> 92` (keeping instant-win under threat).
4. **`crates/ai/src/params.rs`:**
   - Updated `HARD_RUSSIA_BASE_KNOBS` to `(90, 76, 98, 100, 65)` and Hard Russia decisions: `army_war_extra = 5`, `unit_preservation = 115`, `veteran_value_percent = 25`, `escort_home_distance = 0`, `production_settler_percent = 130`, `feudalism_bias = 260`, `research_science_percent = 130`, `surplus_purchase_percent = 200`, `walls_near_enemy_bonus = 220`, `war_siege = 240`, `target_wall_cost = 120`, `campaign_wall_cost = 80`.

## Verification
- **512-game 6p FFA screen (`ai-bench.yml` run `49801263888`, `45b1e08ee` vs `b6a27c8d5`, `include_faction=russia`, seeds `10290001..10290512`, 0 panics):** Russia **`55/512 (10.7%) -> 91/512 (17.8%)` (`+7.0 pp`, `+62/-26`, `p = 0.000`, `VP Share Δ +1.80 pp`)**.
- **Pre-declared untouched 2,048-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, `14412f9ac` vs `origin/master 845afb44b95a6c4b42f6cca74dbd970d1a03e072`, `include_faction=russia`, seeds `10310001..10312048`, 0 panics):**
  - Block 1 (`49804869083`, `10310001..10310512`): `73/512 (14.3%) -> 81/512 (15.8%)` (`+1.6 pp`, `+53/-45`, `p = 0.480`, `VP +1.47 pp`)
  - Block 2 (`49804875452`, `10310513..10311024`): `57/512 (11.1%) -> 81/512 (15.8%)` (`+4.7 pp`, `+58/-34`, `p = 0.016`, `VP +2.01 pp`)
  - Block 3 (`49804881953`, `10311025..10311536`): `59/512 (11.5%) -> 68/512 (13.3%)` (`+1.8 pp`, `+46/-37`, `p = 0.380`, `VP +0.58 pp`)
  - Block 4 (`49804887795`, `10311537..10312048`): `66/512 (12.9%) -> 91/512 (17.8%)` (`+4.9 pp`, `+60/-35`, `p = 0.013`, `VP +1.96 pp`)
  - **Pooled (2,048 games):** **`255/2,048 (12.45%) -> 321/2,048 (15.67%)` (`+3.22 pp` [+25.9% rel], 4/4 blocks positive, flips `+217/-151`, exact two-sided McNemar `p = 0.000683`, mean `VP Share Δ = +1.505 pp`)**.
- **Human-play gate & pins:** Exact-head 3-part `tools/sim/human_bench.py` (`proxy`, `checkpoints`, `replay`) `Gate: PASS` (results posted on PR #2024); `12/12` Easy/Normal `determinism` and `scripted_hard_city_fire_tape_is_pinned` pass.
