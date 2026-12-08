# Hard Rome AI Part 2: Barbarian XP Farming, Anti-Trickle Sieges & Early Colony Sniping (Refs #1049)

**Date:** 2026-12-08
**Branch:** `gemini/rome-ai-10pct-p2` (`Refs #1049` — incremental Hard-Rome-only gain; `#1049` stays open for Part 3 toward `≥10%`)
**Baseline:** `origin/master` `7c5641602` / `85c97c6f1` (Rules 120)

## Summary

Building on Part 1 (`#1069`) and Rules 117 (`#1093`, Rome `+50%` combat strength vs. Barbarians), this 32-iteration campaign (`v25`–`v56`, >15,000 paired GitHub Actions games) lifts Hard Rome on Rules 120 from **6.25% → 7.50% (+1.25 pp, +0.88 pp avg VP share)** across 960 paired 6-player Hard FFA games covering all 10 rival factions, with **Roster A jumping +52% relative (`4.38% → 6.67%`, +1.48 pp VP share)**, **0/480** non-Rome lobby diffs, and **0** panics.

## Paired Rules 120 GitHub Actions Results (`ai-bench.yml`, plain shipped Hard, `--search none`)

> Note: The 960-game paired Rules 120 runs below were measured on `1542ff605` / `33e664438` before a review fix in `crates/ai/src/barbarians.rs` that gates the guarded-camp `+50%` pair bonus strictly on Hard Rome (`rome_barb_hunter`, leaving Easy/Normal unchanged) and falls through to existing ranged/pair logic when a solo recruit has no executable attack or staging move.

| Cohort (240 paired 6p games each) | Baseline | Candidate (`v56`) | Delta | Paired Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| **Fresh Held-Out Roster A** (`110001..110240`) | 10/240 (4.2%) | **14/240 (5.8%)** | +1.7 pp | +12/-8 | **+1.47 pp** | `48055233586` |
| **Fresh Held-Out Roster B** (`130001..130240`) | 17/240 (7.1%) | **19/240 (7.9%)** | +0.8 pp | +12/-10 | -0.08 pp | `48055239611` |
| **Fresh Held-Out Combined (480g)** | **27/480 (5.62%)** | **33/480 (6.88%)** | **+1.25 pp** | **+24/-18** | **+0.70 pp** | — |
| **Dev Roster A** (`50001..50240`) | 11/240 (4.6%) | **18/240 (7.5%)** | +2.9 pp | +13/-6 | **+1.50 pp** | `48051233447` |
| **Dev Roster B** (`70001..70240`) | 22/240 (9.2%) | **21/240 (8.8%)** | -0.4 pp | +14/-15 | **+0.61 pp** | `48051238264` |
| **Pooled Rules 120 (960g, all 10 rivals)** | **60/960 (6.25%)** | **72/960 (7.50%)** | **+1.25 pp** | **+51/-39** | **+0.88 pp** | — |
| **Standard 6p FFA non-Rome lobbies** (`100001..100480`, 480g) | — | **0/480 diffs** | 0.00 pp | +0/-0 | 0.00 pp | `48020087078` |

## Key Findings

1. **Conditioned on city count, Hard Rome is already top-tier:** at `C100 >= 5`, Hard Rome wins **33.7%** (`29.3%` Roster A, `39.5%` Roster B), vs **1.0%** at `C100 <= 4`. The entire remaining gap to `≥10%` is pushing `P(C100 >= 5)` from ~21% toward ~30%+.
2. **What worked:**
   - **Barbarian XP farming (`barbarians.rs`, `military.rs::rome_barbarian_xp_hunt`):** Solo-clearing guarded camps with Rome's `+50%` bonus (10 hexes), XP kill-feeding before ranged/focus fire, a short 4-hex home detour for 1 recruit during war, and T45+ 18-hex peacetime surplus expeditions.
   - **Anti-trickle siege & wounded-veteran protection (`rome_finish.rs`, `rome_second_war.rs`):** Turning off 1-by-1 lone attacks into `>40 HP` cities (`>15` expected attacker damage), raising post-hit HP floors (`35` recruits / `50` level-1+ veterans), and releasing wounded level-1+ veterans (`<60 HP`) from `rome_finish_holds` prevented opening meatgrinders (e.g., `seed 50022` losing 6 straight Spearmen).
   - **Walled opening escape (`rome_opening.rs`, `rome_finish.rs`, `diplomacy.rs`):** Refusing fresh declarations into finished Walls and offering `rome_walled_no_siege_peace` cut stuck 0-capture opening wars in half (`16.5% → 8.8%`).
   - **Early `-4` GPT melee push & T25+ colony sniping (`production.rs`, `rome_second_war.rs`):** Allowing modest early deficit (`<4` cities, `T<=70`, `net >= -4`, non-zero runway) in training and `buy_rome_melee`, plus activating `rome_second_war` from T25 to snipe unwalled 2nd/3rd cities with 3+ fit melee.
   - **Mid-game conversion (`params.rs`, `production.rs`, `research.rs`):** `HARD_ROME_BASE_KNOBS = (75, 65, 95, 100, 25)` + `second_front_temperament = -50`, `+250` unthreatened `hard_core_infra`, `BuyTile` for Iron/Coal/Oil, and `BronzeWorking`/`IronWorking` (`+200`), `Mathematics` (`+100`), `Engineering` (`+100`), and `Education`/`PrintingPress`/`Electronics` (`+120`) research priorities.
3. **What regressed (do not repeat):**
   - Over-aggressive early deficit (`-5` GPT / `T<=75` / `<5` cities or 1-city `cap = 6`) crashed win rate (`5.8%–7.7%`).
   - `rome_recruit_captures = 1` regressed Roster B in both `v34` and `v50`.
   - `military = 55` boosted Roster A (`7.9%`, `+1.60 pp` VP share) but weakened Roster B defense (`7.5%`); `military = 65` keeps the Roster A VP lift (`+1.50 pp`) while preserving Roster B.
   - `rome_frontier_walls`, global walled-no-siege Peace through T120, `army_hard_extra = 1`, and 12-turn late founding range all measured neutral or negative.
