# Hard Rome Zero-Base & Rebuild — Step 4B + `rome_drill` Retirement (2026-12-13)

**Tracking issue:** #1049 | **PR:** #1820 | **Branch:** `gemini/rome-ratchet-r2`

## Summary

First shipped increment of the Hard Rome zero-base & rebuild campaign (#1049, 6-player FFA, random all-13-faction opponents, post-Rules 153 India 5% balance):

1. **Retire `rome_drill_rotation` + `rome_drill.rs` (`-265` lines in `crates/ai/`):** `rome_drill()` was gated on `self.hard_defense()` (never active on Easy/Normal) and held siege units idle waiting to rotate first promotions. Disabling it and removing its dead code (`rome_drill.rs`, `rome_drill_tests.rs`, moving `rome_drill_rotation` to `@retired`) immediately freed Hard Rome's opening assault and cut 162 production lines (265 total lines) from `crates/ai/`.
2. **Relax peacetime founding floor & reach (`crates/ai/src/rome_found_now.rs`):** Extended `MAX_TRAVEL_TURNS` from `8` to `12`, lowered opening-siege `free_melee` retention from `5` to `4`, and lowered the unthreatened peacetime standing-army floor to `1` at `<= 2` cities (`clamp(1, 2)` at peace).
3. **Extend Rome-only surgical conquest window (`crates/ai/src/rome_second_war.rs`):** Extended Hard Rome's `rome_second_war` window to Turn `180` (was `100`) and allowed up to `2` visible defenders (was `1`), leaving Sparta untouched.

## Controlled Zero-Base Ablations & Screens (512g 6-player FFA, random all-13)

| Experiment | Run | Rome WR (Base → Cand) | Δ WR | VP Share Δ | Takeaway |
|---|---|---:|---:|---:|---|
| Zero-Base Step 1 (strip all 19 overrides + stock knobs) | `49112518773` | 12.1% → 9.2% | -2.9 pp | -0.82 pp | Core overrides are load-bearing |
| Zero-Base Step 2A (also disable opening/second wars) | `49113022494` | 10.5% → 4.7% | -5.9 pp (`p=0.001`) | -2.14 pp | Committed opening/second-war engine is Pillar 1 |
| Zero-Base Step 2C (strip passive war-discipline overrides) | `49114811237` | 13.3% → 8.6% | -4.7 pp (`p=0.007`) | -1.49 pp | War-discipline overrides are Pillar 2 |
| Step 3B (`rome_drill_rotation=0` + `rome_found_now`) | `49116525165` | 10.9% → 12.5% | +1.6 pp | +0.27 pp | Clean positive |
| **Step 4B (Step 3B + `rome_second_war` T180 / 2 def)** | `49118690199` | **10.2% → 12.3%** | **+2.1 pp** | **+0.97 pp** | **Best candidate (+37/-26)** |
| Step 5A (Colonia trainee + trim early melee force) | `49124918164` | 11.9% → 10.4% | -1.6 pp | -0.90 pp | Cutting melee training hurt both cities and buildings |
| Step 5B (early Barbarian XP `melee>=2` + higher econ/sci) | `49124921304` | 11.7% → 9.2% | -2.5 pp | -0.47 pp | Diverting opening units to Barbarians slowed first capture |
| Step 7A (`Bronze->Iron->Mathematics` Legionary rush on 6B) | `49129057478` | 11.1% → 9.2% | -2.0 pp | -0.58 pp | Delaying early Masonry/Currency/Writing starved economy |

## Ship-Gate Verification

- **Untouched 1,024-game held-out (`49122364045`, seeds `2120001..2121024`, 6-player FFA all-13, baseline `cddea9bf48f3342392c2d580cf88c47e017a3ac5`, candidate `6f16e53b08dda98ab2e117de01376a6fde0968c7`):**
  - **Rome WR:** `99/1024 (9.7%) → 111/1024 (10.8%)` (**+1.2 pp**, flips `+77/-65`, `p=0.356`), **VP Share Δ `+0.36 pp`**, **0 panics** (base `0`, cand `0`).
  - Telemetry (shards 0–3, n=256): Roman foundations `3.61 → 3.89`, T100 cities `3.74 → 3.90`, T150 cities `4.21 → 4.34`, Pop `56.0 → 58.4`, Capitals VP `0.44 → 0.54`.
- **Unified 3-part human-play gate (`tools/sim/human_bench.py`, exact head `eea4967c6` vs `cddea9bf4`):** **`Gate: PASS`**
  - Proxy-vs-Hard: `16/16 (100.0%) → 16/16 (100.0%)` (`+0.0 pp`, 0 panics).
  - Human-Playtest Checkpoints (14 checkpoints, 224 runs): `82/224 (36.6%) → 82/224 (36.6%)` (`+0.0 pp`).
  - Recorded Human Games Replay: `rome-1` race cities `5.8 → 6.2` (`+0.4`), `rome-2` race cities `5.1 → 5.5` (`+0.4`), `rome-2` storm counter `20.3% → 23.4%` (`+3.1 pp`), pooled all race cities `4.3 → 4.5` (`+0.2`, CI `+0.0 to +0.4`).
- **Line budget (#1160):** `crates/ai/` net `-265` total lines (`-162` production lines).
- **Hygiene:** `crates/core/` untouched; `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `legatum-ai --lib` (1,139/1,139), and Easy/Normal determinism pins (12/12) all green.

## Next Step (Increment #2)

Rome still trails #1 Russia (~25%) and Egypt (~24%) primarily due to slow first foundation (`T43` vs `T17–20`), mid-game city stall (`3.9` cities at T100 vs `5.0–5.9`), and near-zero Colonia Victrix completion (`0.05` VP vs `1.16` VP). Increment #2 will target those structural mid-game conversion gaps on top of this cleaner baseline.
