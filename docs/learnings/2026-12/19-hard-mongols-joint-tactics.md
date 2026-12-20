# Hard Mongols: `joint_tactics` terrain-defense rule bugfix & unwalled city defense (#2275)

**Date:** 2026-12-19  
**Branch / PR:** `gemini/ratchet-mongols-2275` / PR #2279 (Closes #2275)  
**Scope:** Hard Mongols `crates/ai/src/search/joint_tactics.rs` + Hard-only `crates/sim/tests/pins.json`. Zero `crates/core` edits; Easy/Normal and non-Mongols lobbies unchanged.

## Diagnosis

In the 4,096-game 6-player Hard FFA census on `master` (`28ba3152b` / `691fdfbfd`), Hard Mongols sat at #12/13 (`12.7%` WR, `60.5%` survival, `23.4%` pre-T160 elimination). Auditing `crates/ai/src/search/joint_tactics.rs` uncovered a direct engine-rule bug plus two unwalled-defense gaps:

1. **`MongolsNoTerrainDefense` bug (`joint_tactics.rs`):** Move scoring evaluated `t.terrain.defense_bonus()` directly instead of `legatum_core::data::terrain_defense_rules(arena.state.setup.rule_experiments.faction_rules_off, my_faction, t.terrain)`, causing Hard Mongols' tactical search to park units on Hills/Forests expecting terrain defense bonuses they do not receive.
2. **Unwalled garrison-swap HP floor:** Empty unwalled Mongol cities rejected garrison swaps for defenders with `25 <= hp < 50`, leaving unwalled cities open to one-turn captures.
3. **Unwalled city defense scoring (`score_delta`):** Defensive theaters valued city HP, garrison presence, and city loss identically for walled and unwalled Mongol cities despite `MongolsNoWalls`.

## Changes

- `crates/ai/src/search/joint_tactics.rs`:
  - Replace raw `t.terrain.defense_bonus()` with `legatum_core::data::terrain_defense_rules(...)` so `MongolsNoTerrainDefense` is respected accurately.
  - Lower the empty-city garrison-swap HP floor from `50` to `25` for unwalled Mongol cities.
  - Increase `TheaterKind::Defend` scoring weights for unwalled Mongol cities (`hp_delta * 3`, garrison `+120` at `hp >= 25`, city-loss `-250` extra).
- `crates/sim/tests/pins.json`: Refresh Hard-only `scripted_hard_city_fire_tape` via `tools/sim/repin.sh`; all 12/12 `determinism` and Easy/Normal `default_ai_tapes_are_pinned` pins remain byte-identical.

## Verification

- **512-game 6-player Hard FFA screen** (`ai-bench.yml` run `50577439083`, `ad24a6c2d` vs `691fdfbfd`, `include_faction=mongols`, seeds `950001..950512`, `0/0` panics):
  - Mongols: **`65/512 (12.7%) -> 79/512 (15.4%)` (`+2.7 pp`, flips `+45/-31`, `p = 0.135`, `VP Share Δ +0.17 pp`)**.
- **Pre-declared untouched 2,048-game 6-player all-13-faction held-out** (`ai-bench.yml` runs `50578738297` [`960001..961024`: `130 -> 129/1,024`, `-0.1 pp`, `VP Share Δ +0.04 pp`] and `50578740857` [`961025..962048`: `109 -> 121/1,024`, `+1.2 pp`, `VP Share Δ +0.46 pp`], `ad24a6c2d` vs pinned `master 691fdfbfd`, `include_faction=mongols`, `0/0` panics):
  - Mongols pooled: **`239/2,048 (11.67%) -> 250/2,048 (12.21%)` (`+0.54 pp`, flips `+138/-127`, mean `VP Share Δ +0.25 pp`)**.
- **Unified 3-part `tools/sim/human_bench.py`** (`691fdfbfd` vs `ad24a6c2d`): **`Gate: PASS`**
  - `proxy`: `16/16 (100.0%) -> 16/16 (100.0%)`, proxy survival `25.0% -> 18.8%`, median Hard win turn `T278 -> T271.5`, `0/0` panics.
  - `checkpoints`: `114/224 -> 114/224` (`+0.0 pp`, `+0/-0`, `held_out` `31/48 -> 31/48`).
  - `replay`: `+0.0` across all 35 rows / 256 pooled runs.
