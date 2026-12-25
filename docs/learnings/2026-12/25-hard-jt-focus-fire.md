# Hard AI Tactical Search: Focus-Fire Melee Combos, Legal Move Steps & Full Coordinate Descent (2026-12-25)

## Problem & Root Cause

Audit of `crates/ai/src/search/joint_tactics.rs` (Layer 2 joint-army tactical search, used by Hard AI's `k=0,jt,vf,wp` search stack) found four interacting defects in candidate generation and coordinate descent:

1. **Premature Stage 2 coordinate-descent abort (`break` instead of `continue`):** When any unit with `opts.len() <= 1` appeared in `portfolios` and was not in `fixed_units` (most commonly a pinned city garrison on a `Defend` theater, which sorts first because it has `distance == 0`), Stage 2 executed `break`, aborting coordinate descent for every remaining unit in the theater.
2. **Faction-limited `fixed_units` guard:** Only Rome and Inca protected `Order::FoundCity`, `Order::UpgradeUnit`, and `Order::UpgradeSiege` orders from being overwritten by tactical search; the other 11 factions could have in-theater upgrades or city foundations clobbered.
3. **Legal multi-step move candidates in `unit_portfolio`:** The BFS for reachable empty tiles checked `spent >= moves` before adding the next tile's terrain `step`, inserting unreachable 2-cost Hills/Forest tiles (`spent = 1, step = 2 -> next = 3`) instead of enforcing `legatum_core::rules::movement::can_step(moves - spent, moves, step)` against `GameState::unit_step_cost_from` (preserving Inca rough-terrain movement and Chariot Archer step costs while keeping Coast excluded via `map.move_cost`).
4. **Ranged-then-melee focus-fire blind spot:** `unit_portfolio` filtered melee attack options against start-of-turn enemy HP (`win_chance >= 35 || (hp <= 35 && win_chance >= 20)` for `low`, `win_chance >= 40` for `hi`). Because ranged volleys resolve before movement in Legatum's engine, melee finishers against healthy enemies softened by friendly ranged units on the same turn were never offered to coordinate descent.

## Change (`crates/ai/src/search/joint_tactics.rs`, `-6` net prod and total lines)

- Always `continue` past `opts.len() <= 1` units in Stage 2 coordinate descent.
- Extend `fixed_units` (`FoundCity | UpgradeUnit | UpgradeSiege`) to all 13 factions.
- Keep the `map.move_cost(n)` guard (excluding Coast) and enforce `legatum_core::rules::movement::can_step(moves - spent, moves, step)` using `GameState::unit_step_cost_from(&arena.state.units[&unit], at, n)`, capping `next = (spent + step).min(moves)` when building `dist_cost` in `unit_portfolio`.
- Relax `unit_portfolio` melee target filters to `win_chance >= 15 || expected_damage_to_defender >= 25 || (e.hp <= 45 && win_chance >= 10)` (`low`) and `win_chance >= 20 || expected_damage_to_defender >= 25` (`hi`), while Stage 3 out-of-sample paired confirmation (`CONFIRM_SAMPLES = 12`, `MIN_GAIN = 20`, `t >= sqrt(2)`) continues to reject bad trades.
- Add unit tests covering `unit_portfolio` step-cost handling for Inca vs. ordinary factions (`unit_portfolio_uses_unit_step_cost_for_inca_and_ordinary_factions`) and Stage 2 continuing past a pinned garrison (`stage2_continues_past_pinned_garrison_to_improve_later_units`).

Zero `crates/core` edits; Easy and Normal AI are byte-identical (`12/12` determinism pins unchanged).

## Benchmarks & Ablation

All `ai-bench.yml` benchmarks ran 6-player Hard FFA with `--random-all-factions` (`1-vs-5` rotated search seat, `k=0,jt,vf,wp`, `0/0` panics across all runs):

| Run | Scope | Games | Seeds | Win Rate | Delta | Flips (McNemar) | VP Share Δ | Elims |
|---|---|---:|---|---|---|---|---:|---:|
| `51817560999` | Screen (`f59f3546f` vs `62a06ce43`, `exp`) | 1,024 | `103001001..103002024` | `15.04% -> 19.53%` | `+4.49 pp` | `+131/-85` (`p=0.0021`) | `+1.05 pp` | `214 -> 203` |
| `51819587087` | Ablation (`continue`+`fixed`+`can_step` only, `bc45affca`) | 1,024 | `107001001..107002024` | `15.53% -> 17.29%` | `+1.76 pp` (observed) | `+108/-90` (`p=0.2269`) | `+0.66 pp` | `216 -> 181` |
| `51818811985` | Untouched Held-Out Batch 1 (`f59f3546f` vs `62a06ce43`, `exp`) | 2,048 | `201001001..201003048` | `16.16% -> 19.34%` | `+3.17 pp` | `+230/-165` (`p=0.0013`) | `+0.78 pp` | `400 -> 384` |
| `51821341954` | Untouched Held-Out Batch 2 (`7d666dea2` vs `origin/master 6877e0519`) | 2,048 | `202001001..202003048` | `15.19% -> 16.21%` | `+1.03 pp` (observed) | `+203/-182` (`p=0.3081`) | `+0.24 pp` | `431 -> 424` |
| **Pooled Held-Out** | **Untouched Batch 1 + Batch 2 (disjoint seeds)** | **4,096** | **4,096 disjoint seeds** | **`15.67% -> 17.77%`** | **`+2.10 pp` (`+13.4%` rel)** | **`+433/-347` (`p=0.0023`)** | **`+0.51 pp`** | **`831 -> 808`** |
| `51837538707` | Paired Inca check after `unit_step_cost_from` fix (`f808e626a` vs `62a06ce43`, 100% Inca in searched seat) | 960 | `260001000..260001959` | `16.15% -> 16.77%` | `+0.62 pp` (observed) | `+106/-100` (`p=0.728`) | `+0.32 pp` | `203 -> 184` |

- Note on Batch 1 baseline: `62a06ce43` and `origin/master` `6877e0519` are gameplay-identical in `crates/core` and `crates/ai` (only UI/phone PRs landed between them); Batch 2 verified the exact unconditional PR code commit `7d666dea2` directly against `origin/master` `6877e0519`.
- Per-faction pooled across all 4,096 untouched held-out games: 12 of 13 factions improved (Sparta `+7.16 pp, p=0.006`, India `+4.89 pp, p=0.040`; observed gains on Germany `+3.93 pp`, Inca `+2.96 pp`, Mongols `+2.19 pp`, Egypt `+2.18 pp`, Celts `+1.57 pp`, Athens `+1.35 pp`, Aztecs `+1.25 pp`, Russia `+0.62 pp`, Switzerland `+0.62 pp`, Byzantium `+0.30 pp`), with zero significant regressions (Rome `-1.92 pp, p=0.532`).
- Turn latency: `avg 2.2ms -> 2.4ms`, `p50 1ms -> 1ms`, `p95 7ms -> 8ms`, `max 134ms -> 117ms` (`51821341954`).
- The ablation (`51819587087`) shows both halves contribute additively: `continue + fixed_units + can_step` accounted for `+1.76 pp` observed (`-35` eliminations), and adding melee focus-fire candidates added the remaining lift.

## Public Human Gate (`tools/sim/human_bench.py`, `6877e0519` vs `7d666dea2`)

All three modes printed **`Gate: PASS`**:

- **`--mode proxy`:** `16/16 -> 16/16` Hard stops (`0/16` Proxy wins, `0/0` panics), average turns `274.4 -> 261.4`, median Hard win turn `T269.5 -> T255`.
- **`--mode checkpoints`:** `114/224 (50.9%) -> 126/224 (56.2%)` (**`+5.4 pp`**, flips **`+12 / -0`**, McNemar **`p = 0.0005`**); `defense` category rose `86.5% -> 99.0%` (`swiss-hold-biel` `4/16 [25.0%] -> 16/16 [100.0%]`, `+111.2` score); all 3 `held_out` checkpoints held at `31/48 (64.6%)` (`+0/-0`, `mongols-turn-on-the-banker` `+31.9` score).
- **`--mode replay`:** `+0.0` across all 35 rows (`256` pooled runs across `rome-1`, `rome-2`, `rome-3`, `inca-1`).

## Dropped Follow-Up Experiments

- **`FocusCombo` + `DefendHold` squad restarts & Turn-2 continuation (`51819423558`, 1,024g):** `+1.17 pp` observed (`p=0.434`, VP `+0.35 pp`), dropped for low signal-to-line-cost ratio (`+228` lines).
- **`score_arena` own-city pop/breach bonuses & universal ranged clear-LOS tile (`51819679798` screen `+3.61 pp, p=0.0066`; `51821062097` 2,048g held-out `-0.05 pp, p=1.0000`):** washed out on held-out (except observed Inca `+6.7 pp, p=0.052`, spun off as a dedicated Inca Hills test) and diluted Breakthrough #1 when stacked (`51821239533`, `+2.15 pp, p=0.1314`). Dropped.
- **`MIN_GAIN = 10` + `MAX_THEATERS = 3` + ranged-to-melee combo target (`51821201342`, 1,024g):** `+1.46 pp` observed (`p=0.2416`, VP `+0.15 pp`, `+2` eliminations). Dropped.
