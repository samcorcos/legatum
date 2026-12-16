# Hard Rome R2 — Unblocking Midgame Infrastructure & Higher-Tempo Siege/Economy (`#2035`)

- **Date:** 2026-12-16
- **Issue / PR:** `#2035` / PR `#2036` (branch `gemini/hard-rome-2035`)
- **Scope:** Hard Rome only — zero `crates/core` edits, `-1` net production and total lines in `crates/ai/`, Easy/Normal and non-Rome lobbies unchanged.

## Diagnosis
Post-Russia 1,024-game 6-player FFA Hard census (`49816016270`) placed Rome at `#13` (`11.6%`). Shard telemetry showed:
1. **Expansion gate:** Rome won `26.8%` whenever it reached `5+` cities by Turn 100, vs `1.1%` when stuck at `<= 4` cities (`57.5%` of games).
2. **Infrastructure starvation:** Rome sat dead last in Tech (`36.1`) and Buildings (`47.4`). Inspection of `crates/ai/src/production.rs` showed a Hard Rome forced-melee early override that hijacked every Pop-3+ city up to `cap = 6..9` through Turn 90 / `< 6` cities before allowing a Library, Market, Granary, or Catapult.

## What Changed
1. **`crates/ai/src/params.rs`:** Raised `HARD_ROME_BASE_KNOBS` `(85, 75, 95, 95, 62) -> (90, 78, 98, 100, 68)` and upgraded Hard Rome decisions: `walls_near_enemy_bonus = 200` (was `150`), `unit_preservation = 125`, `war_siege = 220` (was `100`), `recover_hp = 55` (was `45`), `production_building_percent = 125` (was `115`), `research_science_percent = 130` (was `115`), `research_economy_percent = 120` (was `110`).
2. **`crates/ai/src/production.rs`:** Tightened Hard Rome's forced-melee early override from `< 6` cities / `<= T90` / `cap 6..9` (`cap = cities + 5` in capital `<= T50`, else `cities + 3` capped at 8) to `< 5` cities / `<= T65` / `cap 4..6` (`cities + 3` in capital `<= T40`, else `cities + 2` capped at 6), freeing midgame cities to build core Science, Gold, Food, and Siege units once Rome has its initial conquest/founding force.

## Iterations Tested (6p Hard FFA, `include_faction=rome`, 512g screens)
- `v1` (knobs + siege/preservation/science/economy decisions): `+2.0 pp` (`11.3% -> 13.3%`, `VP Share Δ +0.61 pp`, run `49810736813`).
- `v2` (Food infra at 2 cities + Feudalism + `army_war_extra=3`): `+0.6 pp` (`VP +0.07 pp`, run `49814693123`) — reverted.
- `v3` (timid `135/70` + `peace_credibility=450` + Colonia save): `+0.2 pp` (`VP +0.04 pp`, run `49818502907`) — reverted.
- `v4` (extended deficit `buy_rome_melee` to T105/<5 cities): `+0.4 pp` (`VP -0.76 pp`, run `49822420765`) — reverted.
- `v5` (Sparta staging/mustering suite): `-0.8 pp` (`VP -0.52 pp`, run `49826457296`) — reverted.
- **`v6` (`v1` + tightened forced-melee choke `< 5` cities / `<= T65` / `cap <= 6`):** **`54/512 (10.5%) -> 68/512 (13.3%)`** (`+2.7 pp` [+25.9% rel], `+49/-35`, `VP Share Δ +0.66 pp`, run `49832009762`).

## Pre-Declared Untouched 2,048-Game Held-Out Verification
`ai-bench.yml`, `players=6`, `include_faction=rome`, `origin/master e86d2da9bf65c9d28f401e9d529a94e8e39970db` vs `c8d5f9457d03f179e78f6930efd5ea0d185192d1`, seeds `10430001..10432048`, 0 panics across all 2,048 paired games:

| Block | Run ID | Seeds | Baseline | Candidate | Δ WR | Flips | VP Share Δ |
|---|---|---|---|---|---|---|---|
| 1 | `49836239203` | `10430001..10430512` | `45/512 (8.8%)` | `59/512 (11.5%)` | `+2.7 pp` | `+41/-27` | `+1.27 pp` |
| 2 | `49836246266` | `10430513..10431024` | `49/512 (9.6%)` | `60/512 (11.7%)` | `+2.1 pp` | `+40/-29` | `-0.56 pp` |
| 3 | `49836254508` | `10431025..10431536` | `51/512 (10.0%)` | `57/512 (11.1%)` | `+1.2 pp` | `+38/-32` | `+0.46 pp` |
| 4 | `49836261661` | `10431537..10432048` | `57/512 (11.1%)` | `68/512 (13.3%)` | `+2.1 pp` | `+48/-37` | `+0.39 pp` |
| **Pooled** | — | **`2,048` games** | **`202/2,048 (9.86%)`** | **`244/2,048 (11.91%)`** | **`+2.05 pp` (+20.8% rel)** | **`+167/-125`** | **`+0.390 pp`** |

- **Exact two-sided McNemar:** `p = 0.016278` (`4/4` blocks positive, `0` panics).
- **Line budget:** `-1` net production & total lines in `crates/ai/`.
- **Unified 3-part `tools/sim/human_bench.py` gate:** `Gate: PASS` (details posted on PR `#2036`).
