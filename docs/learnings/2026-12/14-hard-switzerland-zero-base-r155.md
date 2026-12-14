# Hard Switzerland Zero-Base Replacement Table (Rules 155, Refs #1866, #1160)

## Context & Diagnosis

During the all-13-faction zero-base audit (`#1866`), Hard Switzerland carried **52 legacy pre-upkeep `BUILTIN_FACTION_DECISIONS` overrides** layered underneath 9 Hard-only entries, including crippled legacy evolutionary parameters (`era_entry_percent = 11`, `campaign_commit = 48`, `war_lean = 198`, `army_rush_extra = 7`, `rush_window_turn = 162`).

## Change

- Added `BUILTIN_HARD_SWITZERLAND_DECISIONS` (18 non-default, rules-grounded genes) in `crates/ai/src/params.rs` for Hard Switzerland only, bypassing the 52 legacy `BUILTIN_FACTION_DECISIONS` overrides while leaving Easy and Normal Switzerland bit-identical on `BUILTIN_FACTION_DECISIONS`.
- Removed the 9 now-unreachable `(Faction::Switzerland, ...)` entries from `BUILTIN_HARD_FACTION_DECISIONS` and compacted the replacement-table dispatch in `with_builtin_faction_difficulty` (`-2` net lines in `crates/ai/`).
- Refreshed the Hard-only `scripted_hard_city_fire_tape` pin (`13030841543453516858 -> 17303605468567652526`) in `crates/sim/tests/pins.json`; all 12/12 Easy/Normal `determinism` tape pins remain unchanged.

## Verification

- **512-game 6-player FFA screen** (`ai-bench.yml` run `49329197809`, `ef8aef8e6` vs `c3c74dbf4`, `players=6`, `include_faction=Switzerland`, seeds `3600001..3600512`, 0 panics):
  - Switzerland: `82/512 (16.0%) -> 91/512 (17.8%)` (observed `+1.8 pp`, flips `+60/-51`, `p = 0.448`, `VP Share Δ +0.89 pp`).
- **Untouched 1,024-game 6-player FFA held-out** (`ai-bench.yml` run `49334593200`, `ef8aef8e6` vs `c3c74dbf4`, `players=6`, `include_faction=Switzerland`, seeds `4300001..4301024`, 0 panics):
  - Switzerland: `154/1,024 (15.0%) -> 177/1,024 (17.3%)` (observed `+2.2 pp`, flips `+139/-116`, `p = 0.168`, `VP Share Δ +0.41 pp`).
  - Pooled 1,536 games: `236/1,536 (15.4%) -> 268/1,536 (17.4%)` (observed `+2.1 pp`, flips `+199/-167`, 0 panics).
- **Unified 3-part `tools/sim/human_bench.py` gate** (`c3c74dbf4` vs candidate):
  - `proxy`: **`Gate: PASS`** (Hard stop rate `16/16 -> 16/16`, `0` panics).
  - `checkpoints`: **`Gate: PASS`** (`war-hollow-swiss-t76` `+6.2 pp`, no regressions).
  - `replay`: **`Gate: PASS`** (`rome-3` held-out race cities `3.0 -> 3.6`, pooled rows neutral).
