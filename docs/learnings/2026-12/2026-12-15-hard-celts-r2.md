# Hard Celts R2: Feed-the-Warbands Camp Clearing, Same-Turn Closer & Hard Profile (#1963)

**Date:** 2026-12-15
**Baseline:** `ab20609f80ee1b9881e0a6790a7c3846119adfb5` (`master`)
**Candidate:** `gemini/hard-celts-r2` (`b4e396cd1` + net-zero doc compaction)
**PR:** #1964 (Closes #1963)

## Diagnosis

In our 2,560-game post-#1891 6-player FFA baseline census, Hard Celts ranked **#12 of 13** (`14.3%` WR across 1,141 seats) despite high survival (`79.7%`) and high average VP (`5.42` vs TOP4 `5.03`). Forensic telemetry and code inspection identified three concrete gaps:

1. **Pre-Rules-101 camp hoarding bled Gold all game:** `barbarians.rs` and `celts_playbook.rs` kept natural barbarian camps inside Celtic borders and spared their guards from Turn 1 whenever `celts_playbook` bit `WILD` was enabled. After Rules 101 (*Feed the warbands*, `-6 Gold/turn` per camp within 3 tiles of a Celtic city), Hard Celts paid permanent camp upkeep for hundreds of turns even when `wild_wanted()` was `false` and `CallTheWild` spawns camps on demand anyway.
2. **Missing same-turn Age Card + *Raise the Warbands* closer coordination:** Unlike Athens (`broadcast_now`) and Aztecs (`swarm_now`), Hard Celts did not include ready *Raise the Warbands* (+2 VP) in `age_cards.rs::age_payment()`, did not pass `pending_card_vp` through `goal_actions.rs::with_goal_actions_for_difficulty` / `wild_window` / `wild_now`, and `goal_sparta_wild.rs::wild_wanted()` did not read `queued_instant_age_card_vp` (so camp-clearing/guard-targeting passes could diverge on a closing turn).
3. **No Hard Celts base knobs or survival/expansion profile:** Hard Celts still ran stock `Knobs::new(46, 55, 40, 75, 30)` with only `celts_wild_late = 95`, hoarding ~900 Gold peak without frontier Walls priority, Settler chaining, or lower surplus-purchase threshold.

## Changes (`0` net lines total / `-49` net production lines in `crates/ai/`)

- **`crates/ai/src/barbarians.rs` & `crates/ai/src/celts_playbook.rs`:** Hard Celts now only keep own-territory barbarian camps and spare their guards when `wild_wanted()` is true or *Raise the Warbands* is actively held (`faction_goal.done`). Easy/Normal behavior is untouched.
- **`crates/ai/src/age_cards.rs`, `crates/ai/src/goal_actions.rs`, `crates/ai/src/goal_sparta_wild.rs`:** Wire Hard Celts' ready *Raise the Warbands* (+2 VP) into `age_payment()`, compute `pending_card_vp` for `Faction::Celts` in `with_goal_actions_for_difficulty`, pass `queued_instant_age_card_vp` into `wild_wanted()`, and use `hold_fits_limit` on Hard so all three passes agree on a same-turn Age Card + *Raise the Warbands* close while preserving existing camps. Covered by regression test `age_cards::tests::hard_celts_same_turn_age_card_calls_wild_and_preserves_existing_camp`.
- **`crates/ai/src/params.rs`:** Add `HARD_CELTS_BASE_KNOBS = Knobs::new(85, 55, 95, 100, 30)` (preserving stock `military=55, aggression=30`) and Hard-only overrides (`walls_near_enemy_bonus=150`, `second_front_temperament=-50`, `settler_open_cities=6`, `settler_chain_priority=1200`, `production_building_percent=115`, `research_science_percent=115`, `research_economy_percent=110`, `surplus_purchase_percent=140`).
- Compacted verbose doc comments in touched Celts/goal/age-card files to hit `0` net total lines (`+153 / -153`) and `-49` net production lines in `crates/ai/` (`#1160` net-zero budget) with zero logic or test deletions.

## Verification

### Untouched Held-Out Verification — Final v5 (`b4e396cd1` vs `ab20609f80ee1b9881e0a6790a7c3846119adfb5`)

