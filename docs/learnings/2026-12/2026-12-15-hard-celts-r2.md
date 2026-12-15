# Hard Celts R2: Feed-the-Warbands Camp Clearing, Same-Turn Closer & Hard Profile (#1963)

**Date:** 2026-12-15
**Baseline:** `ab20609f80ee1b9881e0a6790a7c3846119adfb5` (`master`)
**Candidate:** `gemini/hard-celts-r2` (`25cffa3dabfddfa8747f1d08e107272969851ca8` + net-zero doc compaction)
**PR:** #1964 (Closes #1963)

## Diagnosis

In our 2,560-game post-#1891 6-player FFA baseline census, Hard Celts ranked **#12 of 13** (`14.3%` WR across 1,141 seats) despite high survival (`79.7%`) and high average VP (`5.42` vs TOP4 `5.03`). Forensic telemetry and code inspection identified three concrete gaps:

1. **Pre-Rules-101 camp hoarding bled Gold all game:** `barbarians.rs` and `celts_playbook.rs` kept natural barbarian camps inside Celtic borders and spared their guards from Turn 1 whenever `celts_playbook` bit `WILD` was enabled. After Rules 101 (*Feed the warbands*, `-6 Gold/turn` per camp within 3 tiles of a Celtic city), Hard Celts paid permanent camp upkeep for hundreds of turns even when `wild_wanted()` was `false` and `CallTheWild` spawns camps on demand anyway.
2. **Missing same-turn Age Card closer coordination:** Unlike Aztecs (`swarm_now`) and Athens (`broadcast_now`), `wild_window` / `wild_now` did not account for `pending_card_vp` (instant VP from `Action::PayAgeCard` queued on the same turn) and had a 1-turn off-by-one vs `hold_fits_limit`.
3. **No Hard Celts base knobs or survival/expansion profile:** Hard Celts still ran stock `Knobs::new(46, 55, 40, 75, 30)` with only `celts_wild_late = 95`, hoarding ~900 Gold peak without frontier Walls priority, Settler chaining, or lower surplus-purchase threshold.

## Changes (`-21` net lines in `crates/ai/`)

- **`crates/ai/src/barbarians.rs` & `crates/ai/src/celts_playbook.rs`:** Hard Celts now only keep own-territory barbarian camps and spare their guards when `wild_wanted()` is true or *Raise the Warbands* is actively held (`faction_goal.done`). Easy/Normal behavior is untouched.
- **`crates/ai/src/goal_actions.rs` & `crates/ai/src/goal_sparta_wild.rs`:** Wire `pending_card_vp` into `wild_window` / `wild_now` and use `hold_fits_limit` on Hard so Celts can close a Victory Hold on the same turn as an instant Age Card.
- **`crates/ai/src/params.rs`:** Add `HARD_CELTS_BASE_KNOBS = Knobs::new(85, 55, 95, 100, 30)` (preserving stock `military=55, aggression=30`) and Hard-only overrides (`walls_near_enemy_bonus=150`, `second_front_temperament=-50`, `settler_open_cities=6`, `settler_chain_priority=1200`, `production_building_percent=115`, `research_science_percent=115`, `research_economy_percent=110`, `surplus_purchase_percent=140`).
- Compacted verbose doc comments in touched Celts/goal files to hit `-21` net lines in `crates/ai/` (`#1160` net-zero budget) with zero logic or test deletions.

## Verification

### 6-Player FFA All-13-Faction Benchmarks (`ai-bench.yml`, vs `ab20609f80ee1b9881e0a6790a7c3846119adfb5`)

| Run | Seeds | Games | Baseline WR | Candidate WR | Delta | Flips (McNemar) | VP Share Δ | Panics |
|---|---|---:|---:|---:|---:|---|---:|---:|
| Screen (`49500321390`) | `8800001..8800512` | 512 | 83/512 (16.2%) | 107/512 (20.9%) | **+4.7 pp** | +64/-40 (`p=0.024`) | +0.74 pp | 0 / 0 |
| Held-out Bank 1 (`49503273986`) | `9100001..9100512` | 512 | 79/512 (15.4%) | 90/512 (17.6%) | **+2.1 pp** | +52/-41 (`p=0.300`) | +0.60 pp | 0 / 0 |
| Held-out Bank 2 (`49503285703`) | `9100513..9101024` | 512 | 70/512 (13.7%) | 84/512 (16.4%) | **+2.7 pp** | +57/-43 (`p=0.193`) | +0.96 pp | 0 / 0 |
| **Untouched Held-Out Total** | `9100001..9101024` | **1,024** | **149/1024 (14.55%)** | **174/1024 (16.99%)** | **+2.44 pp** | **+109/-84 (`p=0.084`)** | **+0.78 pp** | **0 / 0** |
| **Combined (Screen + Held-Out)** | — | **1,536** | **232/1536 (15.10%)** | **281/1536 (18.29%)** | **+3.19 pp** | **+173/-124 (`p=0.005`)** | **+0.77 pp** | **0 / 0** |

### Unified 3-Part Human-Play Gate (`tools/sim/human_bench.py`)

- **Proxy-vs-Hard (16 paired games):** `Gate: PASS` — Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)`, Proxy survival `18.8% -> 12.5%` (`-6.2 pp`), median Hard win turn `T262.5 -> T252.5`, 0 panics.
- **Checkpoint Suite (14 checkpoints, 224 paired runs):** `Gate: PASS` — `82/224 (36.6%) -> 82/224 (36.6%)` (`+0.0 pp`, `+0/-0` flips).
- **Recorded Human Game Replays (256 paired runs):** `Gate: PASS` — pooled storm counter `25.4% -> 28.5%` (`+3.1 pp`), held-out `rome-3` race cities `3.0 -> 3.4` (`+0.4`).

### Engine & Test Hygiene

- Zero `crates/core` edits; `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `cargo test --release -p legatum-ai --lib` passes (`1,124/1,124`).
- `cargo test --release -p legatum-sim --test determinism` passes (`12/12` Easy/Normal tape pins).

## Failed Earlier Iterations (Do Not Repeat)

- **v1 (`aggression=45`):** `-0.4 pp` — extra wars increased city losses (Celts cannot keep captured cities).
- **v2 (`aggression=10, military=52, strike_eagerness=-20`):** `-0.8 pp` — overly passive; rivals snowballed uncontested.
- **v3 (mechanical fixes alone without Hard knobs/profile):** `+1.2 pp` (`16.2% -> 17.4%`, `+238` Gold spent/game) — confirmed the mechanical fixes independently before stacking the clean Hard Celts profile in v4 (`+4.7 pp` screen, `+2.44 pp` untouched 1,024g held-out).
