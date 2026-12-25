# Hard AI: generalize obsolete-unit Gold purchase guard (#2651, PR #2653)

**Date:** 2026-12-24
**Scope:** Hard AI only (`crates/ai/src/params.rs`, `crates/ai/src/door.rs`, `crates/ai/src/production.rs`; zero `crates/core` edits; Easy and Normal unchanged; Switzerland and Byzantium unchanged).

## What changed

- Added `DecisionParams::no_obsolete_unit_buys` (default `1`, `0..=1`) generalizing the era-floor Gold unit purchase guard (`data::unit_era_tier(unit) + 1 < own era`) to the 11 remaining Hard factions in `plan_door_defense` (`door.rs`), `buy_surplus_army` (`production.rs`), and `buy_frontline_defender` (`production.rs`), while leaving Switzerland and Byzantium unchanged from their existing per-pass guards (`plan_door_defense` for Byzantium; all three passes for Switzerland) and leaving `buy_emergency_defender` unchanged as the last-resort capture guard.
- Isolated `celts_t115_door_saves_when_only_obsolete_unit_is_affordable` (`production.rs`) by setting `old.decisions.no_obsolete_unit_buys = 0` so the existing test continues to isolate `purchase_generation_floor = 0` vs `1`.

## Evidence

### 1. Shipped-Hard 2,048-game paired half-roster benchmark (`ai-bench.yml`, with look-ahead search)
To avoid #2969 (where `--ai-params` / `--opponent-params` in `legatum-sim` bypasses shipped Hard's look-ahead search), we measured `no_obsolete_unit_buys = 1` on **shipped Hard** by enabling the gene for half of the 11 newly covered factions against `origin/master` (`0a3125667437786a0873575ade6970f594e8bc7e`), then swapping to the other half, on fresh seeds `9530001..9531024` (6p Hard FFA, `--random-all-factions`, `0/0` panics):

| Treated arm | Baseline wins | Candidate wins | Net Δ | Paired flips (McNemar) | Treated VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Half A (Athens, Aztecs, Celts, Egypt, Germany, Inca) | 469/1,024 | 499/1,024 | +30 | +141/-111 (`p = 0.0675`) | +0.79 pp | `51522402499` |
| Half B (India, Mongols, Rome, Russia, Sparta) | 373/1,024 | 397/1,024 | +24 | +150/-126 (`p = 0.1661`) | +0.92 pp | `51522407897` |
| **Combined (all 11 newly covered factions)** | **842/2,048** | **896/2,048** | **+54 (+2.64 pp)** | **+291/-237 (`p = 0.0210`*)** | **+0.86 pp** | — |

_*Note: Both halves shared the same 1,024 baseline seeds (`9530001..9531024`), so the combined McNemar `p = 0.0210` treats those two halves' baseline comparisons as independent; neither half reaches `p < 0.05` alone (`0.0675` and `0.1661`), though both lean positive in wins and VP share._

### 2. Full-roster balance check (`ai-bench.yml`, 1,024 paired games)
- Run `51205879759` (seeds `76001..77024`, 6p Hard FFA, `0/0` panics): zero statistically significant faction regressions across all 13 factions. It tested the earlier head `d71c458c`, where the gene also changed Byzantium's surplus and frontline purchases; the merged version does not.

### 3. Unified 3-part `tools/sim/human_bench.py` (`obsolete-off` vs `obsolete-on`)
Reported before the Byzantium change above was undone; no later run is recorded.

- `--mode proxy`: **Gate: PASS** (`16/16 -> 16/16` Hard stops, `0/0` panics).
- `--mode checkpoints`: **Gate: PASS** (`+1/-0` across 14 checkpoints / 224 runs; `war-hollow-swiss-t76` `0.0% -> 6.2%`, `+28.1` score; `0` win-rate regressions).
- `--mode replay`: **Gate: PASS** (`+0.0` across all 35 rows / 256 pooled runs).

### 4. Hygiene & determinism
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p legatum-ai --lib` (`1,186 passed; 0 failed`), `cargo test --release -p legatum-sim --test determinism` (`12/12 passed`), Easy/Normal `default_ai_tapes_are_pinned` unchanged, Hard-only `scripted_hard_city_fire_tape` refreshed in `crates/sim/tests/pins.json` (`16117547311459720235 -> 6604756481447848253`), and `tools/gates/check.py --checks-only` all pass.