Fresh, untouched 2,048 paired 6-player FFA games across all 13 `Faction::ALL` factions (`seeds 9200001..9202048`, zero screen seeds pooled):

| Run | Seeds | Games | Baseline WR | Candidate WR | Delta | Flips (McNemar) | VP Share Δ | Panics |
|---|---|---:|---:|---:|---:|---|---:|---:|
| Held-out Block 1 (`49510221917`) | `9200001..9200512` | 512 | 87/512 (17.0%) | 91/512 (17.8%) | **+0.8 pp** | +49/-45 (`p=0.757`) | +0.77 pp | 0 / 0 |
| Held-out Block 2 (`49510229582`) | `9200513..9201024` | 512 | 70/512 (13.7%) | 85/512 (16.6%) | **+2.9 pp** | +57/-42 (`p=0.159`) | +0.68 pp | 0 / 0 |
| Held-out Block 3 (`49510240313`) | `9201025..9201536` | 512 | 86/512 (16.8%) | 88/512 (17.2%) | **+0.4 pp** | +58/-56 (`p=0.925`) | +0.90 pp | 0 / 0 |
| Held-out Block 4 (`49510248008`) | `9201537..9202048` | 512 | 79/512 (15.4%) | 123/512 (24.0%) | **+8.6 pp** | +83/-39 (`p<0.0001`, exact `0.000084`) | +2.12 pp | 0 / 0 |
| **Untouched Held-Out Total** | `9200001..9202048` | **2,048** | **322/2048 (15.72%)** | **387/2048 (18.90%)** | **+3.17 pp** | **+247/-182 (`p=0.00197`)** | **+1.12 pp** | **0 / 0** |

### Earlier Screening & Iteration History (Kept Separate from Held-Out Above)

- **v1 (`aggression=45`):** `-0.4 pp` on `8800001..8800512` — extra wars increased city losses (Celts cannot keep captured cities).
- **v2 (`aggression=10, military=52, strike_eagerness=-20`):** `-0.8 pp` on `8800001..8800512` — overly passive; rivals snowballed uncontested.
- **v3 (camp clearing plus inclusive hold deadline, before the Hard profile):** observed `+1.2 pp` (`16.2% -> 17.4%`, `+238` Gold spent/game) on `8800001..8800512`.
- **v4 (v3 + Hard Celts knobs/profile, before fixing `pending_card_vp` wiring across `age_cards`/`wild_wanted`/`goal_actions`):**
  - 512g screen (`49500321390`, `8800001..8800512`): `83/512 (16.2%) -> 107/512 (20.9%)` (`+4.7 pp`, `p=0.024`, VP Share `+0.74 pp`).
  - 1,024g held-out (`49503273986` + `49503285703`, `9100001..9101024`): `149/1024 (14.55%) -> 174/1024 (16.99%)` (`+2.44 pp`, `+109/-84`, `p=0.084`, VP Share `+0.78 pp`) — unconfirmed at `N=1,024`; peer review also identified the `wild_wanted()` `pending_vp` disconnect fixed in v5 above.

### Unified 3-Part Human-Play Gate (`tools/sim/human_bench.py`)

- **Proxy-vs-Hard (16 paired games):** `Gate: PASS` — Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)`, Proxy survival `18.8% -> 12.5%` (`-6.2 pp`), median Hard win turn `T262.5 -> T250.5`, 0 panics.
- **Checkpoint Suite (14 checkpoints, 224 paired runs):** `Gate: PASS` — `82/224 (36.6%) -> 82/224 (36.6%)` (`+0.0 pp`, `+0/-0` flips).
- **Recorded Human Game Replays (256 paired runs):** `Gate: PASS` — pooled storm counter `25.4% -> 28.5%` (`+3.1 pp`), held-out `rome-3` race cities `3.0 -> 3.4` (`+0.4`).

### Engine & Test Hygiene

- Zero `crates/core` edits; `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `cargo test --release -p legatum-ai --lib` passes (`1,125/1,125`).
- `cargo test --release -p legatum-sim --test determinism` passes (`12/12` Easy/Normal tape pins).
