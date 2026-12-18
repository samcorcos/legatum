# Hard Byzantium R2: defer Walls of Constantinople until <= 12 turns or T150 (2026-12-18)

**Refs:** #1160, Closes #2165, PR #2166 (`gemini/hard-byzantium-2165`).

## Change

Single-line threshold adjustment in `crates/ai/src/goal_forge_heir.rs::Planner::constantinople_walls_value` (Hard Byzantium only; zero `crates/core` edits; net `0` lines in `crates/ai/` — `+4/-4` production, `+8/-8` tests in `crates/ai/src/byzantium_tests.rs`):

- Tightened the unstarted `WallsOfConstantinople` deferral gate from `turns > 24 && self.view().turn < 95` to `turns > 12 && self.view().turn < 150`.
- Why: committing Constantinople to a 600-Production wonder for 13–24 turns at T95–T149 froze midgame expansion, Science, Gold, and army production before the capital's economy had ramped. Waiting until Constantinople can finish it in `<= 12` turns (or `turn >= 150`) keeps the midgame snowball intact while still securing the wonder once productive.
- Unchanged: Easy/Normal difficulty behavior, already-started `WallsOfConstantinople` builds (`already_started` branch still protects them from interruption), and all non-Byzantium lobbies.

## Verification

Benchmarked `433ab7954859c05f764ccc5d8178ef3ba6458998` (`433ab795`) against pinned `master` `3c390e71940e0260a055447bf8868d3ffeb808f9` (`3c390e71`). After benchmarking, `origin/master` (`334e77f8`, adding #2173 Hard Rome R4 and #2191 loop-registry removal — orthogonal to Byzantium's wonder deferral) was merged cleanly and `crates/sim/tests/pins.json` was refreshed with `tools/sim/repin.sh`.

- **512-game screen (`50070040245`, `560001..560512`, 6p Hard FFA):** `75/512 (14.6%) -> 98/512 (19.1%)` (`+4.5 pp`, `+66/-43`, `p = 0.035`, `VP Share Δ +1.43 pp`, `0/0` panics).
- **Pre-declared untouched 4,096-game held-out (`760001..764096`, `include_faction=byzantium`, `players=6`, `0/0` panics):**
  - `50073325912` (`760001..761024`): `131/1024 (12.8%) -> 172/1024 (16.8%)` (`+4.0 pp`, `+116/-75`, `p = 0.004`, `VP Share Δ +1.07 pp`)
  - `50073334234` (`761025..762048`): `145/1024 (14.2%) -> 200/1024 (19.5%)` (`+5.4 pp`, `+126/-71`, `p = 0.000`, `VP Share Δ +0.79 pp`)
  - `50073341578` (`762049..763072`): `158/1024 (15.4%) -> 206/1024 (20.1%)` (`+4.7 pp`, `+131/-83`, `p = 0.001`, `VP Share Δ +0.78 pp`)
  - `50073348984` (`763073..764096`): `152/1024 (14.8%) -> 192/1024 (18.8%)` (`+3.9 pp`, `+122/-82`, `p = 0.006`, `VP Share Δ +0.44 pp`)
  - **Pooled:** **`586/4096 (14.31%) -> 770/4096 (18.80%)` (`+4.49 pp` [+31.4% rel], `+495/-311`, exact two-sided McNemar `p = 9.58e-11`, mean `VP Share Δ +0.77 pp`, 4/4 batches independently significant at `p <= 0.006`).** Full 13-faction table is posted on PR #2166; top-end compression was led by Egypt `24.01% -> 21.00%` (`-3.01 pp`, `p = 0.0061`), with no other rival showing a significant drop.
- **Unified 3-part `tools/sim/human_bench.py` (`3c390e719` vs `433ab7954`):** **`Gate: PASS`** (`proxy` `16/16 -> 16/16`, `checkpoints` `108/224 -> 108/224`, `replay` `+0.0` across all 35 rows).
- **Local checks & pins:** `cargo fmt --all --check`, `cargo clippy -p legatum-ai -p legatum-sim --all-targets -- -D warnings`, `legatum-ai --lib` (1,154 passed, 0 failed, 2 ignored), `tools/sim/repin.sh` (refreshing `scripted_hard_city_fire_tape_is_pinned`), and `12/12` `determinism` tape pins.
