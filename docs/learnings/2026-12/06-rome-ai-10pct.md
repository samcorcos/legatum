# Hard Rome AI: 23-Iteration Campaign & Structural Ceiling Analysis (#1049)

**Date:** 2026-12-06  
**Branch:** `gemini/rome-ai-10pct` (PR #1069; incremental improvement, `Refs #1049` — does not meet `#1049`'s `≥10%` target)  
**Baseline:** `origin/master` `f3d7d537e` (Rules 112, post-tactical rivers `#1026`, `rush_prior_turn = 45`)

## Summary

Across 23 iterations (~6,000 simulated games locally and on GitHub Actions `ai-bench.yml`), we isolated an exploratory, minimal Hard-Rome-only improvement (`v21`, 0 core rule changes, Easy/Normal untouched). In historical cap-on (`multifront_war_cap = 1`) benchmarks on Rules 112, `v21` tripled Rome's win rate on Roster A (`1.7% → 5.4%`) and raised combined 480-game 6-player win rate across all 10 rival factions from `4.4% → 6.0%` (`+1.7 pp`), with zero panics. In the shipped PR, `multifront_war_cap` stays opt-in (`0`) pending paired `hill_suite` acceptance per `#652`, so no win-rate gain is claimed for the final cap-off configuration without a separate cap-off paired run. This is an incremental AI improvement (`Refs #1049`), not completion of `#1049`'s `≥10%` target: Rome remains below 10% on post-rivers 6p FFA and `#1049` stays open.

## Historical Cap-On (`multifront_war_cap = 1`) Paired GitHub Actions Benchmarks (`ai-bench.yml`, shipped Hard, no search)

> **Note:** Both the Rules 112 (480-game) and Rules 116 (96-game, `be51d5670`) cohorts below were measured with `multifront_war_cap = 1` enabled for Hard Rome. In the shipping PR, `multifront_war_cap` remains opt-in (`0`) pending `#652` paired `hill_suite` acceptance; no separate cap-off paired cohort has been run.

| Suite (240 paired 6p games each, `--rotate-factions`) | `master` (`f3d7d537e`, Rules 112) | `v21` (`gemini/rome-ai-10pct`) | Delta |
|---|---:|---:|---:|
| **Roster A** (`Rome,Germany,Aztecs,Byzantium,Athens,India`, seeds `10001..10240`, run `47745623184`) | 4/240 (1.7%) · VP 1.84 · C50 2.46 · C100 2.68 · EndC 1.23 · Elim 69.6% | **13/240 (5.4%)** · VP 2.14 · C50 2.55 · C100 2.82 · EndC 2.21 · Elim 56.7% | **+3.8 pp** (3.25×) |
| **Roster B** (`Rome,Sparta,Egypt,Mongols,Celts,Switzerland`, seeds `30001..30240`, run `47745627086`*) | 17/240 (7.1%) · VP 1.99 · C50 1.82 · C100 2.19 · EndC 1.74 · Elim 63.7% | **16/240 (6.7%)** · VP 2.02 · C50 1.79 · C100 2.18 · EndC 1.65 · Elim 70.8% | -0.4 pp (+0.03 VP) |
| **Combined (all 10 rivals, 480 paired games)** | 21/480 (4.4%) · VP 1.92 · EndC 1.48 · Elim 66.7% | **29/480 (6.0%)** · VP 2.08 · EndC 1.93 · Elim 63.7% | **+1.7 pp** |

### Historical Cap-On (`multifront_war_cap = 1`) Rules 116 Paired Smoke (`ai-bench.yml`, shipped Hard, no search)

| Suite (96 paired 6p games, `--rotate-factions`, run `47825753954`) | `master` (Rules 116) | Candidate (`be51d5670`) | Delta |
|---|---:|---:|---:|
| **Roster A** (`Rome,Germany,Aztecs,Byzantium,Athens,India`, seeds `10001..10096`) | 5/96 (5.2%) · VP 2.43 · C50 2.42 · C100 2.95 · EndC 2.42 · Fnd 1.85 · Cap/L 4.73/2.58 · Elim 58.3% | **5/96 (5.2%)** · VP 2.41 · C50 2.42 · C100 2.86 · EndC 2.46 · Fnd **2.41** · Cap/L 4.09/2.88 · Elim **54.2%** | 0.0 pp wins, +0.56 Fnd, -4.1 pp Elim, 0 panics |

*(Tradeoffs on Rules 116: equal wins 5/96 and slightly lower captures 4.73 → 4.09 offset by +0.56 more founded cities, -4.1 pp lower elimination rate, higher end cities 2.42 → 2.46, and 0 panics — retaining the incremental scope alongside the 480-game Rules 112 evidence.)*

*\*Reproducible Roster B aggregation:* In run `47745627086`, all 12 simulation shards (`ai-bench-shard-0` through `ai-bench-shard-11`, 240 paired games on seeds `30001..30240`, 0 panics) completed and uploaded their JSON outputs, but the workflow's `Summarize paired results` job failed with `ValueError: Seed 30081: mismatched search seat (0 vs 1)` in `tools/sim/summarize_matrix.py:58` because the run used `--search-turns 0` (no search seat). To reproduce the Roster B and combined figures directly from the uploaded artifacts:
1. Download all 12 shards from each run into separate directories (`gh run download 47745623184 -p "ai-bench-shard-*" -D rosterA` and `gh run download 47745627086 -p "ai-bench-shard-*" -D rosterB`).
2. Pair `base_XX.json` and `cand_XX.json` records across each directory by `game["seed"]` (240 seeds per roster, 480 total).
3. Extract the `Rome` player record (`p["faction"] == "Rome"`) in each game and aggregate `won`, `vp`, `cities_at_turns["50"]`, `cities_at_turns["100"]`, `cities`, `!alive`, and War 1 captures (`wars[0]["captures"]` when `wars` is non-empty).

*(Pre-rivers `a716a0932` 8-player `--all-factions` 176-game census with 128 Rome seats reached 13/128 = **10.2%** on `v13`.)*

## What Worked (`v21`)
1. **Hard-only Rome retune (`params.rs`, `scripted.rs`):** `HARD_ROME_BASE_KNOBS = (75, 70, 85, 95, 60)` + `walls_near_enemy_bonus = 150` applied consistently through both `ScriptedBrain::with_difficulty` and `ScriptedBrain::with_params` (while preserving explicit equal-default JSON overrides and leaving Easy/Normal unchanged). Raises mid-game economy/science and Castrum defense while preserving Rome's full military/aggression tempo. *(Note: the historical `v21` benchmarks above also tested `multifront_war_cap = 1`, which is kept opt-in at `0` in the shipped PR pending paired `hill_suite` acceptance per `#652`.)*
2. **Late-game wounded-veteran retreat bugfix (`civilians.rs`):** Previously `found_now` caused *all* wounded level-1+ Roman melee units (even elite level-3/4 fighters at 10+ cities) to retreat home to heal for founding. Gating on `rome_wants_more_cities()` and restricting to `level == 1` once `own_cities >= 4` eliminates late-game military sabotage.
3. **10-city founding cap + Pop-2 Legionary founding (`rome_found_now.rs`):** Raises cap from 6 → 10 (8 after T160), lowers established `min_score` 25 → 15, uses a threat-aware wartime standing-army floor, and upgrades a level-1 Spearman standing on its founding site in own land to a Legionary when affordable.
4. **Early/mid melee Gold buying (`production.rs::buy_rome_melee`):** Lets Rome spend early/mid Gold on melee units (its equivalent of buying Settlers) while below 6 cities through T90.

## What Failed / Regressed (Do Not Repeat)
- **Delayed opening / tighter staging (`v23`):** Requiring 3-close melee against capitals + 4th for `walls_building` dropped War 1 capture rate (`61.3% → 55.8%`) and crashed Roster A (`5.4% → 1.7%`).
- **Deep Barbarian XP farming (`v11`, `v15`, `v22`):** Sending recruits 16–20 hexes out to hunt/scout Barbarians dispersed Rome's conquest army and dropped captures on Roster B (`2.92 → 2.69`, `6.7% → 5.4%`).
- **Drill rotation + recruit-capture delays + early walled peace (`v13`–`v20`):** Helped Roster A slightly in some builds, but hurt Roster B (`7.1% → 5.0%`) against fast counter-attackers (Sparta, Egypt, Mongols).
- **Lowering `military`/`aggression` or zeroing `army_hard_extra` (`v3`, `v18`, `armA`, `armB`):** Unlike Sparta (which trains Settlers), Rome's melee units *are* its Settlers; cutting peacetime melee quota starved expansion and dropped captures.
- **Granary-first opening (`v4`), pre-march Siege (`v12`), raze-blocking (`v6`, `v7`, `v17`), `defend_margin_percent: 240` (`arm1`):** All regressed.

## Structural Ceiling Below 10% on Post-Rivers 6-Player FFA
Stratifying all 480 paired games (Rules 112 `master` `f3d7d537e` vs candidate `v21`) by whether Rome's first war (`wars[0]["captures"]`) takes ≥1 city shows that conversion after a successful War 1 improved, while War-1-zero games remain near-unwinnable:
- **Candidate `v21`:** when War 1 takes ≥1 city (`274/480 = 57.1%`), Rome wins **9.9%** (`27/274`); when War 1 takes 0 cities (`206/480 = 42.9%`), Rome wins **1.0%** (`2/206`).
- **Baseline `master` (`f3d7d537e`, Rules 112):** when War 1 takes ≥1 city (`277/480 = 57.7%`), Rome wins **6.9%** (`19/277`); when War 1 takes 0 cities (`203/480 = 42.3%`), Rome wins **1.0%** (`2/203`).

Three core/meta interactions cap AI-only Rome at ~5.5–7% on 6p FFA:
1. **T14–T17 Walls (`rush_prior_turn = 45`) + Tactical Rivers (`#1026`):** 4/5 Roster A rivals finish Walls before Rome's 3-Spearman wing arrives, and 3/5 Roster B rivals (Egypt, Sparta, Switzerland) hard-counter early rushes.
2. **Faction Goal VP deficit (`Colonia Victrix` = 0.02 VP/game):** Every rival averages +1.2 to +2.0 VP from its faction goal; Rome's level-3 (90 XP) border-founding requirement almost never triggers in Hard FFA.
3. **Settler-free expansion deficit:** Rome averages 1.8–2.0 foundations/game vs 3.8–5.0 by T100 for Settler civs.

Reaching ≥10% on post-rivers 6p FFA likely requires either a targeted core-rules adjustment (e.g., making `Colonia Victrix` achievable at level 2 instead of level 3, or tuning Rome's early XP/Walls interaction) rather than further brittle AI heuristics.
