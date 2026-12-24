# Hard AI mid-game economy scaling priority (`midgame_economy_priority = 1`, Closes #2652 / PR #2654)

Date: 2026-12-24
Branch: `gemini/hard-midgame-economy-2652`
Scope: Hard AI only (`AiParams::midgame_economy_priority = 1`, `0` restores exact legacy behavior; Easy/Normal unchanged, zero `crates/core` edits).

## Diagnosis
Across 5 recorded human Hard victories (`web-1797444782220`, `web-1797563242670`, `web-1797582664430`, `web-1797378314394`, `web-1797363228324`), winning humans built **8.0× more Forges** (`7.4` vs `0.9`), **10.8× more Factories** (`4.8` vs `0.4`), **4.3× more Banks** (`6.4` vs `1.5`), and **3.7× more Mills** (`7.2` vs `1.9`) than Hard AI. While `#2200` generalized early `Granary` and `Workshop` priority in the opening, safe post-opening cities lacked an equivalent mid-game scaling boost and `Forge`/`Factory` supply valuation zeroed out whenever food surplus was below `4`.

## What Changed
- `crates/ai/src/params.rs`: adds Hard-only gene `midgame_economy_priority` (`default = 1`, range `0..=1`).
- `crates/ai/src/production.rs`:
  1. In safe unthreatened Hard cities (`!threatened && !capital_pressed && !opening_exposed && !assessed_border_threat && !funding_front && !hall_unguarded`, `1 <= opt.turns <= 12`), adds `midgame_econ_bonus` for `Forge`/`Factory` (`+600`), `Mill` when food surplus `< 4` (`+500`), and `Bank` (`+450`).
  2. Lowers the `Forge`/`Factory` spare-supply food-surplus floor from `4` to `1` on Hard when `midgame_economy_priority > 0`.
  3. Covered by unit test `hard_midgame_economy_priority_boosts_forge_mill_bank_in_safe_cities`.

## Verification
- **512-game 6p Hard FFA 3v3 head-to-head** (`--opponent-params`, `midgame_economy_priority=1` vs `0`, seeds `83001..83512`, `0` panics, `0` draws): **`299/512 (58.40%)` vs `213/512 (41.60%)` (`+16.80 pp`, exact two-sided binomial `p = 0.00017`, mean VP share `54.09%` vs `45.91%`)**.
- **1,024-game paired full-roster `ai-bench.yml`** (run `51205973649`, `937f4e3c` vs `master f22de956`, seeds `77001..78024`, `0/0` panics): zero significant regressions across all 13 factions (smallest `p = 0.117`; observed lifts on Celts `+2.3 pp` and Mongols `+1.2 pp`).
- **Unified 3-part `tools/sim/human_bench.py`** (`midgame-off` vs `midgame-on` on rebased head): **`Gate: PASS`** — `proxy` `16/16 -> 16/16` (`0/0` panics), `checkpoints` `0` regressions across 14 checkpoints / 224 runs (`war-india-sparta-t142` `+19.4` score), `replay` `+0.0` across all 35 rows / 256 pooled runs.
- **Hygiene:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `legatum-ai` unit tests, `12/12` `determinism` pins, and `tools/gates/check.py` pass.
